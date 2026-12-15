use croner::{
  Cron,
  parser::{CronParser, FixedTimeRule, Seconds, Year},
};
use jiff::{
  Timestamp,
  civil::{Date, DateTime, Time},
  tz::TimeZone,
};
use protocol::RunState;

use crate::{BotId, Error, MessageId, ModelPin, PersonId, Result, RoutineId, RunFailure, RunId, SpaceId, ThreadId};

/// When a routine fires, evaluated in one IANA time zone: one or more cron patterns of minute granularity, or one local date and
/// time, once.
///
/// Built once from text by [`Schedule::new`], which refuses anything it cannot evaluate. A one-shot schedule is stored as a single
/// pattern that names its minute, hour, day, month and year (`30 15 12 12 * 2026`); [`Schedule::once`] writes it. Every pattern is a
/// fixed-time job for daylight saving time: a local time that does not exist fires at the first valid instant after it, and a local
/// time that happens twice fires once, at its first instant.
#[derive(Clone, Debug)]
pub struct Schedule {
  when: When,
  zone: TimeZone,
  zone_name: String,
}

/// What a schedule fires on.
#[derive(Clone, Debug)]
enum When {
  /// Every slot of any of these patterns.
  Recurring(Vec<Cron>),
  /// This local date and time, once; the pattern that stores it.
  Once(DateTime, String),
}

impl Schedule {
  /// Parses the cron patterns `crons` and the IANA time zone `zone`. A single pattern that names a year is a one-shot schedule.
  ///
  /// # Errors
  ///
  /// - [`Error::ScheduleEmpty`] when `crons` holds no pattern.
  /// - [`Error::ScheduleZone`] when the time zone database does not know `zone`.
  /// - [`Error::ScheduleSeconds`] when a pattern has a sixth field that names no one-shot date: schedules have minute granularity.
  /// - [`Error::ScheduleCron`] when the cron parser refuses a pattern.
  /// - [`Error::ScheduleOnceMixed`] when a one-shot pattern comes with other patterns.
  pub fn new<I, S>(crons: I, zone: &str) -> Result<Self>
  where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
  {
    let tz = Self::zone_named(zone)?;
    let texts: Vec<String> = crons.into_iter().map(|text| text.as_ref().to_owned()).collect();
    let when = match texts.as_slice() {
      [] => return Err(Error::ScheduleEmpty),
      [only] if only.split_whitespace().count() == 6 => When::Once(
        Self::dated(only).ok_or_else(|| Error::ScheduleSeconds { cron: only.clone() })?,
        only.clone(),
      ),
      _ => {
        let parser = CronParser::builder()
          .seconds(Seconds::Disallowed)
          .year(Year::Disallowed)
          .fixed_time_rule(FixedTimeRule::All)
          .build();
        let crons = texts
          .iter()
          .map(|text| match text.split_whitespace().count() {
            6 if Self::dated(text).is_some() => Err(Error::ScheduleOnceMixed { cron: text.clone() }),
            count if count > 5 => Err(Error::ScheduleSeconds { cron: text.clone() }),
            _ => parser.parse(text).map_err(|source| Error::ScheduleCron {
              cron: text.clone(),
              source,
            }),
          })
          .collect::<Result<Vec<_>>>()?;
        When::Recurring(crons)
      }
    };
    Ok(Self {
      when,
      zone: tz,
      zone_name: zone.to_owned(),
    })
  }

  /// A schedule that fires once, at the local date and time `at` in the IANA time zone `zone`.
  ///
  /// # Errors
  ///
  /// [`Error::ScheduleZone`] when the time zone database does not know `zone`.
  pub fn once(at: DateTime, zone: &str) -> Result<Self> {
    let tz = Self::zone_named(zone)?;
    let text = format!("{} {} {} {} * {}", at.minute(), at.hour(), at.day(), at.month(), at.year());
    let at = Self::dated(&text).ok_or_else(|| Error::ScheduleSeconds { cron: text.clone() })?;
    Ok(Self {
      when: When::Once(at, text),
      zone: tz,
      zone_name: zone.to_owned(),
    })
  }

  fn zone_named(zone: &str) -> Result<TimeZone> {
    TimeZone::get(zone).map_err(|source| Error::ScheduleZone {
      zone: zone.to_owned(),
      source,
    })
  }

  /// The local date and time a one-shot pattern names: its minute, hour, day and month as numbers, `*` for the day of the week, and a
  /// year. `None` for any other pattern.
  fn dated(text: &str) -> Option<DateTime> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    let [minute, hour, day, month, "*", year] = fields.as_slice() else {
      return None;
    };
    let date = Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?).ok()?;
    let time = Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()?;
    Some(date.to_datetime(time))
  }

  /// The patterns, as stored: the cron patterns, or the one pattern that names a one-shot schedule's date.
  pub fn crons(&self) -> impl Iterator<Item = &str> {
    let texts: Vec<&str> = match &self.when {
      When::Recurring(crons) => crons.iter().map(Cron::as_str).collect(),
      When::Once(_, text) => vec![text.as_str()],
    };
    texts.into_iter()
  }

  /// The IANA time zone the schedule is evaluated in, as given.
  pub fn zone(&self) -> &str {
    &self.zone_name
  }

  /// Whether the schedule fires once.
  pub fn is_once(&self) -> bool {
    matches!(self.when, When::Once(..))
  }

  /// The earliest slot strictly after `after`, evaluated in the schedule's zone; `None` once a one-shot schedule's slot has passed.
  ///
  /// # Errors
  ///
  /// - [`Error::ScheduleNext`] when a pattern names no instant the cron search reaches, such as February 30.
  /// - [`Error::ScheduleLocal`] when a one-shot date is not a time in the zone.
  pub fn next_after(&self, after: Timestamp) -> Result<Option<Timestamp>> {
    match &self.when {
      When::Once(at, text) => {
        let slot = at
          .to_zoned_datetime(self.zone.clone())
          .map_err(|source| Error::ScheduleLocal {
            cron: text.clone(),
            source,
          })?
          .timestamp();
        Ok((slot > after).then_some(slot))
      }
      When::Recurring(crons) => {
        let start = after.to_zoned_datetime(self.zone.clone());
        let mut earliest: Option<Timestamp> = None;
        for cron in crons {
          let next = cron
            .find_next_occurrence(&start, false)
            .map_err(|source| Error::ScheduleNext {
              cron: cron.as_str().to_owned(),
              source,
            })?
            .timestamp();
          earliest = Some(earliest.map_or(next, |found| found.min(next)));
        }
        earliest.map(Some).ok_or(Error::ScheduleEmpty)
      }
    }
  }
}

/// A bot's routine: an instruction the bot runs on a schedule, as the person who created it, in one thread.
#[derive(Clone, Debug)]
pub struct Routine {
  /// The routine.
  pub id: RoutineId,
  /// The space of its bot and thread.
  pub space: SpaceId,
  /// The bot that runs it.
  pub bot: BotId,
  /// The thread its runs reply in: the bot's own, or the group it was made in.
  pub thread: ThreadId,
  /// The person who created it, whose models and keys its runs use.
  pub creator: PersonId,
  /// Its name.
  pub name: String,
  /// What the bot is told to do on each fire, opened.
  pub instruction: String,
  /// When it fires.
  pub schedule: Schedule,
  /// Whether it fires.
  pub active: bool,
  /// Its next slot; `None` while it is not active.
  pub next_run_at: Option<Timestamp>,
  /// Its last slot that fired; `None` before its first fire.
  pub last_run_at: Option<Timestamp>,
  /// How many of its fires failed in a row.
  pub failures: u32,
  /// When it was paused after failing; `None` while it is not paused.
  pub paused_at: Option<Timestamp>,
  /// Its revision, which every update raises.
  pub revision: u64,
  /// The model its runs use instead of their bot's, with its thinking level; `None` follows the bot.
  pub model: Option<ModelPin>,
}

/// What a person sets on a routine they create or edit.
#[derive(Clone, Debug)]
pub struct RoutineDraft {
  /// Its name.
  pub name: String,
  /// What the bot is told to do on each fire.
  pub instruction: String,
  /// When it fires.
  pub schedule: Schedule,
  /// Whether it fires.
  pub active: bool,
  /// The model its runs use instead of their bot's; `None` follows the bot.
  pub model: Option<ModelPin>,
}

/// A due routine a worker claimed, with the slot it fires for.
#[derive(Clone, Debug)]
pub struct Fire {
  /// The routine.
  pub routine: Routine,
  /// The slot: the `next_run_at` the claim compared against.
  pub slot: Timestamp,
}

/// One run of a routine, as its history shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineRun {
  /// The run.
  pub run: RunId,
  /// Its status.
  pub status: RunState,
  /// Why it failed last, while it has failed.
  pub failure: Option<RunFailure>,
  /// The slot it fired for; `None` for a run started by hand.
  pub slot: Option<Timestamp>,
  /// Whether it fired after its slot had passed, as after downtime.
  pub late: bool,
  /// The first message it wrote; `None` before it wrote one.
  pub first_message: Option<MessageId>,
}

#[cfg(test)]
mod tests {
  use super::*;

  fn at(text: &str) -> Timestamp {
    text.parse().expect("timestamp")
  }

  fn next(schedule: &Schedule, after: Timestamp) -> Timestamp {
    schedule.next_after(after).expect("next").expect("a slot")
  }

  #[test]
  fn an_unknown_zone_is_refused_with_its_name() {
    let refused = Schedule::new(["0 9 * * *"], "Mars/Olympus").expect_err("refused");
    assert!(matches!(refused, Error::ScheduleZone { zone, .. } if zone == "Mars/Olympus"));
  }

  #[test]
  fn an_empty_pattern_list_is_refused() {
    let refused = Schedule::new(Vec::<&str>::new(), "UTC").expect_err("refused");
    assert!(matches!(refused, Error::ScheduleEmpty));
  }

  #[test]
  fn a_pattern_with_seconds_is_refused_with_its_text() {
    let refused = Schedule::new(["0 0 9 * * *"], "UTC").expect_err("refused");
    assert!(matches!(refused, Error::ScheduleSeconds { cron } if cron == "0 0 9 * * *"));
  }

  #[test]
  fn a_malformed_pattern_is_refused_with_its_text() {
    let refused = Schedule::new(["61 9 * * *"], "UTC").expect_err("refused");
    assert!(matches!(refused, Error::ScheduleCron { cron, .. } if cron == "61 9 * * *"));
  }

  #[test]
  fn the_next_slot_is_the_earliest_of_every_pattern() {
    let schedule = Schedule::new(["0 9 * * *", "0 8 * * *"], "UTC").expect("schedule");
    assert_eq!(next(&schedule, at("2027-01-01T00:00:00Z")), at("2027-01-01T08:00:00Z"));
  }

  #[test]
  fn a_berlin_time_skipped_by_spring_forward_fires_when_the_gap_ends() {
    let schedule = Schedule::new(["30 2 * * *"], "Europe/Berlin").expect("schedule");
    assert_eq!(next(&schedule, at("2027-03-27T23:00:00Z")), at("2027-03-28T01:00:00Z"));
  }

  #[test]
  fn a_berlin_time_repeated_by_fall_back_fires_once() {
    let schedule = Schedule::new(["30 2 * * *"], "Europe/Berlin").expect("schedule");
    let first = next(&schedule, at("2027-10-30T22:00:00Z"));
    assert_eq!(
      [first, next(&schedule, first)],
      [at("2027-10-31T00:30:00Z"), at("2027-11-01T01:30:00Z")]
    );
  }

  #[test]
  fn a_new_york_time_skipped_by_spring_forward_fires_when_the_gap_ends() {
    let schedule = Schedule::new(["30 2 * * *"], "America/New_York").expect("schedule");
    assert_eq!(next(&schedule, at("2027-03-14T05:00:00Z")), at("2027-03-14T07:00:00Z"));
  }

  #[test]
  fn a_new_york_time_repeated_by_fall_back_fires_once() {
    let schedule = Schedule::new(["30 1 * * *"], "America/New_York").expect("schedule");
    let first = next(&schedule, at("2027-11-07T04:00:00Z"));
    assert_eq!(
      [first, next(&schedule, first)],
      [at("2027-11-07T05:30:00Z"), at("2027-11-08T06:30:00Z")]
    );
  }

  #[test]
  fn a_daily_tokyo_slot_comes_strictly_after_the_instant() {
    let schedule = Schedule::new(["0 9 * * *"], "Asia/Tokyo").expect("schedule");
    assert_eq!(next(&schedule, at("2027-01-01T00:00:00Z")), at("2027-01-02T00:00:00Z"));
  }

  #[test]
  fn a_one_shot_fires_at_its_local_time_in_its_zone() {
    let schedule = Schedule::once("2027-06-01T15:30".parse().expect("datetime"), "Europe/Berlin").expect("schedule");
    assert_eq!(next(&schedule, at("2027-01-01T00:00:00Z")), at("2027-06-01T13:30:00Z"));
  }

  #[test]
  fn a_one_shot_has_no_slot_once_it_passed() {
    let schedule = Schedule::once("2027-06-01T15:30".parse().expect("datetime"), "UTC").expect("schedule");
    assert_eq!(schedule.next_after(at("2027-06-01T15:30:00Z")).expect("next"), None);
  }

  #[test]
  fn a_one_shot_reads_back_from_its_stored_pattern() {
    let written = Schedule::once("2027-06-01T15:30".parse().expect("datetime"), "UTC").expect("schedule");
    let read = Schedule::new(written.crons(), "UTC").expect("schedule");
    assert!(read.is_once() && read.crons().eq(written.crons()));
  }

  #[test]
  fn a_one_shot_with_other_patterns_is_refused_with_its_text() {
    let refused = Schedule::new(["0 9 * * *", "30 15 1 6 * 2027"], "UTC").expect_err("refused");
    assert!(matches!(refused, Error::ScheduleOnceMixed { cron } if cron == "30 15 1 6 * 2027"));
  }
}
