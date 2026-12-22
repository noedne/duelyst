import stats from './printed-stats.json' with { type: 'json' };

/** Name, cost and stats as extracted from the original. */
export const printed = (id: number) => {
  const found = stats.find((s) => s.id === id);
  if (!found) throw new Error(`No printed stats for card ${id}. Add it to extract.cjs`);
  return found;
};

/** The original carries out a second choice by playing one of these hidden spells. */
export const HIDDEN = {
  teleport: 20053,
  applyModifiers: 20055,
  kill: 20056,
  summon: 20058,
  damage: 20142,
  heal: 20159,
  killByAttack: 20173,
  killRanged: 20123,
  deployMechaz0r: 20110,
  cloneSource: 20101,
  dunecaster: 20126,
  repulsion: 20060,
  dispel: 20030,
  teleportGeneral: 20103,
  takeControl: 20164,
  teleportRandomly: 20170,
  revive: 20171,
  grovekeeper: 20172,
  copyTarget: 20092,
  swap: 20130,
  rashasCurse: 20169,
  cloneSourceTwice: 20107,
  cloneSourceThrice: 20108,
  cloneSourceFourTimes: 20277,
  teleportToCreep: 20270,
  doubleStats: 20210,
  hatch: 20215,
  callPet: 20223,
  cloneNearGeneral: 20221,
  cloneNearGeneralTwice: 20222,
  summonNeutral: 20253,
  rebirth: 20259,
  fight: 20260,
  bounceAndSpawn: 20263,
  forgeArtifact: 20345,
  copiesToDeck: 20353,
  summonFromDeck: 20364,
  healOrDamage: 20387,
};
