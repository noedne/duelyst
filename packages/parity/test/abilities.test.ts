// Scripted situations that random games reach rarely or never. Both engines play each one,
// and every step is compared.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const TEMPLAR = CARD.SunstoneTemplar; const SENTINEL_TOKEN = CARD.WatchfulSentinel141; const RAKUSHI = CARD.HundredHandedRakushi; const GAZER = CARD.PrimordialGazer; const FENRIR = CARD.FenrirWarmaster;
const FIRST_SWORD = CARD.FirstSwordOfAkrane; const ALCHEMIST = CARD.BloodtearAlchemist; const DOMINATE_WILL = CARD.DominateWill; const LIFEFORCE = CARD.BoundedLifeforce;
test('a dispelled buff no longer counts towards the counterattack', () => {
  scenario([TEMPLAR, GAZER], [CARD.SilverguardSquire], (s) => {
    s.play(TEMPLAR, at(1, 2)).play(TEMPLAR, at(1, 1));
    s.play(GAZER, at(0, 1)).do({ type: 'followup', at: at(1, 1) }).end(2);
    s.attack(at(1, 2), at(1, 1)); // 3/6 after the buff, printed as 1/4
    const counter = s.lastEvents().filter((e) => e.type === 'AttackAction')[1];
    assert.equal(counter?.damage, 1);
  });
});

test('ending the turn while choosing undoes the play', () => {
  scenario([GAZER, CARD.SilverguardSquire], [CARD.SilverguardSquire], (s) => {
    s.play(CARD.SilverguardSquire, at(0, 1)).play(GAZER, at(1, 2)).end();
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.state.players[0].hand.filter((c) => c !== null).length, 5); // 4 kept, 1 drawn
  });
});

test('a stolen hidden card works for its new owner', () => {
  scenario([RAKUSHI], [DOMINATE_WILL], (s) => {
    s.play(RAKUSHI, at(1, 2)).play(RAKUSHI, at(2, 2)).play(RAKUSHI, at(3, 2)).end(2);
    s.play(RAKUSHI, at(4, 2)).play(RAKUSHI, at(5, 2)).play(RAKUSHI, at(6, 2)).end();
    s.move(at(8, 2), at(7, 2)).play(DOMINATE_WILL, at(6, 2));
    assert.equal(s.unit(at(6, 2))?.owner, 1);
    s.end();
    s.play(RAKUSHI, at(1, 1));
    assert.equal(s.unit(at(6, 2))?.id, RAKUSHI, 'it revealed itself');
    assert.equal(s.unit(at(1, 1))?.id, SENTINEL_TOKEN);
    assert.equal(s.unit(at(1, 1))?.damage, 2);
  });
});

test('two hidden cards can both hit a minion that the first one already killed', () => {
  scenario([RAKUSHI], [FENRIR], (s) => {
    s.play(RAKUSHI, at(1, 2)).play(RAKUSHI, at(1, 1)).end().play(FENRIR, at(7, 2));
    const types = s.lastEvents().map((e) => e.type);
    assert.equal(types.filter((t) => t === 'RevealHiddenCardAction').length, 2);
    assert.equal(types.filter((t) => t === 'DieAction').length, 1);
    assert.equal(s.unit(at(7, 2))?.id, CARD.GhostWolf, 'it leaves one wolf behind');
  });
});

test('stealing an aura moves its bonus to the other side', () => {
  scenario([FIRST_SWORD, CARD.SilverguardSquire], [DOMINATE_WILL, CARD.SilverguardSquire], (s) => {
    for (let x = 1; x <= 4; x += 1) {
      const { hand } = s.state.players[0];
      if (hand.some((i) => i !== null && s.state.cards[i]!.id === CARD.SilverguardSquire)) s.play(CARD.SilverguardSquire, at(x, 2));
      else break;
    }
    s.end(2);
    let front = 0;
    while (s.unit(at(front + 1, 2))) front += 1;
    s.play(FIRST_SWORD, at(front + 1, 2)).end();
    const sword = at(front + 1, 2);
    let general = at(8, 2);
    for (let i = 0; i < 4 && general.x - sword.x > 1; i += 1) {
      const to = at(Math.max(sword.x + 1, general.x - 2), 2);
      s.move(general, to);
      general = to;
      if (general.x - sword.x > 1) s.end(2);
    }
    s.play(DOMINATE_WILL, sword);
    assert.equal(s.unit(sword)?.owner, 1);
    assert.ok(s.state.board.every((i) => s.state.cards[i]!.owner !== 0
      || s.state.cards[i]!.modifiers.every((m) => m.parent === null)), 'old side loses the bonus');
  });
});

test('cancelling after control has changed hands restores the same game', () => {
  scenario([FENRIR], [DOMINATE_WILL, ALCHEMIST], (s) => {
    s.play(FENRIR, at(1, 2)).play(FENRIR, at(2, 2)).play(FENRIR, at(3, 2)).end(2);
    s.play(FENRIR, at(4, 2)).play(FENRIR, at(5, 2)).play(FENRIR, at(6, 2)).end();
    s.move(at(8, 2), at(7, 2)).play(DOMINATE_WILL, at(6, 2));
    s.play(ALCHEMIST, at(7, 1)).do({ type: 'cancelFollowup' });
    s.play(ALCHEMIST, at(7, 1)).do({ type: 'followup', at: at(5, 2) }).end(2);
    s.attack(at(6, 2), at(5, 2)); // both die, and both leave a wolf behind
    assert.equal(s.unit(at(5, 2))?.owner, 0);
    assert.equal(s.unit(at(6, 2))?.owner, 1);
  });
});

test('a dispel cannot undo Bounded Lifeforce', () => {
  scenario([LIFEFORCE, TEMPLAR], [CARD.SilverguardSquire], (s) => {
    s.play(LIFEFORCE, at(4, 4)).end(2).play(TEMPLAR, at(1, 2)).end(2);
    s.attack(at(1, 2), at(0, 2));
    const counter = s.lastEvents().filter((e) => e.type === 'AttackAction')[1];
    assert.equal(counter?.damage, 10);
  });
});
