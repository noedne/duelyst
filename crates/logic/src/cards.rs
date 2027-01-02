//! Reads the engine's card data as rules that the model knows. Anything else is refused by name, and never guessed.

use duelyst_kernel::names::ModifierType as T;
use duelyst_kernel::queries::Context;
use duelyst_kernel::types::{
    Area, Aura, Definition, Does as Effects, Effect, Half, Kind, Location, ModifierSpec, NamedArea, Near, Side, Stat, Targets, TileTarget,
    UnitFilter, UnitTarget, UnitsArea, When, Who,
};

/// How far an aura has to reach to be everywhere.
const COLUMNS: i32 = 9;

pub type Known<X> = Result<X, String>;

/// The engine keeps count of attack below 0, where the model can't. Without health a unit dies.
/// One tile less to go, for the unit itself.
fn is_slower(spec: &ModifierSpec) -> bool {
    let is_plain = spec.aura.is_none() && spec.gives.is_empty() && spec.fixed.is_empty() && spec.absolute.is_empty() && spec.rebased.is_empty();
    is_plain && Stat::ALL.into_iter().all(|stat| spec.buff_of(stat).unwrap_or(0) == if stat == Stat::Speed { -1 } else { 0 })
}
fn is_not_negative(spec: &ModifierSpec) -> Known<()> {
    let is_less = spec.buff_of(Stat::Atk).is_some_and(|by| by < 0);
    if is_less { Err(format!("{:?} that takes attack away", spec.ty)) } else { Ok(()) }
}

/// Damage to the friends around a unit when it dies.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Curse {
    pub damage: i64,
    /// Silence doesn't take it away: that of the original game.
    pub stays: bool,
}
impl Curse {
    fn of(spec: &ModifierSpec) -> Curse {
        Curse { damage: spec.amt().into(), stays: spec.removable == Some(false) }
    }
}

/// Attack and health.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Buff {
    pub atk: i64,
    pub hp: i64,
}
impl Buff {
    fn add(&mut self, other: Buff) {
        self.atk += other.atk;
        self.hp += other.hp;
    }
}

/// Whom a unit counts for its attack, each for 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Company {
    /// Those next to it, the General too.
    Near,
    /// Walls, wherever they are and also silenced ones.
    Walls,
}

/// After what a unit does something that the model doesn't follow, often by chance. Unless it is `risky`, none of it can hurt or
/// heal a General at once.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Baffles {
    /// It can change who wins in the same step, so the model doesn't say that either.
    pub risky: bool,
    /// What it does is to stop whatever would hurt or kill it.
    pub shield: bool,
    /// Theirs is nothing to us: it does this only in its player's turn, or for its player's next one.
    pub ours: bool,
    /// It is moved, or a minion of its side is.
    pub moves: bool,
    pub team_moves: bool,
    /// Anyone on its side attacks.
    pub team_attacks: bool,
    /// Its player plays a card, itself too.
    pub plays: bool,
    /// It strikes and somebody dies.
    pub kills: bool,
    /// Someone on the other side is hurt, and then it heals its General.
    pub foes_hurt: bool,
    /// It is attacked, whether that does damage or not.
    pub attacked: bool,
    pub dies: bool,
    pub hurt: bool,
    /// Then it silences whoever did that.
    pub silences: bool,
    pub general_hurt: bool,
    /// Another minion of its side is hurt.
    pub others_hurt: bool,
    /// It attacks or strikes back, or does so to a minion.
    pub strikes: bool,
    pub strikes_minions: bool,
}
const NOTHING: Baffles = Baffles {
    risky: false,
    shield: false,
    ours: false,
    moves: false,
    team_moves: false,
    team_attacks: false,
    plays: false,
    kills: false,
    foes_hurt: false,
    attacked: false,
    dies: false,
    hurt: false,
    silences: false,
    general_hurt: false,
    others_hurt: false,
    strikes: false,
    strikes_minions: false,
};
/// What these two do where the model doesn't follow it: see `Position::is_plain()`.
const JUMPS: Baffles = Baffles { hurt: true, ..NOTHING };
const STABS: Baffles = Baffles { hurt: true, attacked: true, risky: true, ..NOTHING };
/// Abilities that do nothing as long as something doesn't happen: see `Position::check_mixtures()`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Waits {
    /// Someone is healed, or nobody can be.
    pub healing: bool,
    /// An enemy is stunned.
    pub stun: bool,
    /// Once it has moved, nobody can attack it.
    pub moves: bool,
    /// Another of this tribe is on its side.
    pub tribe: Option<u32>,
    /// Another minion comes to its side, or one of this tribe.
    pub summons: bool,
    pub summons_of: Option<u32>,
    /// Its player casts a spell, or plays an artifact.
    pub spells: bool,
    pub artifacts: bool,
    /// A card with a Dying Wish is in its player's hand or deck when it dies.
    pub wishes: bool,
    /// A minion that costs 4 or more, likewise.
    pub dear_minions: bool,
    /// The other player draws a card from the deck.
    pub draws: bool,
    /// Something that only happens in its player's turn, or only matters then. That is nothing to us if it is theirs.
    pub ours: bool,
}

/// When a unit stuns those that hit it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chills {
    /// In the original: only who chooses to attack it.
    Attackers,
    /// In Duelyst II: whoever hurts it, also by striking back.
    WhoeverHurtsIt,
}

/// Who is watched for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Watched {
    Card(u32),
    Race(u32),
    /// Whose printed attack is at most this.
    Weak(i64),
    /// From the hand, with an Opening Gambit or a choice as it is played.
    Opens,
}

/// The cards that something is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Goods {
    #[default]
    Spells,
    Artifacts,
    /// All of them, or only those of a tribe.
    Minions(Option<u32>),
}
impl Goods {
    pub fn of(kind: Kind, race: Option<u32>) -> Option<Goods> {
        match (kind, race) {
            (Kind::Spell, None) => Some(Goods::Spells),
            (Kind::Artifact, None) => Some(Goods::Artifacts),
            (Kind::Unit, race) => Some(Goods::Minions(race)),
            _ => None,
        }
    }
    pub fn has(self, rule: &Rule) -> bool {
        match self {
            Goods::Spells => rule.is_spell(),
            Goods::Artifacts => rule.artifact.is_some(),
            Goods::Minions(race) => rule.is_unit && race.is_none_or(|race| rule.race == Some(race)),
        }
    }
}

/// What a unit's abilities do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Traits {
    pub provoke: bool,
    pub ranged: bool,
    pub frenzy: bool,
    /// Its attack goes through a whole line.
    pub blast: bool,
    pub flying: bool,
    /// Its attack is its health, before what is added to it.
    pub bonded: bool,
    /// Generals can't hurt it by attacking or striking back.
    pub unafraid: bool,
    /// Nothing hurts it.
    pub immune: bool,
    /// It makes things worse for the other player, but only after this turn if that isn't us.
    pub hampers: bool,
    /// Attack for some of those on its side.
    pub company: Option<Company>,
    /// Healing for its General when it attacks.
    pub tends: i64,
    /// Damage to the other General when it strikes back.
    pub spite: i64,
    /// What it waits for, if the model refuses that. Without that it does nothing.
    pub waits: Waits,
    /// What a minion can't take goes to its General.
    pub trample: bool,
    /// 2 damage to all joined to its target, and it swaps places with the farthest.
    pub joined: bool,
    pub backstab: i64,
    pub double_to_minions: bool,
    /// Not only of its attacks: Duelyst II's.
    pub doubles_all: bool,
    /// Attack next to its own General.
    pub zeal: i64,
    pub by_attacking: Buff,
    pub by_deaths: Buff,
    /// As `by_deaths`, but given after it was silenced.
    pub growth: Buff,
    pub by_summons: Buff,
    /// For each spell of its own player, before that does anything, and for each of the other's.
    pub by_spells: Buff,
    pub by_their_spells: Buff,
    /// Whenever anyone is healed, whoever it is, after all else that the command does.
    pub by_heals: Buff,
    /// What all others of a tribe on its side get for each spell of its player, before that does anything.
    pub tutors: Buff,
    pub tutors_race: Option<u32>,
    /// Damage to the enemy General and healing for its own for each spell of its player, before that does anything.
    pub leeches: i64,
    /// Whoever it attacks or strikes back at is silenced first.
    pub hushes: bool,
    /// Ranged enemies have to attack it.
    pub lures: bool,
    /// Who counts for that, if not anyone.
    pub summons_of: Option<Watched>,
    /// `by_summons` is for what the other player summons.
    pub jealous: bool,
    /// Damage to the other General for each unit that its player summons.
    pub stings: i64,
    /// Damage to an enemy minion, by chance which, for each that comes to its side and is of `waits.summons_of`.
    pub hurls: i64,
    /// Attack whenever its General is hurt, and whenever it is hurt itself.
    pub by_wounds: i64,
    pub by_hits: i64,
    /// It goes to a tile by chance whenever it is hurt.
    pub jumps: bool,
    /// Damage to an enemy minion, by chance which, whenever it is hurt, and whether that can also be the General.
    pub stabs: i64,
    pub stabs_generals: bool,
    /// As much attack as its General takes damage.
    pub rages: bool,
    /// Attack while it stands on the other side's half of the board, without the middle.
    pub infiltrates: i64,
    /// There it can also move and attack twice.
    pub infiltrates_twice: bool,
    /// A card for its owner's hand when it dies there.
    pub returns: Option<u32>,
    /// On a General: its next minion from the hand costs less, and is hurt.
    pub flash: bool,
    /// On a General: its next spell from the hand costs 1 less.
    pub thrift: bool,
    /// On a General: its next minion from the hand costs so much less.
    pub discount: i64,
    /// Damage to the enemy General for each death, and as much healing for its own.
    pub mourns: i64,
    /// On a General: how often each new minion on its side gets `BLESSING` and Provoke until the turn ends.
    pub blessed: i64,
    /// Its player's spells cost 1 less, or other cards.
    pub forges: bool,
    /// The first few cards from the hand that its player makes cheaper by it cost 1 less, each turn.
    pub forges_times: i64,
    /// Which cards, for both.
    pub forges_for: Goods,
    pub rush: bool,
    /// It can move and attack twice.
    pub celerity: bool,
    /// Whatever it damages dies, but for Generals.
    pub deadly: bool,
    /// The cards that it draws for each blow next to its General.
    pub scholar: i64,
    /// Damage to its neighbours on its own side when it dies.
    pub curse: Curse,
    /// The cards that its player draws when it dies.
    pub wills: i64,
    /// When it dies in our turn: damage to our General if it is theirs, and healing for ours if it is ours.
    pub sirens: i64,
    /// When it dies: damage to the other General, and as much healing for its own.
    pub laments: i64,
    /// A card for its player's hand for each of its player's spells that does damage.
    pub collects: Option<u32>,
    /// Attack for all others on its side, wherever they are, or only for those of a tribe, and whether that includes the General.
    pub rallies: i64,
    pub rallies_race: Option<u32>,
    pub rallies_generals: bool,
    /// When it dies, the General of the other side goes to its tile.
    pub teleports: bool,
    /// A unit comes next to it, by chance where, whenever another dies. The model doesn't follow what comes after that.
    pub moons: bool,
    pub baffles: Baffles,
    /// Damage to the enemies next to it whenever anyone is healed.
    pub burns: i64,
    /// Units of this tribe on its side provoke as well.
    pub emboldens: Option<u32>,
    /// A structure: it can't move, and its attack is 0 whatever it is given. Silence doesn't change that.
    pub still: bool,
    /// It goes only one tile.
    pub slow: bool,
    /// Whom it can choose to attack.
    pub aims: Aims,
    /// Nobody can choose to attack it, or only while it is hurt.
    pub hides: Option<Hides>,
    /// Damage to the other General for each minion that it damages.
    pub pierces: i64,
    /// Its General is healed by as much damage as it does.
    pub drains: bool,
    /// Double damage to minions that silence doesn't take away.
    pub doubles: bool,
    /// It does no damage to Generals. Silence doesn't take that away either.
    pub harmless: bool,
    /// It has no speed.
    pub rooted: bool,
    /// Its health has been made equal to its attack.
    pub resized: bool,
    /// So was its attack. Then attack that follows health changes nothing, or it depends on what came first.
    pub rearmed: bool,
    /// Something has taken attack away from it, even if it has some left.
    pub lessened: bool,
    /// The tile that it leaves where it dies. `Position::read` checks that this is Shadow Creep.
    pub leaves: Option<u32>,
    /// The same where it kills an enemy minion, by attacking or by striking back.
    pub fells: Option<u32>,
    /// It has 1 more attack and health for each Shadow Creep of this kind on its side.
    pub shades: Option<u32>,
    /// Shadow Creep that it makes under itself or next to it as its player's turn ends: too late to hurt anyone. `Position::read` checks that it is.
    pub spreads: Option<u32>,
    /// The unit that it leaves there. `Position::read` tells the two apart.
    pub leaves_unit: Option<u32>,
    /// The artifact that its General gets when it dies. Only followed for the enemy's: see `equip_those_left()`.
    pub equips: Option<u32>,
    /// Spells of the other side can't be aimed at it.
    pub aloof: bool,
    /// No spell can be aimed at it.
    pub closed: bool,
    /// Spells do no damage to it.
    pub warded: bool,
    /// Its player's minions cost 1 less, and it hurts those from the hand by 1.
    pub cheapens: bool,
    /// The next minion summoned next to it is ready, and does no damage to Generals.
    pub spurs: bool,
    /// Parts of MECHAZ0R for its player when it dies, and the card that five of them bring to the hand.
    pub parts: i64,
    pub builds: Option<u32>,
    /// It does something as the turn ends, which isn't known. That only matters to a win that comes then.
    pub later: bool,
    /// It is taken away as the turn ends, which is no death.
    pub vanishes: bool,
    /// It can't move, and goes away when silenced, which isn't a death.
    pub wall: bool,
    /// It stuns a minion next to it that attacks it, or that hurts it in any way.
    pub chills: Option<Chills>,
    /// It can't move or attack, but strikes back.
    pub stunned: bool,
    pub silenced: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Aims {
    #[default]
    Anyone,
    Minions,
    Generals,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hides {
    Always,
    WhileUnhurt,
}

/// What happens when a minion is played from the hand, besides its follow-up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gambit {
    DamageNearby(i64),
    /// To the minion in front of it, whoever's it is.
    DamageInFront(i64),
    /// To our General, and to theirs.
    DamageGenerals {
        ours: i64,
        theirs: i64,
    },
    HealOurGeneral(i64),
    /// Our other minions next to it provoke from now on.
    Provoke,
    PutInHand {
        card: u32,
        count: i64,
    },
    /// All around it, on both sides, is silenced.
    DispelNearby,
    /// Our artifacts are as good as new.
    RefreshArtifacts,
    /// The enemy General loses an artifact, by chance which.
    RemoveArtifact,
    /// A random artifact from the deck.
    DrawArtifact,
    /// The spell that was cast last, whoever did it.
    RetrieveSpell,
    /// Spells do no damage to anyone who is there.
    Ward,
    /// For our other minions, or only for those next to it.
    Buff {
        buff: Buff,
        near: bool,
    },
    /// Our other minions next to it are destroyed, and for each of them it gets this.
    Sacrifice(Buff),
    /// Each minion that comes to our side after it gets `BLESSING` and Provoke, until the turn ends.
    Bless,
}
/// What Lady Locke gives, besides Provoke.
pub const BLESSING: Buff = Buff { atk: 1, hp: 1 };

/// What a chosen unit has to stand next to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    /// The minion that was just played.
    Source,
    OurGeneral,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    Unit {
        side: Side,
        generals: bool,
        race: Option<u32>,
        /// Only this card.
        only: Option<u32>,
        near: Option<Beside>,
        /// None of those that could be chosen has less attack.
        weakest: bool,
        most_atk: Option<i64>,
        /// With Ranged, and not silenced.
        ranged: bool,
        /// Another on the side of the first, which there must be.
        side_of_source: bool,
        /// The second of two units, which there must be, on whichever side.
        other: bool,
        /// Only those that have lost health, or only those that haven't.
        damaged: Option<bool>,
        /// Only if the tile in front of our General is free.
        into_front: bool,
    },
    /// A free tile, no farther than this from our General or from the unit that goes there.
    Tile { within: Option<i32> },
    /// Where nine tiles fit around it.
    Middle,
    /// Any tile, whatever stands on it: next to the minion just played, or one with something on it.
    Spot { near_source: bool, occupied: bool },
    /// The lower left of four tiles.
    Square,
    /// It makes no difference where.
    Anywhere,
    /// A free tile next to one of us, or next to the one that was chosen just before.
    Place { first: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tiles {
    Chosen,
    /// Four, from the chosen one.
    Square,
    AroundOurGeneral,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Does {
    Damage(i64),
    Heal(i64),
    /// After any damage that the card does.
    HealOurGeneral(i64),
    Buff(Buff),
    /// Only for those of this tribe, or only for all others.
    BuffTribe {
        race: u32,
        others: bool,
        buff: Buff,
    },
    /// Our General has this attack and health in place of its own, and is healed completely.
    Rebase(Buff),
    /// Attack for each artifact that our General wears.
    BuffPerArtifact(i64),
    /// So much for each time that anyone was hurt this turn, on either side.
    BuffPerHit(Buff),
    /// Its attack becomes 0. What others give it still counts, and so does what it gets later. Only for minions: on a General it would
    /// depend on when an artifact came.
    Blind,
    Stun,
    /// Double damage to minions, for our General.
    Double,
    /// No damage to Generals.
    Harmless,
    Silence,
    /// Whatever is on some tiles is silenced, Generals too. Creep and mana tiles go away.
    Dispel(Tiles),
    Blast,
    Provoke,
    Frenzy,
    /// Whatever it damages dies, but for Generals.
    Deadly,
    /// Damage to the enemies next to it.
    DamageAround(i64),
    HealthBecomesAttack,
    /// Its attack becomes its health, without damage, and its health its attack.
    SwapStats,
    /// This card takes its place, on the same side and as tired. That isn't a death.
    Transform(u32),
    /// Another of its own card takes its place, as its card says, on the same side and as tired. That isn't a death.
    Renew,
    /// An egg takes its place, or what is in it if it is one.
    /// Puts a minion in an egg, or hatches what is in one. Then it gives this much mana.
    Egg {
        mana: i64,
    },
    /// It goes back to its owner's hand. That isn't a death.
    ReturnToHand,
    /// A card of it comes to our hand, with `KEPT_STATS` for good and for `KEPT_COST`. See `kept()`.
    CopyToHand,
    /// It dies, and another of the same card comes there on our side, with this attack and health for good.
    Take(Buff),
    /// It changes sides, with the weaker enemy minions next to it.
    Exchange,
    /// It changes sides alone.
    Convert,
    SwapWithSource,
    ToFrontOfGeneral,
    ToBehindGeneral,
    PutInHand(u32),
    GeneralGoes,
    SourceGoes,
    Rotate(i64),
    SummonInFrontOfEnemies(u32),
    Summon(u32),
    /// Our tile of this kind on each of four tiles, in place of any that is there. `Position::read` checks that it is Shadow Creep.
    Spread(u32),
    /// So many of this unit come next to our General, by chance where, as far as there are free tiles.
    Scatter(u32, usize),
    /// The same once more.
    SummonAgain,
    /// Another comes that is just like the unit chosen first, but tired.
    Clone,
    Draw(i64),
    /// So many of these from the deck, by chance which.
    Fetch(Goods, i64),
    Kill,
    /// It dies, and its General is healed by as much health as it had.
    Martyr,
    /// It can move and attack again.
    Ready,
    AddHealthToAttack,
    AttackFollowsHealth,
    Fly,
    Unafraid,
    Immune,
    /// Next to our General it draws a card for each blow.
    Scholar,
    /// It gets this for each other minion that dies.
    Grow(Buff),
    /// Damage to its neighbours on its own side when it dies.
    Curse(Curse),
    /// It dies, and comes back as the turn ends: too late to do or to change anything.
    Consume,
    SourceBecomesCopy,
    /// Our next minion from the hand costs `FLASH` less and is hurt by as much, if no other card comes first.
    Flash,
    /// Our next minion from the hand costs so much less, even if other cards come first. Several add up, and one minion uses them all.
    Discount(i64),
    /// Our hand is replaced by the cards in the enemy's.
    StealHand,
    /// Our next spell costs 1 less, also a Bloodbound Spell if that is said here.
    Thrift {
        bloodbound: bool,
    },
}
impl Does {
    /// Whether it makes no difference where anyone stands, neither for this nor for what comes of it.
    fn is_plain(&self) -> bool {
        let hurts_or_helps = matches!(
            self,
            Does::Damage(_) | Does::Heal(_) | Does::HealOurGeneral(_) | Does::Buff(_) | Does::Deadly | Does::Kill | Does::Stun | Does::Draw(_)
        );
        hurts_or_helps
            || matches!(
                self,
                Does::BuffPerHit(_) | Does::Blast | Does::Frenzy | Does::Fly | Does::Provoke | Does::Silence | Does::Ready | Does::PutInHand(_)
            )
    }
    /// Said for each of them, without a rule for all others: whoever adds one has to decide.
    pub fn nature(&self) -> Nature {
        let none = Nature::default();
        match self {
            Does::Buff(buff) | Does::BuffTribe { buff, .. } => Nature { kills: buff.hp < 0, ..none },
            Does::Damage(_) | Does::DamageAround(_) | Does::Kill | Does::Consume | Does::Take(_) => Nature { kills: true, ..none },
            Does::Martyr => Nature { kills: true, heals: true, ..none },
            Does::Rotate(_) => Nature { kills: true, by_tile: true, moves: true, ..none },
            Does::SwapStats => Nature { kills: true, converts: true, ..none },
            Does::HealthBecomesAttack | Does::AddHealthToAttack | Does::AttackFollowsHealth => Nature { converts: true, ..none },
            Does::Heal(_) | Does::HealOurGeneral(_) | Does::Rebase(_) => Nature { heals: true, ..none },
            Does::Exchange | Does::Convert => Nature { changes_sides: true, ..none },
            Does::SwapWithSource | Does::ToFrontOfGeneral | Does::ToBehindGeneral | Does::SourceGoes => Nature { moves: true, ..none },
            // Our General goes somewhere by itself, and nothing waits for that.
            Does::GeneralGoes => none,
            Does::BuffPerArtifact(_)
            | Does::BuffPerHit(_)
            | Does::Blind
            | Does::Stun
            | Does::Double
            | Does::Harmless
            | Does::Silence
            | Does::Dispel(_) => none,
            Does::Blast | Does::Provoke | Does::Frenzy | Does::Deadly | Does::Fly | Does::Unafraid | Does::Immune | Does::Scholar => none,
            Does::Transform(_)
            | Does::Renew
            | Does::Egg { .. }
            | Does::ReturnToHand
            | Does::CopyToHand
            | Does::SourceBecomesCopy
            | Does::Ready
            | Does::Grow(_)
            | Does::Curse(_) => none,
            Does::Summon(_) | Does::SummonInFrontOfEnemies(_) | Does::SummonAgain | Does::Clone | Does::Spread(_) | Does::Scatter(..) => none,
            Does::PutInHand(_) | Does::Draw(_) | Does::Fetch(..) | Does::Flash | Does::Discount(_) | Does::StealHand | Does::Thrift { .. } => none,
        }
    }
    /// Whether whoever it reaches is hurt by the card itself.
    pub fn hurts(&self) -> bool {
        matches!(self, Does::Damage(_) | Does::DamageAround(_) | Does::Rotate(_) | Does::Martyr)
    }
    pub fn changes_sides(&self) -> bool {
        self.nature().changes_sides
    }
    pub fn can_kill(&self) -> bool {
        self.nature().kills
    }
}
/// What something does has in common with others, for the refusals in `position/mixtures.rs`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Nature {
    /// A unit can die of it at once.
    pub kills: bool,
    /// Those that it hurts or kills die tile by tile, not all together.
    pub by_tile: bool,
    /// It moves a unit.
    pub moves: bool,
    /// It heals a unit that is there.
    pub heals: bool,
    /// Attack comes from health, or the other way round.
    pub converts: bool,
    pub changes_sides: bool,
}
pub const FLASH: i64 = 2;
pub const KEPT_STATS: Buff = Buff { atk: 1, hp: 1 };
const KEPT_COST: i64 = 1;
const KEPT: u32 = 1 << 24;
/// What stands for a card that `Does::CopyToHand` gives, as it isn't the same as one that is only printed like it.
pub fn kept(id: u32) -> u32 {
    id | KEPT
}
/// The card itself, also of one that was given like that.
pub fn printed_id(id: u32) -> u32 {
    id & !KEPT
}
/// What a card in the hand is in the model.
pub fn held_id(card: &duelyst_kernel::types::Card) -> u32 {
    let is =
        |m: &duelyst_kernel::types::Modifier, stat: Stat, value: i64| m.absolute.contains(&stat) && m.buff_of(stat).map(i64::from) == Some(value);
    let is_kept = card.modifiers.iter().any(|m| is(m, Stat::Atk, KEPT_STATS.atk) && is(m, Stat::MaxHp, KEPT_STATS.hp));
    if is_kept { kept(card.id) } else { card.id }
}
const MANA_TILE: u32 = 40001;

/// All of the units that something happens to, without a choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Group {
    pub side: Side,
    pub generals: bool,
    pub minions: bool,
    /// Only on our half of the board, or only on theirs.
    pub half: Option<bool>,
    /// Only those with no more attack than this.
    pub most_atk: Option<i64>,
    /// Only in the column of the enemy General.
    pub column: bool,
    /// Only in the row of our General.
    pub row: bool,
    /// Only those that aren't next to a General, whichever it is.
    pub away: bool,
    /// Only those next to a mana tile, also to one whose mana is gone.
    pub near_tiles: bool,
    /// Only those on the nine tiles around the one that was chosen.
    pub block: bool,
    /// Only so many of them, by chance which. There have to be that many.
    pub some: Option<i64>,
}

/// One choice, and what it does.
#[derive(Clone, PartialEq, Debug)]
pub struct Stage {
    pub pick: Pick,
    pub group: Option<Group>,
    pub does: Vec<Does>,
    /// For each of these, whether it only happens to one side.
    pub only: Vec<Side>,
    /// Whether it is a spell aimed at a unit, which not every unit can be chosen for.
    pub aimed: bool,
}

/// What our General gets from an artifact.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Artifact {
    pub atk: i64,
    pub backstab: i64,
    /// Attack while a unit stands behind.
    pub backed: i64,
    /// That unit follows, whoever's it is, when our General moves by itself.
    pub leads: bool,
    /// Attack for our minions next to our General.
    pub banner: i64,
    pub blast: bool,
    /// Healing for its General whenever that kills an enemy minion.
    pub heals: i64,
    /// Attack for its General whenever a minion dies, until it breaks.
    pub reaps: i64,
    /// It doesn't wear down in our own turn.
    pub safe: bool,
    /// A unit comes next to its General, by chance where, whenever that does damage.
    pub spawns: Option<u32>,
    /// The attack of each enemy minion that its General hurts becomes 1 at once, and that of a General too.
    pub weakens: bool,
    pub weakens_generals: bool,
    /// Each enemy minion that its General hurts is stunned.
    pub freezes: bool,
    /// So much less of the first damage to its General in a turn.
    pub absorbs: i64,
    /// When it breaks, a card like it comes into the deck. Only known as long as nothing is drawn.
    pub reshuffles: bool,
    /// It doesn't wear down in the other player's turn.
    pub holds: bool,
    /// It does something as a turn starts or ends, which isn't known.
    pub later: bool,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub id: u32,
    pub name: String,
    pub is_unit: bool,
    /// It can arrive anywhere.
    pub airdrop: bool,
    pub artifact: Option<Artifact>,
    pub cost: i64,
    pub race: Option<u32>,
    pub stages: Vec<Stage>,
    pub gambit: Option<Gambit>,
    /// Whether it has an Opening Gambit, also one that is too late to matter.
    pub opens: bool,
    /// Whether others see one in it. A choice counts as well.
    pub seems_to_open: bool,
    /// Whether it has a Dying Wish, also one that it would only get on the other half of the board.
    pub wishes: bool,
    /// The enemy General loses an artifact, by chance which, and what this summons comes next to it. Without a free tile there nobody
    /// comes.
    pub raids: bool,
}
impl Rule {
    /// The card that it is, also if `Does::CopyToHand` gave it.
    pub fn printed(&self) -> u32 {
        printed_id(self.id)
    }
    pub fn is_kept(&self) -> bool {
        self.id != self.printed()
    }
    /// Whether those that it kills can die tile by tile, not all together.
    pub fn goes_by_tile(&self) -> bool {
        self.stages
            .iter()
            .any(|stage| stage.group.is_some_and(|group| group.row || group.block) || stage.does.iter().any(|does| does.nature().by_tile))
    }
    /// Whether nothing that it does goes beyond this list: see `Position::is_plain()`.
    pub fn is_plain(&self) -> bool {
        self.gambit.is_none() && self.artifact.is_none() && self.does().all(Does::is_plain)
    }
    /// Whether it can be played while a unit is on the board of which nobody knows where.
    pub fn needs_no_place(&self) -> bool {
        let is_free = |stage: &Stage| {
            let of = match stage.pick {
                Pick::Anywhere => true,
                Pick::Unit { near, into_front, .. } => near.is_none() && !into_front,
                _ => false,
            };
            of && stage.group.is_none_or(|group| group.half.is_none() && !group.column && !group.row && !group.away && !group.block)
        };
        !self.is_unit && self.is_plain() && self.stages.iter().all(is_free)
    }
    /// Whether it makes a difference which units are near something, or on which half of the board.
    pub fn looks_around(&self) -> bool {
        let gambit = match self.gambit {
            Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_) | Gambit::DispelNearby | Gambit::Sacrifice(_)) => true,
            Some(Gambit::Buff { near, .. }) => near,
            Some(Gambit::Provoke) => true,
            _ => false,
        };
        let around = |does: &Does| {
            matches!(
                does,
                Does::DamageAround(_)
                    | Does::Dispel(_)
                    | Does::Rotate(_)
                    | Does::SummonInFrontOfEnemies(_)
                    | Does::ToFrontOfGeneral
                    | Does::ToBehindGeneral
            )
        };
        let half = |stage: &Stage| stage.group.is_some_and(|group| group.half.is_some() || group.away || group.row || group.block);
        self.raids || gambit || self.does().any(around) || self.stages.iter().any(half)
    }
    /// What it summons, and how many times at most.
    pub fn summons(&self) -> Option<(u32, usize)> {
        let times = 1 + self.does().filter(|does| **does == Does::SummonAgain).count();
        self.does().find_map(|does| if let Does::Summon(id) = does { Some((*id, times)) } else { None })
    }
    /// What comes next to our General by chance, and how many.
    pub fn scatters(&self) -> Option<(u32, usize)> {
        self.does().find_map(|does| if let Does::Scatter(id, count) = does { Some((*id, *count)) } else { None })
    }
    /// Whether nobody is told of the deaths until all of it is done: with a second choice, or with something as it arrives.
    pub fn holds_back(&self) -> bool {
        self.is_unit && (self.gambit.is_some() || !self.stages.is_empty()) || self.stages.len() > 1
    }
    /// Whether it does that and can kill several on one side.
    pub fn holds_several_back(&self) -> bool {
        let several = |stage: &Stage| {
            stage
                .does
                .iter()
                .any(|does| *does == Does::Exchange || does.can_kill() && (stage.group.is_some() || matches!(does, Does::DamageAround(_))))
        };
        let by_gambit = matches!(self.gambit, Some(Gambit::DamageNearby(_) | Gambit::Sacrifice(_) | Gambit::DispelNearby));
        self.holds_back() && (by_gambit || self.stages.iter().any(several))
    }
    /// Whether those can do something as they die, or hear of each other. Nobody does who dies of being silenced.
    pub fn holds_hearers_back(&self) -> bool {
        self.holds_several_back() && self.gambit != Some(Gambit::DispelNearby)
    }
    pub fn hurts_nearby(&self) -> bool {
        matches!(self.gambit, Some(Gambit::DamageNearby(_))) && self.stages.is_empty()
    }
    pub fn sacrifices(&self) -> bool {
        matches!(self.gambit, Some(Gambit::Sacrifice(_)))
    }
    /// Whether it destroys two units, one after the other.
    pub fn kills_twice(&self) -> bool {
        self.does().filter(|does| **does == Does::Kill).count() > 1
    }
    /// All the cards that it can put in hand, with how many.
    pub fn gives(&self) -> Vec<(u32, i64)> {
        let from_effects = self.does().filter_map(|does| if let Does::PutInHand(card) = does { Some((*card, 1)) } else { None });
        let from_gambit = if let Some(Gambit::PutInHand { card, count }) = self.gambit { Some((card, count)) } else { None };
        from_effects.chain(from_gambit).collect()
    }
    pub fn is_spell(&self) -> bool {
        !self.is_unit && self.artifact.is_none()
    }
    /// Two units that it chooses take each other's place.
    pub fn swaps_two(&self) -> bool {
        !self.is_unit && self.does().any(|does| *does == Does::SwapWithSource)
    }
    /// What it brings from anywhere in the deck, and how many.
    pub fn fetches(&self) -> Option<(Goods, i64)> {
        let artifact = (self.gambit == Some(Gambit::DrawArtifact)).then_some((Goods::Artifacts, 1));
        artifact.or(self.does().find_map(|does| if let Does::Fetch(goods, count) = does { Some((*goods, *count)) } else { None }))
    }
    /// Whether it brings two that are like a unit of ours.
    pub fn clones(&self) -> bool {
        self.does().any(|does| *does == Does::Clone)
    }
    pub fn draws(&self) -> i64 {
        self.does().map(|does| if let Does::Draw(count) = does { *count } else { 0 }).sum()
    }
    pub fn does(&self) -> impl Iterator<Item = &Does> {
        self.stages.iter().flat_map(|stage| &stage.does)
    }
}

fn buff_of(spec: &ModifierSpec) -> Known<Buff> {
    is_not_negative(spec)?;
    change_of(spec)
}
/// The same, where it can also take attack away.
fn change_of(spec: &ModifierSpec) -> Known<Buff> {
    let refuse = |why: &str| Err(format!("{:?} with {why}", spec.ty));
    if !spec.rebased.is_empty() || !spec.absolute.is_empty() || !spec.fixed.is_empty() {
        return refuse("a stat that is replaced");
    }
    if spec.aura.is_some() || !spec.gives.is_empty() {
        return refuse("more than stats");
    }
    let mut buff = Buff::default();
    for stat in Stat::ALL {
        match (stat, spec.buff_of(stat)) {
            (Stat::Atk, Some(by)) => buff.atk = by.into(),
            (Stat::MaxHp, Some(by)) => buff.hp = by.into(),
            (_, Some(by)) if by != 0 => return refuse(stat.as_str()),
            _ => {}
        }
    }
    Ok(buff)
}
pub fn buffs_given(spec: &ModifierSpec) -> Known<Buff> {
    let mut buff = Buff::default();
    for given in &spec.gives {
        if given.ty != T::Modifier {
            return Err(format!("{:?} that gives {:?}", spec.ty, given.ty));
        }
        let given = buff_of(given)?;
        if given.hp < 0 {
            return Err(format!("{:?} that takes health away", spec.ty));
        }
        buff.add(given);
    }
    Ok(buff)
}

/// A card more or less at the end of a turn, which is too late to matter.
fn is_for_later(does: &Effects) -> bool {
    matches!(does, Effects::ApplyToOwnGeneral { modifiers, .. } if modifiers.iter().all(|spec| spec.ty == T::PlayerModifierCardDrawModifier))
}
/// Whether an ability only does something when a card is replaced, which the model leaves out: see `Position::could_replace`.
fn waits_for_a_replace(ty: T) -> bool {
    matches!(
        ty,
        T::ModifierBuffSelfOnReplace
            | T::ModifierInquisitorKron
            | T::ModifierReplaceWatchBuffSelf
            | T::ModifierReplaceWatchDamageEnemy
            | T::ModifierReplaceWatchDamagePattern
            | T::ModifierReplaceWatchExecuteActions
            | T::ModifierReplaceWatchShuffleCardIntoDeck
            | T::ModifierSummonSelfBehindOnReplaceAndDamageGeneral
            | T::ModifierSummonSelfOnReplace
    )
}
/// Another card to replace in a turn, or one from the other deck.
fn is_for_replacing(spec: &ModifierSpec) -> bool {
    matches!(spec.ty, T::PlayerModifierReplaceCardModifier | T::PlayerModifierReplaceRedirection)
}
/// Whether a card makes it possible to replace more than before.
pub fn lets_replace(card: &Definition) -> bool {
    let by_spell =
        card.effects.iter().any(|effect| matches!(&effect.does, Effects::Apply { modifiers } if modifiers.iter().any(|spec| is_for_replacing(spec))));
    by_spell || card.abilities.iter().flat_map(|spec| &spec.gives).any(|spec| is_for_replacing(spec))
}
/// Whether it makes cards in its player's hand dearer.
fn is_burden(spec: &ModifierSpec) -> bool {
    let is_dearer = |one: &ModifierSpec| {
        one.ty == T::ModifierManaCostChange && one.absolute.is_empty() && one.buff_of(Stat::ManaCost).is_some_and(|more| more > 0)
    };
    let is_known = matches!(spec.ty, T::PlayerModifierManaModifier | T::PlayerModifierManaModifierSingleUse);
    let is_plain = spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0;
    is_known && is_plain && spec.aura.as_ref().is_some_and(|aura| aura.to == Side::Ally && aura.grants.iter().all(|one| is_dearer(one)))
}
/// Whether what a General gets makes no difference to anyone in this turn.
fn is_for_nothing(spec: &ModifierSpec) -> bool {
    spec.ty == T::PlayerModifierCardDrawModifier || is_for_replacing(spec)
}
/// Growth for minions as a turn starts, from an artifact.
fn is_growth(spec: &ModifierSpec) -> bool {
    spec.aura
        .as_ref()
        .is_some_and(|aura| aura.reaches.is_empty() && !aura.grants.is_empty() && aura.grants.iter().all(|one| one.ty == T::ModifierGrowPermanent))
}
/// Whether an ability only does something as a turn starts or ends. The engine has them under these two only, though some
/// cards make them work at once: an effect that the model doesn't know.
fn waits_for_a_turn(ty: T) -> bool {
    matches!(
        ty,
        T::ModifierEndTurnWatchApplyModifiers
            | T::ModifierEndTurnWatchApplyModifiersRandomly
            | T::ModifierEndTurnWatchApplyModifiersToGeneral
            | T::ModifierEndTurnWatchCadenceCorporal
            | T::ModifierEndTurnWatchDamageAllMinions
            | T::ModifierEndTurnWatchDamageAndBuffRandom
            | T::ModifierEndTurnWatchDamageEnemyGeneral
            | T::ModifierEndTurnWatchDamageNearbyEnemy
            | T::ModifierEndTurnWatchDispelNearbySpaces
            | T::ModifierEndTurnWatchHealGenerals
            | T::ModifierEndTurnWatchHealNearby
            | T::ModifierEndTurnWatchHealSelfAndGeneral
            | T::ModifierEndTurnWatchRefreshArtifacts
            | T::ModifierEndTurnWatchSensuOfEpochs
            | T::ModifierEndTurnWatchSpawnD2Egg
            | T::ModifierEndTurnWatchSpawnEgg
            | T::ModifierEndTurnWatchSpawnRandomEntity
            | T::ModifierEndTurnWatchSpawnTile // but see `Traits::spreads`
            | T::ModifierEndTurnWatchSummonMinionInFrontAndBehind
            | T::ModifierEndTurnWatchTimekeeper
            | T::ModifierEndTurnWatchTransformNearbyEnemies
            | T::ModifierEndTurnWatchTransformUnitsMatchingPattern
            | T::ModifierEndTurnWatchUnspentManaApplyModifiers
            | T::ModifierEndTUrnWatchDebuffFromAfar
            // Zeal that heals, and what it gives.
            | T::ModifierBandingHeal
            | T::ModifierBandedHeal
            | T::ModifierGateway
            | T::ModifierGrow
            | T::ModifierGrowPermanent
            | T::ModifierHexCharm
            | T::ModifierStartTurnWatchBounceToActionBar
            | T::ModifierStartTurnWatchDamageBothGenerals
            | T::ModifierStartTurnWatchDamageEnemiesInRow
            | T::ModifierStartTurnWatchDamageEnemyGeneralBuffSelf
            | T::ModifierStartTurnWatchDamageMyGeneral
            | T::ModifierStartTurnWatchDamageRandom
            | T::ModifierStartTurnWatchDestroySelfAndEnemies
            | T::ModifierStartTurnWatchPutCardInHand
            | T::ModifierStartTurnWatchSpawnEntity
            | T::ModifierStartTurnWatchStealGeneralHealth
            | T::ModifierStartTurnWatchSummonDervish
            | T::ModifierStartTurnWatchSwapGenerals
            | T::ModifierStartTurnWatchSwapStats
            | T::ModifierStrongestOfTribe
            | T::ModifierSwapAttackHealthBuffs
    )
}
/// One mana less for some of our cards, and for which.
fn discount_of(spec: &ModifierSpec) -> Option<Goods> {
    let aura = spec.aura.as_ref()?;
    let is_grant = |one: &ModifierSpec| {
        one.ty == T::ModifierManaCostChange && one.buff_of(Stat::ManaCost) == Some(-1) && one.absolute.is_empty() && one.rebased.is_empty()
    };
    let is_plain = aura.to == Side::Ally && aura.only.is_none() && aura.min_cost.is_none() && aura.having.is_none() && aura.having_kind.is_none();
    let is_plain = is_plain && matches!(&aura.grants[..], [one] if is_grant(one)) && spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0;
    let is_known =
        matches!(spec.ty, T::PlayerModifierManaModifier | T::PlayerModifierManaModifierOncePerTurn | T::PlayerModifierManaModifierXPerTurn);
    if is_plain && is_known { Goods::of(aura.kind?, aura.race) } else { None }
}
/// What Lady Locke leaves on our General.
fn is_blessing(spec: &ModifierSpec) -> bool {
    let gives = |spec: &ModifierSpec| matches!(&spec.gives[..], [provoke, buff] if provoke.ty == T::ModifierProvoke && buff.ty == T::Modifier && buff_of(buff) == Ok(BLESSING));
    spec.ty == T::PlayerModifierSummonWatchApplyModifiers && gives(spec)
}

/// One mana less for our minions.
fn is_discount_for_minions(spec: &ModifierSpec) -> bool {
    let Some(aura) = spec.aura.as_ref().filter(|_| spec.ty == T::PlayerModifierManaModifier) else { return false };
    let is_grant = matches!(&aura.grants[..], [one] if one.ty == T::ModifierManaCostChange && one.buff_of(Stat::ManaCost) == Some(-1) && one.absolute.is_empty() && one.rebased.is_empty());
    let is_plain = aura.race.is_none() && aura.only.is_none() && aura.min_cost.is_none() && aura.having.is_none();
    is_grant && is_plain && aura.to == Side::Ally && aura.kind == Some(Kind::Unit) && spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0
}
/// What Vindicator gives.
fn is_spur(gives: &[std::sync::Arc<ModifierSpec>]) -> bool {
    matches!(gives, [rush, harmless] if rush.ty == T::ModifierFirstBlood && harmless.ty == T::ModifierCannotDamageGenerals && harmless.removable == Some(false))
}

/// One mana less for our next spell, and whether that can be a Bloodbound Spell.
pub fn thrift_of(spec: &ModifierSpec) -> Option<bool> {
    let aura = spec.aura.as_ref()?;
    let is_grant = matches!(&aura.grants[..], [one] if one.ty == T::ModifierManaCostChange && one.buff_of(Stat::ManaCost) == Some(-1) && one.absolute.is_empty());
    let is_plain = aura.to == Side::Ally && aura.kind == Some(Kind::Spell) && spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0;
    let bloodbound = match aura.reaches[..] {
        [Location::Hand] => false,
        [Location::Hand, Location::Spell] => true,
        _ => return None,
    };
    (spec.ty == T::PlayerModifierManaModifierSingleUse && is_grant && is_plain).then_some(bloodbound)
}

/// How much less our next minion costs.
pub fn next_minion_less(spec: &ModifierSpec) -> Option<i64> {
    // Naming every field makes the compiler ask about a new one.
    let Aura {
        to,
        radius: _,
        generals: _,
        reaches,
        kind,
        itself,
        race,
        having,
        having_kind,
        joined,
        beside_generals_column,
        tribal,
        only,
        min_cost,
        grants,
    } = spec.aura.as_deref()?;
    let is_more = *itself || race.is_some() || having.is_some() || having_kind.is_some() || *joined || *beside_generals_column || *tribal;
    let is_plain =
        *to == Side::Ally && *kind == Some(Kind::Unit) && reaches[..] == [Location::Hand] && !is_more && only.is_none() && min_cost.is_none();
    let [one] = &grants[..] else { return None };
    let is_grant = one.ty == T::ModifierManaCostChange && one.absolute.is_empty() && one.fixed.is_empty();
    let is_plain = is_plain && is_grant && spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0;
    let less = one.buff_of(Stat::ManaCost).map(|more| -i64::from(more)).filter(|&less| less > 0)?;
    (spec.ty == T::PlayerModifierManaModifierSingleUse && is_plain).then_some(less)
}

/// How much more all of its player's spells cost, also a Bloodbound Spell.
pub fn dearer_by(spec: &ModifierSpec) -> Option<i64> {
    let aura = spec.aura.as_ref()?;
    let [one] = &aura.grants[..] else { return None };
    let more = one.buff_of(Stat::ManaCost).filter(|&more| more > 0 && one.ty == T::ModifierManaCostChange && one.absolute.is_empty())?;
    let is_plain = aura.to == Side::Ally && aura.kind == Some(Kind::Spell) && aura.reaches == [Location::Hand, Location::Spell];
    let is_plain = is_plain && spec.bonus_mana.unwrap_or(0) == 0 && spec.bonus_mana_limit == 0;
    (spec.ty == T::PlayerModifierManaModifier && is_plain).then_some(more.into())
}
/// Whether all that a minion does as it arrives is too late for this turn: cards at the end of turns, or dearer spells for the other player.
fn is_too_late(spec: &ModifierSpec) -> bool {
    let is_late =
        |given: &ModifierSpec| given.ty == T::PlayerModifierCardDrawModifier || spec.affects == [Who::Opponent] && dearer_by(given).is_some();
    spec.gives.iter().all(|given| is_late(given))
}

fn is_flash(spec: &ModifierSpec) -> bool {
    let is_grant = |aura: &Aura| matches!(&aura.grants[..], [one] if one.ty == T::ModifierManaCostChange && one.buff_of(Stat::ManaCost).map(i64::from) == Some(-FLASH));
    let reaches = |aura: &Aura| aura.to == Side::Ally && aura.kind == Some(Kind::Unit) && is_grant(aura);
    spec.ty == T::PlayerModifierFlashReincarnation && i64::from(spec.amt()) == FLASH && spec.aura.as_ref().is_some_and(|aura| reaches(aura))
}

/// The attack that an aura gives to all others on its side, to which tribe if not to any, and whether to the General.
fn rallied(spec: &ModifierSpec) -> Option<(i64, Option<u32>, bool)> {
    let aura: &Aura = spec.aura.as_ref()?;
    let Aura { to, radius, generals, reaches, kind, itself, race, having, having_kind, joined, .. } = aura;
    let Aura { beside_generals_column, tribal, only, min_cost, grants, .. } = aura;
    let is_plain = (*to, *radius, *itself) == (Side::Ally, COLUMNS, false) && reaches.is_empty() && kind.is_none() && having.is_none();
    let is_plain = is_plain && having_kind.is_none() && only.is_none() && min_cost.is_none() && !(*joined || *beside_generals_column || *tribal);
    match &grants[..] {
        [one] if is_plain && one.ty == T::Modifier => match buff_of(one) {
            Ok(Buff { atk, hp: 0 }) if atk > 0 => Some((atk, *race, *generals)),
            _ => None,
        },
        _ => None,
    }
}

/// The tribe that an aura makes provoke, on its own side and all over the board.
fn emboldened(spec: &ModifierSpec) -> Known<u32> {
    let aura: &Aura = spec.aura.as_ref().ok_or("an ability without an aura")?;
    let Aura { to, radius, generals, reaches, kind, itself: _, race, having, having_kind, joined, .. } = aura;
    let Aura { beside_generals_column, tribal, only, min_cost, grants, .. } = aura;
    let is_plain = (*to, *radius, *generals) == (Side::Ally, COLUMNS, false) && reaches.is_empty() && kind.is_none() && having.is_none();
    let is_plain = is_plain && having_kind.is_none() && only.is_none() && min_cost.is_none() && !(*joined || *beside_generals_column || *tribal);
    match (&grants[..], race) {
        ([one], Some(race)) if is_plain && one.ty == T::ModifierProvoke => Ok(*race),
        _ => Err("an ability that gives others something".into()),
    }
}

/// One card on its tile where it dies.
fn leaves_one(spec: &ModifierSpec) -> bool {
    let has_more = spec.nearby || spec.duelyst2 || !spec.summon_with.is_empty() || !spec.summon_from.is_empty() || !spec.summon_one_of.is_empty();
    spec.summon.is_some() && !has_more && spec.tiles.is_empty() && spec.count.unwrap_or(1) == 1 && spec.summon_for.is_none()
}
fn draws_later(spec: &ModifierSpec) -> bool {
    spec.affects == [Who::Me] && spec.gives.iter().all(|given| given.ty == T::PlayerModifierCardDrawModifier)
}
fn draws_by_zeal(spec: &ModifierSpec) -> bool {
    matches!(&spec.gives[..], [one] if one.ty == T::ModifierDealDamageWatchDrawCard && one.count.unwrap_or(1) == 1)
}

/// Whom a unit counts for 1 attack each.
fn company_of(spec: &ModifierSpec) -> Known<Company> {
    let known = || format!("{:?} that counts something else", spec.ty);
    let aura: &Aura = spec.reaching.as_ref().ok_or_else(known)?;
    let Aura { to, radius, generals, reaches, kind, itself, race, having, having_kind, joined, .. } = aura;
    let Aura { beside_generals_column, tribal, only, min_cost, grants, .. } = aura;
    let is_plain = *to == Side::Ally && *generals && reaches.is_empty() && kind.is_none() && race.is_none() && having_kind.is_none();
    let is_plain = is_plain && only.is_none() && min_cost.is_none() && grants.is_empty() && !(*joined || *beside_generals_column || *tribal);
    let gives_one = matches!(&spec.gives[..], [one] if buff_of(one) == Ok(Buff { atk: 1, hp: 0 }));
    match having {
        _ if !is_plain || !gives_one => Err(known()),
        None if (*radius, *itself) == (1, false) => Ok(Company::Near),
        Some(T::ModifierWall) if *radius == COLUMNS => Ok(Company::Walls),
        _ => Err(known()),
    }
}
/// Whether what a General gets only changes what its player can play, and what that does.
fn is_for_own_turn(spec: &ModifierSpec) -> bool {
    match spec.ty {
        T::PlayerModiferCanSummonAnywhere | T::PlayerModifierSpellDamageModifier => true,
        T::PlayerModifierManaModifier => is_burden(spec) || spec.aura.is_none() && spec.bonus_mana_limit > 0,
        _ => false,
    }
}
/// The tribe of the parts of MECHAZ0R.
const MECH: u32 = 4;

/// Whether this only makes minions cheaper that cost 4 or more.
fn is_for_dear_minions(spec: &ModifierSpec) -> bool {
    let is_dear = |aura: &Aura| aura.kind == Some(Kind::Unit) && aura.min_cost == Some(4);
    spec.ty == T::PlayerModifierManaModifierFourOrMoreCostUnits && spec.aura.as_deref().is_some_and(is_dear)
}

/// Attack, and nothing else.
fn attack_given(spec: &ModifierSpec) -> Known<i64> {
    match buffs_given(spec)? {
        Buff { atk, hp: 0 } if atk >= 0 => Ok(atk),
        _ => Err(format!("{:?} that gives something else than attack", spec.ty)),
    }
}

impl Traits {
    /// Keeps after what it does something that isn't followed. Only one kind of `ours` for all of it.
    fn baffle(&mut self, more: Baffles) -> Known<()> {
        let b = &mut self.baffles;
        if *b != Baffles::default() && b.ours != more.ours {
            return Err("two abilities that the model does not follow, one of them only in its own turn".into());
        }
        b.ours = more.ours;
        let each = [
            (&mut b.risky, more.risky),
            (&mut b.shield, more.shield),
            (&mut b.silences, more.silences),
            (&mut b.moves, more.moves),
            (&mut b.team_moves, more.team_moves),
            (&mut b.team_attacks, more.team_attacks),
            (&mut b.plays, more.plays),
            (&mut b.kills, more.kills),
            (&mut b.foes_hurt, more.foes_hurt),
            (&mut b.attacked, more.attacked),
            (&mut b.dies, more.dies),
            (&mut b.hurt, more.hurt),
            (&mut b.general_hurt, more.general_hurt),
            (&mut b.others_hurt, more.others_hurt),
            (&mut b.strikes_minions, more.strikes_minions),
            (&mut b.strikes, more.strikes),
        ];
        each.into_iter().for_each(|(has, gets)| *has |= gets);
        Ok(())
    }
    /// Whether other cards cost less because of it, or would if the model followed that.
    pub fn makes_cheaper(&self) -> bool {
        self.cheapens || self.forges_for_minions() || self.waits.wishes || self.waits.dear_minions
    }
    /// Something can happen after which the model doesn't know how it goes on, whoever's it is. See `Unit::baffled_later`.
    pub fn baffled_later(&self) -> bool {
        self.moons || self.baffles != Baffles::default() && !self.baffles.ours
    }
    /// It gains attack when its General is hurt.
    pub fn avenges(&self) -> bool {
        self.by_wounds > 0 || self.rages
    }
    /// Whether none of its abilities depends on where anyone stands, or tells of who is hurt or dies, but for those two that
    /// `Position::is_plain()` is about.
    pub fn is_plain(&self) -> bool {
        let baffles = match (self.jumps, self.stabs > 0) {
            (true, false) => JUMPS,
            (false, true) => STABS,
            _ => NOTHING,
        };
        let known = Traits {
            baffles,
            jumps: self.jumps,
            stabs: self.stabs,
            stabs_generals: self.stabs_generals,
            provoke: self.provoke,
            ranged: self.ranged,
            frenzy: self.frenzy,
            blast: self.blast,
            flying: self.flying,
            rush: self.rush,
            celerity: self.celerity,
            slow: self.slow,
            rooted: self.rooted,
            deadly: self.deadly,
            double_to_minions: self.double_to_minions,
            by_spells: self.by_spells,
            by_their_spells: self.by_their_spells,
            forges: self.forges,
            forges_times: self.forges_times,
            forges_for: self.forges_for,
            waits: self.waits,
            hampers: self.hampers,
            aims: self.aims,
            silenced: self.silenced,
            stunned: self.stunned,
            ..Traits::default()
        };
        !(self.jumps && self.stabs > 0) && known == *self
    }
    /// It can never move.
    pub fn stays(&self) -> bool {
        self.wall || self.rooted || self.still
    }
    /// Its attack also hurts the other General when it hits a minion.
    pub fn spills(&self) -> bool {
        self.trample || self.pierces > 0
    }
    pub fn forges_for_minions(&self) -> bool {
        (self.forges || self.forges_times > 0) && matches!(self.forges_for, Goods::Minions(_))
    }
    /// Adds an ability. Those that only matter when a unit is played, or at the end of a turn, change nothing here.
    pub fn learn(&mut self, spec: &ModifierSpec) -> Known<()> {
        let buff = spec.buffs.unwrap_or_default();
        let amount = i64::from(spec.amount.unwrap_or(1));
        let can_go = spec.removable != Some(false);
        match spec.ty {
            T::ModifierProvoke => self.provoke = true,
            T::ModifierRanged => self.ranged = true,
            T::ModifierFrenzy => self.frenzy = true,
            T::ModifierBlastAttack | T::ModifierBlastAttackStrong if !self.blast => self.blast = true,
            T::ModifierFlying if buff.get(Stat::Speed) == Some(14) => self.flying = true,
            T::ModifierAttackEqualsHealth if !self.bonded => self.bonded = true,
            T::ModifierImmuneToDamageByGeneral => self.unafraid = true,
            T::ModifierImmuneToDamage => self.immune = true,
            T::ModifierMyMoveWatchAnyReasonApplyModifiers => {
                (self.waits.moves, self.waits.ours) = (true, true);
                self.baffle(Baffles { moves: true, ours: true, ..Baffles::default() })?;
            }
            T::ModifierDealDamageWhileAttackingWatchTrampleGeneral => self.trample = true,
            T::ModifierMyAttackWatchDamageJoinedEnemiesAndSwapPositions => self.joined = true,
            T::ModifierBackstab => self.backstab += i64::from(spec.backstab_bonus),
            T::ModifierDoubleDamageToMinions if spec.removable == Some(false) => self.doubles = true,
            T::ModifierDoubleDamageToMinions => (self.double_to_minions, self.doubles_all) = (true, spec.duelyst2),
            T::ModifierBandingAttack => {
                for given in &spec.gives {
                    if given.ty != T::ModifierBanded {
                        return Err(format!("Zeal that gives {:?}", given.ty));
                    }
                    let given = buff_of(given)?;
                    if given.hp != 0 {
                        return Err("Zeal that gives health".into());
                    }
                    self.zeal += given.atk;
                }
            }
            T::ModifierMyAttackWatchBuffSelf => self.by_attacking.add(buffs_given(spec)?),
            T::ModifierDeathWatchBuffSelf => self.by_deaths.add(buffs_given(spec)?),
            T::ModifierOpponentSummonWatchDamageEnemyGeneral => self.stings += amount,
            T::ModifierMyGeneralDamagedWatchBuffSelf => self.by_wounds += attack_given(spec)?,
            T::ModifierTakeDamageWatchApplyModifiers => self.by_hits += attack_given(spec)?,
            T::ModifierMyGeneralDamagedWatchBuffSelfAttackForSame if !self.rages => self.rages = true,
            T::ModifierSummonWatchBuffSelf
            | T::ModifierOpponentSummonWatchBuffSelf
            | T::ModifierSummonWatchByEntityBuffSelf
            | T::ModifierSummonWatchByRaceBuffSelf
            | T::ModifierSummonWatchIfLowAttackSummonedBuffSelf
            | T::ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf => {
                if self.by_summons != Buff::default() {
                    return Err("two abilities that watch who is summoned".into());
                }
                self.by_summons = buffs_given(spec)?;
                self.jealous = spec.ty == T::ModifierOpponentSummonWatchBuffSelf;
                self.summons_of = match spec.ty {
                    T::ModifierSummonWatchIfLowAttackSummonedBuffSelf => Some(Watched::Weak(amount)),
                    T::ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf => Some(Watched::Opens),
                    T::ModifierSummonWatchByEntityBuffSelf => Some(Watched::Card(spec.card.ok_or("a card to watch for")?)),
                    T::ModifierSummonWatchByRaceBuffSelf => Some(Watched::Race(spec.race.ok_or("a tribe to watch for")?)),
                    _ => None,
                };
            }
            T::ModifierInfiltrate => {
                for given in &spec.gives {
                    let buff = given.buffs.unwrap_or_default();
                    match given.ty {
                        T::Modifier => match buff_of(given)? {
                            Buff { atk, hp: 0 } => self.infiltrates += atk,
                            _ => return Err("Infiltrate that gives health".into()),
                        },
                        T::ModifierTranscendance
                            if buff.get(Stat::Attacks) == Some(1) && buff.get(Stat::Moves) == Some(1) && !self.infiltrates_twice =>
                        {
                            self.infiltrates_twice = true;
                        }
                        T::ModifierDyingWishPutCardInHandClean if self.returns.is_none() && given.summon.is_some() => self.returns = given.summon,
                        other => return Err(format!("Infiltrate that gives {other:?}")),
                    }
                }
            }
            T::PlayerModifierFlashReincarnation if is_flash(spec) => self.flash = true,
            // Mana at the start of turns to come.
            T::PlayerModifierStartTurnGainBonusMana => {}
            // A mana crystal more, which only brings mana from the next turn on.
            T::ModifierDyingWishBonusManaCrystal => {}
            T::ModifierDeathWatchDamageEnemyGeneral => self.mourns += amount,
            ty if waits_for_a_replace(ty) => {}
            T::PlayerModifierReplaceCardModifier | T::PlayerModifierReplaceRedirection => {}
            // A mana crystal less, which only takes mana from the next turn on.
            T::ModifierOpeningGambitDestroyManaCrystal | T::ModifierDyingWishDestroyManaCrystal | T::ModifierOpeningGambitBonusManaCrystal => {}
            T::ModifierCardControlledPlayerModifiers if spec.gives.iter().all(|given| is_for_nothing(given)) => {}
            T::ModifierCardControlledPlayerModifiers if spec.affects == [Who::Opponent] && spec.gives.iter().all(|given| is_burden(given)) => {
                self.hampers = true;
            }
            T::ModifierDyingWishApplyModifiersToGenerals
                if spec.affects == [Who::Opponent] && spec.gives.iter().all(|given| is_burden(given) || waits_for_a_turn(given.ty)) =>
            {
                (self.hampers, self.later) = (true, true);
            }
            T::ModifierDyingWishAddCardToDeck if spec.affects == [Who::Opponent] => self.hampers = true,
            T::ModifierApplyModifiersToSelfByDynamicBoardCount if self.company.is_none() => self.company = Some(company_of(spec)?),
            T::ModifierMyAttackWatchHealGeneral => self.tends += amount,
            T::ModiferMyCounterattackWatchDamageGeneral => self.spite += amount,
            T::ModifierPreventAllHealing
            | T::ModifierHealWatchBuffGeneral
            | T::ModifierHealWatchPutCardInHand
            | T::ModifierHealMinionWatchPutCardInHand
            | T::ModifierHealMinionWatchSummonNearby => self.waits.healing = true,
            T::ModifierSummonWatchNearbyApplyModifiers
            | T::ModifierSummonWatchApplyModifiersOnOneSide
            | T::ModifierSummonWatchFromActionBarSpawnEntity
            | T::ModifierSpiritScribe => self.waits.summons = true,
            T::ModifierSummonWatchByRaceDamageEnemyMinion if self.waits.summons_of.is_none() && spec.race.is_some() => {
                (self.waits.summons_of, self.hurls) = (spec.race, amount);
            }
            T::ModifierSummonWatchMechsShareKeywordsD2 if self.waits.tribe.is_none() => self.waits.tribe = Some(MECH),
            T::ModifierSpellWatchSpawnEntity | T::ModifierSpellWatchDamagePattern | T::ModifierBandingSpellWatchInstantReplay => {
                self.waits.spells = true;
            }
            T::ModifierGiveStatsOnPlayArtifactSingleUse => self.waits.artifacts = true,
            T::ModifierOpponentDrawCardWatchBuffSelf | T::ModifierOpponentDrawCardWatchGainKeyword => self.waits.draws = true,
            // We draw as our turn ends.
            T::ModifierOpponentDrawCardWatchDamageEnemyGeneral => (self.waits.draws, self.later) = (true, true),
            // By moving on its own, or by being moved.
            // What it does in our turn isn't followed. In theirs it is nothing to us, and an enemy that can be moved is refused.
            T::ModifierMyMoveWatchAnyReasonDamageNearbyEnemyMinions
            | T::ModifierMyMoveWatchAnyReasonCrane
            | T::ModifierMyMoveWatchApplyModifiers
            | T::ModifierMyMoveWatchDrawCard
            | T::ModifierMyMoveWatchAnyReasonDrawCard
            | T::ModifierMyMoveWatchSpawnEntity
            | T::ModifierMyTeamMoveWatchAnyReasonBuffTarget => {
                (self.waits.moves, self.waits.ours) = (true, true);
                let team_moves = spec.ty == T::ModifierMyTeamMoveWatchAnyReasonBuffTarget;
                self.baffle(Baffles { moves: true, team_moves, ours: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierMyAttachWatchDamageUnits | T::ModifierMyAttackWatchKillPattern => {
                self.waits.ours = true;
                self.baffle(Baffles { strikes: true, ours: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierKillWatchRefreshExhaustion => {
                self.waits.ours = true;
                self.baffle(Baffles { kills: true, ours: true, ..Baffles::default() })?;
            }
            T::ModifierPlayWatchSwapPositions | T::ModifierSongweaver => {
                self.waits.ours = true;
                self.baffle(Baffles { plays: true, ours: true, ..Baffles::default() })?;
            }
            T::ModifierTakeDamageWatchDrawSpell => {
                self.waits.ours = true;
                self.baffle(Baffles { hurt: true, ours: true, ..Baffles::default() })?;
            }
            T::ModifierMyMinionAttackWatchHealGeneral | T::ModifierMyGeneralAttackWatchSpawnEntity => {
                self.waits.ours = true;
                self.baffle(Baffles { team_attacks: true, ours: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierConsumeDrawAndHealGeneral => self.waits.ours = true,
            T::ModifierCardControlledPlayerModifiers
                if spec.affects == [Who::Me] && !spec.gives.is_empty() && spec.gives.iter().all(|given| is_for_own_turn(given)) =>
            {
                self.waits.ours = true;
            }
            ty if is_for_own_turn(spec) && ty != T::PlayerModifierManaModifier => self.waits.ours = true,
            T::PlayerModifierManaModifier if spec.aura.is_none() && spec.bonus_mana_limit > 0 => self.waits.ours = true,
            T::ModifierEnemyStunWatchTransformThis | T::ModifierEnemyStunWatchFullyHeal => self.waits.stun = true,
            T::ModifierMeditate if matches!(&spec.gives[..], [one] if one.ty == T::ModifierImmuneToAttacks) => self.waits.moves = true,
            T::ModifierDyingWishGoldenGuide if self.waits.tribe.is_none() && spec.race.is_some() => self.waits.tribe = spec.race,
            T::ModifierDyingWishReduceManaCostOfDyingWish => self.waits.wishes = true,
            T::ModifierDyingWishApplyModifiersToGenerals
                if spec.affects == [Who::Me] && spec.gives.iter().all(|given| is_for_dear_minions(given)) =>
            {
                self.waits.dear_minions = true;
            }
            // What such a unit has left on its General.
            T::PlayerModifierManaModifierFourOrMoreCostUnits if is_for_dear_minions(spec) => self.waits.dear_minions = true,
            T::ModifierAttackWatchThiefOfMoments
            | T::ModifierTakeDamageWatchPutCardInHand
            | T::ModifierSituationalBuffSelfIfHaveMech
            | T::ModifierSituationalBuffSelfIfHaveTribe => {
                let is_known = spec.gives.iter().all(|given| given.ty == T::ModifierFirstBlood);
                if !is_known {
                    return Err(format!("{:?} that gives something else", spec.ty));
                }
                self.waits.ours = true;
                match spec.ty {
                    T::ModifierAttackWatchThiefOfMoments => self.baffle(Baffles { team_attacks: true, ours: true, ..Baffles::default() })?,
                    T::ModifierTakeDamageWatchPutCardInHand => self.baffle(Baffles { hurt: true, ours: true, ..Baffles::default() })?,
                    _ => {}
                }
            }
            // What it costs in hand: see read_rule().
            T::ModifierAdjustManaCostByMinionsOnBoard => {}
            T::ModifierCardControlledPlayerModifiers => {
                let goods = if let [one] = &spec.gives[..] { discount_of(one) } else { None };
                let Some(goods) = goods.filter(|_| spec.affects == [Who::Me] && !self.forges && self.forges_times == 0) else {
                    return Err(format!("{:?} that isn't one mana less for one kind of card", spec.ty));
                };
                self.forges_for = goods;
                if spec.gives[0].ty == T::PlayerModifierManaModifier {
                    self.forges = true;
                } else {
                    self.forges_times =
                        if spec.gives[0].ty == T::PlayerModifierManaModifierXPerTurn { spec.gives[0].count.unwrap_or(1).into() } else { 1 };
                }
            }
            T::ModifierFirstBlood => self.rush = true,
            T::ModifierTranscendance if buff.get(Stat::Attacks) == Some(1) && buff.get(Stat::Moves) == Some(1) && !self.celerity => {
                self.celerity = true;
            }
            T::ModifierHealWatchDamageNearbyEnemies => self.burns += amount,
            T::ModifierDyingWishHealOrDealDamage => self.sirens += amount,
            T::ModifierDyingWishDamageEnemyGeneralHealGeneral => self.laments += amount,
            T::ModifierD2Rebirth | T::ModifierRebirth if self.leaves.is_none() && spec.summon.is_some() => self.leaves = spec.summon,
            T::ModifierEgg | T::ModifierD2Egg => self.later = true,
            T::ModifierCannotDamageGenerals if spec.removable == Some(false) => self.harmless = true,
            T::ModifierDealDamageWatchKillTarget => self.deadly = true,
            T::ModifierBandingDealDamageWatchDrawCard if draws_by_zeal(spec) => self.scholar += 1,
            T::PlayerModifierManaModifierSingleUse if thrift_of(spec).is_some() => self.thrift = true,
            T::PlayerModifierManaModifierSingleUse if next_minion_less(spec).is_some() => self.discount += next_minion_less(spec).unwrap_or(0),
            T::ModifierEndTurnWatchSpawnTile if self.spreads.is_none() && spec.summon.is_some() && matches!(spec.tiles[..], [] | [_]) => {
                self.spreads = spec.summon;
            }
            T::ModifierSpellWatchApplyModifiers => match spec.affects[..] {
                [Who::Opponent] => self.by_their_spells.add(buffs_given(spec)?),
                [] | [Who::Me] => self.by_spells.add(buffs_given(spec)?),
                _ => return Err(format!("{:?} for {:?}", spec.ty, spec.affects)),
            },
            T::ModifierSpellWatchBuffOtherAlliesByRace if self.tutors_race.is_none() && spec.race.is_some() => {
                (self.tutors, self.tutors_race) = (buffs_given(spec)?, spec.race);
            }
            T::ModifierSpellWatchBuffAlliesByRace if self.tutors_race.is_none() && spec.race.is_some() => {
                (self.tutors, self.tutors_race) = (buffs_given(spec)?, spec.race);
                self.by_spells.add(buffs_given(spec)?);
            }
            T::ModifierHealWatchBuffSelf => self.by_heals.add(buffs_given(spec)?),
            T::PlayerModifierSummonWatchApplyModifiers if is_blessing(spec) => self.blessed += 1,
            T::ModifierSpellWatchBloodLeech => self.leeches += amount,
            T::ModifierDispelOnAttack => self.hushes = true,
            T::ModifierRangedProvoke => self.lures = true,
            T::ModifierSilence => self.silenced = true,
            T::ModifierWall => self.wall = true,
            T::ModifierPortal => self.still = true,
            // Only what silence takes away: see Game::reach().
            T::ModifierCannotAttackGeneral if self.aims == Aims::Anyone && can_go => self.aims = Aims::Minions,
            T::ModifierCanOnlyAttackGeneral if self.aims == Aims::Anyone && can_go => self.aims = Aims::Generals,
            T::ModifierImmuneToAttacks if self.hides.is_none() && can_go => self.hides = Some(Hides::Always),
            T::ModifierImmuneToAttackIfNotDamaged if self.hides.is_none() && can_go => self.hides = Some(Hides::WhileUnhurt),
            T::ModifierDamageGeneralOnAttack => self.pierces += amount,
            T::ModifierDealDamageWatchHealMyGeneralDynamic if !self.drains => self.drains = true,
            T::Modifier if !self.slow && is_slower(spec) => {
                self.slow = true;
                return Ok(());
            }
            T::ModifierDeathWatchSpawnEntity => self.moons = true,
            T::ModifierDyingWishSpawnEntityAnywhere
            | T::ModifierDyingWishSpawnEntityNearbyGeneral
            | T::ModifierDyingWishRespawnBehindGeneral
            | T::ModifierDyingWishDestoryArtifactToRespawnEntity
            | T::ModifierDyingWishApplyModifiers => self.baffle(Baffles { dies: true, ..Baffles::default() })?,
            T::ModifierDyingWishEquipArtifact if self.equips.is_none() => self.equips = spec.summon,
            T::ModifierTakeDamageWatchRandomTeleport => {
                self.jumps = true;
                self.baffle(JUMPS)?;
            }
            T::ModifierTakeDamageWatchDamageEnemy => {
                (self.stabs, self.stabs_generals) = (amount, spec.also_generals);
                self.baffle(STABS)?;
            }
            T::ModifierTakeDamageWatchSpawnRandomToken | T::ModifierTakeDamageWatchCloneSelf | T::ModifierTakeDamageWatchDestroy => {
                self.baffle(Baffles { hurt: true, ..Baffles::default() })?
            }
            // Who hits several one after the other can lose attack before it is their General's turn.
            T::ModifierTakeDamageWatchDispel => self.baffle(Baffles { hurt: true, silences: true, risky: true, ..Baffles::default() })?,
            T::ModifierMyGeneralDamagedWatchDamageNearby => self.baffle(Baffles { general_hurt: true, ..Baffles::default() })?,
            T::ModifierMyOtherMinionsDamagedWatchDamagedMinionGrows => self.baffle(Baffles { others_hurt: true, ..Baffles::default() })?,
            T::ModifierStealCardsOnDamage | T::ModifierDealDamageWatchSpawnEntityOnTarget | T::ModifierHealSelfWhenDealingDamage => {
                self.baffle(Baffles { strikes: true, ..Baffles::default() })?;
            }
            T::ModifierDealDamageWatchTeleportToMe => self.baffle(Baffles { strikes_minions: true, ..Baffles::default() })?,
            // A shield stops whatever would hurt or kill it, once.
            T::ModifierForcefield | T::ModifierForcefieldAbsorb | T::ModifierShield => {
                self.baffle(Baffles { hurt: true, attacked: true, dies: true, shield: true, ..Baffles::default() })?;
            }
            T::ModifierTakeDamageWatchDamageNearbyEnemies
            | T::ModifierTakeDamageWatchDamageEnemyGeneralForSame
            | T::ModifierTakeDamageWatchDamageNearbyEnemiesForSame
            | T::ModifierTakeDamageWatchDamageAllEnemies
            | T::ModifierTakeDamageWatchSpawnEntity
            | T::ModifierTakeDamageWatchOpponentDrawCard
            | T::ModifierTakeDamageWatchJuggernaut
            | T::ModifierSurviveDamageWatchReturnToHand
            | T::ModifierImmuneToDamageFromHigherAttack
            | T::ModifierImmuneToDamageByWeakerEnemies
            | T::ModifierImmuneToDamageFromMinionsAndGenerals
            | T::ModifierDisappearIfAttacked => {
                self.baffle(Baffles { hurt: true, attacked: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierMyGeneralDamagedWatchHealSelf | T::ModifierMyGeneralDamagedWatchBuffSelfAndDrawACard => {
                self.baffle(Baffles { general_hurt: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierEnemyTakeDamageWatchHealMyGeneral => {
                self.baffle(Baffles { foes_hurt: true, ..Baffles::default() })?;
            }
            T::ModifierDealDamageWatchDrawCard
            | T::ModifierDealDamageWatchHealMyGeneral
            | T::ModifierDealDamageWatchIfMinionHealMyGeneral
            | T::ModifierDealDamageWatchHealorDamageGeneral
            | T::ModifierDealDamageWatchKillNeutralTarget
            | T::ModifierDealDamageWatchDamageJoinedEnemies
            | T::ModifierMyAttackWatchAreaAttack
            | T::ModifierMyAttackWatchGamble
            | T::ModifierMyAttackWatchGetSonghaiSpells
            | T::ModifierMyAttackWatchScarabBlast
            | T::ModifierMyAttackWatchSpawnMinionNearby
            | T::ModifierMyAttackWatchApplyModifiersToAllies => {
                self.baffle(Baffles { strikes: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierKillWatchOmNom
            | T::ModifierKillWatchBounceEnemyToActionBar
            | T::ModifierKillWatchDeceptibot
            | T::ModifierKillWatchAndSurviveScarzig => {
                self.baffle(Baffles { kills: true, ..Baffles::default() })?;
            }
            T::ModifierDyingWishDamageNearbyEnemies
            | T::ModifierDyingWishDamageGeneral
            | T::ModifierDyingWishDispelAllEnemies
            | T::ModifierDyingWishDestroyRandomEnemyNearby
            | T::ModifierDyingWishTransformRandomMinion
            | T::ModifierDyingWishSpawnUnitFromOpponentsDeck
            | T::ModifierDyingWishSpawnTribal
            | T::ModifierDyingWishSpawnTileAnywhere
            | T::ModifierDyingWishSpawnRandomEntity
            | T::ModifierDyingWishSpawnEntityInCorner
            | T::ModifierDyingWishReSpawnEntityAnywhere
            | T::ModifierDyingWishPutCardInHand
            | T::ModifierDyingWishAddCardToDeck
            | T::ModifierDyingWishEquipArtifactFromDeck
            | T::ModifierDyingWishDrawWishCard
            | T::ModifierDyingWishDrawRandomBattlePet
            | T::ModifierDyingWishDrawMinionsWithDyingWish
            | T::ModifierDyingWishDrawEnemyLegendaryArtifact
            | T::ModifierDyingWishApplyModifiersToGenerals => {
                self.baffle(Baffles { dies: true, risky: true, ..Baffles::default() })?;
            }
            T::ModifierDyingWishTeleportGeneral => self.teleports = true,
            T::ModifierStunWhenAttacked => self.chills = Some(Chills::Attackers),
            T::ModifierStunWhenDamaged => self.chills = Some(Chills::WhoeverHurtsIt),
            T::ModifierStunned | T::ModifierStunnedVanar => self.stunned = true,
            // Why a wall or a structure can't move, and why that has no attack. `Position::read` checks that nothing else has it.
            T::Modifier if spec.fixed == [Stat::Speed] && buff.get(Stat::Speed) == Some(0) => return Ok(()),
            T::Modifier if spec.fixed == [Stat::Atk] && buff.get(Stat::Atk) == Some(0) => return Ok(()),
            T::Modifier if self.rallies == 0 && rallied(spec).is_some() => {
                (self.rallies, self.rallies_race, self.rallies_generals) = rallied(spec).expect("just seen");
            }
            T::Modifier if spec.aura.is_some() && self.emboldens.is_none() => self.emboldens = Some(emboldened(spec)?),
            // Its stats are part of the unit's.
            T::Modifier | T::ModifierWraithlingFury => {
                if spec.aura.is_some() || !spec.gives.is_empty() {
                    return Err("an ability that gives others something".into());
                }
            }
            // Given by neighbours, and worked out from them.
            T::ModifierProvoked | T::ModifierRangedProvoked | T::ModifierBanded => {}
            // From a unit on the board that makes cards cheaper, and counted there, or mana that has been collected already.
            T::PlayerModifierManaModifier if discount_of(spec).is_some() || spec.aura.is_none() && spec.bonus_mana_limit == 0 => {}
            // The cost of each spell says so: see cards_to_come().
            T::PlayerModifierManaModifier if dearer_by(spec).is_some() => {}
            // Position::read() refuses it for our General.
            T::PlayerModifierManaModifier | T::PlayerModifierManaModifierSingleUse if is_burden(spec) => self.hampers = true,
            T::ModifierSpellDamageWatchPutCardInHand => self.collects = Some(spec.summons()),
            T::PlayerModifierManaModifierOncePerTurn | T::PlayerModifierManaModifierXPerTurn if discount_of(spec).is_some() => {}
            // On every General. It does nothing without a Battle Pet, and those are refused.
            T::PlayerModifierBattlePetManager | T::PlayerModifierCardDrawModifier => {}
            // On every unit. One without it is refused with the position.
            T::ModifierStrikeback => {}
            // How tired it was when it took another's place. That is over.
            T::ModifierTransformed => {}
            // It was ready at once when it hatched, and that is over.
            T::ModifierSpawnedFromEgg => {}
            T::ModifierDyingWishDamageNearbyAllies if self.curse.damage == 0 && spec.amt() > 0 => self.curse = Curse::of(spec),
            T::ModifierDyingWishSpawnEntity if leaves_one(spec) && self.leaves.is_none() => self.leaves = spec.summon,
            T::ModifierDynamicCountModifySelfByShadowTilesOnBoard if self.shades.is_none() && buffs_given(spec) == Ok(Buff { atk: 1, hp: 1 }) => {
                self.shades = spec.card;
            }
            T::ModifierKillWatchSpawnEntity if leaves_one(spec) && self.fells.is_none() && !spec.also_generals && !spec.also_allies => {
                self.fells = spec.summon;
            }
            T::ModifierDyingWishSpawnEntity => self.baffle(Baffles { dies: true, ..Baffles::default() })?,
            T::ModifierDyingWishDrawCard => self.wills += i64::from(spec.count.unwrap_or(1)),
            T::ModifierImmuneToSpellsByEnemy => self.aloof = true,
            T::ModifierImmuneToSpells => self.closed = true,
            T::ModifierImmuneToSpellDamage => self.warded = true,
            T::ModifierReduceCostOfMinionsAndDamageThem
                if amount == 1 && !self.cheapens && matches!(&spec.gives[..], [one] if is_discount_for_minions(one)) =>
            {
                self.cheapens = true;
            }
            // From that one, and counted there.
            T::PlayerModifierManaModifier if is_discount_for_minions(spec) => {}
            T::ModifierSummonWatchNearbyApplyModifiersOncePerTurn if !self.spurs && is_spur(&spec.gives) => self.spurs = true,
            T::ModifierDyingWishApplyD2MechazorPlayerModifiers if self.builds.is_none() && spec.summon.is_some() => match &spec.gives[..] {
                [one] if one.ty == T::PlayerModifierMechazorBuildProgress => (self.parts, self.builds) = (one.amt().into(), spec.summon),
                _ => return Err(format!("{:?} that gives something else", spec.ty)),
            },
            // How many parts a player has: see Position::read(). The others are only for show.
            T::PlayerModifierMechazorBuildProgress | T::PlayerModifierMechazorSummoned => {}
            T::ModifierCounterMechazorBuildProgress | T::ModifierCounterMechazorBuildProgressDescription | T::ModifierScreenshakeOnSummon => {}
            // More cards at the end of a turn, which is too late to matter.
            T::ModifierMyAttackWatchApplyModifiers if draws_later(spec) => {}
            // How much creep there is, for show, and a unit that comes back as the turn ends.
            T::ModifierCounterShadowCreep | T::ModifierCounterShadowCreepDescriptionProgressDescription => {}
            T::PlayerModifierEndTurnRespawnEntityWithBuff => {}
            T::ModifierEphemeral => self.vanishes = true,
            ty if waits_for_a_turn(ty) => self.later = true,
            // They work when it is played, or at the end of a turn.
            T::ModifierAirdrop
            | T::ModifierOpeningGambitRetrieveRandomSpell
            | T::ModifierOpeningGambitDamageNearby
            | T::ModifierOpeningGambitDamageInFront
            | T::ModifierOpeningGambitDamageMyGeneral
            | T::ModifierOpeningGambitDamageBothGenerals
            | T::ModifierOpeningGambitHealMyGeneral
            | T::ModifierOpeningGambitDispel
            | T::ModifierOpeningGambitSacrificeNearbyBuffSelf
            | T::ModifierOpeningGambitApplyModifiers
            | T::ModifierOpeningGambitApplyPlayerModifiers
            | T::ModifierOpeningGambitRefreshArtifacts
            | T::ModifierOpeningGambitRemoveRandomArtifact
            | T::ModifierOpeningGambitDrawArtifactFromDeck
            | T::ModifierOpeningGambitRetrieveMostRecentSpell
            | T::ModifierOpeningGambitApplyMechazorPlayerModifiers
            | T::ModifierOpeningGambitPutCardInHand => {}
            other => return Err(format!("{other:?}")),
        }
        if let Some(reach) = buff.get(Stat::Reach)
            && spec.ty != T::ModifierRanged
        {
            return Err(format!("{:?} with a reach of {reach}", spec.ty));
        }
        for stat in [Stat::Speed, Stat::Attacks, Stat::Moves] {
            if buff.get(stat).is_some() && !matches!(spec.ty, T::ModifierFlying | T::ModifierTranscendance) {
                return Err(format!("{:?} with {}", spec.ty, stat.as_str()));
            }
        }
        Ok(())
    }
}

/// The traits of a unit that is played or summoned.
pub fn traits_of(card: &Definition) -> Known<Traits> {
    let mut traits = Traits::default();
    for spec in &card.abilities {
        traits.learn(spec).map_err(|why| format!("{}: {why}", card.name))?;
    }
    traits.rooted = card.speed == 0;
    if !matches!((card.speed, card.reach), (0 | 2, 1)) {
        return Err(format!("{}: a speed of {} and a reach of {}", card.name, card.speed, card.reach));
    }
    Ok(traits)
}

fn unit_pick(filter: &UnitFilter, target: &UnitTarget) -> Known<Pick> {
    // Naming every field makes the compiler ask about a new one.
    let UnitFilter { side, generals, only, except, max_atk, max_cost, race, .. } = filter;
    let UnitFilter { carrying, having, having_kind, damaged, not_battle_pet, on_enemy_half, not_race, token_or, .. } = filter;
    let only = match only.as_deref() {
        None => None,
        Some([one]) => Some(*one),
        Some(_) => return Err(format!("a target of {filter:?}")),
    };
    let has_more = except.is_some() || max_cost.is_some() || carrying.is_some() || having.is_some();
    let has_more = has_more || having_kind.is_some_and(|kind| kind != T::ModifierRanged) || *on_enemy_half || not_race.is_some();
    let _ = not_battle_pet; // a position with one is refused
    if has_more || token_or.is_some() {
        return Err(format!("a target of {filter:?}"));
    }
    let UnitTarget { into_front_of_general, near, pair, weakest, not_spent_eggs, away_from_generals, on, .. } = target;
    let UnitTarget { if_tile_free, attacked_last_turn, behind_general, spent, again, pair_of_side, not_spent_d2_eggs, side_of_source, .. } = target;
    let _ = (not_spent_eggs, not_spent_d2_eggs); // only with Does::Egg, which knows which those are: see stage()
    let has_more = *away_from_generals || on.is_some() || if_tile_free.is_some() || *attacked_last_turn;
    if has_more || *behind_general || *spent || *again {
        return Err(format!("a target of {target:?}"));
    }
    let near = match near {
        None => None,
        Some(Near::Source) => Some(Beside::Source),
        Some(Near::General) => Some(Beside::OurGeneral),
        Some(other) => return Err(format!("a target near {other:?}")),
    };
    let _ = (pair, pair_of_side); // the second choice says the same, and there must be one
    Ok(Pick::Unit {
        side: *side,
        generals: *generals,
        race: *race,
        only,
        near,
        weakest: *weakest,
        most_atk: max_atk.map(i64::from),
        ranged: having_kind.is_some(),
        side_of_source: *side_of_source,
        other: false,
        damaged: *damaged,
        into_front: *into_front_of_general,
    })
}
fn tile_pick(target: &TileTarget) -> Known<Pick> {
    let TileTarget { any_tile, not_chosen, empty: _, near, within, from, on, behind_enemies, if_fallen, moves_source } = target;
    if *any_tile && *near == Some(Near::Source) && !*not_chosen && within.is_none() && on.is_none() && !*behind_enemies && !*if_fallen {
        return Ok(Pick::Spot { near_source: true, occupied: false });
    }
    let is_plain = !*any_tile && !*not_chosen && within.is_none() && from.is_none() && on.is_none() && !*behind_enemies;
    if let (true, Some(Near::Allies | Near::Source)) = (is_plain && !*if_fallen && !*moves_source, near) {
        return Ok(Pick::Place { first: *near == Some(Near::Allies) });
    }
    if *any_tile || *not_chosen || near.is_some() || on.is_some() || *behind_enemies || *if_fallen {
        return Err(format!("a target of {target:?}"));
    }
    if within.is_some() && *moves_source == (*from == Some(Near::General)) {
        return Err(format!("a target of {target:?}"));
    }
    Ok(Pick::Tile { within: *within })
}

/// On either side, or only on one.
fn is_any_minion(when: &When) -> bool {
    matches!(when, When { side: _, minion: true, general: false, race: None, not_race: None, carrying: None, zeal: false })
}

fn stage(targets: &Targets, area: Option<&Area>, effects: &[Effect]) -> Known<Stage> {
    let is_for_eggs = matches!(targets, Targets::Unit(_, target) if target.not_spent_eggs || target.not_spent_d2_eggs);
    if is_for_eggs && !matches!(effects, [Effect { does: Effects::Egg {} | Effects::EggOrHatch { .. }, .. }]) {
        return Err("a choice without spent eggs for something else".into());
    }
    // As many as there have to be. The tile itself makes no difference.
    let of_two = |filter: &UnitFilter| {
        let any_enemy = UnitFilter { side: Side::Enemy, ..UnitFilter::default() };
        unit_pick(filter, &UnitTarget::default()).is_ok_and(|pick| Ok(pick) == unit_pick(&any_enemy, &UnitTarget::default()))
    };
    let two = matches!((targets, area), (Targets::IfTwo(filter), Some(Area::Named(NamedArea::RandomEnemies(2)))) if of_two(filter));
    let mut pick = match targets {
        Targets::Anywhere => Pick::Anywhere,
        Targets::IfTwo(_) if two => Pick::Anywhere,
        Targets::Middle => Pick::Middle,
        Targets::Square => Pick::Square,
        Targets::Occupied => Pick::Spot { near_source: false, occupied: true },
        Targets::Tile(target) => tile_pick(target)?,
        Targets::Unit(filter, target) => unit_pick(filter, target)?,
        other => return Err(format!("a target of {other:?}")),
    };
    let (mut does, mut only, mut group) = (Vec::new(), Vec::new(), None);
    let (mut in_front, mut scattered) = (false, None);
    let mut only_minions = false;
    let of_one = |side: Side| Group {
        side,
        generals: true,
        minions: false,
        half: None,
        most_atk: None,
        column: false,
        row: false,
        away: false,
        near_tiles: false,
        block: false,
        some: None,
    };
    match area {
        None | Some(Area::Named(NamedArea::Nowhere)) => {}
        Some(Area::Named(NamedArea::Square)) if pick == Pick::Square => {}
        Some(Area::Named(NamedArea::InFrontOfEnemies)) => in_front = true,
        Some(Area::Named(NamedArea::RandomNearGeneral(count))) if pick == Pick::Anywhere && effects.len() == 1 => scattered = Some(*count),
        Some(Area::Named(NamedArea::OwnGeneral)) => group = Some(of_one(Side::Ally)),
        Some(Area::Named(NamedArea::EnemyGeneral)) => group = Some(of_one(Side::Enemy)),
        Some(Area::Named(NamedArea::EnemiesInGeneralsColumn)) => {
            group = Some(Group {
                side: Side::Enemy,
                generals: true,
                minions: true,
                half: None,
                most_atk: None,
                column: true,
                row: false,
                away: false,
                near_tiles: false,
                block: false,
                some: None,
            });
        }
        // One after the other, so with more than one effect the first could change what the second does.
        Some(Area::Named(NamedArea::RandomEnemies(2))) if two && effects.iter().filter(|effect| !is_for_later(&effect.does)).count() == 1 => {
            group = Some(Group {
                side: Side::Enemy,
                generals: false,
                minions: true,
                half: None,
                most_atk: None,
                column: false,
                row: false,
                away: false,
                near_tiles: false,
                block: false,
                some: Some(2),
            });
        }
        Some(Area::Named(area @ (NamedArea::NextToTiles(MANA_TILE) | NamedArea::Middle)))
            if pick == if matches!(area, NamedArea::Middle) { Pick::Middle } else { Pick::Anywhere } =>
        {
            only_minions = effects.iter().all(|effect| effect.when.as_ref().is_some_and(is_any_minion));
            let block = pick == Pick::Middle;
            group = Some(Group { minions: true, generals: !only_minions, near_tiles: !block, block, ..of_one(Side::Any) });
        }
        Some(Area::Named(NamedArea::BothGenerals)) => group = Some(of_one(Side::Any)),
        Some(Area::Units(area)) => {
            let UnitsArea { units, square, column, block, half, away_from_generals, by_tile, around_general, alone } = area;
            // Who dies first makes no difference if they all die at once.
            let by_tile = *by_tile && !matches!(effects, [Effect { when: None, does: Effects::Kill {} }]);
            let is_part = *square || *column || *block && pick != Pick::Middle || by_tile || *around_general || *alone;
            match unit_pick(units, &UnitTarget::default())? {
                Pick::Unit { side, generals, race: None, only: None, most_atk, ranged: false, near: None, weakest: false, damaged: None, .. }
                    if !is_part =>
                {
                    let half = half.map(|half| half == Half::Mine);
                    group = Some(Group {
                        side,
                        generals,
                        minions: true,
                        half,
                        most_atk,
                        column: false,
                        row: false,
                        away: *away_from_generals,
                        near_tiles: false,
                        block: false,
                        some: None,
                    })
                }
                _ => return Err(format!("an area of {area:?}")),
            }
        }
        Some(other) => return Err(format!("an area of {other:?}")),
    }
    let of_our_general = group == Some(of_one(Side::Ally));
    let of_their_general = group == Some(of_one(Side::Enemy));
    let of_a_general = of_our_general || of_their_general;
    for effect in effects {
        if is_for_later(&effect.does) {
            continue;
        }
        let mut side = Side::Any;
        let is_sure = |when: &When| {
            let When { side, minion, general, race, not_race, carrying, zeal } = when;
            of_a_general && *general && side.is_none() && !*minion && race.is_none() && not_race.is_none() && carrying.is_none() && !*zeal
        };
        let mut tribe = None;
        if let (Some(When { side: None, minion: false, general: false, race, not_race, carrying: None, zeal: false }), Pick::Unit { .. }) =
            (&effect.when, &pick)
        {
            tribe = match (race, not_race) {
                (Some(race), None) => Some((*race, false)),
                (None, Some(race)) => Some((*race, true)),
                _ => None,
            };
            if tribe.is_some() && !matches!(effect.does, Effects::Apply { .. }) {
                return Err(format!("{:?} for a tribe", effect.does));
            }
        }
        if only_minions {
            side = effect.when.as_ref().and_then(|when| when.side).unwrap_or(Side::Any);
        } else if let Some(when) = effect.when.as_ref().filter(|when| tribe.is_none() && !is_sure(when)) {
            let When { side: wanted, minion, general, race, not_race, carrying, zeal } = when;
            let has_more = *minion || *general || race.is_some() || not_race.is_some() || carrying.is_some() || *zeal;
            side = wanted
                .filter(|_| (group.is_some() || matches!(pick, Pick::Spot { .. })) && !has_more)
                .ok_or(format!("an effect only when {when:?}"))?;
        }
        let is_unit = matches!(pick, Pick::Unit { .. } | Pick::Spot { .. }) || group.is_some();
        let one = match &effect.does {
            Effects::Summon { card, with, neutral: false, .. } if in_front && with.is_empty() => Does::SummonInFrontOfEnemies(*card),
            Effects::Summon { card, with, neutral: false, .. } if pick == (Pick::Place { first: true }) && with.is_empty() => Does::Summon(*card),
            Effects::CloneSource {} if pick == (Pick::Place { first: false }) => Does::SummonAgain,
            other if in_front => return Err(format!("{other:?} in front of enemies")),
            Effects::Summon { card, with, neutral: false, silent: true } if scattered.is_some() && with.is_empty() => {
                Does::Scatter(*card, scattered.expect("just seen"))
            }
            other if scattered.is_some() => return Err(format!("{other:?} by chance where")),
            Effects::Summon { card, with, neutral: false, silent: false } if pick == Pick::Square && with.is_empty() => Does::Spread(*card),
            Effects::ApplyToOwnGeneral { modifiers, once: false } => match &modifiers[..] {
                [one] => Does::Discount(next_minion_less(one).ok_or_else(|| format!("{:?}", effect.does))?),
                _ => return Err(format!("{:?}", effect.does)),
            },
            Effects::Damage { amount } if is_unit => Does::Damage((*amount).into()),
            Effects::Heal { amount } if is_unit => Does::Heal((*amount).into()),
            Effects::HealOwnGeneral { amount } if group.is_none() => Does::HealOurGeneral((*amount).into()),
            Effects::Apply { modifiers } if is_unit => {
                for spec in modifiers.iter().filter(|spec| !(spec.ty == T::PlayerModifierStartTurnGainBonusMana || is_for_nothing(spec))) {
                    only.push(side);
                    does.push(match spec.ty {
                        T::Modifier if of_our_general && spec.rebased == [Stat::Atk, Stat::MaxHp] && spec.removable == Some(false) => {
                            let one = |stat: Stat| spec.buff_of(stat).map(i64::from).ok_or("a stat that is replaced by nothing");
                            Does::Rebase(Buff { atk: one(Stat::Atk)?, hp: one(Stat::MaxHp)? })
                        }
                        T::Modifier if tribe.is_none() && matches!(pick, Pick::Unit { generals: false, .. }) && blinds(spec) => Does::Blind,
                        T::Modifier => match tribe {
                            None => Does::Buff(change_of(spec)?),
                            Some((race, others)) => Does::BuffTribe { race, others, buff: change_of(spec)? },
                        },
                        other if tribe.is_some() => return Err(format!("giving {other:?} to a tribe")),
                        T::ModifierWraithlingFury => Does::Buff(buff_of(spec)?),
                        T::ModifierImmuneToDamage => Does::Immune,
                        T::ModifierSilence => Does::Silence,
                        T::ModifierStunned | T::ModifierStunnedVanar => Does::Stun,
                        T::ModifierCannotDamageGenerals if spec.removable == Some(false) => Does::Harmless,
                        T::ModifierDoubleDamageToMinions if of_our_general && spec.removable == Some(false) => Does::Double,
                        T::PlayerModifierFlashReincarnation if is_flash(spec) && of_our_general => Does::Flash,
                        T::PlayerModifierManaModifierSingleUse if of_our_general && thrift_of(spec).is_some() => {
                            Does::Thrift { bloodbound: thrift_of(spec) == Some(true) }
                        }
                        T::ModifierBlastAttack => Does::Blast,
                        T::ModifierProvoke => Does::Provoke,
                        T::ModifierFrenzy => Does::Frenzy,
                        T::ModifierDealDamageWatchKillTarget => Does::Deadly,
                        T::ModifierFlying if spec.buff_of(Stat::Speed) == Some(14) => Does::Fly,
                        T::ModifierImmuneToDamageByGeneral => Does::Unafraid,
                        T::ModifierBandingDealDamageWatchDrawCard if draws_by_zeal(spec) => Does::Scholar,
                        T::ModifierDeathWatchBuffSelf => Does::Grow(buffs_given(spec)?),
                        T::ModifierDyingWishDamageNearbyAllies if spec.amt() > 0 => Does::Curse(Curse::of(spec)),
                        T::ModifierAttackEqualsHealth if spec.rebased == [Stat::Atk] => Does::AttackFollowsHealth,
                        other => return Err(format!("giving {other:?}")),
                    });
                }
                continue;
            }
            // The enemy General has no other General next to it.
            Effects::Around { side: Side::Enemy, generals, effects } if is_unit && (*generals || of_their_general) => match &effects[..] {
                [Effect { when: None, does: Effects::Damage { amount } }] => Does::DamageAround((*amount).into()),
                other => return Err(format!("{other:?} around a unit")),
            },
            Effects::BuffPerDamage { atk, max_hp } if matches!(pick, Pick::Unit { generals: false, .. }) && group.is_none() => {
                Does::BuffPerHit(Buff { atk: (*atk).into(), hp: (*max_hp).into() })
            }
            Effects::BuffPerArtifact { atk } if of_our_general => Does::BuffPerArtifact((*atk).into()),
            Effects::HealthBecomesAttack {} if is_unit => Does::HealthBecomesAttack,
            Effects::SwapStats {} if is_unit => Does::SwapStats,
            // One that isn't as tired is only known as an enemy.
            Effects::Transform { card, just_as_tired, tired_twice: _, turns: None, with, keeps_copy: false }
                if with.is_empty()
                    && effects.len() == 1
                    && group.is_none()
                    && (*just_as_tired || matches!(pick, Pick::Unit { side: Side::Enemy, .. })) =>
            {
                Does::Transform(*card)
            }
            Effects::Egg {} | Effects::EggOrHatch { .. }
                if matches!(pick, Pick::Unit { generals: false, .. }) && effects.len() == 1 && group.is_none() && is_for_eggs =>
            {
                Does::Egg { mana: if let Effects::EggOrHatch { mana } = effect.does { mana.into() } else { 0 } }
            }
            Effects::ReturnToHand { with } if is_unit && with.is_empty() && group.is_none() && effects.len() == 1 => Does::ReturnToHand,
            Effects::CopyToHand { with } if matches!(pick, Pick::Unit { side: Side::Ally, generals: false, .. }) && effects.len() == 1 => {
                let [stats, cost] = &with[..] else { return Err(format!("a copy in hand with {with:?}")) };
                let gives = |spec: &duelyst_kernel::types::ModifierSpec, stat: Stat| spec.buff_of(stat).map(i64::from);
                let has_stats = stats.ty == T::Modifier
                    && stats.absolute == [Stat::Atk, Stat::MaxHp]
                    && (gives(stats, Stat::Atk), gives(stats, Stat::MaxHp)) == (Some(KEPT_STATS.atk), Some(KEPT_STATS.hp));
                let has_cost =
                    cost.ty == T::ModifierManaCostChange && cost.absolute == [Stat::ManaCost] && gives(cost, Stat::ManaCost) == Some(KEPT_COST);
                if !has_stats || !has_cost || [stats, cost].iter().any(|spec| spec.removable != Some(false)) {
                    return Err("a copy in hand with other stats or another cost".into());
                }
                Does::CopyToHand
            }
            Effects::ComeBackAsMine { with } if matches!(pick, Pick::Unit { side: Side::Enemy, generals: false, .. }) && effects.len() == 1 => {
                match &with[..] {
                    [one] if one.ty == T::Modifier && one.absolute == [Stat::Atk, Stat::MaxHp] && one.heals && one.removable == Some(false) => {
                        let stat = |stat: Stat| one.buff_of(stat).map(i64::from).ok_or("a stat that is replaced by nothing");
                        Does::Take(Buff { atk: stat(Stat::Atk)?, hp: stat(Stat::MaxHp)? })
                    }
                    other => return Err(format!("coming back with {other:?}")),
                }
            }
            Effects::Renew {} if matches!(pick, Pick::Unit { generals: false, .. }) && effects.len() == 1 && group.is_none() => Does::Renew,
            Effects::Kill {} if is_unit => Does::Kill,
            Effects::Dispel {} if matches!(pick, Pick::Spot { .. }) => Does::Dispel(Tiles::Chosen),
            Effects::Dispel {} if pick == Pick::Square => Does::Dispel(Tiles::Square),
            Effects::KillInGeneralsRow {} if group.is_none() && pick == Pick::Anywhere && effects.len() == 1 => {
                let all = Group { side: Side::Any, generals: false, minions: true, ..of_one(Side::Any) };
                group = Some(Group { row: true, ..all });
                Does::Kill
            }
            Effects::DispelAroundGeneral {} => Does::Dispel(Tiles::AroundOurGeneral),
            Effects::Martyr {} if is_unit => Does::Martyr,
            Effects::Consume { .. } if is_unit => Does::Consume,
            Effects::Ready {} if is_unit => Does::Ready,
            Effects::AddHealthToAttack {} if is_unit => Does::AddHealthToAttack,
            Effects::SourceBecomesCopy {} if is_unit => Does::SourceBecomesCopy,
            Effects::Exchange {} if is_unit => Does::Exchange,
            Effects::TakeControl {} if matches!(pick, Pick::Unit { side: Side::Enemy, generals: false, .. }) && effects.len() == 1 => Does::Convert,
            Effects::DrawKind { kind, count, race } => {
                Does::Fetch(Goods::of(*kind, *race).ok_or(format!("{:?}", effect.does))?, i64::try_from(*count).map_err(|why| why.to_string())?)
            }
            Effects::SwapWithSource {} if is_unit => Does::SwapWithSource,
            Effects::ToFrontOfGeneral {} if is_unit => Does::ToFrontOfGeneral,
            Effects::ToBehindGeneral {} if is_unit => Does::ToBehindGeneral,
            Effects::PutInHand { card } => Does::PutInHand(*card),
            Effects::CopyEnemyHand {} if effects.len() == 1 => Does::StealHand,
            Effects::TeleportOwnGeneral {} => Does::GeneralGoes,
            Effects::TeleportSource {} => Does::SourceGoes,
            Effects::RotateAround { damage } => Does::Rotate((*damage).into()),
            Effects::Draw { who: Who::Me, .. } => Does::Draw(1),
            // An Ephemeral unit dies at the end of the turn, which is too late to matter.
            Effects::RemoveAbility { ability: T::ModifierEphemeral, .. } => continue,
            other => return Err(format!("{other:?}")),
        };
        only.push(side);
        does.push(one);
    }
    if in_front {
        pick = Pick::Anywhere;
    }
    if group.is_some() {
        let is_only = does.len() == 1;
        let is_simple = |does: &Does| match does {
            Does::Damage(_) | Does::Heal(_) | Does::Buff(_) | Does::Ready | Does::Stun => true,
            Does::Flash | Does::Thrift { .. } | Does::Rebase(_) | Does::BuffPerArtifact(_) | Does::Double | Does::Immune => of_our_general,
            // Once, however many there are.
            Does::Draw(_) => true,
            Does::Kill => is_only && group.is_some_and(|group| !group.generals),
            Does::DamageAround(_) => of_their_general,
            _ => false,
        };
        let is_block = group.is_some_and(|group| group.block);
        if !(pick == Pick::Anywhere || pick == Pick::Middle && is_block) || !does.iter().all(is_simple) {
            return Err(format!("{does:?} for a whole group"));
        }
    }
    Ok(Stage { pick, group, does, only, aimed: false })
}

/// The rule of a card in the hand or the deck.
pub fn rule_of(ctx: &Context, id: u32) -> Known<Rule> {
    let card = ctx.definition(printed_id(id));
    let rule = read_rule(ctx, card).map_err(|why| format!("{}: {why}", card.name))?;
    Ok(if id == card.id { rule } else { Rule { id, cost: KEPT_COST, ..rule } })
}
fn read_rule(ctx: &Context, card: &Definition) -> Known<Rule> {
    let is_unit = match card.kind {
        Kind::Unit => true,
        Kind::Spell => false,
        Kind::Artifact => return read_artifact(card),
        other => return Err(format!("a card of kind {other:?} in hand")),
    };
    let (mut stages, mut gambit) = (Vec::new(), None);
    let raid = raid_of(card);
    if is_unit {
        for spec in &card.abilities {
            let one = match spec.ty {
                T::ModifierAdjustManaCostByMinionsOnBoard => return Err("a cost that depends on who is there".into()),
                T::ModifierOpeningGambitDamageNearby => Gambit::DamageNearby(spec.amt().into()),
                T::ModifierOpeningGambitDispel => Gambit::DispelNearby,
                T::ModifierOpeningGambitSacrificeNearbyBuffSelf => Gambit::Sacrifice(buffs_given(spec)?),
                T::ModifierOpeningGambitRefreshArtifacts => Gambit::RefreshArtifacts,
                T::ModifierOpeningGambitRemoveRandomArtifact => Gambit::RemoveArtifact,
                T::ModifierOpeningGambitRetrieveMostRecentSpell => Gambit::RetrieveSpell,
                T::ModifierOpeningGambitDrawArtifactFromDeck if spec.count.unwrap_or(1) == 1 => Gambit::DrawArtifact,
                T::ModifierOpeningGambitDrawArtifactFromDeck => return Err("more than one artifact from the deck".into()),
                T::ModifierOpeningGambitDamageInFront => Gambit::DamageInFront(spec.amt().into()),
                T::ModifierOpeningGambitDamageMyGeneral => Gambit::DamageGenerals { ours: spec.amt().into(), theirs: 0 },
                T::ModifierOpeningGambitDamageBothGenerals => Gambit::DamageGenerals { ours: spec.amt().into(), theirs: spec.amt().into() },
                T::ModifierOpeningGambitHealMyGeneral => Gambit::HealOurGeneral(spec.amt().into()),
                T::ModifierOpeningGambitPutCardInHand => Gambit::PutInHand { card: spec.summons(), count: spec.count.unwrap_or(1).into() },
                T::ModifierOpeningGambitApplyModifiers if spec.reaching.is_none() && !spec.with_self => {
                    let near = match spec.radius.unwrap_or(1) {
                        1 => true,
                        COLUMNS => false,
                        other => return Err(format!("playing it with {:?} as far as {other}", spec.ty)),
                    };
                    match &spec.gives[..] {
                        [one] if one.ty == T::ModifierProvoke && near => Gambit::Provoke,
                        _ => Gambit::Buff { buff: buffs_given(spec)?, near },
                    }
                }
                T::ModifierOpeningGambitApplyModifiers if is_ward(spec) => Gambit::Ward,
                T::ModifierOpeningGambitApplyMechazorPlayerModifiers => return Err(format!("playing it with {:?}", spec.ty)),
                T::ModifierOpeningGambitApplyModifiers => return Err(format!("playing it with {:?}", spec.ty)),
                T::ModifierOpeningGambitApplyPlayerModifiers if spec.affects == [Who::Me] && matches!(&spec.gives[..], [one] if is_blessing(one)) => {
                    Gambit::Bless
                }
                T::ModifierOpeningGambitApplyPlayerModifiers if !is_too_late(spec) => return Err(format!("playing it with {:?}", spec.ty)),
                T::ModifierOpeningGambitRetrieveRandomSpell => return Err(format!("playing it with {:?}", spec.ty)),
                _ => continue,
            };
            if gambit.replace(one).is_some() {
                return Err("two Opening Gambits".into());
            }
        }
    } else {
        let targets = card.targets.as_ref().ok_or("a spell without targets")?;
        let first = match raid {
            Some(card) => {
                Stage { pick: Pick::Place { first: true }, group: None, does: vec![Does::Summon(card)], only: vec![Side::Any], aimed: false }
            }
            None => Stage { aimed: card.direct, ..stage(targets, card.area.as_ref(), &card.effects)? },
        };
        stages.push(first);
        if !card.abilities.iter().all(|spec| spec.ty == T::ModifierFading) {
            return Err("a spell with abilities".into());
        }
    }
    let mut next = card.follow_up.as_ref().filter(|_| raid.is_none());
    while let Some(follow_up) = next {
        // Two copies, each next to the one that was chosen.
        let is_plain_choice =
            matches!(&stages[..], [Stage { pick: Pick::Unit { side: Side::Ally, generals: false, .. }, does, .. }] if does.is_empty());
        if !is_unit && is_plain_choice && follow_up.times == 2 && follow_up.then.is_none() && follow_up.needs.is_none() && !follow_up.same_source {
            let mut each = stage(&follow_up.targets, follow_up.area.as_ref(), &follow_up.effects)?;
            if each.pick == (Pick::Place { first: false }) && each.does == [Does::SummonAgain] {
                each.does = vec![Does::Clone];
                stages.extend([each.clone(), each]);
                break;
            }
        }
        if follow_up.needs.is_some() || follow_up.times != 1 || follow_up.same_source {
            return Err(format!("a follow-up with {:?}, {} times", follow_up.needs, follow_up.times));
        }
        // That of a minion can be aimed at anyone.
        let aimed = !is_unit && ctx.definition(follow_up.spell).direct;
        stages.push(Stage { aimed, ..stage(&follow_up.targets, follow_up.area.as_ref(), &follow_up.effects)? });
        next = follow_up.then.as_ref();
    }
    let is_pair = |targets: &Targets| matches!(targets, Targets::Unit(_, target) if target.pair);
    if card.targets.as_ref().is_some_and(is_pair) {
        match &mut stages[..] {
            [_, Stage { pick: Pick::Unit { other, side_of_source: false, near: None, .. }, .. }] if !is_unit => *other = true,
            _ => return Err("a pair without a second choice".into()),
        }
    }
    check_order(&stages, is_unit)?;
    if gambit.is_some() && !stages.is_empty() {
        return Err("an Opening Gambit and a follow-up".into());
    }
    let draws = |does: &Does| matches!(does, Does::Draw(_) | Does::Fetch(..));
    if stages.iter().flat_map(|stage| &stage.does).filter(|does| draws(does)).count() > 1
        && stages.iter().any(|stage| stage.does.iter().any(|does| matches!(does, Does::Fetch(..))))
    {
        return Err("two ways to draw cards".into());
    }
    let airdrop = card.abilities.iter().any(|spec| spec.ty == T::ModifierAirdrop);
    let opens = card.abilities.iter().any(|spec| spec.ty.as_str().starts_with("ModifierOpeningGambit"));
    let seems_to_open = opens || card.follow_up.is_some() && !card.not_opening_gambit;
    let (id, name, cost, race) = (card.id, card.name.clone(), card.cost.into(), card.race);
    // Every ability that the engine takes for a Dying Wish.
    let is_wish = |ty: T| ty.as_str().contains("DyingWish") || matches!(ty, T::ModifierInfiltrate | T::ModifierUnseven | T::ModifierInkhornGaze);
    let wishes = card.abilities.iter().any(|spec| is_wish(spec.ty));
    Ok(Rule { id, name, is_unit, airdrop, artifact: None, cost, race, stages, gambit, opens, seems_to_open, wishes, raids: raid.is_some() })
}
/// Rasha's Curse: an artifact of the enemy General goes in any case, by the choice of a tile next to it or else at once. The card that
/// comes there.
fn raid_of(card: &Definition) -> Option<u32> {
    let of_general = matches!(card.targets, Some(Targets::Anywhere)) && matches!(card.area, Some(Area::Named(NamedArea::EnemyGeneral)));
    let next = card.follow_up.as_ref()?;
    let is_alone = next.needs.is_none() && next.times == 1 && !next.same_source && next.then.is_none() && next.area.is_none();
    // Naming every field makes the compiler ask about a new one.
    let beside = |target: &TileTarget| {
        let TileTarget { any_tile, not_chosen, empty, near, within, from, on, behind_enemies, if_fallen, moves_source } = target;
        let is_more =
            *any_tile || *not_chosen || within.is_some() || from.is_some() || on.is_some() || *behind_enemies || *if_fallen || *moves_source;
        *empty && *near == Some(Near::EnemyGeneral) && !is_more
    };
    if !of_general || !is_alone || !matches!(&next.targets, Targets::Tile(target) if beside(target)) {
        return None;
    }
    match (&card.effects[..], &next.effects[..]) {
        (
            [Effect { when: None, does: Effects::RemoveRandomArtifact { if_crowded: true } }],
            [
                Effect { when: None, does: Effects::RemoveRandomArtifact { if_crowded: false } },
                Effect { when: None, does: Effects::Summon { card, with, neutral: false, .. } },
            ],
        ) if with.is_empty() => Some(*card),
        _ => None,
    }
}
/// Whether nobody on the board is hurt by spells from now on.
fn is_ward(spec: &ModifierSpec) -> bool {
    let is_everyone = |aura: &Aura| aura.to == Side::Any && aura.radius == COLUMNS && aura.generals && aura.itself && aura.race.is_none();
    spec.reaching.as_deref().is_some_and(is_everyone) && matches!(&spec.gives[..], [one] if one.ty == T::ModifierImmuneToSpellDamage)
}
/// Whether it makes attack 1, and nothing else.
fn weakens(spec: &ModifierSpec) -> bool {
    replaces_attack(spec, 1)
}
/// Whether it makes attack 0, and nothing else.
fn blinds(spec: &ModifierSpec) -> bool {
    replaces_attack(spec, 0)
}
fn replaces_attack(spec: &ModifierSpec, by: i32) -> bool {
    let only = Stat::ALL.into_iter().all(|stat| spec.buff_of(stat) == (stat == Stat::Atk).then_some(by));
    spec.ty == T::Modifier && only && spec.absolute == [Stat::Atk] && spec.rebased.is_empty() && spec.fixed.is_empty() && spec.aura.is_none()
}
/// Attack for our minions next to our General.
fn banner_of(spec: &ModifierSpec) -> Known<i64> {
    let aura: &Aura = spec.aura.as_ref().ok_or("an artifact without an aura")?;
    let Aura { to, radius, generals, reaches, kind, itself: _, race, having, having_kind, joined, .. } = aura;
    let Aura { beside_generals_column, tribal, only, min_cost, grants, .. } = aura;
    let is_plain = (*to, *radius, *generals) == (Side::Ally, 1, false) && reaches.is_empty() && kind.is_none() && race.is_none();
    let is_plain = is_plain && having.is_none() && having_kind.is_none() && only.is_none() && min_cost.is_none();
    match &grants[..] {
        [one] if is_plain && one.ty == T::Modifier && !(*joined || *beside_generals_column || *tribal) => match buff_of(one)? {
            Buff { atk, hp: 0 } => Ok(atk),
            _ => Err("an artifact that gives health".into()),
        },
        _ => Err("an artifact with an unusual aura".into()),
    }
}
/// Adds what one part of an artifact gives.
pub fn learn_artifact(artifact: &mut Artifact, spec: &ModifierSpec, is_first: bool) -> Known<()> {
    let safe = match spec.safe_on[..] {
        [] | [Who::Opponent] => false,
        [Who::Me] => true,
        _ => return Err(format!("an artifact that is safe on the turns of {:?}", spec.safe_on)),
    };
    if !is_first && safe != artifact.safe {
        return Err("an artifact that wears down in part".into());
    }
    artifact.safe = safe;
    artifact.holds |= spec.safe_on == [Who::Opponent];
    match spec.ty {
        T::Modifier if is_growth(spec) => artifact.later = true,
        T::Modifier if spec.aura.is_some() => artifact.banner += banner_of(spec)?,
        T::Modifier => {
            let buff = buff_of(spec)?;
            if buff.hp != 0 {
                return Err("an artifact that gives health".into());
            }
            artifact.atk += buff.atk;
        }
        T::ModifierDeathWatchBuffSelf if artifact.reaps == 0 => match buffs_given(spec)? {
            Buff { atk, hp: 0 } if atk > 0 => artifact.reaps = atk,
            _ => return Err("an artifact that gives something else than attack for deaths".into()),
        },
        T::ModifierKillWatchHealSelf => artifact.heals += i64::from(spec.amt()),
        T::ModifierDealDamageWatchSpawnEntity if artifact.spawns.is_none() && spec.count.unwrap_or(1) == 1 => artifact.spawns = Some(spec.summons()),
        T::ModifierDealDamageWatchModifyTarget => match &spec.gives[..] {
            [one] if one.ty == T::ModifierStunnedVanar && !one.also_generals => artifact.freezes = true,
            [one] if weakens(one) => (artifact.weakens, artifact.weakens_generals) = (true, artifact.weakens_generals | one.also_generals),
            _ => return Err(format!("an artifact with an unusual {:?}", spec.ty)),
        },
        T::ModifierAbsorbDamage if artifact.absorbs == 0 && spec.kind.is_none() && !spec.every_time => artifact.absorbs = spec.amt().into(),
        T::ModifierOnRemoveShuffleIntoDeck => artifact.reshuffles = true,
        T::ModifierBlastAttack if !artifact.blast => artifact.blast = true,
        T::ModifierBackstab => artifact.backstab += i64::from(spec.backstab_bonus),
        T::ModifierSituationalBuffSelfIfUnitBehind => {
            let buff = buffs_given(spec)?;
            if buff.hp != 0 {
                return Err("an artifact that gives health".into());
            }
            artifact.backed += buff.atk;
        }
        T::ModifierMyMoveWatchUnitBehindFollows => artifact.leads = true,
        ty if waits_for_a_turn(ty) => artifact.later = true,
        other => return Err(format!("an artifact with {other:?}")),
    }
    Ok(())
}
fn read_artifact(card: &Definition) -> Known<Rule> {
    let mut artifact = Artifact::default();
    for (place, spec) in card.gives.iter().enumerate() {
        learn_artifact(&mut artifact, spec, place == 0)?;
    }
    if card.gives.is_empty() || !card.effects.is_empty() || card.follow_up.is_some() || !card.abilities.is_empty() {
        return Err("an artifact that does something else".into());
    }
    let (id, name, cost) = (card.id, card.name.clone(), card.cost.into());
    Ok(Rule {
        id,
        name,
        is_unit: false,
        airdrop: false,
        artifact: Some(artifact),
        cost,
        race: None,
        stages: Vec::new(),
        gambit: None,
        opens: false,
        seems_to_open: false,
        wishes: false,
        raids: false,
    })
}

/// All that a card does is worked out at once, from how things were before it. That is only right
/// if no choice depends on what an earlier one did, except on whether its target still lives.
fn check_order(stages: &[Stage], is_unit: bool) -> Known<()> {
    for (place, stage) in stages.iter().enumerate() {
        let before = &stages[..place];
        let is_buff = |does: &Does| matches!(does, Does::Buff(_) | Does::BuffTribe { .. } | Does::Draw(_));
        // Who of ours dies first makes no difference to which enemy can be chosen.
        let kills_ours = |stage: &Stage| stage.does == [Does::Kill] && matches!(stage.pick, Pick::Unit { side: Side::Ally, .. });
        match &stage.pick {
            Pick::Unit { near, side_of_source, other, weakest, most_atk, damaged, .. } => {
                let is_enemy = matches!(stage.pick, Pick::Unit { side: Side::Enemy, near: None, .. });
                let changes = before.iter().filter(|stage| !(is_enemy && kills_ours(stage)));
                if !changes.flat_map(|stage| &stage.does).all(is_buff) {
                    return Err("a choice of unit after something else happened".into());
                }
                // A new minion doesn't change the attack of an enemy, but Opening Gambits could.
                if *weakest && is_unit || (*weakest || most_atk.is_some() || damaged.is_some()) && place > 0 {
                    return Err("a later choice by attack or health".into());
                }
                if *near == Some(Beside::Source) && !(is_unit && place == 0) || (*side_of_source || *other) && place != 1 {
                    return Err("a choice that depends on an unusual one".into());
                }
            }
            Pick::Tile { .. } if stage.does == [Does::SourceGoes] => {
                let is_from_unit = matches!(before.last(), Some(Stage { pick: Pick::Unit { .. }, group: None, does, .. }) if matches!(does[..], [] | [Does::Damage(_) | Does::Buff(_)]));
                if !is_from_unit || before.len() != 1 {
                    return Err("moving something other than the first choice".into());
                }
            }
            Pick::Tile { .. } if stage.does == [Does::GeneralGoes] && place == 0 => {}
            Pick::Tile { .. } => return Err(format!("{:?} on a free tile", stage.does)),
            Pick::Spot { near_source, .. }
                if place == 0 && *near_source == is_unit && matches!(stage.does[..], [Does::Dispel(_)] | [Does::Dispel(_), Does::Damage(_)]) =>
            {
                continue;
            }
            Pick::Square if place == 0 && !is_unit && matches!(stage.does[..], [Does::Dispel(_) | Does::Spread(_)]) => {}
            Pick::Place { first: true } if place == 0 && !is_unit && matches!(stage.does[..], [Does::Summon(_)]) => {}
            Pick::Place { first: false }
                if (1..4).contains(&place)
                    && !is_unit
                    && stage.does == [Does::SummonAgain]
                    && before.iter().all(|stage| matches!(stage.does[..], [Does::Summon(_) | Does::SummonAgain])) => {}
            Pick::Place { first: false } if place > 0 && !is_unit && stage.does == [Does::Clone] => {}
            Pick::Middle | Pick::Anywhere if place == 0 => {}
            other => return Err(format!("{other:?} as a later choice")),
        }
        if stage.does.contains(&Does::SourceBecomesCopy)
            && !(is_unit && stages.len() == 1 && matches!(stage.pick, Pick::Unit { side: Side::Enemy | Side::Any, generals: false, .. }))
        {
            return Err("becoming a copy of something other than a minion".into());
        }
        if stage.does.contains(&Does::Silence) && stage.does.len() > 1 {
            return Err(format!("{:?} at once", stage.does));
        }
        // A minion that has just come swaps with whoever is chosen.
        let swaps = stage.does.contains(&Does::SwapWithSource);
        let wants_two = swaps && !(is_unit && stages.len() == 1 && stage.does.len() == 1);
        if wants_two
            && !(place == 1
                && before[0].does.is_empty()
                && matches!(stage.pick, Pick::Unit { side_of_source: true, .. } | Pick::Unit { other: true, .. }))
        {
            return Err("swapping with something other than the first choice".into());
        }
        let is_large = |does: &&Does| {
            !matches!(
                does,
                Does::Buff(_)
                    | Does::BuffTribe { .. }
                    | Does::Draw(_)
                    | Does::Fetch(..)
                    | Does::PutInHand(_)
                    | Does::Heal(_)
                    | Does::HealOurGeneral(_)
                    | Does::DamageAround(_)
                    | Does::Harmless
                    | Does::Provoke
                    | Does::Frenzy
                    | Does::Deadly
                    | Does::Stun
                    | Does::Discount(_)
            )
        };
        if stage.does.iter().filter(is_large).count() > 1 {
            return Err(format!("{:?} at once", stage.does));
        }
    }
    Ok(())
}
