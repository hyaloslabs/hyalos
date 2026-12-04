//! A task's contract (ADR-0138): input record 0 of a version 5 run, which states the questions it
//! may ask and their closed answer types, the effects it may request, its question limit, how many
//! code records follow it, the data it accepts and the most bytes it may return.
//!
//! A contract has canonical bytes only: JSON with exactly these keys in this order, no whitespace,
//! integers in strict decimal and strings drawn from a set that never needs escaping. Any other
//! byte form, even of the same grants, is no contract (`docs/plans/hyalos-kernel-capsules`,
//! design.md §2.2).

use crate::record::{CHAT, MAX_RESULT, NOTIFY};

/// The most bytes a contract may have.
pub const MAX_CONTRACT: usize = 4096;
/// The most questions a contract may grant one run. Provisional until it is measured.
pub const QUESTION_CEILING: u32 = 200;
/// The most bytes in one code record.
pub const SOURCE_CAP: usize = 16_384;
/// The instruction a request carries for a schema with no `prompt`. A `prompt` may not equal it.
pub const DEFAULT_INSTRUCTION: &str = "Answer the question with one value of the given type.";

const MAX_SCHEMAS: usize = 16;
const MAX_ID: i64 = 255;
const MAX_CHOICES: usize = 16;
/// The most values an `int` type may hold, as the attest tool's `MAX_INT_VALUES` (ADR-0142).
const MAX_INT_VALUES: i64 = 100;
const MAX_CODE: u32 = 2;
/// Data records: the framing's 4,096 records, less the contract, two code records and one over.
const MAX_ACCEPTED_RECORDS: u32 = 4_092;
const MAX_DATA_BYTES: u32 = 16_777_216;
const MAX_PROMPT: usize = 512;
/// The effect kinds the host performs: a contract grants a subset.
pub const KINDS: [i32; 2] = [NOTIFY, CHAT];

/// A schema's closed answer type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerType {
    Bool,
    Int { lo: i32, hi: i32 },
    Choice(Vec<String>),
}

impl AnswerType {
    /// The four-way choice every version 1 to 4 run answers, labels 0 to 3.
    pub fn four_way() -> Self {
        AnswerType::Choice(
            ["bug", "feature", "security", "other"]
                .map(String::from)
                .to_vec(),
        )
    }

    /// Whether `value` is a value of this type as the guest receives it: 0 or 1 for `bool`, a
    /// number within the bounds for `int`, an index into the list for `choice`.
    pub fn holds(&self, value: i32) -> bool {
        match self {
            AnswerType::Bool => value == 0 || value == 1,
            AnswerType::Int { lo, hi } => (*lo..=*hi).contains(&value),
            AnswerType::Choice(choices) => {
                usize::try_from(value).is_ok_and(|index| index < choices.len())
            }
        }
    }
}

/// One question schema a contract grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    pub id: i32,
    pub name: String,
    pub prompt: Option<String>,
    pub answer: AnswerType,
    /// Where the schema's type starts and ends in the contract's bytes, for `canonical_type`.
    typed: (usize, usize),
}

/// What a contract grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub asks: Vec<Schema>,
    pub may_touch: Vec<i32>,
    pub questions: u32,
    pub code: u32,
    pub records: u32,
    pub record_bytes: u32,
    pub bytes: u32,
    pub returns: u32,
    canonical: Vec<u8>,
}

impl Contract {
    /// Reads a contract from its canonical bytes, or `None` for anything not canonical, out of
    /// bounds, unknown or missing. It reads these bytes only.
    pub fn parse(bytes: &[u8]) -> Option<Contract> {
        if bytes.len() > MAX_CONTRACT {
            return None;
        }
        let mut at = Cursor { bytes, at: 0 };
        at.expect(b"{\"asks\":[")?;
        let mut asks: Vec<Schema> = Vec::new();
        if !at.eat(b"]") {
            loop {
                let schema = at.schema()?;
                if asks.last().is_some_and(|last| last.id >= schema.id)
                    || asks.iter().any(|s| s.name == schema.name)
                {
                    return None;
                }
                asks.push(schema);
                if at.eat(b"]") {
                    break;
                }
                at.expect(b",")?;
            }
        }
        if asks.len() > MAX_SCHEMAS {
            return None;
        }
        at.expect(b",\"may_touch\":[")?;
        let mut may_touch: Vec<i32> = Vec::new();
        if !at.eat(b"]") {
            loop {
                let kind = i32::try_from(at.unsigned(u32::MAX)?).ok()?;
                if !KINDS.contains(&kind) || may_touch.last().is_some_and(|last| *last >= kind) {
                    return None;
                }
                may_touch.push(kind);
                if at.eat(b"]") {
                    break;
                }
                at.expect(b",")?;
            }
        }
        at.expect(b",\"questions\":")?;
        let questions = at.unsigned(QUESTION_CEILING)?;
        at.expect(b",\"code\":")?;
        let code = at.unsigned(MAX_CODE)?;
        at.expect(b",\"accepts\":{\"records\":")?;
        let records = at.unsigned(MAX_ACCEPTED_RECORDS)?;
        at.expect(b",\"record_bytes\":")?;
        let record_bytes = at.unsigned(MAX_DATA_BYTES)?;
        at.expect(b",\"bytes\":")?;
        let data_bytes = at.unsigned(MAX_DATA_BYTES)?;
        at.expect(b"},\"returns\":{\"bytes\":")?;
        let returns = at.unsigned(MAX_RESULT as u32)?;
        at.expect(b"}}")?;
        (at.at == bytes.len()).then(|| Contract {
            asks,
            may_touch,
            questions,
            code,
            records,
            record_bytes,
            bytes: data_bytes,
            returns,
            canonical: bytes.to_vec(),
        })
    }

    /// Whether the records after record 0 are inside this contract: at least `code` code records,
    /// each at most `SOURCE_CAP` bytes, then at most `accepts.records` data records, each at most
    /// `accepts.record_bytes` and together at most `accepts.bytes`. `false` is `InputLimit`.
    pub fn accepts(&self, after_contract: &[Vec<u8>]) -> bool {
        let Some(data) = after_contract.get(self.code as usize..) else {
            return false;
        };
        let code = &after_contract[..self.code as usize];
        code.iter().all(|record| record.len() <= SOURCE_CAP)
            && data.len() <= self.records as usize
            && data
                .iter()
                .all(|record| record.len() <= self.record_bytes as usize)
            && data.iter().map(Vec::len).sum::<usize>() <= self.bytes as usize
    }

    /// The schema this contract grants under `id`, if any.
    pub fn schema(&self, id: i32) -> Option<&Schema> {
        self.asks.iter().find(|s| s.id == id)
    }

    /// A granted schema's type in canonical bytes: `{` then the schema's bytes after its name, its
    /// `prompt` included when present, up to and including its closing `}`.
    pub fn canonical_type(&self, id: i32) -> Option<Vec<u8>> {
        let (start, end) = self.schema(id)?.typed;
        Some([b"{", &self.canonical[start..end]].concat())
    }

    /// The contract's own bytes.
    pub fn canonical(&self) -> &[u8] {
        &self.canonical
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn eat(&mut self, literal: &[u8]) -> bool {
        let found = self.bytes[self.at..].starts_with(literal);
        if found {
            self.at += literal.len();
        }
        found
    }

    fn expect(&mut self, literal: &[u8]) -> Option<()> {
        self.eat(literal).then_some(())
    }

    /// A strict decimal integer, a `-` only before a negative one: no `-0`, no leading zero.
    fn integer(&mut self) -> Option<i64> {
        let negative = self.eat(b"-");
        let digits = self.bytes[self.at..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let number = &self.bytes[self.at..self.at + digits];
        if digits == 0 || digits > 10 || (digits > 1 && number[0] == b'0') {
            return None;
        }
        if negative && number == b"0" {
            return None;
        }
        self.at += digits;
        let value: i64 = std::str::from_utf8(number).ok()?.parse().ok()?;
        Some(if negative { -value } else { value })
    }

    fn unsigned(&mut self, max: u32) -> Option<u32> {
        u32::try_from(self.integer()?)
            .ok()
            .filter(|value| *value <= max)
    }

    /// A string of `min` to `max` bytes, each one `allowed`. Nothing in it needs escaping.
    fn string(&mut self, min: usize, max: usize, allowed: fn(u8) -> bool) -> Option<String> {
        self.expect(b"\"")?;
        let len = self.bytes[self.at..]
            .iter()
            .take_while(|b| **b != b'"')
            .count();
        let text = &self.bytes[self.at..self.at + len];
        if len < min || len > max || !text.iter().all(|b| allowed(*b)) {
            return None;
        }
        self.at += len;
        self.expect(b"\"")?;
        String::from_utf8(text.to_vec()).ok()
    }

    fn schema(&mut self) -> Option<Schema> {
        self.expect(b"{\"id\":")?;
        let id = self.integer().filter(|id| (0..=MAX_ID).contains(id))? as i32;
        self.expect(b",\"name\":")?;
        let name = self.string(1, 32, |b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'
        })?;
        if !name.as_bytes()[0].is_ascii_lowercase() {
            return None;
        }
        self.expect(b",")?;
        let start = self.at;
        let mut prompt = None;
        if self.eat(b"\"prompt\":") {
            let text = self.string(1, MAX_PROMPT, |b| {
                b.is_ascii_alphanumeric() || b" ,.?'()_-".contains(&b)
            })?;
            if text == DEFAULT_INSTRUCTION {
                return None;
            }
            prompt = Some(text);
            self.expect(b",")?;
        }
        self.expect(b"\"type\":")?;
        let answer = if self.eat(b"\"bool\"") {
            AnswerType::Bool
        } else if self.eat(b"\"int\",\"min\":") {
            let lo = i32::try_from(self.integer()?).ok()?;
            self.expect(b",\"max\":")?;
            let hi = i32::try_from(self.integer()?).ok()?;
            // Its request lists every value, so a type holds at most 100 (ADR-0142).
            if lo > hi || i64::from(hi) - i64::from(lo) >= MAX_INT_VALUES {
                return None;
            }
            AnswerType::Int { lo, hi }
        } else if self.eat(b"\"choice\",\"choices\":[") {
            let mut choices: Vec<String> = Vec::new();
            loop {
                let choice = self.string(1, 32, |b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'
                })?;
                if choices.contains(&choice) {
                    return None;
                }
                choices.push(choice);
                if self.eat(b"]") {
                    break;
                }
                self.expect(b",")?;
            }
            if choices.len() > MAX_CHOICES {
                return None;
            }
            AnswerType::Choice(choices)
        } else {
            return None;
        };
        self.expect(b"}")?;
        Some(Schema {
            id,
            name,
            prompt,
            answer,
            typed: (start, self.at),
        })
    }
}

#[cfg(test)]
#[path = "effects_tests.rs"]
mod effects_tests;
