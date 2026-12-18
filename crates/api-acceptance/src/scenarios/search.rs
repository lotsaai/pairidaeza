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

async fn search(api: &mut Api, session: &Session, query: &str) -> Result<SearchResults> {
  api.get(&format!("/api/v1/spaces/{}/search?q={query}", session.space)).await
}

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
  search(api, &session, "confused").await?;
  search(api, &session, "xylophonic").await.map(drop)
}
