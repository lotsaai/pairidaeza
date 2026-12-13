//! Usage: what each person's own runs used, as their providers counted each model call, broken down by space, bot, model, routine and
//! day in the person's time zone (rakazo `packages/db/src/billing/usage-breakdown.ts`).

use std::{
  cmp::Ordering,
  collections::{BTreeMap, HashMap, HashSet},
};

use deadpool_postgres::Pool;
use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use pairidaezad_storage::{GetUsageMember, GetUsageUser, ListUsage, ListUsageRow};
use protocol::{
  UsageBot, UsageBreakdown, UsageModel, UsageModelOption, UsagePoint, UsageQuery, UsageRange, UsageRoutine, UsageTimeUnit, UsageTotals,
};
use uuid::Uuid;

use crate::{Error, Identity, Result, ids::Named};

/// The zone a person's days are cut in when they picked none, or one the server does not know.
const UTC: &str = "UTC";
/// How many days an all-time history covers before its points become months.
const DAILY_HISTORY_DAYS: i32 = 60;

/// Each person's own usage of models.
#[derive(Clone, Debug)]
pub struct Usage {
  pool: Pool,
}

/// A sum over model calls: each figure with whether every call reported it.
#[derive(Clone, Copy, Debug, Default)]
struct Measures {
  calls: u64,
  input: Sum<u64>,
  output: Sum<u64>,
  total: Sum<u64>,
  /// Some call reported its total.
  total_reported: bool,
  cost: Sum<f64>,
  cached: Sum<u64>,
}

/// A figure added up over calls, and whether every call reported it.
#[derive(Clone, Copy, Debug)]
struct Sum<T> {
  value: T,
  complete: bool,
}

impl<T: Default> Default for Sum<T> {
  fn default() -> Self {
    Self {
      value: T::default(),
      complete: true,
    }
  }
}

impl Sum<u64> {
  fn add(&mut self, value: u64, complete: bool) {
    self.value = self.value.saturating_add(value);
    self.complete &= complete;
  }

  fn known(self) -> Option<u64> {
    self.complete.then_some(self.value)
  }
}

impl Sum<f64> {
  fn add(&mut self, value: f64, complete: bool) {
    self.value += value;
    self.complete &= complete;
  }

  fn known(self) -> Option<f64> {
    self.complete.then_some(self.value)
  }
}

impl Measures {
  /// One stored group of calls.
  fn of(row: &ListUsageRow) -> Result<Self> {
    let count = |value: i64, complete: bool| -> Result<Sum<u64>> {
      Ok(Sum {
        value: u64::try_from(value)?,
        complete,
      })
    };
    Ok(Self {
      calls: u64::try_from(row.model_calls)?,
      input: count(row.input_tokens, row.input_complete)?,
      output: count(row.output_tokens, row.output_complete)?,
      total: count(row.total_tokens, row.total_complete)?,
      total_reported: row.total_reported,
      cost: Sum {
        value: row.cost_usd,
        complete: row.cost_complete,
      },
      cached: count(row.cached_tokens, row.cached_complete)?,
    })
  }

  fn add(&mut self, other: &Self) {
    self.calls = self.calls.saturating_add(other.calls);
    self.input.add(other.input.value, other.input.complete);
    self.output.add(other.output.value, other.output.complete);
    self.total.add(other.total.value, other.total.complete);
    self.total_reported |= other.total_reported;
    self.cost.add(other.cost.value, other.cost.complete);
    self.cached.add(other.cached.value, other.cached.complete);
  }

  /// Largest first: by tokens, a total some call did not report counting as none, then by calls.
  fn largest_first(a: &Self, b: &Self) -> Ordering {
    b.total
      .known()
      .unwrap_or(0)
      .cmp(&a.total.known().unwrap_or(0))
      .then(b.calls.cmp(&a.calls))
  }

  fn point(&self, date: String) -> UsagePoint {
    UsagePoint {
      date,
      input_tokens: self.input.known(),
      output_tokens: self.output.known(),
      total_tokens: self.total.known(),
      cost_usd: self.cost.known(),
      model_calls: self.calls,
    }
  }
}

/// A group of calls and the runs they belong to.
#[derive(Default)]
struct Group {
  measures: Measures,
  runs: HashSet<Uuid>,
}

impl Group {
  fn add(&mut self, row: &ListUsageRow, measures: &Measures) {
    self.measures.add(measures);
    self.runs.insert(row.run_id);
  }

  fn runs(&self) -> Result<u64> {
    Ok(u64::try_from(self.runs.len())?)
  }
}

/// A routine that started runs: its name and its bot's ('' once the bot is deleted).
struct RoutineName {
  name: String,
  bot: String,
}

impl Usage {
  /// Usage in the database behind `pool`, without accessing it.
  pub(crate) fn new(pool: Pool) -> Self {
    Self { pool }
  }

  /// The caller's own usage in every space they belong to, or in `query.space_id`, over `query.range`, narrowed to its bot, provider
  /// and model. The bot and model lists cover the range whatever is selected, so any pair stays selectable.
  ///
  /// # Errors
  /// Returns not found for a space the caller does not belong to, or a database error.
  pub async fn breakdown(&self, caller: &Identity, query: &UsageQuery) -> Result<UsageBreakdown> {
    let client = self.pool.get().await?;
    let user = GetUsageUser::builder()
      .issuer(&caller.issuer)
      .subject(&caller.subject)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    let space = match &query.space_id {
      Some(space) => {
        let space: Uuid = space.named()?;
        GetUsageMember::builder()
          .space_id(space)
          .user_id(user.id)
          .build()
          .query_opt(&client)
          .await?
          .ok_or(Error::NotFound)?;
        Some(space)
      }
      None => None,
    };
    let zone = user
      .timezone
      .filter(|name| TimeZone::get(name).is_ok())
      .unwrap_or_else(|| UTC.to_owned());
    let today = TimeZone::get(&zone)?.to_datetime(Timestamp::now()).date();
    let since = match query.range.days() {
      Some(days) => Some(today.checked_sub((i32::from(days) - 1).days())?),
      None => None,
    };
    let since_text = since.map(|day| day.to_string());
    let rows = ListUsage::builder()
      .zone(&zone)
      .user_id(user.id)
      .space_id(space)
      .since(since_text.as_deref())
      .build()
      .query_many(&client)
      .await?;
    let selected = |row: &ListUsageRow| {
      query.provider.as_ref().is_none_or(|provider| *provider == row.provider)
        && query.model.as_ref().is_none_or(|model| *model == row.model)
        && query.bot_id.as_ref().is_none_or(|bot| *bot == row.bot_id.to_string())
    };

    let mut totals = Group::default();
    let mut models: BTreeMap<(String, String), Measures> = BTreeMap::new();
    let mut days: BTreeMap<Date, Measures> = BTreeMap::new();
    let mut routines: HashMap<Option<Uuid>, (Group, Option<RoutineName>)> = HashMap::new();
    let mut bots: HashMap<Uuid, (Group, Option<String>)> = HashMap::new();
    let mut options: BTreeMap<(String, String), Measures> = BTreeMap::new();
    for row in &rows {
      let measures = Measures::of(row)?;
      let bot = bots
        .entry(row.bot_id)
        .or_insert_with(|| (Group::default(), row.bot_exists.then(|| row.bot_name.clone())));
      bot.0.add(row, &measures);
      options.entry((row.provider.clone(), row.model.clone())).or_default().add(&measures);
      if !selected(row) {
        continue;
      }
      totals.add(row, &measures);
      models.entry((row.provider.clone(), row.model.clone())).or_default().add(&measures);
      days.entry(row.day.parse()?).or_default().add(&measures);
      // A routine since deleted counts with everything no routine started.
      let routine = row.routine_id.zip(row.routine_name.as_ref());
      routines
        .entry(routine.map(|(id, _)| id))
        .or_insert_with(|| {
          let named = routine.map(|(_, name)| RoutineName {
            name: name.clone(),
            bot: row.routine_bot_name.clone(),
          });
          (Group::default(), named)
        })
        .0
        .add(row, &measures);
    }

    let totals = if totals.measures.calls == 0 {
      UsageTotals {
        runs: 0,
        input_tokens: Some(0),
        output_tokens: Some(0),
        total_tokens: Some(0),
        cost_usd: Some(0.0),
        model_calls: 0,
        tokens_partial: None,
      }
    } else {
      let measures = totals.measures;
      // A few calls without a count must not blank the whole total.
      let partial = !measures.total.complete && measures.total_reported;
      UsageTotals {
        runs: totals.runs()?,
        input_tokens: measures.input.known(),
        output_tokens: measures.output.known(),
        total_tokens: (measures.total.complete || partial).then_some(measures.total.value),
        cost_usd: measures.cost.known(),
        model_calls: measures.calls,
        tokens_partial: Some(partial),
      }
    };

    let mut models: Vec<_> = models.into_iter().collect();
    models.sort_by(|a, b| Measures::largest_first(&a.1, &b.1));
    let models = models
      .into_iter()
      .map(|((provider, model), measures)| UsageModel {
        provider,
        model,
        input_tokens: measures.input.known(),
        output_tokens: measures.output.known(),
        total_tokens: measures.total.known(),
        cost_usd: measures.cost.known(),
        model_calls: measures.calls,
        cached_tokens: measures.cached.known(),
      })
      .collect();

    let mut routines: Vec<_> = routines.into_iter().collect();
    routines.sort_by(|a, b| {
      a.0
        .is_none()
        .cmp(&b.0.is_none())
        .then(Measures::largest_first(&a.1.0.measures, &b.1.0.measures))
        .then(a.0.cmp(&b.0))
    });
    let routines = routines
      .into_iter()
      .map(|(id, (group, named))| {
        let (name, bot_name) = named.map(|named| (named.name, named.bot)).unzip();
        Ok(UsageRoutine {
          id: id.map(|id| id.to_string()),
          name,
          bot_name: bot_name.filter(|name| !name.is_empty()),
          runs: group.runs()?,
          input_tokens: group.measures.input.known(),
          output_tokens: group.measures.output.known(),
          total_tokens: group.measures.total.known(),
          cost_usd: group.measures.cost.known(),
          model_calls: group.measures.calls,
        })
      })
      .collect::<Result<_>>()?;

    let first = since.or_else(|| days.keys().next().copied()).unwrap_or(today);
    let monthly = query.range == UsageRange::All && (today - first).get_days() > DAILY_HISTORY_DAYS;
    let mut buckets: Vec<(Date, Measures)> = Vec::new();
    // Every day or month in the range gets a point, so quiet stretches show as gaps.
    if !days.is_empty() {
      let mut day = first;
      while day <= today {
        let bucket = if monthly { day.first_of_month() } else { day };
        let measures = days.get(&day).copied().unwrap_or_default();
        match buckets.last_mut() {
          Some((last, sum)) if *last == bucket => sum.add(&measures),
          _ => buckets.push((bucket, measures)),
        }
        day = day.tomorrow()?;
      }
    }
    let over_time = buckets
      .into_iter()
      .map(|(bucket, measures)| measures.point(bucket.to_string()))
      .collect();

    let mut bots: Vec<_> = bots.into_iter().collect();
    bots.sort_by(|a, b| Measures::largest_first(&a.1.0.measures, &b.1.0.measures).then(a.0.cmp(&b.0)));
    let bots = bots
      .into_iter()
      .map(|(id, (group, name))| {
        Ok(UsageBot {
          id: id.to_string(),
          deleted: name.is_none(),
          name,
          runs: group.runs()?,
          input_tokens: group.measures.input.known(),
          output_tokens: group.measures.output.known(),
          total_tokens: group.measures.total.known(),
          cost_usd: group.measures.cost.known(),
          model_calls: group.measures.calls,
        })
      })
      .collect::<Result<_>>()?;

    let mut options: Vec<_> = options.into_iter().collect();
    options.sort_by(|a, b| Measures::largest_first(&a.1, &b.1));
    let model_options = options
      .into_iter()
      .map(|((provider, model), _)| UsageModelOption { provider, model })
      .collect();

    Ok(UsageBreakdown {
      range: query.range,
      bots,
      model_options,
      totals,
      models,
      routines,
      over_time_unit: if monthly { UsageTimeUnit::Month } else { UsageTimeUnit::Day },
      over_time,
    })
  }
}
