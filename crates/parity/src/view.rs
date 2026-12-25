//! What a comparison looks at, as one string. The same text as `canonical` makes in `packages/parity/src/recording.ts`
//! of what `view.ts` shows: JSON with sorted keys and without quotes around them.

use duelyst_kernel::names::ModifierType as T;
use duelyst_kernel::queries::{Context, cost_of, creep_damage, stats_of};
use duelyst_kernel::types::*;

/// An object's fields, which can be added in any order.
#[derive(Default)]
struct Fields(Vec<(&'static str, String)>);
impl Fields {
    fn add(&mut self, key: &'static str, value: impl ToString) -> &mut Self {
        self.0.push((key, value.to_string()));
        self
    }
    fn end(&mut self) -> String {
        self.0.sort_unstable_by_key(|&(key, _)| key);
        let fields: Vec<String> = self.0.iter().map(|(key, value)| format!("{key}:{value}")).collect();
        format!("{{{}}}", fields.join(","))
    }
}
pub fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}
pub fn text(text: &str) -> String {
    format!("\"{text}\"")
}
fn or_null(value: Option<String>) -> String {
    value.unwrap_or_else(|| "null".into())
}
/// As JavaScript writes it. Of two shortest texts that are equally close, that takes the even one, and Rust the higher.
fn number(value: f64) -> String {
    if value != 0.0 && value.abs() < 1e-6 {
        let digits = format!("{value:e}").find('e').map_or(0, |e| e.saturating_sub(2));
        return format!("{value:.digits$e}");
    }
    let shortest = value.to_string();
    let digits = shortest.find('.').map_or(0, |point| shortest.len() - point - 1);
    format!("{value:.digits$}")
}
const fn number_of(player: Player) -> u8 {
    player + 1
}

fn position(at: Position) -> String {
    Fields::default().add("x", at.x).add("y", at.y).end()
}
pub fn command(command: &Command) -> String {
    let mut f = Fields::default();
    let ty = match command {
        Command::Mulligan { player, indices } => {
            f.add("player", player).add("indices", list(indices.iter().map(usize::to_string)));
            "mulligan"
        }
        Command::Move { from, to } => {
            f.add("from", position(*from)).add("to", position(*to));
            "move"
        }
        Command::Attack { from, to } => {
            f.add("from", position(*from)).add("to", position(*to));
            "attack"
        }
        Command::Play { hand, at } => {
            f.add("hand", hand).add("at", position(*at));
            "play"
        }
        Command::Spell { at } => {
            f.add("at", position(*at));
            "spell"
        }
        Command::Followup { at } => {
            f.add("at", position(*at));
            "followup"
        }
        Command::CancelFollowup => "cancelFollowup",
        Command::Replace { hand } => {
            f.add("hand", hand);
            "replace"
        }
        Command::EndTurn => "endTurn",
    };
    f.add("type", text(ty)).end()
}
pub fn draw(draw: RandomDraw) -> String {
    Fields::default().add("value", number(draw.value)).add("max", draw.max).add("result", number(draw.result)).end()
}
pub fn value_drawn(draw: RandomDraw) -> String {
    Fields::default().add("value", number(draw.value)).end()
}
pub fn event(event: &GameEvent) -> String {
    let card = |card: Option<CardRef>| {
        or_null(card.map(|card| {
            let mut f = Fields::default();
            f.add("id", card.id);
            if let Some(at) = card.at {
                f.add("x", at.x).add("y", at.y);
            }
            f.end()
        }))
    };
    let mut f = Fields::default();
    f.add("type", text(event.ty.as_str())).add("started", event.started).add("depth", event.depth);
    f.add("parent", or_null(event.parent.map(|ty| text(ty.as_str())))).add("player", number_of(event.player));
    f.add("source", card(event.source)).add("target", card(event.target)).add("to", or_null(event.to.map(position)));
    if let Some(damage) = event.damage {
        f.add("damage", damage);
    }
    if let Some(modifier) = event.modifier {
        f.add("modifier", text(modifier.as_str()));
    }
    f.end()
}

fn modifier(m: &Modifier) -> String {
    let stats = |stats: &[Stat]| list(stats.iter().map(|stat| text(stat.as_str())));
    let mut f = Fields::default();
    f.add("type", text(m.ty.as_str())).add("active", m.active);
    // The original works out this one's when asked, so it isn't among its fields.
    if let Some(buffs) = m.buffs.filter(|_| m.ty != T::ModifierAttackEqualsHealth) {
        let mut by = Fields::default();
        for stat in Stat::ALL {
            if let Some(n) = buffs.get(stat) {
                by.add(stat.as_str(), n);
            }
        }
        f.add("buffs", by.end());
    }
    let follows_health = m.ty == T::ModifierCostEqualGeneralHealth;
    let cost = [Stat::ManaCost];
    let (absolute, fixed) = if follows_health { (&cost[..], &cost[..]) } else { (&m.absolute[..], &m.fixed[..]) };
    for (key, which) in [("attributeBuffsRebased", &m.rebased[..]), ("attributeBuffsAbsolute", absolute), ("attributeBuffsFixed", fixed)] {
        if !which.is_empty() {
            f.add(key, stats(which));
        }
    }
    if let Some(durability) = m.durability {
        f.add("durability", durability);
    }
    let is_label = m.ty.as_str().starts_with("ModifierQuestStatus");
    match m.ty {
        T::ModifierAbsorbDamage if !m.duelyst2 => drop(f.add("canAbsorb", !m.used)),
        T::ModifierCounterIntensifyDescription if m.amount.is_some() => drop(f.add("level", m.amt())),
        T::PlayerModifierManaModifier if m.bonus_mana.is_some() => drop(f.add("bonusMana", m.bonus_mana.unwrap_or(0))),
        _ if is_label => {
            let mut trial = Fields::default();
            trial.add("completed", m.completed);
            if let Some(count) = m.amount.filter(|_| m.ty != T::ModifierQuestStatusSonghai) {
                trial.add("count", count);
            }
            f.add("trial", trial.end());
        }
        _ => {}
    }
    for (key, turns, past) in [("endTurnsLeft", m.duration_end_turn, m.ends), ("startTurnsLeft", m.duration_start_turn, m.starts)] {
        if let Some(turns) = turns.filter(|&turns| turns != 0) {
            f.add(key, turns - past);
        }
    }
    if m.from_aura {
        f.add("fromAura", true);
    }
    f.end()
}
fn modifiers(f: &mut Fields, card: &Card) {
    if !card.modifiers.is_empty() {
        f.add("modifiers", list(card.modifiers.iter().map(modifier)));
    }
}

/// `bare` is for a finished game. The original dismantles that: modifiers go, stats change with them, and event order
/// is lost. That is housekeeping rather than rules.
pub fn state(ctx: &Context, state: &GameState, bare: bool) -> String {
    let held = |card: Option<Ix>| {
        or_null(card.map(|card| {
            let card = state.card(card);
            let mut f = Fields::default();
            f.add("id", card.id);
            if !bare {
                f.add("cost", cost_of(ctx, card));
                modifiers(&mut f, card);
            }
            f.end()
        }))
    };
    let on_board = |card: &Card| {
        let mut f = Fields::default();
        f.add("id", card.id).add("kind", text(card.kind.as_str())).add("x", card.at.x).add("y", card.at.y);
        f.add("owner", or_null(card.owner.map(|owner| number_of(owner).to_string())));
        if !bare {
            modifiers(&mut f, card);
        }
        if matches!(card.kind, Kind::Spell | Kind::Artifact) {
            return f.end();
        }
        if !bare {
            let stats = stats_of(ctx, card);
            f.add("atk", if card.kind == Kind::Tile { creep_damage(state, card) } else { stats.atk });
            f.add("hp", stats.hp).add("maxHp", stats.max_hp).add("speed", stats.speed).add("reach", stats.reach);
            f.add("attacks", stats.attacks).add("moves", stats.moves);
        }
        f.add("damage", card.damage).add("exhausted", card.exhausted);
        f.add("movesMade", card.moves_made).add("attacksMade", card.attacks_made);
        if card.general {
            f.add("general", true);
        }
        f.end()
    };
    let players = state.players.iter().map(|p| {
        let mut f = Fields::default();
        f.add("mana", p.mana).add("maxMana", p.max_mana).add("winner", p.winner).add("spellActive", p.spell_active);
        f.add("spell", held(p.spell)).add("replaced", p.replaces_made);
        f.add("hand", list(p.hand.iter().map(|&card| held(card))));
        f.add("deck", list(p.deck.iter().map(|&card| state.card(card).id.to_string())));
        f.end()
    });
    let mut board: Vec<Ix> = Vec::new();
    let receivers = state.players.iter().flat_map(|p| &p.receivers).chain(&state.neutral_receivers).chain(&state.board);
    for &card in receivers {
        if state.board.contains(&card) && !board.contains(&card) {
            board.push(card);
        }
    }
    if bare {
        board.sort_by_key(|&card| {
            let card = state.card(card);
            format!("{}{}{}", card.kind.as_str(), card.at.x, card.at.y)
        });
    }
    let mut f = Fields::default();
    f.add("status", text(state.status.as_str())).add("turn", state.turn).add("current", number_of(state.current));
    f.add("buffering", state.buffering).add("players", list(players));
    f.add("board", list(board.into_iter().map(|card| on_board(state.card(card)))));
    f.end()
}
