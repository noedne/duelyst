// Turns an ability as Duelyst's own code describes it (a "context object") into one of ours.
//
// It throws at anything it doesn't know, rather than leave it out. `check.cjs` compares what it makes of the original's
// cards with what was written for them by hand.

/** Texts, looks, and what the class of the ability implies anyway. */
const IGNORED = new Set([
  'type', 'isInherent', 'managedByCard', 'isHiddenToUI', 'hideAsModifierType', 'auraModifierId', 'durationRespectsBonusTurns',
  'spawnSilently', 'manaCostModifierAttributes', 'relatedCards', 'keywordClassesToInclude', 'fxResource', 'isStacking',
  'includeRandomness', 'prioritizeLastTile',
]);
const TEXT = /^(applied)?(name|description|def)|Name$|Description$|description|resource|fx|animId/i;

const AMOUNTS = ['damageAmount', 'healAmount', 'healthChangeAmount', 'amountToGain', 'amountToRemove', 'amountToGive', 'reduceAmount', 'spellDamageChange', 'damageAbsorbAmount', 'bonusDamageAmount', 'growValue'];
const SUMMONS = ['cardDataOrIndexToSpawn', 'cardDataOrIndexToPutInHand', 'cardToBecome'];
const EVERYWHERE = 9;
const KINDS = { 1: 'unit', 5: 'unit', 3: 'spell', 4: 'artifact', 2: 'tile' };
const LOCATIONS = [['activeInDeck', 'deck'], ['activeInHand', 'hand'], ['activeInSignatureCards', 'spell'], ['activeOnBoard', 'board']];

const fs = require('node:fs');
const path = require('node:path');

const plain = (value) => JSON.parse(JSON.stringify(value));

class Unknown extends Error {}

/** Those that do something else than the original's ability of that name. */
const CHANGED = new Set(['ModifierDealDamageWatchControlEnemyMinionUntilEOT', 'ModifierEphemeral', 'ModifierOpeningGambitLifeGive', 'ModifierSpiritScribe',
  'ModifierSummonWatchNearbyApplyModifiers', 'ModifierDyingWishReduceManaCostOfDyingWish',
  'ModifierDynamicCountModifySelfByShadowTilesOnBoard', 'ModifierApplyModifiersToSelfByDynamicBoardCount', 'ModifierAbsorbDamage',
  'ModifierDoubleDamageToMinions', 'ModifierOpeningGambitRetrieveMostRecentSpell']);
/** Where these summon. The kernel knows, unless it is somewhere else than usual. */
const HERE = '0,0';
const AROUND = '-1,0 1,0 0,-1 0,1 -1,-1 1,1 1,-1 -1,1';
const USUAL_TILES = { ModifierDyingWishSpawnEntity: HERE, ModifierD2Rebirth: HERE };

const KEYWORDS = {
  ModifierTranscendance: { buffs: { attacks: 1, moves: 1 } },
  ModifierRanged: { buffs: { reach: 13 } },
  ModifierFlying: { buffs: { speed: 14 } },
  ModifierProvoke: { aura: { to: 'enemies', radius: 1, generals: true, grants: [{ type: 'ModifierProvoked' }] } },
  PlayerModiferCanSummonAnywhere: {
    aura: { to: 'allies', radius: 0, generals: false, kind: 'unit', reaches: ['hand'], grants: [{ type: 'ModifierAirdrop' }] },
  },
  ModifierSandPortal: { summon: 225 },
  ModifierDyingWishGoldenGuide: { race: 3, summon: 260 },
  PlayerModifierPreventSpellDamage: { aura: { to: 'everyone', radius: EVERYWHERE, generals: true, self: true, grants: [{ type: 'ModifierImmuneToSpellDamage' }] } },
};

/** @param {any} SDK */
module.exports = (SDK) => {
  const isSecond = Boolean(process.env.DUELYST_REFERENCE);
  const kindOf = (type) => ({ [SDK.CardType.Unit]: 'unit', [SDK.CardType.Entity]: 'unit', [SDK.CardType.Spell]: 'spell', [SDK.CardType.Artifact]: 'artifact', [SDK.CardType.Tile]: 'tile' })[type] ?? KINDS[type];

  /** The usual value of a flag, which ours don't mention. Another value is something new. */
  const usually = (values, then) => (left, spec) => {
    for (const [key, usual] of Object.entries(values)) {
      if (key in left && left[key] !== usual) throw new Unknown(`${key} ${JSON.stringify(left[key])}`);
      delete left[key];
    }
    then?.(left, spec);
  };
  const flag = (left, key) => {
    const value = left[key];
    delete left[key];
    return value;
  };
  const affects = (mine, theirs) => (left, spec) => {
    const both = [flag(left, mine), flag(left, theirs)];
    spec.affects = ['me', 'opponent'].filter((_, i) => both[i]);
  };
  const cheaper = (by, kind) => ({
    type: 'PlayerModifierManaModifier', bonusMana: 0,
    aura: { to: 'allies', radius: 0, generals: false, kind, reaches: ['hand'], grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -by } }] },
  });
  /** The turns on which damage wears out an artifact. */
  function wear(left, spec) {
    const wears = [flag(left, 'applyArtifactDamageOnYourTurn') ?? true, flag(left, 'applyArtifactDamageOnOpponentTurn') ?? true];
    const safe = ['me', 'opponent'].filter((_, i) => !wears[i]);
    if (safe.length) spec.safeOn = safe;
  }
  const as = (from, to) => (left, spec) => { spec[to] = flag(left, from); };

  /** Rules for types whose fields mean something else. Each takes what it uses out of `left`. */
  const SPECIAL = {
    ModifierCardControlledPlayerModifiers(left, spec) {
      affects('applyToOwnPlayer', 'applyToEnemyPlayer')(left, spec);
      worksIn(left, spec, ['board']);
    },
    ModifierOpeningGambitApplyPlayerModifiers(left, spec) {
      affects('applyToOwnPlayer', 'applyToEnemyPlayer')(left, spec);
      for (const key of Object.keys(left)) if (/^\d+$/.test(key)) delete left[key]; // a text spread by mistake
    },
    ModifierAttackEqualsHealth(left, spec) { spec.buffs = { atk: 0 }; }, // kept up to date by the ability itself
    ModifierCannotBePlayedCataclysm() {},
    ModifierPlayWatchSwapPositions(left, spec) {
      if (flag(left, 'triggerTiming') !== 'onCleanup' || flag(left, 'filters').length || !flag(left, 'triggerForOwner') || flag(left, 'triggerForOppoent')) throw new Unknown('another way to play');
      delete left.repeatCount; // without end
      spec.count = flag(left, 'triggerCount');
    },
    ModifierAugment(left, spec) { spec.summon = flag(left, 'augmentCardData').id; }, // what it gives is with the other spells
    ModifierDynamicCountJoined(left) { joining(flag(left, 'filters')); }, // the same as those of the aura it gives
    ModifierStealCardsOnDamage: usually({ enemyOnly: true, generalOnly: true }),
    ModifierSummonWatchMechsShareKeywordsD2(left, spec) { spec.gives = basicKeywords().map((keyword) => convert(keyword.createContextObject())); },
    ModifierOpeningGambitActivateFollowupsOnlyIfSpellsPlayed() {}, // its card's second choice says so
    ModifierOpeningGambitExecuteSpellEffect(left, spec) { spec.summon = flag(left, 'spellId'); },
    ModifierOpeningGambitApplyModifiersToGeneral: affects('applyToOwnGeneral', 'applyToEnemyGeneral'),
    ModifierDyingWishApplyModifiersToGenerals: affects('includeMyGeneral', 'includeOppGeneral'),
    ModifierOpeningGambitDestroyManaCrystal(left, spec) { spec.affects = [flag(left, 'takeFromOwner') ? 'me' : 'opponent']; },
    ModifierDyingWishDestroyManaCrystal(left, spec) { spec.affects = [flag(left, 'takeFromOwner') ? 'me' : 'opponent']; },
    ModifierOpeningGambitBonusManaCrystal: usually({ giveToOwner: true, amountToGive: 1 }),
    ModifierDyingWishBonusManaCrystal: usually({ amountToGain: 1 }, (left, spec) => { if (flag(left, 'giveToOwner') === false) spec.affects = ['opponent']; }),
    ModifierOpeningGambitDrawArtifactFromDeck: usually({ numArtifacts: 1 }),
    ModifierMyGeneralDamagedWatchDamageNearby: usually({ includeAllies: false }),
    ModifierEndTurnWatchDamageAllMinions: usually({ auraRadius: EVERYWHERE }),
    ModifierEndTurnWatchDamageNearbyEnemy: usually({ damageGenerals: false }),
    ModifierEndTurnWatchHealNearby(left, spec) { if (flag(left, 'healGeneral')) spec.alsoGenerals = true; },
    ModifierKillWatchHealSelf: usually({ includeAllies: false, includeGenerals: true }),
    ModifierKillWatchRefreshExhaustion: usually({ includeAllies: false }, (left, spec) => { if (flag(left, 'includeGenerals')) spec.alsoGenerals = true; }),
    ModifierGrow(left) { delete left.growValue; }, // the buff says so too
    ModifierEndTurnWatchSpawnRandomEntity(left, spec) {
      spec.summonOneOf = flag(left, 'cardDataOrIndicesToSpawn').map(({ id }) => id);
      delete left.cardDataOrIndexToSpawn; // none
    },
    ModifierReduceCostOfMinionsAndDamageThem(left, spec) { spec.gives = [cheaper(flag(left, 'costChange'), 'unit')]; },
    ModifierOpeningGambitApplyModifiersToHand: usually({ applyToOwnPlayer: true, applyToEnemyPlayer: false }, (left, spec) => {
      const kind = flag(left, 'cardType');
      if (kind != null) spec.kind = kindOf(kind);
      as('raceId', 'race')(left, spec);
    }),
    ModifierSpiritScribe: usually({ smartApplication: true }, (left, spec) => { spec.gives = flag(left, 'allModifierContextObjects').map((context) => convert(context)); }),
    ModifierDynamicCountModifySelfByShadowTilesOnBoard(left, spec) { spec.card = flag(left, 'tileCompareId') ?? 40004; },
    ModifierOpeningGambitEquipArtifact(left, spec) { spec.summon = flag(left, 'cardDataOrIndexToEquip').id; },
    ModifierSummonWatchIfLowAttackSummonedBuffSelf: as('maxAttackTrigger', 'amount'),
    ModifierDyingWishAddCardToDeck(left, spec) {
      spec.summon = flag(left, 'cardData')?.id;
      if (flag(left, 'opponentsDeck')) spec.affects = ['opponent'];
    },
    ModifierEndTurnWatchCadenceCorporal: usually({ nearbyOnly: false }),
    ModifierEndTurnWatchSummonMinionInFrontAndBehind: usually({ summonFront: false, summonBehind: true, spawnNearEnemyGeneral: true }),
    PlayerModifierManaModifierUseModifier: usually({ useAllInstancesOfModifierType: true, modifierType: 'ModifierShield' }),
    PlayerModifierManaModifierXPerTurn: as('numPerTurn', 'count'),
    ModifierOpeningGambitAbyssalBomber(left, spec) { spec.card = SDK.Cards.Tile.d2_ShadowTimeless; spec.tiles = [{ x: -1, y: 0 }, { x: 0, y: -1 }, { x: 0, y: 1 }, { x: 1, y: 0 }]; },
    ModifierOnApplySpawnEntities: as('numSpawns', 'count'),
    ModifierOnRemoveSpawnEntities: as('numSpawns', 'count'),
    ModifierStartTurnWatchSpawnEntity: usually({ spawnForOpponent: false }),
    ModifierHexCharm: usually({ spawnForOpponent: true, spawnCount: 1 }, (_, spec) => { expect(tiles(spec.tiles), HERE); delete spec.tiles; }),
    ModifierSpellWatchDynastyStandard(left, spec) { spec.summon = SDK.Cards.Faction1.d2_Recruit; },
    ModifierStartTurnWatchPutCardInHand(left, spec) { spec.summon = flag(left, 'cardData').id; },
    ModifierSummonWatchTransformToDervish: usually({ watchForSelf: true }, (left, spec) => { spec.summon = SDK.Cards.Faction3.d2_IronDervish; spec.race = SDK.Races.Dervish; }),
    ModifierOnRemoveShuffleIntoDeck: as('shuffleCount', 'count'),
    ModifierMyMoveWatchAnyReasonSpawnEntity: usually({ spawnInOldSpace: true, spawnCount: 1 }, (left, spec) => { delete spec.tiles; }),
    ModifierEndTurnWatchTransformUnitsMatchingPattern(left, spec) {
      expect(filtersOf(left), 'isAlly,isMinion');
      as('ifAtleastNumCardsPlayed', 'amount')(left, spec); pattern(left, spec);
    },
    ModifierStartTurnWatchDamageMyGeneral(left, spec) { if (left.managedModifiersContextObjects) spec.gives = flag(left, 'managedModifiersContextObjects').map((context) => convert(context)); },
    ModifierCannotStrikeback(left, spec) {
      expect(flag(left, 'generalsOnly') ?? false, false);
      const [attacks, defends] = [flag(left, 'affectsSource') ?? false, flag(left, 'affectsTarget') ?? true];
      expect(defends, true);
      if (attacks) spec.duelyst2 = true;
    },
    ModifierStackingShadowsBonusDamage(left, spec) {
      const [adds, times] = [flag(left, 'bonusDamageAmount'), flag(left, 'multiplierBonusDamage')];
      if (adds) { expect(times, 1); spec.duelyst2 = true; }
      spec.amount = adds || times;
    },
    Modifier(left, spec) { if (left.maxStacks === 1) { delete left.maxStacks; spec.justOne = true; } if (flag(left, 'canTargetGeneral')) spec.alsoGenerals = true; },
    ModifierKillWatchOmNom(left, spec) { if (flag(left, 'includeGenerals')) spec.alsoGenerals = true; if (flag(left, 'includeAllies')) spec.alsoAllies = true; },
    ModifierOpeningGambitDrawCardFromOpponentDeck: usually({ drawCount: 1 }),
    ModifierAbsorbDamage(left, spec) {
      expect(flag(left, 'countPerTurn') ?? 1, 1);
      if (flag(left, 'minionsOnly')) spec.kind = 'unit';
      if (flag(left, 'isInfinite')) spec.everyTime = true;
    },
    ModifierDamageDealtAdjustment(left, spec) {
      expect(['countPerTurn', 'isInfinite', 'minimumDamage', 'minionsOnly'].map((key) => flag(left, key)).join(), '1,true,0,true');
      spec.amount = flag(left, 'damageAdjustment');
    },
    ModifierIncreaseCostOfMinionsAndBuffThem(left, spec) { spec.gives = [cheaper(-flag(left, 'costChange'), 'unit')]; spec.summonWith = [convert(flag(left, 'buffObject'))]; },
    ModifierHealWatchPutCardInHand(left, spec) { if (left.additionalModifiers) spec.summonWith = flag(left, 'additionalModifiers').map((context) => convert(context)); },
    ModifierEnemyTakeDamageChangeValue(left, spec) { spec.amount = flag(left, 'damageChangeValue'); spec.card = SDK.Cards.Spell.FollowupDamage; },
    ModifierSummonWatchApplyModifiersOnOneSide: usually({ enemySide: true }),
    ModifierOpeningGambitDrawCardFromDeck: usually({ allowOtherFactions: true }),
    ModifierDyingWishReduceManaCostOfDyingWish(left, spec) { spec.gives = [{ type: 'ModifierManaCostChange', buffs: { manaCost: -flag(left, 'reduceAmount') } }]; },
    ModifierStartTurnWatchApplyTempArtifactModifier(left, spec) { spec.gives = [convert(flag(left, 'modifierContextObject'))]; },
    PlayerModifierStartTurnGainBonusMana: as('manaAmount', 'amount'),
    ModifierDyingWishPutCardInHandClean(left, spec) { spec.summon ??= owner; }, // itself, if it names no other
    ModifierTakeDamageWatchCloneSelf(left, spec) { spec.summon = owner; },
    ModifierMyAttackWatchApplyModifiers(left, spec) { if (flag(left, 'applyToGeneral')) spec.affects = ['me']; },
    ModifierOpeningGambitPutCardInHand(left, spec) {
      if (flag(left, 'fillHand')) spec.count = 0; // as many as there is room for
      else as('count', 'count')(left, spec);
      if (spec.count === undefined) delete spec.count;
    },
    ModifierDyingWishEquipArtifact: as('cardDataOrIndexToEquip', 'summon'),
    ModifierGateway: usually({ spawnForOpponent: false }),
    ModifierDealDamageWatchSpawnEntityOnTarget: usually({ enemyOnly: false, excludeGeneral: false }),
    ModifierStartTurnWatchStealGeneralHealth: as('stealAmount', 'amount'),
    ModifierEndTurnWatchDamageAndBuffRandom(left, spec) {
      delete left.attackBuff; delete left.healthBuff; // the buff says so too
      spec.gives = [convert(flag(left, 'modifierContextObject'))];
    },
    ModifierEndTurnWatchSpawnD2Egg(left, spec) { for (const tile of spec.tiles ?? []) delete tile.flipXForP2; delete left.cardDataOrIndexToSpawn.name; },
    ModifierSummonWatchNearbyApplyModifiersOncePerTurn: usually({ useCount: 1 }),
    ModifierOpeningGambitDamageAndApplyModifiers(left) {
      expect(filtersOf(left), 'isAlly,isOther');
      expect(tiles(flag(left, 'pattern')), AROUND);
    },
    ModifierImmuneToDamageFromHigherAttack: as('attackValue', 'amount'),
    ModifierApplyModifiersToSelfByDynamicBoardCount(left, spec) {
      const pattern = tiles(flag(left, 'searchPattern'));
      const isWhole = pattern.split(' ').length === 45 && flag(left, 'useSourcePosition') === false;
      if (!isWhole) expect(pattern, AROUND);
      const filters = filtersOf(left);
      if (filters !== 'isAlly') expect(filters, 'isAlly,hasModifier ModifierWall');
      spec.reaching = { to: 'allies', radius: isWhole ? EVERYWHERE : 1, generals: true, ...(isWhole ? { self: true } : {}), ...(filters === 'isAlly' ? {} : { having: 'ModifierWall' }), grants: [] };
    },
    ModifierOpeningGambitApplyModifiers(left, spec) {
      if (!left.auraIncludeEnemy && !left.auraIncludeGeneral) return;
      const { auraIncludeAlly, auraIncludeEnemy, auraRadius, auraIncludeGeneral, auraIncludeSelf } = left;
      spec.reaching = { to: auraIncludeAlly ? (auraIncludeEnemy ? 'everyone' : 'allies') : 'enemies', radius: auraRadius, generals: auraIncludeGeneral, ...(auraIncludeSelf ? { self: true } : {}), grants: [] };
      for (const key of Object.keys(left)) if (key.startsWith('aura')) delete left[key];
    },
    ModifierApplyModifiersToSelfIfGeneralDamagedThisTurn: usually({ filterAllied: true }),
    ModifierGiveStatsOnPlayArtifactSingleUse: usually({ giveAttack: true, giveHealth: false }),
    ModifierSpellWatchBuffOtherAlliesByRace(left, spec) {
      spec.race = flag(left, 'validRaceId');
      spec.gives = [stats(flag(left, 'atkBuffVal'), flag(left, 'maxHPBuffVal'))];
    },
    ModifierStartTurnWatchDamageBothGenerals: usually({ everyTurn: true }, (left, spec) => {
      const [mine, theirs] = [flag(left, 'allyDamage'), flag(left, 'enemyDamage')];
      expect(mine, theirs);
      spec.amount = mine;
    }),
    ModifierDyingWishRespawnBehindGeneral: usually({ spawnCount: 1 }),
    ModifierOpeningGambitAddRandomCardToHand(left, spec) { spec.summonFrom = [{ token: false, general: false, hidden: false }]; },
    ModifierOpeningGambitApplyModifiersToSelfByDynamicBoardCount: usually({ includeEnemy: true }, (left) => expect(tiles(flag(left, 'searchPattern')), AROUND)),
    ModifierOpeningGambitBuffSelfByHandCount: usually({ useOpponentHand: true }),
    ModifierOpeningGambitGainHighestAttack: usually({ allyOnly: true }),
    ModifierEndTurnWatchApplyModifiers(left, spec) { if (flag(left, 'ownerTurnOnly') === false) spec.affects = ['me', 'opponent']; },
    ModifierEndTurnWatchHealGenerals: usually({ ownerTurnOnly: false }),
    ModifierSpellWatchApplyModifiers(left, spec) {
      const [mine, theirs] = [flag(left, 'onOwnerCast') ?? true, flag(left, 'onOpponentCast') ?? false];
      if (mine && theirs) throw new Unknown('spells of both players');
      if (theirs) spec.affects = ['opponent'];
    },
    ModifierAdjustManaCostByMinionsOnBoard: usually({ friendlyCostAdjustment: 1, enemyCostAdjustment: -1 }, (_, spec) => { spec.buffs = { manaCost: 0 }; }),
    ModifierTakeDamageWatchSpawnRandomToken(left, spec) { if (flag(left, 'useAllD2Tokens')) spec.summonOneOf = tokens(); },
    ModifierTakeDamageWatchDispel(left, spec) { if (flag(left, 'includeGeneral')) spec.alsoGenerals = true; },
    ModifierDyingWishSpawnEntity(left, spec) { if (flag(left, 'noOwner')) spec.duelyst2 = true; },
    ModifierDyingWishApplyD2MechazorPlayerModifiers(left, spec) {
      spec.gives = [{ type: 'PlayerModifierMechazorBuildProgress', amount: 1 }];
      spec.summon = SDK.Cards.Neutral.d2_Mechaz0r;
    },
    ModifierReplaceWatchExecuteActions(left, spec) {
      expect(JSON.stringify(flag(left, 'actionsToExecute')), '[{"type":"RandomDamageAction","generalsOnly":true,"opponentOnly":true,"damageAmount":1},{"type":"RandomDamageAction","canTargetGenerals":false,"opponentOnly":true,"damageAmount":1}]');
      spec.amount = 1;
    },
    ModifierStartTurnWatchSwapGenerals: usually({ everyTurn: true }),
    ModifierDealDamageWhileAttackingWatchTrampleGeneral: usually({ includeCounterAttack: true }),
    ModifierMyAttackWatchKillPattern: usually({ centerOnTarget: true }, pattern),
    ModifierOpeningGambitDealDamageAndSplash: usually({ ignoreEnemies: true, ignoreSelf: true }, (left, spec) => { spec.race = flag(left, 'tribe'); spec.amount = 3; }),
    ModifierReplaceWatchDamagePattern: usually({ enemyOnly: true }, (left) => expect(tiles(flag(left, 'pattern')), tiles(SDK.CONFIG?.PATTERN_WHOLE_COLUMN ?? CONFIG.PATTERN_WHOLE_COLUMN))),
    ModifierSpellWatchDamagePattern: usually({ enemyOnly: true }, (left) => expect(tiles(flag(left, 'pattern')), tiles(SDK.CONFIG?.PATTERN_WHOLE_COLUMN ?? CONFIG.PATTERN_WHOLE_COLUMN))),
    ModifierSituationalBuffSelfIfHaveTribe: as('tribe', 'race'),
    ModifierBuffSelfOnManaAmount: as('manaValue', 'amount'),
    ModifierCostBasedOnAvailableMana(left, spec) { spec.absolute = ['manaCost']; },
    ModifierEndTurnWatchUnspentManaApplyModifiers(left, spec) { spec.gives = flag(left, 'modifierContextObjects').map((context) => convert(context)); },
    ModifierMyAttachWatchDamageUnits: usually({ aroundTarget: true, ignoreSelf: true, ignoreAllies: true }, (left) => expect(tiles(flag(left, 'pattern')), AROUND)),
    ModifierSongweaver: as('numOfCardsToDraw', 'count'),
    ModifierBackupGeneral(left, spec) { worksIn(left, spec, ['board']); },
  };

  const expect = (found, wanted) => { if (found !== wanted) throw new Unknown(`${JSON.stringify(found)} in place of ${JSON.stringify(wanted)}`); };
  const tiles = (pattern) => pattern.map(({ x, y }) => `${x},${y}`).join(' ');
  const filtersOf = (left) => flag(left, 'filters').map(({ type, context }) => [type, ...Object.values(context)].join(' ')).join();
  function pattern(left, spec) { spec.tiles = plain(flag(left, 'pattern')); }
  /** All of Duelyst II's token units, in its own order. */
  const tokens = () => SDK.GameSession.getCardCaches().getIsLegacy(false).getRarity(SDK.Rarity.TokenUnit).getIsPrismatic(false).getIsSkinned(false)
    .getType(SDK.CardType.Unit).getIsGeneral(false).getCards().map((card) => card.getId());
  const stats = (atk, maxHP) => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });

  function worksIn(left, spec, usual) {
    if (!LOCATIONS.some(([key]) => key in left)) return;
    const places = LOCATIONS.filter(([key]) => left[key]).map(([, place]) => place);
    for (const [key] of LOCATIONS) delete left[key];
    if (places.join() !== usual.join()) spec.worksIn = places;
  }

  /** What joins units, from the only kind of filter there is for it. */
  function joining([ally, { type, context }, ...rest]) {
    if (ally.type !== 'isAlly' || type !== 'hasModifier' || rest.length) throw new Unknown('another filter for joined units');
    return context.modifierType;
  }
  /** The classes that the game calls basic keywords. Only artifacts have Timeless. */
  function basicKeywords() {
    const folder = path.join(process.env.DUELYST_REFERENCE, 'app/sdk/modifiers');
    const classes = fs.readdirSync(folder).filter((file) => file !== 'modifierBasicKeywordExplanation.js').map((file) => require(path.join(folder, file)));
    return [...new Map(classes.filter((made) => made?.isBasicKeyword && made.type !== 'ModifierTimeless').map((made) => [made.type, made])).values()];
  }

  function aura(left, inside, type) {
    const made = {
      to: left.auraIncludeAlly ? (left.auraIncludeEnemy ? 'everyone' : 'allies') : 'enemies',
      radius: left.auraRadius ?? 0,
      generals: left.auraIncludeGeneral === true,
    };
    if (left.auraIncludeSelf) made.self = true;
    const kind = left.auraFilterByCardType;
    if (kind != null && !inside.unit) made.kind = kindOf(kind);
    const reach = [...(left.auraIncludeBoard ?? true ? ['board'] : []), ...(left.auraIncludeHand ? ['hand'] : []), ...(left.auraIncludeSignatureCards ? ['spell'] : [])];
    if (reach.length && reach.join() !== 'board') made.reaches = reach;
    if (kind === undefined && !inside.unit && reach.includes('hand') && type === 'Modifier') made.kind = 'unit'; // unless it says otherwise
    const isOnTile = owner !== undefined && SDK.GameSession.getCardCaches().getCardById(owner)?.getType() === SDK.CardType.Tile;
    if (kind === undefined && made.self && isOnTile) made.kind = 'unit'; // likewise, so not the tile itself
    if (type === 'PlayerModifierManaModifierFourOrMoreCostUnits') Object.assign(made, { minCost: 4, kind: 'unit' });
    if (left.auraFilter) Object.assign(made, { to: 'allies', radius: 1, having: joining(left.auraFilter), joined: true });
    const races = left.auraFilterByRaceIds ?? [];
    if (races.length > 1) throw new Unknown('an aura for several tribes');
    if (races.length) [made.race] = races;
    if (left.auraFilterByCardIds?.length) made.only = left.auraFilterByCardIds;
    const having = left.auraFilterByModifierTypes ?? [];
    if (having.length > 1) throw new Unknown('an aura for several abilities');
    if (having.length) [made.having] = having;
    if (left.additionalFilters?.length) throw new Unknown('an aura with a filter of its own');
    made.grants = (left.modifiersContextObjects ?? []).map((context) => convert(context));
    for (const key of Object.keys(left)) if (key.startsWith('aura')) delete left[key];
    delete left.additionalFilters; delete left.modifiersContextObjects;
    return made;
  }

  let owner;
  /** `id` is the card that has the ability. */
  function convert(context, id) {
    if (id !== undefined) owner = id;
    try { return converted(context); } catch (error) {
      if (error instanceof TypeError) throw new Unknown(`${context.type}: ${Object.keys(context).join()}`); // without a field that its rule reads
      if (error instanceof Unknown && !error.message.startsWith('Player') && !error.message.startsWith('Modifier')) error.message = `${context.type}: ${error.message}`;
      throw error;
    }
  }
  function converted(context) {
    const left = { ...context };
    const { type } = left;
    const spec = { type, ...plain(KEYWORDS[type] ?? {}), ...(isSecond && CHANGED.has(type) ? { duelyst2: true } : {}) };
    delete left.duelyst2Version;
    if (left.spawnPattern) {
      const tiles = plain(left.spawnPattern);
      const usual = !isSecond || tiles.map(({ x, y }) => `${x},${y}`).join(' ') === (USUAL_TILES[type] ?? AROUND);
      if (!usual) spec.tiles = tiles;
      delete left.spawnPattern;
    }
    for (const key of Object.keys(left)) if (IGNORED.has(key) || TEXT.test(key) || left[key] == null) delete left[key];
    wear(left, spec);
    if (flag(left, 'durationOnlyOwnerTurn')) spec.ownTurns = true;
    SPECIAL[type]?.(left, spec);
    const mana = type.startsWith('PlayerModifierMana');
    if (mana && 'bonusMana' in left) {
      const { bonusMana } = left;
      spec.bonusMana = bonusMana;
      delete left.bonusMana;
      delete left.costChange;
    }
    if (left.isAura) {
      delete left.isAura;
      if (mana) Object.assign(left, { auraIncludeAlly: true, auraIncludeHand: true, auraIncludeBoard: false, auraRadius: 0 });
      const onBoard = !mana && !left.auraIncludeHand && !left.auraIncludeSignatureCards;
      spec.aura = aura(left, { unit: onBoard && left.auraFilterByCardType === SDK.CardType.Unit }, type);
      if (type === 'ModifierAuraAboveAndBelow') spec.aura.besideGeneralsColumn = true;
    }
    worksIn(left, spec, spec.aura ? ['board'] : ['deck', 'hand', 'spell', 'board']);
    const move = (from, to, change = (value) => value) => {
      if (!(from in left)) return;
      const value = change(left[from]);
      delete left[from];
      if (value !== undefined) spec[to] = value;
    };
    move('attributeBuffs', 'buffs', plain);
    move('attributeBuffsAbsolute', 'absolute');
    move('attributeBuffsRebased', 'rebased');
    move('attributeBuffsFixed', 'fixed');
    move('durationEndTurn', 'durationEndTurn', (n) => n || undefined);
    move('durationStartTurn', 'durationStartTurn', (n) => n || undefined);
    move('isRemovable', 'removable', (is) => (is ? isSecond || undefined : false)); // some can't be by their nature, unless it says so
    move('isCloneable', 'cloneable', (is) => (is ? undefined : false));
    move('bonusMaxManaLimit', 'bonusManaLimit', (n) => n || undefined);
    move('cardDrawChange', 'extraDraws');
    move('replaceCardChange', 'extraReplaces');
    move('resetsDamage', 'heals', (does) => does || undefined);
    move('backstabBonus', 'backstabBonus');
    move('modifiersContextObjects', 'gives', (list) => (list.length ? list.map((context) => convert(context)) : undefined));
    for (const key of AMOUNTS) move(key, 'amount');
    for (const key of SUMMONS) {
      if (!(key in left)) continue;
      const card = left[key];
      delete left[key];
      if (typeof card === 'number') { spec.summon = card; continue; }
      spec.summon = card.id;
      const { id: _, additionalModifiersContextObjects: more, ...rest } = card;
      if (more?.length) spec.summonWith = more.map((context) => convert(context));
      if (Object.keys(rest).length) throw new Unknown(`${type}: a card with ${Object.keys(rest).join()}`);
    }
    move('spawnCount', 'count', (n) => (n === 1 ? undefined : n));
    move('numCards', 'count', (n) => (n === 1 ? undefined : n));
    move('auraRadius', 'radius');
    if ('auraIncludeAlly' in left) {
      // Those that make a list once, rather than keep an aura going.
      for (const [key, usual] of [['auraIncludeAlly', true], ['auraIncludeEnemy', false], ['auraIncludeGeneral', false], ['canTargetGeneral', false]]) {
        if ((left[key] ?? usual) !== usual) throw new Unknown(`${type}: ${key} ${left[key]}`);
        delete left[key];
      }
      if (left.auraIncludeSelf) spec.withSelf = true;
      delete left.auraIncludeSelf;
    }
    move('targetRaceId', 'race');
    const unknown = Object.keys(left);
    if (unknown.length) throw new Unknown(`${type}: ${unknown.map((key) => `${key} ${JSON.stringify(left[key])}`).join(', ')}`);
    return spec;
  }
  return { convert, Unknown };
};
