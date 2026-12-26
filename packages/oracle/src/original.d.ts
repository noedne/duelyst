// Types for the parts of the original engine that this wrapper touches. The original is
// CoffeeScript with no types of its own, so these are written by hand from its code in
// vendor/duelyst/app/sdk, and cover only what the wrapper uses. A member missing here is one
// the wrapper doesn't use yet: add it, after reading it in the original.

export interface Position { x: number; y: number }

/** Private fields, which observe() copies and restores. Caches live here. */
type Private = Record<string, unknown>;

export interface Modifier {
  type: string;
  _private: Private;
  isRemoved: boolean;
  attributeBuffs: Record<string, number> | null;
  attributeBuffsAbsolute: string[] | null;
  attributeBuffsRebased: string[] | null;
  attributeBuffsFixed: string[] | null;
  maxDurability: number;
  durability: number;
  durationEndTurn: number;
  durationStartTurn: number;
  numEndTurnsElapsed?: number;
  numStartTurnsElapsed?: number;
  /** Only on ModifierAbsorbDamage. */
  canAbsorb?: boolean;
  intensifyLevel?: number;
  /** Only on the labels of the Mythrons' trials, each of which has its own way to count. */
  questCompleted?: boolean;
  appliedDescription?: string;
  numMinionsSummoned?: number;
  deathSpellActionCount?: number;
  numBuffSpells?: number;
  numTokensFound?: number;
  /** Only on PlayerModifierManaModifier. */
  bonusMana?: number;
  getIsManagedByAura(): boolean;
  /** Above 0 for what an artifact gives. */
  getMaxDurability(): number;
  setDurability(durability: number): void;
  getSourceCardIndex(): number;
  /** For what happens once, when its card is played. */
  triggered?: boolean;
  getCard(): Card;
}

/** Gives its card a buff each time something dies. The buffs go when it does. */
export interface GrowingModifier extends Modifier {
  modifiersContextObjects: object[];
  applyManagedModifiersFromModifiersContextObjects(gives: object[], card: Card): void;
}

/** For telling which kind a modifier is. */
export type ModifierClass = new () => Modifier;

/** A card wherever it is. Units have the stats; spells, artifacts and tiles don't. */
export interface Card {
  _private: Private;
  position: Position | null;
  damage: number;
  exhausted: boolean;
  movesMade: number;
  attacksMade: number;
  isGeneral: boolean;
  /** Only asked of a mana tile, which has it until it is used. */
  getModifierByType(type: 'ModifierCollectableBonusMana'): { onDepleted(): void };
  getId(): number;
  /** Without what marks a prismatic or skinned copy. */
  getBaseCardId(): number;
  getType(): number;
  /** Null for neutral cards, such as mana tiles. */
  ownerId: string | null;
  getOwnerId(): string | null;
  setOwnerId(id: string): void;
  getIndex(): number;
  getIsPlayed(): boolean;
  /** -1 for a card that no action put there. */
  appliedToBoardByActionIndex: number;
  /** Printed health. Only on entities, as are the two after it. */
  maxHP: number;
  setDamage(damage: number): void;
  refreshExhaustion(): void;
  flushCachedValidTargetPositions(): void;
  getOwner(): Player;
  getPosition(): Position;
  getManaCost(): number;
  getModifiers(): (Modifier | null)[];
  getValidTargetPositions(): Position[];
  getCurrentFollowupCard(): Card | null;
  /** Unit only. */
  getATK?(): number;
  getHP(): number;
  getMaxHP(): number;
  getSpeed(): number;
  getReach(): number;
  getAttacks(): number;
  getMoves(): number;
  getCanMove(): boolean;
  getCanAttack(): boolean;
  /** Each valid move as the path to it, ending where the unit would stand. */
  getMovementRange(): { getValidPositions(board: Board, unit: Card): Position[][] };
  actionMove(to: Position): Action;
  actionAttack(target: Card): Action;
}

export interface Action {
  type: string;
  getIsDepthFirst(): boolean;
  setIncludedRandomness(included: boolean): void;
  getParentAction(): Action | null;
  getOwnerId(): string;
  getSource(): Card | null;
  getTarget(): Card | null;
  getTargetPosition(): Position | null;
  getIsValid(): boolean;
  getValidationMessage(): string;
  /** Damage actions only. */
  getTotalDamageAmount?(): number;
  /** Actions that apply or remove a modifier only. */
  getModifier?(): Modifier | null;
}

export interface Step { setIncludedRandomness(included: boolean): void }

export interface Deck {
  _private: Private;
  /** Indices of cards in hand, by slot. An empty slot is null. */
  hand: (number | null)[];
  drawPile: number[];
  numCardsReplacedThisTurn: number;
  getCardsInHand(): (Card | null)[];
}

export interface Player {
  _private: Private & { eventReceivingCardsOnBoard: Card[] };
  deck: Deck;
  remainingMana: number;
  maximumMana: number;
  isWinner: boolean;
  isCurrentPlayer: boolean;
  signatureCardActive: boolean;
  getPlayerId(): string;
  setHasStartingHand(has: boolean): void;
  setIsSignatureCardActive(active: boolean): void;
  getDeck(): Deck;
  getRemainingMana(): number;
  getCurrentSignatureCard(): Card | null;
  getSignatureCardData(): { id: number } | null;
  getIsSignatureCardActive(): boolean;
  actionDrawStartingHand(mulliganIndices: number[]): Action;
  actionPlayCardFromHand(indexInHand: number, x: number, y: number): Action;
  actionPlaySignatureCard(x: number, y: number): Action;
  actionPlayFollowup(followup: Card, x: number, y: number): Action;
  actionReplaceCardFromHand(indexInHand: number): Action;
}

export interface Board {
  _private: Private;
  cardIndices: number[];
  getUnitAtPosition(at: Position): Card | null | undefined;
  getUnits(): Card[];
  getPositions(): Position[];
}

export interface BufferableEvent { type: string; action: Action }

export interface Session {
  _private: Private & { eventReceivingCardsOnBoard: Card[] };
  index: number;
  status: 'new' | 'active' | 'over';
  turns: unknown[];
  board: Board;
  players: [Player, Player];
  cardsByIndex: Record<string, Card>;
  modifiersByIndex: Record<string, Modifier | null>;
  generateIndex(): number;
  getAreDecksRandomized(): boolean;
  skipSwapCurrentPlayerNextTurn(): void;
  getRandomIntegerForExecution(max?: number, min?: number): number;
  deserializeSessionFromFirebase(data: unknown): void;
  pushBufferableEvent(event: BufferableEvent, options?: unknown): unknown;
  getExecutingAction(): Action | null;
  getExecutingStep(): Step | null;
  getIsBufferingEvents(): boolean | undefined;
  getDeadUnits(playerId: string): Card[];
  getBoard(): Board;
  getCurrentPlayer(): Player;
  getValidatorFollowup(): { getCardWaitingForFollowups(): Card | null };
  setIsRunningAsAuthoritative(authoritative: boolean): void;
  setGameType(type: string): void;
  /** What players started with, kept for replays. */
  gameSetupData: { players: { deck: { id: number }[] }[] };
  setStatus(status: 'active'): void;
  /** Has every card and modifier look at the game again. For setting one up in an unusual way. */
  syncState(): void;
  getGeneralForPlayerId(playerId: string): Card;
  getExistingCardFromIndexOrCreateCardFromData(data: { id: number }): Card;
  applyCardToHand(deck: Deck, data: { id: number }, card: Card, slot: number): void;
  applyCardToDeck(deck: Deck, data: { id: number }, card: Card): void;
  applyCardToSignatureCards(card: Card, data: { id: number }): void;
  removeCardFromSignatureCards(card: Card): void;
  applyCardToBoard(card: Card, x: number, y: number): boolean;
  applyModifierContextObject(context: object, card: Card): void;
  isActive(): boolean;
  isOver(): boolean;
  executeAction(action: Action): void;
  validateAction(action: Action, emitEventWhenInvalid?: boolean): void;
  actionRollbackSnapshot(): Action;
  actionEndTurn(): Action;
}

/** A filtered view of the card cache. Each getter narrows it further. */
export interface CardCache {
  getIsCollectible(is: boolean): CardCache;
  getIsPrismatic(is: boolean): CardCache;
  getIsSkinned(is: boolean): CardCache;
  getIsGeneral(is: boolean): CardCache;
  getCardIds(): number[];
}

export interface PlayerSetup { userId: string; name: string; deck: { id: number }[]; startingMana: number;
  startingHandSize?: number; startingGeneralPosition?: Position }

export interface SDK {
  GameSession: {
    create(): Session;
    reset(): void;
    getInstance(): Session;
    getCardCaches(): { getFaction(faction: number): CardCache };
  };
  GameSetup: { setupNewSession(session: Session, player1: PlayerSetup, player2: PlayerSetup, withoutManaTiles?: boolean): void };
  ModifierOpeningGambit: ModifierClass;
  Modifier: { createContextObjectWithAttributeBuffs(atk?: number, maxHP?: number): object; createContextObjectOnBoard(): object };
  GameType: Record<string, string>;
  CardType: { Unit: number; Spell: number; Artifact: number; Tile: number };
  Factions: { Neutral: number };
  FactionFactory: { generalIdsForFaction(faction: number): number[] };
}
