// Loads the original CoffeeScript engine, unmodified, into this process.
// Its types are hand-written in original.d.ts.
//
// DUELYST_REFERENCE names another checkout to load in its place, such as that of a later version of the game. It needs its
// own node_modules, for what this package doesn't install. DUELYST_GAME_TYPE is then the type of game that has the rules
// wanted. Both are for a whole process: the original can only be loaded once.
const path = require('node:path');

const ROOT = path.resolve(process.env.DUELYST_REFERENCE || path.join(__dirname, '..', 'vendor', 'duelyst'));
require('app-module-path').addPath(ROOT);
require('./compile');

const quiet = console.log;
console.log = () => {}; // the engine's config module prints on load
/** @type {import('./original').SDK} */
let SDK;
try {
  require('app/common/logger').enabled = false;
  SDK = require('app/sdk');
} finally {
  console.log = quiet;
}

// Build the engine's card cache now. Left alone it is built the first time a card needs
// it, and that creates a throwaway session which uses up random values mid-game.
SDK.GameSession.getCardCaches();

function gameType() {
  const name = process.env.DUELYST_GAME_TYPE || 'Casual';
  const type = SDK.GameType[name];
  if (!type) throw new Error(`The reference has no game type ${name}`);
  return type;
}
const GAME_TYPE = gameType();

module.exports = { SDK, ROOT, GAME_TYPE };
