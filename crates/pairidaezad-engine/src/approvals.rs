//! Approvals: how much each person's bots ask before acting and the standing rules that decide single actions, in the person's account
//! copy or in a space's own copy for them, and the person's spending limit with the payments that count against it.

use deadpool_postgres::{GenericClient, Pool};
use jiff::{Span, Timestamp, civil::Time, tz::TimeZone};
use pairidaezad_storage::{
  CopyAccountApprovalMode, CopyAccountApprovalRules, DeleteApprovalRule, DeleteConfirmationsOverride, DeleteSpaceApprovalMode,
  DeleteSpaceApprovalRules, DeleteSpendingLimit, GetApprovalMode, GetApprovalsMember, GetApprovalsUser, GetConfirmationsOverride,
  GetSpendingLimit, HasApprovalModel, HasCountedPayment, InsertConfirmationsOverride, ListApprovalRules, ListRecentPayments,
  LockApprovalsMember, SpentSince, UpsertApprovalMode, UpsertApprovalRule, UpsertSpendingLimit,
};
use protocol::{
  ApprovalMode, ApprovalModeSettings, ApprovalRule, RECENT_PAYMENTS_MAX, SaveApprovalRule, SetSpendingLimit, SpaceApprovals, SpendingLimit,
  SpendingPayment, SpendingPeriod, SpendingStatus, approval_rule_effects, approval_rule_key,
};
use serde_json::Value;
use uuid::Uuid;

use crate::{
  Error, Identity, Result,
  accounts::{parsed, spelled},
  ids::Named,
};

/// A copy's mode until the person sets one (rakazo `defaultAutoReviewPreference`).
const DEFAULT_MODE: ApprovalMode = ApprovalMode::Auto;

/// Which copy of the caller's approvals a call reads or writes.
#[derive(Clone, Copy, Debug)]
pub enum ApprovalsScope<'a> {
  /// The account's, which every space follows unless it has its own.
  Account,
  /// The space's own, for the caller, who must belong to it.
  Space(&'a str),
}

/// The person a copy belongs to, and the space of a space's copy.
#[derive(Clone, Copy, Debug)]
struct Owner {
  user_id: Uuid,
  space_id: Option<Uuid>,
}

/// Each person's approval mode and rules, and their spending limit and payments.
#[derive(Clone, Debug)]
pub struct Approvals {
  pool: Pool,
}

impl Approvals {
  /// Approvals in the database behind `pool`, without accessing it.
  pub(crate) fn new(pool: Pool) -> Self {
    Self { pool }
  }

  /// The copy `scope` names: the caller's account, or a space they belong to. Writes hold the caller's place in the space until their
  /// transaction ends, so an override change never replaces the copy under them.
  async fn owner(client: &impl GenericClient, caller: &Identity, scope: ApprovalsScope<'_>, write: bool) -> Result<Owner> {
    match scope {
      ApprovalsScope::Account => {
        let row = GetApprovalsUser::builder()
          .issuer(&caller.issuer)
          .subject(&caller.subject)
          .build()
          .query_opt(client)
          .await?
          .ok_or(Error::NotFound)?;
        Ok(Owner {
          user_id: row.id,
          space_id: None,
        })
      }
      ApprovalsScope::Space(space) => {
        let space_id: Uuid = space.named()?;
        let user_id = if write {
          LockApprovalsMember::builder()
            .issuer(&caller.issuer)
            .subject(&caller.subject)
            .space_id(space_id)
            .build()
            .query_opt(client)
            .await?
            .map(|row| row.id)
        } else {
          GetApprovalsMember::builder()
            .issuer(&caller.issuer)
            .subject(&caller.subject)
            .space_id(space_id)
            .build()
            .query_opt(client)
            .await?
            .map(|row| row.id)
        };
        Ok(Owner {
          user_id: user_id.ok_or(Error::NotFound)?,
          space_id: Some(space_id),
        })
      }
    }
  }

  /// The mode of `owner`'s copy and whether an approval model is set where it applies.
  async fn mode_of(client: &impl GenericClient, owner: Owner) -> Result<ApprovalModeSettings> {
    let stored = GetApprovalMode::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_opt(client)
      .await?;
    let checker = HasApprovalModel::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_one(client)
      .await?;
    Ok(ApprovalModeSettings {
      mode: stored.map(|row| parsed(row.mode)).transpose()?.unwrap_or(DEFAULT_MODE),
      checker_available: checker.available,
    })
  }

  /// The mode of the copy `scope` names.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn mode(&self, caller: &Identity, scope: ApprovalsScope<'_>) -> Result<ApprovalModeSettings> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, scope, false).await?;
    Self::mode_of(&client, owner).await
  }

  /// Sets the mode of the copy `scope` names and answers it.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn set_mode(&self, caller: &Identity, scope: ApprovalsScope<'_>, mode: ApprovalMode) -> Result<ApprovalModeSettings> {
    let mode = spelled(mode)?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, scope, true).await?;
    UpsertApprovalMode::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .mode(&mode)
      .build()
      .query_one(&transaction)
      .await?;
    let settings = Self::mode_of(&transaction, owner).await?;
    transaction.commit().await?;
    Ok(settings)
  }

  /// A stored rule as answered, with the effects a person can switch it to.
  fn rule_of(id: Uuid, effect: String, match_kind: String, match_value: String, created_at: Timestamp) -> Result<ApprovalRule> {
    let match_kind = parsed(match_kind)?;
    Ok(ApprovalRule {
      id: id.to_string(),
      effect: parsed(effect)?,
      effects: approval_rule_effects(match_kind, &match_value),
      match_kind,
      match_value,
      created_at: created_at.to_string(),
    })
  }

  /// The rules of the copy `scope` names, oldest first.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn rules(&self, caller: &Identity, scope: ApprovalsScope<'_>) -> Result<Vec<ApprovalRule>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, scope, false).await?;
    ListApprovalRules::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&client)
      .await?
      .into_iter()
      .map(|row| Self::rule_of(row.id, row.effect, row.match_kind, row.match_value, row.created_at))
      .collect()
  }

  /// Saves `request` in the copy `scope` names in place of any rule on the same match, and answers it: the same rule when nothing
  /// changed, else a new one.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn save_rule(&self, caller: &Identity, scope: ApprovalsScope<'_>, request: &SaveApprovalRule) -> Result<ApprovalRule> {
    let effect = spelled(request.effect)?;
    let match_kind = spelled(request.match_kind)?;
    let match_key = approval_rule_key(request.match_kind, &request.match_value);
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, scope, true).await?;
    let row = UpsertApprovalRule::builder()
      .id(Uuid::now_v7())
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .effect(&effect)
      .match_kind(&match_kind)
      .match_value(&request.match_value)
      .match_key(&match_key)
      .build()
      .query_one(&transaction)
      .await?;
    transaction.commit().await?;
    Self::rule_of(row.id, row.effect, row.match_kind, row.match_value, row.created_at)
  }

  /// Removes the rule `id` from the copy `scope` names.
  ///
  /// # Errors
  /// Returns not found for a rule that is not in that copy of the caller's, or a database error.
  pub async fn remove_rule(&self, caller: &Identity, scope: ApprovalsScope<'_>, id: &str) -> Result<()> {
    let id: Uuid = id.named()?;
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, scope, true).await?;
    let deleted = DeleteApprovalRule::builder()
      .id(id)
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&transaction)
      .await?;
    if deleted.is_empty() {
      return Err(Error::NotFound);
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Whether the space `space` replaces the caller's account approvals with its own.
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space, or a database error.
  pub async fn space_override(&self, caller: &Identity, space: &str) -> Result<SpaceApprovals> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, ApprovalsScope::Space(space), false).await?;
    let row = GetConfirmationsOverride::builder()
      .space_id(owner.space_id.ok_or(Error::NotFound)?)
      .user_id(owner.user_id)
      .build()
      .query_one(&client)
      .await?;
    Ok(SpaceApprovals {
      overridden: row.overridden,
    })
  }

  /// Makes the space `space` use its own approvals for the caller, starting from their account's, or follow the account's again and
  /// forget its own (rakazo `setSpaceSettingOverride` for `confirmations`). Setting what is already set changes nothing.
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space, or a database error.
  pub async fn set_space_override(&self, caller: &Identity, space: &str, overridden: bool) -> Result<()> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, ApprovalsScope::Space(space), true).await?;
    let space_id = owner.space_id.ok_or(Error::NotFound)?;
    let current = GetConfirmationsOverride::builder()
      .space_id(space_id)
      .user_id(owner.user_id)
      .build()
      .query_one(&transaction)
      .await?;
    if current.overridden == overridden {
      return Ok(());
    }
    DeleteSpaceApprovalRules::builder()
      .space_id(space_id)
      .user_id(owner.user_id)
      .build()
      .query_many(&transaction)
      .await?;
    DeleteSpaceApprovalMode::builder()
      .space_id(space_id)
      .user_id(owner.user_id)
      .build()
      .query_many(&transaction)
      .await?;
    if overridden {
      CopyAccountApprovalRules::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
      CopyAccountApprovalMode::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
      InsertConfirmationsOverride::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
    } else {
      DeleteConfirmationsOverride::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// When the current period of a limit that resets each `period` began: midnight today, Monday's midnight or the first of the month in
  /// `zone`, or `starts_at` for a limit that never resets (rakazo `spendingPeriodStart`).
  fn period_start(period: SpendingPeriod, starts_at: Timestamp, zone: &TimeZone, now: Timestamp) -> Result<Timestamp> {
    let today = zone.to_datetime(now).date();
    let first = match period {
      SpendingPeriod::None => return Ok(starts_at),
      SpendingPeriod::Day => today,
      SpendingPeriod::Week => today.checked_sub(Span::new().days(today.weekday().to_monday_zero_offset()))?,
      SpendingPeriod::Month => today.first_of_month(),
    };
    Ok(zone.to_ambiguous_timestamp(first.to_datetime(Time::midnight())).compatible()?)
  }

  /// The caller's spending limit and what counts against it now. It shows once a limit is set or a bot has paid.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database or stored-data error.
  pub async fn spending(&self, caller: &Identity) -> Result<SpendingStatus> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, ApprovalsScope::Account, false).await?;
    Self::spending_of(&client, owner.user_id, Timestamp::now()).await
  }

  async fn spending_of(client: &impl GenericClient, user_id: Uuid, now: Timestamp) -> Result<SpendingStatus> {
    let Some(row) = GetSpendingLimit::builder().user_id(user_id).build().query_opt(client).await? else {
      let paid = HasCountedPayment::builder().user_id(user_id).build().query_one(client).await?;
      return Ok(SpendingStatus {
        limit: None,
        spent: 0,
        shown: paid.paid,
      });
    };
    let limit = SpendingLimit {
      amount: u64::try_from(row.amount)?,
      currency: parsed(row.currency.clone())?,
      period: parsed(row.period)?,
    };
    let zone = match row.timezone {
      Some(zone) => TimeZone::get(&zone).map_err(|source| Error::UnknownTimeZone { zone, source })?,
      None => TimeZone::UTC,
    };
    let since = Self::period_start(limit.period, row.starts_at, &zone, now)?;
    let spent = SpentSince::builder()
      .user_id(user_id)
      .currency(&row.currency)
      .since(&since)
      .build()
      .query_one(client)
      .await?;
    Ok(SpendingStatus {
      limit: Some(limit),
      spent: u64::try_from(spent.spent)?,
      shown: true,
    })
  }

  /// Sets or removes the caller's spending limit, as `request` holds, and answers the status after it.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database or stored-data error.
  pub async fn set_spending_limit(&self, caller: &Identity, request: &SetSpendingLimit) -> Result<SpendingStatus> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, ApprovalsScope::Account, true).await?;
    match &request.limit {
      Some(limit) => {
        let currency = spelled(limit.currency)?;
        let period = spelled(limit.period)?;
        UpsertSpendingLimit::builder()
          .user_id(owner.user_id)
          .amount(i64::try_from(limit.amount)?)
          .currency(&currency)
          .period(&period)
          .build()
          .query_one(&transaction)
          .await?;
      }
      None => {
        DeleteSpendingLimit::builder()
          .user_id(owner.user_id)
          .build()
          .query_many(&transaction)
          .await?;
      }
    }
    let status = Self::spending_of(&transaction, owner.user_id, Timestamp::now()).await?;
    transaction.commit().await?;
    Ok(status)
  }

  /// The caller's latest payments that count, newest first.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, or a database error.
  pub async fn payments(&self, caller: &Identity) -> Result<Vec<SpendingPayment>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, ApprovalsScope::Account, false).await?;
    ListRecentPayments::builder()
      .user_id(owner.user_id)
      .take(RECENT_PAYMENTS_MAX.into())
      .build()
      .query_many(&client)
      .await?
      .into_iter()
      .map(|row| {
        Ok(SpendingPayment {
          id: row.id.to_string(),
          site: row.site,
          amount: u64::try_from(row.amount)?,
          currency: row.currency,
          bot_name: row
            .bot_definition
            .as_ref()
            .and_then(|definition| definition.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned),
          created_at: row.created_at.to_string(),
        })
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use jiff::{Timestamp, tz::TimeZone};
  use protocol::SpendingPeriod;

  use super::Approvals;

  fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
  }

  #[test]
  fn a_period_starts_at_midnight_in_the_persons_zone() {
    let auckland = TimeZone::get("Pacific/Auckland").unwrap();
    let set = at("2026-01-01T00:00:00Z");
    // Thursday 2026-12-17 08:00 in Auckland.
    let now = at("2026-12-16T19:00:00Z");
    let start = |period| Approvals::period_start(period, set, &auckland, now).unwrap();
    assert_eq!(start(SpendingPeriod::Day), at("2026-12-16T11:00:00Z"));
    assert_eq!(start(SpendingPeriod::Week), at("2026-12-13T11:00:00Z"));
    assert_eq!(start(SpendingPeriod::Month), at("2026-11-30T11:00:00Z"));
    assert_eq!(start(SpendingPeriod::None), set);
    assert_eq!(
      Approvals::period_start(SpendingPeriod::Week, set, &TimeZone::UTC, at("2026-12-14T00:00:00Z")).unwrap(),
      at("2026-12-14T00:00:00Z"),
      "Monday is the week's first day"
    );
  }
}
