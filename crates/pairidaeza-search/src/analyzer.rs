use std::{
  collections::HashSet,
  fmt::{Debug, Formatter, Result as FmtResult},
  num::NonZeroUsize,
};

use charabia::{Language, Script, Token, TokenKind, Tokenizer, TokenizerBuilder};
use lindera::{
  analysis::{
    token_filter::{
      japanese_base_form::JapaneseBaseFormTokenFilter, japanese_katakana_stem::JapaneseKatakanaStemTokenFilter,
      japanese_stop_tags::JapaneseStopTagsTokenFilter, korean_stop_tags::KoreanStopTagsTokenFilter,
    },
    tokenizer::Tokenizer as Morphology,
  },
  dictionary::{DictionaryKind, load_embedded_dictionary},
  mode::Mode,
  segmenter::Segmenter,
};
use snowball_stemmers_rs::{Algorithm, Stemmer};

use crate::Result;

/// The analyzer the stored search tokens were computed with: the versions of charabia, snowball_stemmers_rs and lindera. A row
/// indexed under another version is indexed again, because a release of any of them can change the forms a word yields.
pub const ANALYZER_VERSION: &str = "charabia-0.10.0;snowball_stemmers_rs-1.1.0;lindera-7.4.0";

/// Every language charabia knows. Charabia detects the language of Latin text only within an allow list
/// (charabia-0.10.0 `src/detection/mod.rs`, `StrDetection::language`), so the analyzer allows them all.
static LANGUAGES: [Language; 71] = [
  Language::Zho,
  Language::Epo,
  Language::Eng,
  Language::Rus,
  Language::Cmn,
  Language::Spa,
  Language::Por,
  Language::Ita,
  Language::Ben,
  Language::Fra,
  Language::Deu,
  Language::Ukr,
  Language::Kat,
  Language::Ara,
  Language::Hin,
  Language::Jpn,
  Language::Heb,
  Language::Yid,
  Language::Pol,
  Language::Amh,
  Language::Jav,
  Language::Kor,
  Language::Nob,
  Language::Dan,
  Language::Swe,
  Language::Fin,
  Language::Tur,
  Language::Nld,
  Language::Hun,
  Language::Ces,
  Language::Ell,
  Language::Bul,
  Language::Bel,
  Language::Mar,
  Language::Kan,
  Language::Ron,
  Language::Slv,
  Language::Hrv,
  Language::Srp,
  Language::Mkd,
  Language::Lit,
  Language::Lav,
  Language::Est,
  Language::Tam,
  Language::Vie,
  Language::Urd,
  Language::Tha,
  Language::Guj,
  Language::Uzb,
  Language::Pan,
  Language::Aze,
  Language::Ind,
  Language::Tel,
  Language::Pes,
  Language::Mal,
  Language::Ori,
  Language::Mya,
  Language::Nep,
  Language::Sin,
  Language::Khm,
  Language::Tuk,
  Language::Aka,
  Language::Zul,
  Language::Sna,
  Language::Afr,
  Language::Lat,
  Language::Slk,
  Language::Cat,
  Language::Tgl,
  Language::Hye,
  Language::Cym,
];

/// The Snowball stemmer of each language both charabia and snowball_stemmers_rs know, with the script charabia detects it in.
/// Snowball's Basque, Irish and Sesotho have no charabia language; Porter, Lovins, Dutch Porter and Early Modern English are
/// alternatives to languages listed here.
const STEMMERS: [(Language, Script, Algorithm); 32] = [
  (Language::Ara, Script::Arabic, Algorithm::Arabic),
  (Language::Hye, Script::Armenian, Algorithm::Armenian),
  (Language::Cat, Script::Latin, Algorithm::Catalan),
  (Language::Ces, Script::Latin, Algorithm::Czech),
  (Language::Dan, Script::Latin, Algorithm::Danish),
  (Language::Nld, Script::Latin, Algorithm::Dutch),
  (Language::Eng, Script::Latin, Algorithm::English),
  (Language::Epo, Script::Latin, Algorithm::Esperanto),
  (Language::Est, Script::Latin, Algorithm::Estonian),
  (Language::Fin, Script::Latin, Algorithm::Finnish),
  (Language::Fra, Script::Latin, Algorithm::French),
  (Language::Deu, Script::Latin, Algorithm::German),
  (Language::Ell, Script::Greek, Algorithm::Greek),
  (Language::Hin, Script::Devanagari, Algorithm::Hindi),
  (Language::Hun, Script::Latin, Algorithm::Hungarian),
  (Language::Ind, Script::Latin, Algorithm::Indonesian),
  (Language::Ita, Script::Latin, Algorithm::Italian),
  (Language::Lit, Script::Latin, Algorithm::Lithuanian),
  (Language::Nep, Script::Devanagari, Algorithm::Nepali),
  (Language::Nob, Script::Latin, Algorithm::Norwegian),
  (Language::Pes, Script::Arabic, Algorithm::Persian),
  (Language::Pol, Script::Latin, Algorithm::Polish),
  (Language::Por, Script::Latin, Algorithm::Portuguese),
  (Language::Ron, Script::Latin, Algorithm::Romanian),
  (Language::Rus, Script::Cyrillic, Algorithm::Russian),
  (Language::Srp, Script::Cyrillic, Algorithm::Serbian),
  (Language::Spa, Script::Latin, Algorithm::Spanish),
  (Language::Swe, Script::Latin, Algorithm::Swedish),
  (Language::Tam, Script::Tamil, Algorithm::Tamil),
  (Language::Tur, Script::Latin, Algorithm::Turkish),
  (Language::Ukr, Script::Cyrillic, Algorithm::Ukrainian),
  (Language::Yid, Script::Hebrew, Algorithm::Yiddish),
];

/// The part-of-speech tags whose Japanese tokens are dropped, from lindera v7.4.0 `resources/config/lindera.yml`.
const JAPANESE_STOP_TAGS: [&str; 25] = [
  "接続詞",
  "助詞",
  "助詞,格助詞",
  "助詞,格助詞,一般",
  "助詞,格助詞,引用",
  "助詞,格助詞,連語",
  "助詞,係助詞",
  "助詞,副助詞",
  "助詞,間投助詞",
  "助詞,並立助詞",
  "助詞,終助詞",
  "助詞,副助詞／並立助詞／終助詞",
  "助詞,連体化",
  "助詞,副詞化",
  "助詞,特殊",
  "助動詞",
  "記号",
  "記号,一般",
  "記号,読点",
  "記号,句点",
  "記号,空白",
  "記号,括弧閉",
  "その他,間投",
  "フィラー",
  "非言語音",
];

/// The shortest katakana word whose final long sound mark is dropped, from lindera v7.4.0 `resources/config/lindera.yml`.
const KATAKANA_STEM_MIN: NonZeroUsize = match NonZeroUsize::new(3) {
  Some(min) => min,
  None => panic!("3 is not zero"),
};

/// The part-of-speech tags whose Korean tokens are dropped, from lindera-analysis 7.4.0
/// `src/token_filter/korean_stop_tags.rs` (its configuration example).
const KOREAN_STOP_TAGS: [&str; 30] = [
  "EP", "EF", "EC", "ETN", "ETM", "IC", "JKS", "JKC", "JKG", "JKO", "JKB", "JKV", "JKQ", "JX", "JC", "MAG", "MAJ", "MM", "SP", "SSC",
  "SSO", "SC", "SE", "XPN", "XSA", "XSN", "XSV", "UNA", "NA", "VSV",
];

/// A word of a text: where it starts, and the forms it matches by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
  /// The byte offset of the word in the text.
  pub start: usize,
  /// The normalized word, then its stem or dictionary form when that differs.
  pub forms: Vec<String>,
}

impl Term {
  /// Whether the term has one of `forms`.
  pub fn matches(&self, forms: &[String]) -> bool {
    self.forms.iter().any(|form| forms.contains(form))
  }
}

/// Which stems a word gets.
#[derive(Clone, Copy)]
enum Stems {
  /// The stem of the language charabia detects, for stored text, which is long enough to detect.
  Detected,
  /// The stem of every Snowball language of the word's script, for a query, whose few words are too short to detect a language
  /// in: a stored word matches when it shares any of them.
  Script,
}

impl Stems {
  fn algorithms(self, token: &Token<'_>) -> impl Iterator<Item = Algorithm> {
    STEMMERS
      .iter()
      .filter(move |(language, script, _)| match self {
        Stems::Detected => token.language == Some(*language),
        Stems::Script => token.script == *script,
      })
      .map(|(_, _, algorithm)| *algorithm)
  }
}

/// A script charabia cannot split into words without its dictionary features, which lindera splits instead.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Morphological {
  Japanese,
  Korean,
}

impl Morphological {
  fn of(token: &Token<'_>) -> Option<Self> {
    match (token.script, token.language) {
      (Script::Cj, Some(Language::Jpn)) => Some(Self::Japanese),
      (Script::Hangul, _) => Some(Self::Korean),
      _ => None,
    }
  }
}

/// A maximal run of Japanese or Korean tokens, as a byte span of the text.
struct Run {
  kind: Morphological,
  start: usize,
  end: usize,
}

/// Turns text into terms, the same way for stored messages and for queries. It holds no per-space state and loads its dictionaries
/// once.
///
/// Charabia detects script and language, splits words and normalizes them. It marks stop words only from a list the caller gives
/// it and ships none, so this analyzer gives none: stop words are indexed, a query needs every word, and BM25 gives frequent words
/// little weight. Japanese and Korean spans go to lindera with its embedded IPADIC and ko-dic, because charabia cannot split those
/// scripts into words without its own Japanese and Korean features, which embed an older lindera's dictionaries.
pub struct TextAnalyzer {
  words: Tokenizer<'static>,
  japanese: Morphology,
  korean: Morphology,
}

impl Debug for TextAnalyzer {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("TextAnalyzer").finish_non_exhaustive()
  }
}

impl TextAnalyzer {
  /// The analyzer, with the IPADIC and ko-dic dictionaries lindera embeds.
  ///
  /// # Errors
  /// Returns lindera's error when an embedded dictionary does not load.
  pub fn new() -> Result<Self> {
    let mut japanese = Self::morphology(DictionaryKind::IPADIC)?;
    japanese
      .append_token_filter(JapaneseBaseFormTokenFilter::new().into())
      .append_token_filter(JapaneseStopTagsTokenFilter::new(JAPANESE_STOP_TAGS.iter().map(|tag| (*tag).to_owned()).collect()).into())
      .append_token_filter(JapaneseKatakanaStemTokenFilter::new(KATAKANA_STEM_MIN).into());
    let mut korean = Self::morphology(DictionaryKind::KoDic)?;
    korean.append_token_filter(KoreanStopTagsTokenFilter::new(KOREAN_STOP_TAGS.iter().map(|tag| (*tag).to_owned()).collect()).into());
    let mut words = TokenizerBuilder::default();
    words.allow_list(&LANGUAGES);
    Ok(Self {
      words: words.into_tokenizer(),
      japanese,
      korean,
    })
  }

  fn morphology(kind: DictionaryKind) -> Result<Morphology> {
    let dictionary = load_embedded_dictionary(kind)?;
    Ok(Morphology::new(Segmenter::new(Mode::Normal, dictionary, None)))
  }

  /// The terms of stored text, in order.
  ///
  /// # Errors
  /// Returns an error when lindera fails on a Japanese or Korean span.
  pub fn terms(&self, text: &str) -> Result<Vec<Term>> {
    self.analyze(text, Stems::Detected)
  }

  /// The forms of each distinct word of a query, in order. A query is too short for charabia to detect its language, so a word
  /// gets the stem of every Snowball language of its script; stored text gets the stem of its detected language, which is one of
  /// them.
  ///
  /// # Errors
  /// Returns an error when lindera fails on a Japanese or Korean span.
  pub fn query_terms(&self, text: &str) -> Result<Vec<Vec<String>>> {
    let mut seen = HashSet::new();
    Ok(
      self
        .analyze(text, Stems::Script)?
        .into_iter()
        .map(|term| term.forms)
        .filter(|forms| seen.insert(forms.clone()))
        .collect(),
    )
  }

  fn analyze(&self, text: &str, stems: Stems) -> Result<Vec<Term>> {
    let mut terms = Vec::new();
    let mut run: Option<Run> = None;
    for token in self.words.tokenize(text) {
      let kind = Morphological::of(&token);
      if let (Some(kind), Some(current)) = (kind, run.as_mut())
        && current.kind == kind
      {
        current.end = token.byte_end;
        continue;
      }
      if let Some(ended) = run.take() {
        self.morphological_terms(text, &ended, &mut terms)?;
      }
      if let Some(kind) = kind {
        run = Some(Run {
          kind,
          start: token.byte_start,
          end: token.byte_end,
        });
        continue;
      }
      if matches!(token.kind, TokenKind::Word | TokenKind::StopWord) {
        let lemma = token.lemma().to_owned();
        let mut forms = vec![lemma.clone()];
        for algorithm in stems.algorithms(&token) {
          let stem = Stemmer::create(algorithm).stem(&lemma).into_owned();
          if !forms.contains(&stem) {
            forms.push(stem);
          }
        }
        terms.push(Term {
          start: token.byte_start,
          forms,
        });
      }
    }
    if let Some(ended) = run {
      self.morphological_terms(text, &ended, &mut terms)?;
    }
    Ok(terms)
  }

  /// The terms lindera finds in a Japanese or Korean run: each word's surface, normalized, and its form after lindera's filters
  /// (the dictionary form of a Japanese verb or adjective, a katakana word without its final long sound mark).
  fn morphological_terms(&self, text: &str, run: &Run, terms: &mut Vec<Term>) -> Result<()> {
    let Some(span) = text.get(run.start..run.end) else {
      return Ok(());
    };
    let morphology = match run.kind {
      Morphological::Japanese => &self.japanese,
      Morphological::Korean => &self.korean,
    };
    for token in morphology.tokenize(span)? {
      let surface = span.get(token.byte_start..token.byte_end).unwrap_or_default();
      let mut forms: Vec<String> = Vec::with_capacity(2);
      for form in [surface, token.surface.as_ref()] {
        let normalized = self.normalize(form);
        if !normalized.is_empty() && !forms.contains(&normalized) {
          forms.push(normalized);
        }
      }
      if !forms.is_empty() {
        terms.push(Term {
          start: run.start.saturating_add(token.byte_start),
          forms,
        });
      }
    }
    Ok(())
  }

  /// A lindera form normalized as charabia normalizes words.
  fn normalize(&self, form: &str) -> String {
    self
      .words
      .tokenize(form)
      .filter(|token| !token.is_separator())
      .map(|token| token.lemma)
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;

  fn analyzer() -> TextAnalyzer {
    TextAnalyzer::new().expect("embedded dictionaries")
  }

  fn shares(stored: &[Term], query: &[String]) -> bool {
    stored.iter().any(|term| term.matches(query))
  }

  #[test]
  fn a_query_matches_another_form_of_a_stored_word() {
    let analyzer = analyzer();
    let stored = analyzer
      .terms("The pelican reported that the engines were running smoothly before the launch.")
      .expect("terms");
    for (query, why) in [("reports", "a plural of a verb"), ("running", "the same form"), ("run", "the stem")] {
      let words = analyzer.query_terms(query).expect("query");
      assert_eq!(words.len(), 1, "{query}");
      assert!(shares(&stored, &words[0]), "{why}: {query} in {stored:?}");
    }
    let french = analyzer
      .terms("Nous avons mangé les pommes du jardin pendant que les enfants jouaient dehors.")
      .expect("french terms");
    for word in analyzer.query_terms("pomme jouer").expect("french query") {
      assert!(shares(&french, &word), "{word:?} in {french:?}");
    }
    assert!(!shares(&stored, &analyzer.query_terms("heron").expect("query")[0]));
  }

  #[test]
  fn japanese_and_korean_spans_in_mixed_text_reach_lindera() {
    let analyzer = analyzer();
    let text = "Meet at 東京駅で待ち合わせ, then 서울에서 친구를 만나요 tomorrow";
    let terms = analyzer.terms(text).expect("terms");
    let forms: Vec<&str> = terms.iter().flat_map(|term| term.forms.iter().map(String::as_str)).collect();
    assert!(forms.contains(&"東京"), "lindera split the Japanese run: {forms:?}");
    // Charabia's normalizer decomposes Hangul syllables, for stored and query text alike.
    let seoul = analyzer.normalize("서울");
    assert!(forms.contains(&seoul.as_str()), "lindera split the Korean run: {forms:?}");
    assert!(!forms.contains(&"で"), "a particle is a stop tag: {forms:?}");
    assert!(forms.contains(&"meet") && forms.contains(&"tomorrow"), "{forms:?}");
    let tokyo = terms
      .iter()
      .find(|term| term.forms.iter().any(|form| form == "東京"))
      .expect("東京");
    assert_eq!(text.get(tokyo.start..).map(|rest| rest.starts_with("東京")), Some(true));
  }

  #[test]
  fn an_inflected_japanese_verb_matches_its_dictionary_form() {
    let analyzer = analyzer();
    let stored = analyzer.terms("昨日りんごを食べました").expect("terms");
    let query = analyzer.query_terms("食べる").expect("query");
    assert_eq!(query.len(), 1);
    assert!(shares(&stored, &query[0]), "{stored:?} {query:?}");
  }

  #[test]
  fn the_analyzer_version_names_the_locked_versions() {
    let lock = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).expect("Cargo.lock");
    let locked = |name: &str| -> String {
      let mut lines = lock.lines();
      while let Some(line) = lines.next() {
        if line == format!("name = \"{name}\"") {
          let version = lines.next().expect("version line");
          return version.trim_start_matches("version = \"").trim_end_matches('"').to_owned();
        }
      }
      panic!("{name} is not in Cargo.lock");
    };
    let expected = format!(
      "charabia-{};snowball_stemmers_rs-{};lindera-{}",
      locked("charabia"),
      locked("snowball_stemmers_rs"),
      locked("lindera")
    );
    assert_eq!(ANALYZER_VERSION, expected);
  }
}
