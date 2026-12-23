//! Keywords, under the names players know. The type names are the original engine's.

use crate::names::ModifierType as T;
use crate::types::*;
use std::sync::Arc;

const INFINITE_SPEED: i32 = 14;
const RANGED_REACH: i32 = 13; // on top of the usual 1

fn plain(ty: T) -> Spec {
    Arc::new(ModifierSpec::new(ty))
}
fn with_buffs(ty: T, buffs: &[(Stat, i32)]) -> Spec {
    Arc::new(ModifierSpec { buffs: Some(Buffs::of(buffs)), ..ModifierSpec::new(ty) })
}
pub fn provoke() -> Spec {
    let aura = Aura { to: Side::Enemy, radius: 1, generals: true, grants: vec![plain(T::ModifierProvoked)], ..Aura::default() };
    Arc::new(ModifierSpec { aura: Some(Box::new(aura)), ..ModifierSpec::new(T::ModifierProvoke) })
}
pub fn flying() -> Spec {
    with_buffs(T::ModifierFlying, &[(Stat::Speed, INFINITE_SPEED)])
}
pub fn ranged() -> Spec {
    with_buffs(T::ModifierRanged, &[(Stat::Reach, RANGED_REACH)])
}
pub fn airdrop() -> Spec {
    plain(T::ModifierAirdrop)
}
pub fn rush() -> Spec {
    plain(T::ModifierFirstBlood)
}
pub fn celerity() -> Spec {
    with_buffs(T::ModifierTranscendance, &[(Stat::Attacks, 1), (Stat::Moves, 1)])
}
pub fn forcefield() -> Spec {
    plain(T::ModifierForcefield)
}
pub fn frenzy() -> Spec {
    plain(T::ModifierFrenzy)
}
pub fn blast() -> Spec {
    plain(T::ModifierBlastAttack)
}
pub fn backstab(backstab_bonus: i32) -> Spec {
    Arc::new(ModifierSpec { backstab_bonus, ..ModifierSpec::new(T::ModifierBackstab) })
}
