//! How modifiers come and go: applying and removing them, switching them on and off, auras growing and shrinking, and
//! timed ones running out. As `lifecycle.ts`.

use crate::behaviour::{self, Identity, covered_by, works_where};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act};
use crate::types::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Whether cards made with these abilities would share a list with others.
pub fn uses_lists(specs: &[Spec]) -> bool {
    specs.iter().any(|spec| spec.copy_of.is_some_and(|c| c.list.is_some()) || uses_lists(&spec.summon_with))
}

/// The same abilities, sharing new lists that start out as the old ones are now.
pub fn with_new_lists(r: &mut R, specs: &[Spec], into: &mut BTreeMap<u32, SharedList>) -> Vec<Spec> {
    let renew = |spec: &Spec| {
        if !uses_lists(std::slice::from_ref(spec)) {
            return spec.clone();
        }
        let mut copy = ModifierSpec::clone(spec);
        copy.summon_with = with_new_lists(r, &spec.summon_with, into);
        if let Some(of) = &mut copy.copy_of
            && let Some(old) = of.list
        {
            let list = r.next_index();
            into.insert(list, r.state.lists[&old].clone());
            of.list = Some(list);
        }
        Arc::new(copy)
    };
    specs.iter().map(renew).collect()
}

/// For a card that is made with this, but should have it as something gained since.
pub fn gained(spec: &Spec) -> Spec {
    let copy_of = CopyOf { gained: true, ..spec.copy_of.unwrap_or_default() };
    Arc::new(ModifierSpec { copy_of: Some(copy_of), ..ModifierSpec::clone(spec) })
}
pub fn all_gained(specs: &[Spec]) -> Vec<Spec> {
    specs.iter().map(gained).collect()
}

pub fn apply(r: &mut R, card: Ix, spec: impl Into<Spec>) {
    apply_modifier(r, card, &spec.into(), None, false);
}
/// Something that goes when the ability that gave it goes.
pub fn apply_from(r: &mut R, card: Ix, spec: impl Into<Spec>, parent: &M) {
    apply_modifier(r, card, &spec.into(), Some(parent), false);
}

/// `inherent` is for what the card was made with, rather than what it gained since.
pub fn apply_modifier(r: &mut R, card: Ix, spec: &Spec, parent: Option<&M>, inherent: bool) {
    // While running, the original makes the action even for a card that is gone. Nothing is attached then.
    if r.card(card).removed && !r.running {
        return;
    }
    let mut modifier = new_modifier(r, spec, parent);
    modifier.inherent = inherent && !spec.copy_of.is_some_and(|c| c.gained);
    if r.running {
        submit_new(r, card, modifier);
    } else {
        attach(r, card, modifier); // setting up the game, or restoring it
    }
}
fn submit_new(r: &mut R, card: Ix, modifier: Modifier) {
    let mut request = act(A::ApplyModifierAction).on(card);
    request.modifier = Some(ActionModifier { index: modifier.index, ty: modifier.ty, new: Some(Box::new(modifier)) });
    r.submit(request);
}

pub fn remove_modifier(r: &mut R, card: Ix, index: u32) {
    // While restoring the game, the original can't yet remove anything, so a shadow creep
    // count gains a second label until it next changes.
    if r.running && r.is_attached(card, index) {
        let mut request = act(A::RemoveModifierAction).on(card);
        request.modifier = Some(ActionModifier { index, ty: r.modifier(card, index).ty, new: None });
        r.submit(request);
    }
}
/// The newest first.
pub fn remove_given_to_self(r: &mut R, m: &M) {
    for given in r.given_to_self(m.on, m.index).into_iter().rev() {
        remove_modifier(r, m.on, given);
    }
}

fn new_modifier(r: &mut R, spec: &Spec, parent: Option<&M>) -> Modifier {
    let index = r.next_index();
    // The original asks the whole line of parents, so what an aura's gift gives counts too.
    let from_aura = parent.is_some_and(|p| p.aura.is_some() || behaviour::of(p.ty).met.is_some() || r.modifier(p.on, p.index).from_aura);
    let copy_of = spec.copy_of.unwrap_or_default();
    let mut rare = None;
    if let Some(list) = copy_of.list {
        rare = Some(Rare { list_from: Some(list), saved_list: Some(r.state.lists[&list].clone()), ..Rare::default() });
    }
    if uses_lists(&spec.summon_with) {
        let mut lists = BTreeMap::new();
        rare.get_or_insert_default().saved_with = Some(with_new_lists(r, &spec.summon_with, &mut lists));
        r.state.lists.append(&mut lists);
    }
    Modifier {
        spec: if spec.copy_of.is_none() { spec.clone() } else { Arc::new(ModifierSpec { copy_of: None, ..ModifierSpec::clone(spec) }) },
        index,
        active: false,
        was_active: false,
        removed: false,
        depleted: false,
        met: false,
        from_aura,
        inherent: false,
        used: false,
        triggered: false,
        fleeting: false,
        ends: copy_of.ends,
        starts: copy_of.starts,
        parent: parent.map(|p| p.index),
        applied_by: -1,
        source_card: copy_of.source_card,
        coverage: spec.aura.is_some().then(|| Box::new(Coverage { cards: Vec::new(), leaving: Vec::new(), stale: true })),
        rare: rare.map(Box::new),
    }
}

/// What a copy of a unit gets: everything on it that isn't there because of an aura.
pub fn copies_of(r: &mut R, card: Ix) -> Vec<Spec> {
    // The original never copies a player's modifiers, which live on the general.
    let is_copied =
        |m: &Modifier| !m.from_aura && m.cloneable.unwrap_or(!behaviour::of(m.ty).not_copied) && !m.ty.as_str().starts_with("PlayerModif");
    let (identity, mut copied): (Vec<u32>, Vec<u32>) = r.those(card, is_copied).into_iter().partition(|&i| is_identity(r.modifier(card, i)));
    copied.extend(identity);
    copied.into_iter().map(|i| clone_of(r, card, i)).collect()
}

/// A modifier as a copy of its card would get it.
pub fn clone_of(r: &mut R, card: Ix, index: u32) -> Spec {
    let m = r.modifier(card, index);
    let shared = behaviour::of(m.ty).shares_list;
    let mut spec = ModifierSpec::clone(m.rare.as_ref().and_then(|rare| rare.unswapped.as_ref()).unwrap_or(&m.spec));
    if let Some(with) = m.rare.as_ref().and_then(|rare| rare.saved_with.as_ref()) {
        spec.summon_with = with.clone();
    }
    spec.copy_of = Some(CopyOf { ends: m.ends, starts: m.starts, source_card: m.source_card, list: shared.then_some(index), gained: !m.inherent });
    if shared && !r.state.lists.contains_key(&index) {
        let list = saved_list_of(r.modifier(card, index));
        r.state.lists.insert(index, list);
    }
    Arc::new(spec)
}

/// For a building, the list is what the card it becomes will have.
pub fn saved_list_of(m: &Modifier) -> SharedList {
    if let Some(saved) = m.rare.as_ref().and_then(|rare| rare.saved_list.as_ref()) {
        return saved.clone();
    }
    m.builds.as_ref().map_or(&m.gives, |builds| &builds.with).iter().cloned().map(Listed::Spec).collect()
}
/// The list that copies of this one share. It starts as this one's own did.
pub fn copies_list<'r>(r: &'r mut R, m: &M) -> &'r mut SharedList {
    if !r.state.lists.contains_key(&m.index) {
        let list = saved_list_of(r.modifier(m.on, m.index));
        r.state.lists.insert(m.index, list);
    }
    r.state.lists.get_mut(&m.index).expect("just made")
}

/// The list an ability uses up or adds to. A unit's own starts out as printed. Its copies all
/// use one list, separate from the unit's, so what one of them takes is gone for the others.
pub fn list_mut<'r>(r: &'r mut R, m: &M) -> &'r mut SharedList {
    if let Some(from) = r.modifier(m.on, m.index).list_from() {
        return r.state.lists.get_mut(&from).expect("a list that is shared");
    }
    let modifier = r.modifier_mut(m.on, m.index);
    if modifier.rare_mut().list.is_none() {
        let list = saved_list_of(modifier);
        modifier.rare_mut().list = Some(list);
    }
    modifier.rare_mut().list.as_mut().expect("just made")
}
pub fn specs_in(list: &SharedList) -> Vec<Spec> {
    let spec = |one: &Listed| if let Listed::Spec(spec) = one { Some(spec.clone()) } else { None };
    list.iter().filter_map(spec).collect()
}

/// Makes the card that a unit's ability puts in play, from a list the ability adds one thing to each time. Copies
/// of the ability share the list. So later cards get what was added for earlier ones, and so does an earlier one
/// that has yet to be played.
pub fn create_from_list(r: &mut R, m: &M, added: Spec, create: impl FnOnce(&mut R, Vec<Spec>) -> Ix) -> Ix {
    let list = list_mut(r, m);
    list.push(Listed::Spec(added.clone()));
    let list = specs_in(list);
    let card = create(r, list);
    let Some(from) = r.modifier(m.on, m.index).list_from() else { return card };
    for other in r.hatching.get(&from).cloned().unwrap_or_default() {
        if !r.card(other).played && r.card(other).id == r.card(card).id {
            r.card_mut(other).unattached.push(added.clone());
        }
    }
    r.hatching.entry(from).or_default().push(card);
    card
}

/// An ability for a card made from a list. If the list is shared, all who get the ability from it share a list of its own.
pub fn listed(r: &mut R, m: &M, ability: &ModifierSpec) -> Spec {
    let mut ability = ability.clone();
    if r.modifier(m.on, m.index).list_from().is_some() {
        let list = r.next_index();
        r.state.lists.insert(list, Vec::new());
        ability.copy_of = Some(CopyOf { list: Some(list), ..CopyOf::default() });
    }
    Arc::new(ability)
}

/// What makes a card this card beyond what is printed on it: such as what hatches from an egg.
pub fn identity_of(r: &mut R, card: Ix) -> Vec<Spec> {
    let mut copies = copies_of(r, card);
    copies.retain(|spec| is_identity(spec));
    copies
}
pub fn is_identity(spec: &ModifierSpec) -> bool {
    match behaviour::of(spec.ty).identity {
        Identity::No => false,
        Identity::Yes => true,
        Identity::IfOriginalCard => spec.original_card.is_some(),
    }
}

/// The card loses these, but whatever gave them still knows them, and later takes them back for all to see.
fn drop_fleeting(r: &mut R, card: Ix) {
    if r.card(card).modifiers.iter().any(|m| m.fleeting) {
        let card = r.card_mut(card);
        let (dropped, kept) = std::mem::take(&mut card.modifiers).into_iter().partition(|m| m.fleeting);
        card.modifiers = kept;
        card.dropped.extend::<Vec<Modifier>>(dropped);
    }
}

/// The card must not have been removed.
pub fn attach(r: &mut R, card: Ix, mut modifier: Modifier) {
    modifier.source_card = modifier.source_card.or(r.arriving.last().copied()).or(Some(card));
    drop_fleeting(r, card);
    let m = M { on: card, index: modifier.index, spec: modifier.spec.clone() };
    r.card_mut(card).modifiers.push(modifier);
    if let Some(attaching) = &behaviour::of(m.ty).attaching {
        attaching(r, card, &m);
    }
    sync(r, card, m.index);
    if let Some(attached) = &behaviour::of(m.ty).attached {
        attached(r, card, &m);
    }
}

pub fn unattach(r: &mut R, card: Ix, index: u32) {
    if !r.is_attached(card, index) {
        return;
    }
    let m = r.m(card, index);
    if let Some(removing) = &behaviour::of(m.ty).removing {
        removing(r, card, &m);
    }
    drop_fleeting(r, card);
    let on = r.card_mut(card);
    let gone = [&mut on.modifiers, &mut on.dropped].into_iter().find_map(|list| {
        let place = list.iter().position(|m| m.index == index)?;
        Some(list.remove(place))
    });
    r.limbo.extend(gone.map(|gone| Modifier { removed: true, ..gone }));
    if let Some(removed) = &behaviour::of(m.ty).removed {
        removed(r, card, &m);
    }
    sync(r, card, index);
    r.trigger(&m, |r| {
        // Whatever it gave goes with it, even if an aura has lost track.
        for (on, owned) in given_by(r, index).into_iter().rev() {
            remove_modifier(r, on, owned);
        }
    });
}

/// Modifiers that came from another one, in the order it gave them.
fn given_by(r: &R, index: u32) -> Vec<(Ix, u32)> {
    let mut given = Vec::new();
    for on in r.state.all_cards() {
        let card = r.card(on);
        given.extend(card.modifiers.iter().chain(&card.dropped).filter(|m| m.parent == Some(index)).map(|m| (on, m.index)));
    }
    given.sort_by_key(|&(_, index)| index);
    given
}

/// When a card changes sides, what it does to each general switches over.
pub fn swap_generals(r: &mut R, m: &M) {
    let given = given_by(r, m.index).into_iter();
    let given: Vec<_> = given.filter(|&(on, owned)| r.is_general(on) && !r.modifier(on, owned).from_aura).collect();
    for (on, owned) in given {
        let to = r.state.general_of(opponent_of(r.owner(on)));
        move_modifier(r, owned, on, to, Some(m));
    }
}

/// Takes a modifier off one card and puts a fresh one, just as old, on another.
pub fn move_modifier(r: &mut R, index: u32, from: Ix, to: Ix, parent: Option<&M>) {
    let old = r.modifier(from, index).clone();
    let mut copy = new_modifier(r, &old.spec, parent);
    (copy.ends, copy.starts, copy.source_card) = (old.ends, old.starts, old.source_card);
    if let Some(rare) = old.rare.filter(|rare| !rare.pets_called.is_empty()) {
        copy.rare_mut().pets_called = rare.pets_called;
    }
    remove_modifier(r, from, index);
    submit_new(r, to, copy);
}

pub fn parent_of(r: &R, card: Ix, index: u32) -> Option<M> {
    let parent = r.modifier(card, index).parent?;
    r.state.all_cards().find(|&on| r.card(on).modifiers.iter().any(|m| m.index == parent)).map(|on| r.m(on, parent))
}

pub fn sync(r: &mut R, card: Ix, index: u32) {
    refresh_active(r, card, index);
    shrink_aura(r, card, index);
    grow_aura(r, card, index);
}

fn whereabouts(card: &Card) -> Location {
    if card.misfiled && card.location == Location::Board { Location::Deck } else { card.location }
}

pub fn should_be_active(r: &R, on: Ix, index: u32) -> bool {
    let (card, m) = (r.card(on), r.modifier(on, index));
    if r.state.status != Status::Active || m.removed || m.triggered || !works_where(m, whereabouts(card)) {
        return false;
    }
    let parent = m.parent.and_then(|parent| card.modifiers.iter().find(|p| p.index == parent));
    if parent.is_some_and(|p| behaviour::of(p.ty).met.is_some() && !p.met) {
        return false;
    }
    // Armorsmith's works while it has a Barrier to pay with.
    if m.ty == T::PlayerModifierManaModifierUseModifier
        && !crate::duelyst2::giver_of(r, m).is_some_and(|giver| carries(r.card(giver), T::ModifierShield))
    {
        return false;
    }
    if m.just_one {
        let earlier = card.modifiers.iter().take_while(|other| other.index != index);
        return !earlier.into_iter().any(|other| other.active && other.ty == m.ty && other.buffs == m.buffs);
    }
    let behaviour = behaviour::of(m.ty);
    if behaviour.limit == 0 {
        return true;
    }
    // One that is already working only gives way to earlier ones. Otherwise any of them keeps it out.
    let rivals = if m.active {
        let place = card.modifiers.iter().position(|other| other.index == index);
        &card.modifiers[..place.unwrap_or(card.modifiers.len().saturating_sub(1))]
    } else {
        &card.modifiers[..]
    };
    let is_rival = |other: &&Modifier| {
        other.index != index
            && other.active
            && other.ty == m.ty
            && other.original_card == m.original_card
            && (!behaviour.apart_if_completed || other.completed == m.completed)
    };
    rivals.iter().filter(is_rival).count() < behaviour.limit
}

pub fn check_condition(r: &mut R, card: Ix, index: u32) {
    let modifier = r.modifier(card, index);
    if let Some(met) = &behaviour::of(modifier.ty).met {
        let (active, before) = (modifier.active, modifier.met);
        let m = r.m(card, index);
        let now = active && met(r, card, &m);
        if now != before {
            r.modifier_mut(card, index).met = now;
        }
    }
}

pub fn refresh_active(r: &mut R, card: Ix, index: u32) {
    let now = should_be_active(r, card, index);
    let modifier = r.modifier(card, index);
    let before = modifier.active;
    let behaviour = behaviour::of(modifier.ty);
    // Written only if it differs, or no card would stay shared between states.
    if modifier.was_active != before || before != now || modifier.coverage.as_ref().is_some_and(|c| !c.stale) {
        let modifier = r.modifier_mut(card, index);
        (modifier.was_active, modifier.active) = (before, now);
        if let Some(coverage) = &mut modifier.coverage {
            coverage.stale = true;
        }
    }
    check_condition(r, card, index);
    if behaviour.recount.is_some() || (now && behaviour.counting.is_some()) {
        let m = r.m(card, index);
        if let Some(recount) = &behaviour.recount {
            recount(r, card, &m);
        }
        if let Some(counting) = behaviour.counting.as_ref().filter(|_| now) {
            counting(r, card, &m);
        }
    }
    let modifier = r.modifier(card, index);
    let gains_health = modifier.buff_of(Stat::MaxHp).is_some();
    let breaks = modifier.durability == Some(0) && !modifier.removed;
    if now != before {
        // Replacing a unit's health also heals it completely.
        if now && (modifier.heals || modifier.rebased.contains(&Stat::MaxHp)) {
            r.card_mut(card).damage = 0;
        }
        // Gaining or losing a health buff can kill.
        if gains_health && is_active(r.card(card)) && r.arriving.last() != Some(&card) && r.stats(card).hp <= 0 {
            let m = r.m(card, index);
            r.trigger(&m, |r| r.submit(act(A::DieAction).on(card)));
        }
    }
    if breaks {
        remove_modifier(r, card, index);
        return;
    }
    let change = if now == before {
        &None
    } else if now {
        &behaviour.activated
    } else {
        &behaviour.deactivated
    };
    if change.is_some() || behaviour.refreshed.is_some() {
        let m = r.m(card, index);
        r.trigger(&m, |r| {
            for hook in [change, &behaviour.refreshed].into_iter().flatten() {
                hook(r, card, &m);
            }
        });
    }
}

fn look_again(r: &mut R, card: Ix, index: u32) {
    let modifier = r.modifier(card, index);
    let Some(aura) = modifier.aura.as_ref().filter(|_| modifier.coverage.as_ref().is_some_and(|c| c.stale)) else { return };
    let cards = covered_by(r, card, aura);
    let coverage = r.modifier_mut(card, index).coverage.as_mut().expect("just seen");
    let before = std::mem::replace(&mut coverage.cards, cards);
    coverage.leaving = before.into_iter().filter(|ix| !coverage.cards.contains(ix)).collect();
    coverage.stale = false;
}

/// What an ability does itself as auras are refreshed.
fn refresh_own_aura(r: &mut R, card: Ix, index: u32, shrinking: bool) {
    let modifier = r.modifier(card, index);
    let behaviour = behaviour::of(modifier.ty);
    if !behaviour.has(behaviour::Hooks::AURAS) {
        return;
    }
    let m = r.m(card, index);
    if let Some(recount) = &behaviour.recount {
        recount(r, card, &m);
    }
    let hook = if shrinking { &behaviour.aura_shrinks } else { &behaviour.aura_grows };
    if let Some(hook) = hook
        && r.modifier(card, index).active
    {
        hook(r, card, &m);
    }
}

pub fn shrink_aura(r: &mut R, card: Ix, index: u32) {
    refresh_own_aura(r, card, index, true);
    let modifier = r.modifier(card, index);
    let active = modifier.active;
    if modifier.coverage.is_none() || (!active && !modifier.was_active) {
        return;
    }
    if active {
        look_again(r, card, index);
    }
    let coverage = r.modifier(card, index).coverage.as_ref().expect("just seen");
    if coverage.leaving.is_empty() && (active || coverage.cards.is_empty()) {
        return;
    }
    let m = r.m(card, index);
    let take = |r: &mut R, all: bool| {
        let coverage = r.modifier_mut(card, index).coverage.as_mut().expect("just seen");
        std::mem::take(if all { &mut coverage.cards } else { &mut coverage.leaving })
    };
    r.trigger(&m, |r| {
        let leaving = take(r, false);
        take_back(r, index, leaving);
        if !active {
            let cards = take(r, true);
            take_back(r, index, cards);
        }
    });
}

pub fn grow_aura(r: &mut R, card: Ix, index: u32) {
    refresh_own_aura(r, card, index, false);
    let modifier = r.modifier(card, index);
    if !modifier.active || modifier.aura.is_none() || modifier.coverage.is_none() {
        return;
    }
    look_again(r, card, index);
    let m = r.m(card, index);
    let cards = r.modifier(card, index).coverage.as_ref().expect("just seen").cards.clone();
    r.trigger(&m, |r| {
        for target in cards {
            if r.card(target).modifiers.iter().any(|given| given.parent == Some(index)) {
                continue;
            }
            for spec in &m.aura.as_ref().expect("just seen").grants {
                apply_from(r, target, spec.clone(), &m);
            }
        }
    });
}

fn take_back(r: &mut R, index: u32, from: Vec<Ix>) {
    for target in from {
        for granted in r.given_to_self(target, index).into_iter().rev() {
            remove_modifier(r, target, granted);
        }
    }
}

pub fn age(r: &mut R, card: Ix, index: u32, ending: bool) {
    let modifier = r.modifier(card, index);
    let active = modifier.active;
    if !active && !works_where(modifier, whereabouts(r.card(card))) {
        return;
    }
    if modifier.own_turns && Some(r.state.current) != r.owner(card) {
        return;
    }
    let (is_extra, is_mine) = (r.state.extra_turn == Some(true), Some(r.state.current) == r.owner(card));
    let modifier = r.modifier_mut(card, index);
    let (elapsed, duration) = if ending {
        modifier.ends += 1;
        if let Some(duration) = modifier.spec.duration_end_turn.filter(|&duration| is_extra && duration > 0) {
            Arc::make_mut(&mut modifier.spec).duration_end_turn = Some(if is_mine { (duration - 1).max(1) } else { duration + 1 });
        }
        (modifier.ends, modifier.spec.duration_end_turn)
    } else {
        modifier.starts += 1;
        (modifier.starts, modifier.spec.duration_start_turn)
    };
    if duration.is_none_or(|duration| duration == 0 || elapsed < duration) {
        return;
    }
    if !active {
        return remove_modifier(r, card, index);
    }
    let m = r.m(card, index);
    r.trigger(&m, |r| {
        if let Some(expired) = &behaviour::of(m.ty).expired {
            expired(r, card, &m);
        }
        remove_modifier(r, card, index);
    });
}
