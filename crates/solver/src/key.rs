//! Tells whether two positions are the same for the rest of the game, however they came about. A key is a hash of 128 bits.
//!
//! Playing the same things in another order gives other numbers to cards, abilities and actions. So the whole state is
//! walked from the board on, and each is numbered anew when it is first met. Everything else is kept, unless it is left
//! out here with the reason.
//!
//! A key that says too much only makes the solver slower. One that says too little makes it claim that there is no win
//! where there is one. So every struct is taken apart field by field, without `..`: a new field doesn't compile until it is
//! dealt with here. What is left out says why. Numbers are written in full and lists with their length, so that
//! different positions never write the same bytes.

use duelyst_kernel::names::{ActionType, ModifierType};
use duelyst_kernel::types::*;
use std::any::Any;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt::Debug;
use std::sync::Arc;
use xxhash_rust::xxh3::xxh3_128;

pub type Key = u128;

/// Makes keys, and remembers what abilities look like from one to the next.
#[derive(Default)]
pub struct Keys {
    described: HashMap<*const (), Described>,
    out: Vec<u8>,
    cards: Vec<u32>,
    abilities: Numbers,
    actions: Numbers,
}

/// What a definition says, as a hash. Holding on to it keeps another from taking its place in memory.
struct Described {
    _held: Arc<dyn Any + Send + Sync>,
    hash: u128,
    /// It, or something in it, says what it was copied from. That names cards and abilities by number.
    is_copy: bool,
}
/// Definitions to remember. Some are made during play, so there is no end to them. More than this gains no time.
const ROOM: usize = 2_000;

const NEW: u32 = u32::MAX;

/// Numbers things anew, in the order they are met.
#[derive(Default)]
struct Numbers(Vec<i64>);
impl Numbers {
    fn of(&mut self, index: i64) -> i32 {
        let known = self.0.iter().position(|&other| other == index);
        known.unwrap_or_else(|| {
            self.0.push(index);
            self.0.len() - 1
        }) as i32
    }
}

impl Keys {
    pub fn of(&mut self, state: &GameState) -> Key {
        if self.described.len() > ROOM {
            self.described.clear();
        }
        self.out.clear();
        self.abilities.0.clear();
        self.actions.0.clear();
        self.cards.clear();
        self.cards.resize(state.cards.len(), NEW);
        let mut walk = Walk { state, met: 0, keys: self };
        walk.game();
        walk.latest();
        walk.first();
        walk.lists();
        xxh3_128(&self.out)
    }
}

struct Walk<'a> {
    state: &'a GameState,
    /// How many cards have been met.
    met: u32,
    keys: &'a mut Keys,
}

impl Walk<'_> {
    fn put(&mut self, number: i32) {
        self.keys.out.extend_from_slice(&number.to_le_bytes());
    }
    fn flags(&mut self, flags: &[bool]) {
        self.keys.out.extend(flags.iter().map(|&flag| u8::from(flag)));
    }
    fn maybe(&mut self, number: Option<i32>) {
        self.flags(&[number.is_some()]);
        if let Some(number) = number {
            self.put(number);
        }
    }
    fn tile(&mut self, tile: Position) {
        self.put(tile.x);
        self.put(tile.y);
    }
    fn maybe_tile(&mut self, tile: Option<Position>) {
        self.maybe(tile.map(|at| at.x));
        self.maybe(tile.map(|at| at.y));
    }
    fn list<T>(&mut self, list: &[T], mut each: impl FnMut(&mut Self, &T)) {
        self.put(list.len() as i32);
        for one in list {
            each(self, one);
        }
    }

    fn game(&mut self) {
        let GameState {
            status,
            turn,
            turn_ended,
            turns_of,
            extra_turn,
            current,
            players,
            cards: _, // written where they are met. No rule can find one that nothing refers to
            board,
            neutral_receivers,
            actions,
            unresolved,
            follow_up,
            buffering,
            buffer,
            fallen,
            fallen_by_cause,
            fallen_per_step,
            heals,
            healed_this_turn,
            damage_this_turn,
            spells_this_turn,
            cards_this_turn,
            units_this_turn,
            summoned_this_turn,
            summoned_last_turn,
            attackers,
            spells_cast,
            minions_played,
            units_summoned,
            put_on_board,
            handed_to,
            forgotten,
            done_by_spells,
            lists: _,      // see lists()
            next_index: _, // only numbers things
            rng: _,        // the solver looks at every result of a draw
        } = self.state;
        self.cards(board);
        for player in players {
            self.player(player);
        }
        self.cards(neutral_receivers);
        // Only a cancelled choice can tell an extra turn that is over from none so far, and the solver never cancels.
        self.flags(&[*turn_ended, *extra_turn == Some(true), *healed_this_turn, *buffering]);
        for number in [*status as i32, *turn, i32::from(*current), *spells_this_turn, *cards_this_turn, *units_this_turn, heals[0], heals[1]] {
            self.put(number);
        }
        self.list(turns_of, |walk, &player| walk.put(i32::from(player)));
        self.flags(&[follow_up.is_some()]);
        if let Some(PendingFollowUp { card, choice, chosen, snapshot: _ }) = follow_up {
            // The solver never cancels, so it needs no snapshot.
            self.card(*card);
            self.list(chosen, |walk, tile| walk.maybe_tile(Some(*tile)));
            let hash = self.describe(choice, |_| false).0;
            self.keys.out.extend_from_slice(&hash.to_le_bytes());
        }
        self.list(unresolved, |walk, act| walk.action(&actions[act.0 as usize]));
        self.list(buffer, |walk, PhaseEvent { phase, action }| {
            walk.put(*phase as i32);
            walk.action(&actions[action.0 as usize]);
        });
        // When there is no room for all of the dead, the first ones come back.
        self.list(fallen, |walk, dead| walk.cards(dead));
        self.list(fallen_by_cause, |walk, dead| walk.cards(dead));
        self.list(fallen_per_step, |walk, steps| walk.list(steps, |walk, &count| walk.put(count as i32)));
        self.list(summoned_this_turn, |walk, &card| walk.placed(Some(card)));
        self.list(summoned_last_turn, |walk, &card| walk.placed(Some(card)));
        self.list(handed_to, |walk, by| walk.by(by));
        self.list(forgotten, |walk, by| walk.by(by));
        // Lists without an order come after those with one, so that cards that look alike have their numbers by then.
        // These are counted, or picked from at random, and otherwise only the last are asked for. See latest().
        self.unordered(damage_this_turn, |&DamageRecord { ty, source, amount, total }| {
            (source, [ty as i32, amount, i32::from(total.is_some()), total.unwrap_or(0)])
        });
        self.list(attackers, |walk, units| walk.unordered(units, |&unit| (Some(unit), [])));
        self.unordered(spells_cast, |&spell| (Some(spell), []));
        self.unordered(minions_played, |&By { card, player }| (Some(card), [i32::from(player)]));
        self.unordered(units_summoned, |&By { card, player }| (Some(card), [i32::from(player)]));
        self.unordered(put_on_board, |&Put { card, player, ty }| (Some(card), [i32::from(player), ty as i32]));
        // `action` is only compared with the one being carried out.
        self.unordered(done_by_spells, |&Done { action: _, ty, player, card, spell: _ }| (Some(card), [ty as i32, i32::from(player)]));
        let mut spells: Vec<i32> = done_by_spells.iter().map(|done| self.act(done.spell)).collect();
        spells.sort_unstable();
        self.list(&spells, |walk, &spell| walk.put(spell));
    }

    fn player(&mut self, player: &PlayerState) {
        let PlayerState {
            mana,
            max_mana,
            has_starting_hand,
            winner,
            spell_active,
            spell,
            replaces_made,
            no_two_alike,
            hand,
            deck,
            deck_before,
            receivers,
        } = player;
        for number in [*mana, *max_mana, *replaces_made] {
            self.put(number);
        }
        self.flags(&[*has_starting_hand, *winner, *spell_active, *no_two_alike, deck_before.is_some()]);
        self.card(*spell);
        self.list(hand, |walk, &card| walk.card(card));
        self.cards(deck);
        self.cards(receivers);
        if let Some(DeckBefore { cards, since: _ }) = deck_before {
            self.cards(cards); // cards made from now on are always newer than `since`
        }
    }

    fn by(&mut self, &By { card, player }: &By) {
        self.card(Some(card));
        self.put(i32::from(player));
    }
    fn cards(&mut self, cards: &[Ix]) {
        self.list(cards, |walk, &card| walk.card(Some(card)));
    }
    /// All about a card when it is first met. After that only its number.
    fn card(&mut self, card: Option<Ix>) {
        let Some(index) = card else { return self.put(-1) };
        let known = self.keys.cards[index.0 as usize];
        if known != NEW {
            return self.put(known as i32);
        }
        self.keys.cards[index.0 as usize] = self.met;
        self.put(self.met as i32);
        self.met += 1;
        let state = self.state;
        let Card {
            index: _, // numbering
            id,
            kind,
            owner,
            location,
            misfiled,
            at,
            general,
            was_general,
            played,
            removed,
            exhausted,
            awaiting_cleanup,
            spell,
            base_hp,
            damage,
            moves_made,
            attacks_made,
            modifiers,
            dropped,
            unattached,
            arrived,
            played_by: _, // only says who came first. See first()
            played_in,
            gives,
            follow_up_of,
            bargain,
        } = state.card(index);
        for number in [*id as i32, *kind as i32, *location as i32, *damage, *moves_made, *attacks_made] {
            self.put(number);
        }
        self.flags(&[*misfiled, *general, *was_general, *played, *removed, *exhausted, awaiting_cleanup.is_some(), gives.is_some()]);
        // Where a card was before it was gone matters only to what is listed with its place. Else a spell that works
        // wherever it is aimed would lead to 45 positions.
        if *location != Location::Void {
            self.tile(*at);
        }
        for number in [owner.map(i32::from), spell.map(|id| id as i32), *base_hp, *arrived] {
            self.maybe(number);
        }
        let played_in = played_in.map(|action| self.act(action));
        self.maybe(played_in);
        self.card(*follow_up_of);
        self.maybe(bargain.map(|which| which as i32));
        self.list(modifiers, Self::modifier);
        self.list(dropped, Self::modifier);
        self.specs(unattached);
        self.specs(gives.as_deref().unwrap_or_default());
    }
    fn placed(&mut self, card: Option<Ix>) {
        self.card(card);
        if let Some(card) = card {
            self.tile(self.state.card(card).at);
        }
    }

    fn modifier(&mut self, modifier: &Modifier) {
        let Modifier {
            spec,
            index,
            active,
            was_active,
            removed,
            depleted,
            met,
            from_aura,
            inherent,
            used,
            triggered,
            fleeting,
            ends,
            starts,
            parent,
            applied_by: _, // only says who came first. See first()
            source_card,
            coverage,
            rare,
        } = modifier;
        self.ability(Some(*index));
        self.spec(spec);
        self.flags(&[
            *active,
            *was_active,
            *removed,
            *depleted,
            *met,
            *from_aura,
            *inherent,
            *used,
            *triggered,
            *fleeting,
            coverage.is_some(),
            rare.is_some(),
        ]);
        self.put(*ends);
        self.put(*starts);
        self.ability(*parent);
        self.card(*source_card);
        if let Some(coverage) = coverage {
            let Coverage { cards, leaving, stale } = &**coverage;
            self.cards(cards);
            self.cards(leaving);
            self.flags(&[*stale]);
        }
        if let Some(rare) = rare {
            self.rare(rare, spec.ty);
        }
    }

    fn rare(&mut self, rare: &Rare, ty: ModifierType) {
        let Rare {
            cost,
            turns_left,
            counted,
            counted_before,
            absorbed,
            saved_from,
            cards_left,
            fulfilled,
            tally,
            brought_by,
            list,
            list_from,
            saved_list,
            saved_with,
            unswapped,
            pets,
            pets_called,
        } = rare;
        for number in [*cost, *turns_left, *counted, *counted_before] {
            self.maybe(number);
        }
        // The actions these name are compared only with the one being carried out.
        self.flags(&[absorbed.is_some(), saved_from.is_some(), *fulfilled]);
        self.flags(&[cards_left.is_some(), tally.is_some(), list.is_some(), saved_list.is_some(), saved_with.is_some(), pets.is_some()]);
        self.list(cards_left.as_deref().unwrap_or_default(), |walk, &id| walk.put(id as i32));
        // Cards or spells that counted, none of which can again. But one trial counts costs.
        let tally = tally.as_deref().unwrap_or_default();
        self.put(tally.len() as i32);
        if ty == ModifierType::ModifierFateSonghaiMinionQuest {
            self.list(tally, |walk, &cost| walk.put(cost));
        }
        self.card(*brought_by);
        self.ability(*list_from);
        self.shared(list.as_deref().unwrap_or_default());
        self.shared(saved_list.as_deref().unwrap_or_default());
        self.specs(saved_with.as_deref().unwrap_or_default());
        self.specs(unswapped.as_slice());
        if let Some(Pets { to_act, plan }) = pets {
            self.cards(to_act);
            self.list(plan, |walk, &PetAction { attack, source, target, to }| {
                walk.flags(&[attack]);
                walk.card(Some(source));
                walk.card(Some(target));
                walk.tile(to);
            });
        }
        self.cards(pets_called);
    }

    fn action(&mut self, action: &Action) {
        let Action {
            index,
            ty,
            player,
            parent,
            root,
            source,
            target,
            to,
            trigger,
            causes,
            from,
            slots,
            moved,
            cost,
            played_as,
            replaced,
            cast,
            aimed_at,
            counted,
            damaging,
            immediate,
            amount,
            bonus,
            multiplier,
            absorbed,
            redirected,
            no_strikeback,
            ignored,
            damage,
            healed,
            newest_then,
            around,
            in_front_of,
            behind,
            spell,
            option,
            exhaustion,
            modifier,
        } = action;
        let index = self.act(*index);
        let parent = parent.map(|Parent { index, ty }| (self.act(index), ty));
        let root = root.map(|root| self.act(root));
        for number in [index, *ty as i32, i32::from(*player), *cost, *bonus, *multiplier, *absorbed, *redirected, *healed] {
            self.put(number);
        }
        let newest_then = newest_then.map(|newest| {
            // How many of its target's abilities are no newer than that.
            target.map_or(0, |target| self.state.card(target).modifiers.iter().filter(|m| i64::from(m.index) <= newest).count() as i32)
        });
        let ids = [spell.map(|id| id as i32), trigger.map(|ty| ty as i32), option.map(|option| option as i32)];
        for number in [parent.map(|p| p.0), parent.map(|p| p.1 as i32), root, *counted, *amount, *damage, newest_then].into_iter().chain(ids) {
            self.maybe(number);
        }
        for card in [source, target, played_as, replaced, aimed_at, in_front_of, behind] {
            self.placed(*card);
        }
        for tile in [to, from, around] {
            self.maybe_tile(*tile);
        }
        self.flags(&[*damaging, *immediate, *no_strikeback, *ignored, cast.is_some(), exhaustion.is_some(), modifier.is_some()]);
        self.list(causes, |walk, &cause| walk.ability(Some(cause)));
        self.list(slots, |walk, &slot| walk.put(slot as i32));
        self.list(moved, |walk, &(unit, from)| {
            walk.card(Some(unit));
            walk.tile(from);
        });
        if let Some(cast) = cast {
            let hash = self.describe(cast, |_| false).0;
            self.keys.out.extend_from_slice(&hash.to_le_bytes());
        }
        if let Some(Exhaustion { exhausted, moves_made, attacks_made }) = exhaustion {
            self.flags(&[*exhausted]);
            self.put(*moves_made);
            self.put(*attacks_made);
        }
        if let Some(ActionModifier { index, ty, new }) = modifier {
            self.ability(Some(*index));
            self.put(*ty as i32);
            self.list(new.as_slice(), |walk, new| walk.modifier(new));
        }
    }

    /// The number of an ability, which may be gone.
    fn ability(&mut self, index: Option<u32>) {
        let number = index.map_or(-1, |index| self.keys.abilities.of(index.into()));
        self.put(number);
    }
    /// The number of an action. Those from before the game have none.
    fn act(&mut self, index: i32) -> i32 {
        if index < 0 { index } else { self.keys.actions.of(index.into()) }
    }

    fn describe<T: Debug + Any + Send + Sync>(&mut self, shared: &Arc<T>, is_copy: impl Fn(&T) -> bool) -> (u128, bool) {
        let described = match self.keys.described.entry(Arc::as_ptr(shared).cast()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(room) => {
                room.insert(Described { _held: shared.clone(), hash: xxh3_128(format!("{shared:?}").as_bytes()), is_copy: is_copy(shared) })
            }
        };
        (described.hash, described.is_copy)
    }
    fn specs(&mut self, specs: &[Spec]) {
        self.list(specs, Self::spec);
    }
    /// Everything an ability is made from.
    fn spec(&mut self, spec: &Spec) {
        let (mut hash, is_copy) = self.describe(spec, is_copy);
        self.flags(&[is_copy]);
        if is_copy {
            let plain = self.without_sources(spec);
            hash = xxh3_128(format!("{plain:?}").as_bytes());
        }
        self.keys.out.extend_from_slice(&hash.to_le_bytes());
    }
    /// Writes down what it and what is in it were copied from, and leaves that out of the rest.
    fn without_sources(&mut self, spec: &ModifierSpec) -> ModifierSpec {
        let mut plain = spec.clone();
        self.flags(&[plain.copy_of.is_some()]);
        if let Some(CopyOf { ends, starts, source_card, list, gained }) = plain.copy_of.take() {
            self.put(ends);
            self.put(starts);
            self.card(source_card);
            self.ability(list);
            self.flags(&[gained]);
        }
        for inner in inside_mut(&mut plain) {
            if is_copy(inner) {
                *inner = Arc::new(self.without_sources(inner));
            }
        }
        plain
    }
    fn shared(&mut self, list: &[Listed]) {
        self.list(list, |walk, one| match one {
            Listed::Spec(spec) => {
                walk.flags(&[true]);
                walk.spec(spec);
            }
            Listed::Number(number) => {
                walk.flags(&[false]);
                walk.put(*number);
            }
        });
    }

    /// Lists that abilities met so far share with their copies. A list can name others, so it goes on until there are no more.
    fn lists(&mut self) {
        let mut number = 0;
        while let Some(&index) = self.keys.abilities.0.get(number) {
            if let Some(list) = self.state.lists.get(&(index as u32)) {
                self.put(number as i32);
                self.shared(list);
            }
            number += 1;
        }
    }

    /// A list whose order nothing asks for. Sorting may tell apart what is the same, but never the other way round.
    fn unordered<T, const N: usize>(&mut self, list: &[T], show: impl Fn(&T) -> (Option<Ix>, [i32; N])) {
        let mut shown: Vec<_> = list
            .iter()
            .map(|one| {
                let (card, more) = show(one);
                let label = card.map(|card| (self.state.card(card).id, self.keys.cards[card.0 as usize], self.state.card(card).owner));
                (label, more, card)
            })
            .collect();
        shown.sort_by_key(|&(label, more, _)| (label, more));
        self.list(&shown, |walk, &(_, more, card)| {
            walk.card(card);
            more.into_iter().for_each(|number| walk.put(number));
        });
    }

    /// The last things done, for the cards that bring one back.
    fn latest(&mut self) {
        let state = self.state;
        let id = |card: Option<&Ix>| card.map(|&card| state.card(card).id as i32);
        self.maybe(id(state.spells_cast.last()));
        for player in [0, 1] {
            let mine = || state.spells_cast.iter().rev().filter(move |&&spell| state.card(spell).owner == Some(player));
            let last = id(mine().next());
            self.maybe(last);
            self.maybe(id(mine().find(|&&spell| Some(state.card(spell).id as i32) != last))); // Deja Vu leaves out its own kind
            let by_hand = [ActionType::PlayCardFromHandAction, ActionType::PlaySignatureCardAction];
            let cast = state
                .put_on_board
                .iter()
                .rev()
                .find(|put| put.player == player && state.card(put.card).kind == Kind::Spell && by_hand.contains(&put.ty));
            self.maybe(id(cast.map(|put| &put.card)));
            self.maybe(cast.and_then(|put| state.card(put.card).arrived));
            self.card(state.minions_played.iter().rev().find(|by| by.player == player).map(|by| by.card));
        }
    }

    /// Who came first, where something goes by that: abilities on the board that summon, units, and what the generals wear.
    /// See `comes_first` in the kernel's `spawning.rs`, and `worn_artifacts`.
    fn first(&mut self) {
        let state = self.state;
        let abilities = || state.board.iter().flat_map(|&card| &state.card(card).modifiers);
        let mut summoners: Vec<&Modifier> =
            abilities().filter(|m| m.summon.is_some() || !m.summon_one_of.is_empty() || !m.summon_from.is_empty()).collect();
        summoners.sort_by_key(|m| (m.applied_by, m.index));
        self.list(&summoners, |walk, m| walk.ability(Some(m.index)));
        let mut cards = state.board.clone();
        cards.extend(abilities().filter(|m| m.durability.is_some()).filter_map(|m| m.source_card));
        cards.sort_unstable();
        cards.dedup();
        cards.sort_by_key(|&card| state.card(card).played_by.unwrap_or(-1));
        self.cards(&cards);
    }
}

/// The abilities that one names. If this missed any, keys would tell apart copies that are the same, and no worse.
fn inside(spec: &ModifierSpec) -> impl Iterator<Item = &Spec> {
    let auras = [&spec.aura, &spec.reaching].into_iter().flatten().flat_map(|aura| &aura.grants);
    let tokens = [&spec.sentinel, &spec.build].into_iter().flatten().map(|token| &token.ability);
    let builds = spec.builds.iter().flat_map(|builds| &builds.with);
    let reveal = spec.reveal.iter().flat_map(|reveal| &reveal.with);
    spec.gives.iter().chain(&spec.or_gives).chain(&spec.summon_with).chain(auras).chain(tokens).chain(builds).chain(reveal)
}
fn inside_mut(spec: &mut ModifierSpec) -> impl Iterator<Item = &mut Spec> {
    let ModifierSpec { gives, or_gives, summon_with, aura, reaching, sentinel, build, builds, reveal, .. } = spec;
    let auras = [aura, reaching].into_iter().flatten().flat_map(|aura| &mut aura.grants);
    let tokens = [sentinel, build].into_iter().flatten().map(|token| &mut token.ability);
    let builds = builds.iter_mut().flat_map(|builds| &mut builds.with);
    let reveal = reveal.iter_mut().flat_map(|reveal| &mut reveal.with);
    gives.iter_mut().chain(or_gives).chain(summon_with).chain(auras).chain(tokens).chain(builds).chain(reveal)
}
fn is_copy(spec: &ModifierSpec) -> bool {
    spec.copy_of.is_some() || inside(spec).any(|inner| is_copy(inner))
}
