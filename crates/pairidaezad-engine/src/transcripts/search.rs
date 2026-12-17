use pairidaezad_storage::{GetUserId, ListSpaces};
use protocol::{SEARCH_HITS_MAX, SearchHit, SearchQuery, SearchResults};
use uuid::Uuid;
use validator::Validate;

use super::Transcripts;
use crate::{Error, Identity, Result, host::Spoken, ids::Named};

impl Transcripts {
  /// The messages of `space_id`, a space the caller is a member of, that hold every word of the query, in any form, best match
  /// first: at most the query's limit, or 25. Only the newest 500 messages that match are ranked.
  ///
  /// # Errors
  /// Returns an invalid request, not found for a space the caller is not a member of, or a database, decryption or analysis error.
  pub async fn search(&self, caller: &Identity, space_id: &str, mut query: SearchQuery) -> Result<SearchResults> {
    query.normalize();
    query.validate()?;
    let space_id: Uuid = space_id.named()?;
    let client = self.pool.get().await?;
    let user = GetUserId::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    let spaces = ListSpaces::builder().user_id(user.id).build().query_many(&client).await?;
    if !spaces.iter().any(|space| space.id == space_id) {
      return Err(Error::NotFound);
    }
    let candidates = self.index.search(&client, space_id, &query.q).await?;
    let mut docs = Vec::with_capacity(candidates.rows.len());
    for row in candidates.rows {
      let blocks = self.open_blocks(space_id, row.id, row.thread_id, row.blocks).await?;
      docs.push((
        (row.id, row.thread_id, row.created_at),
        Spoken::from(blocks.as_slice()).0.join("\n"),
      ));
    }
    let limit = usize::try_from(query.limit.unwrap_or(SEARCH_HITS_MAX))?;
    let hits = candidates
      .ranking
      .rank(docs)
      .await?
      .into_iter()
      .take(limit)
      .map(|ranked| {
        let (id, thread_id, created_at) = ranked.doc;
        Ok(SearchHit {
          thread_id: thread_id.to_string(),
          message_id: id.to_string(),
          snippet: ranked.snippet,
          created_at: created_at.to_string(),
        })
      })
      .collect::<Result<_>>()?;
    Ok(SearchResults { hits })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_database::{Database, Person, bot, say, sign_in_with_model as sign_in};
  use pairidaeza_search::ANALYZER_VERSION;
  use test_context::test_context;

  async fn search(database: &Database, person: &Person, space_id: &str, q: &str) -> Result<SearchResults> {
    let query = SearchQuery { q: q.into(), limit: None };
    database.engine.transcripts.search(&person.identity, space_id, query).await
  }

  fn ids(results: &SearchResults) -> Vec<&str> {
    results.hits.iter().map(|hit| hit.message_id.as_str()).collect()
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn a_query_finds_another_form_of_a_word_with_its_chat_and_snippet(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let running = say(database, &ada, &thread, "The engines were running smoothly before the launch").await;
    say(database, &ada, &thread, "Nothing to see here").await;

    let found = search(database, &ada, &ada.space_id, "run").await.expect("search");
    assert_eq!(ids(&found), [running.as_str()]);
    assert_eq!(found.hits[0].thread_id, thread);
    assert_eq!(found.hits[0].snippet, "The engines were running smoothly before the launch");
    assert!(
      search(database, &ada, &ada.space_id, "run heron")
        .await
        .expect("search")
        .hits
        .is_empty(),
      "every word must match"
    );
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn another_space_never_matches_and_a_stranger_finds_nothing(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let bob = sign_in(database, "bob").await;
    let adas = bot(database, &ada, &ada.space_id, "Bot").await;
    let bobs = bot(database, &bob, &bob.space_id, "Bot").await;
    let mine = say(database, &ada, &adas, "The pelican reports to the harbor").await;
    say(database, &bob, &bobs, "The pelican reports to the harbor").await;

    let found = search(database, &ada, &ada.space_id, "pelican reports").await.expect("search");
    assert_eq!(ids(&found), [mine.as_str()]);
    assert!(matches!(
      search(database, &bob, &ada.space_id, "pelican").await,
      Err(Error::NotFound)
    ));
    assert!(matches!(
      search(database, &ada, "no-such-space", "pelican").await,
      Err(Error::NotFound)
    ));
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn hits_follow_bm25_order(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let once = say(
      database,
      &ada,
      &thread,
      "A pelican flew over the wide and quiet harbor this morning",
    )
    .await;
    let often = say(database, &ada, &thread, "Pelican after pelican after pelican").await;
    say(database, &ada, &thread, "The harbor was quiet").await;

    let found = search(database, &ada, &ada.space_id, "pelican").await.expect("search");
    assert_eq!(ids(&found), [often.as_str(), once.as_str()]);
  }

  #[test_context(Database)]
  #[tokio::test]
  async fn reindexing_converges_after_an_analyzer_version_change(database: &mut Database) {
    let ada = sign_in(database, "ada").await;
    let thread = bot(database, &ada, &ada.space_id, "Bot").await;
    let first = say(database, &ada, &thread, "The pelican reports").await;
    let second = say(database, &ada, &thread, "Another pelican arrives").await;
    let client = database.pool.get().await.expect("connection");
    client
      .execute("UPDATE messages SET analyzer_version = 'charabia-0.0.0', search_tokens = '{}'", &[])
      .await
      .expect("an older analyzer");
    assert!(
      search(database, &ada, &ada.space_id, "pelican")
        .await
        .expect("search")
        .hits
        .is_empty()
    );

    let transcripts = &database.engine.transcripts;
    assert_eq!(transcripts.reindex().await.expect("reindex"), 2);
    let versions: Vec<String> = client
      .query("SELECT analyzer_version FROM messages", &[])
      .await
      .expect("versions")
      .iter()
      .map(|row| row.get(0))
      .collect();
    assert_eq!(versions, [ANALYZER_VERSION, ANALYZER_VERSION]);
    let mut found = ids(&search(database, &ada, &ada.space_id, "pelican").await.expect("search"))
      .into_iter()
      .map(str::to_owned)
      .collect::<Vec<_>>();
    found.sort();
    let mut sent = vec![first, second];
    sent.sort();
    assert_eq!(found, sent);
    assert_eq!(transcripts.reindex().await.expect("reindex again"), 0);
  }
}
