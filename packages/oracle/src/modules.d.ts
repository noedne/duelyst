// Modules that sdk.js loads and that have no types. What the original exports is in original.d.ts.

declare module 'app-module-path' { export function addPath(path: string): void }
declare module 'coffeescript/register' {}
declare module 'coffeescript' {
  export const VERSION: string;
  export function _compileFile(filename: string, sourceMap: boolean): string;
}
declare module 'app/common/logger' { const logger: { enabled: boolean }; export = logger }
declare module 'app/sdk' { const SDK: import('./original').SDK; export = SDK }
declare module 'app/sdk/modifiers/modifierBond' { const cls: import('./original').ModifierClass; export = cls }
declare module 'app/sdk/modifiers/modifierDeathWatchBuffSelf' { const cls: new () => import('./original').GrowingModifier; export = cls }
declare module 'app/sdk/modifiers/modifierProvoke' { const cls: { createContextObject(): object }; export = cls }
declare module 'app/sdk/modifiers/modifierFrenzy' { const cls: { createContextObject(): object }; export = cls }
declare module 'app/sdk/modifiers/modifierDyingWishSpawnEntity' { const cls: { createContextObject(card: { id: number }): object }; export = cls }
declare module 'app/sdk/playerModifiers/playerModifierMechazorBuildProgress' { const cls: { createContextObject(): object }; export = cls }
declare module 'app/sdk/playerModifiers/playerModifierManaModifier' { const cls: { createCostChangeContextObject(more: number, kind: number): object }; export = cls }
declare module 'app/sdk/modifiers/modifierIntensify' { const cls: import('./original').ModifierClass; export = cls }
declare module 'app/sdk/modifiers/modifierOnSummonFromHand' { const cls: import('./original').ModifierClass; export = cls }
