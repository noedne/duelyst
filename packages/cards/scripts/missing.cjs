// npm run missing -- [set]    cards of a set, Core by default, that are not ported yet
//
// Prints each card's class and abilities as the original defines them, to plan the work from.
const { SDK } = require('../../oracle/src/sdk');

const { CardSet, CardType, Cards, GameSession } = SDK;
const set = process.argv[2] ?? 'Core';
if (!(set in CardSet)) {
  console.error(`Sets: ${Object.keys(CardSet).join(', ')}`);
  process.exit(1);
}
const NOT_RULES = /name|description|hidden|resource|animId|durationRespects|auraModifierId/i;
const rules = (value) => JSON.stringify(value, (key, v) => (NOT_RULES.test(key) ? undefined : v));

import('../src/index.ts').then(({ ALL_CARDS }) => {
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
