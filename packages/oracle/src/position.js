// Sets up the original in the middle of a game, from the description that the new engine's createPosition() takes.
//
// The original's own puzzles do this in Challenge.setupSession: cards go on the board without being played, and then
// the session is told to look at itself again. Here nothing works until everything is in its place.

const { SDK } = require('./sdk');
const Bond = require('app/sdk/modifiers/modifierBond');
const Intensify = require('app/sdk/modifiers/modifierIntensify');
const Provoke = require('app/sdk/modifiers/modifierProvoke');
const DeathWatchBuffSelf = require('app/sdk/modifiers/modifierDeathWatchBuffSelf');
const DyingWishSpawnEntity = require('app/sdk/modifiers/modifierDyingWishSpawnEntity');
const Frenzy = require('app/sdk/modifiers/modifierFrenzy');
const ManaModifier = require('app/sdk/playerModifiers/playerModifierManaModifier');
const Mechaz0rProgress = require('app/sdk/playerModifiers/playerModifierMechazorBuildProgress');
const SummonFromHand = require('app/sdk/modifiers/modifierOnSummonFromHand');

/**
 * @typedef {import('./original').Session} Session
 * @typedef {import('./original').Card} Card
 * @typedef {import('./views').PositionSetup} PositionSetup
 */

/**
 * @param {Session} session new, and already running as authoritative
 * @param {PositionSetup} position
 */
function setUpPosition(session, { players, board = [] }) {
  /** @param {0 | 1} i */
  const player = (i) => ({
    userId: `p${i + 1}`, name: `p${i + 1}`, deck: [{ id: players[i].general }], startingMana: players[i].mana,
    startingHandSize: 0, startingGeneralPosition: players[i].at,
  });
  SDK.GameSetup.setupNewSession(session, player(0), player(1), true);

  /** @type {{ card: Card, wanted: number }[]} */
  const health = [];
  const generals = session.players.map((p) => session.getGeneralForPlayerId(p.getPlayerId()));
  /** @type {(id: number, owner: string | null) => Card} */
  const create = (id, owner) => {
    const card = session.getExistingCardFromIndexOrCreateCardFromData({ id });
    if (owner !== null) card.setOwnerId(owner);
    return card;
  };

  session.players.forEach((p, i) => {
    const { general, maxHealth, health: wanted, hand = [], deck = [] } = players[/** @type {0 | 1} */ (i)];
    const card = /** @type {Card} */ (generals[i]);
    if (maxHealth !== undefined) card.maxHP = maxHealth;
    if (wanted !== undefined) health.push({ card, wanted });
    // A trial asks what the deck was at first, which this doesn't say, so it is taken to be what is left of it.
    /** @type {{ deck: { id: number }[] }} */ (session.gameSetupData.players[i]).deck = [general, ...hand, ...deck].map((id) => ({ id }));
    hand.forEach((id, slot) => session.applyCardToHand(p.getDeck(), { id }, create(id, p.getPlayerId()), slot));
    for (const id of deck) session.applyCardToDeck(p.getDeck(), { id }, create(id, p.getPlayerId()));
    p.setHasStartingHand(true);
  });
  session.players.forEach((p, i) => {
    const general = /** @type {Card} */ (generals[i]);
    for (const [n, { id, durability, triggered = 0 }] of (players[/** @type {0 | 1} */ (i)].artifacts ?? []).entries()) {
      const card = create(id, p.getPlayerId());
      const { x, y } = general.getPosition();
      session.applyCardToBoard(card, x, y);
      card.appliedToBoardByActionIndex = n - 10; // tells artifacts apart, and says which is oldest. Below 0, no action is looked up
      for (const modifier of general.getModifiers()) {
        if (!(modifier instanceof DeathWatchBuffSelf) || modifier.getSourceCardIndex() !== card.getIndex()) continue;
        for (let times = 0; times < triggered; times += 1) modifier.applyManagedModifiersFromModifiersContextObjects(modifier.modifiersContextObjects, general);
      }
      if (durability === undefined) continue;
      for (const modifier of general.getModifiers()) {
        if (modifier && modifier.getMaxDurability() > 0 && modifier.getSourceCardIndex() === card.getIndex()) modifier.setDurability(durability);
      }
    }
  });
  for (const { id, player: owner, at, health: wanted, buffs, provoke = false, rooted = false, frenzy = false, dyingWish, spent = false, exhausted = false } of board) {
    const card = create(id, owner === undefined ? null : `p${owner}`);
    session.applyCardToBoard(card, at.x, at.y);
    if (spent) card.getModifierByType('ModifierCollectableBonusMana').onDepleted(); // as the original's own puzzle does
    if (!exhausted && card.getType() === SDK.CardType.Unit) card.refreshExhaustion();
    if (buffs) session.applyModifierContextObject(SDK.Modifier.createContextObjectWithAttributeBuffs(buffs.atk, buffs.health), card);
    if (provoke) session.applyModifierContextObject(Provoke.createContextObject(), card);
    if (rooted) { // as Sand Trap does
      const stuck = { attributeBuffs: { speed: 0 }, attributeBuffsAbsolute: ['speed'], attributeBuffsFixed: ['speed'] };
      session.applyModifierContextObject({ ...SDK.Modifier.createContextObjectOnBoard(), ...stuck }, card);
    }
    if (frenzy) session.applyModifierContextObject(Frenzy.createContextObject(), card);
    if (dyingWish !== undefined) session.applyModifierContextObject(DyingWishSpawnEntity.createContextObject({ id: dyingWish }), card);
    if (wanted !== undefined) health.push({ card, wanted });
  }
  session.players.forEach((_, i) => {
    const { spellCost, mechaz0rParts = 0 } = players[/** @type {0 | 1} */ (i)];
    const general = /** @type {Card} */ (generals[i]);
    if (spellCost !== undefined) {
      const dearer = ManaModifier.createCostChangeContextObject(spellCost, SDK.CardType.Spell); // as Keshrai Fanblade does
      session.applyModifierContextObject({ ...dearer, durationEndTurn: i + 1, auraIncludeSignatureCards: true }, general);
    }
    for (let n = 0; n < mechaz0rParts; n += 1) {
      session.applyModifierContextObject(Mechaz0rProgress.createContextObject(), general);
      // The first brings what counts them. The next would bring another if that didn't work yet, and it has to count all at once.
      for (const modifier of general.getModifiers()) if (modifier && /MechazorBuildProgress$/.test(modifier.type)) modifier._private.cachedIsActive = true;
    }
  });

  // What these do, they did when their unit arrived. The original's puzzles let them go off again.
  for (const modifier of Object.values(session.modifiersByIndex)) {
    if (!modifier || modifier.isRemoved || !modifier.getCard().getIsPlayed()) continue; // a spent tile's is gone
    if ([SDK.ModifierOpeningGambit, SummonFromHand].some((once) => modifier instanceof once)) modifier.triggered = true;
    if ([Bond, Intensify].some((starting) => modifier instanceof starting)) modifier._private.cachedIsActive = true;
  }
  session.setStatus('active');
  session.syncState();
  for (const { card, wanted } of health) card.setDamage(card.getMaxHP() - wanted);
  session.syncState();
  session.players.forEach((p, i) => {
    // Sunbreaker changes it with an action that the original refuses while nothing is being played.
    const data = p.getSignatureCardData();
    const old = p.getCurrentSignatureCard();
    if (old && data && data.id !== old.getId()) {
      session.removeCardFromSignatureCards(old);
      session.applyCardToSignatureCards(create(data.id, p.getPlayerId()), data);
    }
    p.setIsSignatureCardActive(players[/** @type {0 | 1} */ (i)].spellReady ?? false);
  });
}

module.exports = { setUpPosition };
