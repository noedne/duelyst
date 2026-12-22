// Units with abilities. Printed stats are extracted; what the cards do is written here.

import {
  keywords, type CardDefinition, type FollowUp, type ModifierSpec, type UnitDefinition,
} from '../../kernel/src/index.ts';
import { HIDDEN, printed } from './printed.ts';

export function unit(id: number, extra: Pick<UnitDefinition, 'abilities' | 'followUp' | 'notOpeningGambit'>): UnitDefinition {
  const { name, cost, atk, hp, speed, reach, race, token } = printed(id);
  if (atk === undefined || hp === undefined) throw new Error(`${name} is not a unit`);
  return { id, name, cost, atk, hp, speed: speed!, reach: reach!, ...(race ? { race } : {}), ...(token ? { token } : {}), ...extra };
}

export const buffNearby = (side: 'ally' | 'any', buff: Omit<ModifierSpec, 'type'>): FollowUp => ({
  spell: HIDDEN.applyModifiers,
  targets: { side, near: 'source' },
  effects: [{ type: 'apply', modifiers: [{ type: 'Modifier', ...buff }] }],
});

/** Then move the unit you targeted to an empty tile. */
export const thenTeleport = (within?: number): FollowUp => ({
  spell: HIDDEN.teleport,
  targets: { empty: true, movesSource: true, ...(within ? { within } : {}) },
  effects: [{ type: 'teleportSource' }],
});

/** Then place this many copies of the unit on the source tile, each beside the last. */
export const thenClone = (count = 1): FollowUp => ({
  spell: [HIDDEN.cloneSource, HIDDEN.cloneSourceTwice, HIDDEN.cloneSourceThrice, HIDDEN.cloneSourceFourTimes][count - 1]!,
  targets: { empty: true, near: 'source' },
  effects: [{ type: 'cloneSource' }],
  ...(count > 1 ? { then: thenClone(count - 1) } : {}),
});

const dyingWishSummon = (summon: number): ModifierSpec[] => [{ type: 'ModifierDyingWishSpawnEntity', summon }];

export const ABILITY_CARDS: CardDefinition[] = [
  // Dying Wish: summon something where it died.
  unit(503, { abilities: dyingWishSummon(504) }), // Fenrir Warmaster > Ghost Wolf
  unit(508, { abilities: dyingWishSummon(509) }), // Prismatic Giant > Ice Drake
  unit(562, { abilities: dyingWishSummon(503) }), // Super Fenrir > Fenrir Warmaster

  // Aura: your other minions have +1 Attack.
  unit(10984, { abilities: [{ type: 'Modifier', aura: { to: 'allies', radius: 9, generals: false, grants: [{ type: 'Modifier', buffs: { atk: 1 } }] } }] }), // First Sword of Akrane

  // Targeted Opening Gambits.
  unit(19052, { // Bloodtear Alchemist: deal 1 damage to any enemy
    followUp: {
      spell: HIDDEN.damage, targets: { side: 'enemy', generals: true }, effects: [{ type: 'damage', amount: 1 }],
    },
  }),
  unit(19037, { followUp: buffNearby('ally', { buffs: { atk: 2 }, durationEndTurn: 1 }) }), // Primus Fist
  unit(410, { followUp: buffNearby('ally', { buffs: { atk: 2, maxHP: 2 } }) }), // Primordial Gazer
  unit(12, { followUp: buffNearby('any', { buffs: { atk: 2, maxHP: -2 } }) }), // Arclyte Sentinel

  // Damage modifier: double damage to minions.
  unit(19029, { abilities: [{ type: 'ModifierDoubleDamageToMinions' }] }), // Bluetip Scorpion

  // Dispel, applied just before its attack lands.
  unit(10, { abilities: [{ type: 'ModifierDispelOnAttack' }] }), // Sunstone Templar

  // Random: teleports whenever it takes damage.
  unit(10962, { abilities: [{ type: 'ModifierTakeDamageWatchRandomTeleport' }] }), // Chaos Elemental

  // Hidden: played as a token, which turns into the real card when the opponent summons.
  unit(141, {}), // the token
  unit(142, { // Hundred-Handed Rakushi: 2 damage to the summoned minion
    abilities: [{
      type: 'ModifierSentinelSetup',
      sentinel: {
        token: 141,
        ability: { type: 'ModifierSentinelOpponentSummonDamageIt', reveal: { card: 142, damage: 2 } },
      },
    }],
  }),

  // Summoned by Bloodbound Spells.
  unit(43, { abilities: [{ type: 'ModifierBandingProvoke' }] }), // Silverguard Knight: Zeal: Provoke
  unit(442, { abilities: [{ type: 'ModifierRebirth', summon: 411 }, keywords.CELERITY] }), // Ripper: Rebirth, Celerity
  {
    kind: 'tile',
    id: 40001, // where the game starts, and from Celebrant
    name: 'ManaSpring',
    abilities: [{ type: 'ModifierCollectableBonusMana' }],
  },
  {
    kind: 'tile',
    id: 40004,
    name: 'ShadowCreep',
    abilities: [
      { type: 'ModifierStackingShadows' },
      { type: 'ModifierStackingShadowsDebuff', aura: { to: 'enemies', radius: 0, generals: true, grants: [{ type: 'Modifier' }] } },
    ],
  },
];
