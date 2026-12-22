//! Helpers shared by the integration tests.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;

/// One line of a golden file: its kind and its named fields.
pub struct Record {
    pub kind: String,
    pub line: usize,
    fields: HashMap<String, String>,
    bare: Vec<String>,
}

impl Record {
    /// Returns the field `name`, which must be present.
    pub fn get(&self, name: &str) -> &str {
        self.fields
            .get(name)
            .unwrap_or_else(|| panic!("line {}: no field {name}", self.line))
    }

    /// Returns the field `name` if it is present.
    pub fn find(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(String::as_str)
    }

    /// Reports whether the record has the word `name` as a field with no
    /// value.
    pub fn has(&self, name: &str) -> bool {
        self.bare.iter().any(|b| b == name)
    }

    /// Returns the field `name` decoded from hexadecimal.
    pub fn bytes(&self, name: &str) -> Vec<u8> {
        unhex(self.get(name))
    }

    /// Returns a field of the form `value,flag` as its two parts.
    pub fn flagged(&self, name: &str) -> (&str, bool) {
        let (value, flag) = self
            .get(name)
            .rsplit_once(',')
            .unwrap_or_else(|| panic!("line {}: {name} has no flag", self.line));
        (value, flag == "true")
    }
}

/// Reads the golden file `name` from `tests/golden`.
pub fn golden(name: &str) -> Vec<Record> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut records = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let kind = parts.next().unwrap().to_string();
        let mut fields = HashMap::new();
        let mut bare = Vec::new();
        for part in parts {
            match part.split_once('=') {
                Some((name, value)) => {
                    fields.insert(name.to_string(), value.to_string());
                }
                None => bare.push(part.to_string()),
            }
        }
        records.push(Record {
            kind,
            line: at + 1,
            fields,
            bare,
        });
    }
    records
}

/// Decodes hexadecimal text.
pub fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "odd hex length: {s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Encodes bytes as lower-case hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A small deterministic generator, so that a failure can be run again.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    /// Returns the next 64 bits (SplitMix64).
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Returns a number below `n`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    /// Returns `N` bytes of any value.
    pub fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0u8; N];
        for chunk in out.chunks_mut(8) {
            let word = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
        out
    }

    /// Returns up to `max` bytes of any value.
    pub fn byte_vec(&mut self, max: usize) -> Vec<u8> {
        let n = self.below(max as u64 + 1) as usize;
        (0..n).map(|_| self.next_u64() as u8).collect()
    }

    /// Returns up to `max` characters, each drawn from `alphabet`.
    pub fn text(&mut self, alphabet: &str, max: usize) -> String {
        let chars: Vec<char> = alphabet.chars().collect();
        let n = self.below(max as u64 + 1) as usize;
        (0..n)
            .map(|_| chars[self.below(chars.len() as u64) as usize])
            .collect()
    }
}

/// The seed for the generated cases of the test `name`: the same on every
/// run, so that a failure can be run again, and different for each test.
/// NUMERIC_SEED changes it, to try other cases.
pub fn seed(name: &str) -> u64 {
    let extra = std::env::var("NUMERIC_SEED")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    // FNV-1a.
    name.bytes().fold(0xcbf2_9ce4_8422_2325 ^ extra, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Prints the values of a generated case if the test fails while it is
/// alive, so that the case is known.
pub struct OnPanic<F: Fn() -> String>(pub F);

impl<F: Fn() -> String> Drop for OnPanic<F> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("failing case: {}", (self.0)());
        }
    }
}

/// Declares tests that each check a law on generated values. An argument
/// written `name in generator` is drawn by calling `generator(&mut rng)`,
/// 500 times over unless NUMERIC_SOAK asks for more.
#[allow(unused_macros)] // not every test file states laws
macro_rules! laws {
    ($(fn $name:ident($($arg:ident in $generator:expr),+ $(,)?) $body:block)+) => {$(
        #[test]
        fn $name() {
            let mut rng = $crate::common::Rng::new($crate::common::seed(stringify!($name)));
            for _ in 0..$crate::common::cases(500) {
                $(let $arg = ($generator)(&mut rng);)+
                let _case = $crate::common::OnPanic(|| {
                    format!(concat!($(stringify!($arg), " = {:?}  "),+), $(&$arg),+)
                });
                $body
            }
        }
    )+};
}
#[allow(unused_imports)]
pub(crate) use laws;

/// How many generated cases to run in place of `n`: NUMERIC_SOAK times as
/// many when that is set.
pub fn cases(n: usize) -> usize {
    match std::env::var("NUMERIC_SOAK")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        Some(soak) if soak > 0 => n * soak,
        _ => n,
    }
}
