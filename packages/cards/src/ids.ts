// The original's numbers that several files of cards share. A card named in only one file is there instead.

// ---- Tribes ----
export const [GOLEM, ARCANYST, DERVISH, MECH, VESPYR, STRUCTURE, BATTLE_PET] = [1, 2, 3, 4, 5, 6, 7] as const;

export const FACTION = { lyonar: 1, songhai: 2, vetruvian: 3, abyssian: 4, magmar: 5, vanar: 6, neutral: 100 };

// ---- Units ----
export const PANDDO = 113;
/** Gone at the end of the turn. */
export const WIND_DERVISH = 217;
export const IRON_DERVISH = 225;
export const WRAITHLING = 315;
export const FIEND = 332;
export const EGG = 411;
export const TREANT = 516;
export const BLAZING_SPINES = 524;
export const NIGHT_HOWLER = 535;
export const URSAPLOMB = 553;
export const MECHAZ0R = 19001;
/** Every Obelysk. The original also names a Duplicator Obelysk, which has no card. */
export const OBELYSKS = [214, 215, 216, 230, 242, 243, 253];
/** The structures that Wartech's cards with Build are played as. */
export const BUILDINGS = [46, 52, 147, 153, 248, 255, 349, 356, 443, 450, 551, 559, 11130, 11140];

// ---- Spells and tiles ----
export const SCIONS_WISHES = [20095, 20096, 20097];
export const SHADOW_CREEP = 40004;
export const HALLOWED_GROUND = 40005;
export const PRIMAL_FLOURISH = 40007;
