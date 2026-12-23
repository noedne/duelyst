// Reads cards out of the original engine: every playable general, every unit with no
// abilities or only keywords, and printed stats for the cards listed below, whose
// abilities are written by hand. Then writes names.ts: the ID of each of those cards by name.
const fs = require('node:fs');
const path = require('node:path');
const { SDK } = require('../../oracle/src/sdk');

const WITH_ABILITIES = [
  10, 12, 43, 141, 142, 410, 442, 503, 508, 562, 10962, 10984, 19029, 19037, 19052,
  // Bloodbound Spells, and the cards Petal Flurry gives
  20174, 20175, 20176, 20177, 20178, 20179, 20180, 20181, 20182, 20183, 20184, 20185,
  20301, 20302, 20303, 20304, 20305, 20306, 20307, 20308, 20309, 20310,
  // Core spells
  20028, 20043, 20044, 20045, 20046, 20047, 20049, 20057, 20061, 20064, 20065, 20066, 20071,
  20073, 20074, 20076, 20077, 20080, 20081, 20084, 20088, 20089, 20095, 20104, 20109, 20113,
  20114, 20116, 20117, 20118, 20137, 20138, 20139, 20141, 20153, 20168, 20207,
  // Core minions, and Panddo
  9, 11, 13, 15, 16, 18, 22, 24, 29, 112, 113, 114, 115, 116,
  117, 119, 121, 122, 208, 220, 221, 308, 310, 311, 312, 313, 314, 317,
  318, 319, 320, 321, 324, 402, 403, 404, 407, 408, 412, 413, 414, 415,
  417, 419, 505, 507, 511, 512, 513, 514, 515, 519, 528, 10009, 10013, 10014,
  10301, 10303, 10305, 10306, 10953, 10954, 10955, 10956, 10959, 10960, 10963, 10966, 10973, 10974,
  10976, 10979, 10980, 10981, 10982, 10985, 10986, 10989, 10991, 10992, 10995, 10997, 11006, 11007,
  11008, 11011, 11013, 11014, 11015, 11019, 11020, 11023, 11025, 11029, 11030, 11031, 11032, 11033,
  11034, 11043, 11045, 11046, 11048, 11075, 11079, 11081, 11082, 11084, 11085, 11086, 19030, 19039,
  19042, 19045, 19046, 19047, 19049, 19050, 19051,
  // Costs, and helping players
  120, 224, 409, 436, 10302, 10975, 10993, 11021, 11035, 11039, 11042, 11044, 11077, 19038, 19043,
  20085, 20094, 20096, 20112, 20133,
  // MECHAZ0R and Dervishes
  211, 212, 214, 215, 216, 217, 11040, 19002, 19003, 19004, 19005, 19006, 20097, 20105,
  // Choosing targets, copies and walls
  219, 517, 523, 524, 525, 10016, 10020, 10994, 11009, 11018, 11024, 19044,
  20063, 20072, 20087, 20129, 20147, 20148, 20149,
  // Artifacts, decks and hands
  118, 218, 222, 322, 510, 10022, 10304, 10957, 10961, 10965, 10983, 11017, 11022, 11036, 11047, 11078, 11083,
  20099, 20100, 20106, 20154, 20155, 20156, 20160, 20224,
  // The rest of the Core minions, with the spells and tokens they bring
  20, 33, 124, 131, 209, 210, 237, 309, 316, 333, 506, 538, 544, 10987, 10988, 10990, 10996, 11010, 11016, 11038,
  11076, 11080, 19010, 20120, 20238, 20239, 20311,
  // The rest of the Core spells
  20050, 20051, 20052, 20059, 20062, 20067, 20068, 20069, 20070, 20075, 20078, 20082, 20086, 20090, 20093, 20102,
  20111, 20115, 20119, 20121, 20122, 20125, 20128, 20131, 20132, 20134, 20135, 20136, 20140, 20143, 20144, 20145,
  20146, 20150, 20151, 20152, 20157, 20158, 20161, 20162, 20163, 20165, 20166, 20167, 20254,
  // What carries out second choices. See HIDDEN in printed.ts
  20270, 20277, 20030, 20053, 20055, 20056, 20058, 20060, 20092, 20101, 20103, 20107, 20108, 20110, 20123, 20126,
  20130, 20142, 20159, 20164, 20169, 20170, 20171, 20172, 20173,
  // Core artifacts
  30001, 30002, 30004, 30005, 30006, 30007, 30008, 30009, 30010, 30011, 30012, 30013, 30014,
  30015, 30016, 30017, 30018, 30019,
  // Shimzar: Battle Pets and other minions
  25, 26, 126, 128, 228, 326, 420, 421, 530, 532, 11001, 11004, 11051, 11053, 11057,
  229, 328, 329, 422, 533, 11066, 30020, 30023, 20210, 20215, 20223,
  // Shimzar: the neutral Battle Pet tokens, and the cards that pick one at random
  10998, 10999, 11003, 11050, 11067, 11074, 11056, 11060,
  // Shimzar: the rest of the minions, and the tokens they bring
  27, 28, 30, 127, 130, 226, 227, 232, 233, 325, 327, 330, 423, 424, 425, 426, 529, 531, 534,
  11052, 11058, 11059, 11063, 11064, 230,
  // Shimzar: artifacts, and Spinecleaver's Bloodfire Totem
  30021, 30022, 30024, 30025, 234,
  // Shimzar spells, and what they carry out or summon
  20186, 20187, 20188, 20189, 20190, 20220, 20221, 20222,
  20191, 20192, 20193, 20194, 20217,
  20195, 20196, 20197, 20198, 20216,
  20199, 20200, 20201, 20204, 20205, 20213,
  20202, 20203, 20206, 20218, 20219, 427,
  20208, 20211, 20212,
  // Bloodborn and Ancient Bonds: spells that need nothing new
  20225, 20226, 20227, 20228, 20229, 20231, 20232, 20233, 20234, 20235, 20237, 20240, 20241, 20242, 20243, 20261,
  20246, 20249, 20256, 20257,
  20245, 431,
  // Bloodborn and Ancient Bonds: Blood Surge
  32, 132, 134, 235, 331, 428, 429, 536, 11089,
  // Bloodborn and Ancient Bonds: the Bloodbound Spell changed, refreshed or made cheaper, and Incinera
  31, 133, 11088, 11087, 541, 236, 20247, 20248,
  // Bloodborn and Ancient Bonds: Bond, and Ghoulie
  34, 135, 238, 336, 432, 539, 11092, 11097, 11090, 20250, 20251, 20252,
  // Bloodborn and Ancient Bonds: tribes, damage, kills and spells
  35, 136, 430, 537, 540, 11091, 337,
  // Bloodborn and Ancient Bonds: Juggernaut, the Golems its Eggs can hold, and three more, with what they need
  434, 239, 240, 433, 11093, 11098, 334, 338, 11096, 20253, 20260,
  // Bloodborn and Ancient Bonds: artifacts
  30026, 30027, 30028, 30029, 30030, 30031,
  // First Watch: cards that need nothing new
  41, 242, 11109, 20274, 30032, 30033,
  // First Watch: Sentinels, and what watches for the opponent's spells
  143, 144, 343, 344, 345, 547, 548, 549, 37,
  // First Watch: Exhuming Sands
  246, 20255, 20262, 20263, 30036,
  // First Watch: Ranged, and Zeal's Ranged
  39, 20279, 11112,
  // First Watch: obelysks, and other one-off minions
  20265, 243, 550, 439,
  341, 138, 11111, 11103,
  244, 545, 435, 339, 543,
  40, 42, 139, 140, 241, 245, 340, 11105, 11107, 11108, 20278, 11114, 11115, 11116, 11117, 11118, 11120,
  // First Watch: Hallowed Ground and Primal Flourish
  38, 440, 20280, 20282, 20285, 20287, 20291,
  // First Watch: spells
  20266, 20268, 20269, 20271, 20272, 20273, 20275, 20276, 20281, 20283, 20284, 20288, 20289,
  // First Watch: Dagona, artifacts and the spells with rules of their own
  11121, 30034, 30035, 30037, 20264, 20286, 20290, 20292, 20293, 20294, 20295, 20296, 20297, 20298, 20299, 20300,
  // Wartech: minions
  44, 45, 48, 50, 145, 146, 150, 151, 247, 250, 251, 252, 347, 348, 351, 352, 441, 446, 447, 448, 542, 552, 555, 557,
  11123, 11124, 11125, 11126, 11127, 11128, 11129, 11131, 11132, 11133, 11134,
  // Wartech: Build, and the structures that turn into the real cards
  47, 46, 49, 52, 148, 147, 149, 153, 249, 248, 253, 255, 350, 349, 353, 356, 444, 443, 445, 450, 554, 551, 556, 559,
  11137, 11130, 11138, 11140, 11139,
  // Wartech: minions with a second choice, and what they lead to. 360 is from Coreshatter, for the Gate to the Undervault
  11135, 11136, 20345, 30041, 30042, 30043, 30044, 30045, 30046, 30047, 553, 360,
  // Wartech: spells
  20312, 20313, 20314, 20316, 20317, 20318, 20319, 20320, 20321, 20323, 20324, 20325, 20326, 20327, 20328, 20329, 20330,
  20331, 20332, 20333, 20334, 20335, 20336, 20337, 20338, 20339, 20340, 20341, 20342, 20343, 20344, 20346, 20347, 20348, 20349, 20350,
  // Wartech: artifacts
  30038, 30039, 30040, 30048, 30049, 30050,
  // Coreshatter: Intensify
  53, 160, 258, 361, 451, 567, 11150, 20315, 20354, 20356, 20357, 20358, 20375,
  // Coreshatter: other minions, with what they turn into and put in hands and decks
  54, 55, 56, 58, 59, 155, 156, 157, 159, 256, 257, 260, 261, 263, 358, 359, 362, 363, 452, 453, 454, 455, 458, 560, 561, 563, 565, 566,
  11141, 11142, 11144, 11146, 11148, 11151, 11152, 11154, 11156, 11157, 11158, 11159, 20352, 20353, 20364, 20387, 20388,
  // Coreshatter: artifacts and spells
  30051, 30052, 30053, 30054, 30055, 30056,
  20355, 20359, 20360, 20361, 20362, 20363, 20365, 20366, 20367, 20369, 20370, 20371, 20373, 20374, 20376, 20378, 20380, 20381, 20382,
  20383, 20384, 20385, 20386, 20389, 20390, 20391, 20392, 20394,
  // Coreshatter: the Mythrons
  57, 154, 259, 357, 456, 564, 11149,
  // Cards of every set that pick from wide pools, and two that flip coins
  11041, 11049, 20124, 125, 231, 11061, 20209, 20214, 137, 11094, 11095, 20244, 20258, 20259, 11110, 11122, 20267, 20322, 11145, 11153, 20377, 20393,
];

const session = SDK.GameSession.create();
const { Cards, CardType, Rarity, CardFactory, FactionFactory } = SDK;
const names = new Map(); // readable names come from the engine's card lookup keys
(function walk(node) {
  for (const [key, value] of Object.entries(node)) {
    if (typeof value === 'number') { if (!names.has(value)) names.set(value, key); } else if (value && typeof value === 'object') walk(value);
  }
}(Cards));

const generals = new Set([1, 2, 3, 4, 5, 6].flatMap((f) => FactionFactory.generalIdsForFaction(f)));
const KEYWORDS = {
  ModifierProvoke: 'Provoke',
  ModifierFlying: 'Flying',
  ModifierRanged: 'Ranged',
  ModifierAirdrop: 'Airdrop',
  ModifierFirstBlood: 'Rush',
  ModifierTranscendance: 'Celerity',
  ModifierForcefield: 'Forcefield',
  ModifierFrenzy: 'Frenzy',
  ModifierBlastAttack: 'Blast',
  ModifierBackstab: 'Backstab',
};
// Boss-battle units (IDs above 100000) are left out of the keyword list.
const onlyKeywords = (card) => simple(card) && card.getId() < 100000
  && card.modifiersContextObjects.length > 0 && card.modifiersContextObjects.every((m) => KEYWORDS[m.type]);
const plain = (card) => simple(card) && !card.modifiersContextObjects.length;
const simple = (card) => CardType.getIsUnitCardType(card.getType()) && !card.getIsGeneral()
  && card.constructor.name === 'Unit' && !card._private.followups.length
  && !Cards.getIsPrismaticCardId(card.getId()) && !Cards.getIsSkinnedCardId(card.getId());

const describe = (card) => ({
  id: card.getId(),
  name: names.get(card.getId()) ?? String(card.getId()),
  cost: card.manaCost,
  ...(CardType.getIsUnitCardType(card.getType()) ? {
    atk: card.atk, hp: card.maxHP, speed: card.speed, reach: card.reach,
    ...(card.getRarityId() === Rarity.TokenUnit ? { token: true } : {}),
    ...(card.getRaceId() ? { race: card.getRaceId() } : {}),
  } : {}),
  ...(card.getType() === CardType.Spell && !card.getTargetsSpace() && !card.getAppliesSameEffectToMultipleTargets() ? { direct: true } : {}),
  ...(generals.has(card.getId()) ? { general: true, spell: card.getSignatureCardData().id } : {}),
  ...(onlyKeywords(card) ? {
    keywords: card.modifiersContextObjects.map((m) => KEYWORDS[m.type]),
    ...Object.fromEntries(card.modifiersContextObjects.filter((m) => m.backstabBonus).map((m) => ['backstab', m.backstabBonus])),
  } : {}),
});

function write(name, cards) {
  const file = path.join(__dirname, '..', 'src', name);
  const sorted = [...cards].sort((a, b) => a.getId() - b.getId()).map(describe);
  fs.writeFileSync(file, `[\n${sorted.map((c) => `  ${JSON.stringify(c)}`).join(',\n')}\n]\n`);
  console.log(`${sorted.length} cards written to ${path.relative(process.cwd(), file)}`);
}

write('plain-units.json', CardFactory.getAllCards(session)
  .filter((card) => !WITH_ABILITIES.includes(card.getId()))
  .filter((card) => generals.has(card.getId()) || plain(card)));
write('keyword-units.json', CardFactory.getAllCards(session)
  .filter((card) => !WITH_ABILITIES.includes(card.getId()) && onlyKeywords(card)));
write('printed-stats.json', WITH_ABILITIES.map((id) => CardFactory.cardForIdentifier(id, session)));

// Tiles aren't in the files above, but cards make them.
const TILES = [40004, 40005, 40006, 40007];
const ENGLISH = JSON.parse(fs.readFileSync(path.join(__dirname, '../../oracle/vendor/duelyst/app/localization/locales/en/cards.json'), 'utf8'));
const KIND = { [CardType.Unit]: 'Unit', [CardType.Spell]: 'Spell', [CardType.Artifact]: 'Artifact', [CardType.Tile]: 'Tile' };

/**
 * Each card's English name as one word: "Ki'rin Ascendant" is KirinAscendant. When several cards share
 * a name and only one can be put in a deck, that one keeps it. The others get their kind added, or
 * their ID if that is not enough. Boss-battle copies always carry their ID.
 */
function writeNames() {
  const written = ['plain-units.json', 'keyword-units.json', 'printed-stats.json']
    .flatMap((file) => JSON.parse(fs.readFileSync(path.join(__dirname, '../src', file), 'utf8')).map((c) => c.id));
  const cards = [...written, ...TILES].map((id) => {
    const card = CardFactory.cardForIdentifier(id, session);
    const english = ENGLISH[card.getName().replace(/^cards\./, '')] ?? card.getName(); // hidden cards have no translation
    const word = english.normalize('NFD').replace(/[^A-Za-z0-9 ]/g, '').split(/ +/).filter(Boolean)
      .map((w) => w[0].toUpperCase() + w.slice(1)).join('');
    return { id, word: id >= 100000 ? `${word}${id}` : word, kind: KIND[card.getType()], hidden: card.getIsHiddenInCollection() };
  });
  const sharing = (word) => cards.filter((c) => c.word === word);
  const named = cards.map((card) => {
    const others = sharing(card.word);
    const collectible = others.filter((c) => !c.hidden);
    if (others.length === 1 || (collectible.length === 1 && !card.hidden)) return [card.word, card.id];
    const byKind = others.filter((c) => c.kind === card.kind).length === 1;
    return [`${card.word}${byKind ? card.kind : card.id}`, card.id];
  }).sort(([a], [b]) => a.localeCompare(b));
  const twice = named.map(([name]) => name).filter((name, i, all) => all.indexOf(name) !== i);
  if (twice.length) throw new Error(`Two cards named ${twice.join(', ')}`);
  const file = path.join(__dirname, '../src/names.ts');
  fs.writeFileSync(file, [
    '// Written by `npm run extract-cards`, from the English names in the original. Do not edit.',
    '// A name several cards share is followed by their kind, or by their ID if that is not enough,',
    '// except on the one card of them that can be put in a deck.',
    '',
    'const IDS = {',
    ...named.map(([name, id]) => `  ${name}: ${id},`),
    '};',
    '',
    '/** Each ported card\'s ID, by name. */',
    'export const CARD: { readonly [Name in keyof typeof IDS]: number } = IDS;',
    '',
  ].join('\n'));
  console.log(`${named.length} names written to ${path.relative(process.cwd(), file)}`);
}
writeNames();

/**
 * Every card the original picks at random from, in the order of its card cache, with what its
 * cards are filtered by. Prismatic and skinned copies are left out: they keep the same order.
 * The original doesn't set a game format, so its filter on legacy cards is never used.
 */
function writePool() {
  const cached = SDK.GameSession.getCardCaches().getCards()
    .filter((card) => !Cards.getIsPrismaticCardId(card.getId()) && !Cards.getIsSkinnedCardId(card.getId()));
  const pool = cached.map((card) => ({
    id: card.getId(),
    kind: KIND[card.getType()].toLowerCase(),
    faction: card.getFactionId(),
    rarity: card.getRarityId(),
    cost: card.manaCost,
    ...(card.getRaceId?.() ? { race: card.getRaceId() } : {}),
    ...(card.getRarityId() === Rarity.TokenUnit ? { token: true } : {}),
    ...(card.getRarityId() === Rarity.Mythron ? { mythron: true } : {}),
    ...(card.getIsGeneral?.() ? { general: true } : {}),
    ...(card.getIsHiddenInCollection() ? { hidden: true } : {}),
  }));
  const file = path.join(__dirname, '../src/pool.json');
  fs.writeFileSync(file, `[\n${pool.map((c) => `  ${JSON.stringify(c)}`).join(',\n')}\n]\n`);
  console.log(`${pool.length} cards written to ${path.relative(process.cwd(), file)}`);
}
writePool();
