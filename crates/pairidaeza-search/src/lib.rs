//! Message search over sealed content.
//!
//! [`TextAnalyzer`] turns text into terms: words, their stems and their dictionary forms. [`SearchIndex`] stores each term of a
//! message as a beacon of its space's keyring, so a database reader learns which messages share a term and how often a term occurs
//! in a space, never the term. A query turns into the beacon probes of its terms; the messages that hold every term are opened by
//! the caller and ranked with BM25 by [`Ranking`].

mod analyzer;
mod error;
mod index;

pub use analyzer::{ANALYZER_VERSION, Term, TextAnalyzer};
pub use error::{Error, Result};
pub use index::{Candidates, Ranked, Ranking, SearchIndex, SearchTokens};
