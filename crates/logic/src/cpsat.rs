//! Runs CP-SAT, the solver in Google's OR-Tools, through its C interface. The library is loaded when it is first needed,
//! so nothing else in the workspace depends on it. A model goes in, and an answer comes out, in OR-Tools' own format.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    /// Ran out of time.
    Unknown,
    Invalid,
    Solved,
    Impossible,
}
pub struct Answer {
    pub status: Status,
    /// The value of each variable. One solution, or each of them if all were asked for.
    pub solutions: Vec<Vec<i64>>,
}
#[derive(Clone, Copy)]
pub struct Settings {
    pub seconds: f64,
    pub threads: u64,
    pub seed: u64,
    pub log: bool,
    /// Every solution rather than one.
    pub all: bool,
    pub preparation: Preparation,
}

/// Lets a search be stopped from another thread.
type Env = *mut c_void;
#[derive(Clone, Copy)]
struct Library {
    new_env: unsafe extern "C" fn() -> Env,
    destroy_env: unsafe extern "C" fn(Env),
    stop: unsafe extern "C" fn(Env),
    solve: unsafe extern "C" fn(Env, *const c_void, c_int, *const c_void, c_int, *mut *mut c_void, *mut c_int),
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
    fn free(memory: *mut c_void);
}

pub(crate) fn library_path() -> String {
    let here = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/ortools/ortools/.libs/libortools_core.so.10");
    std::env::var("ORTOOLS").unwrap_or_else(|_| here.to_string())
}
fn library() -> Result<Library, String> {
    static LOADED: OnceLock<Result<Library, String>> = OnceLock::new();
    let load = || {
        let path = library_path();
        let name = CString::new(path.as_str()).map_err(|why| why.to_string())?;
        const NOW: c_int = 2;
        // SAFETY: all names end in a zero, and the functions have these types in OR-Tools' cp_solver_c.h.
        unsafe {
            let library = dlopen(name.as_ptr(), NOW);
            let find = |name: &CStr| {
                let found = if library.is_null() { library } else { dlsym(library, name.as_ptr()) };
                if found.is_null() {
                    let why = CStr::from_ptr(dlerror()).to_string_lossy().into_owned();
                    return Err(format!("OR-Tools can't be loaded: {why}. Set ORTOOLS to its library, see main.rs"));
                }
                Ok(found)
            };
            Ok(Library {
                new_env: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> Env>(find(c"SolveCpNewEnv")?),
                destroy_env: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Env)>(find(c"SolveCpDestroyEnv")?),
                stop: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Env)>(find(c"SolveCpStopSearch")?),
                solve: std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(Env, *const c_void, c_int, *const c_void, c_int, *mut *mut c_void, *mut c_int),
                >(find(c"SolveCpInterruptible")?),
            })
        }
    };
    LOADED.get_or_init(load).clone()
}

/// One search that others can stop. Stopping it before it starts counts too. It can't be used for a second one.
struct Search {
    library: Library,
    env: Env,
}
// SAFETY: OR-Tools lets a search be stopped from any thread.
unsafe impl Sync for Search {}
impl Search {
    fn new() -> Result<Search, String> {
        let library = library()?;
        // SAFETY: it takes nothing.
        Ok(Search { library, env: unsafe { (library.new_env)() } })
    }
    fn stop(&self) {
        // SAFETY: `env` is there until this is dropped.
        unsafe { (self.library.stop)(self.env) }
    }
}
impl Drop for Search {
    fn drop(&mut self) {
        // SAFETY: nothing uses it any more, as that would borrow this.
        unsafe { (self.library.destroy_env)(self.env) }
    }
}

/// How much CP-SAT prepares the model before it searches. It does that on one thread, and for most puzzles it takes longer than
/// the search. The lighter ones also do without the linear relaxation, which seldom helps here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preparation {
    Usual,
    /// Two rounds.
    Lighter,
    /// One round, without probing or symmetry.
    Lightest,
}
impl Preparation {
    /// Fields of SatParameters: linearization_level, max_presolve_iterations, cp_model_probing_level and symmetry_level.
    fn parameters(self) -> &'static [(u64, i64)] {
        match self {
            Preparation::Usual => &[],
            Preparation::Lighter => &[(90, 0), (138, 2)],
            Preparation::Lightest => &[(90, 0), (138, 1), (110, 0), (183, 0)],
        }
    }
}

/// As many threads as this, or fewer if a model of this many constraints would take more than two thirds of the free memory.
/// Each thread has its own copy of the model. The numbers fit what `race_with_shorter` took after a few minutes for models of
/// 60,000 to 930,000 constraints, with 10 to 20 threads.
pub fn threads_that_fit(threads: u64, constraints: usize, free: Option<u64>) -> u64 {
    const FOR_ALL: u64 = 3_700;
    const FOR_EACH: u64 = 540;
    const FOR_A_THREAD: u64 = 50_000_000;
    let Some(free) = free else { return threads };
    let constraints = constraints as u64;
    let left = (free / 3 * 2).saturating_sub(constraints * FOR_ALL);
    (left / (constraints * FOR_EACH + FOR_A_THREAD)).max(4).min(threads)
}
/// How many bytes are free, where the system says so.
pub fn free_memory() -> Option<u64> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|line| line.strip_prefix("MemAvailable:"))?;
    Some(line.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()? * 1024)
}

/// Searches with every preparation side by side, and stops at the first answer. The usual one gets the threads that are left.
/// With one thread there is only the lightest, and with two there are only the lighter ones.
pub fn race(model: &[u8], settings: Settings) -> Result<Answer, String> {
    race_with_shorter(model, &[], settings).map(|(_, answer)| answer)
}
/// Many searches at once slow each other down while they prepare, and most puzzles are solved by then.
const WAIT: Duration = Duration::from_secs(10);
/// The same, but half of the threads that are left go to searches of models for shorter lines, on one thread each. That there is
/// no short win proves nothing, so then such a search goes on to the next of them. They start after `WAIT`, or half of the time
/// if that is less. Says which of them the answer is for, if any.
pub fn race_with_shorter(model: &[u8], shorter: &[Vec<u8>], settings: Settings) -> Result<(Option<usize>, Answer), String> {
    let half = Duration::from_secs_f64(settings.seconds.max(0.0) / 2.0);
    race_after(WAIT.min(half), model, shorter, settings)
}
fn race_after(wait: Duration, model: &[u8], shorter: &[Vec<u8>], settings: Settings) -> Result<(Option<usize>, Answer), String> {
    struct Way {
        preparation: Preparation,
        threads: u64,
        /// Its number, if it is for the shorter ones.
        short: Option<u64>,
    }
    let long = |preparation, threads| Way { preparation, threads, short: None };
    let rest = settings.threads.saturating_sub(2);
    let mut ways = vec![long(Preparation::Lightest, 1)];
    if settings.threads > 1 {
        ways.push(long(Preparation::Lighter, 1));
    }
    let shorts = if shorter.is_empty() { 0 } else { rest / 2 };
    for n in 0..shorts {
        let preparation = if n % 2 == 0 { Preparation::Lightest } else { Preparation::Lighter };
        ways.push(Way { preparation, threads: 1, short: Some(n) });
    }
    if rest > shorts {
        ways.push(long(Preparation::Usual, rest - shorts));
    }
    let last = ways.len() - 1;
    let count = |way: &Way| if way.short.is_some() { shorter.len() } else { 1 };
    let searches: Vec<Vec<Search>> = ways.iter().map(|way| (0..count(way)).map(|_| Search::new()).collect()).collect::<Result<_, _>>()?;
    let first: Mutex<Option<(Option<usize>, Answer)>> = Mutex::new(None);
    let answered = AtomicBool::new(false);
    let began = Instant::now();
    std::thread::scope(|scope| {
        let tries: Vec<_> = ways
            .iter()
            .zip(&searches)
            .enumerate()
            .map(|(place, (way, search))| {
                let (searches, first, answered) = (&searches, &first, &answered);
                scope.spawn(move || -> Result<(), String> {
                    // One log is enough.
                    let settings = Settings { threads: way.threads, log: settings.log && place == last, preparation: way.preparation, ..settings };
                    let tell = |which: Option<usize>, answer: Answer| {
                        let mut first = first.lock().expect("no search that crashed");
                        if first.as_ref().is_none_or(|(_, first)| first.status == Status::Unknown) {
                            if answer.status != Status::Unknown {
                                answered.store(true, Ordering::Relaxed);
                                searches.iter().flatten().for_each(Search::stop);
                            }
                            *first = Some((which, answer));
                        }
                    };
                    let Some(n) = way.short else {
                        tell(None, run(model, settings, &search[0])?);
                        return Ok(());
                    };
                    while began.elapsed() < wait && !answered.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    for (which, (model, search)) in shorter.iter().zip(search).enumerate() {
                        let seconds = settings.seconds - began.elapsed().as_secs_f64();
                        if answered.load(Ordering::Relaxed) || seconds <= 0.0 {
                            break;
                        }
                        let answer = run(model, Settings { seconds, seed: settings.seed + n + 1, ..settings }, search)?;
                        match answer.status {
                            Status::Impossible => {}
                            Status::Unknown => break,
                            Status::Solved | Status::Invalid => {
                                tell(Some(which), answer);
                                break;
                            }
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        tries.into_iter().try_for_each(|one| one.join().expect("a search that doesn't crash"))
    })?;
    Ok(first.into_inner().expect("no search that crashed").expect("an answer"))
}

/// Takes a CpModelProto.
pub fn solve(model: &[u8], settings: Settings) -> Result<Answer, String> {
    run(model, settings, &Search::new()?)
}
fn run(model: &[u8], settings: Settings, search: &Search) -> Result<Answer, String> {
    let mut parameters = Message::default();
    parameters.double(36, settings.seconds);
    parameters.number(206, settings.threads as i64);
    parameters.number(31, settings.seed as i64);
    parameters.number(41, settings.log.into());
    for &(field, value) in settings.preparation.parameters() {
        parameters.number(field, value);
    }
    if settings.all {
        parameters.number(87, 1);
        parameters.number(194, 1);
        parameters.number(193, i32::MAX.into());
    }
    let size = |bytes: &[u8]| c_int::try_from(bytes.len()).map_err(|_| "the model is too large".to_string());
    let (model_size, parameters_size) = (size(model)?, size(&parameters.0)?);
    let (mut answer, mut length) = (std::ptr::null_mut(), 0);
    // SAFETY: the sizes are those of the slices. The answer is `length` bytes from malloc, which are ours to free.
    let bytes = unsafe {
        (search.library.solve)(
            search.env,
            model.as_ptr().cast(),
            model_size,
            parameters.0.as_ptr().cast(),
            parameters_size,
            &mut answer,
            &mut length,
        );
        let bytes = std::slice::from_raw_parts(answer.cast::<u8>(), length as usize).to_vec();
        free(answer);
        bytes
    };
    Ok(read_answer(&bytes, settings.all))
}

/// A CpSolverResponse.
fn read_answer(bytes: &[u8], all: bool) -> Answer {
    let (mut status, mut one, mut each) = (0, Vec::new(), Vec::new());
    fields(bytes, |field, number, part| match field {
        1 => status = number,
        2 if part.is_empty() => one.push(number as i64),
        2 => one.extend(numbers(part)),
        27 => {
            let mut values = Vec::new();
            fields(part, |field, _, part| {
                if field == 1 {
                    values.extend(numbers(part))
                }
            });
            each.push(values);
        }
        _ => {}
    });
    let status = match status {
        1 => Status::Invalid,
        2 if all => Status::Unknown, // there was no time to find them all
        2 | 4 => Status::Solved,
        3 => Status::Impossible,
        _ => Status::Unknown,
    };
    let solutions = if status != Status::Solved {
        Vec::new()
    } else if all {
        each
    } else {
        vec![one]
    };
    Answer { status, solutions }
}

// ---- Protocol buffers ----

/// A message in the format of protocol buffers.
#[derive(Default)]
pub struct Message(pub Vec<u8>);
impl Message {
    fn varint(&mut self, n: u64) {
        write_varint(&mut self.0, n);
    }
    pub fn number(&mut self, field: u64, n: i64) {
        self.varint(field << 3);
        self.varint(n as u64);
    }
    fn double(&mut self, field: u64, n: f64) {
        self.varint(field << 3 | 1);
        self.0.extend(n.to_le_bytes());
    }
    pub fn bytes(&mut self, field: u64, bytes: &[u8]) {
        self.varint(field << 3 | 2);
        self.varint(bytes.len() as u64);
        self.0.extend(bytes);
    }
    pub fn list(&mut self, field: u64, numbers: impl IntoIterator<Item = i64>) {
        let mut inner = Message::default();
        for n in numbers {
            inner.varint(n as u64);
        }
        if !inner.0.is_empty() {
            self.bytes(field, &inner.0);
        }
    }
}

pub(crate) fn write_varint(bytes: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        bytes.push(n as u8 | 128);
        n >>= 7;
    }
    bytes.push(n as u8);
}
pub(crate) fn varint(bytes: &[u8], at: &mut usize) -> u64 {
    let (mut n, mut shift) = (0, 0);
    loop {
        let byte = bytes[*at];
        *at += 1;
        n |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return n;
        }
        shift += 7;
    }
}
fn numbers(bytes: &[u8]) -> Vec<i64> {
    let (mut at, mut all) = (0, Vec::new());
    while at < bytes.len() {
        all.push(varint(bytes, &mut at) as i64);
    }
    all
}
/// Calls with each field's number, and its value: a number, or a part with something in it.
fn fields(bytes: &[u8], mut each: impl FnMut(u64, u64, &[u8])) {
    let mut at = 0;
    while at < bytes.len() {
        let tag = varint(bytes, &mut at);
        match tag & 7 {
            0 => each(tag >> 3, varint(bytes, &mut at), &[]),
            2 => {
                let length = varint(bytes, &mut at) as usize;
                each(tag >> 3, 0, &bytes[at..at + length]);
                at += length;
            }
            1 => at += 8,
            5 => at += 4,
            other => panic!("not a protocol buffer: a field of kind {other}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Model, Sum};

    fn settings(threads: u64) -> Settings {
        Settings { seconds: 30.0, threads, seed: 1, log: false, all: false, preparation: Preparation::Usual }
    }
    /// So many pigeons in fewer holes, which takes a long search.
    fn pigeons(pigeons: usize, holes: usize) -> Vec<u8> {
        let mut m = Model::default();
        let at: Vec<Vec<_>> = (0..pigeons).map(|_| (0..holes).map(|_| m.lit()).collect()).collect();
        at.iter().for_each(|one| m.any(one.iter().copied()));
        for hole in 0..holes {
            for one in 0..pigeons {
                (0..one).for_each(|other| m.any([!at[one][hole], !at[other][hole]]));
            }
        }
        m.bytes()
    }
    fn is_missing() -> bool {
        let why = library().err();
        assert!(why.is_none() || std::env::var_os("ORTOOLS").is_none(), "{why:?}"); // where it should be, nothing is skipped
        why.is_some()
    }

    #[test]
    fn large_models_get_fewer_threads() {
        const GB: u64 = 1_000_000_000;
        // Twenty took more than 13 GB, and ten took 8.5.
        assert!((8..13).contains(&threads_that_fit(20, 932_000, Some(15 * GB))));
        assert_eq!(threads_that_fit(20, 932_000, Some(64 * GB)), 20);
        assert_eq!(threads_that_fit(20, 232_000, Some(15 * GB)), 20);
        assert_eq!(threads_that_fit(20, 932_000, Some(GB)), 4);
        assert_eq!(threads_that_fit(2, 932_000, Some(GB)), 2);
        assert_eq!(threads_that_fit(20, 932_000, None), 20);
    }
    #[test]
    fn a_race_has_the_same_answers() {
        if is_missing() {
            return;
        }
        for threads in [1, 2, 4] {
            assert_eq!(race(&pigeons(4, 4), settings(threads)).unwrap().status, Status::Solved);
            assert_eq!(race(&pigeons(5, 4), settings(threads)).unwrap().status, Status::Impossible);
        }
    }
    #[test]
    fn a_shorter_model_can_win_but_proves_nothing() {
        if is_missing() {
            return;
        }
        // Sums of large numbers that have to come out exactly take very long.
        let mut m = Model::default();
        let lits: Vec<_> = (0..40).map(|_| m.lit()).collect();
        let mut random = crate::random::Random::new(1);
        for _ in 0..4 {
            let by: Vec<i64> = lits.iter().map(|_| random.below(1000) as i64).collect();
            let sum = lits.iter().zip(&by).fold(Sum::default(), |sum, (&lit, &by)| sum + Sum::from(lit) * by);
            let half = by.iter().sum::<i64>() / 2;
            m.within(&sum, half, half, &[]);
        }
        let race = |model: &[u8], shorter: &[Vec<u8>]| {
            let (which, answer) = race_after(Duration::ZERO, model, shorter, Settings { seconds: 10.0, ..settings(4) }).unwrap();
            (which, answer.status)
        };
        assert_eq!(race(&m.bytes(), &[pigeons(5, 4), pigeons(4, 4)]), (Some(1), Status::Solved));
        // They have to start in time for a short limit too.
        let (which, answer) = race_with_shorter(&m.bytes(), &[pigeons(4, 4)], Settings { seconds: 2.0, ..settings(4) }).unwrap();
        assert_eq!((which, answer.status), (Some(0), Status::Solved));
        assert_eq!(race(&pigeons(5, 4), &[pigeons(5, 4)]), (None, Status::Impossible));
    }
    #[test]
    fn a_search_stops_when_told() {
        if is_missing() {
            return;
        }
        let search = Search::new().unwrap();
        search.stop();
        let began = std::time::Instant::now();
        let answer = run(&pigeons(5, 4), settings(1), &search).unwrap();
        assert_eq!(answer.status, Status::Unknown, "after {:?}", began.elapsed());
    }
}
