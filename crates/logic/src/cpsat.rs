//! Runs CP-SAT, the solver in Google's OR-Tools, through its C interface. The library is loaded when it is first needed,
//! so nothing else in the workspace depends on it. A model goes in, and an answer comes out, in OR-Tools' own format.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::OnceLock;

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
}

type Solve = unsafe extern "C" fn(*const c_void, c_int, *const c_void, c_int, *mut *mut c_void, *mut c_int);

unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
    fn free(memory: *mut c_void);
}

fn library() -> Result<Solve, String> {
    static LOADED: OnceLock<Result<Solve, String>> = OnceLock::new();
    let load = || {
        let here = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/ortools/ortools/.libs/libortools_core.so.10");
        let path = std::env::var("ORTOOLS").unwrap_or_else(|_| here.to_string());
        let name = CString::new(path.as_str()).map_err(|why| why.to_string())?;
        const NOW: c_int = 2;
        // SAFETY: both names end in a zero, and the function has this type in OR-Tools' cp_solver_c.h.
        unsafe {
            let library = dlopen(name.as_ptr(), NOW);
            let solve = if library.is_null() { library } else { dlsym(library, c"SolveCpModelWithParameters".as_ptr()) };
            if solve.is_null() {
                let why = CStr::from_ptr(dlerror()).to_string_lossy().into_owned();
                return Err(format!("OR-Tools can't be loaded: {why}. Set ORTOOLS to its library, see main.rs"));
            }
            Ok(std::mem::transmute::<*mut c_void, Solve>(solve))
        }
    };
    LOADED.get_or_init(load).clone()
}

/// Takes a CpModelProto.
pub fn solve(model: &[u8], settings: Settings) -> Result<Answer, String> {
    let solve = library()?;
    let mut parameters = Message::default();
    parameters.double(36, settings.seconds);
    parameters.number(206, settings.threads as i64);
    parameters.number(31, settings.seed as i64);
    parameters.number(41, settings.log.into());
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
        solve(model.as_ptr().cast(), model_size, parameters.0.as_ptr().cast(), parameters_size, &mut answer, &mut length);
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
    fn varint(&mut self, mut n: u64) {
        while n >= 128 {
            self.0.push(n as u8 | 128);
            n >>= 7;
        }
        self.0.push(n as u8);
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

fn varint(bytes: &[u8], at: &mut usize) -> u64 {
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
