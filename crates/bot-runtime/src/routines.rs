use croner::{
  Cron,
  parser::{CronParser, FixedTimeRule, Seconds, Year},
};
use jiff::{Timestamp, tz::TimeZone};

use crate::{BotId, Error, MessageId, PersonId, Result, RoutineId, RunFailure, RunId, RunStatus, SpaceId, ThreadId};

/// When a routine fires: one or more cron patterns of minute granularity, evaluated in one IANA time zone.
///
/// Built once from text by [`Schedule::new`], which refuses anything it cannot evaluate, so a `Schedule` always answers
/// [`Schedule::next_after`]. Every pattern is a fixed-time job for daylight saving time: a local time that does not exist fires at
/// the first valid instant after it, and a local time that happens twice fires once, at its first instant.
#[derive(Clone, Debug)]
pub struct Schedule {
  crons: Vec<Cron>,
  zone: TimeZone,
  zone_name: String,
}

impl Schedule {
  /// Parses the cron patterns `crons` and the IANA time zone `zone`.
  ///
  /// # Errors
  ///
  /// - [`Error::ScheduleEmpty`] when `crons` holds no pattern.
  /// - [`Error::ScheduleZone`] when the time zone database does not know `zone`.
  /// - [`Error::ScheduleSeconds`] when a pattern has a seconds field: schedules have minute granularity.
  /// - [`Error::ScheduleCron`] when the cron parser refuses a pattern.
  pub fn new<I, S>(crons: I, zone: &str) -> Result<Self>
  where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
  {
    let tz = TimeZone::get(zone).map_err(|source| Error::ScheduleZone {
      zone: zone.to_owned(),
      source,
    })?;
    let parser = CronParser::builder()
      .seconds(Seconds::Disallowed)
      .year(Year::Disallowed)
      .fixed_time_rule(FixedTimeRule::All)
      .build();
    let crons = crons
      .into_iter()
      .map(|text| {
        let text = text.as_ref();
        if text.split_whitespace().count() > 5 {
          return Err(Error::ScheduleSeconds { cron: text.to_owned() });
        }
        parser.parse(text).map_err(|source| Error::ScheduleCron {
          cron: text.to_owned(),
          source,
        })
      })
      .collect::<Result<Vec<_>>>()?;
    if crons.is_empty() {
      return Err(Error::ScheduleEmpty);
    }
    Ok(Self {
      crons,
      zone: tz,
      zone_name: zone.to_owned(),
    })
  }

  /// The cron patterns, as given.
  pub fn crons(&self) -> impl Iterator<Item = &str> {
    self.crons.iter().map(Cron::as_str)
  }

  /// The IANA time zone the patterns are evaluated in, as given.
  pub fn zone(&self) -> &str {
    &self.zone_name
  }

  /// The earliest slot of any pattern strictly after `after`, evaluated in the schedule's zone.
  ///
  /// # Errors
  ///
  /// [`Error::ScheduleNext`] when a pattern names no instant the cron search reaches, such as February 30.
  pub fn next_after(&self, after: Timestamp) -> Result<Timestamp> {
    let start = after.to_zoned_datetime(self.zone.clone());
    let mut earliest: Option<Timestamp> = None;
    for cron in &self.crons {
      let next = cron
        .find_next_occurrence(&start, false)
        .map_err(|source| Error::ScheduleNext {
          cron: cron.as_str().to_owned(),
          source,
        })?
        .timestamp();
      earliest = Some(earliest.map_or(next, |found| found.min(next)));
    }
    earliest.ok_or(Error::ScheduleEmpty)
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
  pub status: RunStatus,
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
    assert_eq!(
      schedule.next_after(at("2027-01-01T00:00:00Z")).expect("next"),
      at("2027-01-01T08:00:00Z")
    );
  }

  #[test]
  fn a_berlin_time_skipped_by_spring_forward_fires_when_the_gap_ends() {
    let schedule = Schedule::new(["30 2 * * *"], "Europe/Berlin").expect("schedule");
    assert_eq!(
      schedule.next_after(at("2027-03-27T23:00:00Z")).expect("next"),
      at("2027-03-28T01:00:00Z")
    );
  }

  #[test]
  fn a_berlin_time_repeated_by_fall_back_fires_once() {
    let schedule = Schedule::new(["30 2 * * *"], "Europe/Berlin").expect("schedule");
    let first = schedule.next_after(at("2027-10-30T22:00:00Z")).expect("first");
    assert_eq!(
      [first, schedule.next_after(first).expect("second")],
      [at("2027-10-31T00:30:00Z"), at("2027-11-01T01:30:00Z")]
    );
  }

  #[test]
  fn a_new_york_time_skipped_by_spring_forward_fires_when_the_gap_ends() {
    let schedule = Schedule::new(["30 2 * * *"], "America/New_York").expect("schedule");
    assert_eq!(
      schedule.next_after(at("2027-03-14T05:00:00Z")).expect("next"),
      at("2027-03-14T07:00:00Z")
    );
  }

  #[test]
  fn a_new_york_time_repeated_by_fall_back_fires_once() {
    let schedule = Schedule::new(["30 1 * * *"], "America/New_York").expect("schedule");
    let first = schedule.next_after(at("2027-11-07T04:00:00Z")).expect("first");
    assert_eq!(
      [first, schedule.next_after(first).expect("second")],
      [at("2027-11-07T05:30:00Z"), at("2027-11-08T06:30:00Z")]
    );
  }

  #[test]
  fn a_daily_tokyo_slot_comes_strictly_after_the_instant() {
    let schedule = Schedule::new(["0 9 * * *"], "Asia/Tokyo").expect("schedule");
    assert_eq!(
      schedule.next_after(at("2027-01-01T00:00:00Z")).expect("next"),
      at("2027-01-02T00:00:00Z")
    );
  }
}
