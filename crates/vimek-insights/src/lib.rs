//! Opt-in anonymous typing statistics for VIMEK, platform-independent.
//!
//! Everything here follows `docs/data-sharing.md`, the contract with the collection server:
//! when to ask for consent ([`Sharing`]), which applications are left out ([`is_excluded`]) and how
//! they are grouped ([`categorize`]), which tokens may be counted ([`clean_token`]), and how keys
//! become aggregate counts ([`Collector`]) and a batch to send ([`Batch`]). Nothing in this crate
//! touches the network or the disk.

mod apps;
mod collector;
mod consent;
mod time;
mod token;

pub use apps::{categorize, is_excluded, Category, BUILTIN_EXCLUDED};
pub use collector::{Accepted, Batch, BatchSettings, Collector, Correction, Dismissed, Habits, Header, Input, Ngram, Suggestions};
pub use consent::Sharing;
pub use time::{parse_rfc3339, rfc3339};
pub use token::{clean_token, is_phrase, Cleaned};

/// Version of the terms the person agrees to. Raising it asks everyone again.
pub const TERMS_VERSION: u32 = 1;
/// Questions shown per terms version without an Agree.
pub const MAX_PROMPTS: u8 = 3;
/// Minimum days between two questions.
pub const PROMPT_INTERVAL_DAYS: u64 = 3;
/// Batch schema sent to the server.
pub const SCHEMA: u32 = 1;
/// N-grams and corrections counted fewer times in a batch are not sent.
pub const MIN_LOCAL_COUNT: u32 = 3;
pub const MAX_NGRAMS: usize = 3000;
pub const MAX_CORRECTIONS: usize = 500;
pub const MAX_SUGGESTIONS: usize = 500;
/// Longest token kept, in characters.
pub const MAX_TOKEN_CHARS: usize = 16;
/// Longest typed chunk kept with an accepted suggestion.
pub const MAX_INPUT_CHARS: usize = 32;
/// Longest text field (`g`, `from`, `to`, `choice`, `ctx`) in a batch.
pub const MAX_FIELD_CHARS: usize = 64;
/// A pause longer than this breaks the n-gram chain.
pub const CHAIN_PAUSE_SECS: u64 = 30;
/// A batch is sent once its period is this old.
pub const SEND_INTERVAL_HOURS: u64 = 24;
/// A batch that could not be sent for this long is dropped.
pub const MAX_PENDING_DAYS: u64 = 7;
/// Gaps between keys longer than this do not count as active typing time.
pub const ACTIVE_GAP_MS: u64 = 5000;
