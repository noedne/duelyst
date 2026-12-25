//! Abilities that answer what players do with their cards, and deaths and healing. As `reactions.ts`.

use crate::behaviour::*;
use crate::board::*;
use crate::lifecycle::list_mut;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act, plays};
use crate::rules::{EGG, MECH};
use crate::sharing::share_keywords;
use crate::spawning::{free_tiles_around, pick_some};
use crate::types::*;
use crate::what::*;
use crate::when::*;
use std::sync::Arc;

fn silently(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card)
}
fn flies(card: &Card) -> bool {
    carries(card, T::ModifierFlying) || carries(card, T::ModifierBandedFlying)
}
/// As `my_minions_near`, tile by tile, but a free tile counts the first unit queued to arrive there.
fn my_minions_near_or_coming(r: &R, card: Ix, m: &M) -> Vec<Ix> {
    let (here, radius) = (r.at(card), m.radius.unwrap_or(1));
    let tiles = r.ctx.all_tiles().filter(|t| (t.x - here.x).abs() <= radius && (t.y - here.y).abs() <= radius && (m.with_self || *t != here));
    let units = tiles.filter_map(|tile| unit_still_at(r, tile).or_else(|| queued_unit_at(r, tile)));
    units.filter(|&unit| r.is_friend(unit, card) && !r.is_general(unit)).collect()
}
/// Silently summons around a point. The original puts up to eight free tiles in a random order, then picks among those.
fn summon_around(r: &mut R, card: Ix, centre: Ix, m: &M) {
    let tiles = pick_some(r, free_tiles_around(r, r.at(centre)), 8);
    for to in pick_some(r, tiles, m.count.unwrap_or(1) as usize) {
        r.submit(silently(r, card).to(to).summon(m.summons()));
    }
}
fn summon_one_beside(r: &mut R, card: Ix, summon: u32) {
    for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
        r.submit(silently(r, card).to(to).summon(summon));
    }
}
/// A second choice counts as well, unless the minion has been dispelled or the card says otherwise.
fn has_opening_gambit(r: &R, card: Ix) -> bool {
    let card = r.card(card);
    let definition = r.ctx.definition(card.id);
    card.modifiers.iter().any(|m| is_opening_gambit(m))
        || (definition.follow_up.is_some() && !definition.not_opening_gambit && !carries(card, T::ModifierSilence))
}
fn lash_out(r: &mut R, card: Ix, m: &M) {
    r.submit(act(A::RandomDamageAction).by(r.owner(card)).from(card).amount(m.amt()).option(Opt::Generals));
}
fn put_summon_in_hand(r: &mut R, card: Ix, m: &M) {
    r.submit(act(A::PutCardInHandAction).by(r.owner(card)).summon(m.summons()).with(m.summon_with.clone()));
}
fn give_target(r: &mut R, _: Ix, m: &M, a: Act) {
    r.give(r.hit(a), &m.gives);
}
fn both_draw(r: &mut R, card: Ix) {
    r.draw(r.owner(card));
    r.draw(opponent_of(r.owner(card)));
}
fn hurt_and_heal(r: &mut R, card: Ix, m: &M) {
    damage_enemy_general(r, card, m);
    heal_my_general(r, card, m);
}

pub fn fill(table: &mut Table) {
    summons(table);
    spells(table);
    blood_surges(table);
    draws(table);
    deaths(table);
    heals(table);
}

fn summons(table: &mut Table) {
    let is_part = |r: &R, card: Ix, m: &M, a: Act| {
        use A::*;
        let ty = r.action(a).ty;
        let is_playing = matches!(ty, PlayCardFromHandAction | PlayCardAction | PlayCardSilentlyAction | PlayCardAsTransformAction);
        let Some(played) = r.target_of(a).filter(|_| r.is_mine(a, card) && is_playing) else { return false };
        let played = Some(r.card(played).id);
        played == m.card || (played == m.summon && ty == PlayCardFromHandAction)
    };
    table.set(T::ModifierMechazorWatchPutMechazorInHand, after(Phase::Action, is_part, t(put_summon_in_hand)));
    // Whenever you make a Wraithling or Shadow Creep, makes the other there too. Any way of making one counts.
    let nocturne = after(
        Phase::AfterCleanup,
        |r, card, _, a| plays(r.action(a).ty) && r.is_mine(a, card),
        |r, card, m, a| {
            let Some(made) = r.target_of(a).map(|made| r.card(made).id) else { return };
            if let Some(place) = m.cards[..2].iter().position(|&id| id == made) {
                r.submit(silently(r, card).to(r.action(a).to.expect("a tile")).summon(m.cards[1 - place]));
            }
        },
    );
    table.set(T::ModifierNocturne, nocturne);
    table.set(T::ModifierOpponentSummonWatchBuffSelf, opponent_summoning(t(buff_self)));
    // Rizen: an egg of itself, on a free tile next to it.
    let rizen = opponent_summoning(|r, card, m, _| {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
            let egg = egg_from(r, m);
            r.submit(silently(r, card).to(to).summon(EGG).with(vec![egg]));
        }
    });
    table.set(T::ModifierOpponentSummonWatchSummonEgg, rizen);
    // Phantasm: one of the minions in your hand, at random.
    let phantasm = opponent_summoning(|r, card, m, _| {
        let mut minions = r.state.hand_of(r.player_of(card));
        minions.retain(|&held| r.is_unit(held));
        for minion in pick_some(r, minions, 1) {
            r.give(minion, &m.gives);
        }
    });
    table.set(T::ModifierOpponentSummonWatchDamageBuffMinionInHand, phantasm);
    table.set(T::ModifierOpponentSummonWatchDamageEnemyGeneral, opponent_summoning(t(damage_enemy_general)));
    table.set(T::ModifierSummonWatchBuffSelf, summoning(t(buff_self)));
    // Auroara
    let is_weak = |r: &R, _: Ix, m: &M, a: Act| base_atk_of(r.ctx, r.card(r.hit(a))) <= m.amt();
    table.set(T::ModifierSummonWatchIfLowAttackSummonedBuffSelf, summoning_if(is_weak, t(buff_self)));
    table.set(T::ModifierSummonWatchByEntityBuffSelf, summoning_if(of_card, t(buff_self)));
    table.set(T::ModifierSummonWatchByRaceBuffSelf, summoning_if(of_race, t(buff_self)));
    let strike = summoning_if(of_race, |r, card, m, _| r.damage_random_enemy(card, m.amt(), false));
    table.set(T::ModifierSummonWatchByRaceDamageEnemyMinion, strike);
    table.set(T::ModifierSummonWatchFromActionBarSpawnEntity, summoning_if(from_hand, t(play_next)));
    // Exhuming Sands: an Iron Dervish rises from it, unless the minion played is the one whose play brought the
    // sands. The original compares the cards behind the two steps.
    let is_later = |r: &R, card: Ix, m: &M, a: Act| {
        let brought_by = r.modifier(card, m.index).rare.as_ref().and_then(|rare| rare.brought_by);
        from_hand(r, card, m, a) && r.target_of(a) != brought_by
    };
    let sands = summoning_if(is_later, |r, card, m, _| {
        if !is_blocked(r, r.at(card)) {
            r.submit(silently(r, card).to(r.at(card)).summon(m.summons()));
        }
    });
    let sands = sands.attaching(|r, card, m| {
        let brought_by = r.root_card();
        r.modifier_mut(card, m.index).rare_mut().brought_by = brought_by;
    });
    table.set(T::ModifierSandPortal, sands);
    table.set(T::ModifierSummonWatchNearbyApplyModifiers, summoning_if(nearby, give_target));
    // Except for an egg it left behind itself, though by then it has left the board.
    let is_not_own = |r: &R, card: Ix, m: &M, a: Act| of_card(r, card, m, a) && r.source_of(a) != Some(card);
    table.set(T::ModifierSummonWatchDreadnaught, summoning_if(is_not_own, give_target));
    // Cheaper for every minion either player has played from a hand, before it was made or since.
    let is_other =
        |r: &R, card: Ix, _: &M, a: Act| r.action(a).ty == A::PlayCardFromHandAction && r.target_is(a, Kind::Unit) && r.target_of(a) != Some(card);
    let cheaper = after(Phase::Action, is_other, |r, card, m, _| r.give(card, &m.gives)).activated(|r, card, m| {
        for _ in 0..r.state.minions_played.iter().filter(|played| played.card != card).count() {
            r.give(card, &m.gives);
        }
    });
    table.set(T::ModifierAnySummonWatchFromActionBarApplyModifiersToSelf, cheaper);
    let is_gambit = |r: &R, card: Ix, m: &M, a: Act| from_hand(r, card, m, a) && has_opening_gambit(r, r.hit(a));
    table.set(T::ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf, summoning_if(is_gambit, t(buff_self)));
    let flock = Behaviour::new().active_in(Works::Everywhere).lasting(true).action(|r, card, m, a| {
        let is_mine = r.action(a).ty == A::PlayCardFromHandAction && r.is_mine(a, card) && r.target_is(a, Kind::Unit);
        let source = r.modifier(card, m.index).source_card;
        if is_mine && r.target_of(a) != source && flies(r.card(r.hit(a))) {
            let mut flyers = r.state.player(r.player_of(card)).deck.clone();
            flyers.retain(|&held| r.is_unit(held) && flies(r.card(held)));
            for target in pick_some(r, flyers, 1) {
                r.submit(act(A::DrawCardAction).by(r.owner(card)).on(target).at_once());
            }
        }
    });
    table.set(T::PlayerModifierSummonWatchIfFlyingDrawFlyingMinion, flock);
    // Project Omega: for every one summoned, before it was made or since.
    let omega = summoning_if(of_race, t(buff_self)).activated(|r, card, m| {
        for _ in of_its_tribe(r, card, m, &r.state.units_summoned) {
            buff_self(r, card, m);
        }
    });
    let everywhere = Works::In(&[Location::Hand, Location::Deck, Location::Board]);
    table.set(T::ModifierSummonWatchAnywhereByRaceBuffSelf, omega.active_in(everywhere));
    // Echo Deliverant: beside the one summoned. A copy isn't copied again.
    let is_original = |r: &R, card: Ix, m: &M, a: Act| of_race(r, card, m, a) && r.action(a).trigger != Some(T::ModifierSummonWatchByRaceSummonCopy);
    let echo = summoning_if(is_original, |r, card, _, a| {
        let unit = r.hit(a);
        for to in pick_some(r, free_tiles_around(r, r.at(unit)), 1) {
            let clone = clone_unit(r, unit, r.player_of(card));
            r.submit(act(A::CloneEntityAction).by(r.owner(card)).from(unit).to(to).on(clone));
        }
    });
    table.set(T::ModifierSummonWatchByRaceSummonCopy, echo);
    let from_hand_of_race = |r: &R, card: Ix, m: &M, a: Act| from_hand(r, card, m, a) && of_race(r, card, m, a);
    let all_draw = summoning_if(from_hand_of_race, |r, card, _, _| both_draw(r, card));
    table.set(T::ModifierSummonWatchFromActionBarByRaceBothPlayersDraw, all_draw);
    let is_mech = |r: &R, _: Ix, _: &M, a: Act| belongs_to(r.ctx, r.card(r.hit(a)), MECH);
    let silver = summoning_if(is_mech, |r, card, _, _| share_keywords(r, card, MECH)).activated(|r, card, _| share_keywords(r, card, MECH));
    table.set(T::ModifierSummonWatchMechsShareKeywords, silver);
    // Ironcliffe Monument
    let monument = summoning_if(nearby, |r, card, m, a| take_place_of(r, card, m, r.hit(a)));
    table.set(T::ModifierSummonWatchNearbyTransform, monument);
    let both = summoning_if(nearby, |r, card, m, a| {
        r.give(card, &m.gives);
        r.give(r.hit(a), &m.gives);
    });
    table.set(T::ModifierSummonWatchNearbyApplyModifiersToBoth, both);
}

fn spells(table: &mut Table) {
    // Some of Duelyst II's wait for the opponent's.
    let is_awaited = |r: &R, card: Ix, m: &M, a: Act| is_casting(r, r.action(a)) && r.is_mine(a, card) != m.affects.contains(&Who::Opponent);
    table.set(T::ModifierSpellWatchApplyModifiers, after(Phase::Before, is_awaited, t(buff_self)));
    // Catalyst Quillbeast: every minion, itself included, before the spell lands.
    let quillbeast = casting_spell(|r, card, m, _| {
        for unit in all_units(r) {
            if !r.is_general(unit) {
                r.damage(card, unit, m.amt());
            }
        }
    });
    table.set(T::ModifierSpellWatchDamageAllMinions, quillbeast);
    table.set(T::ModifierSpellWatchBloodLeech, casting_spell(t(hurt_and_heal)));
    let by_race = casting_spell(|r, card, m, _| {
        r.give(card, &m.gives);
        for unit in units_on_board(r) {
            if unit != card && r.is_friend(unit, card) && belongs_to(r.ctx, r.card(unit), m.race.expect("a tribe")) {
                r.give(unit, &m.gives);
            }
        }
    });
    table.set(T::ModifierSpellWatchBuffAlliesByRace, by_race);
    table.set(T::ModifierSpellWatchSpawnEntity, casting_spell(t(summon_next)));
    table.set(T::ModifierSpellWatchPutCardInHand, casting_spell(t(put_summon_in_hand)));
    table.set(T::ModifierEnemySpellWatchBuffSelf, enemy_casting_spell(t(buff_self)));
    table.set(T::ModifierEnemySpellWatchPutCardInHand, enemy_casting_spell(t(put_summon_in_hand)));
    let copy = enemy_casting_spell(|r, card, _, a| r.put_in_hand(card, r.card(r.hit(a)).id));
    table.set(T::ModifierEnemySpellWatchCopySpell, copy);
    let is_damaging = |r: &R, card: Ix, _: &M, a: Act| is_casting(r, r.action(a)) && r.is_mine(a, card) && r.action(a).damaging;
    table.set(T::ModifierSpellDamageWatchPutCardInHand, after(Phase::Action, is_damaging, t(put_summon_in_hand)));
    let is_on_minion = |r: &R, card: Ix, _: &M, a: Act| {
        let action = r.action(a);
        let Some(unit) = action.aimed_at.filter(|_| action.parent.is_none() && r.is_mine(a, card)) else { return false };
        let root = first_played(&r.state, r.hit(a));
        r.card(root).kind == Kind::Spell && r.is_friend(unit, card) && !r.is_general(unit)
    };
    table.set(T::ModifierSpellWatchScientist, after(Phase::Action, is_on_minion, t(draw_for_me)));
    table.set(T::ModifierSpellWatchDrawCard, casting_spell(t(draw_for_me)));
}

fn blood_surges(table: &mut Table) {
    let mut surge = |ty: T, run: fn(&mut R, Ix, &M)| table.set(ty, blood_surge(t(run)));
    surge(T::ModifierSynergizeHealMyGeneral, heal_my_general);
    surge(T::ModifierSynergizeDamageEnemyGeneral, damage_enemy_general);
    surge(T::ModifierSynergizeDamageEnemy, lash_out);
    surge(T::ModifierSynergizeApplyModifiersToGeneral, |r, card, m| {
        for general in affected(r, card, m) {
            r.give(general, &m.gives);
        }
    });
    surge(T::ModifierSynergizeApplyModifiers, |r, card, m| {
        for unit in my_minions_near_or_coming(r, card, m) {
            r.give(unit, &m.gives);
        }
    });
    surge(T::ModifierSynergizeApplyModifiersToWraithlings, |r, card, m| {
        for unit in my_minions_near_or_coming(r, card, m) {
            if m.cards.contains(&r.card(unit).id) {
                r.give(unit, &m.gives);
            }
        }
    });
    surge(T::ModifierSynergizeTeleportRandomEnemy, |r, card, _| {
        let here = r.at(card);
        let units = r.ctx.all_tiles().filter(|&tile| tile != here).filter_map(|tile| unit_still_at(r, tile));
        let enemies: Vec<Ix> = units.filter(|&unit| !r.is_friend(unit, card)).collect();
        if !enemies.is_empty() {
            let enemy = r.pick(&enemies);
            r.submit(Request { behind: Some(r.my_general(card)), ..act(A::TeleportBehindUnitAction).from(enemy) });
        }
    });
    surge(T::ModifierSynergizeSpawnVanarToken, |r, card, m| {
        let summon = r.pick(&m.summon_one_of); // picked before the tile
        summon_one_beside(r, card, summon);
    });
    surge(T::ModifierSynergizeBuffSelf, buff_self);
    surge(T::ModifierSynergizePutCardInHand, put_summon_in_hand);
    surge(T::ModifierSynergizeSummonMinionNearby, |r, card, m| summon_around(r, card, card, m));
    surge(T::ModifierSynergizeSummonMinionNearGeneral, |r, card, m| summon_around(r, card, r.my_general(card), m));
    surge(T::ModifierSynergizeDamageClosestEnemy, |r, card, m| {
        let here = r.at(card);
        let distance = |r: &R, unit: Ix| (here.x - r.at(unit).x).abs() + (here.y - r.at(unit).y).abs();
        let mut enemies = enemy_units(r, card);
        enemies.retain(|&unit| is_active(r.card(unit)));
        let nearest = enemies.iter().map(|&unit| distance(r, unit)).min();
        enemies.retain(|&unit| Some(distance(r, unit)) == nearest);
        for unit in pick_some(r, enemies, 1) {
            r.damage(card, unit, m.amt());
        }
    });
    // Hydrogarm
    surge(T::ModifierSynergizeRazorArchitect, |r, card, _| {
        let mut units = enemy_units(r, card);
        units.retain(|&unit| r.at(unit).y == r.at(card).y && !r.is_general(unit));
        for unit in units {
            r.damage(card, unit, 1);
            r.give(unit, &[Arc::new(ModifierSpec::new(T::ModifierStunnedVanar))]);
        }
    });
    surge(T::ModifierSynergizeDrawBloodboundSpell, |r, card, _| {
        if let Some(spell) = spell_of(r.ctx, r.card(r.my_general(card))) {
            r.put_in_hand(card, spell);
        }
    });
}

/// Drawing and replacing.
fn draws(table: &mut Table) {
    let held = Works::In(&[Location::Hand, Location::Deck]); // by the time a card has been replaced, it is back in the deck
    let is_self = |r: &R, card: Ix, a: Act| r.action(a).replaced == Some(card);
    let buff = replacing(move |r, card, m, a| {
        if is_self(r, card, a) {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierBuffSelfOnReplace, buff.active_in(held));
    table.set(T::ModifierAnyDrawCardWatchBuffSelf, anyone_drawing(t(buff_self)));
    table.set(T::ModifierOpponentDrawCardWatchGainKeyword, opponent_drawing(t(gain_ability)).shares_list(true)); // Fate Watcher
    table.set(T::ModifierOpponentDrawCardWatchBuffSelf, opponent_drawing(t(buff_self)));
    table.set(T::ModifierOpponentDrawCardWatchDamageEnemyGeneral, opponent_drawing(t(damage_enemy_general)));
    table.set(T::ModifierReplaceWatchBuffSelf, replacing(t(buff_self)));
    let kron = replacing(|r, card, m, _| {
        let prisoner = r.pick(&m.summon_one_of);
        summon_one_beside(r, card, prisoner);
    });
    table.set(T::ModifierInquisitorKron, kron);
    table.set(T::ModifierReplaceWatchDamageEnemy, replacing(t(lash_out)));
    let is_spell = |r: &R, card: Ix, _: &M, a: Act| r.action(a).ty == A::DrawCardAction && r.is_mine(a, card) && r.target_is(a, Kind::Spell);
    let copy = after(Phase::Action, is_spell, |r, card, _, a| {
        let copy = clone_card(r, r.hit(a), r.player_of(card));
        r.submit(act(A::PutCardInHandAction).by(r.owner(card)).on(copy));
    });
    table.set(T::ModifierDrawCardWatchCopySpell, copy);
    let summon = replacing(move |r, card, m, a| {
        if is_self(r, card, a) {
            let general = r.my_general(card);
            for to in pick_some(r, free_tiles_around(r, r.at(general)), 1) {
                r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(to).on(card));
                r.damage(card, general, m.amt());
            }
        }
    });
    table.set(T::ModifierSummonSelfOnReplace, summon.active_in(held));
}

fn deaths(table: &mut Table) {
    table.set(T::ModifierDeathWatchDamageEnemyGeneral, unit_dying(t(hurt_and_heal)));
    table.set(T::ModifierDeathWatchSpawnEntity, unit_dying(t(summon_next)));
    // Glub
    let glub = unit_dying(|r, card, m, a| {
        if Some(r.card(r.hit(a)).id) == m.card {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierSprigginDiesBuffSelf, glub);
    let pet = my_unit_dying(|r, card, m, a| {
        let dead = r.card(r.hit(a));
        if belongs_to(r.ctx, dead, m.race.expect("a tribe")) || m.cards.contains(&dead.id) {
            draw_for_me(r, card, m);
        }
    });
    table.set(T::ModifierFriendlyDeathWatchForBattlePetDrawCard, pet);
    let watch = my_unit_dying(t(draw_for_me)).active_in(Works::Everywhere).lasting(true);
    table.set(T::PlayerModifierMyDeathwatchDrawCard, watch);
    // Once for everything a single action brings about.
    let refill = unit_dying(|r, card, m, a| {
        let root = r.action(a).root.unwrap_or(r.action(a).index);
        if !list_mut(r, m).iter().any(|done| matches!(done, Listed::Number(n) if *n == root)) {
            r.submit(act(A::DrawToXCardsAction).by(r.owner(card)).amount(m.amt()));
            list_mut(r, m).push(Listed::Number(root));
        }
    });
    table.set(T::ModifierDeathWatchDrawToXCards, refill.shares_list(true));
    // Stygian Observer
    let observer = unit_dying(|r, card, m, _| {
        for held in r.state.hand_of(r.player_of(card)) {
            if r.is_unit(held) {
                r.give(held, &m.gives);
            }
        }
    });
    table.set(T::ModifierDeathWatchBuffMinionsInHand, observer);
    // Capricious Marauder
    let marauder = unit_dying(|r, card, _, a| {
        if r.is_friend(r.hit(a), card) {
            r.submit(act(A::SwapUnitAllegianceAction).on(card));
        }
    });
    table.set(T::ModifierDeathWatchFriendlyMinionSwapAllegiance, marauder);
    table.set(T::ModifierDeathWatchSpawnRandomDemon, unit_dying(t(summon_next))); // Gate to the Undervault
}

fn heals(table: &mut Table) {
    table.set(T::ModifierHealWatchBuffGeneral, healing(|r, card, m, _| r.give(r.my_general(card), &m.gives)));
    table.set(T::ModifierHealWatchBuffSelf, healing(t(buff_self)));
    table.set(T::ModifierHealWatchDamageRandomEnemy, healing(t(lash_out)));
    let burn = healing(|r, card, m, _| {
        for unit in enemies_around(r, card) {
            r.damage(card, unit, m.amt());
        }
    });
    table.set(T::ModifierHealWatchDamageNearbyEnemies, burn);
    table.set(T::ModifierHealWatchPutCardInHand, healing(t(put_summon_in_hand)));
    let is_mine = |r: &R, card: Ix, _: &M, a: Act| r.action(a).ty == A::HealAction && r.is_mine(a, card) && r.action(a).healed > 0;
    let excelsious = after(Phase::AfterCleanup, is_mine, t(buff_self)).activated(|r, card, m| {
        for _ in 0..r.state.heals[r.player_of(card) as usize] {
            buff_self(r, card, m);
        }
    });
    let everywhere = Works::In(&[Location::Hand, Location::Deck, Location::Board]);
    table.set(T::ModifierMyHealWatchAnywhereBuffSelf, excelsious.active_in(everywhere));
}
