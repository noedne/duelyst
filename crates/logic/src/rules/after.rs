//! The state after a step: where everybody is, who has died and what that does, and what is left of everything.

use super::*;
use crate::phases::{self, Ability, Start, What, When};

/// What comes of the deaths in a step.
struct Deaths {
    died: Vec<Lit>,
    /// A General dies, but not of what the command does itself: only of what comes of that.
    late: Lit,
    /// Whether there was damage to the enemy General, even if all of it is absorbed or something else kept it out.
    hits_shield: Lit,
    /// All damage of the step, with what the deaths add.
    damage: Vec<Sum>,
    /// How often our General is hurt by deaths, each time by itself.
    hits: Sum,
    /// How often the enemy General is hurt, also by the command itself. Only if it can have an artifact.
    their_hits: Sum,
    /// All the damage that deaths do to ours.
    grief: Sum,
    creep: Vec<[Lit; TILES]>,
    /// How often anyone is hurt. Only if that matters.
    wounds: Sum,
    /// Whoever was silenced before or in this step.
    silenced: Vec<Lit>,
}
/// Health and attack.
struct Numbers {
    hp: Vec<Sum>,
    max_hp: Vec<Sum>,
    atk: Vec<Sum>,
    reaped: [Sum; 2],
}

/// Whether it does no damage to Generals, not even by an ability.
pub(super) fn harmless(m: &mut Model, s: &State, c: &Changes, u: usize) -> Lit {
    m.or(c.harmless[u].iter().copied().chain([s.harmless[u]]))
}

/// Whether it arrives in this step as a copy of a unit of which this is true.
fn copied(m: &mut Model, c: &Changes, u: usize, of: &[Lit]) -> Lit {
    let each: Vec<Lit> = c.like[u].iter().map(|&(like, is)| m.and([is, of[like]])).collect();
    m.or(each)
}
/// What is true of the one that it is a copy of. If it isn't one now, this means nothing.
fn of_its_like(m: &mut Model, like: &[(usize, Lit)], all: &[Sum]) -> Sum {
    if let [(only, _)] = like {
        return all[*only].clone();
    }
    let ranges: Vec<(i64, i64)> = like.iter().map(|&(v, _)| m.range(&all[v])).collect();
    let low = ranges.iter().map(|range| range.0).min().unwrap_or(0);
    let now = m.int(low, ranges.iter().map(|range| range.1).max().unwrap_or(0));
    for &(v, is) in like {
        m.equal(now.clone(), all[v].clone(), &[is]);
    }
    let none: Vec<Lit> = like.iter().map(|&(_, is)| !is).collect();
    m.equal(now.clone(), low, &none);
    now
}

impl Game<'_> {
    pub(super) fn after(&mut self, s: &State, seen: &Seen, step: &Step, live: Vec<Lit>, mut c: Changes) -> State {
        let (position, units) = (self.position, self.count());
        let aim_used = self.model.or(c.aim_used.iter().copied());
        if aim_used != FALSE {
            self.model.exactly_one(step.aim.into_iter().chain([!aim_used]));
        }
        let dispelled: Vec<Lit> = c.dispelled.iter().map(|lits| self.model.or(lits.iter().copied())).collect();
        for u in 0..units {
            let each: Vec<Lit> = (0..TILES).map(|p| self.model.and([s.on[u][p], dispelled[p]])).collect();
            self.goes_by_silence(s, u, &each, &mut c);
            c.silenced[u].extend(each.into_iter().filter(|&lit| lit != FALSE));
        }
        self.eggs(s, &mut c);
        self.renew(&mut c);
        self.transformed(s, &mut c);
        self.those_left(s, &live, &mut c);
        self.summoned_generals(s, &live, &mut c);
        self.bless(s, &mut c);
        self.mend(s, &mut c);
        self.burns(s, seen, &live, &mut c);
        let bursts = self.bursts(s, seen);
        // Whether this has just happened is only known after `deaths`.
        let can_jump = position.is_plain();
        let jumps = |unit: &Unit| can_jump && unit.traits.jumps;
        let adrift: Vec<Lit> = position.units.iter().map(|unit| if jumps(unit) { self.model.lit() } else { FALSE }).collect();
        let on = self.places(s, seen, step, &live, &adrift, &c);
        let (deaths, Numbers { hp, max_hp, atk, reaped }) = self.deaths(s, seen, step, &live, bursts, &dispelled, &mut c);
        for u in (0..units).filter(|&u| adrift[u] != FALSE) {
            let m = &mut self.model;
            let hurt = m.is_at_least(&deaths.damage[u], 1);
            let jumps = m.and([hurt, !deaths.silenced[u]]);
            let away = m.or([jumps, s.adrift[u]]);
            m.any([!adrift[u], away]);
            m.any([!adrift[u], live[u]]);
            m.any([adrift[u], !away, !live[u]]);
        }
        let sides: Vec<Lit> = c.sides.iter().map(|lits| self.model.or(lits.iter().copied())).collect();
        let mine = self.mine(s, &sides);
        let moved = self.spent(&s.moved, &step.moves, s, step, &sides, &deaths.silenced, &c);
        let attacked = self.spent(&s.attacked, &step.attacks, s, step, &sides, &deaths.silenced, &c);
        let again = self.again(s, step, &c);
        let blast = self.gained(&s.blast, &c.blast, &c);
        let flying = self.gained(&s.flying, &c.flying, &c);
        let provokes = self.gained(&s.provokes, &c.provokes, &c);
        let frenzy = self.gained(&s.frenzy, &c.frenzy, &c);
        let deadly = self.gained(&s.deadly, &c.deadly, &c);
        let bonded = self.gained(&s.bonded, &c.bonded, &c);
        let unafraid = self.gained(&s.unafraid, &c.unafraid, &c);
        let immune = self.gained(&s.immune, &c.immune, &c);
        let scholar = self.scholars(s, &c);
        let grows = self.gained(&s.grows, &c.grows, &c);
        let warded = self.gained(&s.warded, &c.warded, &c);
        let hasty = self.gained(&s.hasty, &c.hasty, &c);
        let spurs = self.gained(&s.spurs, &vec![Vec::new(); units], &c);
        let spurs = spurs.iter().zip(&c.spurred).map(|(&spurs, used)| {
            let used = self.model.or(used.iter().copied());
            self.model.and([spurs, !used])
        });
        let spurs = spurs.collect();
        let parts = self.parts(s, &deaths);
        let removable = self.gained(&s.cursed, &c.cursed, &c);
        let stunned = self.gained(&s.stunned, &c.stunned, &c);
        // Silence doesn't take these away, and they aren't copied.
        let mut kept = |before: &[Lit], now: &[Vec<Lit>]| -> Vec<Lit> {
            before.iter().zip(now).map(|(&before, now)| self.model.or(now.iter().copied().chain([before]))).collect()
        };
        let doubles = kept(&s.doubles, &c.doubles);
        let harmless = kept(&s.harmless, &c.harmless);
        let cursed = if position.curse.stays { kept(&s.cursed, &c.cursed) } else { removable };
        // But an egg, and what hatches from one, is another card.
        let harmless = harmless.into_iter().enumerate().map(|(u, is)| self.model.and([is, !c.lays[u], !c.hatches[u], !c.renews[u]])).collect();
        let silenced = (0..units)
            .map(|u| {
                let from = copied(&mut self.model, &c, u, &deaths.silenced);
                let is = self.model.or([deaths.silenced[u], from]);
                self.model.and([is, !c.hatches[u], !c.renews[u]])
            })
            .collect();
        // Before this step adds to those that are in one.
        let duds = (0..units)
            .map(|u| {
                let hush = self.model.and([deaths.silenced[u], c.hushes_eggs[u]]);
                self.model.or([s.duds[u], hush])
            })
            .collect();
        let eggs = (0..units)
            .map(|u| {
                let is = self.model.or([s.eggs[u], c.lays[u], c.comes_in_egg[u]]);
                self.model.and([is, !c.hatches[u]])
            })
            .collect();
        let waiting = (0..units).map(|u| self.model.and([s.waiting[u], !c.arrives[u], !c.stillborn[u]])).collect();
        let durability = self.durability(s, step, &deaths, &c);
        let theirs = self.wear(s, &deaths, c.strips);
        let (lost, risk) = self.lost(s, step, &on, &live, &deaths, &c);
        self.collect(s, &mut c);
        let (hand, drawn) = self.hand(s, step, &c);
        let (cost, fresh) = self.cost(s, seen, step);
        let (tiles, mana) = self.mana(s, step, cost, &on, &mine, &dispelled, &c);
        let flash = self.flash(s, step);
        let thrift = self.thrift(s, step);
        let discount = self.discount(s, step);
        let blessed = self.blessed(s, step);
        let shield = self.model.and([s.shield, !deaths.hits_shield]);
        let last = self.last(s, step);
        let used = std::array::from_fn(|p| {
            let taken = position.mana_tiles.iter().zip(s.tiles.iter().zip(&tiles)).filter(|(tile, _)| **tile == p);
            let taken: Vec<Lit> = taken.map(|(_, (&before, &now))| self.model.and([before, !now])).collect();
            let is = self.model.or(taken.into_iter().chain([s.used[p]]));
            self.model.and([is, !dispelled[p]])
        });
        let wounds = if position.counts_hits() {
            let most = position.hits + position.most_steps() as i64 * position.most_hits_at_once();
            let now = self.model.int(0, most);
            self.model.equal(now.clone(), s.wounds.clone() + deaths.wounds.clone(), &[]);
            now
        } else {
            s.wounds.clone()
        };
        let creep = deaths.creep;
        let unsure: Vec<Lit> = (0..units)
            .map(|u| {
                let is = self.model.or([s.unsure[u], c.unsure[u]]);
                self.model.and([is, live[u]])
            })
            .collect();
        let are_there = self.model.or(unsure.iter().copied());
        let maybe = std::array::from_fn(|p| {
            let either = self.model.or([s.maybe[p], c.maybe[p]]);
            self.model.and([either, are_there])
        });
        State {
            on,
            live,
            adrift,
            mine,
            hp,
            max_hp,
            atk,
            moved,
            attacked,
            blast,
            flying,
            provokes,
            frenzy,
            deadly,
            bonded,
            unafraid,
            immune,
            silenced,
            eggs,
            duds,
            scholar,
            grows,
            cursed,
            stunned,
            doubles,
            harmless,
            again,
            fresh,
            warded,
            spurs,
            hasty,
            parts,
            waiting,
            hand,
            drawn,
            mana,
            tiles,
            used,
            creep,
            durability,
            maybe,
            unsure,
            wounds,
            lost,
            risk,
            theirs,
            reaped,
            shield,
            flash,
            thrift,
            discount,
            blessed,
            last,
        }
    }

    /// The parts of MECHAZ0R that the enemy has got.
    fn parts(&mut self, s: &State, deaths: &Deaths) -> Sum {
        let m = &mut self.model;
        let mut more = Sum::default();
        for (u, unit) in self.position.units.iter().enumerate().filter(|(_, unit)| !unit.mine && unit.traits.parts > 0) {
            more += Sum::from(m.and([deaths.died[u], !deaths.silenced[u]])) * unit.traits.parts;
        }
        if more == 0.into() {
            return s.parts.clone();
        }
        // Never enough for two: see Position::check_mixtures().
        let now = m.int(0, 2 * PARTS - 1);
        m.equal(now.clone(), s.parts.clone() + more, &[]);
        now
    }

    /// Which spell was the last one, if that matters.
    fn last(&mut self, s: &State, step: &Step) -> Vec<Lit> {
        let position = self.position;
        if !position.retrieves() {
            return s.last.clone();
        }
        let m = &mut self.model;
        let is_spell = |kind: usize| position.kinds[kind].rule.is_spell();
        let casts = m.or((0..step.plays.len()).filter(|&kind| is_spell(kind)).map(|kind| step.plays[kind]));
        let each = (0..step.plays.len()).map(|kind| {
            let kept = m.and([s.last[kind], !casts]);
            if is_spell(kind) { m.or([kept, step.plays[kind]]) } else { FALSE }
        });
        each.collect()
    }

    /// Each new minion of ours gets something, but for the one that brings that and those in the place of another. No other way to
    /// arrive is known with it: see Position::check_mixtures().
    fn bless(&mut self, s: &State, c: &mut Changes) {
        if s.blessed == 0.into() {
            return;
        }
        let is_new = |unit: &Unit| unit.mine && !matches!(unit.arrives, Arrives::Already | Arrives::Becomes);
        for (u, _) in self.position.units.iter().enumerate().filter(|(_, unit)| is_new(unit)) {
            let m = &mut self.model;
            let times = m.when(c.arrives[u], &s.blessed);
            c.atk[u] += times.clone() * BLESSING.atk;
            c.hp[u] += times.clone() * BLESSING.hp;
            c.provokes[u].push(m.is_at_least(&times, 1));
        }
    }
    fn blessed(&mut self, s: &State, step: &Step) -> Sum {
        let brings = self.position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.gambit == Some(Gambit::Bless));
        let brings = sum(brings.map(|(_, &play)| play));
        if brings == 0.into() { s.blessed.clone() } else { self.model.named(s.blessed.clone() + brings) }
    }

    /// The next spell uses it up, even one that brings it again. Silencing our General doesn't.
    fn thrift(&mut self, s: &State, step: &Step) -> Lit {
        let position = self.position;
        if !position.can_thrift() {
            return FALSE;
        }
        let brings = position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.does().any(|does| matches!(does, Does::Thrift { .. })));
        let brings: Vec<Lit> = brings.map(|(_, &play)| play).collect();
        let uses: Vec<Lit> = (0..step.plays.len()).filter(|&kind| position.is_thrifty(kind)).map(|kind| step.plays[kind]).collect();
        let m = &mut self.model;
        let uses = m.or(uses);
        let kept = m.and([s.thrift, !uses]);
        m.or(brings.into_iter().chain([kept]))
    }

    /// Only a minion from the hand uses it up, even one that costs nothing. Silencing our General doesn't.
    fn discount(&mut self, s: &State, step: &Step) -> Sum {
        let position = self.position;
        let most = position.most_discount();
        if most == 0 {
            return Sum::default();
        }
        let kinds = || position.kinds.iter().zip(&step.plays);
        let brings = kinds().flat_map(|(copies, &play)| copies.rule.does().map(move |does| (does, play)));
        let brings = sum(brings.filter_map(|(does, play)| if let Does::Discount(less) = does { Some(Sum::from(play) * *less) } else { None }));
        let m = &mut self.model;
        let uses = m.or(kinds().filter(|(copies, _)| copies.rule.is_unit).map(|(_, &play)| play));
        let kept = m.when(!uses, &s.discount);
        let now = m.int(0, most);
        m.equal(now.clone(), kept + brings, &[]);
        now
    }

    /// Any card from the hand uses it up, but for the one that brings it. Silencing our General doesn't.
    fn flash(&mut self, s: &State, step: &Step) -> Lit {
        let position = self.position;
        if !position.can_flash() {
            return FALSE;
        }
        let m = &mut self.model;
        let kinds = || position.kinds.iter().zip(&step.plays).enumerate();
        let brings = m.or(kinds().filter(|(_, (copies, _))| copies.rule.does().any(|does| *does == Does::Flash)).map(|(_, (_, &play))| play));
        let uses = m.or(kinds().filter(|(kind, _)| position.bloodbound != Some(*kind)).map(|(_, (_, &play))| play));
        let kept = m.and([s.flash, !uses]);
        m.or([brings, kept])
    }

    /// In whose place a unit can come that a card brings there, and what says so.
    fn makes_way(&mut self, new: usize, s: &State, c: &Changes) -> Vec<(usize, Lit)> {
        let units = &self.position.units;
        let lits = match units[new].arrives {
            Arrives::Becomes => &c.becomes,
            Arrives::Taken => &c.taken,
            _ => return Vec::new(),
        };
        let m = &mut self.model;
        let each = (0..units.len()).filter(|&u| u != new).flat_map(|u| lits[u].iter().map(move |&lit| (u, lit)));
        let each = each.map(|(u, lit)| match units[new].arrives {
            // None of ours goes over to them then: see Position::check_mixtures().
            Arrives::Taken => (u, if !units[u].mine && units[u].id == units[new].id { lit } else { FALSE }),
            _ => (u, m.and([lit, if units[new].mine { s.mine[u] } else { !s.mine[u] }])),
        });
        each.filter(|(_, lit)| *lit != FALSE).collect()
    }

    /// Whoever is put in an egg loses all that it has, and so does an egg that hatches. What hatches is as its card says, and ready.
    fn eggs(&mut self, s: &State, c: &mut Changes) {
        for (u, unit) in self.position.units.iter().enumerate() {
            let m = &mut self.model;
            if c.eggs[u].is_empty() {
                continue;
            }
            let is = m.or(c.eggs[u].iter().copied());
            (c.lays[u], c.hatches[u]) = (m.and([is, !s.eggs[u]]), m.and([is, s.eggs[u]]));
            c.silenced[u].push(is);
            let hatches = c.hatches[u];
            if !unit.hatches || is_egg(unit.id) {
                c.unknown.push(if is_egg(unit.id) { is } else { hatches });
            }
            let t = &unit.traits;
            let gets = [
                (t.provoke, &mut c.provokes[u]),
                (t.frenzy, &mut c.frenzy[u]),
                (t.blast, &mut c.blast[u]),
                (t.flying, &mut c.flying[u]),
                (t.warded, &mut c.warded[u]),
            ];
            gets.into_iter().filter(|(has, _)| *has).for_each(|(_, given)| given.push(hatches));
        }
    }

    /// Whoever is renewed loses all that it has and isn't silenced any more. What its card says is given to it once more.
    fn renew(&mut self, c: &mut Changes) {
        for (u, unit) in self.position.units.iter().enumerate() {
            let is = self.model.or(c.renewed[u].iter().copied());
            if is == FALSE {
                continue;
            }
            c.renews[u] = is;
            c.silenced[u].push(is);
            let Some(Renewed { provoke, frenzy, blast, flying, warded }) = unit.renewed else {
                c.unknown.push(is);
                continue;
            };
            let gets = [
                (provoke, &mut c.provokes[u]),
                (frenzy, &mut c.frenzy[u]),
                (blast, &mut c.blast[u]),
                (flying, &mut c.flying[u]),
                (warded, &mut c.warded[u]),
            ];
            gets.into_iter().filter(|(has, _)| *has).for_each(|(_, given)| given.push(is));
        }
    }

    /// Whoever is transformed goes, and another is there. So it is for those that come back on our side.
    fn transformed(&mut self, s: &State, c: &mut Changes) {
        let units = &self.position.units;
        let is_same = |u: usize, v: usize| units[u].arrives == units[v].arrives && units[u].mine == units[v].mine && units[u].id == units[v].id;
        for new in (0..units.len()).filter(|&u| matches!(units[u].arrives, Arrives::Becomes | Arrives::Taken)) {
            let comes: Vec<Lit> = self.makes_way(new, s, c).into_iter().map(|(_, lit)| lit).collect();
            // Those that are the same are used in order.
            let before = (0..new).rev().find(|&other| is_same(other, new)).map_or(TRUE, |other| !s.waiting[other]);
            let comes = self.model.or(comes);
            c.arrives[new] = self.model.and([comes, s.waiting[new], before]);
        }
        // An egg that is taken is still one, with the same in it.
        for new in (0..units.len()).filter(|&u| units[u].arrives == Arrives::Taken) {
            let from: Vec<Lit> = self.makes_way(new, s, c).into_iter().map(|(u, lit)| self.model.and([lit, s.eggs[u]])).collect();
            let from = self.model.or(from);
            c.comes_in_egg[new] = self.model.and([from, c.arrives[new]]);
            c.silenced[new].push(c.comes_in_egg[new]);
            self.spur_taken(new, s, c);
        }
    }

    /// A unit that comes back on our side is also made ready by one of ours next to it: see `spur`. The minion that brings it is there first.
    fn spur_taken(&mut self, new: usize, s: &State, c: &mut Changes) {
        for v in (0..self.count()).filter(|&v| s.spurs[v] != FALSE && self.position.units[v].mine) {
            for (from, lit) in self.makes_way(new, s, c) {
                let near = self.next_to(s, &mut HashMap::new(), from, v);
                let m = &mut self.model;
                let used = m.or(c.spurred[v].iter().copied());
                let ready = m.and([lit, near, c.arrives[new], s.live[v], s.mine[v], s.spurs[v], !used]);
                c.spurred[v].push(ready);
                c.ready[new].push(ready);
                c.hasty[new].push(ready);
                c.harmless[new].push(ready);
            }
        }
    }

    /// A unit comes where another dies, unless that one is silenced.
    fn those_left(&mut self, s: &State, live: &[Lit], c: &mut Changes) {
        for (new, unit) in self.position.units.iter().enumerate() {
            if let Arrives::LeftBy { unit: u } = unit.arrives
                && self.position.units[u].traits.leaves_unit.is_some()
            {
                let hush = self.model.or(c.silenced[u].iter().chain(&c.leaves[u]).copied());
                c.arrives[new] = self.model.and([s.live[u], !live[u], !s.silenced[u], !hush]);
            }
        }
    }

    /// A General goes where a unit of the other side dies that brings it there. There is only one: see Position::check_mixtures().
    fn summoned_generals(&mut self, s: &State, live: &[Lit], c: &mut Changes) {
        let position = self.position;
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.traits.teleports) {
            let general = if unit.mine { position.enemy } else { position.general };
            let hush = self.model.or(c.silenced[u].iter().chain(&c.leaves[u]).copied());
            let goes = self.model.and([s.live[u], !live[u], !s.silenced[u], !hush, live[general]]);
            if goes != FALSE {
                c.takes_place.push((general, u, goes));
            }
        }
    }

    /// Whether the damage of the command itself kills the enemy General.
    fn wins_at_once(&mut self, s: &State, c: &Changes) -> Lit {
        let enemy = self.position.enemy;
        let m = &mut self.model;
        let mut left = s.hp[enemy].clone() + c.hp[enemy].clone() + c.healing[enemy].clone() - c.damage[enemy].clone();
        for (worn, durability) in self.position.theirs.iter().zip(&s.theirs).filter(|(worn, _)| worn.gives.absorbs > 0) {
            let works = m.is_at_least(durability, 1);
            left += Sum::from(m.and([works, s.shield])) * worn.gives.absorbs;
        }
        let hush = m.or(c.silenced[enemy].iter().copied());
        let immune = m.and([s.immune[enemy], !hush]);
        let stands = m.is_at_least(&left, 1);
        m.and([!stands, !immune])
    }

    /// Healing for our General that comes after the damage of the same card. Nothing heals it once that has killed it.
    fn mend(&mut self, s: &State, c: &mut Changes) {
        if c.mending == 0.into() {
            return;
        }
        let general = self.position.general;
        let m = &mut self.model;
        let hush = m.or(c.silenced[general].iter().copied());
        let immune = m.and([s.immune[general], !hush]);
        let hurt = m.when(!immune, &c.damage[general]);
        let now = s.hp[general].clone() + c.healing[general].clone() - hurt;
        let lives = m.is_at_least(&now, 1);
        let healed = m.min(&[s.max_hp[general].clone() - now, c.mending.clone()]);
        let healed = m.when(lives, &healed);
        c.healed += m.is_at_least(&healed, 1);
        c.healing[general] += healed;
    }

    /// Whoever hurts the enemies next to it when someone is healed. It has to survive the step for that.
    fn burns(&mut self, s: &State, seen: &Seen, live: &[Lit], c: &mut Changes) {
        let units = &self.position.units;
        let healed = c.healed.clone();
        if healed == 0.into() {
            return;
        }
        // They do so once the command is done. If that has won the game, nobody hurts our General any more.
        let is_over = if units.iter().any(|unit| !unit.mine && unit.traits.burns > 0) { self.wins_at_once(s, c) } else { FALSE };
        // Who has died of the card's own damage before that healed.
        let icy = |v: usize| units[v].traits.chills == Some(Chills::WhoeverHurtsIt);
        let dead: Vec<Lit> = (0..units.len())
            .map(|v| {
                if c.mending == 0.into() || !icy(v) {
                    return FALSE;
                }
                let m = &mut self.model;
                let hush = m.or(c.silenced[v].iter().copied());
                let immune = m.and([s.immune[v], !hush]);
                let hurt = m.when(!immune, &c.damage[v]);
                !m.is_at_least(&(s.hp[v].clone() - hurt), 1)
            })
            .collect();
        for u in (0..units.len()).filter(|&u| units[u].traits.burns > 0) {
            for v in (0..units.len()).filter(|&v| units[v].mine != units[u].mine) {
                let near = self.next_to(s, &mut seen.joined.clone(), u, v);
                let spared = if units[v].general { harmless(&mut self.model, s, c, u) } else { FALSE };
                let late = if v == self.position.general { is_over } else { FALSE };
                let burns = self.model.and([near, live[u], !s.silenced[u], !spared, !late]);
                c.damage[v] += self.model.when(burns, &healed) * units[u].traits.burns;
                if icy(v) {
                    let hurts = self.model.is_at_least(&healed, 1);
                    // Not if it has died of what healed.
                    let killed = self.model.or(c.killed[v].iter().copied());
                    c.stunned[u].push(self.model.and([burns, hurts, !s.silenced[v], !killed, !dead[v]]));
                }
            }
        }
    }

    /// A cursed unit that dies hurts its neighbours: who hurts whom if it does.
    fn bursts(&mut self, s: &State, seen: &Seen) -> Vec<(usize, usize, Lit)> {
        let units = self.count();
        // Only one is ever cursed: see Position::check_mixtures().
        let mut bursts: Vec<(usize, usize, Lit)> = Vec::new();
        for u in (0..units).filter(|&u| s.cursed[u] != FALSE) {
            for v in (0..units).filter(|&v| v != u) {
                let m = &mut self.model;
                let (ours, theirs) = (m.and([s.mine[u], s.mine[v]]), m.and([!s.mine[u], !s.mine[v]]));
                let friends = m.or([ours, theirs]);
                if friends != FALSE {
                    let near = self.next_to(s, &mut seen.joined.clone(), u, v);
                    bursts.push((u, v, self.model.and([s.cursed[u], near, friends])));
                }
            }
        }
        bursts
    }

    /// Where everybody is.
    fn places(&mut self, s: &State, seen: &Seen, step: &Step, live: &[Lit], adrift: &[Lit], c: &Changes) -> Vec<[Lit; TILES]> {
        let (position, units) = (self.position, self.count());
        let ways: Vec<Vec<(usize, Lit)>> = (0..units).map(|u| self.makes_way(u, s, c)).collect();
        let m = &mut self.model;
        let spot_used = m.or(c.spot_used.iter().copied());
        if spot_used != FALSE {
            m.exactly_one(step.spot.into_iter().chain([!spot_used]));
        }

        for (nth, next) in step.next.iter().enumerate() {
            // Nowhere if none is played that brings so many.
            let used = m.or(c.summons.iter().filter(|(times, _)| *times > nth + 1).map(|(_, play)| *play));
            next.iter().for_each(|&lit| m.any([!lit, used]));
        }
        let goes: Vec<Lit> = c.goes.iter().map(|lits| m.or(lits.iter().copied())).collect();
        let someone = m.or(goes.iter().copied());
        m.exactly_one(step.to.into_iter().chain([!someone]));
        for p in 0..TILES {
            m.at_most(&(seen.taken[p].clone() + step.to[p]), 1, &[]);
            m.any([!step.to[p], !step.spot[p]]);
        }
        let mut on = Vec::new();
        for u in 0..units {
            let places: Vec<&(usize, usize, Lit)> = c.takes_place.iter().filter(|(who, _, _)| *who == u).collect();
            let swaps: Vec<&(usize, usize, Lit)> = c.swaps.iter().filter(|(_, other, _)| *other == u).collect();
            let swapped: Vec<&(usize, usize, Lit)> = c.swaps.iter().filter(|(new, _, _)| *new == u).collect();
            let can_shift = goes[u] != FALSE || !places.is_empty() || !swaps.is_empty() || c.turns != FALSE;
            let can_shift = can_shift && s.live[u] != FALSE;
            let arrives = c.arrives[u];
            let known: Vec<Tile> = (0..TILES).filter(|&p| s.on[u][p] != FALSE).collect();
            let place: [Lit; TILES] = if live[u] == FALSE {
                [FALSE; TILES]
            } else if can_shift || arrives != FALSE {
                std::array::from_fn(|_| m.lit())
            } else if let [only] = known[..]
                && adrift[u] == FALSE
            {
                std::array::from_fn(|p| if p == only { live[u] } else { FALSE })
            } else {
                std::array::from_fn(|p| if s.on[u][p] == FALSE { FALSE } else { m.lit() })
            };
            m.exactly_one(place.into_iter().chain([!live[u], adrift[u]]));
            let shifts: Vec<Lit> = places.iter().chain(&swaps).map(|(_, _, lit)| *lit).chain([goes[u], c.turns, adrift[u]]).collect();
            for p in 0..TILES {
                m.implies(&[s.on[u][p], live[u]], shifts.iter().copied().chain([place[p]]));
                m.implies(&[goes[u], step.to[p], live[u]], [place[p]]);
                for (_, other, swap) in &places {
                    m.implies(&[*swap, s.on[*other][p], live[u]], [place[p]]);
                }
                for (_, _, swap) in &swaps {
                    m.implies(&[*swap, step.spot[p]], [place[p]]);
                }
                for (_, other, swap) in &swapped {
                    m.implies(&[*swap, s.on[*other][p]], [place[p]]);
                }
                if c.turns != FALSE {
                    for centre in (0..TILES).filter(|&q| step.centre[q] != FALSE) {
                        m.implies(&[step.centre[centre], s.on[u][p], live[u]], [place[turned(centre, p)]]);
                    }
                }
                match position.units[u].arrives {
                    Arrives::Played { .. } | Arrives::CopyOf { .. } => {
                        m.implies(&[arrives, step.spot[p]], swapped.iter().map(|(_, _, swap)| *swap).chain([place[p]]));
                    }
                    Arrives::Summoned { nth } | Arrives::CloneOf { nth, .. } => {
                        let tile = if nth == 0 { step.spot[p] } else { step.next.get(nth - 1).map_or(FALSE, |next| next[p]) };
                        m.implies(&[arrives, tile], [place[p]]);
                    }
                    Arrives::InFrontOf { unit, .. } => {
                        if let Some(q) = beside(p, -1) {
                            m.implies(&[arrives, s.on[unit][p]], [place[q]]);
                        }
                    }
                    Arrives::Becomes | Arrives::Taken => {
                        for &(v, comes) in &ways[u] {
                            m.implies(&[arrives, comes, s.on[v][p]], [place[p]]);
                        }
                    }
                    Arrives::LeftBy { unit } => m.implies(&[arrives, s.on[unit][p]], [place[p]]),
                    Arrives::Beside | Arrives::Scattered { .. } => m.any([!arrives, !place[p], c.beside[p]]),
                    Arrives::Already => {}
                }
            }
            on.push(place);
        }
        for p in 0..TILES {
            m.at_most_one(on.iter().map(|place| place[p]));
        }
        on
    }

    /// Health and attack after the step, and who has died. What the command does itself is added up. What comes of that is for `phases`.
    #[allow(clippy::too_many_arguments)]
    fn deaths(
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

        // Each of ours that comes to the board, one by one, once it is there.
        // What such a minion does as it arrives comes first, and nobody hears of it once that has won the game.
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
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.stabs > 0) {
            // Also if it dies of that. Where someone else could be hit as well, the model doesn't follow it: see `lost`.
            if unit.traits.stabs_generals && position.is_plain() {
                let hurt = m.is_at_least(&damage[u], 1);
                let others = m.or((0..units).filter(|&v| v != position.enemy && !position.units[v].mine).map(|v| s.live[v]));
                let hits = m.and([hurt, !silenced[u], !others]);
                damage[position.enemy] += Sum::from(hits) * unit.traits.stabs;
            }
        }
        // One of the enemy's for a new one of ours, even if that dies as it arrives. What becomes a copy came as something else. The card that brings it does nothing else: see Position::check_mixtures().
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
        // Whoever is hurt by the command itself is so once, but for an attacker that several strike back: see Position::check_mixtures().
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
        // How often each is hurt by the command itself.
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
        damage[position.general] += stung.clone();

        // Abilities as data, one by one.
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
        let mut kills = Vec::new();
        if abilities.iter().flatten().any(|ability| ability.when == When::Kills) {
            for u in (0..units).filter(|&u| u != position.general && u != position.enemy) {
                let struck = c.struck.get(u).copied().unwrap_or(FALSE);
                kills.push((position.general, u, m.and([step.attacks[position.general], struck])));
                kills.push((position.enemy, u, m.and([step.attacks[u], c.enemy_answers])));
            }
        }
        // Whose health the rounds can change. For all others there is only what the command itself does.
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

        // The command's own effects.
        let is_left = |u: usize| matches!(position.units[u].arrives, Arrives::LeftBy { .. });
        let is_other = |u: usize| matches!(position.units[u].arrives, Arrives::Becomes);
        let counts = |t: &Traits, u: usize| match t.summons_of {
            None => true,
            Some(Watched::Card(id)) => position.units[u].id == id,
            Some(Watched::Race(race)) => position.units[u].race == Some(race),
            Some(Watched::Weak(most)) => position.units[u].base.atk <= most,
            Some(Watched::Opens) => matches!(position.units[u].arrives, Arrives::Played { kind, .. } if position.kinds[kind].rule.seems_to_open),
        };
        let (mut all, mut atks, mut laters): (Vec<phases::Unit<Model>>, _, _) = (Vec::new(), Vec::new(), Vec::new());
        // Each healing by a card is noticed once all else is done. Others are refused: see Position::check_mixtures().
        let healed = c.healed.clone();
        // Whoever comes to the board and isn't touched gets its health only once, at the end.
        let mut direct: Vec<Option<(Lit, Sum)>> = vec![None; units];
        for (u, unit) in position.units.iter().enumerate() {
            let (traits, hush) = (&unit.traits, hushes[u]);
            let arrives = if is_left(u) { FALSE } else { c.arrives[u] };
            let equal = m.or(c.equal[u].iter().copied());
            let (mut cheered, mut later) = (Sum::default(), Sum::default());
            if traits.by_summons != Buff::default() {
                let watches = m.and([seen.own[u], !s.silenced[u]]);
                // They gain nothing before a new minion has done all that it does. For ours that makes no difference: they only
                // gain attack.
                let is_late = |v: usize| is_left(v) || traits.jealous;
                let summoned = sum((0..units).filter(|&v| !is_late(v) && !is_other(v) && counts(traits, v)).map(|v| c.arrives[v]));
                cheered = m.when(watches, &summoned);
                let left = (0..units)
                    .filter(|&v| is_late(v) && !is_other(v) && (position.units[v].mine == unit.mine) != traits.jealous && counts(traits, v));
                let watches = m.and([s.live[u], live[u], !silenced[u]]);
                later = m.when(watches, &sum(left.map(|v| c.arrives[v])));
            }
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
            let does =
                phases::Command { gives_atk: given_atk, gives_hp: given_hp, silences: hush, heals: c.healing[u].clone(), hurts: damage[u].clone() };
            let mut now = phases::command(m, &before, [unit.base.atk, unit.base.hp], &does);
            if dud != FALSE {
                now.atk += Sum::from(dud) * -unit.base.atk;
                now.hp += Sum::from(dud) * (1 - unit.base.hp);
                now.max_hp += Sum::from(dud) * (1 - unit.base.hp);
            }
            let left = now.hp;

            // A silenced wall is taken away, which is no death, unless it only lived by the health that it was given.
            let gone = if traits.wall { hush } else { FALSE };
            let spent = if gone == FALSE { FALSE } else { m.is_at_least(&(s.max_hp[u].clone() - s.hp[u].clone()), unit.base.hp) };
            c.killed[u].push(gone);
            let killed = m.or(c.killed[u].iter().copied());
            let stands = if s.live[u] == FALSE && arrives == FALSE {
                FALSE
            } else if !touched[u] || u == position.general && live[u] == TRUE {
                live[u]
            } else {
                m.lit()
            };
            m.any([!killed, !stands]);
            m.at_most(&left, 0, &[s.live[u], !stands, !killed]);
            m.at_least(&left, 1, &[s.live[u], stands]);
            m.implies(&[stands], [s.live[u], arrives]);
            m.implies(&[arrives], [stands]);
            m.implies(&[arrives], [!s.live[u]]);
            let stays = m.or([!gone, spent]);
            let leaves = m.or(c.leaves[u].iter().copied());
            let died = m.and([s.live[u], !stands, stays, !leaves]);

            let hp = if is_left(u) && c.arrives[u] != FALSE {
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
                        Sum::from(unit.base.hp) - tolls[kind].clone() - Sum::from(s.flash) * FLASH
                            + s.blessed.clone() * BLESSING.hp
                            + c.fed[u].clone()
                    }
                    Arrives::Summoned { .. } | Arrives::InFrontOf { .. } => Sum::from(unit.base.hp) + s.blessed.clone() * BLESSING.hp,
                    _ => unit.base.hp.into(),
                };
                if touched[u] {
                    let ranges = [&left, &arriving].map(|sum| m.range(sum));
                    let now = m.int(ranges[0].0.min(ranges[1].0), ranges[0].1.max(ranges[1].1));
                    m.equal(now.clone(), left, &[!arrives]);
                    m.equal(now.clone(), arriving, &[arrives]);
                    now
                } else {
                    direct[u] = Some((arrives, arriving));
                    left
                }
            };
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
            let max_hp = as_copied(now.max_hp, &s.max_hp);
            atks.push(as_copied(now.atk, &s.atk));
            let mut last = [later.clone() * traits.by_summons.atk, later * traits.by_summons.hp];
            if traits.by_heals != Buff::default() && healed != 0.into() {
                let watches = m.and([s.live[u], live[u], !silenced[u]]);
                let times = m.when(watches, &healed);
                last[0] += times.clone() * traits.by_heals.atk;
                last[1] += times * traits.by_heals.hp;
            }
            laters.push(last);
            all.push(phases::Unit {
                mine: s.mine[u],
                hears_first: unit.hears_first,
                general: unit.general,
                abilities: std::mem::take(&mut abilities[u]),
                silenced: hush,
                immune: immune[u],
                // Whoever dies of a card with more than one part is told of it once the card is done, and by then has lost this.
                harmless: {
                    let is = harmless(m, s, c, u);
                    let is_told_late = m.and([c.ends, died]);
                    m.and([is, !is_told_late])
                },
                around: bursts.iter().filter(|burst| burst.0 == u).map(|&(_, v, near)| (v, near)).collect(),
                alive: stands,
                died,
                hp,
                max_hp,
            });
        }
        // Everything that comes of them.
        let max_hps: Vec<Sum> = all.iter().map(|unit| unit.max_hp.clone()).collect();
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
        let at_once: Vec<Lit> = all.iter().map(|unit| unit.died).collect();
        let fell = [position.general, position.enemy].map(|general| (general, all[general].died));
        let end = phases::play(m, Start { units: all, order, before: Some(before), kills, held, two, ends, rounds: 1 + curses });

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
            laters[u][0] += m.when(watches, &gains);
        }
        let died = end.died.clone();
        let mut comes: Vec<[Lit; TILES]> = Vec::new();
        for (creep, spread) in position.creeps.iter().zip(&c.spread) {
            comes.push(std::array::from_fn(|p| {
                let leavers = (0..units).filter(|&u| position.units[u].traits.leaves == Some(creep.id) && s.on[u][p] != FALSE);
                let mut left: Vec<Lit> = leavers.map(|u| m.and([died[u], s.on[u][p], !silenced[u]])).collect();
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
        let creep: Vec<[Lit; TILES]> = creep.collect();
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
            laters[u][0] += more.clone();
            laters[u][1] += more;
        }
        let (mut hp, mut max_hp, mut atk) = (Vec::new(), Vec::new(), Vec::new());
        let mut reaped = s.reaped.clone();
        for (u, unit) in position.units.iter().enumerate() {
            let is = end.alive[u];
            m.any([!is, live[u]]);
            // Whoever is left by another comes too late if the game is over by then, which makes no difference any more.
            let late = if is_left(u) { end.over } else { FALSE };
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
            let [later_atk, later_hp] = laters[u].clone();
            let last = end.hp[u].clone() + later_hp.clone();
            hp.push(if last == s.hp[u] && live[u] == s.live[u] && direct[u].is_none() {
                last
            } else if live[u] == FALSE {
                0.into()
            } else {
                let now = m.int(0, unit.most_hp);
                if let Some((arrives, arriving)) = direct[u].take() {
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
            max_hp.push(grow(&max_hps[u], more_hp + later_hp, unit.most_hp));
            atk.push(grow(&atks[u], more_atk + later_atk, unit.most_atk));
        }
        // What else comes of deaths.
        let late = fell.map(|(general, fell)| m.and([died[general], !fell]));
        let late = m.or(late);
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.wills > 0) {
            c.draws += Sum::from(m.and([died[u], !silenced[u]])) * unit.traits.wills;
        }
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine) {
            if let Some(id) = unit.traits.returns {
                let kind = position.kinds.iter().position(|copies| copies.rule.id == id).expect("a kind for each card given");
                c.given[kind] += m.and([died[u], seen.deep[u], !silenced[u]]);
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
        let deaths = Deaths { wounds, died, late, hits_shield, damage, hits, their_hits, grief, creep, silenced };
        (deaths, Numbers { hp, max_hp, atk, reaped })
    }

    /// Who is ours, after those that change sides.
    fn mine(&mut self, s: &State, sides: &[Lit]) -> Vec<Lit> {
        let units = self.count();
        let m = &mut self.model;
        (0..units)
            .map(|u| {
                if sides[u] == FALSE {
                    return s.mine[u];
                }
                let (gone, come) = (m.and([s.mine[u], !sides[u]]), m.and([!s.mine[u], sides[u]]));
                m.or([gone, come])
            })
            .collect()
    }

    /// Whether it can't move any more, or can't attack: `now` says who does so in this step.
    #[allow(clippy::too_many_arguments)]
    fn spent(&mut self, before: &[Lit], now: &[Lit], s: &State, step: &Step, sides: &[Lit], silenced: &[Lit], c: &Changes) -> Vec<Lit> {
        let (position, units) = (self.position, self.count());
        let ways: Vec<Vec<(usize, Lit)>> = (0..units).map(|u| self.makes_way(u, s, c)).collect();
        let m = &mut self.model;
        (0..units)
            .map(|u| {
                // A copy of a silenced unit is silenced too, and so it has no Rush.
                let tired = match position.units[u].arrives {
                    Arrives::Becomes => {
                        // Whoever is in the second of two rounds has already done as much as others can.
                        let twice = |v: usize| position.units[v].traits.celerity || position.units[v].traits.infiltrates_twice;
                        let tired = ways[u].iter().map(|&(v, comes)| {
                            let is = if twice(v) { m.or([before[v], !s.again[v]]) } else { before[v] };
                            m.and([comes, is])
                        });
                        let each: Vec<Lit> = tired.collect();
                        let tired = m.or(each);
                        m.and([c.arrives[u], tired])
                    }
                    _ => copied(m, c, u, silenced),
                };
                // Rush is lost only once: whoever is made ready after that stays ready.
                let hush = m.or(c.silenced[u].iter().copied());
                let calms = if position.units[u].traits.rush && position.units[u].new { m.and([hush, !s.silenced[u], !c.renews[u]]) } else { FALSE };
                let slows = m.and([hush, s.hasty[u], !c.renews[u]]);
                let spent = m.or([before[u], now[u], sides[u], tired, calms, slows]);
                // Rush also works for whoever has just changed sides. Silence isn't mixed with that.
                let rushes = if position.units[u].traits.rush { m.and([sides[u], !silenced[u]]) } else { FALSE };
                let ready = m.or(c.ready[u].iter().copied().chain([rushes]));
                let renewed = m.and([step.attacks[u], s.again[u]]);
                let spent = m.and([spent, !ready, !renewed, !c.hatches[u]]);
                m.or([spent, c.lays[u]])
            })
            .collect()
    }

    /// Whether another round of moving and attacking is to come.
    fn again(&mut self, s: &State, step: &Step, c: &Changes) -> Vec<Lit> {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        (0..units)
            .map(|u| {
                let second = m.and([step.moves[u], s.moved[u]]);
                let kept = m.and([s.again[u], !step.attacks[u], !second]);
                let traits = &position.units[u].traits;
                let ready = if traits.celerity || traits.infiltrates_twice { m.or(c.ready[u].iter().copied()) } else { FALSE };
                m.or([kept, ready])
            })
            .collect()
    }

    /// Who has an ability that can be given, and is lost when silenced.
    fn gained(&mut self, before: &[Lit], now: &[Vec<Lit>], c: &Changes) -> Vec<Lit> {
        let units = self.count();
        let m = &mut self.model;
        (0..units)
            .map(|u| {
                let from = copied(m, c, u, before);
                let hush = m.or(c.silenced[u].iter().copied());
                let kept = m.and([before[u], !hush]);
                m.or(now[u].iter().copied().chain([kept, from]))
            })
            .collect()
    }

    /// How many cards each draws for a blow. It can be given more than once, and silence takes it all. No copy has it: see
    /// Position::check_mixtures().
    fn scholars(&mut self, s: &State, c: &Changes) -> Vec<Sum> {
        let m = &mut self.model;
        let each = s.scholar.iter().zip(&c.scholar).zip(&c.silenced).map(|((before, given), silenced)| {
            if given.is_empty() && *before == 0.into() {
                return before.clone();
            }
            let hush = m.or(silenced.iter().copied());
            let now = m.when(!hush, before) + sum(given.iter().copied());
            m.named(now)
        });
        each.collect()
    }

    /// How much wear those of the enemy General can still take. Each hit costs one.
    /// One that a death brings comes after all damage.
    fn wear(&mut self, s: &State, deaths: &Deaths, strips: Lit) -> Vec<Sum> {
        let position = self.position;
        let m = &mut self.model;
        let (_, most) = m.range(&deaths.their_hits);
        let hurt = m.is_at_least(&deaths.their_hits, 1);
        s.theirs
            .iter()
            .zip(&position.theirs)
            .map(|(left, artifact)| {
                let works = m.is_at_least(left, 1);
                let worn = m.and([hurt, works]);
                let comes = artifact.left_by.map_or(FALSE, |u| m.and([deaths.died[u], !deaths.silenced[u]]));
                let left = if worn == FALSE && comes == FALSE {
                    left.clone()
                } else if most > 1 {
                    // None comes by a death then: see Position::check_mixtures().
                    m.max(&[left.clone() - deaths.their_hits.clone(), 0.into()])
                } else {
                    m.named(left.clone() - worn + Sum::from(comes) * position.full_durability)
                };
                if strips == FALSE { left } else { m.when(!strips, &left) }
            })
            .collect()
    }

    /// Whether someone dies while a unit watches that brings others by chance, and the game goes on.
    /// The second is whether that can change who wins.
    fn lost(&mut self, s: &State, step: &Step, on: &[[Lit; TILES]], live: &[Lit], deaths: &Deaths, c: &Changes) -> (Lit, Lit) {
        let position = self.position;
        let m = &mut self.model;
        // Where one dies after the other, it can have seen the first even if it dies too.
        let bursts: Vec<Lit> = (0..live.len()).map(|u| m.and([s.cursed[u], deaths.died[u]])).collect();
        // What is hurt because someone was healed dies after those whom the card itself kills.
        let burnt = if position.any_unit(|unit| unit.traits.burns > 0) { m.is_at_least(&c.healed, 1) } else { FALSE };
        let in_turn = m.or(bursts.into_iter().chain([c.twice, burnt]));
        let mut each = vec![s.lost];
        each.extend(&c.unknown);
        for u in (0..live.len()).filter(|&u| position.units[u].traits.moons) {
            let saw = m.and([in_turn, s.live[u]]);
            let watches = m.or([live[u], saw]);
            let another = m.or((0..live.len()).filter(|&v| v != u).flat_map(|v| [deaths.died[v], c.stillborn[v]]));
            each.push(m.and([watches, another, !deaths.silenced[u], live[position.enemy], live[position.general]]));
        }
        // Of several that die of a new minion's own damage each hears of those before it, and which those are depends on the tiles.
        // All it does is to hurt the enemy General, so it doesn't matter if that is dead anyway.
        let mut risks = vec![s.risk];
        for (_, &play) in position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.hurts_nearby()) {
            for u in (0..live.len()).filter(|&u| position.units[u].traits.mourns > 0) {
                let others = m.or((0..live.len()).filter(|&v| v != u).flat_map(|v| [deaths.died[v], c.stillborn[v]]));
                risks.push(m.and([play, deaths.died[u], others, !s.silenced[u], live[position.enemy]]));
            }
        }
        // If it is only silenced by this very step, it can have done it before.
        let mut baffled = c.baffled.clone();
        if !c.kills.is_empty() {
            let minions = (0..live.len()).filter(|&v| !position.units[v].general);
            let dies = m.or(minions.flat_map(|v| [deaths.died[v], c.stillborn[v]]));
            let strikes = m.or(c.kills.iter().copied());
            baffled.push(m.and([strikes, dies]));
        }
        let is_plain = position.is_plain();
        risks.extend(&c.risks);
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.baffles() != Baffles::default()) {
            let baffles = unit.baffles();
            let mut after = Vec::new();
            if baffles.dies {
                after.extend([deaths.died[u], c.stillborn[u]]);
            }
            let traits = &unit.traits;
            if is_plain && (traits.jumps || unit.mine && traits.stabs > 0) {
                let hurt = m.is_at_least(&deaths.damage[u], 1);
                let unsure = if traits.jumps {
                    // Anything else can come before or after that.
                    let kinds = position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.needs_no_place());
                    let known = m.or(step.attacks.iter().copied().chain(kinds.map(|(_, &play)| play)));
                    !known
                } else {
                    m.or((0..live.len()).filter(|&v| v != position.enemy && !position.units[v].mine).map(|v| s.live[v]))
                };
                let after = m.and([hurt, unsure, !s.silenced[u]]);
                if baffles.risky {
                    risks.push(after)
                } else {
                    baffled.push(after)
                }
                continue;
            }
            if baffles.hurt {
                after.push(m.is_at_least(&deaths.damage[u], 1));
            }
            // Kujata hurts each new minion on its side, and Flash Reincarnation the one that it makes cheaper.
            let cheapens = position.units.iter().enumerate().filter(|(_, other)| other.traits.cheapens);
            let there = cheapens.map(|(v, _)| {
                let there = m.or([s.live[v], live[v]]);
                m.and([there, !s.silenced[v]])
            });
            let there: Vec<Lit> = there.collect();
            let welcomed = m.or(there.into_iter().chain([s.flash]));
            let new_and_hurt: Vec<Lit> = (0..live.len())
                .map(|v| {
                    let new = m.or([c.arrives[v], c.stillborn[v]]);
                    m.and([new, welcomed])
                })
                .collect();
            if baffles.hurt {
                after.push(new_and_hurt[u]);
            }
            let there = m.or([s.live[u], live[u]]);
            for (v, other) in position.units.iter().enumerate().filter(|&(v, other)| v != u && other.mine == unit.mine) {
                if if other.general { baffles.general_hurt } else { baffles.others_hurt } {
                    let hurt = m.is_at_least(&deaths.damage[v], 1);
                    let hurt = m.or([hurt, new_and_hurt[v]]);
                    after.push(m.and([hurt, there]));
                }
            }
            if baffles.general_hurt && !unit.mine {
                after.push(m.and([deaths.hits_shield, there]));
            }
            if baffles.attacked {
                after.push(step.target[u]);
            }
            if baffles.foes_hurt {
                let mut hurts = vec![if unit.mine { deaths.hits_shield } else { FALSE }];
                for (v, _) in position.units.iter().enumerate().filter(|(_, other)| other.mine != unit.mine) {
                    hurts.extend([m.is_at_least(&deaths.damage[v], 1), new_and_hurt[v]]);
                }
                let hurts = m.or(hurts);
                let heals = m.and([hurts, there, !s.silenced[u]]);
                // For ours it is too late when theirs is dead, but it could save ours.
                let matters = if unit.mine { !live[position.general] } else { TRUE };
                risks.push(m.and([heals, matters]));
                baffled.push(heals);
            }
            if baffles.plays {
                let plays = m.or(step.plays.iter().copied());
                after.push(m.and([plays, there]));
            }
            if baffles.team_attacks {
                let attacks = m.or(step.attacks.iter().copied());
                after.push(m.and([attacks, there]));
            }
            // By itself or in any other way, also as somebody arrives where it stood. Then both have been moved.
            for (v, other) in position.units.iter().enumerate().filter(|(_, other)| other.mine == unit.mine) {
                if v == u && baffles.moves || v != u && baffles.team_moves && !other.general {
                    let mut moves = Vec::new();
                    moves.extend(c.swaps.iter().filter(|(new, old, _)| *new == v || *old == v).map(|(_, _, swap)| *swap));
                    moves.extend(c.takes_place.iter().filter(|(who, _, _)| *who == v).map(|(_, _, goes)| *goes));
                    moves.extend((0..TILES).map(|p| m.and([s.on[v][p], live[v], !on[v][p]])));
                    let moves = m.or(moves);
                    after.push(m.and([moves, there]));
                }
            }
            let after = m.or(after);
            let after = m.and([after, !s.silenced[u]]);
            // A shield of ours matters if the unit would have died.
            if baffles.shield {
                let dies = if unit.mine { m.or([deaths.died[u], c.stillborn[u]]) } else { TRUE };
                risks.push(m.and([after, dies]));
            }
            let list = if baffles.risky { &mut risks } else { &mut baffled };
            list.push(after);
        }
        let baffled = m.or(baffled);
        // It can have stopped whoever did that: a unit that is destroyed or silenced for hurting another no longer hears of a death.
        risks.push(m.and([baffled, deaths.late]));
        each.push(m.and([baffled, live[position.enemy], live[position.general]]));
        let risk = m.or(risks);
        each.push(risk);
        (m.or(each), risk)
    }

    /// How much wear our artifacts can still take. Any damage to our General costs each of them one.
    fn durability(&mut self, s: &State, step: &Step, deaths: &Deaths, c: &Changes) -> Vec<Sum> {
        let position = self.position;
        let m = &mut self.model;
        let damage = &deaths.damage[position.general];
        if c.strikes.is_some() || deaths.hits != 0.into() || c.refreshes != FALSE {
            // Damage by deaths comes by itself, however much it is.
            let hurt = m.is_at_least(&(damage.clone() - deaths.grief.clone()), 1);
            let times = m.int(0, 1 + position.units.len() as i64 * (1 + position.units.len() as i64));
            if let Some((attacks, strikes)) = &c.strikes {
                m.equal(times.clone(), sum(strikes.iter().copied()) + deaths.hits.clone(), &[*attacks]);
                m.equal(times.clone(), Sum::from(hurt) + deaths.hits.clone(), &[!*attacks]);
            } else {
                m.equal(times.clone(), Sum::from(hurt) + deaths.hits.clone(), &[]);
            }
            let durability = s.durability.iter().zip(&position.worn).map(|(left, artifact)| {
                let left_now = if artifact.gives.safe { left.clone() } else { m.max(&[left.clone() - times.clone(), 0.into()]) };
                let works = m.is_at_least(left, 1);
                let renewed = m.and([c.refreshes, works]);
                let left_now = if renewed == FALSE {
                    left_now
                } else {
                    let now = m.int(0, position.full_durability);
                    m.equal(now.clone(), position.full_durability, &[renewed]);
                    m.equal(now.clone(), left_now, &[!renewed]);
                    now
                };
                let Some(kind) = artifact.kind else { return left_now };
                let now = m.int(0, position.full_durability);
                m.equal(now.clone(), position.full_durability, &[step.plays[kind]]);
                m.equal(now.clone(), left_now, &[!step.plays[kind]]);
                now
            });
            return durability.collect();
        }
        let durability = s.durability.iter().zip(&position.worn).map(|(left, artifact)| {
            if let Some(kind) = artifact.kind {
                // One that isn't there yet can't wear down.
                let played = step.plays[kind];
                let hurt = m.is_at_least(damage, 1);
                let there = m.is_at_least(left, 1);
                let worn = if artifact.gives.safe { FALSE } else { m.and([hurt, there]) };
                let now = m.int(0, position.full_durability);
                m.equal(now.clone(), position.full_durability, &[played]);
                m.equal(now.clone(), left.clone() - worn, &[!played]);
                return now;
            }
            if artifact.gives.safe {
                return left.clone();
            }
            let hurt = m.is_at_least(damage, 1);
            let works = m.is_at_least(left, 1);
            let worn = m.and([hurt, works]);
            if worn == FALSE { left.clone() } else { m.named(left.clone() - worn) }
        });
        durability.collect()
    }

    /// A silenced wall is gone before the same card can hurt it, and so is whoever only lived by the health that it was given.
    fn goes_by_silence(&mut self, s: &State, u: usize, silenced: &[Lit], c: &mut Changes) {
        let (unit, m) = (&self.position.units[u], &mut self.model);
        let hush = m.or(silenced.iter().copied());
        if hush == FALSE || unit.general || c.damage[u] == 0.into() {
            return;
        }
        // An egg goes back to 1 health.
        let lost = s.max_hp[u].clone() - s.hp[u].clone() + Sum::from(s.eggs[u]) * (unit.base.hp - 1);
        let spent = if unit.traits.wall { TRUE } else { m.is_at_least(&lost, unit.base.hp) };
        let gone = m.and([hush, s.live[u], spent]);
        c.damage[u] = m.when(!gone, &c.damage[u]);
        for (_, hit) in c.spell_hits.iter_mut().filter(|(v, _)| *v == u) {
            *hit = m.and([*hit, !gone]);
        }
    }

    /// A card for each spell that hurts someone, for each of ours that gives one. Nobody has died of it yet by then.
    fn collect(&mut self, s: &State, c: &mut Changes) {
        let position = self.position;
        let m = &mut self.model;
        let hurts = m.or(c.spell_hits.iter().map(|&(_, hit)| hit));
        for (u, unit) in position.units.iter().enumerate() {
            let Some(id) = unit.traits.collects.filter(|_| hurts != FALSE && s.mine[u] != FALSE) else { continue };
            let kind = position.kind_of(id).expect("a kind for each card given");
            c.given[kind] += m.and([hurts, s.live[u], s.mine[u], !s.silenced[u]]);
        }
    }

    /// The cards in hand, and which of the deck have been drawn.
    fn hand(&mut self, s: &State, step: &Step, c: &Changes) -> (Vec<Sum>, Vec<Lit>) {
        let position = self.position;
        let m = &mut self.model;
        let mut given = c.given.clone();
        let mut drawn = Vec::new();
        if position.fetches() {
            // The cards that are left in the deck needn't be the last ones.
            let draws = position.draws();
            let mut fetched = vec![Vec::new(); position.deck.len()];
            for &(goods, count, play) in &c.fetches {
                let places: Vec<usize> = (0..position.deck.len()).filter(|&place| goods.has(&position.kinds[position.deck[place]].rule)).collect();
                let can: Vec<Lit> = places.iter().map(|&place| m.and([play, !s.drawn[place]])).collect();
                let picked: Vec<Lit> = can.iter().map(|&can| if can == FALSE { FALSE } else { m.lit() }).collect();
                let comes = m.min(&[sum(can.iter().copied()), count.into()]);
                m.equal(sum(picked.iter().copied()), comes, &[]);
                let leaves_some = m.is_at_least(&sum(can.iter().copied()), count + 1);
                for (a, (&pick, &can_be)) in picked.iter().zip(&can).enumerate() {
                    m.implies(&[pick], [can_be]);
                    fetched[places[a]].push(pick);
                    // Which of two alike comes only matters to what is drawn after that.
                    let differ = |b: usize| draws || position.deck[places[a]] != position.deck[places[b]];
                    for b in (0..a).filter(|&b| self.luck == Luck::None && differ(b)) {
                        m.any([!can[a], !can[b], !leaves_some]);
                    }
                }
            }
            for (place, &kind) in position.deck.iter().enumerate() {
                let before = Sum::from(place as i64) - sum(s.drawn[..place].iter().copied());
                let reached = m.is_at_least(&(c.draws.clone() - before), 1);
                let now = m.or(fetched[place].iter().copied().chain([reached]));
                let now = m.and([now, !s.drawn[place]]);
                given[kind] += now;
                drawn.push(m.or([now, s.drawn[place]]));
            }
        }
        for (place, &kind) in position.deck.iter().enumerate().filter(|_| !position.fetches()) {
            // Drawn already, or now: with n draws, one that had fewer than n still before it.
            let already = sum(s.drawn.iter().copied());
            let reached = m.is_at_least(&(already + c.draws.clone()), place as i64 + 1);
            let now = m.and([reached, !s.drawn[place]]);
            given[kind] += now;
            drawn.push(reached);
        }
        let has_built = if position.built.is_some() && c.steals != FALSE { m.is_at_least(&s.parts, PARTS) } else { FALSE };
        let hand: Vec<Sum> = (0..position.kinds.len())
            .map(|kind| {
                let change = given[kind].clone() - step.plays[kind];
                // The Bloodbound Spell isn't in the hand.
                let steals = if position.bloodbound == Some(kind) { FALSE } else { c.steals };
                if change == 0.into() && steals == FALSE {
                    return s.hand[kind].clone();
                }
                // Some can come back without being played again.
                let now = m.int(0, position.kinds[kind].most + position.returners());
                m.equal(now.clone(), s.hand[kind].clone() + change, &[!steals]);
                if steals != FALSE {
                    let theirs = position.their_hand.iter().filter(|&&other| other == kind).count() as i64;
                    let built = if position.built == Some(kind) { has_built } else { FALSE };
                    m.equal(now.clone(), Sum::from(theirs) + built, &[steals]);
                }
                now
            })
            .collect();
        (hand, drawn)
    }

    /// What the step costs, and who can still make a card cheaper. There has to be enough mana for it.
    fn cost(&mut self, s: &State, seen: &Seen, step: &Step) -> (Sum, Vec<Sum>) {
        let (position, units) = (self.position, self.count());
        let mut cost = Sum::default();
        let cheapening = self.cheapening(s, seen, &vec![TRUE; units]);
        for kind in (0..step.plays.len()).filter(|&kind| position.is_thrifty(kind) && position.kinds[kind].rule.cost > 0) {
            cost += -Sum::from(self.model.and([step.plays[kind], s.thrift]));
        }
        let m = &mut self.model;
        // A few times a turn, for some cards from the hand. One that costs nothing uses it up as well.
        let uses = |goods: Goods, kind: usize| goods.has(&position.kinds[kind].rule) && position.bloodbound != Some(kind);
        let mut fresh = s.fresh.clone();
        let mut discounts: Vec<(Goods, Sum)> = Vec::new();
        for u in (0..units).filter(|&u| s.fresh[u] != 0.into() || position.units[u].traits.forges) {
            let traits = &position.units[u].traits;
            let goods = traits.forges_for;
            let left = if traits.forges { TRUE } else { m.is_at_least(&s.fresh[u], 1) };
            let helps = m.and([seen.own[u], !s.silenced[u], left]);
            match discounts.iter_mut().find(|(other, _)| *other == goods) {
                Some((_, discount)) => *discount += helps,
                None => discounts.push((goods, helps.into())),
            }
            if traits.forges {
                continue;
            }
            let plays = m.or((0..step.plays.len()).filter(|&kind| uses(goods, kind)).map(|kind| step.plays[kind]));
            let used = m.and([plays, helps]);
            if used != FALSE {
                fresh[u] = m.int(0, traits.forges_times);
                m.equal(fresh[u].clone(), s.fresh[u].clone() - used, &[]);
            }
        }
        for (kind, (copies, &play)) in position.kinds.iter().zip(&step.plays).enumerate() {
            cost += Sum::from(play) * copies.rule.cost;
            if copies.rule.is_unit && copies.rule.cost > 0 {
                let less = cheapening.clone() + Sum::from(s.flash) * FLASH + s.discount.clone();
                let cheaper = m.min(&[less, copies.rule.cost.into()]);
                cost += -m.when(play, &cheaper);
            }
            let mut discount = Sum::default();
            for (_, more) in discounts.iter().filter(|(goods, _)| uses(*goods, kind)) {
                discount += more.clone();
            }
            if copies.rule.cost > 0 && discount != 0.into() {
                let cheaper = m.min(&[discount, copies.rule.cost.into()]);
                cost += -m.when(play, &cheaper);
            }
        }
        m.at_least(&(s.mana.clone() - cost.clone()), 0, &[]);
        (cost, fresh)
    }

    /// The mana tiles that are left, and the mana.
    #[allow(clippy::too_many_arguments)]
    fn mana(&mut self, s: &State, step: &Step, cost: Sum, on: &[[Lit; TILES]], mine: &[Lit], dispelled: &[Lit], c: &Changes) -> (Vec<Lit>, Sum) {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        let (mut tiles, mut found) = (Vec::new(), Sum::default());
        // Whoever makes minions cheaper hurts them once they are there. By a card, who dies as it arrives only does so after its follow-up, and has taken the tile by then. Without one it is too late.
        let has_follow_up = |u: &usize| matches!(position.units[*u].arrives, Arrives::Played { kind, .. } if !position.kinds[kind].rule.stages.is_empty() || position.cheapening() > 0);
        let follow_up: Vec<Lit> = (0..units).filter(has_follow_up).map(|u| c.stillborn[u]).collect();
        // A spell that comes back also does so before that.
        let retrieves = |u: &usize| matches!(position.units[*u].arrives, Arrives::Played { kind, .. } if position.kinds[kind].rule.gambit == Some(Gambit::RetrieveSpell));
        let retrieves = m.or((0..units).filter(retrieves).map(|u| c.stillborn[u]));
        let any_spell = m.or(s.last.iter().copied());
        let retrieves = m.and([retrieves, any_spell]);
        let passes = m.or(follow_up.into_iter().chain([retrieves]));
        for (&there, &p) in s.tiles.iter().zip(&position.mana_tiles) {
            let mut ours: Vec<Lit> = (0..units).map(|u| m.and([on[u][p], mine[u]])).collect();
            ours.push(m.and([passes, step.spot[p]]));
            let ours = m.or(ours);
            let theirs: Vec<Lit> = (0..units).map(|u| m.and([on[u][p], !mine[u]])).collect();
            let theirs = m.or(theirs);
            // Creep that a card makes takes its place. That of a unit comes where the unit had taken the mana.
            let covered = m.or(c.spread.iter().flat_map(|spread| spread[p].iter().copied()));
            tiles.push(m.and([there, !ours, !theirs, !dispelled[p], !covered]));
            found += m.and([there, ours]);
        }
        // The cost is paid before a tile is collected.
        let mut mana = s.mana.clone() - cost;
        if position.extra_mana > 0 {
            // What hatches can give more than there is otherwise. A tile never gives more than that, and takes away what is above it.
            let hatched = (0..units).fold(Sum::default(), |all, u| all + Sum::from(c.hatches[u]) * position.mana_for_hatching());
            let most = position.most_mana + position.extra_mana;
            let now = m.int(0, most);
            let finds = m.is_at_least(&found, 1);
            m.equal(now.clone(), mana.clone() + hatched, &[!finds]);
            if finds != FALSE {
                let limited = m.min(&[mana + found, position.most_mana.into()]);
                m.equal(now.clone(), limited, &[finds]);
            }
            mana = now;
        } else if found != 0.into() {
            mana = m.min(&[mana + found, position.most_mana.into()]);
        } else if mana != s.mana {
            let now = m.int(0, position.most_mana);
            m.equal(now.clone(), mana, &[]);
            mana = now;
        }
        (tiles, mana)
    }
}
