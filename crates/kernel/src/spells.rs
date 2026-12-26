//! What a spell does: which tiles it reaches, and what each of its effects does there. As `spells.ts`.

use crate::behaviour::{self, Keyword};
use crate::board::*;
use crate::coreshatter::grow;
use crate::intensify::times_cast;
use crate::lifecycle::*;
use crate::modifiers::hatch;
use crate::names::{ActionType as A, ModifierType as T};
use crate::pets::call_pet;
use crate::queries::*;
use crate::resolver::{R, Request, act};
use crate::rules::{D2_EGG, EGG};
use crate::sharing::keywords_of;
use crate::spawning::*;
use crate::types::*;
use crate::what::{as_tired_as, buff_self, d2_egg_of, egg_of, is_dying_wish, list_for_copies};
use std::sync::Arc;

const BATTLE_PET: u32 = 7; // the race

fn affected_tiles(r: &mut R, player: Player, casting: Casting, tile: Position) -> Vec<Position> {
    let ctx = r.ctx;
    let area = match casting.area {
        None => {
            let Targets::Unit(filter, _) = casting.targets else { return vec![tile] };
            // The original checks a target's Attack and whether it is a Battle Pet only when the spell is played,
            // so a unit buffed on the way, as by Kindling, is still affected.
            let still_asked = UnitFilter { max_atk: None, not_battle_pet: false, ..filter.clone() };
            let fits = unit_still_at(r, tile).is_some_and(|unit| matches(ctx, r.card(unit), &still_asked, player));
            return if fits { vec![tile] } else { Vec::new() };
        }
        Some(Area::Units(area)) => return tiles_of_units(r, player, area, tile),
        Some(Area::Named(area)) => area,
    };
    let foe = opponent_of(player);
    let mine = r.state.general(player).at;
    let theirs = r.state.general(foe).at;
    let on_board = |tiles: Vec<Position>| -> Vec<Position> { tiles.into_iter().filter(|&t| ctx.on_board(t)).collect() };
    let ahead = if player == 0 { 1 } else { -1 };
    match *area {
        NamedArea::Nowhere => Vec::new(),
        NamedArea::Square => square_from(ctx, tile).unwrap_or_default(),
        NamedArea::Middle => block_around(ctx, tile).unwrap_or_default(),
        NamedArea::BothGenerals => vec![theirs, mine],
        NamedArea::OwnGeneral => vec![mine],
        NamedArea::EnemyGeneral => vec![theirs],
        NamedArea::InFrontOfGeneral => on_board(vec![at(mine.x + ahead, mine.y)]),
        NamedArea::InFrontOfEnemies | NamedArea::BehindEnemies => {
            let step = if matches!(area, NamedArea::BehindEnemies) { ahead } else { -ahead };
            let enemies = units_on_board(r).into_iter().filter(|&unit| r.owner(unit) != Some(player));
            let tiles = on_board(enemies.map(|unit| at(r.at(unit).x + step, r.at(unit).y)).collect());
            tiles.into_iter().filter(|&t| !is_blocked(r, t)).collect()
        }
        NamedArea::Edges => {
            let (right, top) = (ctx.rules.board.columns - 1, ctx.rules.board.rows - 1);
            let rows = (0..=right).flat_map(|x| [at(x, 0), at(x, top)]);
            rows.chain((1..top).flat_map(|y| [at(0, y), at(right, y)])).collect()
        }
        NamedArea::BesideGeneral => on_board(vec![at(mine.x + 1, mine.y), at(mine.x - 1, mine.y)]),
        // Where they are now, if they are still here.
        NamedArea::SummonedLately => {
            if r.state.turn < 2 {
                return Vec::new();
            }
            let lately = r.state.summoned_last_turn.iter().chain(&r.state.summoned_this_turn).map(|&unit| r.card(unit));
            lately.filter(|unit| !unit.general && is_active(unit)).map(|unit| unit.at).collect()
        }
        NamedArea::Column => (0..ctx.rules.board.rows).map(|y| at(tile.x, y)).collect(),
        NamedArea::MiddleColumn => (0..ctx.rules.board.rows).map(|y| at(ctx.rules.board.columns / 2, y)).collect(),
        NamedArea::GeneralAndNeighbours => {
            let is_mine = |t: Position| unit_still_at(r, t).is_some_and(|unit| r.owner(unit) == Some(player));
            [mine].into_iter().chain(ctx.all_tiles().filter(|&t| is_adjacent(t, mine) && is_mine(t))).collect()
        }
        NamedArea::GeneralsDiagonals => on_board([(-1, 1), (-1, -1), (1, 1), (1, -1)].map(|(dx, dy)| at(mine.x + dx, mine.y + dy)).to_vec()),
        NamedArea::Row => ctx.all_tiles().filter(|t| t.y == tile.y).collect(),
        NamedArea::ThreeInColumn => ctx.all_tiles().filter(|t| t.x == tile.x && (t.y - tile.y).abs() <= 1).collect(),
        NamedArea::EnemiesInGeneralsColumn => {
            let is_theirs = |t: Position| unit_still_at(r, t).is_some_and(|unit| r.owner(unit) == Some(foe));
            ctx.all_tiles().filter(|&t| t.x == theirs.x && is_theirs(t)).collect()
        }
        NamedArea::Plus(which) => {
            let other = if which == WhichGeneral::OwnGeneral { mine } else { theirs };
            if other == tile { vec![other] } else { vec![tile, other] }
        }
        NamedArea::NextToTiles(id) => {
            let tiles: Vec<_> = r.state.board.iter().map(|&card| r.card(card)).filter(|c| c.kind == Kind::Tile && c.id == id).map(|c| c.at).collect();
            ctx.all_tiles().filter(|&t| tiles.iter().any(|&tile| is_adjacent(t, tile))).collect()
        }
        NamedArea::OwnTiles(id) => own_tiles(r, player, id).into_iter().map(|t| r.at(t)).collect(),
        NamedArea::RandomEnemies(count) => {
            let mut enemies = units_on_board(r);
            enemies.retain(|&unit| r.owner(unit) != Some(player) && !r.is_general(unit));
            pick_some(r, enemies, count).into_iter().map(|unit| r.at(unit)).collect()
        }
        NamedArea::RandomOnTheirSide(count) => {
            let tiles = free_tiles(r).into_iter().filter(|&t| is_on_half(ctx, t, foe)).collect();
            pick_some(r, tiles, count)
        }
        NamedArea::RandomAnywhere(count) => {
            let tiles = free_tiles(r);
            pick_some(r, tiles, count)
        }
        NamedArea::RandomNearEnemyGeneral(count) => pick_some(r, free_tiles_around(r, theirs), count),
        NamedArea::RandomNearGeneral(count) => pick_some(r, free_tiles_around(r, mine), count),
    }
}

fn tiles_of_units(r: &R, player: Player, area: &UnitsArea, tile: Position) -> Vec<Position> {
    let ctx = r.ctx;
    let mine = r.state.general(player).at;
    let within: Vec<Position> = if area.square {
        square_from(ctx, tile).unwrap_or_default()
    } else if area.block {
        block_around(ctx, tile).unwrap_or_default()
    } else if area.column {
        ctx.all_tiles().filter(|t| t.x == tile.x).collect()
    } else if area.around_general {
        ctx.all_tiles().filter(|&t| is_adjacent(t, mine)).collect()
    } else {
        ctx.all_tiles().collect()
    };
    let generals = [0, 1].map(|p| r.state.general(p).at); // even those that can't be found
    let all = units_on_board(r);
    let has_company = |unit: Ix| all.iter().any(|&other| r.is_friend(other, unit) && is_adjacent(r.at(other), r.at(unit)) && !is_doomed(r, other));
    let is_there = |unit: Ix| {
        let place = r.at(unit);
        matches(ctx, r.card(unit), &area.units, player)
            && within.contains(&place)
            && area.half.is_none_or(|half| is_on_half(ctx, place, if half == Half::Mine { player } else { opponent_of(player) }))
            && (!area.away_from_generals || !generals.iter().any(|&general| is_adjacent(general, place)))
            && (!area.alone || !has_company(unit))
    };
    let places: Vec<Position> = all.iter().filter(|&&unit| is_there(unit)).map(|&unit| r.at(unit)).collect();
    if area.block {
        within.into_iter().filter(|t| places.contains(t)).collect()
    } else if area.by_tile {
        ctx.all_tiles().filter(|t| places.contains(t)).collect()
    } else {
        places
    }
}

const fn happens_once(does: &Does) -> bool {
    use Does::*;
    matches!(
        does,
        Draw { .. }
            | DamageGenerals { .. }
            | SwapDeckCards {}
            | RandomFromPool { .. }
            | NewHand { .. }
            | SummonBesideEach { .. }
            | ReviveDyingWishes {}
            | CallAllPets {}
            | ApplyToHand { .. }
            | ReplaceMinionsHeld { .. }
            | DrawUntilFull {}
            | DrawPerMinion {}
            | DrawKind { .. }
            | GiveOpponent { .. }
            | RandomCard { .. }
            | ApplyToAllOf { .. }
            | ReviveRecent { .. }
            | GrowAll { .. }
            | StealArtifact {}
            | IntensifyHealth { .. }
            | IntensifySummon { .. }
            | IntensifyCreep { .. }
            | IntensifyLure {}
            | CopyLastSpell { .. }
            | SummonEach { .. }
            | DrawIfTiles { .. }
            | StealDeck {}
            | KillInGeneralsRow {}
            | DispelAroundGeneral {}
            | GrowNow {}
            | EggsBehindAllies {}
            | CopyEnemyHand {}
            | AlliesDamageNearby { .. }
            | EquipOpponent { .. }
            | RotateAround { .. }
            | PushEnemies {}
            | EndTurn {}
            | Bargain { .. }
            | SummonAboveAndBelow { .. }
            | DestroyFirstInHand {}
            | StealMinion { .. }
            | ReviveWith { .. }
            | ApplyToOwnGeneral { once: true, .. }
    )
}

fn is_for(r: &R, when: &When, unit: Option<Ix>, player: Player) -> bool {
    let Some(unit) = unit.map(|unit| r.card(unit)) else { return false };
    when.side.is_none_or(|side| (unit.owner == Some(player)) == (side == Side::Ally))
        && (!when.minion || !unit.general)
        && (!when.general || unit.general)
        && when.race.is_none_or(|race| belongs_to(r.ctx, unit, race))
        && when.not_race.is_none_or(|race| !belongs_to(r.ctx, unit, race))
        && when.carrying.is_none_or(|ty| carries(unit, ty))
        && (!when.zeal || unit.modifiers.iter().any(|m| m.ty.as_str().starts_with("ModifierBanding"))) // every kind of ModifierBanding
}

pub fn cast(r: &mut R, action: Act, spell: Ix) {
    let definition = r.ctx.definition(r.card(spell).id);
    let follow_up = r.action(action).cast.clone();
    let casting = match (&follow_up, &definition.targets) {
        (Some(follow_up), _) => follow_up.casting(),
        (None, Some(targets)) => Casting { targets, area: definition.area.as_ref(), effects: &definition.effects },
        _ => return,
    };
    if r.card(spell).follow_up_of.is_none() && r.owner(spell).is_some() {
        r.state.spells_cast.push(spell);
    }
    let (player, to) = (r.action(action).player, r.action(action).to.expect("a tile"));
    let picks_unit = match casting.targets {
        Targets::Occupied => true,
        Targets::Unit(filter, _) => filter.side != Side::Enemy,
        _ => false,
    };
    if picks_unit && let Some(aimed_at) = unit_still_at(r, to) {
        r.action_mut(action).aimed_at = Some(aimed_at);
    }
    // Once per tile, as in the original, even where two units share one.
    let mut tiles: Vec<Position> = Vec::new();
    for tile in affected_tiles(r, player, casting, to) {
        if !tiles.contains(&tile) {
            tiles.push(tile);
        }
    }
    for tile in tiles {
        for effect in casting.effects.iter().filter(|effect| !happens_once(&effect.does)) {
            apply_effect(r, action, effect, tile);
        }
    }
    for effect in casting.effects.iter().filter(|effect| happens_once(&effect.does)) {
        apply_effect(r, action, effect, to);
    }
}

/// One unit takes another's place, for the same player. The first doesn't die.
fn become_card(r: &mut R, player: Player, unit: Ix, card: u32, with: Vec<Spec>) {
    r.submit(act(A::RemoveAction).by(player).on(unit));
    r.submit(act(A::PlayCardAsTransformAction).by(r.owner(unit)).to(r.at(unit)).summon(card).with(with));
}
fn draw_until_full(r: &mut R, player: Player) {
    for _ in 0..r.state.player(player).hand.iter().filter(|slot| slot.is_none()).count() {
        r.draw(player);
    }
}
fn find_cards(r: &mut R, player: Player, from: &[PoolFilter], count: i32, with: &[Spec]) {
    for _ in 0..count {
        let id = pick_from_pool(r, from, None);
        r.submit(act(A::PutCardInHandAction).by(player).summon(id).with(all_gained(with)));
    }
}
fn own_tiles(r: &R, player: Player, id: u32) -> Vec<Ix> {
    r.state.board_cards().filter(|(_, c)| c.kind == Kind::Tile && c.id == id && c.owner == Some(player)).map(|(ix, _)| ix).collect()
}
/// Units next to one, in the order of the tiles. Some of the original's spells count those that can't be targeted.
fn neighbours(r: &R, unit: Ix, find: fn(&R, Position) -> Option<Ix>) -> Vec<Ix> {
    let here = r.at(unit);
    r.ctx.all_tiles().filter(|&t| is_adjacent(t, here)).filter_map(|t| find(r, t)).collect()
}
fn minions_of(r: &R, player: Player, units: Vec<Ix>) -> Vec<Ix> {
    units.into_iter().filter(|&unit| r.owner(unit) == Some(player) && !r.is_general(unit)).collect()
}
fn enemy_minions(r: &R, player: Player) -> Vec<Ix> {
    units_on_board(r).into_iter().filter(|&unit| r.owner(unit) != Some(player) && !r.is_general(unit)).collect()
}
fn free_tiles(r: &R) -> Vec<Position> {
    r.ctx.all_tiles().filter(|&tile| !is_blocked(r, tile)).collect()
}
fn give_buffs(r: &mut R, unit: Ix, buffs: Buffs) {
    apply(r, unit, ModifierSpec::buff(buffs));
}
fn forged() -> Spec {
    Arc::new(ModifierSpec::new(T::ModifierForgedArtifactDescription))
}
fn is_stuck(r: &R, held: Ix) -> bool {
    has(r.card(held), T::ModifierCannotBeRemovedFromHand)
}

/// Brings back some of the dead. Tiles are picked first, then which minion goes on each.
fn revive(r: &mut R, player: Player, mut dead: Vec<Ix>, tiles: Vec<Position>, count: usize) {
    for to in pick_some(r, tiles, count) {
        let minion = dead.remove(r.random_int(dead.len()));
        r.submit(act(A::PlayCardSilentlyAction).by(player).to(to).summon(r.card(minion).id));
    }
}
/// What died on the board this turn or in the turn before it, and is still gone.
fn recently_fallen(r: &R, fallen: &[Vec<Ix>]) -> Vec<Ix> {
    let turn = r.state.turn as usize;
    let turns = [Some(turn), turn.checked_sub(1)].into_iter().flatten().filter_map(|turn| fallen.get(turn));
    turns.flatten().copied().filter(|&minion| r.card(minion).played && r.card(minion).removed && !is_token(r.ctx, r.card(minion))).collect()
}
/// Your minions that died this turn or in the opponent's turn before it and are still gone, in the order
/// they died, each straight after what killed it. A minion is there once for every Dying Wish it was made with.
fn dying_wishes_lost(r: &R, player: Player) -> Vec<Ix> {
    let mine = recently_fallen(r, &r.state.fallen_by_cause).into_iter().filter(|&minion| r.owner(minion) == Some(player));
    let wishes = |minion: Ix| r.ctx.unit(r.card(minion).id).abilities.iter().filter(|spec| is_dying_wish(spec)).count();
    mine.flat_map(|minion| std::iter::repeat_n(minion, wishes(minion))).collect()
}

fn apply_effect(r: &mut R, action: Act, effect: &Effect, tile: Position) {
    let ctx = r.ctx;
    let player = r.action(action).player;
    let foe = opponent_of(player);
    let target = unit_still_at(r, tile);
    if effect.when.as_ref().is_some_and(|when| !is_for(r, when, target, player)) {
        return;
    }
    // A general is here, but can't be found. Some spells still send their damage or healing, at nobody.
    let is_missed = |r: &R| target.is_none() && [0, 1].into_iter().any(|p| is_hidden(r.state.general(p)) && r.state.general(p).at == tile);
    let spell = r.hit(action);
    // For the second choice of a unit: where that unit is.
    let source_unit = |r: &R| unit_still_at(r, r.at(r.source_of(action).expect("a source")));
    let general = |r: &R| r.state.general_of(player);
    let enemy_general = |r: &R| r.state.general_of(foe);
    let hurt = |target: Option<Ix>, amount: i32| act(A::DamageAction).by(player).on(target).amount(amount);
    let heal = |target: Option<Ix>, amount: i32| act(A::HealAction).by(player).on(target).amount(amount);
    let kill = |unit: Ix| act(A::KillAction).by(player).on(unit);
    let silently = || act(A::PlayCardSilentlyAction).by(player);
    /// The unit on this tile. Without one, the effect does nothing.
    macro_rules! unit {
        () => {{
            let Some(unit) = target else { return };
            unit
        }};
    }
    match &effect.does {
        &Does::Damage { amount } => {
            if target.is_some() || is_missed(r) {
                r.submit(hurt(target, amount));
            }
        }
        &Does::DamageMoreIfHealed { amount, healed } => {
            let amount = if r.state.healed_this_turn { healed } else { amount };
            r.submit(hurt(Some(unit!()), amount));
        }
        &Does::DamageMoreWithEgg { amount, with_egg } => {
            let has_egg = units_on_board(r).into_iter().any(|unit| r.owner(unit) == Some(player) && r.card(unit).id == EGG);
            r.submit(hurt(Some(unit!()), if has_egg { with_egg } else { amount }));
        }
        &Does::HealOrDamage { amount } => {
            let unit = unit!();
            let request = if r.owner(unit) == Some(player) { heal(target, amount) } else { hurt(target, amount).from(spell) };
            r.submit(request);
        }
        &Does::DamageAndSplash { amount, splash } => {
            let unit = unit!();
            let friends: Vec<Ix> = neighbours(r, unit, unit_still_at).into_iter().filter(|&other| r.is_friend(other, unit)).collect();
            r.submit(hurt(target, amount));
            for friend in friends {
                r.submit(hurt(Some(friend), splash).from(spell));
            }
        }
        &Does::Detonate { amount } => {
            let unit = unit!();
            let enemies: Vec<Ix> = neighbours(r, unit, unit_still_at).into_iter().filter(|&other| !r.is_friend(other, unit)).collect();
            r.submit(kill(unit));
            for enemy in enemies {
                r.submit(hurt(Some(enemy), amount).by(r.owner(unit)).from(spell));
            }
        }
        Does::Betray {} => {
            let general = enemy_general(r);
            for unit in neighbours(r, general, any_unit_still_at) {
                if r.is_friend(unit, general) && r.stats(unit).atk > 0 {
                    r.submit(act(A::ForcedAttackAction).by(player).from(unit).on(general));
                }
            }
        }
        Does::AttackItself {} => {
            let unit = unit!();
            if r.stats(unit).atk > 0 {
                r.submit(act(A::ForcedAttackAction).by(player).from(unit).on(unit));
            }
        }
        Does::DrawPerMinionNearGeneral {} => {
            for _ in minions_of(r, player, neighbours(r, general(r), any_unit_still_at)) {
                r.draw(player);
            }
        }
        Does::Forge { relics, plain } => {
            let unit = unit!();
            let atk = r.stats(unit).atk;
            let relic = relics.get(&ctx.faction_of(r.card(unit)));
            r.submit(kill(unit));
            let artifact = create_card(r, relic.map_or(*plain, |relic| relic.card), player, vec![forged()]);
            let mut gives = Vec::new();
            if let Some(relic) = relic {
                let mut ability = ModifierSpec::clone(&relic.ability);
                match relic.strength {
                    Strength::Amount => ability.amount = Some(atk),
                    Strength::Count => ability.count = Some(atk),
                    Strength::Buff => ability.gives = vec![Arc::new(ModifierSpec::buff(Buffs::without_zeros(atk, atk)))],
                }
                gives.push(Arc::new(ability));
            }
            gives.push(Arc::new(ModifierSpec::buff(Buffs::without_zeros(atk, 0))));
            r.card_mut(artifact).gives = Some(gives);
            r.submit(silently().from(spell).to(tile).on(artifact));
        }
        &Does::Bamboozle { card } => {
            let unit = unit!();
            if r.card(unit).id != card {
                return become_card(r, player, unit, card, Vec::new());
            }
            r.submit(kill(unit));
            draw_until_full(r, player);
        }
        Does::SwapWithGeneral {} => r.submit(act(A::SwapUnitsAction).by(player).from(general(r)).on(unit!())),
        Does::CopyToHand { with: more } => {
            let unit = unit!();
            let mut with = identity_of(r, unit);
            with.extend(more.iter().cloned());
            r.submit(act(A::PutCardInHandAction).by(player).summon(r.card(unit).id).with(with));
        }
        Does::HealthBecomesAttack {} => {
            let unit = unit!();
            let buff = ModifierSpec::buff(Buffs::of(&[(Stat::MaxHp, r.stats(unit).atk)]));
            apply(r, unit, ModifierSpec { absolute: vec![Stat::MaxHp], removable: Some(false), heals: true, ..buff });
        }
        &Does::RemoveManaCrystals { count } => {
            let unit = unit!();
            r.submit(act(A::RemoveManaCoreAction).by(r.owner(unit)).from(spell).amount(count));
        }
        Does::AddGeneralsAttack {} => {
            let atk = r.stats(general(r)).atk;
            let unit = unit!();
            if atk > 0 {
                r.give_buff(unit, &[(Stat::Atk, atk)]);
            }
        }
        Does::DoubleBuffs {} => {
            let unit = unit!();
            let (stats, card) = (r.stats(unit), r.card(unit));
            let (atk, max_hp) = (stats.atk - base_atk_of(ctx, card), stats.max_hp - base_max_hp_of(ctx, card));
            if atk != 0 || max_hp != 0 {
                give_buffs(r, unit, Buffs::without_zeros(atk, max_hp));
            }
        }
        &Does::MergeMinions { card } => {
            let minions = minions_of(r, player, units_on_board(r));
            let atk = minions.iter().map(|&unit| r.stats(unit).atk).sum();
            let hp = minions.iter().map(|&unit| r.stats(unit).hp).sum();
            let mut with = keywords_of(r, &minions, true);
            if atk > 0 || hp > 0 {
                with.push(Arc::new(ModifierSpec::buff(Buffs::without_zeros(atk, hp))));
            }
            for minion in minions {
                r.submit(kill(minion));
            }
            if !is_blocked(r, tile) {
                r.submit(act(A::PlayCardAction).by(player).to(tile).summon(card).with(with));
            }
        }
        Does::ShareKeywordsWithGeneral {} => {
            let minions = minions_of(r, player, all_units(r));
            for keyword in keywords_of(r, &minions, false) {
                apply(r, general(r), ModifierSpec { duration_end_turn: Some(1), ..ModifierSpec::clone(&keyword) });
            }
        }
        &Does::DamageOwnGeneral { amount } => r.submit(hurt(Some(general(r)), amount)),
        &Does::Heal { amount } => {
            if target.is_some() || is_missed(r) {
                r.submit(heal(target, amount));
            }
        }
        // The original looks for your general on its tile, and if it can't be found there sends the spell's damage at nobody instead.
        &Does::HealOwnGeneral { amount } => {
            let general = general(r);
            r.submit(if is_hidden(r.card(general)) { hurt(None, amount) } else { heal(Some(general), amount) });
        }
        Does::Apply { modifiers } => {
            let unit = unit!();
            for spec in modifiers {
                // These act for whoever cast the spell that gave them.
                if matches!(spec.ty, T::ModifierShadowScar | T::ModifierInkhornGaze) {
                    apply(r, unit, ModifierSpec { summon_for: Some(player), ..ModifierSpec::clone(spec) });
                } else {
                    apply(r, unit, spec.clone());
                }
            }
        }
        Does::ApplyToOwnGeneral { modifiers, .. } => r.give(general(r), modifiers),
        &Does::RemoveAbility { ability, from } => {
            let unit = unit!();
            if r.card(unit).id == from {
                for modifier in r.those(unit, |m| m.ty == ability) {
                    remove_modifier(r, unit, modifier);
                }
            }
        }
        Does::Kill {} => r.submit(kill(unit!())),
        Does::Dispel {} => {
            for card in [any_unit_still_at(r, tile), tile_at(r, tile)].into_iter().flatten() {
                apply(r, card, ModifierSpec::new(T::ModifierSilence));
            }
        }
        Does::TakeControl {} => r.submit(act(A::SwapUnitAllegianceAction).on(unit!())),
        Does::Fight {} => {
            let source = source_unit(r);
            if source.is_some() {
                r.submit(act(A::FightAction).by(player).from(source).on(unit!()));
            }
        }
        Does::TeleportSource {} => {
            let source = source_unit(r);
            if source.is_some() {
                r.submit(act(A::TeleportAction).by(player).from(source).to(tile));
            }
        }
        Does::CloneSource {} => {
            if let Some(source) = source_unit(r).filter(|_| !is_blocked(r, tile)) {
                let clone = clone_unit(r, source, player);
                r.submit(act(A::CloneEntityAction).by(player).from(source).to(tile).on(clone));
            }
        }
        Does::SourceBecomesCopy {} => {
            let Some(source) = source_unit(r) else { return };
            let unit = unit!();
            let copy = clone_unit(r, unit, player);
            r.submit(act(A::RemoveAction).by(player).on(source));
            r.submit(act(A::CloneEntityAsTransformAction).by(player).from(unit).to(r.at(source)).on(copy));
        }
        Does::Transform { card, just_as_tired, tired_twice, turns, with, keeps_copy } => {
            let unit = unit!();
            let copy = keeps_copy.then(|| identity_of(r, unit));
            let mut all = Vec::new();
            if *just_as_tired {
                all.push(as_tired_as(r.card(unit)));
            }
            if turns.is_some_and(|turns| turns != 0) {
                let id = Some(r.card(unit).id);
                let summon_with = identity_of(r, unit);
                let back = ModifierSpec::new(T::ModifierRemoveAndReplaceEntity);
                all.push(Arc::new(ModifierSpec { summon: id, summon_with, duration_end_turn: *turns, original_card: id, ..back }));
            }
            if *tired_twice {
                all.push(as_tired_as(r.card(unit)));
            }
            all.extend(with.iter().cloned());
            become_card(r, player, unit, *card, all);
            if let Some(with) = copy {
                r.submit(act(A::PutCardInHandAction).by(r.owner(unit)).summon(r.card(unit).id).with(with));
            }
        }
        Does::Remove {} => r.submit(act(A::RemoveAction).by(player).on(unit!())),
        Does::Egg {} => {
            let unit = unit!();
            if r.card(unit).id != EGG {
                let egg = egg_of(r.card(unit).id, identity_of(r, unit));
                become_card(r, player, unit, EGG, vec![egg]);
            } else if let Some(egg) = r.find(unit, T::ModifierEgg) {
                r.trigger(&egg, |r| hatch(r, unit, &egg));
            }
        }
        Does::Consume { buff } => {
            let unit = unit!();
            r.submit(kill(unit));
            let mut summon_with = identity_of(r, unit);
            summon_with.push(buff.clone());
            let back = ModifierSpec {
                duration_end_turn: Some(1),
                at: Some(tile),
                summon: Some(r.card(unit).id),
                summon_with,
                ..ModifierSpec::new(T::PlayerModifierEndTurnRespawnEntityWithBuff)
            };
            apply(r, r.my_general(unit), back);
        }
        Does::Echo {} => {
            let unit = unit!();
            if r.is_general(unit) {
                return;
            }
            let summon_with = identity_of(r, unit);
            let back = ModifierSpec::new(T::PlayerModifierEndTurnRespawnEntityAnywhere);
            apply(r, general(r), ModifierSpec { duration_end_turn: Some(1), summon: Some(r.card(unit).id), summon_with, ..back });
            r.submit(kill(unit));
        }
        Does::Martyr {} => {
            let unit = unit!();
            let hp = r.stats(unit).hp;
            r.submit(kill(unit));
            r.submit(heal(Some(r.my_general(unit)), hp));
        }
        Does::SacrificeForAttack {} => {
            let unit = unit!();
            let atk = r.stats(unit).atk;
            r.submit(kill(unit));
            r.submit(hurt(Some(enemy_general(r)), atk));
        }
        &Does::DamagePerTile { tile: id } => {
            let elsewhere = own_tiles(r, player, id).into_iter().filter(|&t| r.at(t) != tile).count() as i32;
            r.submit(hurt(Some(unit!()), 1 + elsewhere));
        }
        &Does::BuffPerTribe { race, atk, max_hp } => {
            let unit = unit!();
            let mine = all_units(r).into_iter().filter(|&unit| r.owner(unit) == Some(player) && belongs_to(ctx, r.card(unit), race));
            let count = mine.count() as i32;
            // With nobody to count, as when it is cast on an enemy, the original still gives a buff, of nothing.
            let buffs = if count > 0 { Buffs::of(&[(Stat::Atk, count * atk), (Stat::MaxHp, count * max_hp)]) } else { Buffs::default() };
            give_buffs(r, unit, buffs);
        }
        &Does::HealPerMinion { amount } => {
            let count = minions_of(r, player, all_units(r)).len() as i32;
            if target.is_some() || is_missed(r) {
                r.submit(heal(target, count * amount));
            }
        }
        &Does::BuffPerDamage { atk, max_hp } => {
            let unit = unit!();
            let count = r.times_damaged();
            if count > 0 {
                r.give_buff(unit, &[(Stat::Atk, count * atk), (Stat::MaxHp, count * max_hp)]);
            }
        }
        &Does::StrikePerSpell { amount } => {
            let unit = unit!();
            let amount = amount * r.spells_played();
            r.submit(if r.owner(unit) == Some(player) { heal(target, amount) } else { hurt(target, amount) });
        }
        Does::SummonHands {} => summon_hands(r, player),
        Does::SpreadLikeness {} => {
            let unit = unit!();
            for place in ctx.all_tiles().filter(|&t| is_adjacent(t, tile)) {
                let Some(neighbour) = unit_still_at(r, place).filter(|&neighbour| !r.is_general(neighbour)) else { continue };
                r.submit(act(A::RemoveAction).by(player).on(neighbour));
                if !is_blocked(r, place) {
                    let copy = clone_unit(r, unit, r.player_of(neighbour));
                    let tired = as_tired_as(r.card(neighbour));
                    r.card_mut(copy).unattached.push(tired);
                    r.submit(act(A::PlayCardAsTransformAction).by(r.owner(neighbour)).to(place).on(copy));
                }
            }
        }
        Does::SummonNext { cards } => {
            let next = count_up(r, action);
            if !is_blocked(r, tile) {
                r.submit(act(A::PlayCardAction).by(player).to(tile).summon(cards[next]));
            }
        }
        &Does::GrowAll { tile: id } => {
            for creep in own_tiles(r, player, id) {
                if let Some(unit) = unit_still_at(r, r.at(creep)).filter(|&unit| r.owner(unit) == Some(player) && !r.is_general(unit)) {
                    grow(r, unit);
                }
            }
            for unit in minions_of(r, player, all_units(r)) {
                r.submit(silently().from(spell).to(r.at(unit)).summon(id));
            }
        }
        &Does::Mirages { count } => {
            let unit = unit!();
            for to in pick_some(r, free_tiles_around(r, r.at(unit)), count) {
                let mirage = clone_unit(r, unit, player);
                r.submit(act(A::CloneEntityAction).by(player).from(unit).to(to).on(mirage));
                apply(r, mirage, ModifierSpec::new(T::ModifierMirage));
            }
        }
        Does::StealArtifact {} => steal_artifact(r, player, spell),
        &Does::DrawIfInPlay { card, count } => {
            if units_on_board(r).into_iter().any(|unit| r.owner(unit) == Some(player) && r.card(unit).id == card) {
                for _ in 0..count {
                    r.draw(player);
                }
            }
        }
        Does::CallPet {} => call_pet(r, unit!(), player),
        // The original leaves out a stat that is 0.
        Does::DoubleStats {} => {
            let unit = unit!();
            let stats = r.stats(unit);
            give_buffs(r, unit, Buffs::without_zeros(stats.atk, stats.hp));
        }
        Does::Hatch {} => {
            let unit = unit!();
            if let Some(egg) = r.find(unit, T::ModifierEgg) {
                r.trigger(&egg, |r| hatch(r, unit, &egg));
            }
        }
        Does::ExtraTurn {} => r.submit(act(A::TakeAnotherTurnAction).by(player)),
        Does::Ready {} => r.submit(act(A::RefreshExhaustionAction).by(player).on(unit!())),
        Does::HealFully {} => {
            let damage = r.card(unit!()).damage;
            if damage > 0 {
                r.submit(heal(target, damage));
            }
        }
        &Does::DamageByHand { unless_none } => {
            let held = r.state.hand_of(foe).len() as i32;
            if (!unless_none || held > 0) && (target.is_some() || is_missed(r)) {
                r.submit(hurt(target, held).from(unless_none.then_some(spell)));
            }
        }
        Does::AddHealthToAttack {} => {
            let unit = unit!();
            r.give_buff(unit, &[(Stat::Atk, r.stats(unit).hp)]);
        }
        Does::SwapStats {} => {
            let unit = unit!();
            // The original leaves auras out of the attack only: its getHP takes no argument, so the `false` it passes is lost.
            let atk = stats_without_auras(ctx, r.card(unit)).atk;
            let buff = ModifierSpec::buff(Buffs::of(&[(Stat::Atk, r.stats(unit).hp), (Stat::MaxHp, atk)]));
            apply(r, unit, ModifierSpec { absolute: vec![Stat::Atk, Stat::MaxHp], heals: true, removable: Some(false), ..buff });
        }
        &Does::BuffPerArtifact { atk } => {
            let unit = unit!();
            let worn = worn_artifacts(&r.state, r.card(unit)).len() as i32;
            if worn > 0 {
                let buff = ModifierSpec::buff(Buffs::of(&[(Stat::Atk, worn * atk)]));
                apply(r, unit, ModifierSpec { duration_end_turn: Some(1), ..buff });
            }
        }
        Does::ToFrontOfGeneral {} => {
            let general = r.state.general(player);
            r.submit(act(A::TeleportAction).by(player).from(unit!()).to(in_front_of(general, general.at)));
        }
        Does::Around { side, generals, effects } => {
            let is_wanted = |unit: Ix| (r.owner(unit) == Some(player)) == (*side == Side::Ally) && (*generals || !r.is_general(unit));
            let near = ctx.all_tiles().filter(|&t| is_adjacent(t, tile));
            let near: Vec<Position> = near.filter(|&t| unit_still_at(r, t).is_some_and(is_wanted)).collect();
            for tile in near {
                for inner in effects {
                    apply_effect(r, action, inner, tile);
                }
            }
        }
        &Does::ReviveRecent { count, this_turn } => {
            let mut dead = recently_fallen(r, &r.state.fallen);
            if this_turn {
                let now = r.state.fallen.get(r.state.turn as usize);
                dead.retain(|minion| now.is_some_and(|now| now.contains(minion)));
            }
            let count = count.min(dead.len());
            revive(r, player, dead, free_tiles_around(r, r.at(general(r))), count);
        }
        Does::SwapWithSource {} => {
            let source = source_unit(r);
            if source.is_some() {
                r.submit(act(A::SwapUnitsAction).by(player).from(source).on(unit!()));
            }
        }
        &Does::TeleportRandomly { one_step } => {
            let request = act(A::RandomTeleportAction).by(player).from(unit!());
            r.submit(if one_step { request.option(Opt::OneStep) } else { request });
        }
        Does::TeleportToOtherHalf {} => {
            let unit = unit!();
            r.submit(act(A::RandomTeleportAction).by(player).from(unit).option(other_half(r, unit)));
        }
        // The wall's can't-move part is its own ability, which goes. The wall stays.
        Does::FreeWall {} => {
            let unit = unit!();
            if let Some(wall) = r.find(unit, T::ModifierWall) {
                for part in r.given_to_self(unit, wall.index) {
                    remove_modifier(r, unit, part);
                }
            }
        }
        Does::TeleportOwnGeneral {} => r.submit(act(A::TeleportAction).by(player).from(general(r)).to(tile)),
        Does::Revive {} => {
            let fallen = r.fallen_minions(player);
            if !fallen.is_empty() {
                let minion = r.pick(&fallen);
                r.submit(silently().to(tile).summon(r.card(minion).id));
            }
        }
        Does::ApplyToSource { modifiers } => {
            if let Some(source) = source_unit(r) {
                r.give(source, modifiers);
            }
        }
        Does::Summon { card, silent, with, neutral } => {
            if is_blocked(r, tile) && ctx.definition(*card).kind != Kind::Tile {
                return; // something summoned in reaction to the spell may have claimed it
            }
            let request = act(if *silent { A::PlayCardSilentlyAction } else { A::PlayCardAction }).by(player).to(tile);
            if *neutral {
                let created = create_card(r, *card, player, with.clone());
                r.card_mut(created).owner = None;
                r.submit(request.on(created));
            } else {
                r.submit(request.summon(*card).with(with.clone()));
            }
        }
        &Does::BreakInto { card } => {
            let unit = unit!();
            let atk = r.stats(unit).atk;
            r.submit(kill(unit));
            for to in pick_some(r, free_tiles_around(r, tile), atk as usize) {
                r.submit(silently().to(to).summon(card));
            }
        }
        Does::ApplyToAllOf { card, modifier } => {
            for minion in units_on_board(r) {
                let c = r.card(minion);
                if c.id == *card && c.owner == Some(player) && !carries(c, modifier.ty) {
                    apply(r, minion, modifier.clone());
                }
            }
        }
        // The original goes by what was played, not by what is there: also a unit that found no room, and twice one that was summoned twice.
        Does::BuffThisTurnsSummons { modifiers } => {
            for summoned in r.state.summoned_this_turn.clone() {
                if r.owner(summoned) == Some(player) {
                    r.give(summoned, modifiers);
                }
            }
        }
        &Does::RemoveRandomArtifact { if_crowded } => {
            let enemy = enemy_general(r);
            if !if_crowded || free_tiles_around(r, r.at(enemy)).is_empty() {
                r.submit(act(A::RemoveRandomArtifactAction).on(Some(enemy).filter(|&enemy| !is_hidden(r.card(enemy)))));
            }
        }
        Does::RemoveArtifacts {} => {
            if target.is_some() || is_missed(r) {
                r.submit(act(A::RemoveArtifactsAction).on(target));
            }
        }
        Does::ReturnToHand { with } => {
            let unit = unit!();
            r.submit(act(A::RemoveAction).by(player).on(unit));
            let mut all = identity_of(r, unit);
            all.extend(all_gained(with));
            r.submit(act(A::PutCardInHandAction).by(r.owner(unit)).summon(r.card(unit).id).with(all));
        }
        Does::SummonFromEnemyDeck {} => {
            for stolen in pick_from_deck(r, foe, Kind::Unit, 1, None) {
                r.card_mut(stolen).owner = Some(player); // for now, even if it has to stay where it is
                if !is_blocked(r, tile) {
                    r.submit(silently().to(tile).on(stolen));
                }
            }
        }
        Does::DrawUntilFull {} => draw_until_full(r, player),
        Does::DrawPerMinion {} => {
            for _ in minions_of(r, player, units_on_board(r)) {
                r.draw(player);
            }
        }
        &Does::DrawKind { kind, count, race } => {
            for card in pick_from_deck(r, player, kind, count, race) {
                r.submit(act(A::DrawCardAction).by(player).on(card));
            }
        }
        &Does::GiveOpponent { card } => r.submit(act(A::PutCardInHandAction).by(foe).summon(card)),
        &Does::Draw { who } => {
            if who == Who::OpponentThenMe {
                r.draw(foe);
            }
            r.draw(player);
            if who == Who::Both {
                r.draw(foe);
            }
        }
        Does::SwapDeckCards {} => {
            let mut pick = |from: Player| {
                let place = r.random_int(r.state.player(from).deck.len());
                r.state.player(from).deck.get(place).copied()
            };
            let (theirs, mine) = (pick(foe), pick(player));
            // The same card changes hands, not a copy: the original finds it again by its index.
            for (card, to) in [(theirs, player), (mine, foe)] {
                if card.is_some() {
                    r.submit(act(A::RemoveCardFromDeckAction).by(player).on(card).option(Opt::ChangingHands));
                    r.submit(act(A::PutCardInHandAction).by(to).on(card));
                }
            }
        }
        &Does::DamageGenerals { amount } => {
            r.submit(hurt(Some(enemy_general(r)), amount));
            r.submit(hurt(Some(general(r)), amount));
        }
        Does::CallAllPets {} => {
            for unit in units_on_board(r) {
                let c = r.card(unit);
                if c.owner != Some(player) {
                    continue;
                }
                if !c.general && carries(c, T::ModifierBattlePet) {
                    call_pet(r, unit, player);
                } else if belongs_to(ctx, c, BATTLE_PET) {
                    r.submit(act(A::RefreshExhaustionAction).by(player).on(unit));
                }
            }
        }
        Does::ApplyToHand { carrying, also_deck, modifiers } => {
            let is_wanted = |m: &Modifier| match carrying {
                Carrying::DyingWish => behaviour::of(m.ty).keyword == Some(Keyword::DyingWish),
                Carrying::Ability(ty) => m.ty == *ty,
            };
            let mut held = r.state.hand_of(player);
            if *also_deck {
                held.extend(&r.state.player(player).deck);
            }
            for held in held {
                if r.is_unit(held) && r.card(held).modifiers.iter().any(is_wanted) {
                    r.give(held, modifiers);
                }
            }
        }
        // The original rolls at the first tile, and from the second on also summons twice. The second finds the tile taken.
        Does::SummonSameFromPool { summon_from } => {
            let known = r.action(action).counted;
            let card = known.unwrap_or_else(|| pick_from_pool(r, summon_from, None) as i32);
            r.action_mut(action).counted = Some(card);
            for _ in 0..if known.is_some() { 2 } else { 1 } {
                if !is_blocked(r, tile) {
                    r.submit(act(A::PlayCardAction).by(player).to(tile).summon(card as u32));
                }
            }
        }
        // The original counts and dispels the creep as it reaches the first enemy.
        &Does::DamageByOwnCreep { creep } => {
            if r.action(action).counted.is_none() {
                let creep = own_tiles(r, player, creep);
                for &tile in &creep {
                    apply(r, tile, ModifierSpec::new(T::ModifierSilence));
                }
                r.action_mut(action).counted = Some(creep.len() as i32);
            }
            let unit = unit!();
            r.submit(hurt(Some(unit), r.action(action).counted.unwrap_or(0)));
        }
        Does::CloneNearby {} => {
            let unit = unit!();
            for to in pick_some(r, free_tiles_around(r, r.at(unit)), 1) {
                let clone = clone_unit(r, unit, player);
                r.submit(act(A::CloneEntityAction).by(player).from(unit).to(to).on(clone));
            }
        }
        // Hand first, slot by slot, then the deck. Each new card goes where the hand or deck has room.
        Does::ReplaceMinionsHeld { card, with } => {
            let hand = r.state.hand_of(player).into_iter().filter(|&held| r.is_unit(held) && !is_stuck(r, held)).collect::<Vec<_>>();
            let deck = r.state.player(player).deck.iter().copied().filter(|&held| r.is_unit(held)).collect::<Vec<_>>();
            for (held, leaves, arrives) in
                [(hand, A::RemoveCardFromHandAction, A::PutCardInHandAction), (deck, A::RemoveCardFromDeckAction, A::PutCardInDeckAction)]
            {
                for held in held {
                    r.submit(act(leaves).by(player).on(held));
                    r.submit(act(arrives).by(player).summon(*card).with(all_gained(with)));
                }
            }
        }
        Does::RandomFromPool { summon_from, count, with } => find_cards(r, player, summon_from, *count, with),
        Does::NewHand { summon_from, count, with } => {
            let held = r.state.hand_of(player);
            let leaving: Vec<Ix> = held.iter().copied().filter(|&held| !is_stuck(r, held)).collect();
            for &card in &leaving {
                r.submit(act(A::RemoveCardFromHandAction).by(player).on(card));
            }
            find_cards(r, player, summon_from, count - (held.len() - leaving.len()) as i32, with);
        }
        Does::EquipRandom { summon_from, count } => {
            for id in pick_some(r, summon_from.iter().flat_map(|filter| ctx.pool_of(filter)).collect(), *count) {
                r.submit(silently().from(spell).to(tile).summon(id));
            }
        }
        Does::TransformRandomly { summon_from, except, same_cost } => {
            let unit = unit!();
            let tired = |r: &R| vec![as_tired_as(r.card(unit))];
            if !same_cost {
                let id = pick_from_pool(r, summon_from, *except);
                return become_card(r, player, unit, id, tired(r));
            }
            let mut options = costing(ctx, summon_from, cost_of(ctx, r.card(unit)));
            options.retain(|&id| id != r.card(unit).id);
            if !options.is_empty() {
                let id = r.pick(&options);
                become_card(r, player, unit, id, tired(r));
            }
        }
        Does::Rebirth { summon_from } => {
            let Some(source) = source_unit(r) else { return };
            let options = costing(ctx, summon_from, cost_of(ctx, r.card(source)) + 1);
            r.submit(kill(source));
            if !options.is_empty() {
                let id = r.pick(&options);
                if !is_blocked(r, tile) {
                    r.submit(silently().to(tile).summon(id));
                }
            }
        }
        Does::EggsHolding { summon_from } => {
            let nth = count_up(r, action);
            let id = pick_from_pool(r, &summon_from[nth..=nth], None);
            if !is_blocked(r, tile) {
                r.submit(act(A::PlayCardAction).by(player).to(tile).summon(EGG).with(vec![egg_of(id, Vec::new())]));
            }
        }
        Does::SummonBesideEach { card, beside } => {
            let mut units = units_on_board(r);
            units.retain(|&unit| r.is_friend(unit, spell) && beside.contains(&r.card(unit).id));
            summon_beside_each(r, spell, *card, &units);
        }
        Does::ReviveDyingWishes {} => {
            let dead = dying_wishes_lost(r, player);
            let count = dead.len();
            revive(r, player, dead, free_tiles(r), count);
        }
        Does::RandomCard { from, with } => {
            let id = r.pick(from);
            r.submit(act(A::PutCardInHandAction).by(player).summon(id).with(with.clone()));
        }

        // ---- Intensify ----
        &Does::Intensify { what, amount } => {
            let unit = unit!();
            let amount = amount * times_cast(r, spell);
            r.submit(if what == HurtOrHeal::Heal { heal(Some(unit), amount) } else { hurt(Some(unit), amount) });
        }
        &Does::IntensifyHealth { health } => {
            let health = health * times_cast(r, spell);
            for unit in minions_of(r, player, units_on_board(r)) {
                r.give_buff(unit, &[(Stat::MaxHp, health)]);
            }
        }
        &Does::IntensifySummon { card, count } => {
            let count = count * times_cast(r, spell) as usize;
            for to in pick_some(r, free_tiles_around(r, r.at(general(r))), count) {
                r.submit(silently().from(spell).to(to).summon(card));
            }
        }
        &Does::IntensifyCreep { card } => {
            let is_mine = |r: &R, place: Position| tile_at(r, place).is_some_and(|t| r.card(t).id == card && r.owner(t) == Some(player));
            let mut enemies = enemy_minions(r, player);
            enemies.retain(|&unit| !is_mine(r, r.at(unit)));
            let times = times_cast(r, spell) as usize;
            let under = pick_some(r, enemies, times);
            for &unit in &under {
                r.submit(silently().to(r.at(unit)).summon(card));
            }
            if times > under.len() {
                let free = ctx.all_tiles().filter(|&t| !is_our_tile(r, t, spell)).collect();
                for to in pick_some(r, free, times - under.len()) {
                    r.submit(silently().from(spell).to(to).summon(card));
                }
            }
        }
        Does::IntensifyLure {} => {
            let mut enemies = enemy_minions(r, player);
            enemies.retain(|&unit| !is_on_half(ctx, r.at(unit), player));
            for unit in pick_some(r, enemies, times_cast(r, spell) as usize) {
                let option = if player == 0 { Opt::Left } else { Opt::Right };
                r.submit(act(A::RandomTeleportAction).by(player).from(unit).option(option));
            }
        }

        // ---- Coreshatter: the rest ----
        &Does::SummonFromDeck { card } => {
            let found = r.find_in_deck(player, card);
            if found.is_some() && !is_blocked(r, tile) {
                r.submit(silently().to(tile).on(found));
            }
        }
        &Does::CopiesToDeck { count } => {
            let unit = unit!();
            for _ in 0..count {
                let with = identity_of(r, unit);
                r.submit(act(A::PutCardInDeckAction).by(player).summon(r.card(unit).id).with(with));
            }
        }
        &Does::CopyLastSpell { count, or_this } => {
            let this = r.card(spell).index;
            let mut cast = r.state.spells_cast.iter().rev().map(|&cast| r.card(cast));
            let last = cast
                .find(|cast| cast.owner == Some(player) && if or_this { cast.index != this } else { cast.id != r.card(spell).id })
                .map(|cast| cast.id);
            for _ in 0..last.map_or(0, |_| count) {
                r.submit(act(A::PutCardInDeckAction).by(player).summon(last.expect("just seen")));
            }
        }
        Does::DrawAnother {} => {
            let id = r.card(unit!()).id;
            let found = r.state.player(player).deck.iter().copied().find(|&held| r.card(held).id == id);
            if found.is_some() {
                r.submit(act(A::DrawCardAction).by(player).on(found));
            }
        }
        // In the order the deck first has them. Which copy, then where it goes.
        Does::SummonEach { cards } => {
            let deck: Vec<Ix> = r.state.player(player).deck.iter().copied().filter(|&held| cards.contains(&r.card(held).id)).collect();
            let mut done: Vec<u32> = Vec::new();
            for &held in &deck {
                let id = r.card(held).id;
                if done.contains(&id) {
                    continue;
                }
                done.push(id);
                let copies = deck.iter().copied().filter(|&other| r.card(other).id == id).collect();
                let picked = pick_some(r, copies, 1)[0];
                for to in pick_some(r, free_tiles(r), 1) {
                    r.submit(silently().from(spell).to(to).on(picked));
                }
            }
        }
        Does::CloneToHand {} => {
            let unit = unit!();
            let clone = clone_unit(r, unit, r.player_of(unit));
            r.card_mut(clone).damage = 0;
            r.submit(act(A::PutCardInHandAction).by(r.owner(unit)).on(clone));
        }
        &Does::DrawIfTiles { tile, at_least, count } => {
            if own_tiles(r, player, tile).len() >= at_least {
                for _ in 0..count {
                    r.draw(player);
                }
            }
        }
        Does::DamageAllButOne {} => {
            let unit = unit!();
            r.submit(hurt(target, r.stats(unit).hp - 1));
        }
        Does::StealDeck {} => steal_deck(r, player),

        // ---- Duelyst II ----
        // Twin Strike: the first choice was made on the source's tile.
        &Does::DamageWithSource { amount } => {
            for unit in [source_unit(r), target] {
                r.submit(hurt(unit, amount));
            }
        }
        Does::KillInGeneralsRow {} => {
            let mine = r.at(general(r));
            let row = ctx.all_tiles().filter(|t| t.y == mine.y && t.x != mine.x);
            let units: Vec<Ix> = row.filter_map(|t| any_unit_still_at(r, t)).filter(|&unit| !r.is_general(unit)).collect();
            for unit in units {
                r.submit(kill(unit));
            }
        }
        Does::DispelAroundGeneral {} => {
            let mine = r.at(general(r));
            let near = ctx.all_tiles().filter(|&t| is_adjacent(t, mine));
            let cards: Vec<Ix> = near.flat_map(|t| [any_unit_still_at(r, t), tile_at(r, t)]).flatten().collect();
            for card in cards {
                apply(r, card, ModifierSpec::new(T::ModifierSilence));
            }
        }
        // Even an ability to grow that doesn't work.
        Does::GrowNow {} => {
            for unit in units_on_board(r).into_iter().filter(|&unit| r.owner(unit) == Some(player)).collect::<Vec<_>>() {
                for ty in [T::ModifierGrow, T::ModifierGrowPermanent] {
                    for index in r.those(unit, |m| m.ty == ty) {
                        let m = r.m(unit, index);
                        if ty == T::ModifierGrow { buff_self(r, unit, &m) } else { r.give(unit, &m.gives) }
                    }
                }
            }
        }
        Does::EggsBehindAllies {} => {
            for unit in minions_of(r, player, units_on_board(r)) {
                let to = behind(r.card(unit));
                if ctx.on_board(to) && !is_blocked(r, to) {
                    let egg = d2_egg_of(r.card(unit).id, identity_of(r, unit));
                    r.submit(silently().from(spell).to(to).summon(D2_EGG).with(vec![egg]));
                }
            }
        }
        Does::CopyEnemyHand {} => {
            for card in r.state.hand_of(player) {
                r.submit(act(A::RemoveCardFromHandAction).by(player).on(card));
            }
            for card in r.state.hand_of(foe) {
                let with = identity_of(r, card);
                r.submit(act(A::PutCardInHandAction).by(player).summon(r.card(card).id).with(with));
            }
        }
        &Does::EggOrHatch { mana } => {
            let unit = unit!();
            if r.card(unit).id != D2_EGG {
                let egg = d2_egg_of(r.card(unit).id, identity_of(r, unit));
                become_card(r, player, unit, D2_EGG, vec![egg]);
            } else if let Some(egg) = r.find(unit, T::ModifierD2Egg) {
                r.trigger(&egg, |r| hatch(r, unit, &egg));
                let bonus = ModifierSpec::new(T::PlayerModifierManaModifier);
                apply(r, general(r), ModifierSpec { bonus_mana: Some(mana), duration_end_turn: Some(1), ..bonus });
            }
        }
        Does::Renew {} => {
            let unit = unit!();
            let tired = as_tired_as(r.card(unit));
            become_card(r, player, unit, r.card(unit).id, vec![tired.clone(), tired]);
        }
        Does::ToBehindGeneral {} => {
            let to = behind(r.state.general(player));
            r.submit(act(A::TeleportAction).by(player).from(unit!()).to(to).at_once());
        }
        &Does::AlliesDamageNearby { amount } => {
            for source in minions_of(r, player, units_on_board(r)) {
                for enemy in neighbours(r, source, unit_still_at) {
                    if r.owner(enemy) != Some(player) && !r.is_general(enemy) {
                        r.submit(hurt(Some(enemy), amount).from(source));
                    }
                }
            }
        }
        &Does::EquipOpponent { card } => r.submit(act(A::PlayCardSilentlyAction).by(foe).from(spell).to(tile).summon(card)),
        Does::ToDeck {} => {
            let with = identity_of(r, spell);
            r.submit(act(A::PutCardInDeckAction).by(player).summon(r.card(spell).id).with(with));
        }
        // Even those that can't be targeted.
        Does::DamageMinionsByHealth {} => {
            let amount = r.stats(unit!()).hp;
            let minions: Vec<Ix> = ctx.all_tiles().filter_map(|t| any_unit_still_at(r, t)).filter(|&unit| !r.is_general(unit)).collect();
            for minion in minions.into_iter().filter(|_| amount != 0) {
                r.submit(hurt(Some(minion), amount));
            }
        }
        &Does::RotateAround { damage } => {
            r.submit(Request { around: Some(tile), ..act(A::RotateSpacesAction).by(player).from(spell) });
            for place in block_around(ctx, tile).unwrap_or_default() {
                let unit = unit_still_at(r, place);
                r.submit(hurt(unit, damage)); // at nobody where there is nobody
            }
        }
        Does::Bargain { spells, cost } => {
            let which = bargain_at(ctx, &r.state, player, tile);
            r.card_mut(spell).bargain = which;
            for id in which.map(|which| spells[which]).into_iter().chain([*cost]) {
                r.submit(silently().to(tile).summon(id));
            }
        }
        // The reference looks for free tiles once, and then again on each of those it found.
        &Does::SummonAboveAndBelow { card } => {
            let free = |r: &R| -> Vec<Position> {
                let mine = r.at(general(r));
                let beside = [at(mine.x, mine.y + 1), at(mine.x, mine.y - 1)];
                beside.into_iter().filter(|&t| ctx.on_board(t) && !is_blocked(r, t)).collect()
            };
            let found = free(r);
            for _ in pick_some(r, found, 2) {
                let still = free(r);
                for to in pick_some(r, still, 2) {
                    r.submit(act(A::PlayCardAction).by(player).to(to).summon(card));
                }
            }
        }
        Does::DestroyFirstInHand {} => {
            if let Some(&card) = r.state.hand_of(player).first() {
                r.submit(act(A::RemoveCardFromHandAction).by(player).on(card).option(Opt::Destroyed));
            }
        }
        // Comes out again when the one that ate it dies.
        Does::Swallow {} => {
            let unit = unit!();
            r.submit(act(A::RemoveAction).by(player).on(unit));
            if let Some(eater) = source_unit(r) {
                let (summon, summon_with, summon_for) = (Some(r.card(unit).id), identity_of(r, unit), r.owner(unit));
                apply(r, eater, ModifierSpec { summon, summon_with, summon_for, ..ModifierSpec::new(T::ModifierDyingWishSpawnEntity) });
            }
        }
        Does::ComeBackAsMine { with } => {
            let unit = unit!();
            r.submit(kill(unit));
            let mut all = identity_of(r, unit);
            all.extend(with.iter().cloned());
            r.submit(silently().to(tile).summon(r.card(unit).id).with(all));
        }
        // Its abilities that act as a turn starts, ends, or takes them away.
        Does::TakeTurn {} => {
            let unit = unit!();
            let indices: Vec<u32> = r.card(unit).modifiers.iter().map(|m| m.index).collect();
            for index in indices {
                if r.card(unit).modifiers.iter().any(|m| m.index == index && m.active) {
                    let m = r.m(unit, index);
                    let behaviour = behaviour::of(m.ty);
                    for hook in [&behaviour.start_turn, &behaviour.end_turn, &behaviour.expired].into_iter().flatten() {
                        hook(r, unit, &m);
                    }
                }
            }
        }
        Does::EndTurn {} => r.submit(act(A::EndTurnAction).by(player)),
        // One tile towards the opponent's side, the farthest first.
        Does::PushEnemies {} => {
            let ahead = if player == 0 { 1 } else { -1 };
            let mut units = units_on_board(r);
            units.sort_by_key(|&unit| -ahead * r.at(unit).x);
            for unit in units {
                let here = r.at(unit);
                let to = at(here.x + ahead, here.y);
                if r.owner(unit) != Some(player) && ctx.on_board(to) {
                    r.submit(act(A::TeleportAction).by(player).from(unit).to(to).at_once());
                }
            }
        }
        &Does::Drain { tile: id } => {
            let unit = unit!();
            let amount = r.stats(unit).hp.min(own_tiles(r, player, id).len() as i32);
            if amount > 0 {
                r.submit(heal(Some(general(r)), amount));
                r.submit(hurt(target, amount));
            }
        }
        Does::StealMinion { buff } => {
            for minion in pick_from_deck(r, foe, Kind::Unit, 1, None) {
                let copy = clone_unit(r, minion, player);
                r.card_mut(copy).unattached.push(gained(buff));
                r.submit(act(A::RemoveCardFromDeckAction).on(minion));
                r.submit(act(A::PutCardInHandAction).by(player).on(copy));
            }
        }
        Does::RepeatMinion { whose, with, as_egg } => {
            let mut played = r.state.minions_played.iter().rev();
            let last = played.find(|one| (one.player == player) == (*whose == Whose::Mine)).map(|one| one.card);
            let Some(last) = last.filter(|_| !is_blocked(r, tile)) else { return };
            let id = r.card(last).id;
            let mut all = identity_of(r, last); // only what is still on it: if it has left the board, nothing
            if *as_egg {
                r.submit(silently().to(tile).summon(EGG).with(vec![egg_of(id, all)]));
            } else {
                all.extend(all_gained(with));
                r.submit(silently().to(tile).summon(id).with(all));
            }
        }
        Does::Exchange {} => {
            let unit = unit!();
            let atk = r.stats(unit).atk;
            let mut weaker = neighbours(r, unit, unit_still_at);
            weaker.retain(|&other| !r.is_friend(other, unit) && !r.is_general(other) && r.stats(other).atk < atk);
            for unit in [unit].into_iter().chain(weaker) {
                r.submit(act(A::SwapUnitAllegianceAction).on(unit));
            }
        }
        Does::RemakeArtifact {} => {
            let worn = worn_artifacts(&r.state, r.state.general(player));
            let is_lost = |&ix: &Ix| {
                let c = r.card(ix);
                c.kind == Kind::Artifact && c.owner == Some(player) && c.played_by.is_some() && !worn.iter().any(|(source, _)| *source == Some(ix))
            };
            let mut lost: Vec<Ix> = r.state.all_cards().filter(is_lost).collect();
            lost.sort_by_key(|&ix| r.card(ix).played_by);
            for artifact in pick_some(r, lost, 1) {
                r.submit(silently().from(spell).to(tile).summon(r.card(artifact).id));
            }
        }
        &Does::PutInHand { card } => r.submit(act(A::PutCardInHandAction).by(player).summon(card)),
        &Does::ReviveWith { ability, count } => {
            let mut dead = r.fallen_minions(player);
            dead.retain(|&minion| ctx.unit(r.card(minion).id).abilities.iter().any(|spec| spec.ty == ability));
            let count = count.min(dead.len());
            revive(r, player, dead, free_tiles_around(r, r.at(general(r))), count);
        }
        // Generals can catch it. One with nobody to pass it on to still uses up a random number.
        Does::SpreadStun {} => {
            let mut next = Vec::new();
            for unit in enemy_minions(r, player) {
                if is_stunned(r.card(unit)) {
                    let mut near = neighbours(r, unit, any_unit_still_at);
                    near.retain(|&other| r.is_friend(other, unit) && !is_stunned(r.card(other)));
                    next.extend(near.get(r.random_int(near.len())).copied());
                }
            }
            for unit in next {
                apply(r, unit, ModifierSpec::new(T::ModifierStunnedVanar));
            }
        }
    }
}

/// How many tiles this effect has been at before.
fn count_up(r: &mut R, action: Act) -> usize {
    let counted = &mut r.action_mut(action).counted;
    let before = counted.unwrap_or(0);
    *counted = Some(before + 1);
    before as usize
}

/// A player whose general has no room left still rolls for a minion, once.
fn summon_hands(r: &mut R, player: Player) {
    let mut hands: Vec<(Ix, Vec<Ix>, bool)> = Vec::new();
    for owner in [player, opponent_of(player)] {
        let mut minions = r.state.hand_of(owner);
        minions.retain(|&held| r.is_unit(held) && !is_locked(&r.state, r.card(held), r.owner(held)));
        hands.push((r.state.general_of(owner), minions, false));
    }
    while hands.iter().any(|(_, _, done)| !done) {
        for (general, minions, done) in hands.iter_mut().filter(|(_, _, done)| !done) {
            let minion = if minions.is_empty() { None } else { Some(minions.remove(r.random_int(minions.len()))) };
            let to = minion.and_then(|_| pick_some(r, free_tiles_around(r, r.at(*general)), 1).pop());
            if let Some(to) = to {
                r.random_int(1); // the original picks from its one tile again
                r.submit(act(A::PlayCardSilentlyAction).by(r.owner(*general)).from(*general).on(minion).to(to));
            } else {
                *done = true;
            }
        }
    }
}

fn steal_artifact(r: &mut R, player: Player, spell: Ix) {
    let enemy = r.state.general_of(opponent_of(player));
    let worn = worn_artifacts(&r.state, r.card(enemy));
    if worn.is_empty() {
        return;
    }
    let (source, taken) = &worn[r.random_int(worn.len())];
    let artifact = r.card(source.expect("an artifact's card"));
    let (id, gives) = (artifact.id, artifact.gives.clone());
    for &modifier in taken.iter().rev() {
        remove_modifier(r, enemy, modifier);
    }
    let target = create_card(r, id, player, if gives.is_some() { vec![forged()] } else { Vec::new() });
    // A relic is as strong as it was, and a Rage Reactor's eggs go on sharing their labels.
    let is_shared = |r: &R, index: u32| r.modifier(enemy, index).list_from().is_some() || r.state.lists.contains_key(&index);
    let shared = taken.iter().copied().find(|&index| is_shared(r, index)).map(|index| r.m(enemy, index));
    if gives.is_some() || shared.is_some() {
        let mut gives = gives.unwrap_or_else(|| r.ctx.definition(id).gives.clone());
        if let Some(shared) = shared {
            let list = Some(list_for_copies(r, &shared));
            for spec in gives.iter_mut().filter(|spec| spec.ty == shared.ty) {
                Arc::make_mut(spec).copy_of = Some(CopyOf { list, ..CopyOf::default() });
            }
        }
        r.card_mut(target).gives = Some(gives);
    }
    r.submit(act(A::PlayCardSilentlyAction).by(player).from(spell).to(r.state.general(player).at).on(target));
}

/// The same cards change hands, not copies. All are picked before any leaves. The original doesn't notice that the deck
/// has changed, so for a while its owner's events reach these cards as well: a stolen minion can strike back twice.
fn steal_deck(r: &mut R, player: Player) {
    let foe = opponent_of(player);
    let room = r.state.player(player).hand.iter().filter(|slot| slot.is_none()).count();
    if room == 0 || r.state.player(foe).deck.is_empty() {
        return;
    }
    let before = DeckBefore { cards: r.state.player(foe).deck.clone(), since: r.next_index() };
    r.state.player_mut(foe).deck_before = Some(before);
    let deck = std::mem::take(&mut r.state.player_mut(foe).deck);
    let stolen = pick_some(r, deck.clone(), room);
    r.state.player_mut(foe).deck = deck.into_iter().filter(|card| !stolen.contains(card)).collect();
    for card in stolen {
        r.submit(act(A::RemoveCardFromDeckAction).on(card).option(Opt::ChangingHands));
        r.submit(act(A::PutCardInHandAction).by(player).on(card));
    }
}
