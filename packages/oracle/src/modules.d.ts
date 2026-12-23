// Modules that sdk.js loads and that have no types. What the original exports is in original.d.ts.

declare module 'app-module-path' { export function addPath(path: string): void }
declare module 'coffeescript/register' {}
declare module 'coffeescript' {
  export const VERSION: string;
  export function _compileFile(filename: string, sourceMap: boolean): string;
}
declare module 'app/common/logger.coffee' { const logger: { enabled: boolean }; export = logger }
declare module 'app/sdk.coffee' { const SDK: import('./original').SDK; export = SDK }
declare module 'app/sdk/modifiers/modifierBond.coffee' { const cls: import('./original').ModifierClass; export = cls }
declare module 'app/sdk/modifiers/modifierIntensify.coffee' { const cls: import('./original').ModifierClass; export = cls }
declare module 'app/sdk/modifiers/modifierOnSummonFromHand.coffee' { const cls: import('./original').ModifierClass; export = cls }
