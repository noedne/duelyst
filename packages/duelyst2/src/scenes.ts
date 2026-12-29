// Rare cases of Duelyst II, scripted. The game itself plays them, for the Rust kernel to replay. See record.ts.

import type { Command, PlacedCard, PlayerSetup, PositionSetup } from '../../kernel/src/index.ts';

export interface Scene { name: string; position: PositionSetup; commands: Command[] }

const [ARGEON, KALEOS, MANAFORGER, PHOENIX_FIRE, BLOODTEAR_ALCHEMIST] = [60, 161, 11177, 20423, 11217];
const forging: PositionSetup = {
  players: [
    { general: ARGEON, at: { x: 2, y: 2 }, mana: 9, hand: [PHOENIX_FIRE, PHOENIX_FIRE, BLOODTEAR_ALCHEMIST, PHOENIX_FIRE, PHOENIX_FIRE], deck: [PHOENIX_FIRE, PHOENIX_FIRE] },
    { general: KALEOS, at: { x: 6, y: 2 }, mana: 9 },
  ],
  board: [{ id: MANAFORGER, player: 1, at: { x: 0, y: 0 } }],
};
const fire = (hand: number): Command => ({ type: 'play', hand, at: { x: 6, y: 2 } });
const CANCELLED: Command[] = [{ type: 'play', hand: 2, at: { x: 3, y: 2 } }, { type: 'cancelFollowup' }];
const ROUND: Command[] = [{ type: 'endTurn' }, { type: 'endTurn' }];

const [VINDICATOR, TIGER, ARCLYTE_REGALIA, ASSASSINATION_PROTOCOL, GRASP_OF_AGONY, TUSK_BOAR] = [475, 11162, 30103, 20429, 20469, 175];
const [SUNRISER, ICE_BARRIER, MARTYRDOM, KRAZED, SKYCARRIER, CROSSBONES] = [74, 591, 20409, 11302, 485, 11218];
const [MASK_OF_DOMINION, AVATAR_OF_THE_ZENITH, LUX_IGNIS, WINDSTORM_OBELYSK] = [30136, 81, 11237, 273];
const [EQUINOX_HOURGLASS, HORN_OF_THE_FORSAKEN, SKINSOLDER_AMULET, MERCURIAN_PENDANT] = [30120, 30111, 30137, 30119];
const [BLUETIP_SCORPION, BLUSTER, TIME_MAELSTROM, SHIMMERING_SENSU, CHEW_E, METAMORPHOSIS] = [11195, 20524, 20446, 30128, 11284, 20484];
const [DARK_BARGAIN, DARK_BARGAINS_HEALING, ALCUIN_LOREMASTER, SARLAC_THE_ETERNAL] = [20558, 20561, 11179, 11210];
const at = (x: number, y: number) => ({ x, y });
const unit = (id: number, player: 1 | 2, x: number, y: number): PlacedCard => ({ id, player, at: at(x, y) });
const facing = (board: PlacedCard[], us: Partial<PlayerSetup>, them: Partial<PlayerSetup> = {}): PositionSetup => (
  { players: [{ general: ARGEON, at: at(1, 2), mana: 9, ...us }, { general: KALEOS, at: at(6, 2), mana: 9, ...them }], board });
const wearing = (id: number, durability = 3) => ({ artifacts: [{ id, durability }] });
const play = (hand: number, x: number, y: number): Command => ({ type: 'play', hand, at: at(x, y) });
const attack = (x: number, y: number, toX: number, toY: number): Command => ({ type: 'attack', from: at(x, y), to: at(toX, toY) });

export const SCENES: Scene[] = [
  { name: 'Manaforger remembers two spells through a cancelled choice', position: forging, commands: [fire(0), fire(1), ...CANCELLED, fire(3), fire(4)] },
  { name: 'a used up Manaforger works again next turn, though a choice was cancelled', position: forging, commands: [fire(0), fire(1), fire(3), ...CANCELLED, ...ROUND, fire(4)] },
  { name: 'Manaforger counts afresh next turn', position: forging, commands: [fire(0), ...CANCELLED, ...ROUND, fire(1), fire(3), fire(4)] },
  {
    name: 'an attack for nothing uses up Arclyte Regalia for the turn',
    position: facing([unit(VINDICATOR, 1, 4, 2), unit(TIGER, 1, 7, 2)], { hand: [TIGER] }, wearing(ARCLYTE_REGALIA)),
    commands: [play(0, 5, 2), attack(5, 2, 6, 2), attack(7, 2, 6, 2)],
  },
  { name: 'Arclyte Regalia takes from the first attack', position: facing([unit(TIGER, 1, 7, 2)], {}, wearing(ARCLYTE_REGALIA)), commands: [attack(7, 2, 6, 2)] },
  {
    name: 'so does an attack under Assassination Protocol',
    position: facing([unit(TIGER, 1, 5, 2), unit(TIGER, 1, 7, 2)], { hand: [ASSASSINATION_PROTOCOL] }, wearing(ARCLYTE_REGALIA)),
    commands: [play(0, 5, 2), attack(5, 2, 6, 2), attack(7, 2, 6, 2)],
  },
  {
    name: 'a harmless minion under Grasp of Agony spares its General',
    position: facing([unit(VINDICATOR, 1, 1, 3), unit(TUSK_BOAR, 2, 3, 2)], { hand: [TIGER, GRASP_OF_AGONY], health: 10 }),
    commands: [play(0, 2, 2), play(1, 2, 2), attack(2, 2, 3, 2)],
  },
  {
    name: 'any other under Grasp of Agony does not',
    position: facing([unit(TIGER, 1, 2, 2), unit(TUSK_BOAR, 2, 3, 2)], { hand: [GRASP_OF_AGONY], health: 10 }),
    commands: [play(0, 2, 2), attack(2, 2, 3, 2)],
  },
  {
    name: 'Ice Barrier stuns Sunriser for the damage of its ability',
    position: facing([unit(SUNRISER, 1, 3, 2), unit(ICE_BARRIER, 2, 4, 2), unit(TIGER, 1, 0, 0)], { hand: [MARTYRDOM], health: 5 }),
    commands: [play(0, 0, 0)],
  },
  {
    name: 'but not once Ice Barrier is gone',
    position: facing([unit(SUNRISER, 1, 3, 2), unit(ICE_BARRIER, 2, 4, 2)], { hand: [MARTYRDOM], health: 5 }, { health: 10 }),
    commands: [play(0, 4, 2)],
  },
  { name: 'Skycarrier makes a cheap Krazed cost 3', position: facing([unit(SKYCARRIER, 1, 2, 2)], { hand: [KRAZED] }), commands: ROUND },
  {
    name: 'Crossbones makes a cheap Krazed cost 1 more',
    position: facing([unit(CROSSBONES, 1, 3, 2), unit(TUSK_BOAR, 2, 4, 2)], {}, { hand: [KRAZED] }),
    commands: [attack(3, 2, 4, 2), ...ROUND],
  },
  {
    name: 'Mask of Dominion pulls an enemy along',
    position: facing([unit(TUSK_BOAR, 2, 0, 2)], wearing(MASK_OF_DOMINION)),
    commands: [{ type: 'move', from: at(1, 2), to: at(2, 2) }],
  },
  {
    name: 'an Afterglow from Avatar of the Zenith fades at once if the enemy heals as their turn ends',
    position: facing([unit(AVATAR_OF_THE_ZENITH, 1, 0, 0), unit(LUX_IGNIS, 2, 7, 2), { ...unit(TIGER, 2, 7, 3), health: 1 }], {}),
    commands: ROUND,
  },
  { // They both want 2,2.
    name: 'Equinox Hourglass and Windstorm Obelysk share out the tiles they summon on',
    position: facing([unit(WINDSTORM_OBELYSK, 1, 3, 3), unit(WINDSTORM_OBELYSK, 1, 2, 4)], wearing(EQUINOX_HOURGLASS)),
    commands: ROUND,
  },
  {
    name: 'but an Hourglass put on last leaves the Obelysks out of its choice',
    position: facing([unit(WINDSTORM_OBELYSK, 1, 3, 3), unit(WINDSTORM_OBELYSK, 1, 2, 4)], { hand: [EQUINOX_HOURGLASS] }),
    commands: [play(0, 1, 2), ...ROUND],
  },
  ...[EQUINOX_HOURGLASS, HORN_OF_THE_FORSAKEN, SKINSOLDER_AMULET].map((id): Scene => (
    { name: `what ${id} does when put on is over if it is already worn`, position: facing([], wearing(id)), commands: ROUND })),
  ...[1, 2, 3].map((durability): Scene => (
    { name: `a worn Mercurian Pendant with durability ${durability} gives one keyword`, position: facing([], wearing(MERCURIAN_PENDANT, durability)), commands: ROUND })),
  {
    name: 'Bluetip Scorpion doubles the damage that Bluster makes it do',
    position: facing([unit(BLUETIP_SCORPION, 1, 3, 2), unit(TUSK_BOAR, 2, 4, 2)], { hand: [BLUSTER] }),
    commands: [play(0, 4, 2)],
  },
  {
    name: 'Shimmering Sensu counts the Time Maelstrom that ends the turn',
    position: facing([], { hand: [TIGER, TIME_MAELSTROM], deck: [TIGER, TIGER, TIGER], ...wearing(SHIMMERING_SENSU) }),
    commands: [play(0, 2, 2), play(1, 2, 2)],
  },
  {
    name: 'Chew-e takes on what made its meal into Magma',
    position: facing([unit(CHEW_E, 1, 3, 2), unit(TUSK_BOAR, 2, 4, 2)], { hand: [METAMORPHOSIS] }),
    commands: [play(0, 4, 2), attack(3, 2, 4, 2), ...ROUND],
  },
  {
    name: "Dark Bargain's healing is only for a General",
    position: facing([unit(TIGER, 1, 3, 2)], { hand: [DARK_BARGAINS_HEALING], health: 5 }),
    commands: [play(0, 1, 2)],
  },
  {
    name: 'Alcuin Loremaster finds Dark Bargain, not what it cast',
    position: facing([unit(TUSK_BOAR, 2, 4, 2)], { hand: [DARK_BARGAIN, TIGER, TIGER, TIGER, ALCUIN_LOREMASTER], health: 5 }),
    commands: [play(0, 1, 2), { type: 'followup', at: at(1, 3) }, { type: 'followup', at: at(4, 2) }, play(4, 2, 2)],
  },
  {
    name: 'an Afterglow that Time Maelstrom brings about, rather than the end of the turn, stays',
    position: facing([{ ...unit(AVATAR_OF_THE_ZENITH, 1, 0, 0), health: 5 }, unit(LUX_IGNIS, 1, 0, 1)], { hand: [TIME_MAELSTROM] }, { hand: [SARLAC_THE_ETERNAL] }),
    commands: [{ type: 'endTurn' }, play(0, 5, 2), { type: 'endTurn' }, play(0, 2, 2)],
  },
];
