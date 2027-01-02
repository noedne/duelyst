//! Playing a card: its choices, and what each of its effects adds to the step.

use super::after::harmless;
use super::*;
use std::collections::BTreeSet;

impl Game<'_> {
    /// A card with its choices, all in one step. Gives what was picked for each choice of a unit.
    pub(super) fn play(&mut self, kind: usize, s: &State, seen: &Seen, step: &mut Step, live: &[Lit], c: &mut Changes) -> Vec<Vec<Lit>> {
        let play = step.plays[kind];
        let position = self.position;
        let copies = &position.kinds[kind];
        let rule = copies.rule.clone();
        if play == FALSE {
            return rule.stages.iter().map(|_| Vec::new()).collect();
        }
        self.model.at_least(&s.hand[kind], 1, &[play]);
        let kind_of = |id: u32| position.kinds.iter().position(|copies| copies.rule.id == id).expect("a kind for each card given");
        if let Some(Gambit::PutInHand { card, count }) = rule.gambit {
            c.given[kind_of(card)] += Sum::from(play) * count;
        }
        if rule.is_unit {
            self.arrive(kind, s, seen, step, live, c);
        }
        if let Some((_, times)) = rule.summons() {
            self.summon(kind, times, s, seen, step, c);
        }
        if let Some((_, count)) = rule.scatters() {
            self.scatter(kind, count, s, step, c);
        }
        if rule.gambit == Some(Gambit::DispelNearby) {
            for p in 0..TILES {
                let each: Vec<Lit> = around(p).map(|q| step.spot[q]).collect();
                let near = self.model.or(each);
                c.dispelled[p].push(self.model.and([play, near]));
            }
        }
        if rule.is_unit {
            self.spur(kind, s, seen, step, live, c);
        }
        // It has all that at once, before anything can hurt it.
        for &new in &copies.units {
            let Some(id) = position.units[new].traits.shades else { continue };
            let kind = position.creeps.iter().position(|creep| creep.id == id).expect("a kind for all creep");
            let count = self.model.named(sum(s.creep[kind].iter().copied()));
            let count = self.model.when(c.arrives[new], &count);
            c.atk[new] += count.clone();
            c.hp[new] += count.clone();
            c.fed[new] += count;
        }
        if rule.gambit == Some(Gambit::Ward) {
            for u in 0..self.count() {
                let there = self.model.or([s.live[u], c.arrives[u]]);
                c.warded[u].push(self.model.and([play, there]));
            }
        }
        if rule.does().any(|does| *does == Does::StealHand) {
            c.steals = self.model.or([c.steals, play]);
        }
        if rule.kills_twice() {
            c.twice = self.model.or([c.twice, play]);
        }
        if rule.holds_back() {
            c.ends = self.model.or([c.ends, play]);
        }
        if rule.holds_back() && !rule.holds_several_back() {
            c.held = self.model.or([c.held, play]);
        }
        if let Some((goods, count)) = rule.fetches() {
            c.fetches.push((goods, count, play));
        }
        if rule.gambit == Some(Gambit::RetrieveSpell) {
            for (kind, &last) in s.last.iter().enumerate() {
                c.given[kind] += self.model.and([play, last]);
            }
        }
        if rule.gambit == Some(Gambit::RemoveArtifact) || rule.raids {
            c.strips = self.model.or([c.strips, play]);
        }
        if rule.gambit == Some(Gambit::RefreshArtifacts) {
            c.refreshes = self.model.or([c.refreshes, play]);
        }
        if let Some(Gambit::Buff { buff, near }) = rule.gambit {
            for u in (0..self.count()).filter(|&u| !position.units[u].general) {
                let is = if near { self.near_spot(s, step, play, u) } else { play };
                let is = self.model.and([is, seen.own[u]]);
                c.atk[u] += Sum::from(is) * buff.atk;
                c.hp[u] += Sum::from(is) * buff.hp;
            }
        }
        if let Some(Gambit::Sacrifice(buff)) = rule.gambit {
            let mut victims = Vec::new();
            for u in (0..self.count()).filter(|&u| !position.units[u].general) {
                let near = self.near_spot(s, step, play, u);
                let dies = self.model.and([near, seen.own[u]]);
                c.killed[u].push(dies);
                victims.push((u, dies));
            }
            let count = self.model.named(sum(victims.iter().map(|&(_, dies)| dies)));
            for &new in &copies.units {
                let fed = self.model.when(c.arrives[new], &count);
                c.atk[new] += fed.clone() * buff.atk;
                c.hp[new] += fed.clone() * buff.hp;
                c.fed[new] += fed * buff.hp;
            }
            // One that watches for deaths still hears of those before it, which depends on the tiles.
            for &(u, dies) in victims.iter().filter(|&&(u, _)| position.units[u].traits.mourns > 0) {
                let others = self.model.or(victims.iter().filter(|victim| victim.0 != u).map(|victim| victim.1));
                c.risks.push(self.model.and([dies, others, !s.silenced[u]]));
            }
        }
        if rule.gambit == Some(Gambit::Provoke) {
            for u in (0..self.count()).filter(|&u| !position.units[u].general) {
                let near = self.near_spot(s, step, play, u);
                c.provokes[u].push(self.model.and([near, seen.own[u]]));
            }
        }
        if let Some(Gambit::DamageGenerals { ours, theirs }) = rule.gambit {
            c.damage[position.general] += Sum::from(play) * ours;
            c.damage[position.enemy] += Sum::from(play) * theirs;
        }
        if let Some(Gambit::HealOurGeneral(amount)) = rule.gambit {
            c.mending += Sum::from(play) * amount;
        }
        let nobody = Vec::new();
        if let Some(Gambit::DamageNearby(amount) | Gambit::DamageInFront(amount)) = rule.gambit {
            for v in 0..self.count() {
                let near = match rule.gambit {
                    Some(Gambit::DamageInFront(_)) if self.position.units[v].general => FALSE,
                    Some(Gambit::DamageInFront(_)) => {
                        let pairs = (0..TILES).filter_map(|p| beside(p, 1).map(|q| (p, q)));
                        let each: Vec<Lit> = pairs.map(|(p, q)| self.model.and([play, step.spot[p], s.on[v][q]])).collect();
                        self.model.or(each)
                    }
                    _ => self.near_spot(s, step, play, v),
                };
                c.damage[v] += Sum::from(near) * amount;
                if self.position.units[v].traits.chills == Some(Chills::WhoeverHurtsIt) {
                    for &new in &self.position.kinds[kind].units {
                        let stunned = self.model.and([near, c.arrives[new], !s.silenced[v]]);
                        c.stunned[new].push(stunned);
                    }
                }
            }
        }
        let mut picks: Vec<Vec<Lit>> = Vec::new();
        for (place, stage) in rule.stages.iter().enumerate() {
            if matches!(stage.pick, Pick::Spot { .. } | Pick::Square) {
                self.aim(&stage.pick, play, s, seen, step, c);
            }
            let picked = self.pick(stage, place, play, &picks, s, seen, step, rule.is_unit);
            // Without a unit to choose, nothing that comes with the choice happens.
            let happens = if matches!(stage.pick, Pick::Unit { .. }) { self.model.or(picked.iter().copied()) } else { play };
            for does in &stage.does {
                match does {
                    Does::Draw(count) => c.draws += Sum::from(happens) * *count,
                    Does::PutInHand(card) => c.given[kind_of(*card)] += happens,
                    Does::HealOurGeneral(amount) => c.mending += Sum::from(happens) * *amount,
                    _ => {}
                }
            }
            c.room = TRUE;
            if let Pick::Tile { within: Some(within) } = stage.pick {
                c.room = self.stay_within(within, play, stage.does[0] == Does::GeneralGoes, picks.last(), rule.is_unit, s, seen, step);
                if place == 0 && !rule.is_unit {
                    // The tile is what the card is played on.
                    self.model.any([!play, c.room]);
                }
            }
            for (does, &only) in stage.does.iter().zip(&stage.only) {
                let group = stage.group.map(|group| self.members(group, only, play, s, seen, &step.centre));
                let there = matches!(stage.pick, Pick::Spot { .. }).then(|| self.on_side(&picked, only, seen));
                self.effect(does, play, group.or(there).as_ref().unwrap_or(&picked), picks.last().unwrap_or(&nobody), &rule, s, seen, step, live, c);
            }
            picks.push(picked);
        }
        if rule.clones() {
            self.clone_unit(play, &picks[0], s, seen, step, c);
        }
        picks
    }

    /// The first minion that comes next to such a unit is ready, and does no damage to Generals.
    fn spur(&mut self, kind: usize, s: &State, seen: &Seen, step: &Step, live: &[Lit], c: &mut Changes) {
        let acts = self.still_acts(kind, live);
        for v in (0..self.count()).filter(|&v| s.spurs[v] != FALSE && self.position.units[v].mine) {
            let near = self.near_spot(s, step, step.plays[kind], v);
            let works = self.model.and([near, seen.own[v], s.spurs[v], acts[v]]);
            c.spurred[v].push(works);
            for &u in &self.position.kinds[kind].units {
                let ready = self.model.and([works, c.arrives[u]]);
                c.ready[u].push(ready);
                c.hasty[u].push(ready);
                c.harmless[u].push(ready);
            }
        }
    }

    /// Spells do no damage to some.
    pub(super) fn ward(&mut self, s: &State, step: &Step, c: &mut Changes) {
        if s.warded.iter().all(|&lit| lit == FALSE) {
            return;
        }
        let spells = self.position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.is_spell());
        let m = &mut self.model;
        let casts = m.or(spells.map(|(_, &play)| play));
        for u in 0..s.warded.len() {
            // Silence comes before the damage of the same card.
            let by_tile: Vec<Lit> =
                (0..TILES).flat_map(|p| c.dispelled[p].iter().map(move |&lit| (p, lit))).map(|(p, lit)| m.and([lit, s.on[u][p]])).collect();
            let hush = m.or(c.silenced[u].iter().copied().chain(by_tile));
            let spared = m.and([casts, s.warded[u], !hush]);
            if u == self.position.enemy && s.shield != FALSE {
                let hits = m.is_at_least(&c.damage[u], 1);
                let is = m.and([spared, hits]);
                c.blocked = m.or([c.blocked, is]);
            }
            c.damage[u] = m.when(!spared, &c.damage[u]);
        }
    }

    /// Whether a spell is cast.
    fn casts(&mut self, step: &Step) -> Lit {
        let spells = self.position.kinds.iter().zip(&step.plays).filter(|(copies, _)| copies.rule.is_spell());
        self.model.or(spells.map(|(_, &play)| play))
    }

    /// Whoever gets or gives something at each spell does it before that has any effect. Whose spells those are depends on the
    /// side that it is on by now.
    pub(super) fn watch_spells(&mut self, s: &State, step: &Step, c: &mut Changes) {
        let position = self.position;
        let watches = |unit: &Unit| {
            let t = &unit.traits;
            t.tutors != Buff::default() || t.by_spells != Buff::default() || t.by_their_spells != Buff::default()
        };
        if !position.any_unit(watches) {
            return;
        }
        let casts = self.casts(step);
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| watches(unit)) {
            let m = &mut self.model;
            let mut learns = |v: usize, is: Lit, buff: Buff| {
                c.atk[v] += Sum::from(is) * buff.atk;
                c.hp[v] += Sum::from(is) * buff.hp;
                c.learnt[v] += Sum::from(is) * (buff.atk - buff.hp);
                c.learnt_hp[v] += Sum::from(is) * buff.hp;
            };
            let sees = m.and([casts, s.live[u], !s.silenced[u]]);
            let (ours, theirs) = (m.and([sees, s.mine[u]]), m.and([sees, !s.mine[u]]));
            learns(u, ours, unit.traits.by_spells);
            learns(u, theirs, unit.traits.by_their_spells);
            if unit.traits.tutors_race.is_some() {
                for v in (0..position.units.len()).filter(|&v| v != u && position.units[v].race == unit.traits.tutors_race) {
                    // An egg has no tribe.
                    let is = m.and([ours, s.live[v], s.mine[v], !s.eggs[v]]);
                    learns(v, is, unit.traits.tutors);
                }
            }
        }
    }

    /// Damage and healing for each spell, also before that has any effect. No such unit changes sides: see Position::check_mixtures().
    pub(super) fn leech(&mut self, s: &State, step: &Step, c: &mut Changes) {
        let position = self.position;
        for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.leeches > 0) {
            let casts = self.casts(step);
            let m = &mut self.model;
            let sees = m.and([casts, s.live[u], !s.silenced[u]]);
            let hurts = harmless(m, s, c, u);
            // What a spell gives is there first, but not the damage that it does.
            let spared = m.or(c.immune[position.enemy].iter().copied());
            let hurts = m.and([sees, !hurts, !spared]);
            c.damage[position.enemy] += Sum::from(hurts) * unit.traits.leeches;
            let general = position.general;
            let lost = s.max_hp[general].clone() - s.hp[general].clone() - c.healing[general].clone();
            let healed = m.min(&[lost, unit.traits.leeches.into()]);
            c.healing[general] += m.when(sees, &healed);
        }
    }

    /// Which tile a card is played on that takes any.
    fn aim(&mut self, pick: &Pick, play: Lit, s: &State, seen: &Seen, step: &mut Step, c: &mut Changes) {
        let m = &mut self.model;
        if c.aim_used.is_empty() {
            step.aim = std::array::from_fn(|_| m.lit());
        }
        c.aim_used.push(play);
        for p in 0..TILES {
            match pick {
                Pick::Spot { near_source: true, .. } => m.implies(&[play, step.aim[p]], around(p).map(|q| step.spot[q])),
                Pick::Spot { occupied: true, .. } => {
                    let mana = self.position.mana_tiles.iter().zip(&s.tiles).filter(|(tile, _)| **tile == p).map(|(_, &there)| there);
                    m.implies(
                        &[play, step.aim[p]],
                        [seen.own_at[p], seen.foe_at[p], s.used[p]].into_iter().chain(s.creep.iter().map(|creep| creep[p])).chain(mana),
                    );
                }
                Pick::Square if xy(p).0 == COLUMNS - 1 || xy(p).1 == ROWS - 1 => m.any([!play, !step.aim[p]]),
                _ => {}
            }
        }
    }
    fn on_side(&mut self, units: &[Lit], only: Side, seen: &Seen) -> Vec<Lit> {
        let side = |u: usize| match only {
            Side::Ally => seen.own[u],
            Side::Enemy => seen.foe[u],
            Side::Any => TRUE,
        };
        units.iter().enumerate().map(|(u, &lit)| self.model.and([lit, side(u)])).collect()
    }

    /// The units that something happens to without a choice.
    fn members(&mut self, group: Group, only: Side, play: Lit, s: &State, seen: &Seen, centre: &[Lit; TILES]) -> Vec<Lit> {
        let units = self.position.units.iter().enumerate();
        let m = &mut self.model;
        let in_block: Option<[Lit; TILES]> =
            group.block.then(|| std::array::from_fn(|p| m.or((0..TILES).filter(|&q| q == p || is_adjacent(p, q)).map(|q| centre[q]))));
        let members = units
            .map(|(u, unit)| {
                if if unit.general { !group.generals } else { !group.minions } {
                    return FALSE;
                }
                let on = |side: Side| match side {
                    Side::Ally => seen.own[u],
                    Side::Enemy => seen.foe[u],
                    Side::Any => s.live[u],
                };
                let there = match group.half {
                    None => TRUE,
                    Some(ours) => m.or((0..TILES).filter(|&p| is_on_half_of(ours, p)).map(|p| s.on[u][p])),
                };
                let there = match group.most_atk {
                    Some(most) if play != FALSE => {
                        let weak = m.is_at_least(&(Sum::from(most) - seen.atk[u].clone()), 0);
                        m.and([there, weak])
                    }
                    _ => there,
                };
                let there = if group.column && u != self.position.enemy {
                    let mut in_column = |u: usize, x: i32| m.or((0..TILES).filter(|&p| xy(p).0 == x).map(|p| s.on[u][p]));
                    let each: Vec<[Lit; 2]> = (0..COLUMNS).map(|x| [in_column(u, x), in_column(self.position.enemy, x)]).collect();
                    let each: Vec<Lit> = each.into_iter().map(|both| m.and(both)).collect();
                    m.or(each)
                } else {
                    there
                };
                let there = if group.row {
                    let mut in_row = |u: usize, y: i32| m.or((0..TILES).filter(|&p| xy(p).1 == y).map(|p| s.on[u][p]));
                    let each: Vec<[Lit; 2]> = (0..ROWS).map(|y| [in_row(u, y), in_row(self.position.general, y)]).collect();
                    let each: Vec<Lit> = each.into_iter().map(|both| m.and(both)).collect();
                    let same = m.or(each);
                    m.and([there, same])
                } else {
                    there
                };
                let there = if group.near_tiles {
                    let near = |p: Tile| {
                        around(p).flat_map(|q| {
                            let fresh = self.position.mana_tiles.iter().zip(&s.tiles).filter(move |(tile, _)| **tile == q).map(|(_, &there)| there);
                            fresh.chain([s.used[q]])
                        })
                    };
                    let each: Vec<Lit> = (0..TILES)
                        .filter(|&p| s.on[u][p] != FALSE)
                        .map(|p| {
                            let tile = m.or(near(p));
                            m.and([tile, s.on[u][p]])
                        })
                        .collect();
                    let near = m.or(each);
                    m.and([there, near])
                } else {
                    there
                };
                let there = if let Some(tiles) = &in_block {
                    let each: Vec<Lit> = (0..TILES).filter(|&p| s.on[u][p] != FALSE).map(|p| m.and([tiles[p], s.on[u][p]])).collect();
                    let is = m.or(each);
                    m.and([there, is])
                } else {
                    there
                };
                m.and([play, on(group.side), on(only), there])
            })
            .collect::<Vec<Lit>>()
            .into_iter()
            .enumerate()
            .map(|(u, there)| if group.away { self.away_from_generals(u, there, s, seen) } else { there })
            .collect::<Vec<Lit>>();
        let Some(count) = group.some.filter(|_| play != FALSE) else { return members };
        let m = &mut self.model;
        let all = sum(members.iter().copied());
        m.at_least(&all, count, &[play]);
        if self.luck == Luck::None {
            m.at_least(&(Sum::from(count) - all), 0, &[play]);
        }
        let hit: Vec<Lit> = members.iter().map(|&there| if there == FALSE { FALSE } else { m.lit() }).collect();
        for (&hit, &there) in hit.iter().zip(&members) {
            m.any([!hit, there]);
        }
        m.equal(sum(hit.iter().copied()), count, &[play]);
        hit
    }

    fn away_from_generals(&mut self, u: usize, there: Lit, s: &State, seen: &Seen) -> Lit {
        let mut joined = seen.joined.clone();
        let near = [self.position.general, self.position.enemy].map(|general| self.next_to(s, &mut joined, u, general));
        self.model.and([there, !near[0], !near[1]])
    }

    /// A minion comes from the hand onto a free tile next to one of ours.
    fn arrive(&mut self, kind: usize, s: &State, seen: &Seen, step: &mut Step, live: &[Lit], c: &mut Changes) {
        let m = &mut self.model;
        if c.spot_used.is_empty() {
            step.spot = std::array::from_fn(|_| m.lit());
            for p in 0..TILES {
                m.at_most(&(seen.taken[p].clone() + step.spot[p]), 1, &[]);
            }
        }
        if !self.position.kinds[kind].rule.airdrop {
            let beside_all = self.beside_all(s);
            for p in 0..TILES {
                self.model.implies(&[step.plays[kind], step.spot[p]], around(p).map(|q| seen.own_at[q]).chain([beside_all[p]]));
            }
        }
        c.spot_used.push(step.plays[kind]);
        // Copies are used in order. With only one there is nothing to choose.
        let toll = self.cheapening(s, seen, &self.still_acts(kind, live));
        let m = &mut self.model;
        let units = &self.position.kinds[kind].units;
        for (copy, &u) in units.iter().enumerate() {
            let comes = if units.len() == 1 {
                step.plays[kind]
            } else {
                let before = if copy == 0 { TRUE } else { !s.waiting[units[copy - 1]] };
                m.and([step.plays[kind], s.waiting[u], before])
            };
            let hurt = m.is_at_least(&(toll.clone() + Sum::from(s.flash) * FLASH), self.position.units[u].base.hp);
            (c.arrives[u], c.stillborn[u]) = (m.and([comes, !hurt]), m.and([comes, hurt]));
        }
    }

    /// Without luck nothing can depend on where a unit has come by chance: nobody goes where it could be, and nothing is
    /// played for which it matters.
    pub(super) fn avoid(&mut self, s: &State, step: &Step, c: &Changes) {
        if self.luck == Luck::Chosen || !self.position.leaves_to_chance() {
            return;
        }
        let beside_all = self.beside_all(s);
        let m = &mut self.model;
        let are_unsure = m.or(s.unsure.iter().copied());
        for (copies, &play) in self.position.kinds.iter().zip(&step.plays) {
            // Next to where it arrives there are all that came by chance, or none of them.
            if copies.rule.sacrifices() {
                for p in 0..TILES {
                    for q in around(p) {
                        m.any([!play, !step.spot[p], !s.maybe[q], beside_all[p]]);
                    }
                }
            } else if copies.rule.looks_around() {
                m.any([!are_unsure, !play]);
            }
        }
        for p in 0..TILES {
            for goes in [step.to[p], step.spot[p]].into_iter().chain(step.next.iter().map(|next| next[p])) {
                m.any([!s.maybe[p], !goes]);
            }
        }
        for (&tile, &there) in self.position.mana_tiles.iter().zip(&s.tiles) {
            m.any([!c.maybe[tile], !there]);
        }
    }

    /// By tile, whether all that came by chance are next to it, wherever they are, and there are any.
    fn beside_all(&mut self, s: &State) -> [Lit; TILES] {
        if self.luck == Luck::Chosen {
            return [FALSE; TILES];
        }
        let m = &mut self.model;
        let are_unsure = m.or(s.unsure.iter().copied());
        std::array::from_fn(|p| m.and((0..TILES).filter(|&q| !around(p).any(|near| near == q)).map(|q| !s.maybe[q]).chain([are_unsure])))
    }

    /// Some of these units come next to our General, by chance where, as far as there is room. `stays` is whether each unit is still there
    /// then. If they take all the room it is known where they are.
    pub(super) fn come_beside(&mut self, happens: Lit, new: &[usize], stays: &[Lit], s: &State, c: &mut Changes) {
        let general = self.position.general;
        let m = &mut self.model;
        let are_unsure = m.or(s.unsure.iter().copied());
        let mut free = Vec::new();
        let can: [Lit; TILES] = std::array::from_fn(|p| {
            let near = m.or(around(p).map(|q| s.on[general][q]));
            let there: Vec<Lit> = (0..stays.len()).map(|u| m.and([s.on[u][p], stays[u], !s.unsure[u]])).collect();
            let taken = m.or(there);
            let can = m.and([happens, near, !taken]);
            free.push(m.and([can, !s.maybe[p]]));
            can
        });
        // There has to be room for all, wherever those are that came before.
        m.at_least(&sum(free), new.len() as i64, &[happens, are_unsure]);
        let room = sum(can);
        let is_open = if self.luck == Luck::None { m.is_at_least(&room, new.len() as i64 + 1) } else { FALSE };
        let is_open = m.or([is_open, are_unsure]);
        for p in 0..TILES {
            c.beside[p] = m.or([c.beside[p], can[p]]);
            let maybe = m.and([can[p], is_open]);
            c.maybe[p] = m.or([c.maybe[p], maybe]);
        }
        for (nth, &u) in new.iter().enumerate() {
            let fits = m.is_at_least(&room, nth as i64 + 1);
            let comes = m.and([happens, s.waiting[u], fits]);
            let unsure = m.and([comes, is_open]);
            c.arrives[u] = m.or([c.arrives[u], comes]);
            c.unsure[u] = m.or([c.unsure[u], unsure]);
        }
    }

    /// A spell brings some next to our General, by chance where.
    fn scatter(&mut self, kind: usize, count: usize, s: &State, step: &Step, c: &mut Changes) {
        // Copies of the card are used in order.
        let units = self.position.kinds[kind].units.clone();
        let mut before = TRUE;
        for new in units.chunks(count) {
            let this = self.model.and([step.plays[kind], s.waiting[new[0]], before]);
            before = !s.waiting[new[0]];
            self.come_beside(this, new, &s.live, s, c);
        }
    }

    /// Several of the same: the first next to one of us, and each of the others next to the one before, as long as there is room.
    fn summon(&mut self, kind: usize, times: usize, s: &State, seen: &Seen, step: &mut Step, c: &mut Changes) {
        let m = &mut self.model;
        let play = step.plays[kind];
        if c.spot_used.is_empty() {
            step.spot = std::array::from_fn(|_| m.lit());
            for p in 0..TILES {
                m.at_most(&(seen.taken[p].clone() + step.spot[p]), 1, &[]);
            }
        }
        let mut first = play;
        if self.position.kinds[kind].rule.raids {
            // If there is a free tile next to the enemy General.
            first = m.lit();
            m.any([!first, play]);
            let enemy = &s.on[self.position.enemy];
            for p in 0..TILES {
                m.implies(&[first, step.spot[p]], around(p).map(|q| enemy[q]));
                let taken = m.or([seen.own_at[p], seen.foe_at[p]]);
                around(p).for_each(|q| m.any([!play, !enemy[q], taken, first]));
            }
        } else {
            for p in 0..TILES {
                m.implies(&[play, step.spot[p]], around(p).map(|q| seen.own_at[q]));
            }
        }
        c.spot_used.push(first);
        while step.next.len() + 1 < times {
            let next = std::array::from_fn(|_| m.lit());
            m.at_most_one(next);
            step.next.push(next);
        }
        let mut comes = vec![first];
        for nth in 1..times {
            let last = if nth == 1 { step.spot } else { step.next[nth - 2] };
            let next = step.next[nth - 1];
            let before = comes[nth - 1];
            let now = m.or(next);
            let now = m.and([play, now]);
            m.any([!now, before]);
            for p in 0..TILES {
                let taken: Vec<Lit> =
                    [seen.own_at[p], seen.foe_at[p], step.spot[p]].into_iter().chain(step.next[..nth - 1].iter().map(|n| n[p])).collect();
                let taken = m.or(taken);
                m.any([!play, !next[p], !taken]);
                m.implies(&[play, next[p]], around(p).map(|q| last[q]));
                // Only without a free tile there are fewer.
                for q in around(p) {
                    m.any([!before, now, !last[q], taken]);
                }
            }
            comes.push(now);
        }
        c.summons.push((times, play));
        // Copies of the card are used in order.
        let position = self.position;
        let mut before = TRUE;
        let mut this = FALSE;
        for &u in &position.kinds[kind].units {
            let Arrives::Summoned { nth } = position.units[u].arrives else { continue };
            if nth == 0 {
                this = m.and([play, s.waiting[u], before]);
                before = !s.waiting[u];
            }
            c.arrives[u] = m.and([this, comes.get(nth).copied().unwrap_or(FALSE)]);
        }
    }
    /// Two that are like the chosen unit come next to it, as far as there is room.
    fn clone_unit(&mut self, play: Lit, picked: &[Lit], s: &State, seen: &Seen, step: &mut Step, c: &mut Changes) {
        let from = self.place_of(s, picked, play);
        let m = &mut self.model;
        if c.spot_used.is_empty() {
            step.spot = std::array::from_fn(|_| m.lit());
            for p in 0..TILES {
                m.at_most(&(seen.taken[p].clone() + step.spot[p]), 1, &[]);
            }
        }
        if step.next.is_empty() {
            let next = std::array::from_fn(|_| m.lit());
            m.at_most_one(next);
            step.next.push(next);
        }
        let first = m.lit();
        m.implies(&[first], [play]);
        c.spot_used.push(first);
        c.summons.push((2, play));
        let next = step.next[0];
        let second = m.or(next);
        let second = m.and([play, second]);
        m.implies(&[second], [first]);
        for p in 0..TILES {
            m.implies(&[play, step.spot[p]], around(p).map(|q| from[q]));
            m.implies(&[play, next[p]], around(p).map(|q| from[q]));
            let taken = m.or([seen.own_at[p], seen.foe_at[p]]);
            m.any([!play, !next[p], !taken]);
            m.any([!play, !next[p], !step.spot[p]]);
            // Only without a free tile there are fewer.
            for q in around(p) {
                m.any([!from[q], first, taken]);
                m.any([!from[q], second, taken, step.spot[p]]);
            }
        }
        for (new, unit) in self.position.units.iter().enumerate() {
            if let Arrives::CloneOf { unit: like, nth, .. } = unit.arrives {
                c.arrives[new] = m.and([picked[like], [first, second][nth]]);
                c.like[new] = vec![(like, c.arrives[new])];
            }
        }
    }

    /// Whether a unit stands next to where the minion played now arrives.
    fn near_spot(&mut self, s: &State, step: &Step, play: Lit, v: usize) -> Lit {
        let m = &mut self.model;
        if s.live[v] == FALSE {
            return FALSE;
        }
        let near = m.lit();
        m.implies(&[near], [play]);
        m.implies(&[near], [s.live[v]]);
        for p in 0..TILES {
            m.implies(&[near, step.spot[p]], around(p).map(|q| s.on[v][q]));
            for q in around(p) {
                m.implies(&[play, step.spot[p], s.on[v][q]], [near]);
            }
        }
        near
    }

    /// Whether the unit that comes by chance could stand next to where the minion played now arrives.
    fn maybe_near_spot(&mut self, s: &State, step: &Step, play: Lit) -> Lit {
        let m = &mut self.model;
        let near = m.lit();
        for p in 0..TILES {
            for q in around(p).filter(|&q| s.maybe[q] != FALSE) {
                m.implies(&[play, step.spot[p], s.maybe[q]], [near]);
            }
        }
        near
    }

    #[allow(clippy::too_many_arguments)]
    fn pick(
        &mut self,
        stage: &Stage,
        place: usize,
        play: Lit,
        before: &[Vec<Lit>],
        s: &State,
        seen: &Seen,
        step: &mut Step,
        is_unit: bool,
    ) -> Vec<Lit> {
        let position = self.position;
        match &stage.pick {
            Pick::Anywhere | Pick::Tile { .. } | Pick::Place { .. } => Vec::new(),
            Pick::Square => Vec::new(),
            // Whoever stands there.
            Pick::Spot { .. } => {
                let there = (0..self.count()).map(|u| {
                    let each: Vec<Lit> = (0..TILES).map(|p| self.model.and([play, step.aim[p], s.on[u][p]])).collect();
                    self.model.or(each)
                });
                let there: Vec<Lit> = there.collect();
                for u in (0..there.len()).filter(|&u| stage.aimed && position.units[u].traits.closed) {
                    self.model.any([!there[u], s.silenced[u]]);
                }
                there
            }
            Pick::Middle => {
                let m = &mut self.model;
                let is_inside = |p: Tile| (1..COLUMNS - 1).contains(&xy(p).0) && (1..ROWS - 1).contains(&xy(p).1);
                if step.centre.iter().all(|&lit| lit == FALSE) {
                    step.centre = std::array::from_fn(|p| if is_inside(p) { m.lit() } else { FALSE });
                    m.exactly_one(step.centre.into_iter().chain([!play]));
                    Vec::new()
                } else {
                    unreachable!("two cards that turn the board are refused with the position")
                }
            }
            &Pick::Unit { side, generals, race, only, near, weakest, most_atk, ranged, side_of_source, other, damaged, into_front } => {
                let mut joined = seen.joined.clone();
                let is_for_eggs = stage.does.iter().any(|does| matches!(does, Does::Egg { .. }));
                // Without luck the unit that comes by chance is never chosen, but it may be one that could be. So if nobody else
                // can be chosen, or it may be the weakest, the card isn't played.
                let can: Vec<Lit> = (0..self.count())
                    .map(|u| {
                        let unit = &position.units[u];
                        if only.is_some_and(|only| unit.id != only) {
                            return FALSE;
                        }
                        // An egg with nothing in it.
                        if is_for_eggs && is_egg(unit.id) && !unit.full {
                            return FALSE;
                        }
                        if unit.general && !generals || race.is_some_and(|race| unit.race != Some(race)) || ranged && !unit.traits.ranged {
                            return FALSE;
                        }
                        let there = match side {
                            Side::Ally => seen.own[u],
                            Side::Enemy => seen.foe[u],
                            Side::Any => s.live[u],
                        };
                        let near = match near {
                            None => TRUE,
                            Some(Beside::Source) => {
                                let maybe = if s.unsure[u] == FALSE { FALSE } else { self.maybe_near_spot(s, step, play) };
                                let maybe = self.model.and([maybe, s.unsure[u]]);
                                let is = self.near_spot(s, step, play, u);
                                self.model.or([maybe, is])
                            }
                            Some(Beside::OurGeneral) => {
                                let is = self.next_to(s, &mut joined, u, position.general);
                                self.model.or([s.unsure[u], is])
                            }
                        };
                        let again: Vec<Lit> = before.iter().filter_map(|picks| picks.get(u)).map(|&lit| !lit).collect();
                        let shoots = if ranged { !s.silenced[u] } else { TRUE };
                        let is_weak = match most_atk {
                            Some(most) if there != FALSE => !self.model.is_at_least(&seen.atk[u], most + 1),
                            _ => TRUE,
                        };
                        let is_hurt = match damaged {
                            Some(wanted) if there != FALSE => {
                                let hurt = self.model.is_at_least(&(s.max_hp[u].clone() - s.hp[u].clone()), 1);
                                if wanted { hurt } else { !hurt }
                            }
                            _ => TRUE,
                        };
                        let is_spent = if is_for_eggs { s.duds[u] } else { FALSE };
                        self.model.and(again.into_iter().chain([play, there, near, shoots, is_weak, is_hurt, !is_spent]))
                    })
                    .collect();
                let m = &mut self.model;
                let picked: Vec<Lit> = can.iter().map(|&can| if can == FALSE { FALSE } else { m.lit() }).collect();
                for (u, (&pick, &can)) in picked.iter().zip(&can).enumerate() {
                    m.implies(&[pick], [can]);
                    m.any([!pick, !s.unsure[u]]);
                }
                // If nobody else can be chosen, the card can't be played.
                for u in (0..picked.len()).filter(|&u| stage.aimed && position.units[u].traits.aloof) {
                    m.any([!picked[u], s.mine[u], s.silenced[u]]);
                }
                for u in (0..picked.len()).filter(|&u| stage.aimed && position.units[u].traits.closed) {
                    m.any([!picked[u], s.silenced[u]]);
                }
                for u in (0..picked.len()).filter(|&u| picked[u] != FALSE) {
                    for v in (0..picked.len()).filter(|&v| weakest && v != u) {
                        m.at_least(&(seen.atk[v].clone() - seen.atk[u].clone()), 0, &[picked[u], can[v]]);
                    }
                }
                // The first choice of a spell and the second of a pair have to be made, others only if they can be.
                let is_needed = place == 0 && !is_unit || side_of_source || other;
                let any = if is_needed { play } else { m.or(can.iter().copied()) };
                m.exactly_one(picked.iter().copied().chain([!any]));
                if side_of_source || other {
                    for a in 0..picked.len() {
                        for b in 0..picked.len() {
                            if a >= b {
                                m.any([!before[0][a], !picked[b]]); // the other way around is the same
                            } else if side_of_source {
                                m.implies(&[before[0][a], picked[b], s.mine[a]], [s.mine[b]]);
                                m.implies(&[before[0][a], picked[b], s.mine[b]], [s.mine[a]]);
                            }
                        }
                    }
                }
                if into_front {
                    for p in 0..TILES {
                        let to = beside(p, 1).map(|q| step.to[q]);
                        m.implies(&[play, s.on[position.general][p]], to);
                    }
                }
                picked
            }
        }
    }

    /// The chosen tile is no farther than this from the unit that goes there.
    /// If none is free, nobody goes, and the answer is false. The card can be played all the same. A new minion has already
    /// taken its own tile.
    #[allow(clippy::too_many_arguments)]
    fn stay_within(
        &mut self,
        within: i32,
        play: Lit,
        is_general: bool,
        before: Option<&Vec<Lit>>,
        is_unit: bool,
        s: &State,
        seen: &Seen,
        step: &Step,
    ) -> Lit {
        let one = [play];
        let who: Vec<(usize, Lit)> = match before {
            Some(picks) if !is_general => picks.iter().copied().enumerate().collect(),
            _ => one.iter().map(|&play| (self.position.general, play)).collect(),
        };
        let room = self.model.lit();
        self.model.any([play, room]);
        for (u, goes) in who.into_iter().filter(|(_, lit)| *lit != FALSE) {
            for p in (0..TILES).filter(|&p| s.on[u][p] != FALSE) {
                let near: Vec<Tile> = (0..TILES).filter(|&q| q != p && distance(p, q) <= within).collect();
                let m = &mut self.model;
                let free: Vec<Lit> =
                    near.iter().map(|&q| m.and([!seen.own_at[q], !seen.foe_at[q], if is_unit { !step.spot[q] } else { TRUE }])).collect();
                let free = m.or(free);
                m.implies(&[goes, s.on[u][p], room], [free]);
                m.implies(&[goes, s.on[u][p], !room], [!free]);
                m.implies(&[goes, s.on[u][p], room], near.iter().map(|&q| step.to[q]));
            }
        }
        room
    }

    #[allow(clippy::too_many_arguments)]
    fn effect(
        &mut self,
        does: &Does,
        play: Lit,
        picked: &[Lit],
        first: &[Lit],
        rule: &Rule,
        s: &State,
        seen: &Seen,
        step: &Step,
        live: &[Lit],
        c: &mut Changes,
    ) {
        let position = self.position;
        let targets: Vec<(usize, Lit)> = picked.iter().copied().enumerate().filter(|(_, lit)| *lit != FALSE).collect();
        match *does {
            Does::Damage(amount) => {
                if rule.is_spell() {
                    c.spell_hits.extend(targets.iter().copied());
                }
                targets.iter().for_each(|&(u, is)| c.damage[u] += Sum::from(is) * amount);
            }
            Does::Buff(buff) => {
                for (u, is) in targets {
                    c.atk[u] += Sum::from(is) * buff.atk;
                    c.hp[u] += Sum::from(is) * buff.hp;
                }
            }
            Does::BuffPerHit(buff) => {
                for (u, is) in targets {
                    let times = self.model.when(is, &s.wounds);
                    c.atk[u] += times.clone() * buff.atk;
                    c.hp[u] += times * buff.hp;
                }
            }
            Does::BuffTribe { race, others, buff } => {
                for (u, is) in targets.into_iter().filter(|&(u, _)| (position.units[u].race == Some(race)) != others) {
                    c.atk[u] += Sum::from(is) * buff.atk;
                    c.hp[u] += Sum::from(is) * buff.hp;
                }
            }
            // Only for our General: see stage().
            Does::Rebase(buff) => {
                for (u, is) in targets {
                    let (m, base) = (&mut self.model, position.units[u].base);
                    c.atk[u] += Sum::from(is) * (buff.atk - base.atk);
                    c.hp[u] += Sum::from(is) * (buff.hp - base.hp);
                    c.healing[u] += m.when(is, &(s.max_hp[u].clone() - s.hp[u].clone()));
                }
            }
            Does::Heal(amount) => {
                for (u, is) in targets {
                    let m = &mut self.model;
                    let lost = s.max_hp[u].clone() - s.hp[u].clone();
                    let lost = m.when(s.live[u], &lost);
                    let healed = m.min(&[lost, amount.into()]);
                    let healed = m.when(is, &healed);
                    c.healed += m.is_at_least(&healed, 1);
                    c.healing[u] += healed;
                }
            }
            Does::BuffPerArtifact(atk) => {
                let worn: Vec<Lit> = s.durability.iter().map(|left| self.model.is_at_least(left, 1)).collect();
                for (u, is) in targets {
                    c.atk[u] += self.model.when(is, &(sum(worn.iter().copied()) * atk));
                }
            }
            Does::Blind => targets.iter().for_each(|&(u, is)| c.blinded[u].push(is)),
            Does::Stun => targets.iter().for_each(|&(u, is)| c.stunned[u].push(is)),
            Does::Double => targets.iter().for_each(|&(u, is)| c.doubles[u].push(is)),
            Does::Harmless => targets.iter().for_each(|&(u, is)| c.harmless[u].push(is)),
            Does::Silence => targets.iter().for_each(|&(u, is)| c.silenced[u].push(is)),
            Does::Dispel(Tiles::Chosen) => (0..TILES).for_each(|p| c.dispelled[p].push(self.model.and([play, step.aim[p]]))),
            Does::Dispel(Tiles::Square) => {
                for p in 0..TILES {
                    c.dispelled[p].push(self.in_square(step, play, p));
                }
            }
            Does::Spread(id) => {
                let kind = self.position.creeps.iter().position(|creep| creep.id == id).expect("a kind for all creep");
                for p in 0..TILES {
                    c.spread[kind][p].push(self.in_square(step, play, p));
                }
            }
            Does::Dispel(Tiles::AroundOurGeneral) => {
                for p in 0..TILES {
                    let each: Vec<Lit> = around(p).map(|q| s.on[position.general][q]).collect();
                    let is = self.model.or(each);
                    c.dispelled[p].push(self.model.and([play, is]));
                }
            }
            Does::Blast => targets.iter().for_each(|&(u, is)| c.blast[u].push(is)),
            Does::Provoke => targets.iter().for_each(|&(u, is)| c.provokes[u].push(is)),
            Does::Frenzy => targets.iter().for_each(|&(u, is)| c.frenzy[u].push(is)),
            Does::Deadly => targets.iter().for_each(|&(u, is)| c.deadly[u].push(is)),
            Does::Fly => targets.iter().for_each(|&(u, is)| c.flying[u].push(is)),
            Does::AttackFollowsHealth => targets.iter().for_each(|&(u, is)| c.bonded[u].push(is)),
            Does::Immune => targets.iter().for_each(|&(u, is)| c.immune[u].push(is)),
            Does::Unafraid => targets.iter().for_each(|&(u, is)| c.unafraid[u].push(is)),
            Does::Scholar => targets.iter().for_each(|&(u, is)| c.scholar[u].push(is)),
            Does::Grow(_) => targets.iter().for_each(|&(u, is)| c.grows[u].push(is)),
            Does::Ready => targets.iter().for_each(|&(u, is)| c.ready[u].push(is)),
            Does::Curse(_) => targets.iter().for_each(|&(u, is)| c.cursed[u].push(is)),
            Does::Kill | Does::Consume => targets.iter().for_each(|&(u, is)| c.killed[u].push(is)),
            Does::AddHealthToAttack => {
                for (u, is) in targets {
                    let now = s.hp[u].clone() + c.learnt_hp[u].clone();
                    c.atk[u] += self.model.when(is, &now);
                }
            }
            Does::Martyr => {
                for general in [position.general, position.enemy] {
                    let m = &mut self.model;
                    let mut given = Sum::default();
                    for &(u, is) in &targets {
                        if position.units[u].mine == position.units[general].mine {
                            given += m.when(is, &s.hp[u]);
                        }
                    }
                    let lost = s.max_hp[general].clone() - s.hp[general].clone();
                    let lost = m.when(s.live[general], &lost);
                    let healed = m.min(&[given, lost]);
                    c.healed += m.is_at_least(&healed, 1);
                    c.healing[general] += healed;
                }
                targets.iter().for_each(|&(u, is)| c.killed[u].push(is));
            }
            Does::SourceBecomesCopy => {
                let own = position.kinds.iter().find(|copies| copies.rule.id == rule.id).expect("its own kind").units[0];
                let chosen = self.model.or(picked.iter().copied());
                c.arrives[own] = self.model.and([play, !chosen]);
                let mut known: BTreeSet<usize> = BTreeSet::new();
                for (new, unit) in position.units.iter().enumerate() {
                    if matches!(unit.arrives, Arrives::CopyOf { kind } if position.kinds[kind].rule.id == rule.id) {
                        c.like[new] = unit.like.iter().map(|&like| (like, picked[like])).filter(|&(_, is)| is != FALSE).collect();
                        c.arrives[new] = self.model.or(c.like[new].iter().map(|&(_, is)| is));
                        known.extend(&unit.like);
                    }
                }
                c.unknown.extend((0..picked.len()).filter(|u| picked[*u] != FALSE && !known.contains(u)).map(|u| picked[u]));
            }
            Does::SwapStats => targets.iter().for_each(|&(u, is)| c.swapped[u].push(is)),
            Does::Transform(_) => {
                for (u, is) in targets {
                    c.becomes[u].push(is);
                    c.leaves[u].push(is);
                    c.killed[u].push(is);
                }
            }
            Does::Egg { .. } => targets.iter().for_each(|&(u, is)| c.eggs[u].push(is)),
            Does::Renew => targets.iter().for_each(|&(u, is)| c.renewed[u].push(is)),
            Does::Take(_) => {
                for (u, is) in targets {
                    c.taken[u].push(is);
                    c.killed[u].push(is);
                }
            }
            Does::ReturnToHand => {
                for (u, is) in targets {
                    c.leaves[u].push(is);
                    c.killed[u].push(is);
                    // To the hand of whoever has it now.
                    let ours = self.model.and([is, s.mine[u]]);
                    match position.kind_of(position.units[u].id) {
                        _ if ours == FALSE => {}
                        Some(kind) => c.given[kind] += ours,
                        None => c.unknown.push(ours),
                    }
                }
            }
            Does::CopyToHand => {
                for (u, is) in targets {
                    match position.kind_of(kept(position.units[u].id)) {
                        Some(kind) => c.given[kind] += is,
                        None => c.unknown.push(is),
                    }
                }
            }
            Does::HealthBecomesAttack => targets.iter().for_each(|&(u, is)| c.equal[u].push(is)),
            Does::DamageAround(amount) => {
                let mut joined = seen.joined.clone();
                for v in (0..self.count()).filter(|&v| seen.foe[v] != FALSE) {
                    let mut each = Vec::new();
                    for &(u, is) in targets.iter().filter(|(u, _)| *u != v) {
                        let near = self.next_to(s, &mut joined, u, v);
                        each.push(self.model.and([is, near]));
                    }
                    let any = self.model.or(each);
                    let hurt = self.model.and([any, seen.foe[v]]);
                    c.damage[v] += Sum::from(hurt) * amount;
                    if rule.is_spell() {
                        c.spell_hits.push((v, hurt));
                    }
                }
            }
            Does::Convert => targets.iter().for_each(|&(u, is)| c.sides[u].push(is)),
            Does::Exchange => {
                let mut joined = seen.joined.clone();
                for &(u, is) in &targets {
                    c.sides[u].push(is);
                    for v in 0..self.count() {
                        if v == u || position.units[v].general || seen.foe[v] == FALSE {
                            continue;
                        }
                        let near = self.next_to(s, &mut joined, u, v);
                        let m = &mut self.model;
                        let weaker = m.is_at_least(&(seen.atk[u].clone() - seen.atk[v].clone()), 1);
                        let turned = m.and([is, near, seen.foe[v], weaker]);
                        c.sides[v].push(turned);
                    }
                }
            }
            Does::SwapWithSource if rule.is_unit => {
                let own = &position.kinds.iter().find(|copies| copies.rule.id == rule.id).expect("its own kind").units;
                for &new in own {
                    for &(u, is) in &targets {
                        let swap = self.model.and([c.arrives[new], is]);
                        if swap != FALSE {
                            c.swaps.push((new, u, swap));
                        }
                    }
                }
            }
            Does::SwapWithSource => {
                for (a, &first) in first.iter().enumerate() {
                    for &(b, second) in targets.iter().filter(|(b, _)| a < *b) {
                        let swap = self.model.and([first, second]);
                        c.takes_place.extend([(a, b, swap), (b, a, swap)].into_iter().filter(|(_, _, lit)| *lit != FALSE));
                    }
                }
            }
            Does::ToFrontOfGeneral => targets.iter().for_each(|&(u, is)| c.goes[u].push(is)),
            Does::ToBehindGeneral => {
                // It stays where it is if there is no such tile, or someone on it.
                let m = &mut self.model;
                let mut free = Vec::new();
                for p in 0..TILES {
                    let here = s.on[position.general][p];
                    if let Some(q) = beside(p, -1).filter(|_| here != FALSE) {
                        let is_free = m.or([seen.own_at[q], seen.foe_at[q]]);
                        free.push(m.and([here, !is_free]));
                        m.implies(&[play, here, !is_free], [step.to[q]]);
                    }
                }
                let free = m.or(free);
                for (u, is) in targets {
                    c.goes[u].push(m.and([is, free]));
                }
            }
            Does::GeneralGoes => {
                let goes = self.model.and([play, c.room]);
                c.goes[position.general].push(goes);
            }
            Does::SourceGoes => {
                let is_hurt = rule.stages[0].does.iter().any(|does| matches!(does, Does::Damage(_)));
                for (u, &is) in first.iter().enumerate().filter(|(_, lit)| **lit != FALSE) {
                    let goes = self.model.and([is, c.room, if is_hurt { live[u] } else { TRUE }]);
                    c.goes[u].push(goes);
                }
            }
            Does::Rotate(amount) => {
                c.turns = play;
                for u in 0..self.count() {
                    if s.live[u] == FALSE {
                        continue;
                    }
                    let m = &mut self.model;
                    let inside = m.lit();
                    m.implies(&[inside], [play]);
                    m.implies(&[inside], [s.live[u]]);
                    for centre in (0..TILES).filter(|&p| step.centre[p] != FALSE) {
                        for p in (0..TILES).filter(|&p| s.on[u][p] != FALSE) {
                            let is_in = p == centre || is_adjacent(p, centre);
                            m.implies(&[step.centre[centre], s.on[u][p]], [if is_in { inside } else { !inside }]);
                        }
                    }
                    c.damage[u] += Sum::from(inside) * amount;
                }
            }
            Does::SummonInFrontOfEnemies(_) => {
                let m = &mut self.model;
                for (new, unit) in position.units.iter().enumerate() {
                    let Arrives::InFrontOf { kind, unit: v } = unit.arrives else { continue };
                    if position.kinds[kind].rule.id != rule.id {
                        continue;
                    }
                    let arrives = m.lit();
                    m.implies(&[arrives], [play]);
                    m.implies(&[arrives], [seen.foe[v]]);
                    for p in (0..TILES).filter(|&p| s.on[v][p] != FALSE) {
                        match beside(p, -1) {
                            None => m.any([!arrives, !s.on[v][p]]),
                            Some(q) => {
                                let taken = m.or([seen.own_at[q], seen.foe_at[q]]);
                                m.any([!arrives, !s.on[v][p], !taken]);
                                m.implies(&[play, seen.foe[v], s.on[v][p]], [arrives, taken]); // it can be ours by now
                            }
                        }
                    }
                    c.arrives[new] = arrives;
                }
            }
            Does::Summon(_) | Does::SummonAgain | Does::Clone | Does::Scatter(..) => {} // see summon(), clone_unit() and scatter()
            Does::Flash | Does::Thrift { .. } | Does::Discount(_) => {}                 // see flash(), thrift() and discount()
            Does::PutInHand(_) | Does::Draw(_) | Does::Fetch(..) | Does::StealHand | Does::HealOurGeneral(_) => {} // counted in play()
        }
    }

    /// Whether a tile is one of the four that a card is played on.
    fn in_square(&mut self, step: &Step, play: Lit, p: Tile) -> Lit {
        let (x, y) = xy(p);
        let from = [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().filter_map(|(dx, dy)| tile(x - dx, y - dy));
        let each: Vec<Lit> = from.map(|q| step.aim[q]).collect();
        let is = self.model.or(each);
        self.model.and([play, is])
    }
}
