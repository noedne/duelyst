// Spells. Names and costs are extracted; what the spells do is written here.

import {
  keywords, type Casting, type Effect, type FollowUp, type ModifierSpec, type PoolFilter, type SpellDefinition, type Targets,
} from '../../kernel/src/index.ts';
import { thenClone, thenTeleport } from './abilities.ts';
import { COLLECTIBLE, costsLess } from './pools.ts';
import { HIDDEN, printed } from './printed.ts';

const spell = (id: number, casting: Casting & Pick<SpellDefinition, 'followUp' | 'abilities'>): SpellDefinition => {
  const { name, cost, direct } = printed(id);
  return { kind: 'spell', id, name, cost, ...(direct ? { direct } : {}), ...casting };
};

// ---- Common shapes ----

const ALLY: Targets = { side: 'ally' };
const ENEMY: Targets = { side: 'enemy' };
const ANY_MINION: Targets = { side: 'any' };
const ANY_UNIT: Targets = { side: 'any', generals: true };

const apply = (...modifiers: ModifierSpec[]): Effect => ({ type: 'apply', modifiers });
const damage = (amount: number): Effect => ({ type: 'damage', amount });
const buff = (atk: number, maxHP: number, rest: Partial<ModifierSpec> = {}): ModifierSpec => ({
  type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) }, ...rest,
});
const FURY: ModifierSpec = { type: 'ModifierWraithlingFury', buffs: { atk: 4, maxHP: 4 } };
const THIS_TURN = { durationEndTurn: 1 };
/** An extra card at the end of this turn. */
const DRAW_LATER: Effect = {
  type: 'applyToOwnGeneral', once: true, modifiers: [{ type: 'PlayerModifierCardDrawModifier', extraDraws: 1, durationStartTurn: 1 }],
};
const DRAW: Effect = { type: 'draw', who: 'me' };
const COSTS_NOTHING: ModifierSpec = { type: 'ModifierManaCostChange', buffs: { manaCost: 0 }, absolute: ['manaCost'], fixed: ['manaCost'] };

// ---- Bloodbound Spells ----

const SWORDS = [20307, 20308, 20309, 20310];

export const BLOODBOUND_SPELLS: SpellDefinition[] = [
  // Lyonar
  spell(20174, { targets: { side: 'ally', near: 'general' }, effects: [apply(buff(2, 0))] }), // Roar
  spell(20175, { targets: ANY_MINION, effects: [{ type: 'heal', amount: 3 }] }), // Afterglow
  spell(20301, { targets: 'anywhere', area: 'inFrontOfGeneral', effects: [{ type: 'summon', card: 43 }] }), // Conscript
  // Songhai
  spell(20176, { targets: ALLY, area: 'nowhere', effects: [], followUp: thenTeleport(2) }), // Blink
  spell(20177, { targets: { empty: true, near: 'general' }, effects: [{ type: 'summon', card: 108 }] }), // Arcane Heart
  spell(20302, { // Petal Flurry
    targets: 'anywhere', area: 'nowhere', effects: [{ type: 'randomCard', from: SWORDS, with: [{ type: 'ModifierCannotBeReplaced' }] }],
  }),
  // Vetruvian
  spell(20178, { targets: 'anywhere', area: { randomNearGeneral: 1 }, effects: [{ type: 'summon', card: 225, silent: true }] }), // Iron Shroud
  spell(20179, { // Psionic Strike
    targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'ModifierDoubleDamageToMinions', removable: false, ...THIS_TURN })],
  }),
  spell(20304, { targets: ENEMY, effects: [apply(buff(-2, 0, { durationEndTurn: 2 }))] }), // Descension
  // Abyssian
  spell(20180, { targets: 'anywhere', area: { randomNearGeneral: 2 }, effects: [{ type: 'summon', card: 315, silent: true }] }), // Shadowspawn
  spell(20181, { // Abyssal Scar
    targets: ANY_MINION,
    effects: [damage(1), apply({ type: 'ModifierShadowScar', summon: 40004, removable: false, ...THIS_TURN })],
  }),
  spell(20303, { // Malice
    targets: ALLY,
    effects: [{ type: 'kill' }, { type: 'damageOwnGeneral', amount: 2 }],
    followUp: {
      spell: HIDDEN.summon, targets: { empty: true, near: 'source' }, effects: [{ type: 'summon', card: 346 }],
    },
  }),
  // Magmar
  spell(20182, { targets: 'anywhere', area: 'ownGeneral', effects: [apply(buff(1, 0))] }), // Overload
  spell(20183, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'draw', who: 'both' }] }), // Seeking Eye
  spell(20305, { // Propagate Rage
    targets: { empty: true, near: 'general' },
    effects: [{ type: 'summon', card: 411, with: [{ type: 'ModifierEgg', summon: 442 }] }],
  }),
  // Vanar
  spell(20184, { targets: 'anywhere', area: 'enemiesInGeneralsColumn', effects: [damage(2)] }), // Warbird
  spell(20185, { // Kinetic Surge
    targets: 'anywhere',
    area: 'ownGeneral',
    effects: [
      apply({ type: 'PlayerModifierSummonWatchApplyModifiers', gives: [buff(1, 1)], ...THIS_TURN }),
      { type: 'buffThisTurnsSummons', modifiers: [buff(1, 1)] },
    ],
  }),
  // What Grandmaster Variax turns them into
  spell(20238, { targets: { empty: true }, area: { ownTiles: 40004 }, effects: [{ type: 'summon', card: 332 }] }), // Abyssal Scar: Fiends on all your creep
  spell(20239, { // Shadowspawn
    targets: 'anywhere',
    area: { randomNearGeneral: 2 },
    effects: [{ type: 'summon', card: 315, silent: true, with: [FURY] }, { type: 'applyToAllOf', card: 315, modifier: FURY }],
  }),
  spell(20311, { targets: ALLY, effects: [{ type: 'breakInto', card: 346 }] }), // Malice: Husks
  spell(20306, { targets: { side: 'enemy', near: 'general' }, effects: [apply({ type: 'ModifierStunnedVanar' })] }), // Crystallize
  // What Sunbreaker and Geomancer turn them into
  spell(20247, { targets: 'anywhere', area: { units: { side: 'any', generals: true } }, effects: [damage(2)] }), // Tempest
  spell(20248, { targets: ANY_UNIT, effects: [damage(3)] }), // Phoenix Fire
  // What Trinity Wing gives
  spell(20250, { targets: ANY_UNIT, effects: [damage(2)] }), // Lesson of Power
  spell(20251, { targets: 'anywhere', area: 'ownGeneral', effects: [apply(buff(1, 0))] }), // Lesson of Courage
  spell(20252, { targets: ANY_UNIT, effects: [{ type: 'heal', amount: 3 }] }), // Lesson of Wisdom
];

/** The cards Petal Flurry can give you. */
const SWORD_SPELLS: SpellDefinition[] = [
  spell(20307, { // Murasame: draw an extra card this turn
    targets: 'anywhere', area: 'ownGeneral', effects: [DRAW_LATER],
  }),
  spell(20308, { targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'Modifier', buffs: { speed: 1 }, ...THIS_TURN })] }),
  spell(20309, { targets: ENEMY, area: 'nowhere', effects: [], followUp: thenTeleport(1) }),
  spell(20310, { targets: { side: 'ally', generals: true }, effects: [apply({ ...keywords.backstab(2), ...THIS_TURN })] }),
];

// ---- Core set ----

const allMinions = (side: 'ally' | 'enemy' | 'any', ...effects: Effect[]): Casting => ({
  targets: 'anywhere', area: { units: { side } }, effects,
});

/** Cards of one kind that you hold cost less this turn. */
const cheaper = (by: number, kind: 'unit' | 'spell', rest: Omit<ModifierSpec, 'aura'>, reaches: ('hand' | 'spell')[]): ModifierSpec => ({
  ...rest,
  ...THIS_TURN,
  bonusMana: 0,
  aura: { to: 'allies', radius: 0, generals: false, kind, reaches, grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -by } }] },
});

export const CORE_SPELLS: SpellDefinition[] = [
  // Buffs
  spell(20045, { targets: ALLY, effects: [apply(buff(0, 3))] }), // Auryn Nexus
  spell(20046, { targets: ANY_MINION, effects: [apply(buff(3, -3))] }), // Lasting Judgement
  spell(20047, allMinions('ally', apply(buff(1, 1)))), // War Surge
  spell(20065, { targets: ALLY, effects: [apply(buff(5, 0))] }), // Shadow Reflection
  spell(20071, allMinions('ally', apply(buff(2, 0, THIS_TURN)))), // Soulshatter Pact
  spell(20074, { targets: ALLY, effects: [apply(keywords.PROVOKE, buff(1, 3))] }), // Cosmic Flesh
  spell(20076, { targets: ALLY, effects: [apply(keywords.FLYING, buff(0, 5))] }), // Astral Phasing
  spell(20080, { targets: ANY_UNIT, effects: [apply(buff(3, 0, THIS_TURN))] }), // Saberspine Seal
  spell(20089, { // Wraithling Fury: Wraithlings only
    targets: { side: 'ally', only: [315] }, effects: [apply(FURY)],
  }),
  spell(20095, { targets: ALLY, effects: [apply(buff(1, 1)), DRAW] }), // Scion's First Wish
  spell(20113, { targets: ALLY, effects: [apply(buff(1, 0), keywords.FRENZY)] }), // Diretide Frenzy
  spell(20116, { targets: ALLY, effects: [apply(buff(2, 2))] }), // Greater Fortitude
  spell(20118, { // Bounded Lifeforce: your general becomes 10/10. A dispel can't undo it.
    targets: 'anywhere', area: 'ownGeneral', effects: [apply(buff(10, 10, { rebased: ['atk', 'maxHP'], removable: false }))],
  }),
  spell(20120, { targets: ALLY, effects: [apply({ type: 'ModifierImmuneToSpellsByEnemy' }), DRAW] }), // Aegis Barrier
  spell(20137, { targets: ALLY, effects: [apply(buff(2, 0), { type: 'ModifierImmuneToDamage', ...THIS_TURN })] }), // Boundless Courage
  spell(20153, { ...allMinions('ally', apply(buff(0, 3)), DRAW) }), // Inner Oasis

  spell(20094, { targets: ALLY, effects: [apply({ type: 'ModifierDealDamageWatchKillTarget' })] }), // Deathstrike Seal
  spell(20096, { targets: ALLY, effects: [apply(buff(2, 2), { type: 'ModifierImmuneToDamageByGeneral' })] }), // Scion's Second Wish
  spell(20097, { targets: { side: 'ally', race: 3 }, effects: [apply(buff(3, 3), keywords.FLYING)] }), // Scion's Third Wish: Dervishes only
  spell(20105, { targets: { empty: true }, area: 'inFrontOfEnemies', effects: [{ type: 'summon', card: 217 }] }), // Star's Fury
  spell(20133, { targets: ALLY, effects: [apply({ type: 'ModifierDeathWatchBuffSelf', gives: [buff(2, 2)] })] }), // Deathfire Crescendo

  // Costs
  spell(20085, { // Mana Vortex: your next spell this turn costs 1 less
    targets: 'anywhere', area: 'ownGeneral', effects: [apply(cheaper(1, 'spell', { type: 'PlayerModifierManaModifierSingleUse' }, ['hand', 'spell']))],
  }),
  spell(20112, { // Flash Reincarnation: your next minion costs 2 less and takes 2 damage
    targets: 'anywhere', area: 'ownGeneral', effects: [apply(cheaper(2, 'unit', { type: 'PlayerModifierFlashReincarnation', amount: 2 }, ['hand']))],
  }),

  // Damage and healing
  spell(20044, { targets: 'anywhere', area: { units: { side: 'any', generals: true } }, effects: [damage(2)] }), // Tempest
  spell(20066, { targets: ANY_MINION, effects: [damage(2)] }), // True Strike
  spell(20081, { targets: ANY_UNIT, effects: [damage(3)] }), // Phoenix Fire
  spell(20084, { targets: ANY_UNIT, effects: [damage(8)] }), // Spiral Technique
  spell(20088, allMinions('enemy', damage(1))), // Ghost Lightning
  spell(20141, { targets: ENEMY, effects: [damage(5)] }), // Kage Lightning
  spell(20207, allMinions('enemy', damage(3))), // Frostburn
  spell(20043, { targets: ANY_UNIT, effects: [{ type: 'heal', amount: 5 }] }), // Sundrop Elixir
  spell(20104, { targets: ENEMY, effects: [damage(5), { type: 'healOwnGeneral', amount: 5 }] }), // Circle of Life
  spell(20117, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'heal', amount: 8 }] }), // Earth Sphere

  // Stuns
  spell(20109, { targets: { side: 'enemy', generals: true }, effects: [apply({ type: 'ModifierStunned' })] }), // Beam Shock
  spell(20114, { targets: 'square', area: { units: { side: 'enemy' }, square: true }, effects: [apply({ type: 'ModifierStunned' })] }), // Tremor
  spell(20139, { targets: ANY_MINION, effects: [apply({ type: 'ModifierStunnedVanar' }), damage(1)] }), // Flash Freeze

  // Dispels
  spell(20073, { targets: { side: 'enemy', near: 'general' }, effects: [apply({ type: 'ModifierSilence' })] }), // Siphon Energy
  spell(20064, { targets: 'square', area: 'square', effects: [{ type: 'dispel' }] }), // Sun Bloom

  // Artifacts, decks and hands
  spell(20106, { targets: 'anywhere', area: 'enemyGeneral', effects: [{ type: 'removeArtifacts' }] }), // Artifact Defiler
  spell(20099, { // Rasha's Curse. The artifact goes with the Dervish, unless there is no room for one
    targets: 'anywhere',
    area: 'enemyGeneral',
    effects: [{ type: 'removeRandomArtifact', ifCrowded: true }],
    followUp: {
      spell: HIDDEN.rashasCurse,
      targets: { empty: true, near: 'enemyGeneral' },
      effects: [{ type: 'removeRandomArtifact' }, { type: 'summon', card: 217 }],
    },
  }),
  spell(20100, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawPerMinion' }] }), // Ancestral Divination
  spell(20154, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawUntilFull' }] }), // Rite of the Undervault
  spell(20155, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawKind', kind: 'spell', count: 3 }] }), // Heaven's Eclipse
  spell(20156, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summonFromEnemyDeck' }] }), // Mind Steal
  spell(20160, { targets: ANY_MINION, effects: [{ type: 'returnToHand' }] }), // Hailstone Prison
  spell(20224, { // Riddle, given by Sphynx. You can't replace anything while you have it
    targets: 'anywhere',
    area: 'nowhere',
    effects: [{ type: 'giveOpponent', card: 20224 }],
    abilities: [{
      type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], worksIn: ['hand'], gives: [{ type: 'PlayerModifierCannotReplace' }],
    }],
  }),

  // Removal and control
  spell(20028, { targets: { side: 'enemy', near: 'general' }, effects: [{ type: 'takeControl' }] }), // Dominate Will
  spell(20057, { // Ritual Banishing: destroy a friendly minion to destroy an enemy minion
    targets: ALLY, effects: [{ type: 'kill' }], followUp: { spell: HIDDEN.kill, targets: ENEMY, effects: [{ type: 'kill' }] },
  }),
  spell(20061, { targets: ENEMY, effects: [{ type: 'kill' }, { type: 'summon', card: 315, silent: true }] }), // Dark Transformation
  spell(20077, { targets: { side: 'enemy', near: 'general' }, effects: [{ type: 'kill' }] }), // Entropic Decay

  spell(20087, { targets: ENEMY, effects: [{ type: 'transform', card: 113 }] }), // Onyx Bear Seal

  // Summoning, one tile at a time
  spell(20072, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: 315 }], followUp: thenClone(2) }), // Wraithling Swarm
  spell(20147, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: 523 }], followUp: thenClone(3) }), // Gravity Well
  spell(20148, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: 524 }], followUp: thenClone() }), // Blazing Spines
  spell(20149, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: 525 }], followUp: thenClone(2) }), // Bonechill Barrier
  spell(20063, { targets: ALLY, area: 'nowhere', effects: [], followUp: { ...thenClone(), times: 2 } }), // Fractal Replication

  // Teleports
  spell(20129, { // Juxtaposition: swap any two minions
    targets: { side: 'any', pair: true }, area: 'nowhere', effects: [], followUp: { spell: HIDDEN.swap, targets: ANY_MINION, effects: [{ type: 'swapWithSource' }] },
  }),
  spell(20049, { targets: ENEMY, effects: [damage(1)], followUp: thenTeleport() }), // Daemonic Lure
  spell(20138, { targets: { side: 'enemy', generals: true }, area: 'nowhere', effects: [], followUp: thenTeleport(1) }), // Mesmerize
  spell(20168, { targets: ALLY, effects: [apply(buff(1, 1))], followUp: thenTeleport() }), // Mist Dragon Seal

  // ---- The rest, by what they do ----

  // Readying units and moving them
  spell(20078, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'ready' }] }), // Maelstrom
  spell(20086, { targets: { side: 'ally', maxAtk: 3, notBattlePet: true }, effects: [{ type: 'ready' }] }), // Inner Focus
  spell(20163, { targets: 'anywhere', area: { units: { side: 'ally' }, half: 'theirs' }, effects: [{ type: 'ready' }] }), // Spirit of the Wild
  spell(20167, { targets: { empty: true, within: 2, from: 'general' }, effects: [{ type: 'teleportOwnGeneral' }] }), // Mist Walking
  spell(20161, { targets: { side: 'any', intoFrontOfGeneral: true }, effects: [{ type: 'toFrontOfGeneral' }] }), // Magnetize

  // Damage, some of it with healing
  spell(20052, { // Void Pulse
    targets: 'anywhere',
    area: 'bothGenerals',
    effects: [{ type: 'damage', amount: 2, when: { side: 'enemy' } }, { type: 'heal', amount: 3, when: { side: 'ally' } }],
  }),
  spell(20067, { // Holy Immolation
    targets: ALLY, effects: [{ type: 'heal', amount: 4 }, { type: 'around', side: 'enemy', generals: true, effects: [damage(4)] }],
  }),
  spell(20069, { targets: 'anywhere', area: 'enemyGeneral', effects: [{ type: 'damageByHand' }] }), // Dark Seed
  spell(20082, { // Twin Strike, and an extra card this turn
    targets: { ifTwo: { side: 'enemy' } }, area: { randomEnemies: 2 }, effects: [damage(2), DRAW_LATER],
  }),
  spell(20131, { // Breath of the Unborn
    targets: 'anywhere', area: { units: { side: 'any' } }, effects: [{ type: 'healFully', when: { side: 'ally' } }, { ...damage(2), when: { side: 'enemy' } }],
  }),
  spell(20134, { targets: { occupied: true }, effects: [{ type: 'dispel' }, { ...damage(1), when: { side: 'enemy' } }] }), // Chromatic Cold
  spell(20136, { // Avalanche: everyone on your side of the board
    targets: 'anywhere',
    area: { units: { side: 'any', generals: true }, half: 'mine' },
    effects: [apply({ type: 'ModifierStunnedVanar' }), damage(4)],
  }),
  spell(20151, { // Bone Swarm
    targets: 'anywhere', area: 'enemyGeneral',
    effects: [{ type: 'damage', amount: 2, when: { general: true } }, { type: 'around', when: { general: true }, side: 'enemy', effects: [damage(2)] }],
  }),
  spell(20152, { targets: 'anywhere', area: { units: { side: 'ally' } }, effects: [{ type: 'healFully' }] }), // Fountain of Youth
  spell(20162, { // Kinetic Equilibrium: minions only
    targets: 'middle', area: 'middle', effects: [{ ...damage(2), when: { minion: true } }, { ...apply(buff(2, 0)), when: { side: 'ally', minion: true } }],
  }),
  spell(20165, { targets: ENEMY, effects: [damage(4), { type: 'drawKind', kind: 'unit', race: 5, count: 1 }] }), // Cryogenesis: draws a Vespyr

  // Destroying
  spell(20059, { // Darkfire Sacrifice: your next minion costs 2 less
    targets: ALLY,
    effects: [{ type: 'kill' }, {
      type: 'applyToOwnGeneral',
      modifiers: [{
        type: 'PlayerModifierManaModifierSingleUse',
        bonusMana: 0,
        aura: { to: 'allies', radius: 0, generals: false, kind: 'unit', reaches: ['hand'], grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -2 } }] },
      }],
    }],
  }),
  spell(20090, { targets: ANY_MINION, effects: [{ type: 'martyr' }] }), // Martyrdom
  spell(20122, { targets: 'anywhere', area: { units: { side: 'any', maxAtk: 3 }, byTile: true }, effects: [{ type: 'kill' }] }), // Plasma Storm
  spell(20125, { targets: { side: 'any', weakest: true }, effects: [{ type: 'kill' }] }), // Natural Selection
  spell(20128, { targets: 'anywhere', area: { units: { side: 'any' }, awayFromGenerals: true }, effects: [{ type: 'kill' }] }), // Decimate
  spell(20166, { targets: ALLY, effects: [{ type: 'consume', buff: buff(1, 1) }] }), // Consuming Rebirth

  // Turning units into others, or replacing them
  spell(20121, { // Metamorphosis: until the end of your opponent's turn
    targets: 'anywhere', area: { units: { side: 'enemy' } }, effects: [{ type: 'transform', card: 416, justAsTired: true, turns: 2 }],
  }),
  spell(20144, { targets: ANY_MINION, effects: [{ type: 'transform', card: 520, justAsTired: true }] }), // Aspect of the Ravager
  spell(20145, { // Aspect of the Wyrm
    targets: ANY_MINION,
    effects: [{ type: 'transform', card: 521, justAsTired: true }, { type: 'around', side: 'ally', effects: [apply(keywords.FLYING)] }],
  }),
  spell(20146, { // Aspect of the Mountains
    targets: ANY_MINION,
    effects: [{ type: 'transform', card: 522, justAsTired: true }, { type: 'around', side: 'enemy', effects: [damage(5)] }],
  }),
  spell(20157, { targets: { side: 'any', notSpentEggs: true }, effects: [{ type: 'egg' }] }), // Egg Morph
  spell(20254, { targets: ENEMY, effects: [{ type: 'remove' }, { type: 'summon', card: 217, silent: true }] }), // Blood of Air

  // Summoning
  spell(20050, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'reviveRecent', count: 2 }] }), // Nether Summoning
  spell(20051, { targets: 'square', area: 'square', effects: [{ type: 'summon', card: 40004 }] }), // Shadow Nova

  // Changing one unit
  spell(20062, { // Lionheart Blessing
    targets: ALLY, effects: [apply({ type: 'ModifierBandingDealDamageWatchDrawCard', gives: [{ type: 'ModifierDealDamageWatchDrawCard' }] })],
  }),
  spell(20068, { targets: ANY_MINION, effects: [{ type: 'addHealthToAttack' }] }), // Divine Bond
  spell(20070, { targets: ENEMY, effects: [apply({ type: 'ModifierDyingWishDamageNearbyAllies', amount: 3, removable: false })] }), // Grasp of Agony
  spell(20075, { targets: ANY_MINION, effects: [apply({ type: 'Modifier', buffs: { atk: 0 }, absolute: ['atk'], durationStartTurn: 2 })] }), // Blindscorch
  spell(20093, { // Sand Trap: can't move
    targets: ENEMY, effects: [apply({ type: 'Modifier', buffs: { speed: 0 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] })],
  }),
  spell(20102, { targets: ALLY, effects: [apply(buff(4, 2)), { ...DRAW_LATER, when: { carrying: 'ModifierBackstab' } }] }), // Killing Edge
  spell(20111, { targets: ENEMY, effects: [apply({ type: 'ModifierCannotStrikeback' })] }), // Dampening Wave
  spell(20119, { targets: { side: 'ally', damaged: true }, effects: [apply(buff(2, 4))] }), // Amplification
  spell(20132, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'buffPerArtifact', atk: 2 }] }), // Aurora's Tears
  spell(20135, { // Frostfire: Vespyrs gain health as well
    targets: ALLY, effects: [{ ...apply(buff(3, 3)), when: { race: 5 } }, { ...apply(buff(3, 0)), when: { notRace: 5 } }],
  }),
  spell(20140, { // Mark of Solitude: becomes 5/5 and can't attack generals
    targets: ANY_MINION,
    effects: [apply(buff(5, 5, { absolute: ['atk', 'maxHP'], heals: true, removable: false }), { type: 'ModifierCannotAttackGeneral' })],
  }),
  spell(20150, { targets: ANY_MINION, effects: [{ type: 'swapStats' }] }), // Polarity

  // Helping yourself for a turn
  spell(20115, { targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'PlayerModifierMyDeathwatchDrawCard', ...THIS_TURN })] }), // Dance of Dreams
  spell(20143, { targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'PlayerModifierSpellDamageModifier', amount: 2, ...THIS_TURN })] }), // Eight Gates
  spell(20158, { // Aerial Rift: summon anywhere
    targets: 'anywhere',
    area: 'ownGeneral',
    effects: [apply({
      type: 'PlayerModiferCanSummonAnywhere',
      aura: { to: 'allies', radius: 0, generals: false, kind: 'unit', reaches: ['hand'], grants: [keywords.AIRDROP] },
      ...THIS_TURN,
    }), DRAW],
  }),
];

/** Never in a deck. Follow-ups say what these do each time. */
// ---- Shimzar ----

/** Every Obelysk. The original also names a Duplicator Obelysk, which has no card. */
const OBELYSKS = [214, 215, 216, 230, 242, 243, 253];
const STRUCTURE = 6; // the race
const SHADOW_CREEP = 40004;
const KIN = 427;
const EGG = 411;
const MAGMAR_PETS: PoolFilter = { faction: 5, race: 7, token: false };
const WRAITHLING = 315;
const PET_TOKENS: PoolFilter = { faction: 100, race: 7, token: true };
/** Silverguard Knights beside your general, as many as there are clones to make. */
const cloneNearGeneral = (count: number): FollowUp => ({
  spell: count > 1 ? HIDDEN.cloneNearGeneralTwice : HIDDEN.cloneNearGeneral,
  targets: { empty: true, near: 'general' },
  effects: [{ type: 'cloneSource' }],
  ...(count > 1 ? { then: cloneNearGeneral(count - 1) } : {}),
});

const SHIMZAR_SPELLS: SpellDefinition[] = [
  // Lyonar
  spell(20186, { targets: ALLY, effects: [{ type: 'transform', card: 17, justAsTired: true }] }), // Ironcliffe Heart
  spell(20187, { targets: { side: 'any', awayFromGenerals: true }, effects: [{ type: 'kill' }] }), // Sky Burial
  spell(20188, { targets: ALLY, effects: [apply(buff(2, 4)), { ...DRAW, when: { zeal: true } }] }), // Afterblaze
  spell(20189, allMinions('ally', apply(buff(0, 1)), { // Fighting Spirit, and a Lyonar or token Battle Pet
    type: 'randomFromPool', summonFrom: [{ faction: 1, race: 7, token: false }, PET_TOKENS],
  })),
  spell(20190, { targets: { side: 'enemy', generals: true }, effects: [{ type: 'damageMoreIfHealed', amount: 2, healed: 4 }] }), // Lucent Beam
  spell(20220, { // Sky Phalanx: three Silverguard Knights beside your general
    targets: { empty: true, near: 'general' }, effects: [{ type: 'summon', card: 11 }], followUp: cloneNearGeneral(2),
  }),
  // Songhai
  spell(20191, { targets: ANY_MINION, effects: [damage(2), { type: 'callAllPets' }] }), // Crimson Coil
  spell(20192, { // Shadow Waltz: minions with Backstab in your hand
    targets: 'anywhere', area: 'nowhere',
    effects: [{ type: 'applyToHand', carrying: 'ModifierBackstab', modifiers: [buff(1, 1), { type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }] }],
  }),
  spell(20193, { // Pandamonium: every minion is a Panddo until the end of the turn
    targets: 'anywhere', area: { units: { side: 'any' } }, effects: [{ type: 'transform', card: 113, justAsTired: true, turns: 1 }],
  }),
  spell(20194, { targets: { side: 'ally', maxCost: 2 }, effects: [{ type: 'cloneNearby' }] }), // Mirror Meld
  spell(20217, { // Koan of Horns: every minion in your hand and deck becomes a Gore Horn that costs 3 less
    targets: 'anywhere', area: 'nowhere',
    effects: [{ type: 'replaceMinionsHeld', card: 112, with: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -3 } }] }, DRAW, DRAW, DRAW],
  }),
  // Vetruvian
  spell(20195, { // Astral Flood: three Vetruvian or token Battle Pets in your hand
    targets: 'anywhere', area: 'nowhere',
    effects: [{ type: 'randomFromPool', summonFrom: [{ faction: 3, race: 7, token: false }, PET_TOKENS], count: 3 }],
  }),
  spell(20196, { // Whisper of the Sands: a Wind Dervish beside each of your Obelysks
    targets: 'anywhere', area: 'nowhere', effects: [{ type: 'summonBesideEach', card: 217, beside: OBELYSKS }],
  }),
  spell(20197, { // Psychic Conduit: yours until the end of the turn, and ready
    targets: { side: 'enemy', maxAtk: 2 },
    effects: [apply({ type: 'ModifierEndTurnWatchSwapAllegiance', removable: false, ...THIS_TURN }), { type: 'takeControl' }, { type: 'ready' }],
  }),
  spell(20198, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'reviveDyingWishes' }] }), // Corpse Combustion
  spell(20216, { // Circle of Desiccation: every minion but Structures
    targets: 'anywhere', area: { units: { side: 'any' } }, effects: [{ type: 'kill', when: { notRace: STRUCTURE } }],
  }),
  // Abyssian
  spell(20199, { // Lurking Fear: minions with Dying Wish in your hand and deck cost 1 less
    targets: 'anywhere', area: 'nowhere',
    effects: [{ type: 'applyToHand', carrying: 'dyingWish', alsoDeck: true, modifiers: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }] }],
  }),
  spell(20200, { // Inkhorn Gaze: and an Abyssian or token Battle Pet in your hand if it dies this turn
    targets: ANY_MINION,
    effects: [damage(2), apply({ type: 'ModifierInkhornGaze', summonFrom: [{ faction: 4, race: 7, token: false }, PET_TOKENS], removable: false, ...THIS_TURN })],
  }),
  spell(20201, { targets: ENEMY, effects: [{ type: 'summon', card: SHADOW_CREEP }, DRAW] }), // Sphere of Darkness
  spell(20204, { // Echoing Shriek: every minion that costs 2 or less becomes a Wraithling. The original ignores the two turns it was given.
    targets: 'anywhere', area: { units: { side: 'any', maxCost: 2 } }, effects: [{ type: 'transform', card: WRAITHLING, justAsTired: true }],
  }),
  spell(20205, { targets: ENEMY, effects: [apply(buff(-3, 0)), { type: 'around', side: 'ally', effects: [apply(buff(3, 0))] }] }), // Void Steal
  // Magmar
  spell(20202, allMinions('ally', apply(buff(1, 0)), { // Razor Skin, and a Magmar or token Battle Pet
    type: 'randomFromPool', summonFrom: [MAGMAR_PETS, PET_TOKENS],
  })),
  spell(20203, { targets: ANY_MINION, effects: [{ type: 'damageMoreWithEgg', amount: 2, withEgg: 4 }] }), // Lava Lance
  spell(20206, { // Nature's Confluence: the same Magmar or token Battle Pet on each tile
    targets: 'square', area: 'square', effects: [{ type: 'summonSameFromPool', summonFrom: [MAGMAR_PETS, PET_TOKENS] }],
  }),
  spell(20218, { // Thumping Wave: +5 attack, and a Kin at the end of the turn
    targets: ANY_MINION, effects: [apply(buff(5, 0), { type: 'ModifierRemoveAndReplaceEntity', summon: KIN, ...THIS_TURN })],
  }),
  spell(20219, { // Flaming Stampede: 8 damage to everyone but Eggs
    targets: 'anywhere', area: { units: { side: 'any', generals: true, except: [EGG] } }, effects: [damage(8)],
  }),
  // Vanar
  spell(20208, { targets: { side: 'ally', onEnemyHalf: true }, effects: [apply(buff(5, 5))] }), // Wailing Overdrive
  spell(20211, allMinions('ally', apply(buff(1, 1)), { type: 'teleportToOtherHalf' })), // Lightning Blitz
  spell(20212, { // Winter's Wake: your walls can move, and get +4/+4
    targets: 'anywhere', area: { units: { side: 'ally', carrying: ['ModifierWall'] } }, effects: [{ type: 'freeWall' }, apply(buff(4, 4))],
  }),
  spell(20213, { // Obliterate: as much damage to every enemy as you had shadow creep
    targets: 'anywhere', area: { units: { side: 'enemy', generals: true } }, effects: [{ type: 'damageByOwnCreep', creep: SHADOW_CREEP }],
  }),
];

// ---- Bloodborn and Ancient Bonds ----

const UNLOCKABLE_SPELLS: SpellDefinition[] = [
  // Lyonar
  spell(20232, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'heal', amount: 3 }, DRAW, DRAW, DRAW] }), // Trinity Oath
  spell(20233, { targets: ANY_MINION, area: { plus: 'ownGeneral' }, effects: [damage(4)] }), // Draining Wave
  spell(20249, { targets: ANY_MINION, effects: [apply({ type: 'ModifierDoubleHealthStat' })] }), // Life Coil
  spell(20235, { targets: ALLY, effects: [apply(keywords.FORCEFIELD)] }), // Prism Barrier
  // Songhai
  spell(20231, { targets: ALLY, area: { plus: 'ownGeneral' }, effects: [apply(buff(2, 0, THIS_TURN))] }), // Ethereal Blades
  spell(20240, { targets: ENEMY, area: { plus: 'enemyGeneral' }, effects: [damage(3)] }), // Cobra Strike
  spell(20241, { targets: { side: 'ally', generals: true }, effects: [apply(keywords.backstab(2))] }), // Obscuring Blow
  spell(20256, { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'swapDeckCards' }] }), // Joseki
  // Vetruvian
  spell(20242, { targets: 'anywhere', area: 'nowhere', effects: [DRAW, DRAW] }), // Divine Spark
  spell(20246, { // Stone to Spears: an obelysk can move and attack this turn
    targets: { side: 'ally', only: OBELYSKS }, effects: [apply(buff(3, 0, THIS_TURN), { type: 'ModifierToggleStructure', ...THIS_TURN })],
  }),
  // Abyssian
  spell(20226, { // Aphotic Drain: destroy your minion, and heal your general
    targets: ALLY, area: { plus: 'ownGeneral' }, effects: [{ type: 'kill', when: { minion: true } }, { type: 'heal', amount: 5, when: { general: true } }],
  }),
  spell(20227, { // Necrotic Sphere: every minion next to your general becomes a Wraithling
    targets: 'anywhere',
    area: { units: { side: 'any' }, aroundGeneral: true, byTile: true },
    effects: [{ type: 'kill' }, { type: 'summon', card: WRAITHLING, silent: true }],
  }),
  spell(20243, { targets: { side: 'any', damaged: true }, effects: [{ type: 'kill' }] }), // Punish
  spell(20257, allMinions('ally', { type: 'echo' })), // Blood Echoes: your minions die and come back as the turn ends
  // Magmar
  spell(20245, { // Valknu's Seal: an Egg that hatches into a copy of your general
    targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: EGG, with: [{ type: 'ModifierEgg', summon: 431 }] }],
  }),
  spell(20225, { targets: 'anywhere', area: 'enemyGeneral', effects: [damage(2), { type: 'draw', who: 'opponentThenMe' }] }), // Entropic Gaze
  spell(20234, { // Tectonic Spikes: both draw three, then both generals take 3
    targets: 'anywhere', area: 'nowhere', effects: [...Array(3).fill({ type: 'draw', who: 'both' }), { type: 'damageGenerals', amount: 3 }],
  }),
  // Vanar
  spell(20228, { targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'ModifierImmuneToDamage', durationEndTurn: 2 })] }), // Concealing Shroud
  spell(20229, allMinions('any', apply(buff(1, 1, { absolute: ['atk', 'maxHP'], heals: true, removable: false })))), // Enfeeble
  spell(20237, { targets: ENEMY, effects: [apply({ type: 'ModifierStunnedVanar' }), DRAW] }), // Frigid Corona
  spell(20261, { // Mana Deathgrip: if the minion dies this turn, you gain a mana crystal
    targets: ENEMY,
    effects: [damage(1), apply({ type: 'ModifierDyingWishBonusManaCrystal', affects: ['opponent'], removable: false, ...THIS_TURN })],
  }),
];

// ---- First Watch ----

const HALLOWED_GROUND = 40005;
const PRIMAL_FLOURISH = 40007;
const VESPYR = 5;

const FIRSTWATCH_SPELLS: SpellDefinition[] = [
  spell(20274, { targets: 'square', area: { units: ALLY, square: true }, effects: [apply(buff(2, 2))] }), // Empyreal Congregation
  spell(20255, { targets: ALLY, effects: [{ type: 'kill' }, { type: 'summon', card: 40006, silent: true }] }), // Arid Unmaking
  spell(20262, { targets: 'anywhere', area: 'middleColumn', effects: [{ type: 'summon', card: 40006 }] }), // Cataclysmic Fault
  spell(20279, { targets: 'anywhere', area: { units: { side: 'ally', havingKind: 'ModifierRanged' } }, effects: [{ type: 'ready' }] }), // Bombard
  // Lyonar
  spell(20280, { targets: ALLY, effects: [apply(buff(1, 1)), { type: 'summon', card: HALLOWED_GROUND }] }), // Sanctify
  spell(20281, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'healPerMinion', amount: 2 }] }), // Channeled Breath
  spell(20282, { // Aperion's Claim: destroys every minion in a 3x3 area, leaving Hallowed Ground
    targets: 'middle', area: 'middle', effects: [{ type: 'summon', card: HALLOWED_GROUND, when: { minion: true } }, { type: 'kill', when: { minion: true } }],
  }),
  spell(20285, { targets: { empty: true, on: HALLOWED_GROUND, ifFallen: true }, effects: [{ type: 'revive' }] }), // Vale Ascension
  spell(20287, { // Fortified Assault
    targets: ENEMY, effects: [{ type: 'damagePerTile', tile: HALLOWED_GROUND }, { type: 'summon', card: HALLOWED_GROUND, silent: true }],
  }),
  // Songhai
  spell(20275, { targets: ANY_MINION, effects: [damage(1), DRAW_LATER] }), // Gotatsu
  spell(20283, { targets: { empty: true, behindEnemies: true }, effects: [{ type: 'teleportOwnGeneral' }] }), // Flicker
  // Abyssian
  spell(20269, { // Nethermeld
    targets: { ...ANY_MINION, ifTileFree: SHADOW_CREEP }, area: 'nowhere', effects: [],
    followUp: { spell: HIDDEN.teleportToCreep, targets: { empty: true, on: SHADOW_CREEP, movesSource: true }, effects: [{ type: 'teleportSource' }] },
  }),
  spell(20271, { targets: { ...ENEMY, on: SHADOW_CREEP }, effects: [{ type: 'kill' }] }), // Choking Tendrils
  spell(20272, { // Inkling Surge
    targets: { empty: true, near: 'allies' }, effects: [{ type: 'drawIfInPlay', card: WRAITHLING }, { type: 'summon', card: WRAITHLING }],
  }),
  spell(20273, { targets: { empty: true }, area: 'behindEnemies', effects: [{ type: 'summon', card: WRAITHLING }] }), // Shadowstalk
  spell(20284, { targets: ALLY, effects: [{ type: 'sacrificeForAttack' }] }), // Corporeal Cadence
  // Magmar
  spell(20268, { targets: { occupied: true }, effects: [{ type: 'dispel' }, { ...apply(buff(2, 2)), when: { minion: true } }] }), // Primal Ballast
  spell(20288, { // Vaath's Brutality
    targets: ENEMY, effects: [apply({ type: 'ModifierStunned' }), { type: 'applyToOwnGeneral', modifiers: [buff(1, 0)] }],
  }),
  spell(20291, { targets: 'square', area: 'square', effects: [{ type: 'summon', card: PRIMAL_FLOURISH }] }), // Endure the Beastlands
  // Vanar
  spell(20266, { targets: 'anywhere', area: 'middleColumn', effects: [damage(8)] }), // Glacial Fissure
  spell(20276, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: 544 }], followUp: thenClone(4) }), // Luminous Charge
  spell(20289, { targets: { ...ANY_MINION, race: VESPYR }, effects: [{ type: 'buffPerTribe', race: VESPYR, atk: 2, maxHP: 2 }] }), // Vespyrian Might
  // With rules of their own
  spell(20264, { targets: 'anywhere', area: 'enemyGeneral', effects: [apply({ type: 'ModifierDoomed3' })] }), // Doom
  spell(20286, { // Azure Summoning
    targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'PlayerModifierSummonWatchIfFlyingDrawFlyingMinion', durationEndTurn: 1 })],
  }),
  spell(20290, { targets: 'anywhere', area: 'bothGenerals', effects: [{ type: 'strikePerSpell', amount: 2 }] }), // Firestorm Mantra
  spell(20292, { targets: 'anywhere', effects: [{ type: 'summonHands' }] }), // Evolutionary Apex
  spell(20293, { targets: ANY_MINION, effects: [{ type: 'spreadLikeness' }] }), // Flawless Reflection
  spell(20294, { targets: { ...ENEMY, attackedLastTurn: true }, effects: [damage(8)] }), // Spiral Counter
  spell(20295, { targets: { empty: true }, area: { randomOnTheirSide: 4 }, effects: [{ type: 'summonNext', cards: [511, 505, 510, 510] }] }), // Icebreak Ambush
  spell(20296, { targets: 'anywhere', effects: [{ type: 'growAll', tile: PRIMAL_FLOURISH }] }), // Verdant Fulmination
  spell(20297, { targets: ALLY, effects: [{ type: 'buffPerDamage', atk: 1, maxHP: 1 }] }), // Blood Rage
  spell(20298, { // Blinding Snowstorm
    targets: 'anywhere', area: { units: { side: 'enemy', generals: true } },
    effects: [damage(1), apply({ type: 'Modifier', buffs: { speed: 1 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'], durationEndTurn: 2 })],
  }),
  spell(20299, { targets: ENEMY, effects: [{ type: 'mirages', count: 3 }] }), // Superior Mirage
  spell(20300, { targets: 'anywhere', effects: [{ type: 'stealArtifact' }] }), // Droplift
  spell(20278, { targets: { side: 'enemy', generals: true }, effects: [damage(1)] }), // Boulder Hurl, from Rokadoptera
  spell(20265, { // Reassemble: only obelysks and braziers. Costs 0 in hand
    targets: { side: 'ally', only: [214, 215, 216, 230, 242, 243, 253] },
    effects: [apply(COSTS_NOTHING), { type: 'returnToHand', with: [COSTS_NOTHING] }, DRAW],
  }),
];

const PANDDO = 113;
const URSAPLOMB = 553;
const HEARTSEEKER = 108;
const ABOMINATION = 354;
const EGGS = [411];
/** Until your next turn is over. */
const TWO_TURNS = { durationEndTurn: 2 };

export const WARTECH_SPELLS: SpellDefinition[] = [
  // Lyonar
  spell(20316, { targets: 'square', area: { units: ALLY, square: true }, effects: [apply(keywords.PROVOKE)] }), // Steadfast Formation
  spell(20317, { targets: 'anywhere', effects: [{ type: 'drawPerMinionNearGeneral' }] }), // Fealty
  spell(20318, { // Call to Arms
    targets: 'anywhere', area: 'ownGeneral', effects: [apply({ type: 'ModifierSummonWatchNearbyApplyModifiers', gives: [buff(3, 3)] })],
  }),
  spell(20320, { targets: 'anywhere', area: 'row', effects: [{ type: 'healOrDamage', amount: 3 }] }), // Sunstrike
  spell(20325, { targets: { ...ALLY, damaged: false }, effects: [apply(buff(4, 4))] }), // Invincible
  spell(20332, { targets: 'anywhere', area: 'generalAndNeighbours', effects: [apply({ type: 'ModifierImmuneToDamage', ...THIS_TURN })] }), // Dauntless Advance
  // Songhai
  spell(20314, { targets: { side: 'enemy', generals: true }, effects: [{ type: 'damageAndSplash', amount: 3, splash: 1 }] }), // Thunderbomb
  spell(20323, { // Assassination Protocol
    targets: ALLY,
    effects: [{ type: 'ready' }, apply(
      { type: 'ModifierCannotAttackGeneral', removable: false, ...THIS_TURN }, { type: 'ModifierCannotDamageGenerals', removable: false, ...THIS_TURN },
    )],
  }),
  spell(20326, { targets: { empty: true }, area: 'generalsDiagonals', effects: [{ type: 'summon', card: HEARTSEEKER }] }), // Seeker Squad
  spell(20327, { targets: { ...ENEMY, near: 'general' }, effects: [{ type: 'bamboozle', card: PANDDO }] }), // Bamboozle
  spell(20328, { targets: ALLY, effects: [{ type: 'swapWithGeneral' }] }), // Substitution
  spell(20341, allMinions('ally', apply({ ...keywords.FLYING, ...THIS_TURN }))), // Mass Flight
  // Vetruvian
  spell(20313, { // Kinematic Projection
    targets: ANY_MINION,
    effects: [apply(keywords.BLAST, { type: 'Modifier', buffs: { speed: 0 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] })],
  }),
  spell(20335, { targets: 'anywhere', area: 'ownGeneral', effects: [damage(3), DRAW] }), // Burden of Knowledge
  spell(20336, { targets: ANY_MINION, effects: [{ type: 'healthBecomesAttack' }] }), // Equality Constraint
  spell(20342, { targets: 'anywhere', area: { units: { side: 'enemy', generals: true }, alone: true }, effects: [damage(5)] }), // Lost in the Desert
  spell(20350, { targets: 'anywhere', effects: [{ type: 'shareKeywordsWithGeneral' }] }), // Neurolink
  // Abyssian
  spell(20321, { targets: ENEMY, effects: [apply({ type: 'ModifierOnDyingInfest' })] }), // Infest
  spell(20331, { targets: 'anywhere', effects: [{ type: 'betray' }] }), // Betrayal
  spell(20333, { // Deathmark
    targets: ENEMY, effects: [damage(1), apply({ type: 'ModifierWhenAttackedDestroyThis', removable: false, ...THIS_TURN })],
  }),
  spell(20334, { targets: ALLY, effects: [{ type: 'kill' }, DRAW, DRAW, DRAW] }), // Vellumscry
  spell(20340, allMinions('enemy', apply(buff(-4, 0, TWO_TURNS)))), // Horrific Visage
  spell(20348, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'mergeMinions', card: ABOMINATION }] }), // Abhorrent Unbirth
  // Magmar
  spell(20312, { targets: 'anywhere', effects: [{ type: 'drawIfInPlay', card: EGGS[0]!, count: 2 }] }), // Embryotic Insight
  spell(20319, { targets: { ...ALLY, only: EGGS }, effects: [{ type: 'detonate', amount: 4 }] }), // Pupabomb
  spell(20338, { targets: ENEMY, effects: [{ type: 'damageByHand', unlessNone: true }] }), // Upper Hand
  spell(20339, { // Saurian Finality
    targets: 'anywhere',
    area: 'bothGenerals',
    effects: [
      { type: 'removeManaCrystals', count: 3 },
      { ...apply({ type: 'ModifierStunned' }), when: { side: 'enemy' } },
      { type: 'heal', amount: 10, when: { side: 'ally' } },
      { ...apply(buff(3, 0)), when: { side: 'ally' } },
    ],
  }),
  spell(20344, allMinions('any', { type: 'attackItself' })), // Homeostatic Rebuke
  spell(20346, { targets: ALLY, effects: [{ type: 'addGeneralsAttack' }] }), // Effulgent Infusion
  // Vanar
  spell(20324, { targets: { ...ANY_MINION }, effects: [{ type: 'transform', card: URSAPLOMB, justAsTired: true }] }), // Aspect of the Bear
  spell(20329, { // Essence Sculpt
    targets: { ...ANY_MINION, carrying: ['ModifierStunned', 'ModifierStunnedVanar'] }, effects: [{ type: 'copyToHand' }],
  }),
  spell(20330, { targets: 'notTopOrBottom', area: 'threeInColumn', effects: [{ type: 'summon', card: 518 }] }), // Wintertide
  spell(20337, { targets: { ...ENEMY, havingKind: 'ModifierStunned' }, effects: [{ type: 'kill' }] }), // Shatter
  spell(20343, allMinions('ally', apply({ type: 'ModifierDyingWishRespawnEntity' }))), // Auroraboros
  spell(20347, allMinions('ally', { type: 'doubleBuffs' })), // Crystalline Reinforcement
  // From Dusk Rigger: a part for MECHAZ0R
  spell(20349, {
    targets: 'anywhere',
    area: 'ownGeneral',
    effects: [apply({ type: 'PlayerModifierMechazorBuildProgress', amount: 1 })],
    followUp: {
      spell: HIDDEN.deployMechaz0r,
      needs: 'mechaz0r',
      targets: { empty: true },
      effects: [{ type: 'summon', card: 19001 }, { type: 'applyToOwnGeneral', modifiers: [{ type: 'PlayerModifierMechazorSummoned' }] }],
    },
  }),
];

// ---- Coreshatter ----

/** Every Intensify card shows how much it would do now. */
const INTENSIFY: ModifierSpec[] = [{ type: 'ModifierCounterIntensify' }];
const WIND_DERVISH = 217;
const KATASTROPHOSAURUS = 457;
const BLAZING_SPINES = 524;
const NIGHT_HOWLER = 535;
const PHOENIX_FIRE = 20081;

const CORESHATTER_SPELLS: SpellDefinition[] = [
  // Intensify
  spell(20315, { targets: 'anywhere', effects: [{ type: 'intensifyHealth', health: 2 }], abilities: INTENSIFY }), // Bolster
  spell(20354, { targets: { side: 'enemy', generals: true }, effects: [{ type: 'intensify', as: 'damage', amount: 1 }], abilities: INTENSIFY }), // Knucklestorm
  spell(20356, { targets: 'anywhere', effects: [{ type: 'intensifyCreep', card: SHADOW_CREEP }], abilities: INTENSIFY }), // Painful Pluck
  spell(20357, { targets: 'anywhere', effects: [{ type: 'intensifySummon', card: WIND_DERVISH, count: 2 }], abilities: INTENSIFY }), // Accumulonimbus
  spell(20358, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'intensify', as: 'heal', amount: 3 }], abilities: INTENSIFY }), // Invigoration
  spell(20375, { targets: 'anywhere', effects: [{ type: 'intensifyLure' }], abilities: INTENSIFY }), // Wanderlust
  // From Cloudcaller and Araras Prophet
  spell(20352, { targets: ENEMY, effects: [damage(4)] }), // Lesser Waterball
  spell(20388, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'heal', amount: 1 }, DRAW] }), // Brilliant Plume
  // Lyonar
  spell(20360, allMinions('ally', { type: 'addHealthToAttack' })), // Divine Liturgy
  spell(20361, { targets: ALLY, effects: [{ type: 'healFully' }, { type: 'drawAnother' }] }), // Lifestream
  spell(20366, { // Marching Orders
    targets: 'anywhere',
    area: 'besideGeneral',
    effects: [
      { ...apply(buff(2, 2)), when: { side: 'ally', minion: true } },
      { ...apply({ type: 'ModifierImmuneToSpellsByEnemy' }), when: { side: 'ally', minion: true, zeal: true } },
    ],
  }),
  spell(20384, { targets: { ...ALLY, behindGeneral: true }, effects: [apply(keywords.CELERITY)] }), // Lionize
  spell(20392, { targets: 'anywhere', effects: [{ type: 'reviveWith', ability: 'ModifierProvoke', count: 8 }] }), // Amaranthine Vow
  // Songhai
  spell(20355, { targets: 'anywhere', effects: [{ type: 'copyLastSpell', count: 5 }] }), // Meditate
  spell(20365, { targets: ALLY, effects: [{ type: 'cloneToHand' }] }), // Second Self
  spell(20385, { // Pandatentiary
    targets: { empty: true }, area: { randomNearEnemyGeneral: 8 }, effects: [{ type: 'summon', card: PANDDO, with: [{ type: 'ModifierStartTurnWatchRemoveEntity' }] }],
  }),
  spell(20389, { targets: ANY_UNIT, effects: [{ type: 'putInHand', card: PHOENIX_FIRE }, damage(3)] }), // Phoenix Barrage
  // Vetruvian
  spell(20362, { targets: ENEMY, effects: [apply({ type: 'ModifierStartOpponentsTurnWatchRemoveEntity', removable: false })] }), // Wither
  spell(20363, { targets: 'anywhere', effects: [{ type: 'summonEach', cards: OBELYSKS }] }), // Circle of Fabrication
  spell(20381, { targets: ALLY, effects: [{ type: 'exchange' }] }), // Synaptic Arbitrage
  spell(20386, { targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'remakeArtifact' }] }), // Metalmeld
  spell(20378, { targets: 'anywhere', effects: [{ type: 'drawKind', kind: 'artifact', count: 1 }] }), // Planar Foundry
  // Abyssian
  spell(20367, { targets: 'anywhere', effects: [{ type: 'drawIfTiles', tile: SHADOW_CREEP, atLeast: 3, count: 2 }] }), // Yielding Depths
  spell(20373, { targets: 'anywhere', effects: [{ type: 'stealDeck' }] }), // Unfathomable Rite
  spell(20374, { targets: ENEMY, effects: [{ type: 'drain', tile: SHADOW_CREEP }] }), // Munch
  spell(20376, { targets: 'anywhere', effects: [{ type: 'stealMinion', buff: buff(1, 1) }] }), // Demonic Conversion
  spell(20380, { // Unleash the Evil
    targets: { empty: true, near: 'allies' }, effects: [{ type: 'repeatMinion', whose: 'theirs', with: [keywords.RUSH, keywords.FLYING] }],
  }),
  // Magmar
  spell(20369, { targets: ANY_MINION, effects: [{ type: 'damageAllButOne' }] }), // Deep Impact
  spell(20370, { targets: ANY_MINION, effects: [apply({ type: 'ModifierGrow', gives: [buff(8, 8)] })] }), // Gargantuan Growth
  spell(20382, { targets: { empty: true, near: 'allies' }, effects: [{ type: 'repeatMinion', whose: 'mine', asEgg: true }] }), // Mitotic Induction
  spell(20383, { // Extinction Event
    targets: 'anywhere',
    area: { units: { side: 'ally', only: [EGGS[0]!] } },
    effects: [{ type: 'transform', card: KATASTROPHOSAURUS, with: [{ type: 'ModifierPseudoRush' }] }],
  }),
  spell(20390, { // Bellow
    targets: ALLY, effects: [apply(buff(3, 0)), { type: 'around', side: 'enemy', effects: [apply({ type: 'ModifierStunned' })] }],
  }),
  // Vanar
  spell(20359, { targets: { empty: true }, area: 'edges', effects: [{ type: 'summon', card: BLAZING_SPINES }] }), // Ice Age
  spell(20371, { targets: { ...ALLY, spent: true }, effects: [apply(buff(6, 6))] }), // Cryonic Potential
  spell(20391, { // Endless Hunt
    targets: { empty: true, near: 'allies' }, effects: [{ type: 'summon', card: NIGHT_HOWLER }, { type: 'putInHand', card: 20391 }],
  }),
  spell(20394, { targets: ENEMY, effects: [apply({ type: 'ModifierStunnedVanar' }), { type: 'spreadStun' }] }), // Permafrost
];

// Cards of every set that pick from wide pools.
const FACTION = { songhai: 2, vetruvian: 3, magmar: 5, vanar: 6, neutral: 100 };
const units = (faction: number): PoolFilter => ({ ...COLLECTIBLE, faction, kind: 'unit' });
const RAWR = 11060;

const POOL_SPELLS: SpellDefinition[] = [
  spell(20124, { // Chrysalis Burst: a common, a rare, an epic and a legendary
    targets: { empty: true }, area: { randomAnywhere: 4 }, effects: [{ type: 'eggsHolding', summonFrom: [1, 2, 3, 4].map((rarity) => ({ ...units(FACTION.magmar), rarity })) }],
  }),
  spell(20209, { // Vespyric Call
    targets: 'anywhere',
    effects: [{ type: 'randomFromPool', summonFrom: [{ faction: FACTION.vanar, race: 5, general: false, token: false }], with: [costsLess(1), buff(1, 1)] }],
  }),
  spell(20214, { targets: ANY_MINION, effects: [{ type: 'transformRandomly', summonFrom: [{ race: 7 }], except: RAWR }] }), // Aspect of Shim'Zar
  spell(20244, { // Autarch's Gifts
    targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'equipRandom', summonFrom: [{ faction: FACTION.vetruvian, kind: 'artifact', token: false }], count: 2 }],
  }),
  spell(20258, { // Cascading Rebirth
    targets: ALLY,
    area: 'nowhere',
    effects: [],
    followUp: { spell: HIDDEN.rebirth, targets: { empty: true, near: 'source' }, effects: [{ type: 'rebirth', summonFrom: [{ ...units(FACTION.magmar), mythron: false }] }] },
  }),
  spell(20267, { // Twilight Reiki
    targets: 'anywhere', effects: [{ type: 'randomFromPool', summonFrom: [{ ...units(FACTION.songhai), mythron: false }], count: 3, with: [costsLess(1)] }],
  }),
  spell(20322, { // Monolithic Vision
    targets: 'anywhere', effects: [{ type: 'newHand', summonFrom: [{ ...COLLECTIBLE, faction: FACTION.vetruvian, mythron: false }], count: 6, with: [costsLess(4)] }],
  }),
  spell(20377, { // Kensho Vortex
    targets: 'anywhere',
    area: 'ownGeneral',
    effects: [apply({
      type: 'PlayerModifierSpellWatchHollowVortex', amount: 2, summonFrom: [{ ...COLLECTIBLE, kind: 'unit' }, units(FACTION.neutral)], ...THIS_TURN,
    })],
    abilities: [{ type: 'ModifierSpellWatchAnywhereApplyModifiers', gives: [costsLess(1)] }],
  }),
  spell(20393, { // Aspect of Ego
    targets: ANY_MINION,
    effects: [{ type: 'transformRandomly', summonFrom: [{ kind: 'unit', hidden: false, general: false, mythron: false }], sameCost: true }],
  }),
];

const HIDDEN_SPELLS: SpellDefinition[] = Object.entries(HIDDEN).map(([name, id]) => ({
  kind: 'spell', id, name, cost: 0, targets: 'anywhere', effects: [], ...(printed(id).direct ? { direct: true } : {}),
}));

export const SPELLS: SpellDefinition[] = [...BLOODBOUND_SPELLS, ...SWORD_SPELLS, ...CORE_SPELLS, ...SHIMZAR_SPELLS, ...UNLOCKABLE_SPELLS, ...FIRSTWATCH_SPELLS, ...WARTECH_SPELLS, ...CORESHATTER_SPELLS, ...POOL_SPELLS, ...HIDDEN_SPELLS];
