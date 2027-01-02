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
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const CHECKED: u64 = 50;
/// The oldest files go first once there is more than this.
const MOST_BYTES: u64 = 1_000_000_000;
/// A program adds no more than this, so that one alone never fills the folder.
const MOST_ADDED: u64 = 200_000_000;
/// Of the files here. It goes up when what is in them changes.
const ENDING: &str = "answers1";

type Key = [u8; 16];

/// Where an answer is. Only this is kept in memory, as several programs can run side by side.
struct Place {
    file: Arc<File>,
    at: u64,
    length: usize,
}
struct Store {
    known: HashMap<Key, Place>,
    /// What this program adds, and how much that is. Nothing more once it is enough or can't be written.
    file: Arc<File>,
    added: u64,
    is_closed: bool,
}

/// The same as `solve()`, which it asks unless the answer is known. Anything wrong with the store stops the program: as an error, callers
/// could take it for a model that has no answer.
pub fn solve_or_remember(model: &[u8], settings: Settings) -> Result<Answer, String> {
    static STORE: OnceLock<Option<Mutex<Store>>> = OnceLock::new();
    static FOUND: AtomicU64 = AtomicU64::new(0);
    let open = || {
        let folder = PathBuf::from(std::env::var_os("ANSWERS").filter(|folder| !folder.is_empty())?);
        if library().is_none() {
            eprintln!("ANSWERS isn't used, as it can't be seen which OR-Tools ORTOOLS stands for. Give the whole path of its library");
            return None;
        }
        Some(Mutex::new(Store::open(&folder, MOST_BYTES).unwrap_or_else(|why| panic!("ANSWERS, {}: {why}", folder.display()))))
    };
    let Some(store) = STORE.get_or_init(open) else { return solve(model, settings) };
    let key = key_of(model, settings.all);
    let known = store.lock().expect("no crash while it was open").get(&key);
    let Some(known) = known else {
        let answer = solve(model, settings)?;
        if let Some(written) = write(&answer) {
            store.lock().expect("no crash while it was open").add(key, &written);
        }
        return Ok(answer);
    };
    let answer = read(&known).expect("an answer in ANSWERS that can be read: empty that folder");
    if FOUND.fetch_add(1, Ordering::Relaxed).is_multiple_of(CHECKED) {
        let again = solve(model, settings)?;
        assert!(again.status == Status::Unknown || is_same(&answer, &again, settings.all), "an answer in ANSWERS is wrong: empty that folder");
    }
    Ok(answer)
}

impl Store {
    fn open(folder: &Path, most: u64) -> std::io::Result<Store> {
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
        let (mut size, mut known) = (0, HashMap::new());
        // The newest first.
        for (_, length, path) in files.into_iter().rev() {
            size += length;
            if size > most {
                let _ = fs::remove_file(path);
            } else if let (Ok(bytes), Ok(file)) = (fs::read(&path), File::open(&path)) {
                let file = Arc::new(file);
                read_file(&bytes, |key, at, length| {
                    known.entry(key).or_insert_with(|| Place { file: file.clone(), at, length });
                });
            }
        }
        // Several can be opened at the same moment.
        static OPENED: AtomicU64 = AtomicU64::new(0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos());
        let name = format!("{now}-{}-{}.{ENDING}", std::process::id(), OPENED.fetch_add(1, Ordering::Relaxed));
        let file = File::options().read(true).append(true).create_new(true).open(folder.join(name))?;
        Ok(Store { known, file: file.into(), added: 0, is_closed: false })
    }
    fn get(&self, key: &Key) -> Option<Vec<u8>> {
        let place = self.known.get(key)?;
        let mut answer = vec![0; place.length];
        place.file.read_exact_at(&mut answer, place.at).ok()?;
        Some(answer)
    }
    /// It is no loss if this can't be written: the answer is there all the same. After a part of a record nothing else could be read.
    fn add(&mut self, key: Key, answer: &[u8]) {
        let record = record(&key, answer);
        if self.is_closed || self.known.contains_key(&key) {
            return;
        }
        if self.added + record.len() as u64 > MOST_ADDED {
            self.is_closed = true;
        } else if let Err(why) = (&*self.file).write_all(&record) {
            eprintln!("ANSWERS: nothing more is added, {why}");
            self.is_closed = true;
        } else {
            let at = self.added + HEAD as u64;
            self.known.insert(key, Place { file: self.file.clone(), at, length: answer.len() });
            self.added += record.len() as u64;
        }
    }
}

const HEAD: usize = 32;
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
/// Tells of each answer, as far as the file is whole: a program can have been stopped while it wrote, or still be writing.
fn read_file(bytes: &[u8], mut each: impl FnMut(Key, u64, usize)) {
    let mut at = 0;
    while let Some((head, rest)) = bytes[at..].split_first_chunk::<HEAD>() {
        let key: Key = head[..16].try_into().expect("16 bytes");
        let number = |from: usize| u64::from_le_bytes(head[from..from + 8].try_into().expect("8 bytes"));
        let Some(answer) = usize::try_from(number(16)).ok().and_then(|length| rest.get(..length)) else { return };
        if number(24) != sum_of(&key, answer) {
            return;
        }
        each(key, (at + HEAD) as u64, answer.len());
        at += HEAD + answer.len();
    }
}

/// The file of the OR-Tools that answers, with its size and its date. Nothing if that is only a name, which the system looks up.
fn library() -> Option<&'static (PathBuf, u64, SystemTime)> {
    static LIBRARY: OnceLock<Option<(PathBuf, u64, SystemTime)>> = OnceLock::new();
    let find = || {
        let path = Path::new(&library_path()).to_path_buf();
        // The system only takes what has a slash for a path.
        let about = fs::metadata(&path).ok().filter(|_| path.components().count() > 1)?;
        Some((fs::canonicalize(path).ok()?, about.len(), about.modified().ok()?))
    };
    LIBRARY.get_or_init(find).as_ref()
}
/// Of the model, whether every solution is wanted, and of the OR-Tools that answers.
fn key_of(model: &[u8], all: bool) -> Key {
    let library = library();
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
            let mut count = 0;
            read_file(bytes, |_, _, _| count += 1);
            count
        };
        assert_eq!(count(&file), 2);
        assert_eq!(count(&file[..file.len() - 1]), 1);
        let mut changed = file;
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(count(&changed), 1);
    }
    /// A folder of its own, which goes at the end.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("duelyst-answers-{name}-{}", std::process::id()));
            fs::create_dir(&folder).unwrap();
            Folder(folder)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn what_one_adds_the_next_finds() {
        let folder = Folder::new("adds");
        let mut first = Store::open(&folder.0, 1000).unwrap();
        first.add([1; 16], b"one");
        first.add([2; 16], b"");
        first.add([3; 16], b"three");
        for store in [&first, &Store::open(&folder.0, 1000).unwrap()] {
            let found = [1, 2, 3, 4].map(|n| store.get(&[n; 16]));
            assert_eq!(found, [Some(b"one".to_vec()), Some(Vec::new()), Some(b"three".to_vec()), None]);
        }
    }
    #[test]
    fn the_oldest_go_when_there_is_too_much() {
        let folder = Folder::new("oldest");
        for n in 1..=3 {
            Store::open(&folder.0, 1000).unwrap().add([n; 16], &[n; 68]); // 100 bytes each
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let store = Store::open(&folder.0, 250).unwrap();
        assert_eq!([1, 2, 3].map(|n| store.get(&[n; 16]).is_some()), [false, true, true]);
    }
    #[test]
    fn nothing_is_written_after_a_failure() {
        let folder = Folder::new("failure");
        let mut store = Store::open(&folder.0, 1000).unwrap();
        let path = fs::read_dir(&folder.0).unwrap().next().unwrap().unwrap().path();
        store.file = File::open(&path).unwrap().into(); // not for writing
        store.add([1; 16], b"one");
        assert!(store.is_closed && store.get(&[1; 16]).is_none());
        store.file = File::options().append(true).open(&path).unwrap().into();
        store.add([2; 16], b"two");
        assert_eq!(fs::metadata(path).unwrap().len(), 0);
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
