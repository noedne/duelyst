//! Health and attack after a step, and who has died: what the command does itself, and then what comes of that, which `phases` works out.

use super::after::{harmless, of_its_like};
use super::*;
use crate::phases::{self, Ability, End, Start, What, When};

/// What comes of the deaths in a step.
pub(super) struct Deaths {
    pub(super) died: Vec<Lit>,
    /// A General dies, but not of what the command does itself: only of what comes of that.
    pub(super) late: Lit,
    /// Whether there was damage to the enemy General, even if all of it is absorbed or something else kept it out.
    pub(super) hits_shield: Lit,
    /// All damage of the step, with what the deaths add.
    pub(super) damage: Vec<Sum>,
    /// How often our General is hurt by deaths, each time by itself.
    pub(super) hits: Sum,
    /// How often the enemy General is hurt, also by the command itself. Only if it can have an artifact.
    pub(super) their_hits: Sum,
    /// All the damage that deaths do to ours.
    pub(super) grief: Sum,
    pub(super) creep: Vec<[Lit; TILES]>,
    /// How often anyone is hurt. Only if that matters.
    pub(super) wounds: Sum,
    /// Whoever was silenced before or in this step.
    pub(super) silenced: Vec<Lit>,
}
/// Health and attack.
pub(super) struct Numbers {
    pub(super) hp: Vec<Sum>,
    pub(super) max_hp: Vec<Sum>,
    pub(super) atk: Vec<Sum>,
    pub(super) reaped: [Sum; 2],
}

/// What each part of this looks at.
struct Now<'a> {
    s: &'a State,
    seen: &'a Seen,
    step: &'a Step,
    live: &'a [Lit],
    dispelled: &'a [Lit],
    /// Whoever is silenced in this step, and whoever was before or is now.
    hushes: Vec<Lit>,
    silenced: Vec<Lit>,
    immune: Vec<Lit>,
    /// How much health each kind of minion loses for being cheaper, and who still acts as it comes.
    tolls: Vec<Sum>,
    acts: Vec<Vec<Lit>>,
}
/// A unit once the command itself is done, without what only `phases` needs to know.
struct Told {
    atk: Sum,
    max_hp: Sum,
    /// What it gains once all else is done: attack and health.
    later: [Sum; 2],
    /// Whoever comes to the board and isn't touched by a death gets its health only once, at the end.
    direct: Option<(Lit, Sum)>,
}

fn is_left(position: &Position, u: usize) -> bool {
    matches!(position.units[u].arrives, Arrives::LeftBy { .. })
}

impl Game<'_> {
    /// What the command does itself is added up. What comes of that is for `phases`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn deaths(
        &mut self,
        s: &State,
        seen: &Seen,
        step: &Step,
        live: &[Lit],
        bursts: Vec<(usize, usize, Lit)>,
        dispelled: &[Lit],
        c: &mut Changes,
    ) -> (Deaths, Numbers) {
        let (position, units) = (self.position, self.count());
        let tolls: Vec<Sum> = (0..position.kinds.len()).map(|kind| self.cheapening(s, seen, &self.still_acts(kind, live))).collect();
        let acts: Vec<Vec<Lit>> = (0..position.kinds.len()).map(|kind| self.still_acts(kind, live)).collect();
        let m = &mut self.model;
        let mut damage = std::mem::take(&mut c.damage);
        let hushes: Vec<Lit> = (0..units).map(|u| m.or(c.silenced[u].iter().copied())).collect();
        let silenced: Vec<Lit> = (0..units).map(|u| m.or([hushes[u], s.silenced[u]])).collect();
        let immune: Vec<Lit> = (0..units).map(|u| m.and([s.immune[u], !hushes[u]])).collect();
        for u in (0..units).filter(|&u| immune[u] != FALSE) {
            damage[u] = m.when(!immune[u], &damage[u]);
        }
        let mut hits_shield = FALSE;
        for (worn, left) in position.theirs.iter().zip(&s.theirs).filter(|(worn, _)| worn.gives.absorbs > 0) {
            let works = m.is_at_least(left, 1);
            let works = m.and([works, s.shield]);
            let absorbed = m.min(&[damage[position.enemy].clone(), worn.gives.absorbs.into()]);
            let hits = m.is_at_least(&damage[position.enemy], 1);
            hits_shield = m.or([hits, c.blocked]);
            damage[position.enemy] += -m.when(works, &absorbed);
        }
        let now = Now { s, seen, step, live, dispelled, hushes, silenced, immune, tolls, acts };

        // Each of ours that comes to the board, one by one, once it is there.
        // What such a minion does as it arrives comes first, and nobody hears of it once that has won the game.
        let (stings, stung) = self.stings(&now, c, &damage);
        self.stabs(&now, &mut damage);
        self.hurls(&now, c, &mut damage);
        let mut wounds = self.wounds(&now, c, &damage, &stings);
        let blows = self.blows(c, &damage, &stings);
        damage[position.general] += stung.clone();

        let abilities = self.abilities(s);
        let kills = self.kills(step, c, &abilities);
        let touched = self.touched(&abilities, &bursts);
        let (mut all, mut told) = (Vec::new(), Vec::new());
        for (u, abilities) in abilities.into_iter().enumerate() {
            let (mut unit, rest) = self.told(&now, c, u, &damage[u], abilities, touched[u]);
            unit.around = bursts.iter().filter(|burst| burst.0 == u).map(|&(_, v, near)| (v, near)).collect();
            all.push(unit);
            told.push(rest);
        }
        let at_once: Vec<Lit> = all.iter().map(|unit| unit.died).collect();
        let end = self.rounds(&now, c, all, kills);

        self.avenge(&now, &end, &blows, &damage, &mut told);
        let creep = self.creep(&now, c, &end, &at_once);
        self.shade(&now, &creep, &mut told);
        let numbers = self.settle(&now, &end, told);
        let m = &mut self.model;
        // What else comes of deaths.
        let late = [position.general, position.enemy].map(|general| m.and([end.died[general], !at_once[general]]));
        let late = m.or(late);
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.wills > 0) {
            c.draws += Sum::from(m.and([end.died[u], !now.silenced[u]])) * unit.traits.wills;
        }
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine) {
            if let Some(id) = unit.traits.returns {
                let kind = position.kinds.iter().position(|copies| copies.rule.id == id).expect("a kind for each card given");
                c.given[kind] += m.and([end.died[u], seen.deep[u], !now.silenced[u]]);
            }
        }
        // The command itself hurts the enemy General once at most: see Position::check_mixtures(). Each death can do so again.
        let their_hits = if position.theirs.is_empty() {
            Sum::default()
        } else {
            Sum::from(m.is_at_least(&damage[position.enemy], 1)) + end.hits[position.enemy].clone()
        };
        for u in [position.general, position.enemy] {
            damage[u] += end.damage[u].clone();
        }
        let (hits, grief) = (end.hits[position.general].clone() + stings, end.damage[position.general].clone() + stung);
        if position.counts_hits() {
            wounds += sum(end.hits.iter().cloned());
        }
        let deaths = Deaths { wounds, died: end.died, late, hits_shield, damage, hits, their_hits, grief, creep, silenced: now.silenced };
        (deaths, numbers)
    }

    /// How often the enemy's hurt our General as a minion of ours comes, and by how much.
    fn stings(&mut self, now: &Now, c: &Changes, damage: &[Sum]) -> (Sum, Sum) {
        let &Now { s, seen, live, ref silenced, ref acts, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let mut stings = Sum::default();
        let mut stung = Sum::default();
        let is_won = if position.units.iter().any(|unit| !unit.mine && unit.traits.stings > 0) {
            m.is_at_least(&(damage[position.enemy].clone() - s.hp[position.enemy].clone()), 0)
        } else {
            FALSE
        };
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| !unit.mine && unit.traits.stings > 0) {
            let is_summoned = |v: &usize| !matches!(position.units[*v].arrives, Arrives::LeftBy { .. } | Arrives::Becomes);
            // A minion that takes it has it on our side before it hears of that minion.
            let taken = m.or(c.sides[u].iter().copied());
            let heard: Vec<Lit> = (0..units)
                .filter(is_summoned)
                .map(|v| {
                    let acts = if let Arrives::Played { kind, .. } = position.units[v].arrives { acts[kind][u] } else { live[u] };
                    // Also of one that dies as it arrives.
                    let comes = m.or([c.arrives[v], c.stillborn[v]]);
                    m.and([seen.foe[u], !taken, acts, !silenced[u], comes, !is_won])
                })
                .collect();
            let times = m.named(sum(heard));
            stung += times.clone() * unit.traits.stings;
            stings += times;
        }
        (stings, stung)
    }

    /// Ours that hurt the enemy General whenever they are hurt.
    fn stabs(&mut self, now: &Now, damage: &mut [Sum]) {
        let &Now { s, ref silenced, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.stabs > 0) {
            // Also if it dies of that. Where someone else could be hit as well, the model doesn't follow it: see `lost`.
            if unit.traits.stabs_generals && position.is_plain() {
                let hurt = m.is_at_least(&damage[u], 1);
                let others = m.or((0..units).filter(|&v| v != position.enemy && !position.units[v].mine).map(|v| s.live[v]));
                let hits = m.and([hurt, !silenced[u], !others]);
                damage[position.enemy] += Sum::from(hits) * unit.traits.stabs;
            }
        }
    }

    /// One of the enemy's for a new one of ours, even if that dies as it arrives. What becomes a copy came as something else. The card that
    /// brings it does nothing else: see Position::check_mixtures().
    fn hurls(&mut self, now: &Now, c: &Changes, damage: &mut [Sum]) {
        let &Now { s, seen, live, ref silenced, ref immune, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.hurls > 0) {
            let is_heard = |v: usize| {
                let other = &position.units[v];
                let is_new = !matches!(other.arrives, Arrives::LeftBy { .. } | Arrives::Becomes | Arrives::CopyOf { .. });
                v != u && other.race == unit.traits.waits.summons_of && is_new
            };
            let new = m.or((0..units).filter(|&v| is_heard(v)).flat_map(|v| [c.arrives[v], c.stillborn[v]]));
            let hurls = m.and([seen.own[u], live[u], !silenced[u], new]);
            if hurls == FALSE {
                continue;
            }
            // One after the other, each at somebody who is still alive.
            let theirs: Vec<(usize, Lit)> = (0..units)
                .filter(|&v| !position.units[v].general && seen.foe[v] != FALSE)
                .map(|v| {
                    let stands = if damage[v] == 0.into() { TRUE } else { m.is_at_least(&(s.hp[v].clone() - damage[v].clone()), 1) };
                    (v, m.and([seen.foe[v], stands]))
                })
                .collect();
            let all = sum(theirs.iter().map(|&(_, there)| there));
            if self.luck == Luck::None {
                m.at_least(&(Sum::from(1) - all), 0, &[hurls]);
            }
            let some = m.or(theirs.iter().map(|&(_, there)| there));
            let is_hit = m.and([hurls, some]);
            let hit: Vec<Lit> = theirs.iter().map(|_| m.lit()).collect();
            m.exactly_one(hit.iter().copied().chain([!is_hit]));
            for (&(v, there), &hit) in theirs.iter().zip(&hit) {
                m.any([!hit, there]);
                let hurt = m.and([hit, !immune[v]]);
                damage[v] += Sum::from(hurt) * unit.traits.hurls;
            }
        }
    }

    /// How often anyone is hurt by the command itself. Whoever is, is so once, but for an attacker that several strike back: see
    /// Position::check_mixtures().
    fn wounds(&mut self, now: &Now, c: &Changes, damage: &[Sum], stings: &Sum) -> Sum {
        let &Now { s, step, ref tolls, .. } = now;
        let position = self.position;
        let m = &mut self.model;
        let mut wounds = Sum::default();
        if position.counts_hits() {
            let attacks = m.or(step.attacks.iter().copied());
            for (u, of) in damage.iter().enumerate() {
                let hurt = m.is_at_least(of, 1);
                // Its own are counted one by one.
                let is_counted = if c.answered.is_some() { step.attacks[u] } else { FALSE };
                wounds += m.and([hurt, !is_counted]);
            }
            if let Some(answered) = &c.answered {
                wounds += m.when(attacks, answered);
            }
            wounds += stings.clone();
            // A new minion that is hurt because it was cheaper, by each that made it so.
            for kind in (0..position.kinds.len()).filter(|&kind| position.kinds[kind].rule.is_unit) {
                wounds += m.when(step.plays[kind], &(tolls[kind].clone() + Sum::from(s.flash)));
            }
        }
        wounds
    }

    /// How often each is hurt by the command itself, if that matters.
    fn blows(&mut self, c: &Changes, damage: &[Sum], stings: &Sum) -> Vec<Sum> {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let mut blows: Vec<Sum> = vec![Sum::default(); units];
        for (u, unit) in position.units.iter().enumerate() {
            let matters = unit.traits.by_hits > 0 || unit.general && position.any_unit(|other| other.mine == unit.mine && other.traits.by_wounds > 0);
            if matters {
                blows[u] = m.is_at_least(&damage[u], 1).into();
            }
        }
        if let Some((attacks, strikes)) = c.strikes.as_ref().filter(|_| blows[position.general] != 0.into()) {
            let times = m.int(0, units as i64);
            m.equal(times.clone(), sum(strikes.iter().copied()), &[*attacks]);
            m.equal(times.clone(), blows[position.general].clone(), &[!*attacks]);
            blows[position.general] = times;
        }
        blows[position.general] += stings.clone();
        blows
    }

    /// Abilities as data, one by one.
    fn abilities(&mut self, s: &State) -> Vec<Vec<Ability<Lit>>> {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let mut abilities: Vec<Vec<Ability<Lit>>> = vec![Vec::new(); units];
        for (u, unit) in position.units.iter().enumerate() {
            let t = &unit.traits;
            let mut has = |when: When, what: Vec<What>, works: Lit| {
                if works != FALSE {
                    let fixed = when == When::Kills || position.curse.stays && matches!(what[..], [What::HurtFriendsAround(_)]);
                    abilities[u].push(Ability { when, what, works, fixed });
                }
            };
            let speaks = !s.silenced[u];
            if t.by_deaths != Buff::default() {
                has(When::AnotherDies, vec![What::Grow { atk: t.by_deaths.atk, hp: t.by_deaths.hp }], speaks);
            }
            has(When::AnotherDies, vec![What::Grow { atk: position.growth.atk, hp: position.growth.hp }], s.grows[u]);
            if t.mourns > 0 {
                has(When::AnotherDies, vec![What::HurtTheirGeneral(t.mourns), What::HealItsGeneral(t.mourns)], speaks);
            }
            if t.sirens > 0 {
                has(When::Dies, vec![What::HealOrHurt(t.sirens)], speaks);
            }
            if t.laments > 0 {
                has(When::Dies, vec![What::HurtTheirGeneral(t.laments), What::HealItsGeneral(t.laments)], speaks);
            }
            has(When::Dies, vec![What::HurtFriendsAround(position.curse.damage)], s.cursed[u]);
            if t.leaves_unit.is_some() {
                let left = position.units.iter().position(|other| matches!(other.arrives, Arrives::LeftBy { unit } if unit == u));
                has(When::Dies, vec![What::Leaves(left.expect("the one that it leaves"))], speaks);
            }
            let (worn, left) = match u {
                _ if u == position.general => (&position.worn, &s.durability),
                _ if u == position.enemy => (&position.theirs, &s.theirs),
                _ => continue,
            };
            for (worn, left) in worn.iter().zip(left).filter(|(worn, _)| worn.gives.heals > 0) {
                has(When::Kills, vec![What::HealItsGeneral(worn.gives.heals)], m.is_at_least(left, 1));
            }
            for (worn, left) in worn.iter().zip(left).filter(|(worn, _)| worn.gives.reaps > 0) {
                // If it breaks in this step, whatever it gave is gone.
                let works = m.is_at_least(left, 1);
                if works != FALSE {
                    let what = vec![What::Grow { atk: worn.gives.reaps, hp: 0 }];
                    abilities[u].push(Ability { when: When::AnotherDies, what, works, fixed: true }); // silence leaves artifacts alone
                }
            }
        }
        abilities
    }

    /// Who has killed whom with the command, if that matters.
    fn kills(&mut self, step: &Step, c: &Changes, abilities: &[Vec<Ability<Lit>>]) -> Vec<(usize, usize, Lit)> {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let mut kills = Vec::new();
        if abilities.iter().flatten().any(|ability| ability.when == When::Kills) {
            for u in (0..units).filter(|&u| u != position.general && u != position.enemy) {
                let struck = c.struck.get(u).copied().unwrap_or(FALSE);
                kills.push((position.general, u, m.and([step.attacks[position.general], struck])));
                kills.push((position.enemy, u, m.and([step.attacks[u], c.enemy_answers])));
            }
        }
        kills
    }

    /// Whose health the rounds can change. For all others there is only what the command itself does.
    fn touched(&self, abilities: &[Vec<Ability<Lit>>], bursts: &[(usize, usize, Lit)]) -> Vec<bool> {
        let (position, units) = (self.position, self.count());
        let mut touched = vec![false; units];
        for (u, of) in abilities.iter().enumerate() {
            for what in of.iter().flat_map(|ability| &ability.what) {
                match *what {
                    What::HurtTheirGeneral(_) | What::HealItsGeneral(_) | What::HealOrHurt(_) => {
                        touched[position.general] = true;
                        touched[position.enemy] = true;
                    }
                    What::HurtFriendsAround(_) => bursts.iter().filter(|burst| burst.0 == u).for_each(|burst| touched[burst.1] = true),
                    What::Leaves(new) => touched[new] = true,
                    What::Grow { .. } => touched[u] = true,
                }
            }
        }
        touched
    }

    /// What the command itself does to a unit. Whoever is around it is left to the caller.
    fn told(
        &mut self,
        now: &Now,
        c: &mut Changes,
        u: usize,
        damage: &Sum,
        abilities: Vec<Ability<Lit>>,
        is_touched: bool,
    ) -> (phases::Unit<Model>, Told) {
        let &Now { s, live, ref silenced, ref immune, .. } = now;
        let (stats, hush, later) = self.commanded(now, c, u, damage);
        let (stands, died) = self.stands(now, c, u, hush, &stats.hp, is_touched);
        let (hp, direct) = self.health(now, c, u, stats.hp, is_touched);
        let (unit, m) = (&self.position.units[u], &mut self.model);
        let traits = &unit.traits;
        // A copy is as the other one is.
        let mut as_copied = |now: Sum, all: &[Sum]| {
            if c.like[u].is_empty() {
                return now;
            }
            let other = of_its_like(m, &c.like[u], all);
            let ranges = [m.range(&now), m.range(&other)];
            let either = m.int(ranges[0].0.min(ranges[1].0), ranges[0].1.max(ranges[1].1));
            m.equal(either.clone(), now, &[!c.arrives[u]]);
            m.equal(either.clone(), other, &[c.arrives[u]]);
            either
        };
        let max_hp = as_copied(stats.max_hp, &s.max_hp);
        let atk = as_copied(stats.atk, &s.atk);
        let mut last = [later.clone() * traits.by_summons.atk, later * traits.by_summons.hp];
        // Each healing by a card is noticed once all else is done. Others are refused: see Position::check_mixtures().
        if traits.by_heals != Buff::default() && c.healed != 0.into() {
            let watches = m.and([s.live[u], live[u], !silenced[u]]);
            let times = m.when(watches, &c.healed);
            last[0] += times.clone() * traits.by_heals.atk;
            last[1] += times * traits.by_heals.hp;
        }
        let told = phases::Unit {
            mine: s.mine[u],
            hears_first: unit.hears_first,
            general: unit.general,
            abilities,
            silenced: hush,
            immune: immune[u],
            // Whoever dies of a card with more than one part is told of it once the card is done, and by then has lost this.
            harmless: {
                let is = harmless(m, s, c, u);
                let is_told_late = m.and([c.ends, died]);
                m.and([is, !is_told_late])
            },
            around: Vec::new(),
            alive: stands,
            died,
            hp,
            max_hp: max_hp.clone(),
        };
        (told, Told { atk, max_hp, later: last, direct })
    }

    /// Its numbers with all that it is given and loses, whether it is silenced, and how often it hears later of who has come.
    fn commanded(&mut self, now: &Now, c: &mut Changes, u: usize, damage: &Sum) -> (phases::Stats<Model>, Lit, Sum) {
        let &Now { s, seen, ref hushes, .. } = now;
        let (unit, hush) = (&self.position.units[u], hushes[u]);
        let traits = &unit.traits;
        let equal = self.model.or(c.equal[u].iter().copied());
        let (cheered, later) = self.cheered(now, c, u);
        let m = &mut self.model;
        // Or who is renewed: nothing of what it had is left either.
        let egg = m.or([c.lays[u], c.hatches[u], c.renews[u]]);
        let given_hp = c.hp[u].clone() + cheered.clone() * traits.by_summons.hp;
        let given_hp = m.when(!egg, &given_hp);
        let blind = m.or(c.blinded[u].iter().copied());
        let given_atk = c.atk[u].clone() + cheered * traits.by_summons.atk;
        // What it got for the spell itself is gone too.
        let given_atk = m.when(!blind, &given_atk);
        let given_atk = m.when(!egg, &given_atk);
        let swap = m.or(c.swapped[u].iter().copied());
        let before_hp = s.hp[u].clone() + m.when(swap, &(s.atk[u].clone() - s.hp[u].clone() + c.learnt[u].clone()));
        let weak = m.or(c.weakened[u].iter().copied());
        let before_max = s.max_hp[u].clone() + m.when(swap, &(s.atk[u].clone() - s.max_hp[u].clone() + c.learnt[u].clone()));
        let before_atk = s.atk[u].clone()
            + m.when(swap, &(s.hp[u].clone() - s.atk[u].clone() - c.learnt[u].clone()))
            + m.when(weak, &(Sum::from(1) - s.atk[u].clone()))
            - m.when(blind, &s.atk[u]);
        // Equality Constraint gives all its health back.
        let before_hp = before_hp + m.when(equal, &(seen.atk[u].clone() - s.hp[u].clone()));
        let before_max = before_max + m.when(equal, &(seen.atk[u].clone() - s.max_hp[u].clone()));
        // An egg has 1 health and no attack.
        let (lays, hatches) = (Sum::from(c.lays[u]), Sum::from(c.hatches[u]) + c.renews[u]);
        let hatched = lays + hatches.clone() * unit.printed.hp;
        let before_atk = before_atk - m.when(egg, &s.atk[u]) + hatches * unit.printed.atk;
        let before_hp = before_hp - m.when(egg, &s.hp[u]) + hatched.clone();
        let before_max = before_max - m.when(egg, &s.max_hp[u]) + hatched;
        let hush = m.and([hush, !egg]);
        // An egg that is silenced goes back to that too.
        let dud = m.and([hush, s.eggs[u]]);
        c.hushes_eggs[u] = dud;
        let before = phases::Stats { atk: before_atk, hp: before_hp, max_hp: before_max };
        let does = phases::Command { gives_atk: given_atk, gives_hp: given_hp, silences: hush, heals: c.healing[u].clone(), hurts: damage.clone() };
        let mut now = phases::command(m, &before, [unit.base.atk, unit.base.hp], &does);
        if dud != FALSE {
            now.atk += Sum::from(dud) * -unit.base.atk;
            now.hp += Sum::from(dud) * (1 - unit.base.hp);
            now.max_hp += Sum::from(dud) * (1 - unit.base.hp);
        }
        (now, hush, later)
    }

    /// How often it gains something as others come, at once and once all else is done.
    fn cheered(&mut self, now: &Now, c: &Changes, u: usize) -> (Sum, Sum) {
        let &Now { s, seen, live, ref silenced, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let unit = &position.units[u];
        let traits = &unit.traits;
        let is_other = |u: usize| matches!(position.units[u].arrives, Arrives::Becomes);
        let counts = |t: &Traits, u: usize| match t.summons_of {
            None => true,
            Some(Watched::Card(id)) => position.units[u].id == id,
            Some(Watched::Race(race)) => position.units[u].race == Some(race),
            Some(Watched::Weak(most)) => position.units[u].base.atk <= most,
            Some(Watched::Opens) => matches!(position.units[u].arrives, Arrives::Played { kind, .. } if position.kinds[kind].rule.seems_to_open),
        };
        let (mut cheered, mut later) = (Sum::default(), Sum::default());
        if traits.by_summons != Buff::default() {
            let watches = m.and([seen.own[u], !s.silenced[u]]);
            // They gain nothing before a new minion has done all that it does. For ours that makes no difference: they only
            // gain attack.
            let is_late = |v: usize| is_left(position, v) || traits.jealous;
            let summoned = sum((0..units).filter(|&v| !is_late(v) && !is_other(v) && counts(traits, v)).map(|v| c.arrives[v]));
            cheered = m.when(watches, &summoned);
            let left =
                (0..units).filter(|&v| is_late(v) && !is_other(v) && (position.units[v].mine == unit.mine) != traits.jealous && counts(traits, v));
            let watches = m.and([s.live[u], live[u], !silenced[u]]);
            later = m.when(watches, &sum(left.map(|v| c.arrives[v])));
        }
        (cheered, later)
    }

    /// Whether it is on the board once the command is done, and whether it has died of that.
    fn stands(&mut self, now: &Now, c: &mut Changes, u: usize, hush: Lit, left: &Sum, is_touched: bool) -> (Lit, Lit) {
        let &Now { s, live, .. } = now;
        let position = self.position;
        let m = &mut self.model;
        let (unit, traits) = (&position.units[u], &position.units[u].traits);
        let arrives = if is_left(position, u) { FALSE } else { c.arrives[u] };
        // A silenced wall is taken away, which is no death, unless it only lived by the health that it was given.
        let gone = if traits.wall { hush } else { FALSE };
        let spent = if gone == FALSE { FALSE } else { m.is_at_least(&(s.max_hp[u].clone() - s.hp[u].clone()), unit.base.hp) };
        c.killed[u].push(gone);
        let killed = m.or(c.killed[u].iter().copied());
        let stands = if s.live[u] == FALSE && arrives == FALSE {
            FALSE
        } else if !is_touched || u == position.general && live[u] == TRUE {
            live[u]
        } else {
            m.lit()
        };
        m.any([!killed, !stands]);
        m.at_most(left, 0, &[s.live[u], !stands, !killed]);
        m.at_least(left, 1, &[s.live[u], stands]);
        m.implies(&[stands], [s.live[u], arrives]);
        m.implies(&[arrives], [stands]);
        m.implies(&[arrives], [!s.live[u]]);
        let stays = m.or([!gone, spent]);
        let leaves = m.or(c.leaves[u].iter().copied());
        let died = m.and([s.live[u], !stands, stays, !leaves]);
        (stands, died)
    }

    /// Its health then, if `left` is what the command leaves of it. What it comes with is given apart if no death can touch it.
    fn health(&mut self, now: &Now, c: &Changes, u: usize, left: Sum, is_touched: bool) -> (Sum, Option<(Lit, Sum)>) {
        let s = now.s;
        let position = self.position;
        let m = &mut self.model;
        let unit = &position.units[u];
        let arrives = if is_left(position, u) { FALSE } else { c.arrives[u] };
        let hp = if is_left(position, u) && c.arrives[u] != FALSE {
            // It comes in the rounds.
            let base = m.when(c.arrives[u], &unit.base.hp.into());
            let stays = m.when(!c.arrives[u], &left);
            base + stays
        } else if arrives == FALSE {
            left
        } else {
            let arriving = match unit.arrives {
                Arrives::CopyOf { .. } | Arrives::CloneOf { .. } => of_its_like(m, &c.like[u], &s.hp),
                Arrives::Played { kind, .. } => {
                    Sum::from(unit.base.hp) - now.tolls[kind].clone() - Sum::from(s.flash) * FLASH
                        + s.blessed.clone() * BLESSING.hp
                        + c.fed[u].clone()
                }
                Arrives::Summoned { .. } | Arrives::InFrontOf { .. } => Sum::from(unit.base.hp) + s.blessed.clone() * BLESSING.hp,
                _ => unit.base.hp.into(),
            };
            if is_touched {
                let ranges = [&left, &arriving].map(|sum| m.range(sum));
                let either = m.int(ranges[0].0.min(ranges[1].0), ranges[0].1.max(ranges[1].1));
                m.equal(either.clone(), left, &[!arrives]);
                m.equal(either.clone(), arriving, &[arrives]);
                either
            } else {
                return (left, Some((arrives, arriving)));
            }
        };
        (hp, None)
    }

    /// Everything that comes of who has died.
    fn rounds(&mut self, now: &Now, c: &Changes, all: Vec<phases::Unit<Model>>, kills: Vec<(usize, usize, Lit)>) -> End<Model> {
        let &Now { s, step, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let curses = usize::from(s.cursed.iter().any(|&lit| lit != FALSE)); // only one: see Position::check_mixtures()
        // Units are told of as they came to the board, but whoever attacks comes last.
        let attackers = step.attacks.clone();
        let before: phases::Before<Model> = Box::new(move |_, a, b| if a < b { !attackers[a] } else { attackers[b] });
        let order = (0..units).collect();
        // Of those that are held back there is one at most on each side: see Position::check_mixtures().
        // Holding them back makes no difference if nothing can happen between two deaths or between a death and those who watch.
        let two = position.kinds.iter().any(|copies| copies.rule.kills_twice());
        let matters = two || all.iter().flat_map(|unit| &unit.abilities).any(|ability| ability.when == When::Dies);
        let [held, ends] = [c.held, c.ends].map(|is| if matters { is } else { FALSE });
        phases::play(m, Start { units: all, order, before: Some(before), kills, held, two, ends, rounds: 1 + curses })
    }

    /// Whoever grows as it or its General is hurt.
    fn avenge(&mut self, now: &Now, end: &End<Model>, blows: &[Sum], damage: &[Sum], told: &mut [Told]) {
        let &Now { live, ref silenced, .. } = now;
        let position = self.position;
        let m = &mut self.model;
        for (u, unit) in position.units.iter().enumerate() {
            let (t, general) = (&unit.traits, if unit.mine { position.general } else { position.enemy });
            if !(t.avenges() || t.by_hits > 0) {
                continue;
            }
            let mut gains = Sum::default();
            if t.by_wounds > 0 {
                gains += (blows[general].clone() + end.hits[general].clone()) * t.by_wounds;
            }
            if t.rages {
                gains += damage[general].clone() + end.damage[general].clone();
            }
            if t.by_hits > 0 {
                gains += (blows[u].clone() + end.hits[u].clone()) * t.by_hits;
            }
            // Once their General is dead it makes no difference, and it could be more than the most they can have.
            let watches = m.and([live[u], !silenced[u], end.alive[general]]);
            told[u].later[0] += m.when(watches, &gains);
        }
    }

    /// The creep of each kind, with what the dead leave. `at_once` has those who die of the command itself.
    fn creep(&mut self, now: &Now, c: &Changes, end: &End<Model>, at_once: &[Lit]) -> Vec<[Lit; TILES]> {
        let &Now { s, seen, step, dispelled, ref silenced, .. } = now;
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let mut comes: Vec<[Lit; TILES]> = Vec::new();
        for (creep, spread) in position.creeps.iter().zip(&c.spread) {
            comes.push(std::array::from_fn(|p| {
                let leavers = (0..units).filter(|&u| position.units[u].traits.leaves == Some(creep.id) && s.on[u][p] != FALSE);
                let mut left: Vec<Lit> = leavers.map(|u| m.and([end.died[u], s.on[u][p], !silenced[u]])).collect();
                // Only one of ours attacks, and theirs can't do this: see Position::read(). Whoever survives the blow and then dies of
                // another death wasn't killed by it.
                for u in (0..units).filter(|&u| position.units[u].traits.fells == Some(creep.id) && step.attacks[u] != FALSE) {
                    for v in (0..units).filter(|&v| !position.units[v].general && seen.foe[v] != FALSE && s.on[v][p] != FALSE) {
                        let struck = c.struck.get(v).copied().unwrap_or(FALSE);
                        left.push(m.and([step.attacks[u], !silenced[u], struck, at_once[v], s.on[v][p]]));
                    }
                }
                m.or(left.into_iter().chain(spread[p].iter().copied()))
            }));
        }
        let creep = (0..comes.len()).map(|kind| {
            std::array::from_fn(|p| {
                // Another kind takes its place.
                let others = (0..comes.len()).filter(|&other| other != kind).map(|other| !comes[other][p]);
                let kept: Vec<Lit> = others.chain([s.creep[kind][p], !dispelled[p]]).collect();
                let kept = m.and(kept);
                m.or([comes[kind][p], kept])
            })
        });
        creep.collect()
    }

    /// Whoever counts Shadow Creep.
    fn shade(&mut self, now: &Now, creep: &[[Lit; TILES]], told: &mut [Told]) {
        let &Now { s, live, ref silenced, .. } = now;
        let position = self.position;
        let m = &mut self.model;
        // Nothing takes any of it away then: see Position::check_mixtures().
        for (u, unit) in position.units.iter().enumerate() {
            let Some(kind) = unit.traits.shades.and_then(|id| position.creeps.iter().position(|creep| creep.id == id)).filter(|_| unit.mine) else {
                continue;
            };
            let count = |tiles: &[Lit; TILES]| sum(tiles.iter().copied());
            let [was, is] = [m.named(count(&s.creep[kind])), m.named(count(&creep[kind]))];
            // What was there as it came has counted from the start: see play().
            let counts = m.and([live[u], !silenced[u]]);
            let more = m.when(counts, &(is - was));
            told[u].later[0] += more.clone();
            told[u].later[1] += more;
        }
    }

    /// The numbers of everybody at the end of the step.
    fn settle(&mut self, now: &Now, end: &End<Model>, told: Vec<Told>) -> Numbers {
        let &Now { s, live, .. } = now;
        let position = self.position;
        let m = &mut self.model;
        let (mut hp, mut max_hp, mut atk) = (Vec::new(), Vec::new(), Vec::new());
        let mut reaped = s.reaped.clone();
        for ((u, unit), told) in position.units.iter().enumerate().zip(told) {
            let is = end.alive[u];
            m.any([!is, live[u]]);
            // Whoever is left by another comes too late if the game is over by then, which makes no difference any more.
            let late = if is_left(position, u) { end.over } else { FALSE };
            m.any([is, !live[u], late]);
            let [mut more_atk, more_hp] = end.grown[u].clone();
            if let Some(side) = [position.general, position.enemy].iter().position(|&general| general == u) {
                // A General grows only by an artifact then: see Position::check_mixtures().
                let worn = [&position.worn, &position.theirs][side];
                if let Some(worn) = worn.iter().find(|worn| worn.gives.reaps > 0) {
                    let most = worn.reaped + position.units.len() as i64 * worn.gives.reaps;
                    let now = m.int(0, most);
                    m.equal(now.clone(), s.reaped[side].clone() + std::mem::take(&mut more_atk), &[]);
                    reaped[side] = now;
                }
            }
            let [later_atk, later_hp] = told.later;
            let last = end.hp[u].clone() + later_hp.clone();
            hp.push(if last == s.hp[u] && live[u] == s.live[u] && told.direct.is_none() {
                last
            } else if live[u] == FALSE {
                0.into()
            } else {
                let now = m.int(0, unit.most_hp);
                if let Some((arrives, arriving)) = told.direct {
                    m.equal(now.clone(), last, &[live[u], !arrives]);
                    m.equal(now.clone(), arriving + later_hp.clone(), &[arrives]);
                } else {
                    m.equal(now.clone(), last, &[live[u]]);
                }
                m.equal(now.clone(), 0, &[!live[u]]);
                m.at_least(&now, 1, &[live[u]]);
                now
            });
            let mut grow = |before: &Sum, more: Sum, most: i64| {
                let all = before.clone() + more;
                let (least, more) = m.range(&all);
                if all.terms_are_few() {
                    return all;
                }
                // Whoever dies of losing health can have less than none.
                let now = m.int(least.min(0), most.min(more).max(least));
                m.equal(now.clone(), all, &[]);
                now
            };
            max_hp.push(grow(&told.max_hp, more_hp + later_hp, unit.most_hp));
            atk.push(grow(&told.atk, more_atk + later_atk, unit.most_atk));
        }
        Numbers { hp, max_hp, atk, reaped }
    }
}
