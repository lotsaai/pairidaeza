//! The journeys of `app/src/features/search/search.test.tsx`.

use protocol::SearchResults;

use super::Scenario;
use crate::{
  Result,
  journeys::{Session, no_such},
  recorder::Api,
};

pub(super) const SCENARIOS: &[Scenario] = &[
  Scenario {
    name: "search-word-form",
    seeded: true,
    run: |api| Box::pin(word_form(api)),
  },
  Scenario {
    name: "search-no-results",
    seeded: true,
    run: |api| Box::pin(no_results(api)),
  },
];

/// Searches the space for `query` as the search box does once typing stops.
async fn search(api: &mut Api, session: &Session, query: &str) -> Result<SearchResults> {
  api.get(&format!("/api/v1/spaces/{}/search?q={query}", session.space)).await
}

/// "confused" finds the Launch team chat's "Seat math confuses people", which opens.
async fn word_form(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  let results = search(api, &session, "confused").await?;
  let chat = results
    .hits
    .first()
    .map(|hit| hit.thread_id.clone())
    .ok_or_else(|| no_such("search hit for", "confused"))?;
  session.open_chat_id(api, &chat).await.map(drop)
}

async fn no_results(api: &mut Api) -> Result<()> {
  let session = Session::open(api).await?;
  search(api, &session, "xylophonic").await.map(drop)
}
