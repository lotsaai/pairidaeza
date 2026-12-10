use std::{
  collections::BTreeSet,
  fmt::{Debug, Formatter, Result as FmtResult},
  iter,
  sync::Arc,
};

use deadpool_postgres::Client;
use pairidaeza_cipher::{BeaconBits, ContentCipher, EntityKind, FieldName, FieldSpec};
use pairidaezad_storage::{CountIndexedMessages, CountMatchingMessages, ListSearchCandidates, ListSearchCandidatesRow};
use tokio::task;
use uuid::Uuid;

use crate::{ANALYZER_VERSION, Result, Term, TextAnalyzer};

/// How many bits of its HMAC a search beacon keeps.
const BEACON_BITS: BeaconBits = match BeaconBits::new(64) {
  Some(bits) => bits,
  None => panic!("64 bits are within a beacon's 1 to 256"),
};

/// The field whose beacons are a message's search tokens.
static SEARCH_TERMS: FieldSpec =
  FieldSpec::new(EntityKind::from_static("messages"), FieldName::from_static("search_terms")).with_beacon_bits(BEACON_BITS);

/// How many candidates a search decrypts and ranks: the newest that hold every query term.
// shortcut: a fixed window of the 500 newest matches (5 pages of 100); older matches of a frequent term
// are not ranked. Upgrade to paging by score once spaces outgrow it.
const CANDIDATES: i64 = 500;

/// BM25's term-frequency saturation.
const K1: f64 = 1.2;

/// BM25's length normalization.
const B: f64 = 0.75;

/// How many characters a snippet keeps before its match, and in all.
const SNIPPET_LEAD: usize = 40;
const SNIPPET_CHARS: usize = 120;

/// How far into a snippet a word boundary may be to open it there.
const WORD_START_REACH: usize = 15;

/// A message's search tokens, and the analyzer that computed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTokens {
  /// The beacon of every distinct form of the message's words.
  pub tokens: Vec<Vec<u8>>,
  /// The analyzer version to store beside them.
  pub version: &'static str,
}

/// The search index of every space: the analyzer, and the space keyrings whose beacons are the index's tokens.
#[derive(Clone, Debug)]
pub struct SearchIndex {
  cipher: ContentCipher,
  analyzer: Arc<TextAnalyzer>,
}

/// The messages that hold every term of a query, newest first, and what ranks them once they are opened.
pub struct Candidates {
  /// The candidate messages, sealed.
  pub rows: Vec<ListSearchCandidatesRow>,
  /// The query's ranking.
  pub ranking: Ranking,
}

impl Debug for Candidates {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("Candidates")
      .field("rows", &self.rows.len())
      .field("ranking", &self.ranking)
      .finish()
  }
}

/// BM25 over opened candidates. Document frequencies come from the index; term frequencies and lengths come from the text, since
/// no length is stored.
#[derive(Clone, Debug)]
pub struct Ranking {
  analyzer: Arc<TextAnalyzer>,
  query: Vec<Vec<String>>,
  frequencies: Vec<i64>,
  indexed: i64,
}

/// A ranked message.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranked<D> {
  /// What the caller ranked.
  pub doc: D,
  /// Its BM25 score.
  pub score: f64,
  /// Its words around the first match.
  pub snippet: String,
}

impl SearchIndex {
  /// The index computing beacons with `cipher` of the terms `analyzer` finds.
  pub fn new(cipher: ContentCipher, analyzer: Arc<TextAnalyzer>) -> Self {
    Self { cipher, analyzer }
  }

  /// The search tokens of a message of `space_id` that says `texts`. The analysis runs off the async runtime.
  ///
  /// # Errors
  /// Returns an error when lindera fails, or the space's keyring cannot be opened, created or given a beacon version.
  pub async fn tokens(&self, space_id: Uuid, texts: Vec<String>) -> Result<SearchTokens> {
    let analyzer = Arc::clone(&self.analyzer);
    let forms = task::spawn_blocking(move || -> Result<Vec<String>> {
      let mut forms = BTreeSet::new();
      for text in &texts {
        forms.extend(analyzer.terms(text)?.into_iter().flat_map(|term| term.forms));
      }
      Ok(forms.into_iter().collect())
    })
    .await??;
    let tokens = if forms.is_empty() {
      Vec::new()
    } else {
      self.cipher.beacons(&space_id.to_string(), &SEARCH_TERMS, &forms).await?
    };
    Ok(SearchTokens {
      tokens,
      version: ANALYZER_VERSION,
    })
  }

  /// The messages of `space_id` that hold every term of `query`, at most the newest 500, and their ranking. A query without words,
  /// or with a word no message holds, has no candidates.
  ///
  /// # Errors
  /// Returns an error when lindera fails, the space's keyring cannot be opened, or a query fails.
  pub async fn search(&self, client: &Client, space_id: Uuid, query: &str) -> Result<Candidates> {
    let terms = self.analyzer.query_terms(query)?;
    let keyring = space_id.to_string();
    let mut probes = Vec::with_capacity(terms.len());
    for forms in &terms {
      let mut term = Vec::new();
      for form in forms {
        term.extend(self.cipher.beacon_probes(&keyring, &SEARCH_TERMS, form).await?);
      }
      probes.push(term);
    }
    let mut frequencies = Vec::with_capacity(probes.len());
    for term in &probes {
      let matching = CountMatchingMessages::builder()
        .space_id(space_id)
        .probes(term)
        .build()
        .query_one(client)
        .await?
        .matching;
      frequencies.push(matching);
    }
    // A term no message holds leaves no candidate.
    let rarest = if frequencies.contains(&0) {
      None
    } else {
      probes
        .iter()
        .zip(&frequencies)
        .min_by_key(|(_, frequency)| **frequency)
        .map(|(term, _)| term)
    };
    let rows = match rarest {
      Some(rarest) => {
        let flat: Vec<Vec<u8>> = probes.iter().flatten().cloned().collect();
        let owners: Vec<i32> = probes
          .iter()
          .enumerate()
          .flat_map(|(index, term)| iter::repeat_n(i32::try_from(index).unwrap_or(i32::MAX), term.len()))
          .collect();
        ListSearchCandidates::builder()
          .space_id(space_id)
          .rarest(rarest)
          .terms(&owners)
          .probes(&flat)
          .term_count(i64::try_from(probes.len()).unwrap_or(i64::MAX))
          .page_limit(CANDIDATES)
          .build()
          .query_many(client)
          .await?
      }
      None => Vec::new(),
    };
    let indexed = if rows.is_empty() {
      0
    } else {
      CountIndexedMessages::builder()
        .space_id(space_id)
        .build()
        .query_one(client)
        .await?
        .indexed
    };
    Ok(Candidates {
      rows,
      ranking: Ranking {
        analyzer: Arc::clone(&self.analyzer),
        query: terms,
        frequencies,
        indexed,
      },
    })
  }
}

impl Ranking {
  /// `docs`, each with the text it says, ranked best first by BM25. A document where some query term matches none of its words
  /// is dropped. The analysis runs off the async runtime.
  ///
  /// # Errors
  /// Returns an error when lindera fails.
  pub async fn rank<D: Send + 'static>(self, docs: Vec<(D, String)>) -> Result<Vec<Ranked<D>>> {
    task::spawn_blocking(move || self.score(docs)).await?
  }

  fn score<D>(&self, docs: Vec<(D, String)>) -> Result<Vec<Ranked<D>>> {
    let analyzed = docs
      .into_iter()
      .map(|(doc, text)| Ok((doc, self.analyzer.terms(&text)?, text)))
      .collect::<Result<Vec<_>>>()?;
    // Lengths are not stored, so the average length is the candidates'.
    let words: usize = analyzed.iter().map(|(_, terms, _)| terms.len()).sum();
    let average = words as f64 / analyzed.len().max(1) as f64;
    let indexed = self.indexed as f64;
    let weights: Vec<f64> = self
      .frequencies
      .iter()
      .map(|frequency| {
        let frequency = *frequency as f64;
        (1.0 + (indexed - frequency + 0.5) / (frequency + 0.5)).ln()
      })
      .collect();
    let mut ranked = Vec::with_capacity(analyzed.len());
    'docs: for (doc, terms, text) in analyzed {
      let length = terms.len() as f64;
      let mut score = 0.0;
      for (forms, weight) in self.query.iter().zip(&weights) {
        let frequency = terms.iter().filter(|term| term.matches(forms)).count();
        if frequency == 0 {
          continue 'docs;
        }
        let frequency = frequency as f64;
        score += weight * frequency * (K1 + 1.0) / (frequency + K1 * (1.0 - B + B * length / average));
      }
      let first = terms.iter().find(|term| self.matches(term)).map_or(0, |term| term.start);
      ranked.push(Ranked {
        doc,
        score,
        snippet: snippet(&text, first),
      });
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(ranked)
  }

  fn matches(&self, term: &Term) -> bool {
    self.query.iter().any(|forms| term.matches(forms))
  }
}

/// The text around the match at byte `at`: from up to 40 characters before it, moved to the start of a word, at most 120
/// characters, with `…` where it was cut.
fn snippet(text: &str, at: usize) -> String {
  let chars: Vec<char> = text.chars().collect();
  let at = text.get(..at).map_or(0, |before| before.chars().count());
  let start = word_start(&chars, at.saturating_sub(SNIPPET_LEAD), at);
  let end = chars.len().min(start.saturating_add(SNIPPET_CHARS));
  let words: String = chars.get(start..end).unwrap_or_default().iter().collect();
  let prefix = if start > 0 { "…" } else { "" };
  let suffix = if end < chars.len() { "…" } else { "" };
  format!("{prefix}{words}{suffix}")
}

/// `start`, or the start of the next word when `start` is inside one and a word starts soon enough to keep the text before the
/// match at `at`.
fn word_start(chars: &[char], start: usize, at: usize) -> usize {
  let after_space = start
    .checked_sub(1)
    .and_then(|before| chars.get(before))
    .is_none_or(|c| c.is_whitespace());
  if after_space || chars.get(start).is_some_and(|c| c.is_whitespace()) {
    return start;
  }
  chars
    .get(start..at.min(start.saturating_add(WORD_START_REACH)))
    .and_then(|reach| reach.iter().position(|c| c.is_whitespace()))
    .map_or(start, |space| start.saturating_add(space).saturating_add(1))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn analyzer() -> Arc<TextAnalyzer> {
    Arc::new(TextAnalyzer::new().expect("dictionaries"))
  }

  #[tokio::test]
  async fn bm25_ranks_more_and_rarer_matches_first_and_drops_documents_missing_a_term() {
    let analyzer = analyzer();
    let ranking = Ranking {
      query: analyzer.query_terms("pelican harbor").expect("query"),
      analyzer,
      frequencies: vec![3, 1],
      indexed: 10,
    };
    let ranked = ranking
      .rank(vec![
        ("once", "A pelican sat by the harbor wall while the boats came in.".to_owned()),
        ("pelicans", "Pelicans, pelicans and more pelicans crowded the harbor.".to_owned()),
        ("no harbor", "A pelican and another pelican flew over the town.".to_owned()),
      ])
      .await
      .expect("rank");
    assert_eq!(ranked.iter().map(|hit| hit.doc).collect::<Vec<_>>(), ["pelicans", "once"]);
    assert!(ranked[0].score > ranked[1].score);
  }

  #[test]
  fn a_snippet_opens_at_a_word_before_the_match_and_marks_its_cuts() {
    let text = format!("{} the pelican reports {}", "word ".repeat(20), "tail ".repeat(30));
    let at = text.find("pelican").expect("match");
    let cut = snippet(&text, at);
    assert!(cut.starts_with("…word "), "{cut}");
    assert!(cut.ends_with('…'), "{cut}");
    assert!(cut.contains("the pelican reports"), "{cut}");
    assert!(cut.chars().count() <= SNIPPET_CHARS + 2, "{cut}");
    assert_eq!(snippet("Seat math confuses people", 10), "Seat math confuses people");
  }
}
