// npm run missing -- [set]    cards of a set, Core by default, that are not ported yet
// npm run missing -- pool '{"faction":100,"race":7,"token":true}'
//                              cards a random pick with these details could give, and which aren't ported
//
// Prints each card's class and abilities as the original defines them, to plan the work from.
const { SDK } = require('../../oracle/src/sdk');

const { CardSet, CardType, Cards, GameSession } = SDK;
const set = process.argv[2] ?? 'Core';
const NOT_RULES = /name|description|hidden|resource|animId|durationRespects|auraModifierId/i;
const rules = (value) => JSON.stringify(value, (key, v) => (NOT_RULES.test(key) ? undefined : v));

if (set === 'pool') {
  const filter = JSON.parse(process.argv[3] ?? '{}');
  Promise.all([import('../src/index.ts'), import('../../kernel/src/index.ts')]).then(([{ ALL_CARDS, POOL }, { poolOf }]) => {
    const have = new Set(ALL_CARDS.map((card) => card.id));
    const ids = poolOf({ pool: POOL }, filter);
    const session = GameSession.create();
    for (const id of ids) {
      console.log(`${have.has(id) ? '  ' : '- '}${id} ${SDK.CardFactory.cardForIdentifier(id, session).getName()}`);
    }
    console.log(`${ids.length} cards, ${ids.filter((id) => !have.has(id)).length} not ported (marked -)`);
  });
} else if (!(set in CardSet)) {
  console.error(`Sets: ${Object.keys(CardSet).join(', ')}`);
  process.exit(1);
} else import('../src/index.ts').then(({ ALL_CARDS }) => {
  const have = new Set(ALL_CARDS.map((card) => card.id));
  const wanted = GameSession.getCardCaches().getCards().filter((card) => card.getCardSetId() === CardSet[set]
    && card.getId() === card.getBaseCardId() && !Cards.getIsSkinnedCardId(card.getId()) && !card.getIsHiddenInCollection()
    && !(card.getIsGeneral && card.getIsGeneral()));
  const missing = wanted.filter((card) => !have.has(card.getId()));
  for (const card of missing) {
    const stats = CardType.getIsUnitCardType(card.getType()) ? ` ${card.atk}/${card.maxHP}` : '';
    const abilities = [card.modifiersContextObjects, card.targetModifiersContextObjects].filter((list) => list && list.length);
    console.log(`${card.getId()} ${card.getName()} (${card.constructor.name}) ${card.manaCost} mana${stats}${abilities.map((a) => ` ${rules(a)}`).join('')}${card._private.followups.length ? ' + a second choice' : ''}`);
  }
  console.log(`${set}: ${wanted.length - missing.length} of ${wanted.length} ported`);
});
