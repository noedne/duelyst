// Random sources. Both expose next() -> [0, 1) and can be swapped freely.

/** Seeded generator (mulberry32). Small, fast and easy to port to the new engine. */
class SeededRng {
  /** @param {number} seed */
  constructor(seed) { this.state = seed >>> 0; }

  next() {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t = this.state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  /** @param {number} max */
  int(max) { return Math.floor(this.next() * max); }

  /**
   * @template T
   * @param {T[]} list not empty
   * @returns {T}
   */
  pick(list) { return /** @type {T} */ (list[this.int(list.length)]); }
}

/** Plays back a recorded list of values, so any outcome can be forced. */
class ScriptedRng {
  /** @param {number[]} values */
  constructor(values) { this.values = values; this.used = 0; }

  next() {
    if (this.used >= this.values.length) {
      throw new Error(`Scripted randomness ran out after ${this.used} draws`);
    }
    return /** @type {number} */ (this.values[this.used++]);
  }
}

module.exports = { SeededRng, ScriptedRng };
