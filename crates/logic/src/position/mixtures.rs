//! Rules that are known one by one, but whose meeting hasn't been compared with the engine. By what the mixture is about, not by card:
//! whoever adds a card goes through all of these topics.

use super::*;
use std::ops::Deref;

fn refuse(why: &str) -> Known<()> {
    Err(format!("{UNTRIED}{why}"))
}

/// What several of the topics ask of a position.
struct Mixtures<'a> {
    position: &'a Position,
    /// Units can change sides, also of ours to theirs with the second.
    exchange: bool,
    both_ways: bool,
    /// An enemy that dies comes back on our side.
    takes: bool,
    /// Copies of enemies, of ours, and of any unit. Where only the first matters, or the others are compared, it says so.
    copies_theirs: bool,
    clones: bool,
    copies: bool,
    worn_blast: usize,
    blast: bool,
    /// How many units can be cursed.
    curses: i64,
    /// Units on both sides that heal or hurt our General as they die.
    both_sirens: bool,
    /// Something can hit several times at once, or several units.
    several_hits: bool,
    /// Each hit on the enemy General counts by itself.
    counted: bool,
}
impl Deref for Mixtures<'_> {
    type Target = Position;
    fn deref(&self) -> &Position {
        self.position
    }
}

impl Position {
    /// Whether everything that can meet here has been compared with the engine.
    pub(super) fn check_mixtures(&self) -> Known<()> {
        let mixtures = Mixtures::of(self);
        mixtures.curses()?;
        mixtures.deaths()?;
        mixtures.damage()?;
        mixtures.healing()?;
        mixtures.unfollowed()?;
        mixtures.sides_and_copies()?;
        mixtures.stats()?;
        mixtures.attacks()?;
        mixtures.arrivals()?;
        mixtures.cards()?;
        mixtures.artifacts()?;
        if self.any_unit(|unit| unit.traits.waits != Waits::default()) {
            self.check_waits(mixtures.exchange)?;
        }
        Ok(())
    }
}

impl Position {
    /// Abilities that wait for something that can't happen here, as far as the model knows them.
    fn check_waits(&self, exchange: bool) -> Known<()> {
        let any = |wanted: fn(&Waits) -> bool| self.any_unit(|unit| wanted(&unit.traits.waits));
        let mine = |wanted: fn(&Waits) -> bool| self.any_unit(|unit| (unit.mine || exchange) && wanted(&unit.traits.waits));
        let worn = |wanted: fn(&Artifact) -> bool| self.worn.iter().chain(&self.theirs).any(|worn| wanted(&worn.gives));
        if any(|waits| waits.healing) {
            let by_trait = |unit: &Unit| {
                let t = &unit.traits;
                t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.leeches > 0 || t.drains || t.tends > 0
            };
            let by_gambit = self.kinds.iter().any(|copies| matches!(copies.rule.gambit, Some(Gambit::HealOurGeneral(_))));
            if self.has(|does| does.nature().heals) || by_gambit || self.any_unit(by_trait) || worn(|gives| gives.heals > 0) {
                return refuse("a unit that prevents healing or waits for it, with something that heals");
            }
        }
        if any(|waits| waits.stun)
            && (self.has(|does| *does == Does::Stun) || self.any_unit(|unit| unit.traits.chills.is_some()) || worn(|gives| gives.freezes))
        {
            return refuse("a unit that waits for a stun, with something that stuns");
        }
        let follows = self.worn.iter().any(|worn| worn.gives.leads); // an enemy too
        let moved = exchange || follows || self.has(|does| does.nature().moves) || self.any_unit(|unit| unit.traits.joined);
        if moved && self.any_unit(|unit| (!unit.mine || exchange) && unit.traits.waits.moves) {
            return refuse("an enemy that does something when it is moved, with something that moves it");
        }
        for (u, unit) in self.units.iter().enumerate() {
            let is_guided = |(v, other): (usize, &Unit)| v != u && other.mine == unit.mine && other.race == unit.traits.waits.tribe;
            if unit.traits.waits.tribe.is_some() && (exchange || self.units.iter().enumerate().any(is_guided)) {
                return refuse("a unit that does something with another of a tribe, with one of those");
            }
        }
        for (u, unit) in self.units.iter().enumerate() {
            let Waits { summons, summons_of, .. } = unit.traits.waits;
            let is_new = |(v, other): (usize, &Unit)| {
                let counts = summons || summons_of.is_some() && other.race == summons_of;
                v != u && other.mine == unit.mine && other.arrives != Arrives::Already && counts
            };
            // Only a card of ours that brings one of the tribe wakes it.
            if unit.mine && unit.traits.hurls > 0 && !summons && !exchange {
                let brings = |copies: &&Copies| {
                    let of_tribe = |id: u32| self.units.iter().any(|other| other.id == id && other.race == summons_of);
                    copies.rule.is_unit && copies.rule.race == summons_of || copies.rule.summons().is_some_and(|(id, _)| of_tribe(id))
                };
                let does_more = |copies: &Copies| {
                    let rule = &copies.rule;
                    rule.gambit.is_some() || if rule.is_unit { !rule.stages.is_empty() } else { rule.does().count() > 1 }
                };
                if self.any_unit(|other| !other.mine && other.traits.jealous) {
                    return refuse("damage to an enemy for each new minion, with one that grows for it");
                }
                let given = |does: &Does| matches!(does, Does::Deadly | Does::Scholar);
                let watched = self.any_unit(|other| other.traits.baffles.foes_hurt);
                if self.has(given) || unit.traits.deadly || unit.traits.scholar > 0 || watched {
                    return refuse("damage to an enemy for each new minion, with something that comes of a unit's damage");
                }
                // There can be several of them if one is played again.
                let several = self.units.iter().filter(|other| other.mine && other.traits.hurls > 0).count() > 1;
                let counts = |t: &Traits| t.by_hits > 0 && several || t.chills == Some(Chills::WhoeverHurtsIt);
                if self.any_unit(|other| !other.mine && counts(&other.traits)) {
                    return refuse("damage to an enemy for each new minion, with one that does something for each hit");
                }
                let is_left =
                    |other: &Unit| other.mine && other.race == summons_of && matches!(other.arrives, Arrives::LeftBy { .. } | Arrives::Taken);
                if self.kinds.iter().any(|copies| copies.rule.clones()) || self.kinds.iter().filter(brings).any(does_more) || self.any_unit(is_left) {
                    return refuse("damage to an enemy for each new minion, with one that brings more than itself");
                }
                continue;
            }
            if (summons || summons_of.is_some()) && (exchange || self.units.iter().enumerate().any(is_new)) {
                return refuse("a unit that waits for new minions on its side, with one of those");
            }
        }
        let holds = |wanted: fn(&Rule) -> bool| self.kinds.iter().any(|copies| wanted(&copies.rule));
        if any(|waits| waits.draws) {
            let by_cards = holds(|rule| rule.draws() > 0 || rule.fetches().is_some() || rule.gambit == Some(Gambit::DrawArtifact));
            let we_draw = by_cards || self.can_draw_by_blows() || self.any_unit(|unit| (unit.mine || exchange) && unit.traits.wills > 0);
            let they_draw = self.any_unit(|unit| (!unit.mine || exchange) && unit.traits.wills > 0);
            let hears = |unit: &Unit| (!unit.mine || exchange) && we_draw || (unit.mine || exchange) && they_draw;
            if self.any_unit(|unit| unit.traits.waits.draws && hears(unit)) {
                return refuse("a unit that waits for the other player to draw, with something that does");
            }
        }
        if mine(|waits| waits.spells) && holds(Rule::is_spell) {
            return refuse("a unit that waits for a spell, with a spell");
        }
        let returns = self.worn.iter().any(|worn| worn.gives.reshuffles); // when it breaks
        if mine(|waits| waits.artifacts) && (returns || holds(|rule| rule.artifact.is_some())) {
            return refuse("a unit that waits for an artifact, with an artifact");
        }
        // It isn't in hand itself any more when it dies.
        let held = |waits: fn(&Waits) -> bool, wanted: fn(&Rule) -> bool| {
            let there = self.any_unit(|unit| (unit.mine || exchange) && waits(&unit.traits.waits) && !matches!(unit.arrives, Arrives::Played { .. }));
            let cards: i64 = self.kinds.iter().filter(|copies| wanted(&copies.rule)).map(|copies| copies.most).sum();
            mine(waits) && cards > i64::from(!there)
        };
        if held(|waits| waits.wishes, |rule| rule.wishes) {
            return refuse("cheaper cards with a Dying Wish");
        }
        if held(|waits| waits.dear_minions, |rule| rule.is_unit && rule.cost >= 4) {
            return refuse("cheaper minions that cost 4 or more");
        }
        let takes = self.has(|does| matches!(does, Does::Take(_)));
        let acts = |unit: &Unit| unit.traits.waits.ours && (exchange || takes || unit.mine && !unit.traits.baffles.ours);
        if self.any_unit(acts) {
            return refuse("a unit on our side that does something in our turn");
        }
        if any(|waits| waits.ours) && self.any_unit(|unit| unit.traits.parts > 0) {
            return refuse("cards for the enemy, with parts of MECHAZ0R");
        }
        Ok(())
    }
}

impl Mixtures<'_> {
    fn of(position: &Position) -> Mixtures<'_> {
        let mut facts = Mixtures {
            position,
            exchange: position.has(Does::changes_sides),
            // Those that can change sides themselves. Taking control is only done to enemies.
            both_ways: position.has(|does| *does == Does::Exchange),
            takes: position.has(|does| matches!(does, Does::Take(_))),
            copies_theirs: position.has(|does| *does == Does::SourceBecomesCopy),
            clones: position.has(|does| *does == Does::Clone),
            copies: false,
            worn_blast: position.worn.iter().filter(|worn| worn.gives.blast).count(),
            blast: false,
            curses: 0,
            both_sirens: false,
            several_hits: false,
            counted: false,
        };
        facts.copies = facts.copies_theirs || facts.clones;
        facts.blast = facts.has(|does| *does == Does::Blast) || facts.mine(|t| t.blast) || facts.worn_blast > 0;
        let cursed = facts.units.iter().filter(|unit| unit.traits.curse.damage > 0).count() as i64;
        let curses: i64 = facts.does().filter(|(_, does)| matches!(does, Does::Curse(_))).map(|(copies, _)| copies.most).sum();
        facts.curses = cursed + curses;
        let sirens = |t: &Traits| t.sirens > 0 || t.laments > 0;
        facts.both_sirens = facts.mine(sirens) && facts.theirs(sirens);
        facts.several_hits = facts.hits_several();
        facts.counted = !facts.position.theirs.is_empty() || facts.theirs(|t| t.by_wounds > 0);
        facts
    }
    /// Minions that change sides bring what they can do.
    fn mine(&self, wanted: fn(&Traits) -> bool) -> bool {
        self.any_unit(|unit| (unit.mine || self.exchange && !unit.general) && wanted(&unit.traits))
    }
    fn theirs(&self, wanted: fn(&Traits) -> bool) -> bool {
        self.any_unit(|unit| (!unit.mine || self.exchange && !unit.general) && wanted(&unit.traits))
    }
    fn all(&self, wanted: fn(&Traits) -> bool) -> bool {
        self.any_unit(|unit| wanted(&unit.traits))
    }
    /// Whoever can change sides has this.
    fn changes(&self, wanted: fn(&Traits) -> bool) -> bool {
        self.exchange && self.any_unit(|unit| !unit.general && (self.both_ways || !unit.mine) && wanted(&unit.traits))
    }
    /// Whoever a card can copy has this.
    fn copied(&self, wanted: fn(&Traits) -> bool) -> bool {
        self.copies_theirs && self.all(wanted) || self.clones && self.mine(wanted)
    }
    fn hits_several(&self) -> bool {
        // Each hit wears their artifacts down by itself.
        let hits = |rule: &Rule| {
            let from_gambit = matches!(rule.gambit, Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_) | Gambit::DamageGenerals { .. }));
            usize::from(from_gambit) + rule.does().filter(|does| matches!(does, Does::Damage(_) | Does::DamageAround(_))).count()
        };
        let several = self.kinds.iter().any(|copies| hits(&copies.rule) > 1);
        // What tramples a minion comes to the General besides the blow itself, if that reaches it too.
        let can_blast = self.has(|does| matches!(does, Does::Blast | Does::Frenzy));
        let tramples = |unit: &Unit| {
            let t = &unit.traits;
            (unit.mine || self.exchange && !unit.general) && t.spills() && (t.frenzy || t.blast || can_blast)
        };
        several || self.any_unit(tramples)
    }

    /// What comes of a death, and in which order.
    fn deaths(&self) -> Known<()> {
        let wills = |unit: &Unit| unit.mine && unit.traits.wills > 0 && !matches!(unit.arrives, Arrives::Already | Arrives::Played { .. });
        if self.exchange && self.all(|t| t.wills > 0) || self.any_unit(wills) {
            return refuse("cards for a death, with units that change sides or come in another way");
        }
        // In which order those came that weren't there from the start isn't known.
        let sirens = |t: &Traits| t.sirens > 0 || t.laments > 0;
        let new_siren = |mine: bool| self.any_unit(|unit| unit.mine == mine && sirens(&unit.traits) && unit.arrives != Arrives::Already);
        if new_siren(true) && (self.can_curse_ours() || self.exchange || new_siren(false)) {
            return refuse("healing for a death, with something else that comes of it");
        }
        if self.both_sirens && self.kinds.iter().any(|copies| copies.rule.goes_by_tile()) {
            return refuse("healing and damage for our General at once, with a card that kills tile by tile");
        }
        if self.all(|t| t.burns > 0) {
            if self.all(|t| t.mourns > 0 || t.teleports) || self.can_grow_by_deaths() || self.all(|t| t.laments > 0) || self.mine(|t| t.sirens > 0) {
                return refuse("damage for healing, with something else that comes of a death");
            }
            if self.all(|t| t.leaves_unit.is_some()) {
                return refuse("damage for healing, with a unit that another leaves");
            }
            // Who dies of that has still heard of those who died of the card before it healed.
            let heals_after = |does: &Does| matches!(does, Does::HealOurGeneral(_));
            if self.any_unit(Unit::baffled_later) && self.has(heals_after) {
                return refuse("damage for healing, with a unit that brings others for a death");
            }
            // It would be next to them by then.
            let heals = |rule: &Rule| {
                let by_gambit = matches!(rule.gambit, Some(Gambit::HealOurGeneral(_)));
                rule.is_unit && (by_gambit || rule.does().any(|does| matches!(does, Does::Heal(_) | Does::HealOurGeneral(_))))
            };
            if self.theirs(|t| t.burns > 0) && self.kinds.iter().any(|copies| heals(&copies.rule)) {
                return refuse("damage for healing, with a minion that heals as it arrives");
            }
            if self.mine(|t| t.burns > 0) && self.theirs(|t| t.burns > 0) || self.theirs(|t| t.burns > 0) && !self.worn.is_empty() {
                return refuse("damage for healing on both sides, or to a General with artifacts");
            }
        }
        let grows = |does: &Does| matches!(does, Does::Grow(_));
        let growths: i64 = self.does().filter(|(_, does)| grows(does)).map(|(copies, _)| copies.most).sum();
        if growths + self.units.iter().filter(|unit| unit.traits.growth != Buff::default()).count() as i64 > 1 {
            return refuse("more than one card that gives something for each death");
        }
        if self.copies && (growths > 0 || self.all(|t| t.growth != Buff::default())) {
            return refuse("something for each death, with copies");
        }
        let teleports = self.units.iter().filter(|unit| unit.traits.teleports).count();
        if teleports > 1 {
            return refuse("two units that bring a General where they die");
        }
        if teleports > 0 {
            let goes = |rule: &Rule| rule.does().any(|does| *does == Does::GeneralGoes) && rule.does().any(|does| matches!(does, Does::Damage(_)));
            let turns = self.has(|does| matches!(does, Does::Rotate(_))) || self.kinds.iter().any(|copies| goes(&copies.rule));
            if self.exchange || self.copies || turns || self.all(|t| t.joined) {
                return refuse("a unit that brings a General where it dies, with something else that moves units");
            }
        }
        // It dies of the blow in return before what it hits dies, and not after it as usual.
        if self.both_sirens && self.has(|does| *does == Does::Deadly) {
            return refuse("units on both sides that heal or hurt as they die, with damage that kills");
        }
        // They kill tile by tile and hold those deaths back, which is only known for one on each side.
        let several = self.kinds.iter().any(|copies| copies.rule.holds_hearers_back());
        let grows_by_deaths = self.can_grow_by_deaths();
        // Of ours that watch for deaths and die themselves the model says that it doesn't know.
        let others = self.kinds.iter().any(|copies| copies.rule.holds_hearers_back() && !copies.rule.hurts_nearby() && !copies.rule.sacrifices());
        let mourns = |t: &Traits| t.mourns > 0;
        if several
            && (self.all(|t| t.laments > 0)
                || (others || self.exchange || self.copies) && self.all(mourns)
                || self.theirs(mourns)
                // One hurts our General and the other heals it, so it can be dead in between.
                || self.all(mourns) && self.theirs(|t| t.sirens > 0)
                || self.both_sirens
                || self.curses > 0
                || (grows_by_deaths || self.all(mourns)) && self.all(|t| t.leaves_unit.is_some()))
        {
            return refuse("a minion that can kill several as it arrives, with something else that comes of a death");
        }
        // Silence doesn't take this curse away.
        if self.curse.stays && self.curses > 0 && self.kinds.iter().any(|copies| copies.rule.holds_several_back()) {
            return refuse("a curse, with a minion that can kill several as it arrives");
        }
        let leaves = |t: &Traits| t.leaves.is_some() || t.fells.is_some() || t.leaves_unit.is_some();
        if self.exchange && self.all(leaves) || self.copied(leaves) {
            return refuse("a unit that leaves something, with copies or units that change sides");
        }
        let come_or_go = self.mine(|t| t.joined) || self.has(|does| matches!(does, Does::Rotate(_) | Does::SummonInFrontOfEnemies(_)));
        if come_or_go && self.all(|t| t.leaves_unit.is_some()) {
            return refuse("a unit that leaves another, where others come or go at the same time");
        }
        Ok(())
    }

    /// Damage to its neighbours when a unit dies.
    fn curses(&self) -> Known<()> {
        if self.curses > 1 {
            return refuse("two cursed units");
        }
        if self.curses > 0 && (self.copies || self.mine(|t| t.joined)) {
            return refuse("a curse, with something that hasn't been tried");
        }
        // The curse is that unit's own damage, and kills as its blows do.
        let can_be_deadly = self.has(|does| *does == Does::Deadly) || self.all(|t| t.deadly);
        if self.curses > 0 && can_be_deadly {
            return refuse("a curse, with a unit whose blows kill");
        }
        if self.curses > 0 && self.all(|t| t.doubles_all) {
            return refuse("a curse, with a unit that doubles all its damage");
        }
        if self.curses > 0 && self.has(|does| matches!(does, Does::Rotate(_))) {
            return refuse("a curse, with units that turn before they are hurt");
        }
        let on_block = |stage: &Stage| stage.group.is_some_and(|group| group.block);
        if self.curses > 0 && self.kinds.iter().any(|copies| copies.rule.stages.iter().any(on_block)) {
            return refuse("a curse, with a card that kills tile by tile");
        }
        // The model looks for the neighbours before the minion is there.
        let can_be_ours = self.can_curse_ours();
        // It would draw a card for each neighbour that its curse hurts.
        if can_be_ours && self.can_draw_by_blows() {
            return refuse("a curse on our own unit, with a card for each blow");
        }
        // Whoever is taken is an enemy as it dies.
        let hurts_ours = |does: &Does| does.can_kill() && !matches!(does, Does::Take(_));
        let hurts = |rule: &Rule| {
            rule.is_unit
                && (matches!(rule.gambit, Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_) | Gambit::Sacrifice(_)))
                    || rule.does().any(hurts_ours))
        };
        if can_be_ours && self.kinds.iter().any(|copies| hurts(&copies.rule)) {
            return refuse("a curse on our own unit, with a minion that hurts as it arrives");
        }
        Ok(())
    }

    /// Whoever is hurt or can't be, and those who watch for it.
    fn damage(&self) -> Known<()> {
        if self.leaves_to_chance() {
            let twice = self.blast || self.has(|does| matches!(does, Does::Ready | Does::Blast));
            let moves = self.exchange
                || self.copies
                || self.all(|t| t.teleports)
                || self.curses > 0
                || self.worn.iter().any(|worn| worn.gives.leads || worn.gives.backed != 0);
            // The two could want the same tile.
            let leaves = self.theirs(|t| t.leaves_unit.is_some());
            if twice || moves || leaves {
                return refuse("a unit that comes by chance where, with something else that depends on it");
            }
            // Sunriser next to where it can be, and an artifact that gives attack to those next to our General.
            if self.theirs(|t| t.burns > 0) || self.worn.iter().any(|worn| worn.gives.banner != 0) {
                return refuse("a unit that comes by chance where, with something that happens only to those nearby");
            }
        }
        let each_blow = self.can_draw_by_blows();
        // Whoever strikes something icy is stunned even if that does nothing.
        let each_blow = each_blow || self.all(|t| t.chills == Some(Chills::WhoeverHurtsIt));
        if each_blow && self.can_be_immune() {
            return refuse("a unit that nothing hurts, with something that comes of each blow");
        }
        if self.can_be_immune()
            && (self.curses > 0
                || self.exchange
                || self.copies
                || self.all(|t| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.burns > 0)
                || self.theirs(Traits::spills))
        {
            return refuse("a unit that nothing hurts, with something else that comes of damage");
        }
        if self.all(|t| t.by_hits > 0) && (self.several_hits || self.blast && self.mine(|t| t.joined) || self.all(|t| t.burns > 0 || t.joined)) {
            return refuse("attack for each hit, with several at once");
        }
        // Two of those can hurt our General for one healing.
        if self.mine(|t| t.by_wounds > 0) && self.theirs(|t| t.burns > 0) {
            return refuse("attack for each hit to our General, with several at once");
        }
        let watches = |t: &Traits| t.avenges() || t.by_hits > 0 || t.jealous;
        let stings = self.all(|t| t.stings > 0) && (self.both_ways || self.copies);
        if self.all(watches) && (self.exchange || self.copies) || stings {
            return refuse("a unit that watches for damage or the other player's minions, with copies or units that change sides");
        }
        if self.all(|t| t.avenges() || t.by_hits > 0 || t.stings > 0) && self.can_be_immune() {
            return refuse("a unit that nothing hurts, with others that watch for damage");
        }
        // It would hurt our General once more, by itself.
        if self.theirs(|t| t.spite > 0)
            && (self.blast || !self.worn.is_empty() || self.mine(|t| t.avenges()) || self.can_be_immune() || self.exchange)
        {
            return refuse("damage by striking back, with something else that comes of it");
        }
        if self.counts_hits() {
            let twice = |t: &Traits| t.spills() || t.joined || t.burns > 0 || t.leeches > 0 || t.spite > 0 || t.stabs > 0 || t.hurls > 0;
            let absorbs = self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.absorbs > 0);
            let turns = self.has(|does| matches!(does, Does::Rotate(_)));
            if self.several_hits || self.all(twice) || absorbs || turns || self.can_be_immune() {
                return refuse("something for each time that anyone is hurt, with one that can be hurt twice at once");
            }
        }
        // Each would hurt our General by itself.
        if self.theirs(|t| t.pierces > 0) && self.blast {
            return refuse("damage by striking back for each that it hits, with Blast");
        }
        if self.can_draw_by_blows() && self.mine(|t| t.mourns > 0 || t.laments > 0 || t.burns > 0 || t.leeches > 0) {
            return refuse("cards for damage, with a unit that does it by an ability");
        }
        Ok(())
    }

    /// Healing, and what comes of it.
    fn healing(&self) -> Known<()> {
        if self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.heals > 0) && self.all(|t| t.burns > 0) {
            return refuse("healing for a kill, with something else that comes of it");
        }
        // Everybody hit by a Blast strikes back, and only the last blow is the one that kills.
        if self.blast && self.theirs.iter().any(|worn| worn.gives.heals > 0) {
            return refuse("healing for a kill by the enemy General, with others that strike back too");
        }
        if self.all(|t| t.drains) {
            let watches = |t: &Traits| t.burns > 0 || t.by_heals != Buff::default() || t.mourns > 0 || t.sirens > 0 || t.laments > 0;
            if self.exchange || self.all(watches) || self.curses > 0 || self.can_be_immune() || self.all(|t| t.drains && (t.spills() || t.joined)) {
                return refuse("healing by damage, with something else that comes of it");
            }
            // Which of the two comes first would matter to the enemy General.
            let several = self.blast || self.mine(|t| t.frenzy) || self.has(|does| *does == Does::Frenzy);
            if self.theirs(|t| t.drains) && (several || self.mine(|t| t.spills() || t.joined)) {
                return refuse("healing for the enemy by striking back, with an attack that hits several");
            }
        }
        if self.all(|t| t.tends > 0) {
            let watches = |t: &Traits| t.burns > 0 || t.by_heals != Buff::default() || t.mourns > 0 || t.sirens > 0 || t.laments > 0;
            if self.exchange || self.copies || self.all(watches) || self.curses > 0 || self.theirs(Traits::spills) {
                return refuse("healing by an attack, with something else that comes of it");
            }
        }
        // Only healing by a card is counted.
        let heals = |t: &Traits| t.by_heals != Buff::default();
        if self.all(heals) {
            let others = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.leeches > 0;
            if self.all(others) || self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.heals > 0) {
                return refuse("a unit that grows by healing, with healing by an ability");
            }
            // Which of the two comes first would matter.
            if self.all(|t| t.burns > 0) || self.curses > 0 {
                return refuse("a unit that grows by healing, with something else that comes of it");
            }
        }
        Ok(())
    }

    /// Units that do something the model doesn't follow.
    fn unfollowed(&self) -> Known<()> {
        let baffles = |wanted: fn(&Baffles) -> bool| self.any_unit(|unit| wanted(&unit.baffles()));
        if baffles(|b| *b != Baffles::default()) {
            // A cursed unit can be somewhere else by the time that it hurts its neighbours, or have more of them.
            if self.curses > 0 {
                return refuse("curses, with a unit that does something the model doesn't follow");
            }
            if (self.exchange || self.takes) && baffles(|b| b.general_hurt || b.others_hurt || b.foes_hurt) {
                return refuse("a unit that watches its side for damage, with changed sides");
            }
            // What hurts it can be silenced, killed or alone before it has done the rest.
            let does_more = |t: &Traits| t.spills() || t.drains || t.tends > 0 || t.spite > 0 || t.joined;
            if baffles(|b| b.hurt && (!b.risky || b.silences)) && self.all(does_more) {
                return refuse("a unit that does something when it is hurt, with an attack that does more");
            }
            // The engine asks for the second choice when the first has done its damage, and whoever that was may be elsewhere or alive.
            let hurts_first = |rule: &Rule| {
                let first = rule.stages.iter().rev().skip(1);
                first.flat_map(|stage| &stage.does).any(|does| matches!(does, Does::Damage(_) | Does::DamageAround(_) | Does::Kill | Does::Take(_)))
            };
            let by_damage = |b: &Baffles| b.hurt || b.dies || b.foes_hurt || b.general_hurt || b.others_hurt;
            if baffles(by_damage) && self.kinds.iter().any(|copies| hurts_first(&copies.rule)) {
                return refuse("a unit that does something the model doesn't follow, with a card that hurts and then lets us choose");
            }
            // The engine counts its damage to an empty tile too.
            // Who is moved and hurt at once can be saved by what it gets for having moved.
            let moves = self.mine(|t| t.joined) || self.has(|does| matches!(does, Does::Rotate(_)));
            if baffles(|b| b.moves) && moves {
                return refuse("a unit that does something for moving, with something that moves and hurts");
            }
            if baffles(|b| b.foes_hurt) && self.has(|does| matches!(does, Does::Rotate(_))) {
                return refuse("a unit that watches the other side for damage, with Firewhirl");
            }
            // That it would have been hurt can be enough.
            if self.can_be_immune() && baffles(|b| b.hurt) {
                return refuse("a unit that does something when it is hurt, with damage that is prevented");
            }
        }
        Ok(())
    }

    /// Units that change sides, are copied, or take the place of another.
    fn sides_and_copies(&self) -> Known<()> {
        if self.clones {
            // The model has a place for a copy of each of these only.
            let from_card =
                |unit: &Unit| matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Summoned { .. } | Arrives::CloneOf { .. });
            if self.any_unit(|unit| unit.mine && !from_card(unit)) || self.mine(|t| t.resized) {
                return refuse("copies of our units, with units that come in an unusual way or have changed health");
            }
        }
        if self.copies && self.all(|t| t.sirens > 0 || t.laments > 0)
            || (self.exchange || self.copies) && self.all(|t| t.burns > 0 || t.emboldens.is_some())
            // An egg has nothing else, and can change sides.
            || (self.exchange || self.copies) && self.any_unit(|unit| unit.traits.rooted && (self.copies || !is_egg(unit.id) && !unit.egg))
        {
            return refuse("an ability that hasn't been tried with copies or units that change sides");
        }
        if self.can_be_harmless() && (self.exchange || self.copies) {
            return refuse("no damage to Generals, with something that hasn't been tried");
        }
        let ours = self.copies_ours();
        if ours && self.has(|does| matches!(does, Does::Double)) {
            return refuse("double damage, with copies of our units");
        }
        if self.copies && (self.has(|does| *does == Does::HealthBecomesAttack) || self.theirs(|t| t.resized) || ours && self.all(|t| t.resized)) {
            return refuse("a copy of a unit with changed health");
        }
        if self.both_ways && self.all(|t| t.forges || t.forges_times > 0)
            || self.changes(|t| t.zeal > 0 || t.joined || t.double_to_minions || t.by_summons != Buff::default())
        {
            return refuse("an ability that hasn't been tried on both sides");
        }
        if self.copies && (self.both_ways || self.clones && self.exchange)
            || self.copied(|t| {
                t.mourns > 0
                    || t.double_to_minions
                    || t.joined
                    || t.spills()
                    || t.drains
                    || t.still
                    || t.backstab > 0
                    || t.zeal > 0
                    || t.by_summons != Buff::default()
            })
            || self.copies_theirs && self.all(|t| t.forges)
        {
            return refuse("a copy of a unit with an ability that hasn't been tried on our side");
        }
        if self.exchange && self.has(|does| *does == Does::Martyr)
            || self.both_ways && self.has(|does| matches!(does, Does::Fly | Does::Unafraid))
            || self.changes(|t| t.unafraid)
            || self.both_ways && self.all(|t| t.flying)
        {
            return refuse("an ability that hasn't been tried with units that change sides");
        }
        let infiltrates = |t: &Traits| t.infiltrates > 0 || t.infiltrates_twice || t.returns.is_some();
        if self.copied(infiltrates) || self.changes(infiltrates) {
            return refuse("Infiltrate, with copies or units that change sides");
        }
        if self.mine(|t| t.hushes) && (self.exchange || self.copies) {
            return refuse("silence before a blow, with copies or units that change sides");
        }
        if self.all(|t| t.lures) && (self.exchange || self.copies) {
            return refuse("a unit that lures others, with copies or units that change sides");
        }
        let grows = |does: &Does| matches!(does, Does::Grow(_));
        // Only an enemy can be taken, and where nobody can go over to them those are the enemies from the start.
        if self.takes
            && (self.both_ways
                || self.clones
                || self.leaves_to_chance()
                || self.theirs(|t| t.leaves_unit.is_some() || t.teleports || t.baffled_later() || t.returns.is_some()))
        {
            return refuse("an enemy that comes back on our side, with something that hasn't been tried");
        }
        // It would already act on the minion that brings it over, or on its own death.
        let watches = |t: &Traits| {
            t.cheapens
                || t.spurs
                || t.by_summons != Buff::default()
                || t.by_deaths != Buff::default()
                || t.growth != Buff::default()
                || t.avenges()
                || t.by_hits > 0
        };
        if self.takes && (self.theirs(watches) || self.has(grows)) {
            return refuse("an enemy that comes back on our side and watches for deaths or new minions");
        }
        let shades = |t: &Traits| t.shades.is_some();
        if self.all(shades) {
            // All that it counts could become less, and then it could die of that.
            if self.dispels() || self.creeps.len() > 1 {
                return refuse("a unit that counts Shadow Creep, where that can go");
            }
            if self.theirs(shades) && self.their_creep {
                return refuse("an enemy that counts its Shadow Creep");
            }
            let changes = |does: &Does| does.nature().converts || matches!(does, Does::Rebase(_) | Does::Blind | Does::Consume | Does::Take(_));
            if self.exchange
                || self.copies
                || self.has(changes)
                || self.curses > 0
                || self.any_unit(|unit| {
                    shades(&unit.traits) && (unit.traits.rearmed || !matches!(unit.arrives, Arrives::Already | Arrives::Played { .. }))
                })
            {
                return refuse("a unit that counts Shadow Creep, with something that hasn't been tried");
            }
        }
        if self.lessens() {
            let changes = |does: &Does| does.nature().converts || matches!(does, Does::Rebase(_) | Does::Blind | Does::Take(_));
            let counts = |t: &Traits| t.bonded || t.rearmed && !t.still;
            if self.exchange || self.copies || self.has(changes) || self.all(counts) || self.worn.iter().any(|worn| worn.gives.weakens) {
                return refuse("less attack, with something else that changes it");
            }
        }
        let transforms = self.has(|does| matches!(does, Does::Transform(_)));
        if transforms && self.copies {
            return refuse("a unit that is transformed, with something that hasn't been tried");
        }
        if self.lays_eggs() {
            // What is in an egg still has its tribe and its card here.
            let by_tribe = |t: &Traits| t.rallies_race.is_some() || t.emboldens.is_some() || t.company.is_some() || t.waits.tribe.is_some();
            let picks_tribe = |stage: &Stage| matches!(stage.pick, Pick::Unit { race, only, .. } if race.is_some() || only.is_some());
            let picks_tribe = self.kinds.iter().any(|copies| copies.rule.stages.iter().any(picks_tribe));
            let others = |does: &Does| {
                matches!(
                    does,
                    Does::Ready | Does::Fly | Does::BuffTribe { .. } | Does::ReturnToHand | Does::Consume | Does::Curse(_) | Does::Transform(_)
                )
            };
            let comes_as_egg = |unit: &Unit| is_egg(unit.id) && unit.arrives != Arrives::Already;
            // What has other stats than printed for good has the printed ones once it has hatched, and silence would leave it with those.
            let hushes = self.has(|does| *does == Does::Silence) || self.dispels() || self.any_unit(|unit| unit.traits.hushes);
            if self.copies
                || hushes && (self.takes || self.any_unit(|unit| unit.egg && unit.base != unit.printed))
                || self.curses > 0
                || picks_tribe
                || self.has(others)
                || self.all(by_tribe)
                || self.all(|t| t.wall)
                || self.any_unit(comes_as_egg)
                // Silence doesn't take these away, but an egg does.
                || self.all(|t| t.still)
                || self.any_unit(|unit| !unit.general && unit.traits.doubles)
            {
                return refuse("an egg, with something that hasn't been tried");
            }
        }
        if self.renews() {
            // Silence leaves a unit that was renewed with the stats on its card, and takes its Rush as if it had just come.
            let hushes = self.has(|does| *does == Does::Silence) || self.dispels() || self.any_unit(|unit| unit.traits.hushes);
            let differs = |unit: &Unit| !unit.general && (unit.base != unit.printed || unit.traits.rush && !unit.new);
            if self.clones
                || hushes && (self.takes || self.any_unit(differs))
                || self.curses > 0
                || self.lays_eggs()
                || self.all(|t| t.wall || t.still)
                || self.any_unit(|unit| !unit.general && unit.traits.doubles)
            {
                return refuse("a unit as its card says, with something that hasn't been tried");
            }
        }
        let forges = self.copies_theirs && self.all(|t| t.forges_times > 0);
        let celerity = |t: &Traits| t.celerity;
        if (self.exchange || self.copies) && self.can_draw_by_blows() || self.copied(celerity) || forges || self.changes(celerity) {
            return refuse("an ability that hasn't been tried with copies or units that change sides");
        }
        Ok(())
    }

    /// Attack and health that something replaces, swaps or counts.
    fn stats(&self) -> Known<()> {
        let rebases: i64 = self.does().filter(|(_, does)| matches!(does, Does::Rebase(_))).map(|(copies, _)| copies.most).sum();
        let from_health = |does: &Does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack);
        if rebases > 1 || rebases > 0 && (self.silences() || self.has(from_health)) {
            return refuse("other stats for our General, with something else that changes them");
        }
        if self.theirs(|t| t.by_hits > 0) && self.worn.iter().any(|worn| worn.gives.weakens) {
            return refuse("attack that becomes 1, for a unit that gains some at the same time");
        }
        if self.all(|t| t.still) {
            let changes = |does: &Does| does.nature().converts || does.changes_sides();
            if self.has(changes) {
                return refuse("a structure, with something that changes its attack or its side");
            }
        }
        if self.all(|t| t.company.is_some()) {
            let changes = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::AddHealthToAttack | Does::SwapStats | Does::Rotate(_));
            let weakens = self.worn.iter().any(|worn| worn.gives.weakens) || self.has(|does| *does == Does::Blind);
            if self.exchange || self.copies || weakens || self.leaves_to_chance() || self.has(changes) {
                return refuse("attack for others on its side, with something that hasn't been tried");
            }
        }
        // Whoever strikes back does so as usual.
        if self.theirs(|t| t.doubles || t.harmless) || self.exchange && self.any_unit(|unit| !unit.general && unit.traits.doubles) {
            return refuse("an enemy whose damage is changed for good");
        }
        let doublings: i64 = self.does().filter(|(_, does)| **does == Does::Double).map(|(copies, _)| copies.most).sum();
        if doublings + i64::from(self.all(|t| t.doubles)) > 1 {
            return refuse("double damage to minions more than once");
        }
        let follows = self.has(|does| *does == Does::AttackFollowsHealth) || self.all(|t| t.bonded);
        let changes_health = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::SourceBecomesCopy) || does.changes_sides();
        if follows && self.silences() || (follows || self.has(|does| *does == Does::AddHealthToAttack)) && self.has(changes_health) {
            return refuse("attack from health, with changed health or sides");
        }
        if follows && (self.all(|t| t.rearmed) || self.has(|does| matches!(does, Does::Take(_)))) {
            return refuse("attack that follows health, with attack that is replaced");
        }
        let replaced = |unit: &Unit| unit.traits.company.is_some() && (unit.traits.rearmed || unit.arrives == Arrives::Taken);
        if self.any_unit(replaced) {
            return refuse("a unit that gets attack for others, with attack that is replaced");
        }
        if self.all(|t| t.backstab > 0 && t.doubles) {
            return refuse("Backstab with double damage to minions");
        }
        if follows && (self.all(|t| t.doubles) || self.has(|does| *does == Does::Double)) {
            return refuse("attack that follows health, with an attack that does more");
        }
        if self.worn.iter().any(|worn| worn.gives.weakens) {
            let from_health = self.all(|t| t.bonded) || self.has(|does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack));
            if from_health
                || self.exchange
                || self.copies
                || self.theirs.iter().any(|worn| worn.gives.banner != 0)
                || self.theirs(|t| t.infiltrates > 0 || t.infiltrates_twice)
            {
                return refuse("attack that becomes 1, with something else that changes it");
            }
            // Which of the two counts would depend on what came first.
            if self.worn.iter().any(|worn| worn.gives.weakens_generals) && self.theirs.iter().any(|worn| worn.gives.atk != 0 || worn.gives.reaps != 0)
            {
                return refuse("attack that becomes 1, for a General with an artifact that gives some");
            }
        }
        if self.has(|does| *does == Does::Blind) {
            let from_health = self.all(|t| t.bonded) || self.has(|does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack));
            if from_health || self.both_ways || self.clones || self.all(|t| t.infiltrates > 0 || t.infiltrates_twice) {
                return refuse("attack that becomes 0, with something else that changes it");
            }
        }
        let swaps = self.has(|does| *does == Does::SwapStats);
        if swaps {
            let others = |does: &Does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack | Does::AddHealthToAttack);
            if self.has(others) || self.both_ways || self.copies || self.all(|t| t.bonded) {
                return refuse("attack and health that change places, with something else that changes them");
            }
        }
        if swaps && self.silences() {
            return refuse("attack and health that change places, with silence");
        }
        if self.all(|t| t.rallies > 0) && (self.exchange || self.copies || self.has(|does| *does == Does::HealthBecomesAttack)) {
            return refuse("attack for all on a side, with something that hasn't been tried");
        }
        let silence = self.silences();
        if silence && self.has(|does| *does == Does::HealthBecomesAttack) {
            return refuse("silence with changed health");
        }
        Ok(())
    }

    /// How units attack and strike back.
    fn attacks(&self) -> Known<()> {
        // Given for good, which has only been compared with plain attacks.
        if self.mine(|t| t.doubles && (t.spills() || t.joined)) {
            return refuse("double damage to minions, with an attack that does more");
        }
        if self.has(|does| *does == Does::Fly) && self.all(|t| t.rooted || t.still) {
            return refuse("Flying for a unit without speed");
        }
        let only_theirs = |stage: &Stage| !stage.does.contains(&Does::Silence) || matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. });
        let only_theirs = self.kinds.iter().flat_map(|copies| &copies.rule.stages).all(only_theirs) && !self.dispels();
        if !only_theirs && self.mine(|t| t.celerity) {
            return refuse("silencing a unit that has or had two attacks");
        }
        let on_generals = |stage: &Stage| stage.does.contains(&Does::Blast) && !matches!(stage.pick, Pick::Unit { generals: false, .. });
        let given = self.kinds.iter().any(|copies| copies.rule.stages.iter().any(on_generals));
        if self.worn_blast > 1 || self.worn_blast == 1 && (given || self.units[self.general].traits.blast) {
            return refuse("Blast for our General from two sides");
        }
        if self.all(|t| t.infiltrates_twice && t.celerity) {
            return refuse("Infiltrate with Celerity");
        }
        if self.theirs(|t| t.hushes) && (self.can_be_immune() || self.mine(|t| t.celerity || t.infiltrates_twice || t.spills() || t.joined)) {
            return refuse("silence by striking back, with something that hasn't been tried");
        }
        if self.all(|t| t.chills.is_some()) && (self.curses > 0 || self.all(|t| t.joined)) {
            return refuse("a unit that stuns, with something that hasn't been tried");
        }
        let given = self.has(|does| *does == Does::Deadly);
        if given && self.all(|t| t.burns > 0 || t.cheapens) || self.all(|t| t.deadly && (t.burns > 0 || t.cheapens)) {
            return refuse("damage by an ability, from a unit whose damage kills");
        }
        // Given later than its own abilities, it kills after those have acted: whoever it hits has already swapped places with it.
        if self.all(|t| t.joined) && self.has(|does| *does == Does::Deadly) {
            return refuse("a unit that swaps places by attacking, with damage that kills");
        }
        if self.can_draw_by_blows() && self.mine(|t| t.spills() || t.joined) {
            return refuse("a card for each blow, with an attack that does more");
        }
        Ok(())
    }

    /// New minions, and what they are met with.
    fn arrivals(&self) -> Known<()> {
        // Whoever is hurt as it arrives.
        if self.mine(|t| t.by_hits > 0) && (self.can_flash() || self.cheapening() > 0) {
            return refuse("attack for each hit, with minions that are hurt as they arrive");
        }
        if self.theirs(|t| t.stings > 0) {
            let heals = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.drains || t.leaves_unit.is_some();
            // That comes only with spells, and a minion brings those that are taken.
            let brought = |unit: &Unit| !matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Taken);
            let leeches = self.all(|t| t.leeches > 0) && self.any_unit(brought);
            let heals = leeches || self.all(heals) || self.worn.iter().any(|worn| worn.gives.heals > 0);
            if heals || self.curses > 0 || self.leaves_to_chance() {
                return refuse("damage for each new minion, with something else that hasn't been tried");
            }
        }
        // It isn't known whether whoever such a spell kills still hears of the new unit.
        let brings_and_kills = |copies: &Copies| {
            let brings =
                |does: &Does| matches!(does, Does::Summon(_) | Does::SummonInFrontOfEnemies(_) | Does::SummonAgain | Does::Clone | Does::Scatter(..));
            copies.rule.is_spell() && copies.rule.does().any(brings) && copies.rule.does().any(Does::can_kill)
        };
        if self.theirs(|t| t.stings > 0) && self.kinds.iter().any(brings_and_kills) {
            return refuse("damage for each new minion, with a spell that also kills");
        }
        // What a unit does that comes after a death isn't followed, and this could end the game.
        if self.all(|t| t.stings > 0) && self.any_unit(Unit::baffled_later) {
            return refuse("damage for each new minion, with a unit that brings some after a death");
        }
        // The artifacts are repaired before the damage comes.
        if self.theirs(|t| t.stings > 0) && self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::RefreshArtifacts)) {
            return refuse("damage for each new minion, with one that repairs artifacts");
        }
        // Only what an enemy leaves where it dies comes to their side.
        if self.mine(|t| t.stings > 0) && self.theirs(|t| t.leaves_unit.is_some()) {
            return refuse("damage for each new enemy, with one that another leaves");
        }
        // Those of ours that become theirs have no place for one in front of them.
        if self.both_ways && self.has(|does| matches!(does, Does::SummonInFrontOfEnemies(_))) {
            return refuse("units in front of enemies, with units that change sides both ways");
        }
        // Only those that are there from the start have a place for one in front of them.
        let new_enemy = |unit: &Unit| !unit.mine && unit.arrives != Arrives::Already;
        if self.has(|does| matches!(does, Does::SummonInFrontOfEnemies(_))) && self.any_unit(new_enemy) {
            return refuse("units in front of enemies, with enemies that come later");
        }
        let from_hand = |unit: &Unit| matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Becomes | Arrives::Taken);
        if self.all(|t| t.spurs) && (self.exchange || self.copies || self.units.iter().any(|unit| !from_hand(unit))) {
            return refuse("a unit that makes the next minion ready, with minions that don't come from the hand");
        }
        let cheapening = self.cheapening();
        if self.changes(|t| t.cheapens) || self.copies_theirs && self.all(|t| t.cheapens) {
            return refuse("cheaper minions, with something that hasn't been tried");
        }
        let hushes = |copies: &Copies| {
            let does = |does: &Does| matches!(does, Does::Silence | Does::Dispel(_));
            copies.rule.is_unit && (copies.rule.gambit == Some(Gambit::DispelNearby) || copies.rule.does().any(does))
        };
        if (cheapening > 0 || self.mine(|t| t.spurs)) && self.kinds.iter().any(hushes) {
            return refuse("a unit that does something to new minions, with one that can silence it as it arrives");
        }
        let aims = |stage: &Stage| !matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. });
        let moves = |rule: &Rule| {
            rule.is_unit
                && rule.does().any(|does| does.nature().moves)
                && rule.stages.iter().any(|stage| !matches!(stage.pick, Pick::Tile { .. }) && aims(stage))
        };
        if self.mine(|t| t.spurs) && self.kinds.iter().any(|copies| moves(&copies.rule)) {
            return refuse("a unit that makes the next minion ready, with one that moves it as it arrives");
        }
        if cheapening > 0 {
            let icy = |unit: &Unit| unit.mine && unit.arrives != Arrives::Already && unit.traits.chills == Some(Chills::WhoeverHurtsIt);
            if self.can_draw_by_blows() || self.any_unit(icy) {
                return refuse("cheaper minions that are hurt, with something that comes of it");
            }
        }
        if self.most_discount() > 0 && self.all(|t| t.returns.is_some()) {
            return refuse("a cheaper minion, with one that comes back");
        }
        if self.can_flash() || cheapening > 0 {
            if self.all(|t| t.returns.is_some()) {
                return refuse("a cheaper minion, with one that comes back");
            }
            if self.copies_theirs {
                return refuse("a cheaper minion that is hurt, with copies");
            }
            // It dies as it arrives.
            let toll = cheapening + if self.can_flash() { FLASH } else { 0 };
            let is_frail = |unit: &&Unit| matches!(unit.arrives, Arrives::Played { .. }) && unit.base.hp <= toll;
            let does_more = |unit: &Unit| {
                let t = &unit.traits;
                let swaps = |rule: &Rule| rule.does().any(|does| *does == Does::SwapWithSource);
                // One that counts creep has grown by then, and may live.
                t.leaves.is_some()
                    || t.shades.is_some()
                    || t.leaves_unit.is_some()
                    || t.curse.damage > 0
                    || t.wills > 0
                    || t.sirens > 0
                    || t.laments > 0
                    || t.teleports
                    || t.returns.is_some()
                    || matches!(unit.arrives, Arrives::Played { kind, .. } if swaps(&self.kinds[kind].rule) || self.kinds[kind].rule.sacrifices())
            };
            // Whether it has the time to take a mana tile depends on what else happens before it dies. Only one of the two ways leaves it that
            // for sure, and an Opening Gambit if that finds something to do. For a spell that comes back this is known.
            let opens = |rule: &Rule| rule.opens && rule.gambit != Some(Gambit::RetrieveSpell);
            let is_unsure = |unit: &Unit| {
                let of_card = matches!(unit.arrives, Arrives::Played { kind, .. } if opens(&self.kinds[kind].rule));
                is_frail(&unit) && (cheapening > 0 || of_card)
            };
            if self.can_flash() && !self.mana_tiles.is_empty() && self.any_unit(is_unsure) {
                return refuse("a minion that dies as it arrives, with mana tiles that it may take first");
            }
            let watches = |t: &Traits| t.mourns > 0 || t.burns > 0 || t.by_summons != Buff::default();
            let mut frail = self.units.iter().filter(is_frail).peekable();
            if frail.peek().is_some() && (self.all(watches) || self.can_grow_by_deaths()) || frail.any(does_more) {
                return refuse("a minion that dies as it arrives, with something that hasn't been tried");
            }
        }
        if self.can_bless() {
            // A copy would get it once more. Whoever takes the place of another isn't new.
            let is_usual = |unit: &Unit| {
                let summoned = matches!(unit.arrives, Arrives::Summoned { .. } | Arrives::InFrontOf { .. });
                summoned || matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Becomes)
            };
            if self.copies || self.has(|does| *does == Does::SummonAgain) || self.units.iter().any(|unit| !is_usual(unit)) {
                return refuse("something for each new minion, with one that comes in an unusual way");
            }
            if cheapening > 0 || self.can_flash() {
                return refuse("something for each new minion, with one that is hurt as it arrives");
            }
        }
        Ok(())
    }

    /// What is in the hand and the deck, mana, and spells.
    fn cards(&self) -> Known<()> {
        // That the enemy General has dearer cards is nothing to us.
        let on_us = |unit: &Unit| unit.traits.hampers && unit.mine == unit.general;
        if self.any_unit(on_us) || self.exchange && self.all(|t| t.hampers) {
            return refuse("dearer cards for us");
        }
        if self.kinds.iter().filter(|copies| copies.rule.stages.iter().any(|stage| stage.pick == Pick::Middle)).count() > 1 {
            return refuse("two different cards that turn part of the board");
        }
        let theirs_gets = |t: &Traits| t.wills > 0 || t.returns.is_some() || t.scholar > 0 || t.waits.ours;
        if self.has(|does| *does == Does::StealHand) && self.any_unit(|unit| !unit.mine && theirs_gets(&unit.traits)) {
            return refuse("cards for the enemy, with a card that takes them");
        }
        let parts = |mine: bool| self.units.iter().filter(|unit| unit.mine == mine).map(|unit| unit.traits.parts).sum::<i64>();
        if self.our_parts + parts(true) >= PARTS
            || self.parts + parts(false) >= 2 * PARTS
            || self.all(|t| t.parts > 0) && (self.exchange || self.copies)
        {
            return refuse("parts of MECHAZ0R that change sides, or enough for one of ours or for two of theirs");
        }
        let watches =
            |t: &Traits| t.tutors != Buff::default() || t.by_spells != Buff::default() || t.by_their_spells != Buff::default() || t.leeches > 0;
        if self.all(watches) {
            // The spell already sees what they have gained.
            let looks = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::Martyr | Does::Rebase(_));
            let by_attack = |stage: &Stage| stage.group.is_some_and(|group| group.most_atk.is_some());
            if self.has(looks) || self.kinds.iter().any(|copies| copies.rule.stages.iter().any(by_attack)) {
                return refuse("a unit that grows with each spell, with a spell that looks at that");
            }
            if self.both_ways || self.copies || self.changes(|t| t.leeches > 0) {
                return refuse("a unit that watches for spells, with copies or units that change sides");
            }
        }
        // If the spell destroys it, it does its damage after all.
        let leeches = |unit: &Unit| unit.mine && unit.traits.leeches > 0;
        // Vindicator only does that to those that come.
        let comes = self.all(|t| t.spurs) && self.any_unit(|unit| leeches(unit) && unit.arrives != Arrives::Already);
        let given = self.any_unit(leeches) && self.has(|does| *does == Does::Harmless);
        if comes || given || self.any_unit(|unit| leeches(unit) && unit.traits.harmless) {
            return refuse("damage for each spell, from a unit that may do none to Generals");
        }
        if self.mine(|t| t.leeches > 0)
            && (self.counted || self.all(|t| t.burns > 0) || self.theirs(|t| t.mourns > 0 || t.sirens > 0 || t.laments > 0))
        {
            return refuse("damage and healing for each spell, with something else that comes of it");
        }
        // It heals what they have just done.
        let heals_theirs = |stage: &Stage| {
            let is_ours = matches!(stage.pick, Pick::Unit { side: Side::Ally, .. }) || stage.group.is_some_and(|group| group.side == Side::Ally);
            stage.does.iter().any(|does| matches!(does, Does::Heal(_))) && !is_ours
        };
        let spells = self.kinds.iter().filter(|copies| copies.rule.is_spell());
        if self.mine(|t| t.leeches > 0) && spells.flat_map(|copies| &copies.rule.stages).any(heals_theirs) {
            return refuse("damage for each spell, with a spell that can heal the enemy General");
        }
        if self.can_thrift() && self.all(|t| (t.forges || t.forges_times > 0) && t.forges_for == Goods::Spells) {
            return refuse("spells made cheaper in two ways");
        }
        if self.worn.iter().any(|worn| worn.gives.reshuffles) {
            let draws = self.kinds.iter().any(|copies| copies.rule.draws() > 0) || self.fetches() || self.can_draw_by_blows();
            if draws || self.mine(|t| t.wills > 0) {
                return refuse("an artifact that goes to the deck, with cards that are drawn");
            }
        }
        if self.retrieves() && self.bloodbound.is_some() {
            return refuse("a spell that comes back, with a Bloodbound Spell");
        }
        let collectors = self.units.iter().filter(|unit| (unit.mine || self.exchange) && unit.traits.collects.is_some()).count();
        let untried = |does: &Does| matches!(does, Does::Rotate(_) | Does::Martyr | Does::StealHand);
        let is_spell_with = |wanted: fn(&Does) -> bool| self.kinds.iter().any(|copies| copies.rule.is_spell() && copies.rule.does().any(wanted));
        if self.copies && self.all(|t| t.collects.is_some()) || collectors > 0 && is_spell_with(untried) || collectors > self.collectors {
            return refuse("a card for each spell that does damage, with something that hasn't been tried");
        }
        // Creep takes the place of a mana tile.
        let near_tiles = |stage: &Stage| stage.group.is_some_and(|group| group.near_tiles);
        if self.kinds.iter().any(|copies| copies.rule.stages.iter().any(near_tiles))
            && (self.leaves_to_chance() || self.their_creep || !self.creeps.is_empty())
        {
            return refuse("damage next to mana tiles, with units that come by chance or Shadow Creep");
        }
        if self.returns_to_hand() && (self.copies || self.has(|does| *does == Does::StealHand) || self.all(|t| t.returns.is_some())) {
            return refuse("a unit that goes back to the hand, with something that hasn't been tried");
        }
        if self.has(|does| matches!(does, Does::Fetch(..))) && (self.all(|t| t.wills > 0) || self.can_draw_by_blows()) {
            return refuse("cards from anywhere in the deck, with cards for a death or a blow");
        }
        if self.all(Traits::forges_for_minions)
            && (self.cheapening() > 0 || self.can_flash() || self.most_discount() > 0 || self.all(|t| t.returns.is_some()))
        {
            return refuse("minions made cheaper in two ways, or one that comes back");
        }
        if self.bloodbound.is_some() && self.any_unit(|unit| unit.traits.forges && unit.traits.forges_for == Goods::Spells) {
            return refuse("a Bloodbound Spell that may be cheaper");
        }
        Ok(())
    }

    /// Artifacts, on either General.
    fn artifacts(&self) -> Known<()> {
        const MOST_WORN: usize = 3; // the next takes the place of the oldest
        if self.theirs.len() > 1 && self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::RemoveArtifact) || copies.rule.raids) {
            return refuse("one of several artifacts, by chance which");
        }
        if self.theirs.iter().any(|worn| worn.left_by.is_some()) {
            let strips = self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::RemoveArtifact) || copies.rule.raids);
            let at_death = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0;
            let waits = self.any_unit(|unit| !unit.mine && unit.traits.waits.artifacts);
            if strips || waits || self.exchange || self.takes || self.all(at_death) || self.theirs.len() > MOST_WORN {
                return refuse("an artifact that a death brings, with something that hasn't been tried");
            }
        }
        if self.counted && (self.several_hits || self.curses > 0 || self.mine(|t| t.laments > 0 || t.burns > 0 || t.joined)) {
            return refuse("an artifact on the enemy General that can take several hits at once");
        }
        // Each hit for a death is counted, but what these do between two of them isn't known.
        let between = |worn: &Worn| worn.gives.heals > 0 || worn.gives.absorbs > 0 || worn.left_by.is_some();
        if self.counted && self.mine(|t| t.mourns > 0) && (self.theirs(|t| t.by_wounds > 0) || self.theirs.iter().any(between)) {
            return refuse("something that counts hits on the enemy General, with damage for each death");
        }
        if self.worn.iter().any(|worn| worn.gives.leads) && (self.can_provoke_for_us() || self.exchange || !self.mana_tiles.is_empty()) {
            return refuse("a unit that follows our General, with something that hasn't been tried");
        }
        if self.worn.iter().any(|worn| worn.gives.absorbs > 0) {
            return refuse("an artifact on our General that absorbs damage");
        }
        let absorbing = self.theirs.iter().filter(|worn| worn.gives.absorbs > 0).count();
        if absorbing > 0 {
            // It isn't known whether these do anything if no damage is left.
            let by_damage = self.worn.iter().any(|worn| worn.gives.spawns.is_some() || worn.gives.weakens);
            let by_damage = by_damage || self.can_draw_by_blows() || self.mine(|t| t.spills() || t.drains);
            if absorbing > 1 || by_damage || self.theirs(|t| t.immune) || self.has(|does| *does == Does::Immune) {
                return refuse("damage that is absorbed, with something that hasn't been tried");
            }
        }
        if self.can_reap() {
            // What each of two has given would have to be kept apart, and what the General itself gets for deaths too.
            let grows = |unit: &Unit| unit.general && (unit.traits.by_deaths != Buff::default() || unit.traits.growth != Buff::default());
            let several = [&self.worn, &self.theirs].iter().any(|worn| worn.iter().filter(|worn| worn.gives.reaps > 0).count() > 1);
            let by_death = self.theirs.iter().any(|worn| worn.left_by.is_some());
            if several || by_death || self.any_unit(grows) || self.has(|does| matches!(does, Does::Grow(_))) {
                return refuse("an artifact that gives attack for deaths, with another or with something else that does");
            }
        }
        if self.worn.len() > MOST_WORN {
            return refuse("too many artifacts");
        }
        Ok(())
    }
}
