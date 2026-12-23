// Coreshatter's abilities, apart from Intensify. Most pair a *when* with a *what*, as in watchers.ts.

import type { ActionType, Card, Modifier, ModifierType, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import { damageOf, isAttack, isDamage, sourceOf, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { belongsTo, cardAt, costOf, has, hasKind, inFrontOf, isActive, onBoard, spellOf, statsOf } from './queries.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { applyModifier, identityOf } from './lifecycle.ts';
import { freeTilesAround, pickSome } from './spawning.ts';
import { createCard, isBlocked, isDoomed, unitsOnBoard, unitStillAt } from './board.ts';
import {
  after, attacking, backstabbing, besideMyGeneral, damaged, dyingWish, endOfEveryTurn, endOfTurn, enemyCastingSpell, killing, myGeneralAttacking,
  myMinionsMoved, myUnitDying, openingGambit, opponentSummoning, replacing, startOfTurn, summoning, whileThere,
} from './when.ts';
import {
  affected, asTiredAs, damage, draw, drawForMe, enemiesAround, enemyGeneral, give, heal, healMyGeneral, healSelf, myGeneral, putInHand, takePlaceOf,
  unitsAround,
} from './what.ts';

const opponentOf = (card: Card) => (card.owner === 0 ? 1 : 0);
const deckOf = (r: Resolver, card: Card): Card[] => r.state.players[card.owner!].deck.map((i) => cardAt(r.state, i));

/** Silently summons a random one of these cards from the deck beside a unit. The card is picked first, even if there is no room. */
function summonOneOf(r: Resolver, card: Card, cards: Card[]): void {
  for (const target of pickSome(r, cards, 1)) {
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, target, option: 'fromDeck' });
    }
  }
}

/** As an enemy is stunned, whether or not the stun takes hold. */
const stunningEnemy = after('before', (r, card, _m, a) => (
  a.type === 'ApplyModifierAction' && (a.modifier?.type === 'ModifierStunned' || a.modifier?.type === 'ModifierStunnedVanar')
  && targetOf(r, a)!.owner !== card.owner));

const EQUIPPING: ReadonlySet<ActionType> = new Set(['PlayCardFromHandAction', 'PlayCardAction', 'PlayCardSilentlyAction']);
const equipping = after('action', (r, card, _m, a) => EQUIPPING.has(a.type) && a.player === card.owner && targetOf(r, a)?.kind === 'artifact');

const leave = (r: Resolver, card: Card) => {
  if (isActive(card)) r.submit({ type: 'RemoveAction', player: card.owner!, target: card, immediate: true });
};
const loseCrystal = (whose: (r: Resolver, card: Card, m: Modifier) => Card[]) => (r: Resolver, card: Card, m: Modifier) => {
  for (const general of whose(r, card, m)) r.submit({ type: 'RemoveManaCoreAction', player: general.owner!, source: card, amount: m.amount! });
};

/** Every tile from a unit to the edge of the board, in the direction of a tile in its row or column. */
function lineTowards(r: Resolver, from: Card, { x, y }: Position): Position[] {
  if (from.x !== x && from.y !== y) return [];
  const step = from.x === x ? { x: 0, y: y < from.y ? -1 : 1 } : { x: Math.sign(x - from.x), y: 0 };
  const line: Position[] = [];
  for (let at = { x: from.x + step.x, y: from.y + step.y }; onBoard(r.ctx, at); at = { x: at.x + step.x, y: at.y + step.y }) line.push(at);
  return line;
}

export const CORESHATTER = {
  // ---- Lyonar ----
  ModifierBandingFlying: whileThere(besideMyGeneral),
  ModifierBandedFlying: { activeIn: 'everywhere', limit: 1 }, // built on Flying in the original
  ModifierFriendsguard: myUnitDying((r, card, m, a) => { // Windcliffe Protector
    if (targetOf(r, a)!.id !== m.card) return;
    r.submit({ type: 'RemoveAction', player: card.owner!, target: card });
    r.submit({ type: 'PlayCardAsTransformAction', player: card.owner!, to: { x: card.x, y: card.y }, summon: m.summon! });
  }),
  ModifierStartTurnWatchImmolateDamagedMinions: startOfTurn((r, card, m) => {
    for (const unit of unitsOnBoard(r).filter((u) => u.owner === card.owner && !u.general && u.damage > 0)) {
      heal(r, card, unit, m.amount!);
      for (const enemy of enemiesAround(r, unit)) damage(r, card, enemy, m.amount!);
    }
  }),
  ModifierMyGeneralAttackWatchSpawnRandomEntityFromDeck: myGeneralAttacking((r, card, m) => { // Radiant Standard
    summonOneOf(r, card, deckOf(r, card).filter((c) => c.kind === 'unit' && costOf(r.ctx, c) === m.amount));
  }),

  // ---- Songhai ----
  ModifierMyMoveWatchAnyReasonDrawCard: after('action', (r, card, _m, a) => myMinionsMoved(r, card, a).includes(card))(drawForMe),
  ModifierBackstabWatchSummonBackstabMinion: backstabbing((r, card, m) => {
    summonOneOf(r, card, deckOf(r, card).filter((c) => (
      c.kind === 'unit' && costOf(r.ctx, c) <= m.amount! && c.modifiers.some(({ type }) => type === 'ModifierBackstab'))));
  }),
  ModifierBackstabWatchApplyPlayerModifiers: backstabbing((r, card, m) => { for (const general of affected(r, card, m)) give(r, general, m.gives); }),
  PlayerModifierTeamAlwaysBackstabbed: { activeIn: 'everywhere', removable: false, limit: 1 }, // an aura
  /** Counts as attacked from behind, wherever the attack comes from. */
  ModifierAlwaysBackstabbed: {
    modify(_r, card, _m, action) { if (isAttack(action) && action.target === card.index) action.noStrikeback = true; },
  },
  ModifierSummonWatchApplyModifiersToRanged: summoning((r, _c, _m, a) => hasKind(targetOf(r, a)!, 'ModifierRanged'))((r, _card, m, a) => (
    give(r, targetOf(r, a)!, m.gives))),
  ModifierMyAttackWatchApplyModifiers: attacking((r, card, m) => give(r, card, m.gives)),
  ModifierStartTurnWatchRemoveEntity: { identity: true, ...startOfTurn(leave) }, // Pandatentiary's Panddos

  // ---- Vetruvian ----
  ModifierEnemyCannotCastBBS: {}, // read by legality.ts
  ModifierDyingWishGoldenGuide: dyingWish((r, card, m) => { // Khanuum-ka
    const player = card.owner!;
    const guides = unitsOnBoard(r).filter((u) => u.owner === player && !u.general && !isDoomed(r, u) && belongsTo(r.ctx, u, m.race!));
    for (const target of pickSome(r, guides, 1)) {
      r.submit({ type: 'RemoveAction', player, target });
      r.submit({ type: 'PlayCardSilentlyAction', player, source: card, to: { x: target.x, y: target.y }, summon: m.summon! });
    }
  }),
  ModifierMyAttackWatchScarabBlast: attacking((r, card, m, a) => {
    const target = targetOf(r, a)!;
    for (const to of lineTowards(r, card, target)) {
      if (to.x !== target.x || to.y !== target.y) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
    }
  }),
  ModifierEquipFriendlyArtifactWatchGainAttackEqualToCost: equipping((r, card, _m, a) => {
    const atk = costOf(r.ctx, targetOf(r, a)!);
    if (atk > 0) applyModifier(r, card, { type: 'Modifier', buffs: { atk } });
  }),
  ModifierStartTurnWatchRestoreChargeToArtifacts: startOfTurn((r, card) => r.submit({ type: 'RestoreChargeToAllArtifactsAction', target: myGeneral(r, card) })),

  // ---- Abyssian ----
  ModifierDyingWishApplyModifiersToGenerals: dyingWish((r, card, m) => { for (const general of affected(r, card, m)) give(r, general, m.gives); }),
  ModifierDyingWishReduceManaCostOfDyingWish: dyingWish((r, card, m) => {
    const hand = r.state.players[card.owner!].hand.flatMap((i) => (i === null ? [] : [cardAt(r.state, i)]));
    for (const held of [...hand, ...deckOf(r, card)]) if (held.modifiers.some(({ type }) => BEHAVIOURS[type].keyword === 'dyingWish')) give(r, held, m.gives);
  }),
  // Chittering Tiller. A general at the edge "moves" to where it is, but not if it is blocked.
  ModifierOpeningGambitMoveEnemyGeneralForward: openingGambit((r, card) => {
    const general = enemyGeneral(r, card);
    const front = inFrontOf(general);
    const [free, to] = onBoard(r.ctx, front) ? [!unitStillAt(r, front), front] : [true, { x: general.x, y: general.y }];
    if (free) r.submit({ type: 'TeleportAction', player: card.owner!, source: general, to });
  }),
  ModifierMyAttackMinionWatchKillTargetSummonThisOnSpace: { limit: 1, ...attacking((r, card, _m, a) => { // Gibbet
    const target = targetOf(r, a)!;
    if (target.general) return;
    const player = card.owner!;
    r.submit({ type: 'KillAction', player, source: card, target });
    r.submit({ type: 'PlayCardSilentlyAction', player, source: card, to: { x: target.x, y: target.y }, summon: card.id, summonWith: identityOf(r, card) });
  }) },

  // ---- Magmar ----
  ModifierMyAttackWatchAreaAttack: attacking((r, card, _m, a) => { // Mortar-maw
    const target = targetOf(r, a)!;
    for (const unit of unitsAround(r, target)) if (unit.owner === target.owner) damage(r, card, unit, statsOf(r.ctx, card).atk);
  }),
  ModifierImmuneToDamageByWeakerEnemies: { // or by weaker friends
    limit: 1,
    modify(r, card, _m, action) {
      const source = sourceOf(r, action);
      if (!isDamage(action) || action.target !== card.index || source?.kind !== 'unit' || source.general) return;
      if (statsOf(r.ctx, source).atk < statsOf(r.ctx, card).atk) action.multiplier = 0;
    },
  },
  ModifierMyOtherMinionsDamagedWatchDamagedMinionGrows: after('afterCleanup', (r, card, _m, a) => { // Oropsisaur
    const target = targetOf(r, a);
    return isDamage(a) && !!target && target !== card && target.owner === card.owner && !target.general && (a.damage ?? damageOf(r, a)) > 0;
  })((r, _card, _m, a) => {
    const minion = targetOf(r, a)!;
    for (const m of minion.modifiers.filter(({ active }) => active)) BEHAVIOURS[m.type].grow?.(r, minion, m);
  }),
  ModifierTakeDamageWatchOpponentDrawCard: damaged((r, card) => draw(r, opponentOf(card))),
  /** Ready to act once it is there, unless it has already acted. */
  ModifierPseudoRush: {
    removable: false,
    cloneable: false,
    limit: 1,
    activated(r, card) {
      if (card.movesMade === 0 && card.attacksMade === 0) r.submit({ type: 'RefreshExhaustionAction', source: card, target: card });
      r.submit({ type: 'SetExhaustionAction', source: card, target: card });
    },
  },

  // ---- Vanar ----
  // Cloudcaller: until any turn ends. A second one in the turn leaves the spell to go back to as it was.
  ModifierOpeningGambitChangeSignatureCardForThisTurn: openingGambit((r, card, m) => {
    const general = myGeneral(r, card);
    const before = spellOf(r.ctx, general);
    if (!has(general, 'PlayerModifierEndTurnWatchRevertBBS')) {
      applyModifier(r, general, { type: 'PlayerModifierEndTurnWatchRevertBBS', durationEndTurn: 1, ...(before === undefined ? {} : { card: before }) });
    }
    general.spell = m.card!;
    r.submit({ type: 'GenerateSignatureCardAction', player: card.owner! });
  }),
  PlayerModifierEndTurnWatchRevertBBS: {
    activeIn: 'everywhere',
    removable: false,
    endTurn(r, general, m) {
      if (m.card === undefined) return;
      general.spell = m.card;
      r.submit({ type: 'GenerateSignatureCardAction', player: general.owner! });
    },
  },
  ModifierOpeningGambitDestroyManaCrystal: openingGambit(loseCrystal(affected)),
  ModifierDyingWishDestroyManaCrystal: dyingWish(loseCrystal(affected)),
  ModifierOpeningGambitBonusManaCrystal: openingGambit((r, card) => r.submit({ type: 'BonusManaCoreAction', player: card.owner!, source: card })),
  ModifierEntersBattlefieldWatchApplyModifiers: { activated(r, card, m) { give(r, card, m.gives); } },
  ModifierEnemyStunWatchTransformThis: { sharesList: true, ...stunningEnemy((r, card, m) => takePlaceOf(r, card, m, card)) },
  ModifierEnemyStunWatchFullyHeal: stunningEnemy((r, card) => { if (card.damage > 0) healSelf(r, card, card.damage); }),
  ModifierStartOpponentsTurnWatchRemoveEntity: { startTurn(r, card) { if (r.state.current !== card.owner) leave(r, card); } }, // Wither
  ModifierKillWatchRefreshExhaustionIfTargetStunned: killing((r, card, _m, a) => { // Resonance Scythe
    if (hasKind(targetOf(r, a)!, 'ModifierStunned')) r.submit({ type: 'RefreshExhaustionAction', source: card, target: card });
  }),

  // ---- Neutral ----
  ModifierEnemySpellWatchHealMyGeneral: enemyCastingSpell(healMyGeneral),
  // Alcuin Fugitive: the last one its owner cast, a Bloodbound Spell too, but none that a card cast.
  ModifierEndTurnWatchGainLastSpellPlayedThisTurn: endOfTurn((r, card) => {
    const last = r.spellsCastThisTurn(card.owner!).at(-1);
    if (last) putInHand(r, card, last.id);
  }),
  ModifierDyingWishDamageGeneral: dyingWish((r, card, m) => r.submit({
    type: 'DamageAction', player: card.owner!, target: myGeneral(r, card), amount: m.amount!,
  })),
  ModifierReplaceWatchShuffleCardIntoDeck: replacing((r, card, m) => r.submit({ type: 'PutCardInDeckAction', player: card.owner!, summon: m.summon! })),
  ModifierOpponentSummonWatchSummonMinionInFront: opponentSummoning((r, card, m, a) => {
    const to = inFrontOf(targetOf(r, a)!);
    if (onBoard(r.ctx, to) && !isBlocked(r, to)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
  }),
  ModifierSummonWatchBurnOpponentCards: summoning()((r, card, m) => { // Mnemovore
    for (let i = 0; i < m.count!; i += 1) r.submit({ type: 'BurnCardAction', player: opponentOf(card) });
  }),
  // Scarzig: once it has killed something and lived, all its owner's Scarzigs grow up, wherever they are.
  ModifierKillWatchAndSurviveScarzig: after('afterCleanup', (r, card, _m, a) => {
    const dead = targetOf(r, a);
    return a.type === 'DieAction' && a.source === card.index && dead?.kind === 'unit' && dead !== card && dead.owner !== card.owner;
  })((r, card, m) => {
    const player = card.owner!;
    const hand = r.state.players[player].hand.flatMap((i) => (i === null ? [] : [cardAt(r.state, i)]));
    for (const target of hand.filter(({ id }) => id === card.id)) {
      r.submit({ type: 'RemoveCardFromHandAction', target }); // done by whoever's turn it is, as are both for the deck
      r.submit({ type: 'PutCardInHandAction', player, summon: m.summon! });
    }
    for (const target of deckOf(r, card).filter(({ id }) => id === card.id)) {
      r.submit({ type: 'RemoveCardFromDeckAction', target });
      r.submit({ type: 'PutCardInDeckAction', target: createCard(r, m.summon!, player) });
    }
    for (const unit of unitsOnBoard(r).filter((u) => u.owner === player && !u.general && !isDoomed(r, u) && u.id === card.id)) {
      r.submit({ type: 'RemoveAction', player, target: unit });
      r.submit({ type: 'PlayCardAsTransformAction', player, to: { x: unit.x, y: unit.y }, summon: m.summon!, summonWith: [asTiredAs(unit)] });
    }
  }),
  // Hsuku: for whoever's turn is ending.
  ModifierEndTurnWatchAnyPlayerHsuku: endOfEveryTurn((r, card, m) => {
    const others = unitsOnBoard(r).filter((u) => u.owner === r.state.current && !u.general && u !== card);
    for (const target of pickSome(r, others, 1)) {
      const [buff, ability] = [m.gives!, m.orGives!].map((list) => list[r.randomInt(list.length)]!);
      give(r, target, [buff!, ability!]);
    }
  }),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
