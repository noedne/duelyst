// Abilities of the form "when this happens, do that". Each entry names when and what, so most are
// one line. The parts they are made of are in when.ts and what.ts. The entries are in one file for each kind of
// *when*, joined here. Anything with rules of its own is in modifiers.ts.

import { GAMBITS } from './gambits.ts';
import { WISHES } from './wishes.ts';
import { COMBAT } from './combat.ts';
import { TURNS } from './turns.ts';
import { REACTIONS } from './reactions.ts';
import { ONGOING } from './ongoing.ts';

export const WATCHERS = {
  ...GAMBITS,
  ...WISHES,
  ...COMBAT,
  ...TURNS,
  ...REACTIONS,
  ...ONGOING,
};
