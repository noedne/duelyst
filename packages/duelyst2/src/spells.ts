// What Duelyst II's spells do. Names, costs and the abilities they give are extracted.

import type { Casting, Effect, FollowUp, ModifierSpec, SpellDefinition, Targets, UnitFilter } from '../../kernel/src/index.ts';
import { thenClone, thenTeleport } from '../../cards/src/abilities.ts';
import { HIDDEN } from '../../cards/src/printed.ts';
import { buff, THIS_TURN } from '../../cards/src/shared.ts';
import { STRUCTURE, VESPYR } from '../../cards/src/ids.ts';
import { EXTRACTED, extracted } from './extracted.ts';

export type Written = Casting & Pick<SpellDefinition, 'followUp' | 'abilities'>;
const SPELLS: Record<number, Written> = {};

const ALLY: Targets = { side: 'ally' };
const ENEMY: Targets = { side: 'enemy' };
const ANY_MINION: Targets = { side: 'any' };
const ANY_UNIT: Targets = { side: 'any', generals: true };
/** Where a minion can come down. */
const SPAWN: Targets = { empty: true, near: 'allies' };

const GENERALS = EXTRACTED.filter((card) => card.general).map((card) => card.id);
const RECRUIT = 80;
const PANDDO = 167;
const WIND_DERVISH = 274;
const WRAITHLING = 372;
const FOX = 586;
const AZURE_DRAKE = 587;
const SEISMIC_ELEMENTAL = 588;
const SHADOW_CREEP = 40019;

const apply = (...modifiers: ModifierSpec[]): Effect => ({ type: 'apply', modifiers });
/** Gives what the card says. */
const own = (id: number): Effect => {
  const { applies, lacks, name } = extracted(id);
  if (!applies && !lacks) throw new Error(`${name} gives nothing`);
  return apply(...applies ?? []); // one that lacks something isn't among the cards yet
};
const damage = (amount: number): Effect => ({ type: 'damage', amount });
const heal = (amount: number): Effect => ({ type: 'heal', amount });
const KILL: Effect = { type: 'kill' };
const DRAW: Effect = { type: 'draw', who: 'me' };
const DRAW_LATER: Effect = { type: 'applyToOwnGeneral', modifiers: [{ type: 'PlayerModifierCardDrawModifier', extraDraws: 1, durationStartTurn: 1 }] };
/** Into one that is as tired as it was. */
const become = (card: number): Effect => ({ type: 'transform', card, justAsTired: true });
/** Duelyst II says how tired it was a second time for most of these. */
const becomeTwice = (card: number, turns?: number): Effect => ({ type: 'transform', card, justAsTired: true, tiredTwice: true, ...(turns ? { turns } : {}) });

const onGeneral = (...effects: Effect[]): Written => ({ targets: 'anywhere', area: 'ownGeneral', effects });
const all = (units: UnitFilter, ...effects: Effect[]): Written => ({ targets: 'anywhere', area: { units }, effects });

// ---- Buffs ----
const TO: [Targets, ...number[]][] = [
  [ALLY, 20422, 20432, 20438, 20441],
  [ANY_MINION, 20407, 20440, 20442, 20443, 20457, 20462, 20469, 20470, 20475, 20477, 20480, 20500, 20577],
  [ANY_UNIT, 20414, 20421, 20498],
];
for (const [targets, ...ids] of TO) for (const id of ids) SPELLS[id] = { targets, effects: [own(id)] };
Object.assign(SPELLS[20457]!, { targets: { side: 'any', only: [WRAITHLING] } }); // Wraithling Fury
for (const id of [20447, 20448]) SPELLS[id] = { targets: ANY_MINION, effects: [own(id), DRAW] }; // Sand Trap, Scion's First Wish
for (const id of [20408, 20471]) SPELLS[id] = all({ side: 'ally' }, own(id)); // War Surge, Soulshatter Pact
SPELLS[20066] = { targets: ANY_MINION, effects: [damage(2)] }; // True Strike
SPELLS[20456] = all({ side: 'ally' }, own(20456), DRAW); // Inner Oasis
SPELLS[20534] = all({ side: 'any' }, own(20534)); // Drain Morale
for (const id of [20426, 20428, 20450, 20482, 270300]) SPELLS[id] = onGeneral(own(id));
SPELLS[20527] = onGeneral(own(20527), DRAW); // Brainstorm
SPELLS[20422]!.followUp = thenTeleport(); // Mist Dragon Seal
SPELLS[20438]!.effects.push({ ...DRAW_LATER, when: { carrying: 'ModifierBackstab' } }); // Killing Edge
SPELLS[20478] = { targets: 'square', area: { units: { side: 'enemy', generals: true }, square: true }, effects: [own(20478)] }; // Tremor

Object.assign(SPELLS, {
  20444: onGeneral({ type: 'buffPerArtifact', atk: 2 }), // Aurora's Tears
  20496: { // Frostfire
    targets: ANY_MINION, effects: [{ ...apply(buff(3, 3)), when: { race: VESPYR } }, { ...apply(buff(3)), when: { notRace: VESPYR } }],
  },
  20531: { targets: ANY_MINION, effects: [{ type: 'buffPerDamage', atk: 1, maxHP: 1 }] }, // Blood Rage
  20543: { targets: ANY_MINION, effects: [{ type: 'healthBecomesAttack' }] }, // Equality Constraint
  20545: { targets: ENEMY, effects: [own(20545), { type: 'around', side: 'ally', effects: [apply(buff(3))] }] }, // Void Steal

  // ---- Damage and healing ----
  20404: { targets: ANY_UNIT, effects: [heal(5)] }, // Sundrop Elixir
  20405: all({ side: 'any', generals: true }, damage(2)), // Tempest
  20412: { targets: ANY_MINION, effects: [damage(2)] }, // True Strike
  20413: { targets: ANY_MINION, effects: [damage(5), { type: 'healOwnGeneral', amount: 5 }] }, // Circle of Life
  20415: { targets: ALLY, effects: [heal(4), { type: 'around', side: 'enemy', generals: true, effects: [damage(4)] }] }, // Holy Immolation
  20423: { targets: ANY_UNIT, effects: [damage(3)] }, // Phoenix Fire
  20424: { targets: ANY_MINION, effects: [damage(6)] }, // Kage Lightning
  20427: { targets: ANY_UNIT, effects: [damage(8)] }, // Spiral Technique
  20431: all({ side: 'enemy' }, damage(1)), // Ghost Lightning
  20449: onGeneral(heal(2), DRAW, DRAW), // Scion's Second Wish
  20454: { // Bone Swarm
    targets: 'anywhere', area: 'enemyGeneral',
    effects: [{ ...damage(2), when: { general: true } }, { type: 'around', when: { general: true }, side: 'enemy', effects: [damage(2)] }],
  },
  20458: { targets: ENEMY, effects: [damage(1)], followUp: thenTeleport() }, // Daemonic Lure
  20463: { // Breath of the Unborn
    targets: 'anywhere', area: { units: { side: 'any' } }, effects: [{ type: 'healFully', when: { side: 'ally' } }, { ...damage(2), when: { side: 'enemy' } }],
  },
  20481: onGeneral(heal(9)), // Earth Sphere
  20494: { targets: { occupied: true }, effects: [{ type: 'dispel' }, { ...damage(2), when: { side: 'enemy' } }] }, // Chromatic Cold
  20495: { targets: ANY_MINION, effects: [own(20495), damage(1)] }, // Flash Freeze
  20497: { targets: 'anywhere', area: { units: { side: 'any', generals: true }, half: 'mine' }, effects: [own(20497), damage(4)] }, // Avalanche
  20507: { targets: ANY_MINION, effects: [damage(4), { type: 'drawKind', kind: 'unit', race: VESPYR, count: 1 }] }, // Cryogenesis

  // ---- Dispels, removal and control ----
  20411: { targets: 'square', area: 'square', effects: [{ type: 'dispel' }] }, // Sun Bloom
  20409: { targets: ANY_MINION, effects: [{ type: 'martyr' }] }, // Martyrdom
  20420: { targets: 'anywhere', area: { units: { side: 'any' }, awayFromGenerals: true }, effects: [KILL] }, // Decimate
  20439: { targets: { side: 'enemy', near: 'general' }, effects: [{ type: 'takeControl' }] }, // Dominate Will
  20465: { // Darkfire Sacrifice
    targets: ALLY,
    effects: [KILL, {
      type: 'applyToOwnGeneral',
      modifiers: [{
        type: 'PlayerModifierManaModifierSingleUse',
        bonusMana: 0,
        aura: { to: 'allies', radius: 0, generals: false, kind: 'unit', reaches: ['hand'], grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -2 } }] },
      }],
    }],
  },
  20466: { targets: ALLY, effects: [KILL], followUp: { spell: HIDDEN.kill, targets: ENEMY, effects: [KILL] } }, // Ritual Banishing
  20467: { targets: ANY_MINION, effects: [KILL, { type: 'summon', card: WRAITHLING, silent: true }] }, // Dark Transformation
  20473: { targets: ALLY, effects: [{ type: 'consume', buff: buff(1, 1) }] }, // Consuming Rebirth
  20485: { targets: 'middle', area: { units: { side: 'any', maxAtk: 3 }, block: true }, effects: [KILL] }, // Plasma Storm
  20487: { targets: { side: 'any', weakest: true }, effects: [KILL] }, // Natural Selection
  20505: { targets: ANY_MINION, effects: [{ type: 'returnToHand' }] }, // Hailstone Prison
  20544: { targets: ALLY, effects: [{ type: 'exchange' }] }, // Synaptic Arbitrage

  // ---- Transforms ----
  20430: { targets: ANY_MINION, effects: [become(PANDDO)] }, // Onyx Bear Seal
  20501: { targets: ANY_MINION, effects: [becomeTwice(FOX)] }, // Aspect of the Fox
  20503: { targets: ANY_MINION, effects: [becomeTwice(SEISMIC_ELEMENTAL), { type: 'around', side: 'enemy', effects: [damage(5)] }] }, // Aspect of the Mountains
  20542: all({ side: 'any' }, becomeTwice(PANDDO, 1)), // Pandamonium

  // ---- Readying and moving ----
  20429: { // Assassination Protocol
    targets: ALLY, effects: [{ type: 'ready' }, apply({ type: 'ModifierCannotDamageGenerals', removable: false, ...THIS_TURN })],
  },
  20419: { targets: { side: 'any', intoFrontOfGeneral: true }, effects: [{ type: 'toFrontOfGeneral' }] }, // Magnetize
  20437: { targets: { empty: true, within: 2, from: 'general' }, effects: [{ type: 'teleportOwnGeneral' }] }, // Mist Walking
  20506: { targets: 'anywhere', area: { units: { side: 'ally', generals: true }, half: 'theirs' }, effects: [{ type: 'ready' }] }, // Spirit of the Wild
  20521: { targets: ALLY, area: 'nowhere', effects: [], followUp: thenTeleport(2) }, // Blink
  20553: { targets: { side: 'ally', maxAtk: 3, notBattlePet: true }, effects: [{ type: 'ready' }] }, // Inner Focus

  // ---- Summoning ----
  20453: { targets: { empty: true }, area: 'inFrontOfEnemies', effects: [{ type: 'summon', card: WIND_DERVISH }] }, // Stars' Fury
  20460: { targets: 'square', area: 'square', effects: [{ type: 'summon', card: SHADOW_CREEP }] }, // Shadow Nova
  20472: { targets: SPAWN, effects: [{ type: 'summon', card: WRAITHLING }], followUp: thenClone(2) }, // Wraithling Swarm
  20474: { targets: ALLY, area: 'nowhere', effects: [], followUp: { ...thenClone(), times: 2 } }, // Fractal Replication
  20491: { targets: SPAWN, effects: [{ type: 'summon', card: 591 }], followUp: thenClone(2) }, // Bonechill Barrier
  20492: { targets: SPAWN, effects: [{ type: 'summon', card: 589 }], followUp: thenClone(3) }, // Gravity Well
  20493: { targets: SPAWN, effects: [{ type: 'summon', card: 590 }], followUp: thenClone() }, // Blazing Spines
  20536: { targets: SPAWN, effects: [{ type: 'summon', card: 600 }], followUp: thenClone() }, // Memento Maker's Card
  20533: { targets: 'anywhere', effects: [{ type: 'summon', card: SHADOW_CREEP }] }, // Sphere of Darkness
  270302: { targets: 'anywhere', area: 'middleColumn', effects: [{ type: 'summon', card: 40006 }] }, // Cataclysmic Fault

  // ---- Cards and artifacts ----
  20418: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'copyLastSpell', count: 1, orThis: true }, DRAW] }, // Aerial Rift
  20436: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawKind', kind: 'spell', count: 3 }] }, // Heaven's Eclipse
  20451: { // Rasha's Curse
    targets: 'anywhere',
    area: 'enemyGeneral',
    effects: [{ type: 'removeRandomArtifact', ifCrowded: true }],
    followUp: {
      spell: HIDDEN.rashasCurse,
      targets: { empty: true, near: 'enemyGeneral' },
      effects: [{ type: 'removeRandomArtifact' }, { type: 'summon', card: WIND_DERVISH }],
    },
  },
  20464: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawUntilFull' }] }, // Rite of the Undervault
  20523: { targets: 'anywhere', area: 'enemyGeneral', effects: [{ type: 'removeArtifacts' }] }, // Artifact Defiler
  270303: { targets: 'anywhere', effects: [{ type: 'stealDeck' }] }, // Unfathomable Rite

  // ---- From the trial ----
  20406: { targets: ANY_MINION, effects: [own(20406)] }, // Auryn Nexus
  20410: { targets: ALLY, effects: [own(20410)] }, // Lionheart Blessing
  20435: { targets: ANY_MINION, effects: [damage(1), DRAW_LATER] }, // Gotatsu
  20468: { targets: 'anywhere', area: 'enemyGeneral', effects: [{ type: 'damageByHand' }] }, // Dark Seed
  20476: onGeneral(own(20476)), // Flash Reincarnation
  20484: all({ side: 'enemy' }, becomeTwice(474, 2)), // Metamorphosis
  20504: { targets: ANY_MINION, effects: [{ type: 'swapStats' }] }, // Polarity
} satisfies Record<number, Written>);

Object.assign(SPELLS, {
  20402: { targets: ALLY, effects: [heal(2)] }, // Afterglow
  20416: { targets: ANY_MINION, effects: [own(20416)] }, // Divine Bond
  20417: { targets: ALLY, effects: [own(20417)] }, // Aegis Barrier
  20425: { // Twin Strike
    targets: { side: 'enemy', pair: true }, area: 'nowhere', effects: [{ ...DRAW_LATER, once: true }],
    followUp: { spell: 20511, targets: ENEMY, effects: [{ type: 'damageWithSource', amount: 2 }] },
  },
  20511: { targets: ENEMY, effects: [] }, // its second choice
  20433: onGeneral(own(20433)), // Ancestral Divination
  20434: { // Juxtaposition
    targets: { side: 'any', pairOfSide: true }, area: 'nowhere', effects: [],
    followUp: { spell: HIDDEN.swap, targets: { side: 'any', sideOfSource: true }, effects: [{ type: 'swapWithSource' }] },
  },
  20445: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'killInGeneralsRow' }] }, // Entropic Decay
  20446: { targets: 'anywhere', area: 'summonedLately', effects: [KILL, { type: 'endTurn' }] }, // Time Maelstrom
  20455: { targets: ANY_MINION, effects: [{ type: 'renew' }] }, // Fountain of Youth
  20459: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'reviveRecent', count: 8, thisTurn: true }] }, // Nether Summoning
  20461: { targets: ANY_UNIT, effects: [damage(1), { type: 'healOwnGeneral', amount: 2 }] }, // Void Pulse
  20479: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'dispelAroundGeneral' }] }, // Mana Burn
  20483: { targets: ANY_MINION, effects: [own(20483), { type: 'growNow' }] }, // Amplification
  20486: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'eggsBehindAllies' }] }, // Chrysalis Burst
  20488: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'copyEnemyHand' }] }, // Mind Steal
  20489: { targets: { side: 'any', notSpentD2Eggs: true }, effects: [{ type: 'eggOrHatch', mana: 2 }] }, // Egg Morph
  20490: { // Kinetic Equilibrium
    targets: 'middle', area: 'middle', effects: [{ ...damage(2), when: { minion: true } }, { ...own(20490), when: { side: 'ally', minion: true } }],
  },
  20499: { // Mesmerize
    targets: 'anywhere', area: { units: { side: 'enemy' }, column: true }, effects: [damage(3), own(20499)],
  },
  20502: { targets: ANY_MINION, effects: [{ type: 'transform', card: AZURE_DRAKE, justAsTired: true, tiredTwice: true, keepsCopy: true }] }, // Aspect of the Wyrm
  20509: { targets: 'anywhere', area: { units: { side: 'ally', race: VESPYR } }, effects: [becomeTwice(575, 2)] }, // from Draugar Lord
  20568: { targets: 'anywhere', effects: [apply(buff(2, 3))] }, // what Spineback is on a minion
  20522: { // Backstep
    targets: ALLY, effects: [{ type: 'putInHand', card: 20521 }, { type: 'toBehindGeneral' }],
  },
  20524: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'alliesDamageNearby', amount: 1 }] }, // Bluster
  20525: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'equipOpponent', card: 30124 }] }, // New Moon Hex
  20528: { // Eonbound Phalanx
    targets: { empty: true }, area: 'column', effects: [{ type: 'summon', card: RECRUIT, with: extracted(20528).summonsWith ?? [] }],
  },
  20529: all({ side: 'any' }, damage(5)), // Cataclysm
  20530: onGeneral({ type: 'healOwnGeneral', amount: 2 }, { type: 'toDeck' }, apply(buff(1, 0, THIS_TURN))), // Immortal Resolve
  20548: { targets: { side: 'ally', notRace: STRUCTURE }, effects: [{ type: 'damageMinionsByHealth' }] }, // Penance
  20549: { // Counterpoise
    targets: ANY_MINION, effects: [own(20549)],
    followUp: { spell: HIDDEN.applyModifiers, targets: { side: 'any', again: true }, effects: [apply(buff(2, -2))] },
  },
  20551: { // Predation
    targets: { side: 'ally', generals: true }, area: 'nowhere', effects: [],
    followUp: { spell: HIDDEN.fight, targets: { side: 'enemy', near: 'source' }, effects: [{ type: 'fight' }] },
  },
  20552: all({ side: 'ally', tokenOr: 'ModifierTransformed' }, own(20552)), // Solidify
  20557: { targets: 'middle', area: 'nowhere', effects: [{ type: 'rotateAround', damage: 1 }] }, // Firewhirl
  270301: { targets: 'anywhere', area: 'bothGenerals', effects: [{ type: 'strikePerSpell', amount: 2 }] }, // Firestorm Mantra
  270304: { // Saurian Finality
    targets: 'anywhere',
    area: 'bothGenerals',
    effects: [
      { type: 'removeManaCrystals', count: 3 },
      { ...apply({ type: 'ModifierStunned' }), when: { side: 'enemy' } },
      { ...heal(10), when: { side: 'ally' } },
      { ...apply(buff(3)), when: { side: 'ally' } },
    ],
  },
  270305: { targets: ANY_MINION, effects: [{ type: 'spreadLikeness' }] }, // Flawless Reflection
  310610: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'pushEnemies' }] }, // Wanderlust
} satisfies Record<number, Written>);

// Dark Bargain, and what it casts
const BARGAIN: Casting = { targets: 'bargain', area: 'nowhere', effects: [{ type: 'bargain', spells: [20559, 20560, 20561], cost: 20556 }] };
Object.assign(SPELLS, {
  20556: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'destroyFirstInHand' }] },
  20558: { ...BARGAIN, followUp: { ...BARGAIN, spell: 20558, then: { ...BARGAIN, spell: 20558 } } },
  20559: { targets: 'anywhere', area: 'nowhere', effects: [{ type: 'summonAboveAndBelow', card: WRAITHLING }] },
  20560: { targets: ENEMY, effects: [damage(3)] },
  20561: { targets: { side: 'ally', generals: true, only: GENERALS }, effects: [heal(4)] },
} satisfies Record<number, Written>);

export { SPELLS };

SPELLS[20550] = { // Malice, from Skinsolder Amulet
  targets: ALLY, effects: [KILL, { type: 'damageOwnGeneral', amount: 2 }],
  followUp: { spell: HIDDEN.summon, targets: { empty: true, near: 'source' }, effects: [{ type: 'summon', card: 392 }] },
};

// Syzygy
SPELLS[20441]!.followUp = {
  spell: HIDDEN.applyModifiers, targets: ALLY, effects: [apply(buff(0, 3))],
  then: { spell: HIDDEN.applyModifiers, targets: ALLY, effects: [apply({ type: 'ModifierBlastAttack', ...THIS_TURN })] },
};

// ---- Second choices of minions ----

const nearby = (side: 'ally' | 'enemy' | 'any', ...modifiers: ModifierSpec[]): FollowUp => ({
  spell: HIDDEN.applyModifiers, targets: { side, near: 'source' }, effects: [apply(...modifiers)],
});
const DERVISH = 3;

/** A tile that is nobody's next to the source, and then another that isn't in the same place. */
const aura = (card: number, then?: FollowUp): FollowUp => ({
  spell: HIDDEN.summonNeutral, targets: { anyTile: true, near: 'source', notChosen: true }, effects: [{ type: 'summon', card, neutral: true }], sameSource: true,
  ...(then ? { then } : {}),
});

export const SECOND_CHOICES: Record<number, FollowUp> = {
  65: nearby('any', buff(2, -2)), // Arclyte Sentinel
  268: { spell: HIDDEN.dunecaster, targets: { side: 'any', race: DERVISH }, effects: [apply(buff(2, 2)), { type: 'removeAbility', ability: 'ModifierEphemeral', from: WIND_DERVISH }] }, // Dunecaster
  269: thenClone(), // Orb Weaver
  275: nearby('any', buff(-2, 0, { durationEndTurn: 2 })), // Imperial Mechanyst
  276: { spell: HIDDEN.copyTarget, targets: ANY_MINION, effects: [{ type: 'sourceBecomesCopy' }] }, // Mirage Master
  468: nearby('any', buff(2, 2)), // Primordial Gazer
  583: { spell: HIDDEN.swap, targets: ANY_MINION, effects: [{ type: 'swapWithSource' }] }, // Hearth-Sister
  592: nearby('any', { type: 'ModifierStunnedVanar' }), // Arctic Displacer
  11165: { spell: HIDDEN.repulsion, targets: { side: 'enemy', near: 'source' }, effects: [], then: thenTeleport() }, // Repulsor Beast
  11169: { spell: HIDDEN.dispel, targets: { anyTile: true, near: 'source' }, effects: [{ type: 'dispel' }] }, // Ephemeral Shroud
  11209: { spell: HIDDEN.teleportGeneral, targets: { empty: true, within: 3, from: 'general' }, effects: [{ type: 'teleportOwnGeneral' }] }, // Silhouette Tracer
  11217: { spell: HIDDEN.damage, targets: ANY_UNIT, effects: [damage(1)] }, // Bloodtear Alchemist
  11245: { spell: HIDDEN.heal, targets: ANY_UNIT, effects: [heal(2)] }, // Healing Mystic
  11295: { spell: HIDDEN.damage, needs: 'spell', targets: ANY_UNIT, effects: [damage(2)] }, // Owlbeast Prophet
  288: { spell: 20564, targets: ANY_MINION, effects: [{ type: 'swallow' }] }, // Soulstone Obelysk
  374: { spell: 20565, targets: { empty: true, near: 'source' }, effects: [{ type: 'summon', card: WRAITHLING, silent: true }] }, // Gloomchaser
  376: { spell: 20546, targets: { side: 'any', maxCost: 3, near: 'source' }, effects: [KILL] }, // Nightsorrow Assassin
  383: { spell: 20526, targets: { side: 'ally', near: 'source' }, effects: [KILL, DRAW, DRAW] }, // Soul-Scythe
  482: { // Progenitor
    spell: 20537, targets: { empty: true, near: 'general' }, effects: [{ type: 'summon', card: 469, with: [{ type: 'ModifierD2Egg', summon: 470 }] }],
  },
  484: { spell: 20539, targets: { side: 'ally', generals: true }, effects: [{ type: 'takeTurn' }] }, // Generation Scribe
  11243: { // Maw
    spell: 20510, targets: { side: 'ally', generals: true, near: 'source' }, effects: [damage(2), { type: 'applyToSource', modifiers: [buff(2)] }],
  },
  11247: { spell: HIDDEN.cloneSource, targets: { empty: true }, effects: [{ type: 'cloneSource' }], times: 2 }, // Ash Mephyt
  11258: { // Zen'Rui, the Blightspawned
    spell: 20538, targets: { side: 'enemy', maxAtk: 2, near: 'source' },
    effects: [{ type: 'comeBackAsMine', with: [{ type: 'Modifier', buffs: { atk: 2, maxHP: 2 }, absolute: ['atk', 'maxHP'], heals: true, removable: false }] }],
  },
  11274: { // Keeper of the Vale
    spell: 20508, targets: ALLY,
    effects: [{ type: 'copyToHand', with: [
      { type: 'Modifier', buffs: { atk: 1, maxHP: 1 }, absolute: ['atk', 'maxHP'], removable: false },
      { type: 'ModifierManaCostChange', buffs: { manaCost: 1 }, absolute: ['manaCost'], removable: false },
    ] }],
  },
  11303: aura(40016, aura(40018, aura(40017))), // Slothguard Letharus
};

for (const { spell } of Object.values(SECOND_CHOICES)) if (!Object.values<number>(HIDDEN).includes(spell)) SPELLS[spell] = { targets: 'anywhere', area: 'nowhere', effects: [] };
