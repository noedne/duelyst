//! Checks the way to the solver and back, and the parts that models are made of. Does nothing without OR-Tools.

use duelyst_logic::cpsat::{Preparation, Settings, Status, solve};
use duelyst_logic::model::*;

const ALL: Settings = Settings { seconds: 30.0, threads: 1, seed: 1, log: false, all: true, preparation: Preparation::Usual };

/// Every solution, as the values of these sums, in order.
fn solutions(model: &Model, sums: &[Sum]) -> Vec<Vec<i64>> {
    let answer = solve(&model.bytes(), ALL).unwrap();
    assert_ne!(answer.status, Status::Invalid);
    let mut all: Vec<Vec<i64>> = answer.solutions.iter().map(|one| sums.iter().map(|sum| sum.value(one)).collect()).collect();
    all.sort();
    let found = all.len();
    all.dedup();
    assert_eq!(all.len(), found, "the same twice, so something was left open");
    all
}
fn is_missing() -> bool {
    let why = solve(&Model::default().bytes(), ALL).err();
    assert!(why.is_none() || std::env::var_os("ORTOOLS").is_none(), "{why:?}"); // where it should be, nothing is skipped
    why.inspect(|why| eprintln!("skipped: {why}")).is_some()
}

#[test]
fn each_part_means_what_it_says() {
    if is_missing() {
        return;
    }
    let mut m = Model::default();
    let (a, b) = (m.lit(), m.lit());
    let n = m.int(-2, 3);
    let (or, and) = (m.or([a, b]), m.and([a, !b]));
    let product = m.when(a, &(n.clone() * 2 + 1));
    let big = m.is_at_least(&n, 2);
    let most = m.max(&[n.clone(), Sum::from(a) * 2]);
    let least = m.min(&[n.clone(), 1.into()]);
    let named = m.named(n.clone() + b + 5);
    m.implies(&[a, b], [big]);
    let sums = [a.into(), b.into(), n, or.into(), and.into(), product, big.into(), most, least, named];
    let mut wanted = Vec::new();
    for (a, b) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        for n in -2..=3 {
            if a * b == 0 || n >= 2 {
                wanted.push(vec![a, b, n, a | b, a * (1 - b), a * (2 * n + 1), (n >= 2).into(), n.max(2 * a), n.min(1), n + b + 5]);
            }
        }
    }
    assert_eq!(solutions(&m, &sums), wanted);
}

#[test]
fn what_is_certain_needs_no_variable() {
    let mut m = Model::default();
    let a = m.lit();
    let before = m.size();
    assert_eq!(m.or([a, FALSE]), a);
    assert_eq!(m.or([a, !a]), TRUE);
    assert_eq!(m.and([a, FALSE]), FALSE);
    assert_eq!(m.when(FALSE, &a.into()), 0.into());
    assert_eq!(m.is_at_least(&a.into(), 0), TRUE);
    m.any([a, TRUE]);
    m.within(&a.into(), 0, 1, &[]);
    assert_eq!(m.size(), before);
}

#[test]
fn it_can_be_impossible() {
    if is_missing() {
        return;
    }
    let mut m = Model::default();
    let (a, b) = (m.lit(), m.lit());
    m.exactly_one([a, b]);
    m.at_least(&(Sum::from(a) + b), 2, &[]);
    assert_eq!(solve(&m.bytes(), ALL).unwrap().status, Status::Impossible);
}
/// All solutions are wanted, but there is only time for some: then it isn't known, not solved.
#[test]
fn some_solutions_arent_all() {
    if is_missing() {
        return;
    }
    let mut m = Model::default();
    let lits: Vec<_> = (0..40).map(|_| m.lit()).collect();
    m.any(lits);
    assert_eq!(solve(&m.bytes(), Settings { seconds: 0.5, ..ALL }).unwrap().status, Status::Unknown);
}
