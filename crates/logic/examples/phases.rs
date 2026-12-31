//! Compares the rules of `phases` in plain numbers with the engine, on random crowded positions with one command.
//! `cargo run --release -p duelyst-logic --example phases <positions> <seed>`

use duelyst_kernel::Engine;
use duelyst_kernel::names::ModifierType as T;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::types::{Card, GameState, Ix, Kind, ModifierSpec, Status};
use duelyst_logic::cards::buffs_given;
use duelyst_logic::phases::{command as after_command, *};
use duelyst_logic::play::{Order, orders};
use duelyst_logic::position::{TILES, Tile, tile, xy};
use duelyst_logic::random::Random;
use duelyst_solver::{Puzzle, use_challenge_rules};
use serde_json::json;
use std::collections::BTreeMap;

/// Health, attack and abilities.
type Left = (i64, i64, Vec<Ability<bool>>);

const TRUE_STRIKE: u32 = 20412;
const PHOENIX_FIRE: u32 = 20423;
const TEMPEST: u32 = 20405;
const RITUAL_BANISHING: u32 = 20466;
const GRASP_OF_AGONY: u32 = 20469;
const CRESCENDO: u32 = 20462;
const SIPHON_ENERGY: u32 = 20440;
const CHROMATIC_COLD: u32 = 20494;
const SPECTRAL_BLADE: u32 = 30112;
const SYNAPTIC_ARBITRAGE: u32 = 20544;
const SPELLS: [u32; 10] =
    [SIPHON_ENERGY, SIPHON_ENERGY, CHROMATIC_COLD, CHROMATIC_COLD, TRUE_STRIKE, PHOENIX_FIRE, TEMPEST, TEMPEST, RITUAL_BANISHING, RITUAL_BANISHING];
// Shadowdancer, Blood Siren, Shadow Watcher, and three without abilities.
const MINIONS: [u32; 7] = [375, 375, 370, 368, 61, 372, 392];

/// Some units leave one of `leaves` where they die.
fn position(random: &mut Random, leaves: &[u32]) -> serde_json::Value {
    let (x, y) = xy(random.below(TILES));
    let mut near: Vec<Tile> = (0..TILES).filter(|&t| (xy(t).0 - x).abs() <= 2 && (xy(t).1 - y).abs() <= 2).collect();
    let mut free = |random: &mut Random| {
        let (x, y) = xy(near.swap_remove(random.below(near.len())));
        json!({"x": x, "y": y})
    };
    let mut general = |id: u32, random: &mut Random| {
        let health = [1, 2, 3, 4, 5, 20, 22, 23, 24, 25][random.below(10)];
        json!({"general": id, "at": free(random), "health": health, "maxHealth": 25, "mana": 9})
    };
    let (mut me, mut enemy) = (general(60, random), general(161, random));
    let mut hand: Vec<u32> = vec![GRASP_OF_AGONY; [0, 0, 1, 1, 1, 2, 3][random.below(7)]];
    hand.extend((0..2).map(|_| SPELLS[random.below(SPELLS.len())]));
    if random.below(4) == 0 {
        hand.push(CRESCENDO);
    }
    if random.below(3) == 0 {
        hand.insert(0, SYNAPTIC_ARBITRAGE);
    }
    hand.truncate(6);
    me["hand"] = json!(hand);
    for player in [&mut me, &mut enemy] {
        if random.below(4) == 0 {
            player["artifacts"] = json!([{"id": SPECTRAL_BLADE, "durability": 1 + random.below(3)}]);
        }
    }
    let mut board = Vec::new();
    for player in [1, 2] {
        for _ in 0..1 + random.below(3) {
            let id = MINIONS[random.below(MINIONS.len())];
            let most = match id {
                372 => 1,
                370 => 2,
                _ => 3,
            };
            let mut unit = json!({"id": id, "player": player, "at": free(random), "health": 1 + random.below(most)});
            if random.below(4) == 0 {
                let more = 1 + random.below(3);
                unit["buffs"] = json!({"atk": random.below(3), "health": more});
                unit["health"] = json!(1 + random.below(most + more));
            }
            if !leaves.is_empty() && random.below(3) == 0 {
                unit["dyingWish"] = json!(leaves[random.below(leaves.len())]);
            }
            board.push(unit);
        }
    }
    json!({"name": "random", "position": {"players": [me, enemy], "board": board}})
}

/// A plain unit, and three that react to deaths.
const LEFT: [u32; 4] = [570, 375, 368, 370];

struct Now {
    units: Vec<Ix>,
    at: Vec<Tile>,
    mine: Vec<bool>,
    general: Vec<bool>,
    atk: Vec<i64>,
    hp: Vec<i64>,
    max_hp: Vec<i64>,
    base: Vec<[i64; 2]>,
    /// What the artifact of a General can still take, or 0.
    durability: Vec<i64>,
    abilities: Vec<Vec<Ability<bool>>>,
    hears_first: Vec<bool>,
    /// What it leaves where it dies: its health, attack and abilities.
    leaves: Vec<Option<Left>>,
    /// Someone has changed sides.
    exchanged: bool,
}
fn ability(m: &ModifierSpec) -> Option<Ability<bool>> {
    let amount = || i64::from(m.amt());
    let (when, what) = match m.ty {
        T::ModifierDeathWatchDamageEnemyGeneral => (When::AnotherDies, vec![What::HurtTheirGeneral(amount()), What::HealItsGeneral(amount())]),
        T::ModifierDeathWatchBuffSelf => {
            let buff = buffs_given(m).unwrap();
            (When::AnotherDies, vec![What::Grow { atk: buff.atk, hp: buff.hp }])
        }
        // All turns here are ours.
        T::ModifierDyingWishHealOrDealDamage => (When::Dies, vec![What::HealOrHurt(amount())]),
        T::ModifierKillWatchHealSelf => (When::Kills, vec![What::HealItsGeneral(amount())]),
        T::ModifierDyingWishDamageNearbyAllies => (When::Dies, vec![What::HurtFriendsAround(amount())]),
        _ => return None,
    };
    Some(Ability { when, what, works: true, fixed: when == When::Kills })
}
fn look(engine: &Engine, start: &GameState, state: &GameState) -> Now {
    let all: Vec<Ix> = state.board_cards().filter(|(_, card)| card.kind == Kind::Unit).map(|(ix, _)| ix).collect();
    let card = |ix: &Ix| state.card(*ix);
    let is_mine = |ix: &Ix| card(ix).owner == Some(state.current);
    let started_with = |ix: &Ix| start.card(*ix).owner == Some(start.current);
    let abilities = |ix: &Ix| card(ix).modifiers.iter().filter(|m| m.active).filter_map(|m| ability(&m.spec)).collect();
    let leaves = |ix: &Ix| card(ix).modifiers.iter().find(|m| m.active && m.ty == T::ModifierDyingWishSpawnEntity).map(|m| m.summons());
    let stats: Vec<_> = all.iter().map(|ix| stats_of(&engine.context, card(ix))).collect();
    Now {
        at: all.iter().map(|ix| tile(card(ix).at.x, card(ix).at.y).unwrap()).collect(),
        mine: all.iter().map(is_mine).collect(),
        general: all.iter().map(|ix| card(ix).general).collect(),
        atk: stats.iter().map(|s| s.atk.into()).collect(),
        hp: stats.iter().map(|s| s.hp.into()).collect(),
        max_hp: stats.iter().map(|s| s.max_hp.into()).collect(),
        abilities: all.iter().map(abilities).collect(),
        durability: (all.iter())
            .map(|ix| {
                let blade = card(ix).modifiers.iter().find(|m| m.ty == T::ModifierKillWatchHealSelf);
                blade.and_then(|m| m.durability).unwrap_or(0).into()
            })
            .collect(),
        // Nothing here changes a General for good.
        base: (all.iter().zip(&stats))
            .map(|(ix, s)| {
                if card(ix).general {
                    [s.atk.into(), s.max_hp.into()]
                } else {
                    [engine.context.unit(card(ix).id).atk.into(), engine.context.unit(card(ix).id).hp.into()]
                }
            })
            .collect(),
        leaves: (all.iter().map(leaves))
            .map(|id| {
                let unit = engine.context.unit(id?);
                Some((unit.hp.into(), unit.atk.into(), unit.abilities.iter().filter_map(|spec| ability(spec)).collect()))
            })
            .collect(),
        hears_first: all.iter().map(|ix| state.player(state.current).receivers.contains(ix)).collect(),
        exchanged: all.iter().any(|&ix| !card(&ix).general && is_mine(&ix) != started_with(&ix)),
        units: all,
    }
}
fn near(a: Tile, b: Tile) -> bool {
    let ((ax, ay), (bx, by)) = (xy(a), xy(b));
    a != b && (ax - bx).abs() <= 1 && (ay - by).abs() <= 1
}

/// The command's own damage, then the rules.
fn ours(now: &Now, command: &Order) -> Option<(Vec<Stats<Plain>>, End<Plain>)> {
    let mut own_hits = vec![0; now.units.len()];
    let count = now.units.len();
    let on = |t: Tile| now.at.iter().position(|&at| at == t).unwrap();
    let (mut hurts, mut killed, mut silenced) = (vec![0; count], vec![false; count], vec![false; count]);
    let mut held = false;
    let mut kills = Vec::new();
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&u| now.units[u]); // as they came to the board
    match command {
        Order::Attack(from, to) => {
            let (a, b) = (on(*from), on(*to));
            order.sort_by_key(|&u| u != b); // before it strikes back
            hurts[b] = now.atk[a];
            hurts[a] = now.atk[b];
            kills = vec![(a, b, true), (b, a, true)];
        }
        Order::Play(id, tiles) => match *id {
            TRUE_STRIKE => hurts[on(tiles[0])] = 2,
            PHOENIX_FIRE => hurts[on(tiles[0])] = 3,
            TEMPEST => hurts.fill(2),
            RITUAL_BANISHING => {
                held = tiles.len() == 2;
                tiles.iter().for_each(|&t| killed[on(t)] = true);
                order.sort_by_key(|&u| !now.mine[u]);
            }
            SIPHON_ENERGY => silenced[on(tiles[0])] = true,
            CHROMATIC_COLD => {
                let u = on(tiles[0]);
                silenced[u] = true;
                hurts[u] = if now.mine[u] { 0 } else { 2 };
            }
            _ => return None,
        },
        _ => return None,
    }
    let after: Vec<Stats<Plain>> = (0..count)
        .map(|u| {
            let before = Stats { atk: now.atk[u], hp: now.hp[u], max_hp: now.max_hp[u] };
            let does = Command { gives_atk: 0, gives_hp: 0, silences: silenced[u], heals: 0, hurts: hurts[u] };
            after_command(&mut Plain, &before, now.base[u], &does)
        })
        .collect();
    (0..count).for_each(|u| own_hits[u] = i64::from(hurts[u] > 0));
    let died: Vec<bool> = (0..count).map(|u| killed[u] || after[u].hp <= 0).collect();
    let units = (0..count).map(|u| Unit {
        mine: now.mine[u],
        hears_first: now.hears_first[u],
        general: now.general[u],
        abilities: now.abilities[u].clone(),
        silenced: silenced[u],
        immune: false,
        harmless: false,
        around: Vec::new(),
        alive: !died[u],
        died: died[u],
        hp: after[u].hp,
        max_hp: after[u].max_hp,
    });
    let mut units: Vec<Unit<Plain>> = units.collect();
    // Those that are left come after all the others. They stand where the other one did.
    let mut place: Vec<usize> = (0..count).collect();
    for u in 0..count {
        let Some((hp, _, abilities)) = now.leaves[u].clone() else { continue };
        let new = units.len();
        place.push(u);
        units[u].abilities.push(Ability { when: When::Dies, what: vec![What::Leaves(new)], works: true, fixed: false });
        let (mine, none) = (now.mine[u], false);
        units.push(Unit {
            mine,
            hears_first: mine,
            general: none,
            abilities,
            silenced: none,
            immune: none,
            harmless: none,
            around: vec![],
            alive: none,
            died: none,
            hp,
            max_hp: hp,
        });
    }
    for u in 0..count {
        let mut around: Vec<usize> =
            (0..units.len()).filter(|&v| place[v] != u && units[v].mine == units[u].mine && near(now.at[u], now.at[place[v]])).collect();
        around.sort_by_key(|&v| xy(now.at[place[v]]));
        units[u].around = around.into_iter().map(|v| (v, true)).collect();
    }
    let mut end = play(&mut Plain, Start { units, order, before: None, kills, held, two: true, ends: held, rounds: count + 1 });
    // Each hit wears an artifact down by one, and Spectral Blade gave 2 attack.
    for u in 0..count {
        end.hits[u] += own_hits[u];
        if now.durability[u] > 0 && end.hits[u] >= now.durability[u] {
            end.grown[u][0] -= 2;
        }
    }
    Some((after, end))
}

/// Every card that does something, one at a time, among units that react to deaths and have little health:
/// `phases cards <1|2> <seconds> <seed> <threads> [<card>]`, with the cards of the original game or those of Duelyst II.
fn compare_cards(game: &str, seconds: u64, seed: u64, threads: u64, wanted: Option<u32>) {
    use duelyst_logic::compare::random_lines;
    use duelyst_logic::coverage::Measure;
    use duelyst_logic::position::Position;
    use std::time::{Duration, Instant};
    let second = game == "2";
    let file = std::fs::read_to_string(if second { "out/duelyst2.json" } else { "out/cards.json" }).unwrap();
    let mut engine = Engine::from_json(&file).unwrap();
    use_challenge_rules(&mut engine);
    let all: serde_json::Value = serde_json::from_str(&file).unwrap();
    let does_something = |card: &&serde_json::Value| {
        let is = |key: &str| card[key].as_array().is_some_and(|all| !all.is_empty());
        is("abilities") || is("effects") || is("gives") || !card["followUp"].is_null()
    };
    let cards: Vec<(u32, bool, String)> = all["cards"]
        .as_array()
        .unwrap()
        .iter()
        .filter(does_something)
        .map(|card| (card["id"].as_u64().unwrap() as u32, !card["atk"].is_null(), card["name"].to_string()))
        .filter(|card| wanted.is_none_or(|wanted| wanted == card.0))
        .collect();
    if cards.is_empty() {
        return println!("RESULT 0 positions the same, 0 different, 0 cards tried"); // it does nothing
    }
    let curse = if second { GRASP_OF_AGONY } else { 20070 };
    let (reacts, plain): (&[u32], u32) = if second { (&[370, 370, 375, 368], 392) } else { (&[318, 318, 311], 10012) };
    let began = Instant::now();
    let lane = |lane: u64| {
        let mut found = BTreeMap::<String, [usize; 3]>::new();
        let mut wrong = Vec::new();
        let mut n = seed * 10_000_000 + lane * 100_000;
        while began.elapsed().as_secs() < seconds {
            n += 1;
            let mut random = Random::new(n);
            let (id, is_unit, name) = &cards[random.below(cards.len())];
            let mut puzzle = position(&mut random, &[]);
            let players = &mut puzzle["position"]["players"];
            if !second {
                (players[0]["general"], players[1]["general"]) = (json!(1), json!(101));
            }
            for player in 0..2 {
                players[player].as_object_mut().unwrap().remove("artifacts");
                players[player]["health"] = json!([1, 2, 3, 4, 5, 20][random.below(6)]);
            }
            let mut hand = vec![*id];
            if random.below(3) == 0 {
                hand.push(curse);
            }
            players[0]["hand"] = json!(hand);
            let board = puzzle["position"]["board"].as_array_mut().unwrap();
            for unit in board.iter_mut() {
                unit.as_object_mut().unwrap().remove("buffs");
                unit["id"] = json!(if random.below(4) == 0 { plain } else { reacts[random.below(reacts.len())] });
                unit["health"] = json!(1 + random.below(2));
                if random.below(4) == 0 {
                    unit["dyingWish"] = json!(reacts[random.below(reacts.len())]);
                }
            }
            if *is_unit && random.below(3) == 0 {
                board[0]["id"] = json!(id);
                board[0]["health"] = json!(1);
            }
            let Ok(parsed) = serde_json::from_value::<Puzzle>(puzzle.clone()) else { continue };
            let Ok(start) = engine.create_position(&parsed.position, None) else { continue };
            let entry = found.entry(format!("{id} {name}")).or_default();
            if Position::read(&engine, &start).is_err() {
                entry[2] += 1;
                continue;
            }
            let compare = || random_lines(&engine, &start, n, Duration::from_secs(60), 5, Measure::Nothing);
            let compared = std::panic::catch_unwind(std::panic::AssertUnwindSafe(compare));
            match compared.unwrap_or_else(|_| Err("it panicked".to_string())) {
                Ok(tally) if tally.wrong.is_empty() => entry[0] += 1,
                Ok(tally) => {
                    entry[1] += 1;
                    wrong.push(format!("DIFFERENT {id} {name}\n{puzzle}\n{}", tally.wrong.join("\n")));
                }
                Err(why) => wrong.push(format!("ERROR {id} {name}\n{puzzle}\n{why}")),
            }
        }
        (found, wrong)
    };
    let results: Vec<_> = std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..threads).map(|n| scope.spawn(move || lane(n))).collect();
        lanes.into_iter().map(|lane| lane.join().unwrap()).collect()
    });
    let (mut found, mut wrong) = (BTreeMap::<String, [usize; 3]>::new(), Vec::new());
    for (part, more) in results {
        part.into_iter().for_each(|(name, counts)| (0..3).for_each(|n| found.entry(name.clone()).or_default()[n] += counts[n]));
        wrong.extend(more);
    }
    wrong.iter().for_each(|wrong| println!("{wrong}\n"));
    found.iter().for_each(|(name, [same, different, refused])| println!("CARD {name}: {same} the same, {different} different, {refused} refused"));
    let tried = found.values().filter(|counts| counts[0] + counts[1] > 0).count();
    println!("RESULT {} positions the same, {} different, {tried} cards tried", found.values().map(|counts| counts[0]).sum::<usize>(), wrong.len());
}

/// The same positions, as constraints on random lines: `phases model <seconds> <seed> <threads>`,
/// and `exchanges` for only those with a card that changes sides and one that can kill several, `leaves` for units that leave another, or `arrivals` for
/// several that come during the turn and react to deaths.
fn compare_model(seconds: u64, seed: u64, threads: u64, only: &str) {
    let leaves: &[u32] = match only {
        "leaves" | "arrivals" => &LEFT,
        "leaves-plain" => &LEFT[..1],
        _ => &[],
    };
    use duelyst_logic::compare::random_lines;
    use duelyst_logic::coverage::Measure;
    use duelyst_logic::position::Position;
    use std::time::{Duration, Instant};
    let mut engine = Engine::from_json(&std::fs::read_to_string("out/duelyst2.json").unwrap()).unwrap();
    use_challenge_rules(&mut engine);
    let began = Instant::now();
    let results: Vec<_> = std::thread::scope(|scope| {
        let lane = |lane: u64| {
            let (mut tally, mut refused, mut wrong) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), Vec::new());
            let mut n = seed * 10_000_000 + lane * 100_000;
            while began.elapsed().as_secs() < seconds {
                n += 1;
                let mut random = Random::new(n);
                let mut puzzle = position(&mut random, leaves);
                if !leaves.is_empty() && !puzzle["position"]["board"].as_array().unwrap().iter().any(|unit| unit["dyingWish"].is_number()) {
                    continue;
                }
                let hand = puzzle["position"]["players"][0]["hand"].as_array().unwrap().iter().map(|id| id.as_u64().unwrap() as u32);
                let mut hand: Vec<u32> = hand.filter(|&id| id != GRASP_OF_AGONY).collect();
                if random.below(2) == 0 {
                    hand.push(GRASP_OF_AGONY);
                }
                hand.extend([375, 370, 368].into_iter().filter(|_| random.below(6) == 0));
                hand.truncate(6);
                if only == "exchanges"
                    && !(hand.contains(&SYNAPTIC_ARBITRAGE) && [RITUAL_BANISHING, GRASP_OF_AGONY, TEMPEST].iter().any(|id| hand.contains(id)))
                {
                    continue;
                }
                if only == "arrivals" {
                    // Two that come during the turn and then die together, while our General has little health.
                    hand = vec![[370, 370, 375, 368][random.below(4)], TEMPEST, [TEMPEST, GRASP_OF_AGONY][random.below(2)]];
                    puzzle["position"]["players"][0]["health"] = json!(3 + random.below(4));
                    puzzle["position"]["players"][1]["health"] = json!(20);
                    for unit in puzzle["position"]["board"].as_array_mut().unwrap() {
                        unit["dyingWish"] = json!([370, 370, 375, 368][random.below(4)]);
                        unit["health"] = json!(1);
                    }
                }
                puzzle["position"]["players"][0]["hand"] = json!(hand);
                let blades = [0, 1].map(|player| !puzzle["position"]["players"][player]["artifacts"].is_null());
                let board = puzzle["position"]["board"].as_array_mut().unwrap();
                if random.below(4) == 0 && board[0]["id"] != 370 {
                    board[0]["id"] = json!(11206); // Frenzy
                    board[0]["health"] = json!(1);
                }
                let on = |id: u32, player: u32| board.iter().any(|unit| unit["id"] == id && unit["player"] == player);
                let names = [
                    ("our Shadowdancer", on(375, 1)),
                    ("theirs", on(375, 2)),
                    ("our Siren", on(370, 1)),
                    ("their Siren", on(370, 2)),
                    ("Grasp", hand.contains(&GRASP_OF_AGONY)),
                    ("Ritual", hand.contains(&RITUAL_BANISHING)),
                    ("exchange", hand.contains(&SYNAPTIC_ARBITRAGE)),
                    ("Crescendo", hand.contains(&CRESCENDO)),
                    ("silence", hand.contains(&SIPHON_ENERGY) || hand.contains(&CHROMATIC_COLD)),
                    ("our Blade", blades[0]),
                    ("Blade of theirs", blades[1]),
                ];
                let name = names.iter().filter(|(_, is)| *is).map(|(name, _)| *name).collect::<Vec<_>>().join(" + ");
                let parsed: Puzzle = serde_json::from_value(puzzle.clone()).unwrap();
                let start = engine.create_position(&parsed.position, None).unwrap();
                if let Err(why) = Position::read(&engine, &start) {
                    *refused.entry(why).or_default() += 1;
                    continue;
                }
                match random_lines(&engine, &start, n, Duration::from_secs(60), 5, Measure::Nothing) {
                    Ok(found) if found.wrong.is_empty() => *tally.entry(name).or_default() += 1,
                    Ok(found) => wrong.push(format!("{puzzle}\n{name}\n{}", found.wrong.join("\n"))),
                    Err(why) => wrong.push(format!("{puzzle}\n{why}")),
                }
            }
            (tally, refused, wrong)
        };
        let lanes: Vec<_> = (0..threads).map(|n| scope.spawn(move || lane(n))).collect();
        lanes.into_iter().map(|lane| lane.join().unwrap()).collect()
    });
    let (mut tally, mut refused, mut wrong) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new(), Vec::new());
    for (a, b, c) in results {
        a.into_iter().for_each(|(name, count)| *tally.entry(name).or_default() += count);
        b.into_iter().for_each(|(name, count)| *refused.entry(name).or_default() += count);
        wrong.extend(c);
    }
    wrong.iter().take(4).for_each(|wrong| println!("{wrong}\n"));
    println!("refused {refused:?}");
    let with = |has: &[&str]| -> usize { tally.iter().filter(|(names, _)| has.iter().all(|has| names.contains(has))).map(|(_, count)| count).sum() };
    for has in [
        &["our Shadowdancer", "theirs"][..],
        &["our Siren", "their Siren"],
        &["our Siren", "Grasp"],
        &["our Siren", "our Shadowdancer"],
        &["theirs", "Ritual"],
        &["our Siren", "theirs"],
        &["silence", "Grasp"],
        &["silence", "Crescendo"],
        &["our Blade", "our Shadowdancer"],
        &["our Blade", "theirs"],
        &["our Blade", "their Siren"],
        &["Blade of theirs"],
        &["exchange"],
        &["exchange", "Shadowdancer"],
        &["exchange", "Siren"],
        &["exchange", "Grasp"],
        &["exchange", "Crescendo"],
        &["exchange", "silence"],
        &["exchange", "Ritual"],
    ] {
        println!("  the same with {}: {}", has.join(" + "), with(has));
    }
    println!("RESULT {} positions the same, {} different", tally.values().sum::<usize>(), wrong.len());
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words[0] == "model" {
        let n = |place: usize| words[place].parse().unwrap();
        return compare_model(n(1), n(2), n(3), words.get(4).map_or("", |word| word));
    }
    if words[0] == "cards" {
        let n = |place: usize| words[place].parse().unwrap();
        return compare_cards(&words[1], n(2), n(3), n(4), words.get(5).map(|id| id.parse().unwrap()));
    }
    let leaves: &[u32] = if words.get(2).is_some_and(|word| word == "leaves") { &LEFT } else { &[] };
    let args: Vec<u64> = words.iter().take(2).map(|arg| arg.parse().unwrap()).collect();
    let (wanted, seed) = (args[0] as usize, args[1]);
    let mut engine = Engine::from_json(&std::fs::read_to_string("out/duelyst2.json").unwrap()).unwrap();
    use_challenge_rules(&mut engine);
    let (mut done, mut reacted, mut shown) = (0, 0, 0);
    // By the abilities that had something to react to: how many, and how many were wrong.
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut n = seed * 10_000_000;
    while done < wanted {
        n += 1;
        let mut random = Random::new(n);
        let puzzle = position(&mut random, leaves);
        let parsed: Puzzle = serde_json::from_value(puzzle.clone()).unwrap();
        let mut state = engine.create_position(&parsed.position, None).unwrap();
        let start = state.clone();
        // The curses first.
        loop {
            let mut all = orders(&engine, &state, false).unwrap();
            all.retain(|order, _| matches!(order, Order::Play(GRASP_OF_AGONY | CRESCENDO | SYNAPTIC_ARBITRAGE, _)));
            if all.is_empty() {
                break;
            }
            let pick = random.below(all.len());
            state = all.into_values().nth(pick).unwrap().remove(0);
        }
        let now = look(&engine, &start, &state);
        let mut all = orders(&engine, &state, false).unwrap();
        all.retain(|order, _| matches!(order, Order::Play(..) | Order::Attack(..)));
        // A spell as often as an attack.
        let casts = random.below(2) == 0;
        if all.keys().any(|order| matches!(order, Order::Play(..)) == casts) {
            all.retain(|order, _| matches!(order, Order::Play(..)) == casts);
        }
        if all.is_empty() {
            continue;
        }
        let pick = random.below(all.len());
        let (order, after) = all.into_iter().nth(pick).unwrap();
        let Some((stats, end)) = ours(&now, &order) else { continue };
        let after = &after[0];
        done += 1;

        let over = after.status == Status::Over;
        let summary = |end: &End<Plain>| {
            let each = (0..now.units.len()).map(|u| {
                if over && !now.general[u] {
                    return None;
                }
                Some((
                    end.alive[u],
                    if end.alive[u] && !over { [end.hp[u], stats[u].max_hp + end.grown[u][1], stats[u].atk + end.grown[u][0]] } else { [0; 3] },
                ))
            });
            let left = (0..now.units.len()).filter(|&u| now.leaves[u].is_some()).enumerate().map(|(n, u)| {
                let (new, (hp, atk, _)) = (now.units.len() + n, now.leaves[u].as_ref().unwrap());
                if over {
                    return None;
                }
                Some((end.alive[new], if end.alive[new] { [end.hp[new], hp + end.grown[new][1], atk + end.grown[new][0]] } else { [0; 3] }))
            });
            each.chain(left).collect::<Vec<_>>()
        };
        let mine = summary(&end);
        let left = (0..now.units.len()).filter(|&u| now.leaves[u].is_some()).map(|u| {
            if over {
                return None;
            }
            let is_new =
                |&(ix, card): &(Ix, &Card)| card.kind == Kind::Unit && !now.units.contains(&ix) && tile(card.at.x, card.at.y) == Some(now.at[u]);
            let new = after.board_cards().find(is_new).map(|(_, card)| stats_of(&engine.context, card));
            Some((new.is_some(), new.map_or([0; 3], |stats| [stats.hp, stats.max_hp, stats.atk].map(i64::from))))
        });
        let theirs: Vec<_> = (0..now.units.len())
            .map(|u| {
                if over && !now.general[u] {
                    return None;
                }
                let card = after.card(now.units[u]);
                let stats = stats_of(&engine.context, card);
                Some((!card.removed, if !card.removed && !over { [stats.hp, stats.max_hp, stats.atk].map(i64::from) } else { [0; 3] }))
            })
            .chain(left)
            .collect();
        let is_over = |of: &[Option<(bool, [i64; 3])>]| (0..now.units.len()).any(|u| now.general[u] && !of[u].unwrap().0);
        let wrong = mine != theirs || is_over(&mine) != over;

        let deaths = end.died.iter().filter(|&&died| died).count();
        let mut names: Vec<String> = Vec::new();
        for u in 0..now.units.len() {
            let side = if now.mine[u] { "ours" } else { "theirs" };
            for ability in &now.abilities[u] {
                if ability.when == When::Kills {
                    let strikes = |by: usize| matches!(&order, Order::Attack(from, to) if [now.at[u], now.at[by]] == [*from, *to] || [now.at[by], now.at[u]] == [*from, *to]);
                    if (0..now.units.len()).any(|v| end.died[v] && strikes(v)) {
                        names.push(format!("Spectral Blade ({side})"));
                    }
                    continue;
                }
                let reacts = if ability.when == When::Dies { end.died[u] } else { deaths > usize::from(end.died[u]) };
                if reacts {
                    let what = match ability.what[0] {
                        What::HurtTheirGeneral(1) => "Shadowdancer",
                        What::Grow { .. } => "Watcher",
                        What::HurtFriendsAround(_) => "curse",
                        _ => "Siren",
                    };
                    names.push(format!("{what} ({side})"));
                }
            }
        }
        if matches!(&order, Order::Play(RITUAL_BANISHING, tiles) if tiles.len() == 2) {
            names.push("Ritual Banishing".into());
        }
        if matches!(&order, Order::Play(SIPHON_ENERGY | CHROMATIC_COLD, _)) {
            names.push("silence".into());
        }
        if now.exchanged {
            names.push("exchange".into());
        }
        names.sort();
        names.dedup();
        reacted += usize::from(!names.is_empty());
        let entry = tally.entry(names.join(" + ")).or_default();
        entry.0 += 1;
        entry.1 += usize::from(wrong);
        if wrong && shown < 5 {
            shown += 1;
            println!("{puzzle}\n{order:?}, over {over}\n  names {names:?}\n  before {:?}\n  ours   {mine:?}\n  engine {theirs:?}\n", now.hp);
        }
    }
    let wrong: usize = tally.values().map(|entry| entry.1).sum();
    println!("{done} positions, an ability reacted in {reacted}, in {} combinations", tally.len());
    for (names, (count, wrong)) in tally.iter().filter(|(_, entry)| entry.1 > 0) {
        println!("  WRONG {wrong} of {count}: {names}");
    }
    let least =
        |has: &[&str]| -> usize { tally.iter().filter(|(names, _)| has.iter().all(|has| names.contains(has))).map(|(_, entry)| entry.0).sum() };
    println!("our curse, Ritual Banishing and our Shadowdancer: {}", least(&["curse (ours)", "Ritual", "Shadowdancer (ours)"]));
    println!("Shadowdancers on both sides: {}", least(&["Shadowdancer (ours)", "Shadowdancer (theirs)"]));
    println!("a curse and a Siren: {}", least(&["curse", "Siren"]));
    for has in ["curse", "Siren", "Shadowdancer", "Watcher", "Ritual", "silence"] {
        println!("an exchange and {has}: {}", least(&["exchange", has]));
    }
    println!("RESULT {wrong} differences from the engine");
}
