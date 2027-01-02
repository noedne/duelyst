//! Remembers what CP-SAT answered, for comparisons and tests: most changes to a rule leave most models as they were. It is only used if
//! ANSWERS names a folder for it, which several programs can use at once.
//!
//! What is kept depends on nothing but the model: every solution, or that there is one or none, but never that time ran out. So a model that
//! differs in anything is solved. The engine's side and all that is made of an answer are never remembered. One in `CHECKED` is solved all
//! the same, and has to come out as before. How long a model takes can only be seen without this.

use crate::cpsat::{Answer, Settings, Status, library_path, solve, varint, write_varint};
use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const CHECKED: u64 = 50;
/// The oldest files go first once there is more than this.
const MOST_BYTES: u64 = 1_000_000_000;
/// Of the files here. It goes up when what is in them changes.
const ENDING: &str = "answers1";

type Key = [u8; 16];

struct Store {
    known: HashMap<Key, Box<[u8]>>,
    /// What this program adds.
    file: File,
}

/// The same as `solve()`, which it asks unless the answer is known.
pub fn solve_or_remember(model: &[u8], settings: Settings) -> Result<Answer, String> {
    static STORE: OnceLock<Option<Mutex<Store>>> = OnceLock::new();
    static FOUND: AtomicU64 = AtomicU64::new(0);
    let open = || {
        let folder = PathBuf::from(std::env::var_os("ANSWERS").filter(|folder| !folder.is_empty())?);
        Some(Mutex::new(Store::open(&folder).unwrap_or_else(|why| panic!("ANSWERS, {}: {why}", folder.display()))))
    };
    let Some(store) = STORE.get_or_init(open) else { return solve(model, settings) };
    let key = key_of(model, settings.all);
    let known = store.lock().expect("no crash while it was open").known.get(&key).cloned();
    let Some(known) = known else {
        let answer = solve(model, settings)?;
        if let Some(written) = write(&answer) {
            store.lock().expect("no crash while it was open").add(key, written)?;
        }
        return Ok(answer);
    };
    let answer = read(&known).ok_or("an answer in ANSWERS that can't be read: empty that folder")?;
    if FOUND.fetch_add(1, Ordering::Relaxed).is_multiple_of(CHECKED) {
        let again = solve(model, settings)?;
        if again.status != Status::Unknown && !is_same(&answer, &again, settings.all) {
            return Err("an answer in ANSWERS is wrong: empty that folder".into());
        }
    }
    Ok(answer)
}

impl Store {
    fn open(folder: &Path) -> std::io::Result<Store> {
        fs::create_dir_all(folder)?;
        let mut files = Vec::new();
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ending| ending == ENDING) {
                // Another program can have removed it.
                let Ok(about) = fs::metadata(&path) else { continue };
                files.push((about.modified()?, about.len(), path));
            }
        }
        files.sort();
        let mut size: u64 = files.iter().map(|(_, size, _)| size).sum();
        let mut known = HashMap::new();
        for (_, length, path) in files {
            if size > MOST_BYTES {
                size -= length;
                let _ = fs::remove_file(path);
            } else if let Ok(bytes) = fs::read(path) {
                read_file(&bytes, &mut known);
            }
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos());
        let file = File::options().append(true).create_new(true).open(folder.join(format!("{now}-{}.{ENDING}", std::process::id())))?;
        Ok(Store { known, file })
    }
    fn add(&mut self, key: Key, answer: Vec<u8>) -> Result<(), String> {
        if !self.known.contains_key(&key) {
            self.file.write_all(&record(&key, &answer)).map_err(|why| format!("ANSWERS: {why}"))?;
            self.known.insert(key, answer.into());
        }
        Ok(())
    }
}

/// The key, the length, a sum of both with the answer, and the answer.
fn record(key: &Key, answer: &[u8]) -> Vec<u8> {
    let length = (answer.len() as u64).to_le_bytes();
    [&key[..], &length, &sum_of(key, answer).to_le_bytes(), answer].concat()
}
fn sum_of(key: &Key, answer: &[u8]) -> u64 {
    let mut sum = DefaultHasher::new();
    (key, answer).hash(&mut sum);
    sum.finish()
}
/// As far as it is whole: a program can have been stopped while it wrote, or still be writing.
fn read_file(mut bytes: &[u8], known: &mut HashMap<Key, Box<[u8]>>) {
    while let Some((head, rest)) = bytes.split_first_chunk::<32>() {
        let key: Key = head[..16].try_into().expect("16 bytes");
        let number = |from: usize| u64::from_le_bytes(head[from..from + 8].try_into().expect("8 bytes"));
        let Some((answer, rest)) = usize::try_from(number(16)).ok().and_then(|length| rest.split_at_checked(length)) else { return };
        if number(24) != sum_of(&key, answer) {
            return;
        }
        known.insert(key, answer.into());
        bytes = rest;
    }
}

/// Of the model, whether every solution is wanted, and of the OR-Tools that answers.
fn key_of(model: &[u8], all: bool) -> Key {
    static LIBRARY: OnceLock<(Option<PathBuf>, u64, Option<SystemTime>)> = OnceLock::new();
    let library = LIBRARY.get_or_init(|| {
        let path = library_path();
        let about = fs::metadata(&path).ok();
        (fs::canonicalize(path).ok(), about.as_ref().map_or(0, |about| about.len()), about.and_then(|about| about.modified().ok()))
    });
    let half = |which: u8| {
        let mut hash = DefaultHasher::new();
        (which, library, all, model).hash(&mut hash);
        hash.finish().to_le_bytes()
    };
    [half(0), half(1)].concat().try_into().expect("16 bytes")
}

/// The first solution, and of each other one only what differs from the one before. Nothing if the answer isn't complete.
fn write(answer: &Answer) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    match answer.status {
        Status::Impossible => return Some(bytes),
        Status::Solved => {}
        Status::Unknown | Status::Invalid => return None,
    }
    let first = answer.solutions.first()?;
    write_varint(&mut bytes, answer.solutions.len() as u64);
    write_varint(&mut bytes, first.len() as u64);
    first.iter().for_each(|&value| write_varint(&mut bytes, value as u64));
    for pair in answer.solutions.windows(2) {
        let differs: Vec<usize> = (0..first.len()).filter(|&at| pair[0][at] != pair[1][at]).collect();
        write_varint(&mut bytes, differs.len() as u64);
        let mut last = 0;
        for at in differs {
            write_varint(&mut bytes, (at - last) as u64);
            write_varint(&mut bytes, pair[1][at] as u64);
            last = at;
        }
    }
    Some(bytes)
}
fn read(bytes: &[u8]) -> Option<Answer> {
    if bytes.is_empty() {
        return Some(Answer { status: Status::Impossible, solutions: Vec::new() });
    }
    let mut at = 0;
    let mut next = || varint(bytes, &mut at);
    let (count, length) = (next(), next());
    let mut now: Vec<i64> = (0..length).map(|_| next() as i64).collect();
    let mut solutions = vec![now.clone()];
    for _ in 1..count {
        let mut place = 0;
        for _ in 0..next() {
            place += next() as usize;
            *now.get_mut(place)? = next() as i64;
        }
        solutions.push(now.clone());
    }
    (at == bytes.len()).then_some(Answer { status: Status::Solved, solutions })
}
/// In any order, and if only one solution was wanted it can be another.
fn is_same(a: &Answer, b: &Answer, all: bool) -> bool {
    let sorted = |answer: &Answer| {
        let mut all = answer.solutions.clone();
        all.sort_unstable();
        all
    };
    a.status == b.status && (!all || sorted(a) == sorted(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solved(solutions: &[&[i64]]) -> Answer {
        Answer { status: Status::Solved, solutions: solutions.iter().map(|one| one.to_vec()).collect() }
    }
    #[test]
    fn an_answer_is_read_as_it_was_written() {
        let all = [
            solved(&[&[]]),
            solved(&[&[0, 1, -5, i64::MAX]]),
            solved(&[&[0, 1, 300], &[0, 1, 300], &[1, 1, -300], &[1, 0, i64::MIN]]),
            Answer { status: Status::Impossible, solutions: Vec::new() },
        ];
        for answer in all {
            let again = read(&write(&answer).unwrap()).unwrap();
            assert!(again.status == answer.status && again.solutions == answer.solutions);
        }
        assert!(write(&Answer { status: Status::Unknown, solutions: Vec::new() }).is_none());
    }
    #[test]
    fn only_whole_records_are_read() {
        let (a, b) = ([1; 16], [2; 16]);
        let file = [record(&a, b"one"), record(&b, b"two")].concat();
        let count = |bytes: &[u8]| {
            let mut known = HashMap::new();
            read_file(bytes, &mut known);
            known.len()
        };
        assert_eq!(count(&file), 2);
        assert_eq!(count(&file[..file.len() - 1]), 1);
        let mut changed = file;
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(count(&changed), 1);
    }
    #[test]
    fn a_wrong_answer_is_noticed() {
        let (one, other) = (solved(&[&[0, 1], &[1, 1]]), solved(&[&[1, 1], &[0, 1]]));
        let less = solved(&[&[1, 1]]);
        assert!(is_same(&one, &other, true) && !is_same(&one, &less, true) && is_same(&one, &less, false));
        assert!(!is_same(&one, &Answer { status: Status::Impossible, solutions: Vec::new() }, false));
    }
    #[test]
    fn a_different_model_has_another_key() {
        assert_eq!(key_of(b"model", true), key_of(b"model", true));
        assert_ne!(key_of(b"model", true), key_of(b"modem", true));
        assert_ne!(key_of(b"model", true), key_of(b"model", false));
    }
}
