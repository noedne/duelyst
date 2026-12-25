//! Numbers of the rules that no ruleset changes.

use crate::types::Player;

pub const MANA_TILE_ID: u32 = 40001;
pub const EGG: u32 = 411;
pub const D2_EGG: u32 = 469; // Duelyst II's
pub const SHADOW_CREEP: u32 = 40004;
pub const MECHAZ0R_PARTS: i32 = 5;
pub const MECH: u32 = 4;

/// Turns until a player's Bloodbound Spell is ready, given the completed turn count.
/// Player 1 gets it on turns 4, 8 and 12, player 2 on 5, 9 and 13, then every turn.
pub fn turns_until_spell(player: Player, turn: i32, is_current: bool) -> i32 {
    if turn >= 12 {
        return if is_current { 0 } else { 1 };
    }
    let ready = [4, 8, 12].into_iter().map(|t| t + i32::from(player)).find(|&t| turn <= t);
    ready.unwrap_or(turn) - turn
}

/// mulberry32. The whole generator state is one 32-bit integer, kept in the game's state.
pub fn next_random(state: u32) -> (u32, f64) {
    let next = state.wrapping_add(0x6d2b_79f5);
    let mut t = next;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    (next, f64::from(t ^ (t >> 14)) / 4_294_967_296.0)
}
