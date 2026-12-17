// Decks built around cards that get in each other's way. Ordinary random decks rarely bring
// such cards together: when the Core minions went in, themed games found bugs that hundreds
// of ordinary games had missed. Add a theme when you add cards that share a mechanic.
//
// Cards are picked from a theme at random, so a card listed twice comes up twice as often. A few
// themes do this for the card they are about. Changing the order of a list changes the games that
// every seed plays.

import { CARD } from '../../cards/src/index.ts';

export const THEMES: Record<string, number[]> = {
  'deaths and Wraithlings': [CARD.BloodtidePriestess, CARD.SilverguardSquire, CARD.PhoenixFire, CARD.Heartseeker, CARD.Gloomchaser, CARD.Tempest],
  'summoning as turns end': [CARD.AbyssalCrawler, CARD.Pandora, CARD.SilitharElder, CARD.BlisteringSkorn],
  'competing for tiles': [CARD.AbyssalCrawler, CARD.BloodtidePriestess, CARD.Pandora, CARD.PhoenixFire, CARD.PrismaticIllusionist, CARD.Firestarter, CARD.TrueStrike, CARD.Frostburn],
  healing: [CARD.ShadowSisterKelaino, CARD.Sunriser, CARD.Lightchaser, CARD.SunforgeLancer, CARD.SunSisterSterope, CARD.SunSeer, CARD.SundropElixir, CARD.Tempest, CARD.FlamebloodWarlock],
  'hurting what hurts you': [CARD.JadeMonk, CARD.EarthSisterTaygete, CARD.Eclipse, CARD.Tethermancer, CARD.LanternFox, CARD.Khymera, CARD.Tempest, CARD.FrostboneNaga],
  'a wounded general': [CARD.SwornAvenger, CARD.SwornDefender, CARD.RubyRifter, CARD.RedSynja, CARD.FlamebloodWarlock, CARD.Elucidator, CARD.PhoenixFire],
  'Dying Wishes': [CARD.FenrirWarmaster, CARD.AncientGrove, CARD.DarkTransformation, CARD.BloodtidePriestess, CARD.AzureHornShaman, CARD.VorpalReaver, CARD.Tempest, CARD.DeepfireDevourer],
  summoning: [CARD.PortalGuardian, CARD.BlackSolus, CARD.BoreanBear, CARD.GlacialElemental, CARD.VoiceOfTheWind, CARD.MirkbloodDevourer, CARD.CrimsonOculus, CARD.VenomToth, CARD.Gloomchaser],
  'dealing damage': [CARD.SyvrelTheExile, CARD.Envybaer, CARD.CelestialPhantom, CARD.SpectralRevenant, CARD.Facestriker, CARD.CaptainHankHart, CARD.PurgatosTheRealmkeeper, CARD.Sojourner],
  'theft and rebirth': [CARD.TuskBoar, CARD.DominateWill, CARD.SandBurrower, CARD.TrueStrike, CARD.SilitharElder, CARD.YoungSilithar],
  Zeal: [CARD.WindbladeAdept, CARD.SecondSun, CARD.SilverguardKnight, CARD.SuntideMaiden, CARD.Crestfallen, CARD.Blink, CARD.Tempest],
  Infiltrate: [CARD.CrystalCloaker, CARD.Wolfraven, CARD.FrosthornRhyno, CARD.WindSisterMaia, CARD.Blink],
  auras: [CARD.ElyxStormblade, CARD.GolemVanquisher, CARD.ArrowWhistler, CARD.GoldenJusticar, CARD.WoodWen, CARD.SwornAvenger, CARD.SunBloom],
  immunity: [CARD.SilvertongueCorsair, CARD.QuartermasterGauj, CARD.BloodtearAlchemist, CARD.Maw, CARD.Coldbiter, CARD.JadeMonk],
  'spell costs': [CARD.Manaforger, CARD.ArchonSpellbinder, CARD.KeshraiFanblade, CARD.Abjudicator, CARD.ManaVortex, CARD.TrueStrike, CARD.PhoenixFire, CARD.DominateWill, CARD.SunBloom, CARD.ChakriAvatar],
  'minion costs': [CARD.Kujata, CARD.GolemMetallurgist, CARD.Skywing, CARD.AstralCrusader, CARD.Chakkram, CARD.BloodTaura, CARD.FlashReincarnation, CARD.FrostboneNaga, CARD.BloodtearAlchemist, CARD.HealingMystic, CARD.DominateWill, CARD.BluetipScorpion],
  MECHAZ0R: [CARD.HelmOfMECHAZ0R, CARD.WingsOfMECHAZ0R, CARD.CannonOfMECHAZ0R, CARD.SwordOfMECHAZ0R, CARD.ChassisOfMECHAZ0R, CARD.AlterRexx],
  'MECHAZ0R under attack': [CARD.HelmOfMECHAZ0R, CARD.WingsOfMECHAZ0R, CARD.CannonOfMECHAZ0R, CARD.ChassisOfMECHAZ0R, CARD.AlterRexx, CARD.PhoenixFire, CARD.SunBloom, CARD.DominateWill, CARD.FlashReincarnation, CARD.GolemMetallurgist],
  Dervishes: [CARD.EtherealObelysk, CARD.FireblazeObelysk, CARD.WindstormObelysk, CARD.Dunecaster, CARD.OrbWeaver, CARD.ScionsThirdWish, CARD.StarsFury, CARD.IronDervish],
  'obelysks in trouble': [CARD.EtherealObelysk, CARD.FireblazeObelysk, CARD.WindstormObelysk, CARD.StarsFury, CARD.Dunecaster, CARD.DominateWill, CARD.SunBloom, CARD.Tempest, CARD.AbyssalCrawler, CARD.Gloomchaser, CARD.DarkTransformation],
  copies: [CARD.MirageMaster, CARD.FractalReplication, CARD.OrbWeaver, CARD.YoungSilithar, CARD.AncientGrove, CARD.ShadowReflection, CARD.DiretideFrenzy, CARD.ElyxStormblade, CARD.Crestfallen, CARD.Jaxi, CARD.CosmicFlesh],
  'copies of odd things': [CARD.MirageMaster, CARD.FractalReplication, CARD.HundredHandedRakushi, CARD.SilitharElder, CARD.BlazingSpines, CARD.BonechillBarrier, CARD.EtherealObelysk, CARD.EXun, CARD.BeamShock, CARD.SunBloom, CARD.SandSisterSaon],
  'moving others about': [CARD.RepulsorBeast, CARD.HearthSister, CARD.Juxtaposition, CARD.GhostLynx, CARD.SilhouetteTracer, CARD.GravityWell, CARD.ChaosElemental, CARD.SecondSun],
  'choosing targets': [CARD.EphemeralShroud, CARD.ZenRuiTheBlightspawned, CARD.HollowGrovekeeper, CARD.GravityWell, CARD.OnyxBearSeal, CARD.SilverguardSquire, CARD.Panddo, CARD.DiretideFrenzy, CARD.SandSisterSaon, CARD.WindbladeAdept],
  'back from the dead': [CARD.KeeperOfTheVale, CARD.PhoenixFire, CARD.FenrirWarmaster, CARD.DraugarLord, CARD.DarkTransformation, CARD.YoungSilithar, CARD.SwornAvenger, CARD.VorpalReaver, CARD.Tempest, CARD.KeeperOfTheVale],
  walls: [CARD.GravityWell, CARD.BlazingSpines, CARD.BonechillBarrier, CARD.WraithlingSwarm, CARD.SunBloom, CARD.Lightbender, CARD.FractalReplication, CARD.HearthSister, CARD.GreaterFortitude],
  'artifacts coming and going': [CARD.ArtifactHunter, CARD.ImperialMechanyst, CARD.RustCrawler, CARD.Oserix, CARD.ArtifactDefiler, CARD.RashasCurse, CARD.SoulGrimwar, CARD.WildfireAnkh, CARD.AdamantiteClaws, CARD.Coldbiter, CARD.PhoenixFire, CARD.HornOfTheForsaken],
  'decks and hands': [CARD.ReaperOfTheNineMoons, CARD.Dreamgazer, CARD.Unseven, CARD.FenrirWarmaster, CARD.VoidHunter, CARD.MindSteal, CARD.HailstonePrison, CARD.RiteOfTheUndervault, CARD.HeavensEclipse, CARD.AncestralDivination, CARD.WingsOfParadise, CARD.HundredHandedRakushi, CARD.PhoenixFire],
  'remembering spells': [CARD.AlcuinLoremaster, CARD.TwilightSorcerer, CARD.Mindwarper, CARD.Sphynx, CARD.StormKage, CARD.TrueStrike, CARD.DaemonicLure, CARD.RitualBanishing, CARD.Juxtaposition, CARD.JaxTruesight],
  'minions with a nose for cards': [CARD.TheScientist, CARD.ArakiHeadhunter, CARD.AshMephyt, CARD.Zyx, CARD.SnowChaser, CARD.GreaterFortitude, CARD.Juxtaposition, CARD.BloodtearAlchemist, CARD.AzureHerald, CARD.Blink, CARD.RitualBanishing, CARD.SunBloom],
  'helping players': [CARD.SandSisterSaon, CARD.Spelljammer, CARD.Aethermaster, CARD.GroveLion, CARD.GrandmasterKraigon, CARD.DominateWill, CARD.SunBloom, CARD.PhoenixFire, CARD.AstralCrusader, CARD.NightsorrowAssassin],
  'taking over from your general': [CARD.GrandmasterZir, CARD.GrandmasterZir, CARD.PhoenixFire, CARD.Tempest, CARD.SpiralTechnique, CARD.GrandmasterZendo, CARD.GrandmasterNoshRak, CARD.GrandmasterKraigon, CARD.KeshraiFanblade, CARD.KineticSurge, CARD.SoulGrimwar, CARD.Aethermaster],
  'a general with a mind of its own': [CARD.GrandmasterZendo, CARD.GrandmasterZendo, CARD.CycloneMask, CARD.WildfireAnkh, CARD.WindStopper, CARD.SilvertongueCorsair, CARD.StarfireScarab, CARD.PutridDreadflayer, CARD.WoodWen, CARD.BeamShock, CARD.DominateWill, CARD.SunBloom],
  'random abilities': [CARD.Rook, CARD.Grailmaster, CARD.Elkowl, CARD.FractalReplication, CARD.MirageMaster, CARD.SunBloom, CARD.CrystalWisp, CARD.DarkTransformation, CARD.KeeperOfTheVale, CARD.BloodtidePriestess, CARD.Gloomchaser],
  'stronger Bloodbound Spells': [CARD.GrandmasterVariax, CARD.GrandmasterVariax, CARD.AbyssalJuggernaut, CARD.DarkspineElemental, CARD.DarkTransformation, CARD.DominateWill, CARD.Gloomchaser, CARD.LuminousCharge, CARD.SunBloom],
  'spells held off': [CARD.ProphetOfTheWhitePalm, CARD.StormSisterAlkyone, CARD.SandHowler, CARD.AegisBarrier, CARD.PhoenixFire, CARD.KageLightning, CARD.Tempest, CARD.GhostLightning, CARD.DaemonicLure, CARD.BeamShock, CARD.StormKage, CARD.CircleOfLife, CARD.EntropicDecay],
  'ranged units held back': [CARD.WindStopper, CARD.ArrowWhistler, CARD.Grailmaster, CARD.Pandora, CARD.SandBurrower, CARD.RepulsorBeast, CARD.GolemVanquisher, CARD.NightWatcher, CARD.DiretideFrenzy, CARD.StarfireScarab, CARD.GrandmasterNoshRak],
  'healing anywhere': [CARD.Excelsious, CARD.ShadowSisterKelaino, CARD.SundropElixir, CARD.EarthSphere, CARD.CircleOfLife, CARD.Sunriser, CARD.GroveLion, CARD.HealingMystic, CARD.DominateWill, CARD.WingsOfParadise, CARD.TwilightSorcerer, CARD.MindSteal],
  'calling them back': [CARD.ZuraelTheLifegiver, CARD.GrandmasterEmbla, CARD.FenrirWarmaster, CARD.Tempest, CARD.DarkTransformation, CARD.CrystalWisp, CARD.LadyLocke, CARD.Bastion, CARD.NightWatcher, CARD.Moebius, CARD.RitualBanishing],
  'growing with creep': [CARD.AbyssalJuggernaut, CARD.DarkspineElemental, CARD.SunBloom, CARD.DominateWill, CARD.EphemeralShroud, CARD.HearthSister, CARD.WraithlingSwarm, CARD.DarkTransformation, CARD.MirageMaster, CARD.GrandmasterVariax],
  'changing at each turn': [CARD.Moebius, CARD.Bastion, CARD.Rook, CARD.LadyLocke, CARD.GreaterFortitude, CARD.LastingJudgement, CARD.PhoenixFire, CARD.DominateWill, CARD.ShadowReflection, CARD.ChaosElemental, CARD.NightWatcher, CARD.Sunriser],
  'shapeshifting': [CARD.Metamorphosis, CARD.AspectOfTheRavager, CARD.AspectOfTheWyrm, CARD.EggMorph, CARD.EggMorph, CARD.YoungSilithar, CARD.SilitharElder, CARD.HailstonePrison, CARD.DominateWill, CARD.FractalReplication, CARD.KeeperOfTheVale],
  'eggs inside and out': [CARD.EggMorph, CARD.Metamorphosis, CARD.ConsumingRebirth, CARD.HailstonePrison, CARD.SilitharElder, CARD.YoungSilithar, CARD.FractalReplication, CARD.MirageMaster, CARD.DominateWill, CARD.BloodtearAlchemist, CARD.SunBloom],
  'striking everyone': [CARD.BreathOfTheUnborn, CARD.Avalanche, CARD.BoneSwarm, CARD.KineticEquilibrium, CARD.HolyImmolation, CARD.AspectOfTheMountains, CARD.PlasmaStorm, CARD.Decimate, CARD.FountainOfYouth, CARD.StormSisterAlkyone, CARD.EightGates, CARD.Panddo],
  'changed stats': [CARD.DivineBond, CARD.Blindscorch, CARD.SandTrap, CARD.KillingEdge, CARD.Amplification, CARD.Frostfire, CARD.MarkOfSolitude, CARD.Polarity, CARD.InnerFocus, CARD.KaidoAssassin, CARD.Moebius, CARD.FirstSwordOfAkrane, CARD.Treant],
  'readying units': [CARD.TimeMaelstrom, CARD.InnerFocus, CARD.SpiritOfTheWild, CARD.AspectOfTheRavager, CARD.Metamorphosis, CARD.LysianBrawler, CARD.GrandmasterZendo, CARD.DiretideFrenzy, CARD.Magnetize, CARD.MistWalking, CARD.RepulsorBeast],
  'coming back soon': [CARD.NetherSummoning, CARD.ConsumingRebirth, CARD.FenrirWarmaster, CARD.BloodtidePriestess, CARD.Martyrdom, CARD.DarkfireSacrifice, CARD.DanceOfDreams, CARD.GrandmasterZir, CARD.VorpalReaver, CARD.DarkTransformation, CARD.ZuraelTheLifegiver],
  'odd curses': [CARD.GraspOfAgony, CARD.DampeningWave, CARD.LionheartBlessing, CARD.SandTrap, CARD.MarkOfSolitude, CARD.SilverguardSquire, CARD.Blindscorch, CARD.DominateWill, CARD.StarfireScarab, CARD.LysianBrawler, CARD.GrandmasterZendo, CARD.Pyromancer],
  'cards and creep': [CARD.DarkSeed, CARD.Cryogenesis, CARD.TwinStrike, CARD.AurorasTears, CARD.AerialRift, CARD.ShadowNova, CARD.ChromaticCold, CARD.DarkspineElemental, CARD.AbyssalJuggernaut, CARD.SnowChaser, CARD.SkywindGlaives, CARD.SunstoneBracers, CARD.ArrowWhistler],
};
