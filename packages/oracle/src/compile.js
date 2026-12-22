// Compiles the original's CoffeeScript once and keeps the result. Every test file and worker loads
// the original afresh, and compiling it takes most of that time.
//
// A compiled file is named after a hash of its source, so it can't be out of date. They are in
// vendor/compiled, which is safe to delete.

const { createHash } = require('node:crypto');
const { mkdirSync, readFileSync, renameSync, writeFileSync } = require('node:fs');
const path = require('node:path');
const { threadId } = require('node:worker_threads');
require('coffeescript/register'); // also makes stack traces give lines of the CoffeeScript
const CoffeeScript = require('coffeescript');

const COMPILED = path.join(__dirname, '..', 'vendor', 'compiled', CoffeeScript.VERSION);
mkdirSync(COMPILED, { recursive: true });

/**
 * Exactly what coffeescript/register would run.
 * @param {string} filename
 */
function compiled(filename) {
  const kept = path.join(COMPILED, `${createHash('sha1').update(readFileSync(filename)).digest('hex')}.js`);
  try {
    return readFileSync(kept, 'utf8');
  } catch (error) {
    if (/** @type {NodeJS.ErrnoException} */ (error).code !== 'ENOENT') throw error;
  }
  const code = CoffeeScript._compileFile(filename, false);
  // Renamed into place, so that a process starting at the same time never reads half a file.
  const partial = `${kept}.${process.pid}-${threadId}`;
  writeFileSync(partial, code);
  renameSync(partial, kept);
  return code;
}

/**
 * @param {NodeJS.Module & { _compile(code: string, filename: string): void }} module
 * @param {string} filename
 */
function load(module, filename) { module._compile(compiled(filename), filename); }
require.extensions['.coffee'] = /** @type {NodeJS.RequireExtensions[string]} */ (load);
