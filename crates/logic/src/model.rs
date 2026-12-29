//! Builds a model for CP-SAT: true-or-false variables, whole numbers, and what must hold between them.
//! What is already certain is worked out here, so rules that can't matter in a position cost nothing.

use crate::cpsat::Message;
use std::collections::HashMap;
use std::ops::{Add, AddAssign, Mul, Neg, Not, Sub};

/// A true-or-false variable, or the opposite of one: OR-Tools numbers those from -1 down.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Lit(i32);
/// The first variable of each model is always 1.
pub const TRUE: Lit = Lit(0);
pub const FALSE: Lit = Lit(-1);
impl Not for Lit {
    type Output = Lit;
    fn not(self) -> Lit {
        Lit(-self.0 - 1)
    }
}
impl Lit {
    pub fn is_open(self) -> bool {
        self != TRUE && self != FALSE
    }
    pub fn value(self, values: &[i64]) -> bool {
        if self.0 >= 0 { values[self.0 as usize] == 1 } else { values[(!self).0 as usize] == 0 }
    }
}
impl From<bool> for Lit {
    fn from(is: bool) -> Lit {
        if is { TRUE } else { FALSE }
    }
}

/// A sum of variables, each times a number, plus a number.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Sum {
    terms: Vec<(i32, i64)>,
    plus: i64,
}
impl Sum {
    pub fn constant(&self) -> Option<i64> {
        self.terms.is_empty().then_some(self.plus)
    }
    pub fn value(&self, values: &[i64]) -> i64 {
        self.plus + self.terms.iter().map(|&(var, by)| by * values[var as usize]).sum::<i64>()
    }
}
impl From<i64> for Sum {
    fn from(plus: i64) -> Sum {
        Sum { terms: Vec::new(), plus }
    }
}
impl From<Lit> for Sum {
    fn from(lit: Lit) -> Sum {
        match lit {
            TRUE => 1.into(),
            FALSE => 0.into(),
            Lit(var) if var >= 0 => Sum { terms: vec![(var, 1)], plus: 0 },
            _ => Sum { terms: vec![((!lit).0, -1)], plus: 1 },
        }
    }
}
impl<T: Into<Sum>> AddAssign<T> for Sum {
    fn add_assign(&mut self, other: T) {
        let other = other.into();
        self.plus += other.plus;
        for (var, by) in other.terms {
            match self.terms.binary_search_by_key(&var, |term| term.0) {
                Ok(place) => {
                    self.terms[place].1 += by;
                    if self.terms[place].1 == 0 {
                        self.terms.remove(place);
                    }
                }
                Err(place) => self.terms.insert(place, (var, by)),
            }
        }
    }
}
impl<T: Into<Sum>> Add<T> for Sum {
    type Output = Sum;
    fn add(mut self, other: T) -> Sum {
        self += other;
        self
    }
}
impl<T: Into<Sum>> Sub<T> for Sum {
    type Output = Sum;
    fn sub(self, other: T) -> Sum {
        self + -other.into()
    }
}
impl Neg for Sum {
    type Output = Sum;
    fn neg(self) -> Sum {
        self * -1
    }
}
impl Mul<i64> for Sum {
    type Output = Sum;
    fn mul(mut self, by: i64) -> Sum {
        self.plus *= by;
        self.terms.iter_mut().for_each(|term| term.1 *= by);
        self.terms.retain(|term| term.1 != 0);
        self
    }
}
impl Sum {
    /// A number, or one variable.
    pub fn terms_are_few(&self) -> bool {
        self.terms.len() < 2
    }
}
pub fn sum<T: Into<Sum>>(parts: impl IntoIterator<Item = T>) -> Sum {
    let mut all = Sum::default();
    for part in parts {
        all += part;
    }
    all
}

pub struct Model {
    ranges: Vec<(i64, i64)>,
    constraints: Vec<Vec<u8>>,
    /// Those made before, so that the same question gets the same variable.
    ors: HashMap<Vec<Lit>, Lit>,
    products: HashMap<(Lit, Sum), Sum>,
}
impl Default for Model {
    fn default() -> Model {
        Model { ranges: vec![(1, 1)], constraints: Vec::new(), ors: HashMap::new(), products: HashMap::new() }
    }
}

impl Model {
    pub fn size(&self) -> (usize, usize) {
        (self.ranges.len(), self.constraints.len())
    }
    pub fn lit(&mut self) -> Lit {
        self.ranges.push((0, 1));
        Lit(self.ranges.len() as i32 - 1)
    }
    pub fn int(&mut self, low: i64, high: i64) -> Sum {
        assert!(low <= high, "no numbers from {low} to {high}");
        if low == high {
            return low.into();
        }
        self.ranges.push((low, high));
        Sum { terms: vec![(self.ranges.len() as i32 - 1, 1)], plus: 0 }
    }
    /// The least and the most that a sum can be.
    pub fn range(&self, of: &Sum) -> (i64, i64) {
        of.terms.iter().fold((of.plus, of.plus), |(low, high), &(var, by)| {
            let (a, b) = self.ranges[var as usize];
            (low + (a * by).min(b * by), high + (a * by).max(b * by))
        })
    }

    fn constraint(&mut self, kind: u64, inner: Message, only_if: &[Lit]) {
        let mut whole = Message::default();
        whole.list(2, only_if.iter().map(|lit| lit.0.into()));
        whole.bytes(kind, &inner.0);
        self.constraints.push(whole.0);
    }
    fn lits(&mut self, kind: u64, lits: &[Lit]) {
        let mut inner = Message::default();
        inner.list(1, lits.iter().map(|lit| lit.0.into()));
        self.constraint(kind, inner, &[]);
    }

    /// At least one of these.
    pub fn any(&mut self, lits: impl IntoIterator<Item = Lit>) {
        let mut open = Vec::new();
        for lit in lits {
            if lit == TRUE || open.contains(&!lit) {
                return;
            }
            if lit != FALSE && !open.contains(&lit) {
                open.push(lit);
            }
        }
        self.lits(3, &open);
    }
    /// All of the first together mean at least one of the others.
    pub fn implies(&mut self, all: &[Lit], any: impl IntoIterator<Item = Lit>) {
        if !all.contains(&FALSE) {
            self.any(all.iter().map(|&lit| !lit).chain(any));
        }
    }
    pub fn fix(&mut self, lit: Lit) {
        self.any([lit]);
    }
    pub fn at_most_one(&mut self, lits: impl IntoIterator<Item = Lit>) {
        self.one(26, lits);
    }
    pub fn exactly_one(&mut self, lits: impl IntoIterator<Item = Lit>) {
        self.one(29, lits);
    }
    fn one(&mut self, kind: u64, lits: impl IntoIterator<Item = Lit>) {
        let mut open: Vec<Lit> = lits.into_iter().filter(|&lit| lit != FALSE).collect();
        if let Some(place) = open.iter().position(|&lit| lit == TRUE) {
            open.swap_remove(place);
            for lit in open {
                self.fix(!lit);
            }
        } else if kind == 29 || open.len() > 1 {
            self.lits(kind, &open);
        }
    }

    pub fn or(&mut self, lits: impl IntoIterator<Item = Lit>) -> Lit {
        let mut open: Vec<Lit> = lits.into_iter().filter(|&lit| lit != FALSE).collect();
        open.sort();
        open.dedup();
        if open.iter().any(|lit| *lit == TRUE || open.binary_search(&!*lit).is_ok()) {
            return TRUE;
        }
        if open.len() < 2 {
            return open.first().copied().unwrap_or(FALSE);
        }
        if let Some(&made) = self.ors.get(&open) {
            return made;
        }
        let made = self.lit();
        for &lit in &open {
            self.any([!lit, made]);
        }
        self.any(open.iter().copied().chain([!made]));
        self.ors.insert(open, made);
        made
    }
    pub fn and(&mut self, lits: impl IntoIterator<Item = Lit>) -> Lit {
        !self.or(lits.into_iter().map(|lit| !lit))
    }

    /// The sum is from `low` to `high`, if all of the conditions hold.
    pub fn within(&mut self, sum: &Sum, low: i64, high: i64, only_if: &[Lit]) {
        if only_if.contains(&FALSE) {
            return;
        }
        let only_if: Vec<Lit> = only_if.iter().copied().filter(|&lit| lit != TRUE).collect();
        let (least, most) = self.range(sum);
        if low <= least && most <= high {
            return;
        }
        if high < least || most < low {
            return self.any(only_if.into_iter().map(|lit| !lit));
        }
        let mut inner = Message::default();
        inner.list(1, sum.terms.iter().map(|term| term.0.into()));
        inner.list(2, sum.terms.iter().map(|term| term.1));
        inner.list(3, [low.max(least) - sum.plus, high.min(most) - sum.plus]);
        self.constraint(12, inner, &only_if);
    }
    pub fn equal(&mut self, a: impl Into<Sum>, b: impl Into<Sum>, only_if: &[Lit]) {
        self.within(&(a.into() - b), 0, 0, only_if);
    }
    pub fn at_least(&mut self, sum: &Sum, low: i64, only_if: &[Lit]) {
        self.within(sum, low, i64::MAX, only_if);
    }
    pub fn at_most(&mut self, sum: &Sum, high: i64, only_if: &[Lit]) {
        self.within(sum, i64::MIN, high, only_if);
    }
    /// Whether the sum is at least this.
    pub fn is_at_least(&mut self, sum: &Sum, low: i64) -> Lit {
        let (least, most) = self.range(sum);
        if low <= least {
            return TRUE;
        }
        if most < low {
            return FALSE;
        }
        let is = self.lit();
        self.at_least(sum, low, &[is]);
        self.at_most(sum, low - 1, &[!is]);
        is
    }
    /// The sum if the condition holds, or else 0.
    pub fn when(&mut self, lit: Lit, sum: &Sum) -> Sum {
        if lit == FALSE {
            return 0.into();
        }
        if lit == TRUE {
            return sum.clone();
        }
        if let Some(by) = sum.constant() {
            return Sum::from(lit) * by;
        }
        if let Some(made) = self.products.get(&(lit, sum.clone())) {
            return made.clone();
        }
        let (least, most) = self.range(sum);
        let made = self.int(least.min(0), most.max(0));
        self.equal(made.clone(), sum.clone(), &[lit]);
        self.equal(made.clone(), 0, &[!lit]);
        self.products.insert((lit, sum.clone()), made.clone());
        made
    }
    /// One variable for a longer sum.
    pub fn named(&mut self, sum: Sum) -> Sum {
        if sum.terms.len() < 2 {
            return sum;
        }
        let (least, most) = self.range(&sum);
        let made = self.int(least, most);
        self.equal(made.clone(), sum, &[]);
        made
    }
    pub fn max(&mut self, sums: &[Sum]) -> Sum {
        let ranges: Vec<_> = sums.iter().map(|sum| self.range(sum)).collect();
        let least = ranges.iter().map(|range| range.0).max().expect("something to compare");
        let most = ranges.iter().map(|range| range.1).max().expect("something to compare");
        if least == most {
            return least.into();
        }
        let made = self.int(least, most);
        let linear = |sum: &Sum| {
            let mut one = Message::default();
            one.list(1, sum.terms.iter().map(|term| term.0.into()));
            one.list(2, sum.terms.iter().map(|term| term.1));
            one.number(3, sum.plus);
            one
        };
        let mut inner = Message::default();
        inner.bytes(1, &linear(&made).0);
        for sum in sums {
            inner.bytes(2, &linear(sum).0);
        }
        self.constraint(27, inner, &[]);
        made
    }
    pub fn min(&mut self, sums: &[Sum]) -> Sum {
        let opposite: Vec<Sum> = sums.iter().map(|sum| -sum.clone()).collect();
        -self.max(&opposite)
    }

    /// As a CpModelProto.
    pub fn bytes(&self) -> Vec<u8> {
        let mut whole = Message::default();
        for &(low, high) in &self.ranges {
            let mut one = Message::default();
            one.list(2, [low, high]);
            whole.bytes(2, &one.0);
        }
        for constraint in &self.constraints {
            whole.bytes(3, constraint);
        }
        whole.0
    }
}
