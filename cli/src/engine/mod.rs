//! The documentation engine: file selection, structure extraction, excerpts, plans, the chunked BM25 index and
//! the secret check. Deterministic, local, no model and no network.

#![allow(dead_code)]

pub mod bm25;
pub mod chunk;
pub mod error;
pub mod excerpt;
pub mod generate;
pub mod hash;
pub mod index;
pub mod knowledge;
pub mod prompt;
pub mod secrets;
pub mod source;
pub mod structure;

pub use hash::content_hash;
pub use source::DocRef;
