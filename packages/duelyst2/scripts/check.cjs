// node packages/duelyst2/scripts/check.cjs
//
// What convert.cjs makes of the abilities of the original's cards, next to what was written for them by hand.

const { SDK } = require('../../oracle/src/sdk');
const { convert, Unknown } = require('./convert.cjs')(SDK);

const sorted = (value) => {
  if (Array.isArray(value)) return value.map(sorted);
  if (!value || typeof value !== 'object') return value;
  return Object.fromEntries(Object.keys(value).filter((key) => value[key] !== undefined).sort().map((key) => [key, sorted(value[key])]));
};
const text = (value) => JSON.stringify(sorted(value));

import('../../cards/src/game.ts').then(({ DUELYST }) => {
  const session = SDK.GameSession.create();
  const types = {};
  let same = 0;
  let cards = 0;
  for (const ours of DUELYST.cards) {
    const card = SDK.CardFactory.cardForIdentifier(ours.id, session);
    const theirs = (ours.kind === 'artifact' ? card.targetModifiersContextObjects : card.modifiersContextObjects) ?? [];
    const written = (ours.kind === 'artifact' ? ours.gives : ours.abilities) ?? [];
    if (!theirs.length && !written.length) continue;
    cards += 1;
    let all = theirs.length === written.length;
    theirs.forEach((context, i) => {
      const record = types[context.type] ??= { same: 0, wrong: [] };
      let made;
      try { made = text(convert(context)); } catch (error) {
        if (!(error instanceof Unknown)) throw error;
        made = `unknown: ${error.message}`;
      }
      if (made === text(written[i] ?? null)) { record.same += 1; return; }
      all = false;
      record.wrong.push(`${ours.id} ${ours.name}\n      made ${made}\n      ours ${text(written[i] ?? null)}`);
    });
    if (all) same += 1;
  }
  const only = process.argv[2];
  for (const [type, { same: right, wrong }] of Object.entries(types)) {
    if (!wrong.length || (only && !new RegExp(only).test(type))) continue;
    console.log(`${type}: ${right} the same, ${wrong.length} not\n    ${wrong.slice(0, only ? 20 : 1).join('\n    ')}`);
  }
  console.log(`${same} of ${cards} cards the same; ${Object.values(types).filter((t) => !t.wrong.length).length} of ${Object.keys(types).length} types`);
  process.exit();
});
