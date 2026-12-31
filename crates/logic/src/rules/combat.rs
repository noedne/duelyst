//! Attacks: who can be reached, who is hit and how hard, and who strikes back.

use super::*;

/// Where the attack comes from and goes to, and how it gets there.
struct Reach {
    from: [Lit; TILES],
    to: [Lit; TILES],
    /// Whether there is an attack at all.
    hits: Lit,
    ranged: Lit,
    /// Whether the attacker has Blast.
    blast: Lit,
    /// Whether its target is in a line with it, and in which of the `WAYS`.
    in_line: Lit,
    line_of: [Lit; 4],
    /// Blast, with its target in a line: all of the line is hit.
    sweeps: Lit,
}
/// Who is hit.
struct Hit {
    frenzy: Lit,
    /// Whether anyone can be hit who isn't next to the attacker. Only then is `close` known.
    far: bool,
    close: Vec<Lit>,
    struck: Vec<Lit>,
    /// Hit by a Blast without being its target. Those strike back, unlike those hit by Frenzy. Nobody is hit by both: Frenzy only does
    /// something if the target is next to the attacker, and all others in that line are farther away.
    in_blast: Vec<Lit>,
}
impl Hit {
    /// Whether one attack can hit several.
    fn several(&self, reach: &Reach) -> bool {
        self.frenzy != FALSE || reach.blast != FALSE
    }
}
/// Attacks from behind, and answers from behind.
struct Behind {
    /// By artifact, whether it still works.
    works: Vec<Lit>,
    /// By unit, whether our attacker is behind it.
    is: Vec<Lit>,
    /// By unit, whether it can't strike back for that.
    stab: Vec<Lit>,
    /// Generals don't strike back.
    fearless: Lit,
    /// What each adds if it strikes back from behind our attacker, one tile to the left of it.
    answer: Vec<Sum>,
}
struct Blow {
    /// Without what depends on who is hit.
    force: Sum,
    /// Who is hurt by it.
    hurts: Vec<Lit>,
    /// What it does to each.
    dealt: Vec<Sum>,
    /// The attacker does no damage to Generals.
    spares: Lit,
}
/// Who strikes back.
struct Answers {
    by: Vec<Lit>,
    /// Whether it is a minion that they strike.
    minion: Lit,
}

/// Whether the attacker has an ability, and hasn't lost it by being silenced.
fn attacker_with(m: &mut Model, s: &State, step: &Step, has: impl Fn(usize) -> bool) -> Lit {
    let each: Vec<Lit> = (0..step.attacks.len()).filter(|&u| has(u)).map(|u| m.and([step.attacks[u], !s.silenced[u]])).collect();
    m.or(each)
}
/// Whether this is true of the attacker.
fn attacker_that(m: &mut Model, step: &Step, is: &[Lit]) -> Lit {
    let each: Vec<Lit> = step.attacks.iter().zip(is).map(|(&attacks, &is)| m.and([attacks, is])).collect();
    m.or(each)
}
impl Game<'_> {
    pub(super) fn combat(&mut self, s: &State, seen: &Seen, step: &Step, live: &[Lit], c: &mut Changes) {
        let hits = self.model.or(step.attacks.iter().copied());
        self.model.exactly_one(step.target.iter().copied().chain([!hits]));
        if hits == FALSE {
            return;
        }
        let reach = self.reach(s, seen, step, hits);
        let hit = self.hit(s, seen, step, &reach);
        // Silence comes before the blow, and before the answer.
        let silencing = self.hush(s, seen, step, &hit, c);
        let (s, seen) = silencing.as_ref().map_or((s, seen), |(s, seen)| (s, seen));
        let behind = self.behind(s, step, &reach, &hit);
        c.struck = hit.struck.clone();
        let blow = self.blow(s, seen, step, &reach, &hit, &behind, c);
        self.special_blows(s, seen, step, &reach, &hit, &blow, c);
        let weaker = self.weaken(s, seen, step, &blow, c);
        let seen = weaker.as_ref().unwrap_or(seen);
        let answers = self.answers(s, seen, step, &hit, &behind);
        let strikes = self.strike_back(s, seen, step, &reach, &hit, &blow, &answers, &behind, c);
        self.spawn(s, step, &blow, live, c);
        self.chill(s, step, &hit, c);
        self.trample(s, step, &reach, &hit, &blow, &answers, &strikes, c);
        self.pierce(s, step, &blow, &answers, &strikes, c);
        self.drain(s, step, &blow, &strikes, c);
        self.tend(s, seen, step, &blow, &answers, c);
        self.joined_attack(s, seen, step, live, &reach.from, &blow, c);
    }

    /// How things are for the target once an attacker has silenced it, if one of ours does that.
    fn hush(&mut self, s: &State, seen: &Seen, step: &Step, hit: &Hit, c: &mut Changes) -> Option<(State, Seen)> {
        let position = self.position;
        let m = &mut self.model;
        let hushes = attacker_with(m, s, step, |u| position.units[u].traits.hushes);
        if hushes == FALSE {
            return None;
        }
        let (mut s, mut seen) = (s.clone(), seen.clone());
        for v in (0..position.units.len()).filter(|&v| hit.struck[v] != FALSE) {
            let hush = m.and([hushes, hit.struck[v]]);
            c.silenced[v].push(hush);
            if position.units[v].traits.still {
                s.silenced[v] = m.or([s.silenced[v], hush]);
                continue;
            }
            let mut plain = Sum::from(position.units[v].base.atk) + seen.rally[v].clone() + seen.led[v].clone();
            if v == position.enemy {
                for (worn, left) in position.theirs.iter().zip(&s.theirs) {
                    plain += Sum::from(m.is_at_least(left, 1)) * worn.gives.atk;
                }
            }
            if plain != seen.atk[v] {
                let ranges = [m.range(&plain), m.range(&seen.atk[v])];
                let now = m.int(ranges[0].0.min(ranges[1].0), ranges[0].1.max(ranges[1].1));
                m.equal(now.clone(), plain, &[hush]);
                m.equal(now.clone(), seen.atk[v].clone(), &[!hush]);
                seen.atk[v] = now;
            }
            s.silenced[v] = m.or([s.silenced[v], hush]);
            for has in [&mut s.immune[v], &mut s.bonded[v], &mut s.deadly[v]] {
                *has = m.and([*has, !hush]);
            }
        }
        Some((s, seen))
    }

    /// Who can be reached.
    fn reach(&mut self, s: &State, seen: &Seen, step: &Step, hits: Lit) -> Reach {
        let (position, units) = (self.position, self.count());
        let traits = |u: usize| &position.units[u].traits;
        let from = self.place_of(s, &step.attacks, hits);
        let to = self.place_of(s, &step.target, hits);
        let provokers = self.provokers(s);
        let m = &mut self.model;
        for u in 0..units {
            m.implies(&[step.attacks[u]], [seen.own[u]]);
            m.implies(&[step.attacks[u]], [!s.attacked[u]]);
            m.implies(&[step.attacks[u]], [!s.stunned[u]]);
            m.implies(&[step.target[u]], [seen.foe[u]]);
            // Whom it can choose, and who can be chosen.
            let foes = |general: bool| (0..units).filter(move |&v| position.units[v].general == general);
            let barred: Vec<usize> = match traits(u).aims {
                Aims::Anyone => Vec::new(),
                Aims::Minions => foes(true).collect(),
                Aims::Generals => foes(false).collect(),
            };
            for v in barred {
                m.any([!step.attacks[u], !step.target[v], s.silenced[u]]);
            }
            match traits(u).hides {
                Some(Hides::Always) => m.implies(&[step.target[u]], [s.silenced[u]]),
                Some(Hides::WhileUnhurt) if step.target[u] != FALSE => {
                    let hurt = m.is_at_least(&(s.max_hp[u].clone() - s.hp[u].clone()), 1);
                    m.implies(&[step.target[u]], [s.silenced[u], hurt]);
                }
                _ => {}
            }
        }

        let ranged = attacker_with(m, s, step, |u| traits(u).ranged);
        let mut blasts: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.blast[u]])).collect();
        for (_, left) in position.worn.iter().zip(&s.durability).filter(|(worn, _)| worn.gives.blast) {
            let works = m.is_at_least(left, 1);
            blasts.push(m.and([step.attacks[position.general], works]));
        }
        let blast = m.or(blasts);
        let (mut in_line, mut line_of) = (FALSE, [FALSE; 4]);
        if blast != FALSE {
            line_of = std::array::from_fn(|_| m.lit());
            in_line = m.or(line_of);
            m.at_most_one(line_of);
            m.implies(&[in_line], [hits]);
            for p in 0..TILES {
                for (way, &is_way) in WAYS.iter().zip(&line_of) {
                    m.implies(&[from[p], is_way], line(p, *way).map(|q| to[q]));
                    for q in line(p, *way) {
                        m.implies(&[from[p], to[q]], [is_way]);
                    }
                }
            }
        }
        let sweeps = m.and([blast, in_line]);
        // A provoked unit has to attack one next to it that provokes it.
        let provoked = if provokers.iter().all(|&lit| lit == FALSE) { FALSE } else { m.lit() };
        if provoked != FALSE {
            m.implies(&[provoked], [hits]);
            for p in 0..TILES {
                m.implies(&[from[p], provoked], around(p).map(|q| provokers[q]));
                for q in around(p) {
                    m.implies(&[from[p], provokers[q]], [provoked]);
                }
            }
        }
        // A Ranged unit has to attack an enemy that lures it, from anywhere, or one next to it that provokes it.
        let lures: Vec<usize> = (0..units).filter(|&v| traits(v).lures && step.target[v] != FALSE).collect();
        let is_there: Vec<Lit> = lures.iter().map(|&v| m.and([seen.foe[v], !s.silenced[v]])).collect();
        let is_there = m.or(is_there);
        let lured = m.and([ranged, is_there]);
        let follows: Vec<Lit> = lures.iter().map(|&v| m.and([lured, step.target[v], !s.silenced[v]])).collect();
        let follows = m.or(follows);
        m.implies(&[lured], [follows, provoked]);
        for p in 0..TILES {
            m.implies(&[from[p]], around(p).map(|q| to[q]).chain([ranged, sweeps]));
            m.implies(&[from[p], provoked], around(p).map(|q| to[q]).chain([follows]));
            m.implies(&[to[p], provoked], [provokers[p], follows]);
        }
        Reach { from, to, hits, ranged, blast, in_line, line_of, sweeps }
    }

    /// Who is hit. Only a Ranged or a Blast attack can hit someone who isn't next to the attacker.
    fn hit(&mut self, s: &State, seen: &Seen, step: &Step, reach: &Reach) -> Hit {
        let units = self.count();
        let &Reach { from, hits, ranged, blast, in_line, line_of, sweeps, .. } = reach;
        let m = &mut self.model;
        let frenzy = attacker_that(m, step, &s.frenzy);
        let far = ranged != FALSE || blast != FALSE;
        let mut close = vec![FALSE; units];
        let mut struck = step.target.to_vec();
        for v in (0..units).filter(|&v| step.target[v] != FALSE) {
            if far || frenzy != FALSE {
                let near = m.lit();
                m.implies(&[near], [hits]);
                m.implies(&[near], [s.live[v]]);
                for p in 0..TILES {
                    m.implies(&[from[p], near], around(p).map(|q| s.on[v][q]));
                    for q in around(p) {
                        m.implies(&[from[p], s.on[v][q]], [near]);
                    }
                }
                close[v] = near;
            }
        }
        // From afar it only hits its target.
        let frenzy = if !far || frenzy == FALSE {
            frenzy
        } else {
            let each: Vec<Lit> = (0..units).map(|v| m.and([step.target[v], close[v]])).collect();
            let near = m.or(each);
            m.and([frenzy, near])
        };
        let mut in_blast = vec![FALSE; units];
        for v in (0..units).filter(|&v| step.target[v] != FALSE) {
            if frenzy != FALSE {
                let swept = m.and([frenzy, close[v], seen.foe[v]]);
                struck[v] = m.or([struck[v], swept]);
            }
            if blast != FALSE {
                let there = m.lit();
                m.implies(&[there], [in_line]);
                for p in 0..TILES {
                    for (way, &is_way) in WAYS.iter().zip(&line_of) {
                        m.implies(&[from[p], is_way, there], line(p, *way).map(|q| s.on[v][q]));
                        for q in line(p, *way) {
                            m.implies(&[from[p], is_way, s.on[v][q]], [there]);
                        }
                    }
                }
                in_blast[v] = m.and([sweeps, there, seen.foe[v]]);
                struck[v] = m.or([struck[v], in_blast[v]]);
            }
        }
        Hit { frenzy, far, close, struck, in_blast }
    }

    fn behind(&mut self, s: &State, step: &Step, reach: &Reach, hit: &Hit) -> Behind {
        let (position, units, general) = (self.position, self.count(), self.position.general);
        let traits = |u: usize| &position.units[u].traits;
        let &Reach { from, to, .. } = reach;
        let m = &mut self.model;
        let works: Vec<Lit> = s.durability.iter().map(|left| m.is_at_least(left, 1)).collect();
        let mut stab = vec![FALSE; units];
        let has_stab = |u: usize| {
            step.attacks[u] != FALSE && (traits(u).backstab > 0 || u == general && position.worn.iter().any(|worn| worn.gives.backstab > 0))
        };
        let fearless: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.unafraid[u]])).collect();
        let fearless = m.or(fearless);
        let mut from_behind = vec![Sum::default(); units];
        for v in (0..units).filter(|&v| traits(v).backstab > 0 && step.target[v] != FALSE) {
            let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, -1).map(|q| m.and([from[p], s.on[v][q]]))).collect();
            let each = m.or(each);
            let works = m.and([each, !s.silenced[v]]);
            from_behind[v] = Sum::from(works) * traits(v).backstab;
        }
        let masks = position.theirs.iter().zip(&s.theirs).filter(|(worn, _)| worn.gives.backstab > 0 && step.target[position.enemy] != FALSE);
        for (worn, left) in masks {
            let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, -1).map(|q| m.and([from[p], s.on[position.enemy][q]]))).collect();
            let each = m.or(each);
            let there = m.is_at_least(left, 1);
            from_behind[position.enemy] += Sum::from(m.and([each, there])) * worn.gives.backstab;
        }
        // Behind an enemy is one tile to the right of it.
        let mut behind = vec![FALSE; units];
        if (0..units).any(has_stab) {
            if hit.several(reach) {
                for v in (0..units).filter(|&v| hit.struck[v] != FALSE) {
                    let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, 1).map(|q| m.and([s.on[v][p], from[q]]))).collect();
                    behind[v] = m.or(each);
                }
            } else {
                let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, 1).map(|q| m.and([to[p], from[q]]))).collect();
                behind = vec![m.or(each); units];
            }
            let each: Vec<Lit> = (0..units)
                .filter(|&u| has_stab(u))
                .map(|u| {
                    let stabs = position.worn.iter().zip(&works).filter(|(worn, _)| worn.gives.backstab > 0);
                    let has = if traits(u).backstab > 0 { TRUE } else { m.or(stabs.map(|(_, &works)| works)) };
                    m.and([step.attacks[u], has, if traits(u).backstab > 0 { !s.silenced[u] } else { TRUE }])
                })
                .collect();
            let has = m.or(each);
            stab = behind.iter().map(|&behind| m.and([has, behind])).collect();
        }
        Behind { works, is: behind, stab, fearless, answer: from_behind }
    }

    /// How hard the attacker hits, and what it gains by that.
    #[allow(clippy::too_many_arguments)]
    fn blow(&mut self, s: &State, seen: &Seen, step: &Step, reach: &Reach, hit: &Hit, behind: &Behind, c: &mut Changes) -> Blow {
        let (position, units, general) = (self.position, self.count(), self.position.general);
        let traits = |u: usize| &position.units[u].traits;
        let m = &mut self.model;
        let most = (0..units).filter(|&u| step.attacks[u] != FALSE).map(|u| m.range(&seen.atk[u]).1 + traits(u).backstab).max().unwrap_or(0);
        let blow = m.int(0, most + position.worn.iter().map(|worn| worn.gives.backstab).sum::<i64>());
        m.equal(blow.clone(), 0, &[!reach.hits]);
        let several = hit.several(reach);
        // What only some of those get who are hit.
        let mut more = vec![Sum::default(); units];
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE) {
            m.at_least(&seen.atk[u], 1, &[step.attacks[u]]);
            let mut stabs: Vec<(Lit, i64)> = Vec::new();
            if traits(u).backstab > 0 {
                stabs.push((!s.silenced[u], traits(u).backstab));
            }
            if u == general {
                stabs.extend(position.worn.iter().zip(&behind.works).map(|(worn, &works)| (works, worn.gives.backstab)).filter(|stab| stab.1 > 0));
            }
            let mut force = seen.atk[u].clone();
            for (works, by) in stabs {
                if several {
                    for v in (0..units).filter(|&v| hit.struck[v] != FALSE) {
                        let adds = m.and([step.attacks[u], works, behind.is[v]]);
                        more[v] += Sum::from(adds) * by;
                    }
                } else {
                    // Whoever is hit is the target.
                    let adds = m.and([works, behind.is[u]]);
                    force += Sum::from(adds) * by;
                }
            }
            m.equal(blow.clone(), force, &[step.attacks[u]]);
            if traits(u).by_attacking != Buff::default() {
                let grows = m.and([step.attacks[u], !s.silenced[u]]);
                c.atk[u] += Sum::from(grows) * traits(u).by_attacking.atk;
                c.hp[u] += Sum::from(grows) * traits(u).by_attacking.hp;
                // The target is hit first.
                for v in (0..units).filter(|&v| several && hit.struck[v] != FALSE && traits(u).by_attacking.atk != 0) {
                    let later = m.and([grows, !step.target[v]]);
                    more[v] += Sum::from(later) * traits(u).by_attacking.atk;
                }
            }
        }
        let doubles = attacker_with(m, s, step, |u| traits(u).double_to_minions);
        let given: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.doubles[u]])).collect();
        let doubles = m.or(given.into_iter().chain([doubles]));
        let spares: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.harmless[u]])).collect();
        let spares = m.or(spares);
        let (mut hurts, mut dealt) = (vec![FALSE; units], vec![Sum::default(); units]);
        for v in 0..units {
            let harmless = m.and([step.attacks[general], s.unafraid[v]]);
            let spared = if position.units[v].general { spares } else { FALSE };
            hurts[v] = m.and([hit.struck[v], !harmless, !spared, !s.immune[v]]);
            if v == position.enemy && s.shield != FALSE {
                let is = m.and([hit.struck[v], spared]);
                c.blocked = m.or([c.blocked, is]);
            }
            let force = blow.clone() + more[v].clone();
            dealt[v] = m.when(hurts[v], &force);
            if !position.units[v].general {
                let twice = m.and([hurts[v], doubles]);
                dealt[v] += m.when(twice, &force);
            }
            c.damage[v] += dealt[v].clone();
        }
        Blow { force: blow, hurts, dealt, spares }
    }

    /// What an artifact does to whoever our General hurts: before the answer, unlike a stun.
    fn weaken(&mut self, s: &State, seen: &Seen, step: &Step, blow: &Blow, c: &mut Changes) -> Option<Seen> {
        let (position, general) = (self.position, self.position.general);
        let m = &mut self.model;
        let mut works = |has: fn(&Artifact) -> bool| {
            let each = position.worn.iter().zip(&s.durability).filter(|(worn, _)| has(&worn.gives));
            let each: Vec<Lit> = each.map(|(_, left)| m.is_at_least(left, 1)).collect();
            let any = m.or(each);
            m.and([any, step.attacks[general]])
        };
        let (weakens, weakens_generals, freezes) =
            (works(|gives| gives.weakens), works(|gives| gives.weakens_generals), works(|gives| gives.freezes));
        if weakens == FALSE && freezes == FALSE {
            return None;
        }
        let forceful = m.is_at_least(&blow.force, 1);
        let mut seen = seen.clone();
        for v in (0..position.units.len()).filter(|&v| blow.hurts[v] != FALSE) {
            let is_general = position.units[v].general;
            if !is_general {
                c.stunned[v].push(m.and([freezes, blow.hurts[v], forceful]));
            }
            let is = m.and([if is_general { weakens_generals } else { weakens }, blow.hurts[v], forceful]);
            if is != FALSE {
                c.weakened[v].push(is);
                // What others give it still counts. Whoever had none before doesn't strike back.
                let armed = m.is_at_least(&seen.atk[v], 1);
                let is = m.and([is, armed]);
                seen.atk[v] += m.when(is, &(Sum::from(1) - s.atk[v].clone()));
            }
        }
        Some(seen)
    }

    /// A blow that kills whatever it does, and one that draws a card.
    #[allow(clippy::too_many_arguments)]
    fn special_blows(&mut self, s: &State, seen: &Seen, step: &Step, reach: &Reach, hit: &Hit, blow: &Blow, c: &mut Changes) {
        let (position, units, general) = (self.position, self.count(), self.position.general);
        let struck = &hit.struck;
        let m = &mut self.model;
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE && s.deadly[u] != FALSE) {
            for v in (0..units).filter(|&v| struck[v] != FALSE && !position.units[v].general) {
                c.killed[v].push(m.and([step.attacks[u], blow.hurts[v], s.deadly[u]]));
            }
        }
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE && s.scholar[u] != 0.into()) {
            let zealous = self.next_to(s, &mut seen.joined.clone(), u, general);
            let m = &mut self.model;
            let draws = m.and([step.attacks[u], zealous]);
            // Only for a blow that does damage.
            let blows = if hit.frenzy == FALSE && reach.blast == FALSE {
                let spared = m.and([s.harmless[u], struck[position.enemy]]);
                m.and([draws, !spared]).into()
            } else {
                let hurt: Vec<Lit> =
                    (0..units).map(|v| if position.units[v].general { m.and([struck[v], !s.harmless[u]]) } else { struck[v] }).collect();
                m.when(draws, &sum(hurt))
            };
            // As many times as it has been given that.
            for times in 1..=m.range(&s.scholar[u]).1 {
                let has = m.is_at_least(&s.scholar[u], times);
                c.draws += m.when(has, &blows);
            }
        }
    }

    /// Who strikes back. A silenced unit has no abilities to strike back with.
    fn answers(&mut self, s: &State, seen: &Seen, step: &Step, hit: &Hit, behind: &Behind) -> Answers {
        let (position, units) = (self.position, self.count());
        let traits = |u: usize| &position.units[u].traits;
        let Hit { far, close, .. } = hit;
        let m = &mut self.model;
        let minion = m.or((0..units).filter(|&u| !position.units[u].general).map(|u| step.attacks[u]));
        // Striking back does nothing to whoever can't be hurt.
        let immune: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.immune[u]])).collect();
        let immune = m.or(immune);
        let answers: Vec<Lit> = (0..units)
            .map(|v| {
                let shoots = if traits(v).ranged { !s.silenced[v] } else { FALSE };
                let reaches = if *far { m.or([close[v], shoots]) } else { TRUE };
                let dares = if position.units[v].general { !behind.fearless } else { TRUE };
                // Those hit by a Blast strike back as well as the target.
                let struck = m.or([step.target[v], hit.in_blast[v]]);
                // Whoever has no attack doesn't strike back at all, whatever else its blows do.
                let armed = if struck == FALSE { FALSE } else { m.is_at_least(&seen.atk[v], 1) };
                m.and([struck, reaches, dares, !behind.stab[v], !immune, armed])
            })
            .collect();
        Answers { by: answers, minion }
    }

    /// How hard they strike back, all together. Gives that of each if it matters.
    #[allow(clippy::too_many_arguments)]
    fn strike_back(
        &mut self,
        s: &State,
        seen: &Seen,
        step: &Step,
        reach: &Reach,
        hit: &Hit,
        blow: &Blow,
        answers: &Answers,
        behind: &Behind,
        c: &mut Changes,
    ) -> Vec<Sum> {
        let (position, units) = (self.position, self.count());
        let traits = |u: usize| &position.units[u].traits;
        let Answers { by: answers, minion } = answers;
        let m = &mut self.model;
        // Attack that follows health has already dropped with it.
        let mut back_atk = seen.atk.clone();
        for v in (0..units).filter(|&v| s.bonded[v] != FALSE && answers[v] != FALSE) {
            let lost = m.min(&[blow.dealt[v].clone(), s.hp[v].clone()]);
            back_atk[v] = seen.atk[v].clone() - m.when(s.bonded[v], &lost);
        }
        // What it gains by the blow is there already.
        for v in (0..units).filter(|&v| traits(v).by_hits > 0 && answers[v] != FALSE) {
            let gains = m.and([blow.hurts[v], !s.silenced[v]]);
            back_atk[v] += Sum::from(gains) * traits(v).by_hits;
        }
        c.enemy_answers = answers[position.enemy];
        let mut answer = Sum::default();
        let mut strikes = vec![Sum::default(); units];
        if reach.blast == FALSE {
            // Only the chosen target does, so one number is enough.
            let masks: i64 = position.theirs.iter().map(|worn| worn.gives.backstab).sum();
            let most = (0..units).filter(|&v| answers[v] != FALSE).map(|v| {
                (m.range(&seen.atk[v]).1 + traits(v).by_hits) * (1 + i64::from(traits(v).double_to_minions))
                    + traits(v).backstab
                    + if v == position.enemy { masks } else { 0 }
            });
            let back = m.int(0, most.max().unwrap_or(0));
            let any = m.or(answers.iter().copied());
            m.equal(back.clone(), 0, &[!any]);
            for v in (0..units).filter(|&v| answers[v] != FALSE) {
                let mut force = back_atk[v].clone() + behind.answer[v].clone();
                if traits(v).double_to_minions {
                    let doubles = m.and([*minion, !s.silenced[v]]);
                    force += m.when(doubles, &back_atk[v]);
                }
                m.equal(back.clone(), force, &[answers[v]]);
                if traits(v).spills() || traits(v).drains {
                    strikes[v] = m.when(answers[v], &back);
                }
            }
            answer = back;
        } else {
            for v in 0..units {
                strikes[v] = m.when(answers[v], &(back_atk[v].clone() + behind.answer[v].clone()));
                if traits(v).double_to_minions {
                    let doubled = m.and([answers[v], *minion, !s.silenced[v]]);
                    strikes[v] += m.when(doubled, &back_atk[v]);
                }
                answer += strikes[v].clone();
            }
            answer = m.named(answer);
            if position.counts_hits() {
                let hurts: Vec<Lit> = (0..units).map(|v| m.is_at_least(&strikes[v], 1)).collect();
                c.answered = Some(sum(hurts));
            }
            let attacks = step.attacks[position.general];
            if attacks != FALSE && (!position.worn.is_empty() || position.any_unit(|unit| unit.mine && unit.traits.avenges())) {
                let hurts = (0..units).map(|v| m.is_at_least(&strikes[v], 1)).collect();
                c.strikes = Some((attacks, hurts));
            }
        }
        for v in (0..units).filter(|&v| answers[v] != FALSE && s.deadly[v] != FALSE) {
            // Only what is hurt dies of it, and attack that follows health can be down to nothing.
            let hurts = m.is_at_least(if reach.blast == FALSE { &answer } else { &strikes[v] }, 1);
            for u in (0..units).filter(|&u| step.attacks[u] != FALSE && !position.units[u].general) {
                c.killed[u].push(m.and([answers[v], hurts, s.deadly[v], step.attacks[u]]));
            }
        }
        for v in (0..units).filter(|&v| answers[v] != FALSE && traits(v).hushes) {
            for u in (0..units).filter(|&u| step.attacks[u] != FALSE) {
                c.silenced[u].push(m.and([answers[v], !s.silenced[v], step.attacks[u]]));
            }
        }
        // Who hurts something icy by striking back is stunned. Without attack it doesn't.
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE && traits(u).chills == Some(Chills::WhoeverHurtsIt)) {
            for v in (0..units).filter(|&v| answers[v] != FALSE && !position.units[v].general) {
                let hurts = m.is_at_least(if reach.blast == FALSE { &answer } else { &strikes[v] }, 1);
                let near = if hit.far { hit.close[v] } else { reach.hits };
                c.stunned[v].push(m.and([step.attacks[u], answers[v], hurts, near, !s.silenced[u]]));
            }
        }
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE) {
            c.damage[u] += m.when(step.attacks[u], &answer);
        }
        strikes
    }

    /// A unit comes next to our General, who has done damage, if there is a free tile.
    fn spawn(&mut self, s: &State, step: &Step, blow: &Blow, live: &[Lit], c: &mut Changes) {
        let (position, general) = (self.position, self.position.general);
        let Some(new) = position.spawned() else { return };
        let m = &mut self.model;
        let works = position.worn.iter().zip(&s.durability).filter(|(worn, _)| worn.gives.spawns.is_some());
        let works: Vec<Lit> = works.map(|(_, left)| m.is_at_least(left, 1)).collect();
        let works = m.or(works);
        let hurts = m.or(blow.hurts.iter().copied());
        let forceful = m.is_at_least(&blow.force, 1);
        let brings = m.and([step.attacks[general], works, hurts, forceful, s.waiting[new]]);
        for p in 0..TILES {
            let near = m.or(around(p).map(|q| s.on[general][q]));
            // It can come where the attack has just killed someone.
            let stays: Vec<Lit> = (0..live.len()).map(|u| m.and([s.on[u][p], live[u]])).collect();
            let taken = m.or(stays);
            c.maybe[p] = m.and([brings, near, !taken]);
        }
        c.arrives[new] = m.or(c.maybe);
    }

    /// Who is stunned by hitting something icy next to it.
    fn chill(&mut self, s: &State, step: &Step, hit: &Hit, c: &mut Changes) {
        let units = &self.position.units;
        let m = &mut self.model;
        for (v, icy) in units.iter().enumerate().filter_map(|(v, unit)| unit.traits.chills.map(|when| (v, when))) {
            let blow = if icy == Chills::Attackers { step.target[v] } else { hit.struck[v] };
            let near = if hit.far { hit.close[v] } else { TRUE };
            let hits = m.and([blow, near, !s.silenced[v]]);
            for u in (0..units.len()).filter(|&u| !units[u].general) {
                c.stunned[u].push(m.and([hits, step.attacks[u]]));
            }
        }
    }

    /// Trample, and that of one of theirs that strikes back.
    #[allow(clippy::too_many_arguments)]
    fn trample(&mut self, s: &State, step: &Step, reach: &Reach, hit: &Hit, blow: &Blow, answers: &Answers, strikes: &[Sum], c: &mut Changes) {
        let (position, units, general) = (self.position, self.count(), self.position.general);
        let traits = |u: usize| &position.units[u].traits;
        let Answers { by: answers, minion } = answers;
        let struck = &hit.struck;
        let m = &mut self.model;
        let tramples = attacker_with(m, s, step, |u| traits(u).trample);
        for v in (0..units).filter(|&v| !position.units[v].general) {
            if tramples != FALSE && struck[v] != FALSE {
                let over = m.max(&[blow.dealt[v].clone() - s.hp[v].clone(), 0.into()]);
                let is = m.and([tramples, struck[v], !blow.spares]);
                c.damage[position.enemy] += m.when(is, &over);
            }
            if traits(v).trample && answers[v] != FALSE {
                let attackers = (0..units).filter(|&u| step.attacks[u] != FALSE);
                let most = attackers.clone().map(|u| m.range(&s.hp[u]).1 + traits(u).by_attacking.hp).max().unwrap_or(0);
                let health = m.int(0, most);
                m.equal(health.clone(), 0, &[!reach.hits]);
                for u in attackers {
                    // What it gains by attacking comes first.
                    let gains = if traits(u).by_attacking.hp != 0 { !s.silenced[u] } else { FALSE };
                    m.equal(health.clone(), s.hp[u].clone() + Sum::from(gains) * traits(u).by_attacking.hp, &[step.attacks[u]]);
                }
                let over = m.max(&[strikes[v].clone() - health, 0.into()]);
                let over_us = m.and([*minion, !s.silenced[v]]);
                c.damage[general] += m.when(over_us, &over);
                // With others that a Blast hit it depends on who strikes back first: whatever kills the attacker is the last to count.
                if reach.blast != FALSE {
                    let others = m.or((0..units).filter(|&w| w != v).map(|w| answers[w]));
                    c.risks.push(m.and([over_us, answers[v], others]));
                }
            }
        }
    }

    /// Damage to the other General for each minion that is damaged, also by striking back.
    fn pierce(&mut self, s: &State, step: &Step, blow: &Blow, answers: &Answers, strikes: &[Sum], c: &mut Changes) {
        let (position, units) = (self.position, self.count());
        let m = &mut self.model;
        for u in (0..units).filter(|&u| position.units[u].traits.pierces > 0) {
            let by = position.units[u].traits.pierces;
            for v in (0..units).filter(|&v| step.attacks[u] != FALSE && !position.units[v].general && blow.hurts[v] != FALSE) {
                let is = m.and([step.attacks[u], !s.silenced[u], blow.hurts[v], !blow.spares]);
                c.damage[position.enemy] += Sum::from(is) * by;
            }
            if answers.by[u] != FALSE {
                let hurts = m.is_at_least(&strikes[u], 1);
                let is = m.and([hurts, answers.minion, !s.silenced[u]]);
                c.damage[position.general] += Sum::from(is) * by;
            }
        }
    }

    /// Healing for our General when one of ours attacks, and damage to it when one of theirs strikes back, whoever attacks.
    fn tend(&mut self, s: &State, seen: &Seen, step: &Step, blow: &Blow, answers: &Answers, c: &mut Changes) {
        let (position, general) = (self.position, self.position.general);
        let m = &mut self.model;
        for (u, unit) in position.units.iter().enumerate() {
            if unit.traits.tends > 0 && step.attacks[u] != FALSE {
                let tends = m.and([step.attacks[u], !s.silenced[u]]);
                // Before anyone strikes back.
                let lost = s.max_hp[general].clone() - s.hp[general].clone();
                let healed = m.min(&[lost, unit.traits.tends.into()]);
                c.healing[general] += m.when(tends, &healed);
            }
            let Baffles { strikes, strikes_minions, kills, risky, .. } = unit.baffles();
            let by_itself = [step.attacks[u], answers.by[u]].map(|strikes| m.and([strikes, !s.silenced[u]]));
            if strikes {
                let list = if risky { &mut c.risks } else { &mut c.baffled };
                list.extend(by_itself);
            }
            if strikes_minions {
                // Frenzy hits minions along with a General.
                let minions = (0..position.units.len()).filter(|&v| !position.units[v].general).map(|v| blow.hurts[v]);
                let hits = [m.or(minions), answers.minion];
                let after = [0, 1].map(|n| m.and([by_itself[n], hits[n]]));
                let list = if risky { &mut c.risks } else { &mut c.baffled };
                list.extend(after);
            }
            if kills {
                let list = if risky { &mut c.risks } else { &mut c.kills };
                list.extend(by_itself);
            }
            if unit.traits.spite > 0 && answers.by[u] != FALSE {
                // Without attack it doesn't strike back.
                let strikes = m.is_at_least(&seen.atk[u], 1);
                let hurts = m.and([answers.by[u], strikes, !s.silenced[u]]);
                c.damage[general] += Sum::from(hurts) * unit.traits.spite;
            }
        }
    }

    /// Healing for the General of whoever does damage, as much as that is.
    fn drain(&mut self, s: &State, step: &Step, blow: &Blow, strikes: &[Sum], c: &mut Changes) {
        let position = self.position;
        let drains = attacker_with(&mut self.model, s, step, |u| position.units[u].traits.drains);
        let m = &mut self.model;
        if drains != FALSE {
            let all = m.named(sum(blow.dealt.iter().cloned()));
            // Before anyone strikes back.
            let lost = s.max_hp[position.general].clone() - s.hp[position.general].clone();
            let healed = m.min(&[lost, all]);
            c.healing[position.general] += m.when(drains, &healed);
        }
        for v in (0..position.units.len()).filter(|&v| position.units[v].traits.drains && strikes[v] != 0.into()) {
            let lost = s.max_hp[position.enemy].clone() - s.hp[position.enemy].clone();
            let healed = m.min(&[lost, strikes[v].clone()]);
            c.healing[position.enemy] += m.when(!s.silenced[v], &healed);
        }
    }

    /// Pummy the Stormchaser: 2 damage to all that are joined to its target, and it swaps places with the farthest minion.
    #[allow(clippy::too_many_arguments)]
    fn joined_attack(&mut self, s: &State, seen: &Seen, step: &Step, live: &[Lit], from: &[Lit; TILES], blow: &Blow, c: &mut Changes) {
        const DAMAGE: i64 = 2;
        let units = self.count();
        let has = |u: usize| self.position.units[u].traits.joined && step.attacks[u] != FALSE;
        let attackers: Vec<usize> = (0..units).filter(|&u| has(u)).collect();
        let pummy = attacker_with(&mut self.model, s, step, has);
        if pummy == FALSE {
            return;
        }
        let others: Vec<usize> = (0..units).filter(|&v| seen.foe[v] != FALSE).collect();
        let mut joined = seen.joined.clone();
        let mut near: HashMap<(usize, usize), Lit> = HashMap::new();
        for &v in &others {
            for &w in others.iter().filter(|&&w| w != v) {
                near.insert((v, w), self.next_to(s, &mut joined, v, w));
            }
        }
        // It does this damage itself, so what holds for all of its damage holds here too.
        let units_of = &self.position.units;
        let doubles = attacker_with(&mut self.model, s, step, |u| units_of[u].traits.doubles_all);
        let deadly = attacker_that(&mut self.model, step, &s.deadly);
        let m = &mut self.model;
        let mut ring: HashMap<usize, Lit> = others.iter().map(|&v| (v, m.and([pummy, step.target[v]]))).collect();
        for _ in 1..others.len() {
            let before = ring.clone();
            for &v in &others {
                let through = others.iter().filter(|&&w| w != v).map(|&w| m.and([before[&w], near[&(v, w)], seen.foe[v]]));
                let through: Vec<Lit> = through.collect();
                ring.insert(v, m.or(through.into_iter().chain([before[&v]])));
            }
        }
        // How far each is, and which of them is the farthest.
        let far = m.int(0, i64::from(COLUMNS + ROWS - 2));
        m.equal(far.clone(), 0, &[!pummy]);
        let mut farthest = HashMap::new();
        for &v in &others {
            let away = m.int(0, i64::from(COLUMNS + ROWS - 2));
            m.equal(away.clone(), 0, &[!ring[&v]]);
            for p in (0..TILES).filter(|&p| from[p] != FALSE) {
                for q in (0..TILES).filter(|&q| s.on[v][q] != FALSE) {
                    m.equal(away.clone(), i64::from(distance(p, q)), &[ring[&v], from[p], s.on[v][q]]);
                }
            }
            m.at_least(&(far.clone() - away.clone()), 0, &[]);
            let is = m.lit();
            m.implies(&[is], [ring[&v]]);
            m.equal(away.clone(), far.clone(), &[is]);
            m.at_least(&(far.clone() - away), 1, &[ring[&v], !is]);
            farthest.insert(v, is);
            let is_general = units_of[v].general;
            let hurt = m.and([ring[&v], !step.target[v], if is_general { !blow.spares } else { TRUE }]);
            c.damage[v] += Sum::from(hurt) * DAMAGE;
            if !is_general {
                let twice = m.and([hurt, doubles]);
                c.damage[v] += Sum::from(twice) * DAMAGE;
                c.killed[v].push(m.and([hurt, deadly, !s.immune[v]]));
            }
        }
        m.implies(&[pummy], others.iter().map(|v| farthest[v]));
        let minions: Vec<usize> = others.iter().copied().filter(|&v| !self.position.units[v].general).collect();
        let some = m.or(minions.iter().map(|v| farthest[v]));
        if self.luck == Luck::None {
            m.at_most_one(minions.iter().map(|v| farthest[v]));
        }
        let picked: Vec<Lit> = minions.iter().map(|_| m.lit()).collect();
        m.exactly_one(picked.iter().copied().chain([!some]));
        for (&v, &pick) in minions.iter().zip(&picked) {
            m.implies(&[pick], [farthest[&v]]);
            for &u in &attackers {
                // Not with a target that the blow itself kills.
                let survives = m.or([!step.target[v], live[v]]);
                let swap = m.and([step.attacks[u], !s.silenced[u], pick, survives]);
                c.takes_place.extend([(u, v, swap), (v, u, swap)]);
            }
        }
    }
}
