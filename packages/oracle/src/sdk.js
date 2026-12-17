// Loads the original CoffeeScript engine, unmodified, into this process.
// Its types are hand-written in original.d.ts.
const path = require('node:path');

const ROOT = path.join(__dirname, '..', 'vendor', 'duelyst');
require('app-module-path').addPath(ROOT);
require('coffeescript/register');

const quiet = console.log;
console.log = () => {}; // the engine's config module prints on load
/** @type {import('./original').SDK} */
let SDK;
try {
  require('app/common/logger.coffee').enabled = false;
  SDK = require('app/sdk.coffee');
} finally {
  console.log = quiet;
}

// Build the engine's card cache now. Left alone it is built the first time a card needs
// it, and that creates a throwaway session which uses up random values mid-game.
SDK.GameSession.getCardCaches();

module.exports = { SDK, ROOT };
