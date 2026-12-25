// DUELYST_REFERENCE=<checkout> DUELYST_GAME_TYPE=Ranked node packages/duelyst2/scripts/extract.cjs
//
// Reads Duelyst II's cards out of the game itself: printed stats, and abilities as convert.cjs makes them. An ability the
// kernel doesn't have is named in `lacks`. What spells and second choices do is written by hand, in src.
// Also the pool that random cards come from.

const fs = require('node:fs');
const path = require('node:path');
const { SDK, ROOT } = require('../../oracle/src/sdk');

// The game swallows errors that nobody catches, and then all looks well.
process.on('uncaughtExceptionMonitor', (error) => { fs.writeSync(2, `${error.stack}\n`); process.exit(1); });
const { convert, Unknown } = require('./convert.cjs')(SDK);

if (!process.env.DUELYST_REFERENCE) throw new Error('Set DUELYST_REFERENCE to a checkout of Duelyst II, and DUELYST_GAME_TYPE to Ranked');
const { Cards, CardSet, CardType, Rarity } = SDK;
/** Boss battles and lessons. */
const isForOnePlayer = (id) => id >= 100000 && id < 200000;

/** Cards of the original, or of no set, that Duelyst II's put into play. */
const OLDER = new Set([Cards.Tile.SandPortal, Cards.Faction3.IronDervish, Cards.Faction3.GoldenGuide, Cards.Spell.TrueStrike,
  Cards.Spell.d2_Malice, Cards.Spell.d2_DarkBargainMode1, Cards.Spell.d2_DarkBargainMode2, Cards.Spell.d2_DarkBargainMode3, Cards.Spell.d2_SpellDestroyOffBoard, Cards.Spell.d2_FollowupDraugarLord, Cards.Faction4.d2_Husk, Cards.Faction3.d2_IronDervish]);

/** The hidden spells that carry out second choices the original doesn't have, and what a Spineback can be. */
const CHOICES = new Set(['d2_FollowupOmnivorusCube', 'd2_FollowupGloomchaser', 'FollowupKillTargetByCost', 'FollowupKillAllyDrawTwo', 'FollowupSpawnHatchlingEggNearbyGeneral',
  'ActivateTurnWatch', 'd2_FollowupDamageAndBuff', 'FollowupKillAndResummonEnemy', 'd2_AddMiniToHand', 'd2_SpinebackSpell'].map((name) => Cards.Spell[name]));

const NAMES = fs.readFileSync(path.join(__dirname, '../../../crates/kernel/src/names.rs'), 'utf8');
const KNOWN = new Set(NAMES.slice(0, NAMES.indexOf('ActionType {')).match(/\b(?:\w*[mM]od\w+|OpeningGambit\w+)\b/g));

const TEXTS = path.join(ROOT, 'app/localization/locales/en');
const english = (key) => {
  const [file, ...rest] = key.split('.');
  const where = path.join(TEXTS, `${file}.json`);
  return (fs.existsSync(where) && JSON.parse(fs.readFileSync(where, 'utf8'))[rest.join('.')]) || key;
};
const KIND = { [CardType.Unit]: 'unit', [CardType.Spell]: 'spell', [CardType.Artifact]: 'artifact', [CardType.Tile]: 'tile' };

const typesIn = (value) => (value && typeof value === 'object'
  ? [...(typeof value.type === 'string' ? [value.type] : []), ...Object.entries(value).filter(([key]) => key !== 'summonFrom').flatMap(([, part]) => typesIn(part))] : []);

function abilitiesOf(contexts, id) {
  const lacks = [];
  const abilities = [];
  for (const context of contexts) {
    if (!KNOWN.has(context.type)) { lacks.push(context.type); continue; }
    try {
      const made = convert(context, id);
      lacks.push(...typesIn(made).filter((type) => !KNOWN.has(type)));
      abilities.push(made);
    } catch (error) {
      if (!(error instanceof Unknown)) throw error;
      lacks.push(error.message);
    }
  }
  return { abilities, lacks: [...new Set(lacks)] };
}

function describe(card) {
  const kind = KIND[card.getType()];
  const isUnit = kind === 'unit';
  const isGiven = kind === 'artifact' || kind === 'spell';
  const own = abilitiesOf(card.modifiersContextObjects ?? [], card.getId());
  const given = isGiven ? abilitiesOf(card.targetModifiersContextObjects ?? [], card.getId()) : { abilities: [], lacks: [] };
  const lacks = [...new Set([...own.lacks, ...given.lacks])];
  const summoned = kind === 'spell' ? card.cardDataOrIndexToSpawn : undefined;
  const onSummoned = [...summoned?.additionalModifiersContextObjects ?? [], ...summoned?.additionalInherentModifiersContextObjects ?? []];
  const summonsWith = abilitiesOf(onSummoned, card.getId()).abilities;
  return {
    id: card.getId(),
    name: english(card.getName()),
    kind,
    ...(kind === 'tile' ? {} : { cost: card.manaCost }),
    ...(isUnit ? { atk: card.atk, hp: card.maxHP, speed: card.speed, reach: card.reach } : {}),
    ...(isUnit && card.getIsGeneral() ? { general: true } : {}),
    ...(card.getRaceId?.() ? { race: card.getRaceId() } : {}),
    ...(isUnit && card.getRarityId() === Rarity.TokenUnit ? { token: true } : {}),
    ...(card.getIsHiddenInCollection() ? { hidden: true } : {}),
    ...(kind === 'spell' ? { does: card.constructor.name } : {}),
    ...(kind === 'spell' && !card.getTargetsSpace() && !card.getAppliesSameEffectToMultipleTargets() ? { direct: true } : {}),
    ...(card._private.followups.length ? { followUps: card._private.followups.length } : {}),
    ...(card.constructor.name !== { unit: 'Unit', artifact: 'Artifact', tile: 'Tile' }[kind] && kind !== 'spell' ? { class: card.constructor.name } : {}),
    ...(own.abilities.length ? { abilities: own.abilities } : {}),
    ...(given.abilities.length ? { [kind === 'spell' ? 'applies' : 'gives']: given.abilities } : {}),
    ...(summonsWith.length ? { summonsWith } : {}),
    ...(lacks.length ? { lacks } : {}),
  };
}

const write = (name, list) => {
  const file = path.join(__dirname, '../src', name);
  fs.writeFileSync(file, `[\n${list.map((entry) => `  ${JSON.stringify(entry)}`).join(',\n')}\n]\n`);
  console.log(`${list.length} cards in ${path.relative(process.cwd(), file)}`);
};

function main() {
  const every = SDK.GameSession.getCardCaches().getCards();
  const cards = every.filter((card) => !card.getIsLegacy() && !Cards.getIsPrismaticCardId(card.getId()) && !Cards.getIsSkinnedCardId(card.getId()));
  const older = every.filter((card) => OLDER.has(card.getId()));
  const used = [...cards.filter((card) => card.getCardSetId() === CardSet.d2_Core && !isForOnePlayer(card.getId())), ...older, ...every.filter((card) => CHOICES.has(card.getId()))];
  const described = used.map(describe).sort((a, b) => a.id - b.id);
  write('extracted.json', described);
  write('pool.json', [...cards, ...older].map((card) => ({
    id: card.getId(),
    kind: KIND[card.getType()],
    faction: card.getFactionId(),
    rarity: card.getRarityId(),
    cost: card.manaCost,
    ...(card.getRaceId?.() ? { race: card.getRaceId() } : {}),
    ...(card.getRarityId() === Rarity.TokenUnit ? { token: true } : {}),
    ...(card.getRarityId() === Rarity.Mythron ? { mythron: true } : {}),
    ...(card.getIsGeneral?.() ? { general: true } : {}),
    ...(card.getIsHiddenInCollection() ? { hidden: true } : {}),
    ...(older.includes(card) ? { neverRandom: true } : {}),
  })));
  const lacking = described.filter((card) => card.lacks);
  console.log(`${lacking.length} have an ability that the kernel lacks`);
}

main();
process.exit();
