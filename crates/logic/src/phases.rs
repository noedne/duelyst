//! What follows a command's own damage, in the engine's order: rounds of effects, deaths that add effects to the next round, and those
//! who watch for deaths once no effects are left. Written once: `Plain` plays it with numbers, `Model` makes constraints of it.
//!
//! An ability is data. Nothing here may be about two abilities together.

use crate::model::{FALSE, Lit, Model, Sum, TRUE, sum};

/// All that a rule can do with what may not be known yet.
pub trait Logic {
    type Bool: Copy + PartialEq;
    type Int: Clone;
    fn yes(&self) -> Self::Bool;
    fn number(&self, n: i64) -> Self::Int;
    fn not(&self, a: Self::Bool) -> Self::Bool;
    fn any(&mut self, of: Vec<Self::Bool>) -> Self::Bool;
    fn sum(&mut self, of: Vec<Self::Int>) -> Self::Int;
    fn times(&self, a: &Self::Int, by: i64) -> Self::Int;
    fn least(&mut self, a: &Self::Int, b: &Self::Int) -> Self::Int;
    fn at_least(&mut self, a: &Self::Int, n: i64) -> Self::Bool;
    /// The number, or 0.
    fn when(&mut self, is: Self::Bool, a: &Self::Int) -> Self::Int;
    /// Certainly not, so that nothing has to be made for it.
    fn never(&self, a: Self::Bool) -> bool;
    fn surely(&self, a: Self::Bool) -> bool {
        self.never(self.not(a))
    }

    fn no(&self) -> Self::Bool {
        self.not(self.yes())
    }
    fn all(&mut self, of: Vec<Self::Bool>) -> Self::Bool {
        let of = of.into_iter().map(|a| self.not(a)).collect();
        let any = self.any(of);
        self.not(any)
    }
}

pub struct Plain;
impl Logic for Plain {
    type Bool = bool;
    type Int = i64;
    fn yes(&self) -> bool {
        true
    }
    fn number(&self, n: i64) -> i64 {
        n
    }
    fn not(&self, a: bool) -> bool {
        !a
    }
    fn any(&mut self, of: Vec<bool>) -> bool {
        of.contains(&true)
    }
    fn sum(&mut self, of: Vec<i64>) -> i64 {
        of.iter().sum()
    }
    fn times(&self, a: &i64, by: i64) -> i64 {
        a * by
    }
    fn least(&mut self, a: &i64, b: &i64) -> i64 {
        *a.min(b)
    }
    fn at_least(&mut self, a: &i64, n: i64) -> bool {
        *a >= n
    }
    fn when(&mut self, is: bool, a: &i64) -> i64 {
        if is { *a } else { 0 }
    }
    fn never(&self, a: bool) -> bool {
        !a
    }
}

impl Logic for Model {
    type Bool = Lit;
    type Int = Sum;
    fn yes(&self) -> Lit {
        TRUE
    }
    fn number(&self, n: i64) -> Sum {
        n.into()
    }
    fn not(&self, a: Lit) -> Lit {
        !a
    }
    fn any(&mut self, of: Vec<Lit>) -> Lit {
        self.or(of)
    }
    fn sum(&mut self, of: Vec<Sum>) -> Sum {
        sum(of)
    }
    fn times(&self, a: &Sum, by: i64) -> Sum {
        a.clone() * by
    }
    fn least(&mut self, a: &Sum, b: &Sum) -> Sum {
        self.min(&[a.clone(), b.clone()])
    }
    fn at_least(&mut self, a: &Sum, n: i64) -> Lit {
        self.is_at_least(a, n)
    }
    fn when(&mut self, is: Lit, a: &Sum) -> Sum {
        Model::when(self, is, a)
    }
    fn never(&self, a: Lit) -> bool {
        a == FALSE
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    /// It dies itself.
    Dies,
    /// It kills another unit.
    Kills,
    /// Another unit dies.
    AnotherDies,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    HurtTheirGeneral(i64),
    HealItsGeneral(i64),
    HurtFriendsAround(i64),
    /// The first on its own player's turn, the second on the other's. All turns here are ours.
    HealOrHurt(i64),
    /// Another unit comes where it was, which is not on the board before. That waits for its turn like damage.
    Leaves(usize),
    /// At once, unlike the others.
    Grow {
        atk: i64,
        hp: i64,
    },
}
#[derive(Clone)]
pub struct Ability<B> {
    pub when: When,
    pub what: Vec<What>,
    /// It has this before the command.
    pub works: B,
    /// Silence doesn't take it away.
    pub fixed: bool,
}

/// What can be read off a unit.
#[derive(Clone)]
pub struct Stats<L: Logic> {
    pub atk: L::Int,
    pub hp: L::Int,
    pub max_hp: L::Int,
}
/// What the command itself does to a unit, in this order.
pub struct Command<L: Logic> {
    pub gives_atk: L::Int,
    pub gives_hp: L::Int,
    pub silences: L::Bool,
    pub heals: L::Int,
    pub hurts: L::Int,
}
/// Silence takes away all that a unit was given. The damage that it has taken stays.
pub fn command<L: Logic>(l: &mut L, unit: &Stats<L>, base: [i64; 2], does: &Command<L>) -> Stats<L> {
    let atk = l.sum(vec![unit.atk.clone(), does.gives_atk.clone()]);
    let max_hp = l.sum(vec![unit.max_hp.clone(), does.gives_hp.clone()]);
    let mut taken = |now: &L::Int, base: i64| {
        let (now, base) = (l.times(now, -1), l.number(base));
        let change = l.sum(vec![base, now]);
        l.when(does.silences, &change)
    };
    let (less_atk, less_hp) = (taken(&atk, base[0]), taken(&max_hp, base[1]));
    let hurts = l.times(&does.hurts, -1);
    Stats {
        atk: l.sum(vec![atk, less_atk]),
        hp: l.sum(vec![unit.hp.clone(), does.gives_hp.clone(), less_hp.clone(), does.heals.clone(), hurts]),
        max_hp: l.sum(vec![max_hp, less_hp]),
    }
}

pub struct Unit<L: Logic> {
    /// Before the command: whatever changes sides kills nobody.
    pub mine: L::Bool,
    /// It came to the board on the side whose turn it is. Those hear of anything first, even after they change sides.
    pub hears_first: bool,
    pub general: bool,
    pub abilities: Vec<Ability<L::Bool>>,
    /// By the command.
    pub silenced: L::Bool,
    pub immune: L::Bool,
    /// It does no damage to Generals.
    pub harmless: L::Bool,
    /// The friends next to it, by unit. Only for whoever hurts them.
    pub around: Vec<(usize, L::Bool)>,
    /// On the board, once the command's own effects are done.
    pub alive: L::Bool,
    /// Has died of those.
    pub died: L::Bool,
    pub hp: L::Int,
    pub max_hp: L::Int,
}
/// Whether the first unit is told of before the second, if both die of the command itself and aren't held back.
pub type Before<L> = Box<dyn Fn(&mut L, usize, usize) -> <L as Logic>::Bool>;
pub struct Start<L: Logic> {
    /// In the order in which they came to the board.
    pub units: Vec<Unit<L>>,
    /// Who died of the command itself is told of in this order.
    pub order: Vec<usize>,
    /// If that isn't known yet: what `order` has only counts then where it makes no difference.
    pub before: Option<Before<L>>,
    /// Who has killed whom with the command: the killer first.
    pub kills: Vec<(usize, usize, L::Bool)>,
    /// Those deaths were held back until the card had done everything: at most one, or one on each side if `two`.
    pub held: L::Bool,
    pub two: bool,
    /// If a General dies of the command itself, nothing comes of any death.
    pub ends: L::Bool,
    /// How many rounds there can be of effects of the dead before those who watch act.
    pub rounds: usize,
}
pub struct End<L: Logic> {
    /// The game was over before anybody was told of a death.
    pub over: L::Bool,
    pub alive: Vec<L::Bool>,
    /// At any time, also before.
    pub died: Vec<L::Bool>,
    pub hp: Vec<L::Int>,
    pub grown: Vec<[L::Int; 2]>,
    /// How often each was hurt here, and by how much in all.
    pub hits: Vec<L::Int>,
    pub damage: Vec<L::Int>,
}

/// One hit or one healing that waits for its turn.
struct Effect<L: Logic> {
    on: usize,
    /// Damage if less than 0.
    amount: i64,
    /// Of one source, so that its effects can be added up.
    source: usize,
    /// Only if that one is on our side, or only if it isn't.
    if_ours: bool,
    by: L::Bool,
    /// What it is an answer to has happened.
    after: L::Bool,
    /// Whose death that is, if that can matter for the order.
    dead: usize,
}

/// What a unit gains for each of some deaths, in attack and health. It is added up, as nothing else happens in between.
struct Growth<L: Logic> {
    of: usize,
    by: [i64; 2],
    works: L::Bool,
    times: Vec<L::Int>,
}

struct Rounds<'a, L: Logic> {
    l: &'a mut L,
    start: Start<L>,
    end: End<L>,
    queue: Vec<Effect<L>>,
    /// Who comes in this round. Nothing else in the queue can be about them, as they weren't there when it was told.
    coming: Vec<(usize, L::Bool)>,
    /// Growth since the last round.
    growth: Vec<Growth<L>>,
}

pub fn play<L: Logic>(l: &mut L, start: Start<L>) -> End<L> {
    let count = start.units.len();
    let zero = l.number(0);
    let end = End {
        over: l.no(),
        alive: start.units.iter().map(|unit| unit.alive).collect(),
        died: start.units.iter().map(|unit| unit.died).collect(),
        hp: start.units.iter().map(|unit| unit.hp.clone()).collect(),
        grown: vec![[zero.clone(), zero.clone()]; count],
        hits: vec![zero.clone(); count],
        damage: vec![zero; count],
    };
    let (held, ends, rounds) = (start.held, start.ends, start.rounds);
    let mut r = Rounds { l, start, end, queue: Vec::new(), coming: Vec::new(), growth: Vec::new() };
    let mut latest = r.end.died.clone();
    // Then the game is over before anybody is told, if a General has died.
    let generals = (0..count).filter(|&u| r.start.units[u].general).map(|u| latest[u]).collect();
    let general = r.l.any(generals);
    let over = r.l.all(vec![general, ends]);
    r.end.over = over;
    let not_yet = r.l.any(vec![held, over]);
    let goes_on = r.l.not(over);
    let held = r.l.all(vec![held, goes_on]);
    // What was held back is told in one go: first the death of one of ours, then that of one of theirs. Who that is may not be known.
    let passes: &[Option<bool>] = if r.start.two { &[Some(true), Some(false)] } else { &[None] };
    for &ours in passes {
        let each: Vec<L::Bool> = (0..count)
            .map(|dead| {
                let mine = r.start.units[dead].mine;
                let side = match ours {
                    Some(true) => mine,
                    Some(false) => r.l.not(mine),
                    None => r.l.yes(),
                };
                r.l.all(vec![latest[dead], held, side])
            })
            .collect();
        for (dead, &died) in each.iter().enumerate() {
            r.dies(dead, died, true);
        }
        // The dead are cleared away one at a time as they are told of, so the second still hears of the first.
        let one = r.l.any(each);
        let there: Vec<L::Bool> = (0..count)
            .map(|u| {
                let mine = r.start.units[u].mine;
                let waits = if ours == Some(true) { vec![latest[u], held, r.l.not(mine)] } else { vec![r.l.no()] };
                let waits = r.l.all(waits);
                r.l.any(vec![r.end.alive[u], waits])
            })
            .collect();
        r.was_death(None, one, &there);
    }
    let known = r.queue.len();
    let later = r.l.not(not_yet);
    let mut untold: Vec<L::Bool> = latest.iter().map(|&died| r.l.all(vec![died, later])).collect();
    for dead in r.start.order.clone() {
        r.dies(dead, untold[dead], true);
    }
    for round in 1..=rounds {
        if r.queue.is_empty() && r.coming.is_empty() {
            break;
        }
        let order;
        let before = if round == 1 { r.start.before.take() } else { None };
        (latest, order) = r.carry_out(if round == 1 { known } else { 0 }, before);
        for dead in order {
            let died = latest[dead];
            untold[dead] = r.l.any(vec![untold[dead], died]);
            if round < rounds {
                r.dies(dead, died, false);
            }
        }
    }
    // The game is over if a General has died by now.
    let generals = (0..count).filter(|&u| r.start.units[u].general).map(|u| r.end.died[u]).collect();
    let over = r.l.any(generals);
    let goes_on = r.l.not(over);
    let there = r.end.alive.clone();
    for (dead, &died) in untold.iter().enumerate() {
        let heard = r.l.all(vec![died, goes_on]);
        r.was_death(Some(dead), heard, &there);
    }
    // Whoever watches for deaths only hurts Generals, so this is the last round.
    r.carry_out(0, None);
    r.end
}

impl<L: Logic> Rounds<'_, L> {
    /// Whoever hears of anything, in order: each unit, if it is on that side.
    fn hearers(&self) -> Vec<(usize, bool, L::Bool)> {
        let mut hear: Vec<usize> = (0..self.start.units.len()).collect();
        hear.sort_by_key(|&u| !self.start.units[u].hears_first);
        let mine = |u: usize| self.start.units[u].mine;
        let sides = hear.into_iter().flat_map(|u| [(u, true, mine(u)), (u, false, self.l.not(mine(u)))]);
        sides.filter(|&(_, _, is)| !self.l.never(is)).collect()
    }
    /// A death as it happens, for the one that dies and for whoever has killed it.
    fn dies(&mut self, dead: usize, died: L::Bool, by_command: bool) {
        for (u, ours, is) in self.hearers() {
            if u == dead {
                self.tell(u, ours, When::Dies, dead, died, is);
            } else if by_command {
                let kills: Vec<L::Bool> = self.start.kills.iter().filter(|kill| (kill.0, kill.1) == (u, dead)).map(|kill| kill.2).collect();
                let kills = self.l.any(kills);
                let kills = self.l.all(vec![is, kills]);
                self.tell(u, ours, When::Kills, dead, died, kills);
            }
        }
    }
    /// A death for those who watch, once everything else is done. `there` leaves out the dead one if it isn't known.
    fn was_death(&mut self, dead: Option<usize>, died: L::Bool, there: &[L::Bool]) {
        for (u, ours, is) in self.hearers().into_iter().filter(|hears| Some(hears.0) != dead) {
            let hears = self.l.all(vec![is, there[u]]);
            self.tell(u, ours, When::AnotherDies, dead.unwrap_or(u), died, hears);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn tell(&mut self, u: usize, ours: bool, when: When, dead: usize, died: L::Bool, hears: L::Bool) {
        if self.l.never(died) || self.l.never(hears) {
            return;
        }
        for a in 0..self.start.units[u].abilities.len() {
            let ability = self.start.units[u].abilities[a].clone();
            if ability.when != when {
                continue;
            }
            let mut needs = vec![ability.works, hears];
            if !ability.fixed {
                needs.push(self.l.not(self.start.units[u].silenced));
            }
            let by = self.l.all(needs);
            if self.l.never(by) {
                continue;
            }
            for what in ability.what {
                self.does((u, ours), what, by, died, dead);
            }
        }
    }

    fn does(&mut self, (u, mine): (usize, bool), what: What, by: L::Bool, after: L::Bool, dead: usize) {
        let what = match what {
            What::HealOrHurt(amount) if mine => What::HealItsGeneral(amount),
            What::HealOrHurt(amount) => What::HurtTheirGeneral(amount),
            other => other,
        };
        let general = |ours: bool| self.start.units.iter().position(|unit| unit.general && self.l.never(unit.mine) != ours).expect("a General");
        match what {
            What::HurtTheirGeneral(amount) => self.hurt((u, mine), general(!mine), amount, by, after, dead),
            What::HealItsGeneral(amount) => {
                let on = general(mine);
                self.queue.push(Effect { on, amount, source: u, if_ours: mine, by, after, dead });
            }
            What::HurtFriendsAround(amount) => {
                for (v, near) in self.start.units[u].around.clone() {
                    // Whoever comes in the rounds has to be there by now. For the others it is enough that nothing hurts the dead.
                    let is_there = if self.l.never(self.start.units[v].alive) { self.end.alive[v] } else { self.l.yes() };
                    let by = self.l.all(vec![by, near, is_there]);
                    self.hurt((u, mine), v, amount, by, after, dead);
                }
            }
            What::Leaves(new) => {
                let comes = self.l.all(vec![by, after]);
                self.coming.push((new, comes));
            }
            What::HealOrHurt(_) => unreachable!("one of the two by now"),
            What::Grow { atk, hp } => {
                let one = self.l.number(1);
                let time = self.l.when(after, &one);
                match self.growth.iter_mut().find(|growth| (growth.of, growth.by) == (u, [atk, hp]) && growth.works == by) {
                    Some(growth) => growth.times.push(time),
                    None => self.growth.push(Growth { of: u, by: [atk, hp], works: by, times: vec![time] }),
                }
            }
        }
    }
    fn grow(&mut self) {
        for Growth { of: u, by, works, times } in std::mem::take(&mut self.growth) {
            let times = self.l.sum(times);
            let times = self.l.when(works, &times);
            let [more_atk, more_hp] = by.map(|by| self.l.times(&times, by));
            let [old_atk, old_hp] = self.end.grown[u].clone();
            self.end.grown[u] = [self.l.sum(vec![old_atk, more_atk]), self.l.sum(vec![old_hp, more_hp.clone()])];
            self.end.hp[u] = self.l.sum(vec![self.end.hp[u].clone(), more_hp]);
        }
    }
    fn hurt(&mut self, (source, if_ours): (usize, bool), on: usize, amount: i64, by: L::Bool, after: L::Bool, dead: usize) {
        let unit = &self.start.units[on];
        let mut needs = vec![by, self.l.not(unit.immune)];
        if unit.general {
            needs.push(self.l.not(self.start.units[source].harmless));
        }
        let by = self.l.all(needs);
        self.queue.push(Effect { on, amount: -amount, source, if_ours, by, after, dead });
    }

    /// Everything that waits, in order. Gives who dies of it, and in which order to tell of them: whoever is first hit by what surely
    /// kills it comes first. What isn't known yet leaves them in the order in which they are first hit.
    /// The first `known` effects are in order in any case, the others if there is no `before`. The two never happen together.
    fn carry_out(&mut self, known: usize, before: Option<Before<L>>) -> (Vec<L::Bool>, Vec<usize>) {
        self.grow();
        let effects: Vec<(usize, Effect<L>)> = std::mem::take(&mut self.queue).into_iter().enumerate().collect();
        let effects: Vec<_> = effects.into_iter().filter(|(_, effect)| !self.l.never(effect.by) && !self.l.never(effect.after)).collect();
        let mut latest = vec![self.l.no(); self.start.units.len()];
        let mut order: Vec<(usize, usize)> = Vec::new();
        for u in 0..self.start.units.len() {
            if self.l.never(self.end.alive[u]) {
                continue; // also those that come in this round
            }
            // Where it is hit, and whether it falls there.
            let mut falls: Vec<(usize, L::Bool)> = Vec::new();
            for is_known in [true, false] {
                // Those on others make no difference to it.
                let part = effects.iter().filter(|(place, effect)| effect.on == u && (*place < known) == is_known);
                let (places, on): (Vec<usize>, Vec<&Effect<L>>) = part.map(|(place, effect)| (*place, effect)).unzip();
                if on.is_empty() {
                    continue;
                }
                let (hurting, healing): (Vec<&Effect<L>>, Vec<&Effect<L>>) = on.iter().partition(|effect| effect.amount < 0);
                let is_mixed = !hurting.is_empty() && !healing.is_empty();
                // What one unit does depends on its side, so only one of the two happens, and their order makes no difference.
                let is_either =
                    is_mixed && healing.iter().all(|heal| hurting.iter().all(|hurt| heal.source == hurt.source && heal.if_ours != hurt.if_ours));
                if let Some(before) = before.as_ref().filter(|_| is_mixed && !is_either && !is_known) {
                    let each = self.in_unknown_order(u, &on, before);
                    falls.extend(each.into_iter().map(|falls| (places[0], falls)));
                    continue;
                }
                let changes: Vec<(bool, L::Int, L::Int)> = if is_either {
                    vec![self.added_up(&healing), self.added_up(&hurting)]
                } else if !is_mixed {
                    vec![self.added_up(&on)]
                } else {
                    self.one_by_one(&on)
                };
                for (n, (hurts, amount, times)) in changes.into_iter().enumerate() {
                    let hp = self.l.sum(vec![self.end.hp[u].clone(), amount.clone()]);
                    if hurts {
                        let lives = self.l.at_least(&hp, 1);
                        falls.push((places[n], self.l.not(lives)));
                        self.end.hp[u] = hp;
                        self.end.hits[u] = self.l.sum(vec![self.end.hits[u].clone(), times]);
                        let amount = self.l.times(&amount, -1);
                        self.end.damage[u] = self.l.sum(vec![self.end.damage[u].clone(), amount]);
                    } else {
                        let most = self.l.sum(vec![self.start.units[u].max_hp.clone(), self.end.grown[u][1].clone()]);
                        self.end.hp[u] = self.l.least(&hp, &most);
                    }
                }
            }
            let Some(&(first, _)) = falls.first() else { continue };
            let killer = falls.iter().find(|(_, falls)| self.l.surely(*falls)).map_or(first, |(place, _)| *place);
            order.push((killer, u));
            let was = self.end.alive[u];
            let falls = self.l.any(falls.into_iter().map(|(_, falls)| falls).collect());
            latest[u] = self.l.all(vec![was, falls]);
            let stays = self.l.not(falls);
            self.end.alive[u] = self.l.all(vec![was, stays]);
            self.end.died[u] = self.l.any(vec![self.end.died[u], latest[u]]);
        }
        for (new, comes) in std::mem::take(&mut self.coming) {
            self.end.alive[new] = self.l.any(vec![self.end.alive[new], comes]);
        }
        order.sort_unstable();
        (latest, order.into_iter().map(|(_, u)| u).collect())
    }
    /// The same for damage and healing whose order isn't known. Healing stops at the maximum, so in the end there is what everything together
    /// leaves, but no more than the maximum and what came after any one healing. Of one that doesn't happen that is true as well.
    fn in_unknown_order(&mut self, u: usize, effects: &[&Effect<L>], before: &Before<L>) -> Vec<L::Bool> {
        const ENOUGH: i64 = 1000; // more than any health
        let count = effects.len();
        let changes = self.one_by_one(effects);
        let mut first = vec![vec![self.l.no(); count]; count];
        for i in 0..count {
            for j in i + 1..count {
                let (a, b) = (effects[i].dead, effects[j].dead);
                first[i][j] = if a == b { self.l.yes() } else { before(self.l, a, b) };
                first[j][i] = self.l.not(first[i][j]);
            }
        }
        let hp = self.end.hp[u].clone();
        let most = self.l.sum(vec![self.start.units[u].max_hp.clone(), self.end.grown[u][1].clone()]);
        let heals: Vec<usize> = (0..count).filter(|&i| !changes[i].0).collect();
        // What is left after `last`, or after everything.
        let left = |l: &mut L, last: Option<usize>| {
            let mut so_far = vec![hp.clone()];
            for j in 0..count {
                let counts = last.map_or(l.yes(), |last| if j == last { l.yes() } else { first[j][last] });
                so_far.push(l.when(counts, &changes[j].1));
            }
            let mut left = l.sum(so_far);
            for &heal in &heals {
                let mut since = vec![most.clone()];
                for j in (0..count).filter(|&j| j != heal) {
                    let mut needs = vec![first[heal][j]];
                    needs.extend(last.filter(|&last| last != j).map(|last| first[j][last]));
                    let counts = l.all(needs);
                    since.push(l.when(counts, &changes[j].1));
                }
                if let Some(last) = last {
                    let too_late = l.not(first[heal][last]);
                    let enough = l.number(ENOUGH);
                    since.push(l.when(too_late, &enough));
                }
                let since = l.sum(since);
                left = l.least(&left, &since);
            }
            left
        };
        let mut falls = Vec::new();
        for (k, effect) in effects.iter().enumerate().filter(|(k, _)| changes[*k].0) {
            let now = left(self.l, Some(k));
            let lives = self.l.at_least(&now, 1);
            let dies = self.l.not(lives);
            falls.push(self.l.all(vec![dies, effect.by, effect.after]));
            self.end.hits[u] = self.l.sum(vec![self.end.hits[u].clone(), changes[k].2.clone()]);
            let amount = self.l.times(&changes[k].1, -1);
            self.end.damage[u] = self.l.sum(vec![self.end.damage[u].clone(), amount]);
        }
        self.end.hp[u] = left(self.l, None);
        falls
    }
    fn one_by_one(&mut self, effects: &[&Effect<L>]) -> Vec<(bool, L::Int, L::Int)> {
        let mut changes = Vec::new();
        for effect in effects {
            let is = self.l.all(vec![effect.by, effect.after]);
            let one = self.l.number(1);
            let times = self.l.when(is, &one);
            changes.push((effect.amount < 0, self.l.times(&times, effect.amount), times));
        }
        changes
    }
    /// For each source, how often it does the same thing under the same condition.
    fn added_up(&mut self, effects: &[&Effect<L>]) -> (bool, L::Int, L::Int) {
        type Group<L> = (usize, i64, <L as Logic>::Bool, Vec<<L as Logic>::Int>);
        let mut groups: Vec<Group<L>> = Vec::new();
        for effect in effects {
            let one = self.l.number(1);
            let time = self.l.when(effect.after, &one);
            match groups.iter_mut().find(|group| (group.0, group.1) == (effect.source, effect.amount) && group.2 == effect.by) {
                Some(group) => group.3.push(time),
                None => groups.push((effect.source, effect.amount, effect.by, vec![time])),
            }
        }
        let (mut amounts, mut times) = (Vec::new(), Vec::new());
        for (_, amount, by, each) in groups {
            let each = self.l.sum(each);
            let each = self.l.when(by, &each);
            amounts.push(self.l.times(&each, amount));
            times.push(each);
        }
        (effects[0].amount < 0, self.l.sum(amounts), self.l.sum(times))
    }
}
