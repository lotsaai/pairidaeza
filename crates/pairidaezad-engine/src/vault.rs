//! Vault: each person's logins, cards, contacts, API keys and command variables, in their account's vault, which every space they
//! belong to uses unless it has its own, or in a space's own vault for them. Each value is sealed under the user's keyring in the
//! account's vault and under the space's keyring in a space's, bound to its item and owner, and opened only for its owner.

use std::collections::{HashMap, HashSet};

use deadpool_postgres::{GenericClient, Pool};
use jiff::Timestamp;
use pairidaeza_cipher::{ContentCipher, EntityKind, FieldName, FieldSpec, JsonEncoded, Keyring, Location};
use pairidaezad_storage::{
  DeleteSpaceVaultItems, DeleteVaultItem, DeleteVaultItemBots, DeleteVaultOverride, GetVaultItem, GetVaultItemRow, GetVaultMember,
  GetVaultOverride, GetVaultUser, InsertVaultItem, InsertVaultItemBots, InsertVaultOverride, ListChoosableVaultBots, ListSealedVaultItems,
  ListVaultItemBots, ListVaultItems, ListVaultItemsRow, ListVaultNames, LockVaultUser, ResealVaultItem, UpdateVaultItem,
};
use protocol::{
  SaveVaultItem, SpaceVault, VAULT_ITEM_LIMIT, VaultAuth, VaultImport, VaultImportReason, VaultImportResult, VaultItem, VaultLogin,
  VaultPolicy, VaultPreview, VaultValue, check_vault_destination, command_variable, vault_import_login, vault_import_origin,
  vault_login_valid, vault_policy_allowed,
};
use serde_json::{Value, from_value, to_value};
use unicode_normalization::UnicodeNormalization;
use url::Url;
use uuid::Uuid;

use crate::{
  Error, Identity, Result,
  accounts::{parsed, spelled},
  ids::Named,
};

/// An item's sealed value, as the authenticated data names it.
static VALUE: FieldSpec = FieldSpec::new(EntityKind::from_static("vault_item"), FieldName::from_static("value"));

/// An item's value as its sealed plaintext: its JSON.
type SealedValue = JsonEncoded<VaultValue>;

/// How many values one page of resealing reads.
const PAGE: i64 = 500;

/// Which of the caller's vaults a call reads or writes.
#[derive(Clone, Copy, Debug)]
pub enum VaultScope<'a> {
  /// The account's, which every space the caller belongs to uses unless it has its own.
  Account,
  /// The space's own, for the caller, who must belong to it.
  Space(&'a str),
}

/// The person a vault belongs to, and the space of a space's vault.
#[derive(Clone, Copy, Debug)]
struct Owner {
  user_id: Uuid,
  space_id: Option<Uuid>,
}

/// Where an item's value is stored, which is what it is sealed to: the item `id` of its owner, under the owner's keyring in the account's
/// vault and the space's in a space's, each as its text.
struct ItemRow {
  keyring: String,
  space: bool,
  user_id: String,
  id: String,
}

impl ItemRow {
  /// The row of the item `id` in `owner`'s vault.
  fn new(owner: Owner, id: Uuid) -> Self {
    Self {
      keyring: owner.space_id.unwrap_or(owner.user_id).to_string(),
      space: owner.space_id.is_some(),
      user_id: owner.user_id.to_string(),
      id: id.to_string(),
    }
  }

  /// Where the item's value is stored.
  fn value(&self) -> Location<'_> {
    Location {
      keyring: if self.space {
        Keyring::Space(&self.keyring)
      } else {
        Keyring::User(&self.keyring)
      },
      field: &VALUE,
      row_id: &self.id,
      owner: &self.user_id,
    }
  }
}

/// A stored item, as either of the queries that read one answers it.
struct Stored {
  id: Uuid,
  name: String,
  origin: String,
  auth: Value,
  title: String,
  note: String,
  policy: String,
  all_bots: bool,
  also_on: Vec<String>,
  value: Vec<u8>,
  created_at: Timestamp,
  updated_at: Timestamp,
}

impl From<ListVaultItemsRow> for Stored {
  fn from(row: ListVaultItemsRow) -> Self {
    Self {
      id: row.id,
      name: row.name,
      origin: row.origin,
      auth: row.auth,
      title: row.title,
      note: row.note,
      policy: row.policy,
      all_bots: row.all_bots,
      also_on: row.also_on,
      value: row.value,
      created_at: row.created_at,
      updated_at: row.updated_at,
    }
  }
}

impl From<GetVaultItemRow> for Stored {
  fn from(row: GetVaultItemRow) -> Self {
    Self {
      id: row.id,
      name: row.name,
      origin: row.origin,
      auth: row.auth,
      title: row.title,
      note: row.note,
      policy: row.policy,
      all_bots: row.all_bots,
      also_on: row.also_on,
      value: row.value,
      created_at: row.created_at,
      updated_at: row.updated_at,
    }
  }
}

impl Stored {
  /// How it authenticates, or none when its stored settings no longer read as a destination that can be saved: such an item can only be
  /// removed.
  fn auth(&self) -> Option<VaultAuth> {
    from_value::<VaultAuth>(self.auth.clone())
      .ok()
      .filter(|auth| check_vault_destination(&self.name, &self.origin, auth).is_ok())
  }
}

/// What a list shows of a value: a login's first visible field and whether it has a key, a card's summary, or a contact; nothing for
/// a value that is the secret itself (rakazo `itemPreview`).
fn preview(value: &VaultValue) -> Option<VaultPreview> {
  match value {
    VaultValue::Login(login) => Some(VaultPreview {
      username: login.username().map(str::to_owned),
      otp: login.has_key().then_some(true),
      ..VaultPreview::default()
    }),
    VaultValue::Card(card) => Some(VaultPreview {
      card: Some(card.card.summary()),
      ..VaultPreview::default()
    }),
    VaultValue::Contact(contact) => Some(VaultPreview {
      contact: Some(contact.contact.clone()),
      ..VaultPreview::default()
    }),
    VaultValue::Text(_) => None,
  }
}

/// The title an item shows: the one its owner gave, or one read from the item itself (rakazo `vaultItemTitle`).
fn item_title(title: &str, origin: &str, name: &str, preview: Option<&VaultPreview>) -> String {
  if !title.is_empty() {
    return title.to_owned();
  }
  if let Some(card) = preview.and_then(|preview| preview.card.as_ref()) {
    return format!("{} ·· {}", card.brand, card.last4);
  }
  if let Some(contact) = preview
    .and_then(|preview| preview.contact.as_ref())
    .and_then(|contact| contact.name.clone())
  {
    return contact;
  }
  if let Some(host) = Url::parse(origin).ok().and_then(|url| {
    url
      .host_str()
      .map(|host| url.port().map_or_else(|| host.to_owned(), |port| format!("{host}:{port}")))
  }) {
    return host.strip_prefix("www.").map_or_else(|| host.clone(), str::to_owned);
  }
  name.to_owned()
}

/// A free handle for a new item, from its title: "Home" becomes home, a second "Home" home-2. A title with no letters to use falls back
/// to the item's kind (rakazo `newVaultItemName`).
fn new_item_name(taken: &HashSet<String>, base: &str, kind: &str) -> String {
  let lowered = base.nfkd().collect::<String>().to_lowercase();
  let mut slug = String::with_capacity(lowered.len());
  for c in lowered.chars() {
    if c.is_ascii_lowercase() || c.is_ascii_digit() {
      slug.push(c);
    } else if !slug.ends_with('-') {
      slug.push('-');
    }
  }
  let slug = slug.trim_start_matches(|c: char| !c.is_ascii_lowercase());
  let slug = slug.strip_suffix('-').unwrap_or(slug);
  let slug: String = slug.chars().take(56).collect();
  let stem = if slug.is_empty() { kind.to_owned() } else { slug };
  if !taken.contains(&stem) {
    return stem;
  }
  (2_u32..)
    .map(|suffix| format!("{stem}-{suffix}"))
    .find(|candidate| !taken.contains(candidate))
    .unwrap_or(stem)
}

/// Which bots a save leaves an item to: every bot, the bots given, or as they are (rakazo `saveItemBots`).
enum BotChoice {
  /// Every bot, the choice forgotten.
  All,
  /// Only these bots.
  Chosen(Vec<Uuid>),
  /// As they are.
  Unchanged,
}

/// Each person's vault items, sealed under their keyring or their space's.
#[derive(Clone, Debug)]
pub struct Vault {
  pool: Pool,
  cipher: ContentCipher,
}

impl Vault {
  /// Vault items in the database behind `pool`, sealed with `cipher`, without accessing either.
  pub(crate) fn new(pool: Pool, cipher: ContentCipher) -> Self {
    Self { pool, cipher }
  }

  /// The vault `scope` names: the caller's account's, or their own in a space they belong to.
  async fn owner(client: &impl GenericClient, caller: &Identity, scope: VaultScope<'_>) -> Result<Owner> {
    match scope {
      VaultScope::Account => {
        let row = GetVaultUser::builder()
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
      VaultScope::Space(space) => {
        let space_id: Uuid = space.named()?;
        let row = GetVaultMember::builder()
          .issuer(&caller.issuer)
          .subject(&caller.subject)
          .space_id(space_id)
          .build()
          .query_opt(client)
          .await?
          .ok_or(Error::NotFound)?;
        Ok(Owner {
          user_id: row.id,
          space_id: Some(space_id),
        })
      }
    }
  }

  /// The vault `scope` names, held until the transaction ends so two saves never take one name or the last place: a space's only while
  /// the space uses its own vault (rakazo `assertVaultInUse`).
  async fn writable(client: &impl GenericClient, caller: &Identity, scope: VaultScope<'_>) -> Result<Owner> {
    let owner = Self::owner(client, caller, scope).await?;
    LockVaultUser::builder().user_id(owner.user_id).build().query_one(client).await?;
    if let Some(space_id) = owner.space_id {
      let used = GetVaultOverride::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_one(client)
        .await?;
      if !used.overridden {
        return Err(Error::VaultNotInUse);
      }
    }
    Ok(owner)
  }

  /// `value`, sealed for the item `id` of `owner`.
  async fn seal(&self, owner: Owner, id: Uuid, value: VaultValue) -> Result<Vec<u8>> {
    Ok(self.cipher.seal(&ItemRow::new(owner, id).value(), &JsonEncoded::new(value)).await?)
  }

  /// The value `sealed` holds for the item `id` of `owner`.
  async fn open(&self, owner: Owner, id: Uuid, sealed: Vec<u8>) -> Result<VaultValue> {
    let opened: SealedValue = self.cipher.open(&ItemRow::new(owner, id).value(), sealed).await?;
    Ok(opened.0)
  }

  /// The item as its owner sees it, with the bots it is limited to.
  async fn item_of(&self, owner: Owner, stored: Stored, chosen: Vec<String>) -> Result<VaultItem> {
    let auth = stored.auth();
    let preview = match &auth {
      Some(VaultAuth::Login | VaultAuth::Card | VaultAuth::Contact) => match self.open(owner, stored.id, stored.value).await {
        Ok(value) => preview(&value),
        // A value that can't be read shows no preview, so the list still reads and the item can be removed.
        Err(error) => {
          tracing::warn!(item = %stored.id, %error, "vault item could not be read for its preview");
          None
        }
      },
      _ => None,
    };
    let title = item_title(&stored.title, &stored.origin, &stored.name, preview.as_ref());
    let login = matches!(auth, Some(VaultAuth::Login));
    Ok(VaultItem {
      title,
      note: stored.note,
      preview,
      policy: parsed(stored.policy)?,
      bot_ids: if stored.all_bots { Vec::new() } else { chosen },
      all_bots: stored.all_bots,
      also_on: login.then_some(stored.also_on),
      created_at: stored.created_at.to_string(),
      updated_at: stored.updated_at.to_string(),
      auth,
      name: stored.name,
      origin: stored.origin,
    })
  }

  /// The bots each of `ids` is chosen for.
  async fn chosen(client: &impl GenericClient, ids: &[Uuid]) -> Result<HashMap<Uuid, Vec<String>>> {
    let mut chosen: HashMap<Uuid, Vec<String>> = HashMap::new();
    for row in ListVaultItemBots::builder().item_ids(ids).build().query_many(client).await? {
      chosen.entry(row.item_id).or_default().push(row.bot_id.to_string());
    }
    Ok(chosen)
  }

  /// The items of the vault `scope` names, by name, with titles and previews, never a value (rakazo `listVaultItems`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, or a database or stored-data error.
  pub async fn list(&self, caller: &Identity, scope: VaultScope<'_>) -> Result<Vec<VaultItem>> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, scope).await?;
    let rows = ListVaultItems::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&client)
      .await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut chosen = Self::chosen(&client, &ids).await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
      let bots = chosen.remove(&row.id).unwrap_or_default();
      items.push(self.item_of(owner, Stored::from(row), bots).await?);
    }
    Ok(items)
  }

  /// One item of `owner`'s vault, as its owner sees it.
  async fn item_named(&self, client: &impl GenericClient, owner: Owner, name: &str) -> Result<VaultItem> {
    let row = GetVaultItem::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .name(name)
      .build()
      .query_opt(client)
      .await?
      .ok_or(Error::NotFound)?;
    let mut chosen = Self::chosen(client, &[row.id]).await?;
    let bots = chosen.remove(&row.id).unwrap_or_default();
    self.item_of(owner, Stored::from(row), bots).await
  }

  /// What `request` leaves the item's bots to, every chosen bot one the vault's items can be chosen for.
  async fn bot_choice(client: &impl GenericClient, owner: Owner, request: &SaveVaultItem) -> Result<BotChoice> {
    let ids = match (request.all_bots, &request.bot_ids) {
      (Some(true), _) => return Ok(BotChoice::All),
      (None, None) => return Ok(BotChoice::Unchanged),
      (_, ids) => ids.as_deref().unwrap_or_default(),
    };
    let mut wanted = Vec::with_capacity(ids.len());
    for id in ids {
      let id: Uuid = id.named()?;
      if !wanted.contains(&id) {
        wanted.push(id);
      }
    }
    let choosable = ListChoosableVaultBots::builder()
      .user_id(owner.user_id)
      .bot_ids(&wanted)
      .space_id(owner.space_id)
      .build()
      .query_many(client)
      .await?;
    if choosable.len() != wanted.len() {
      return Err(Error::NotFound);
    }
    Ok(BotChoice::Chosen(wanted))
  }

  /// Leaves the item `id` to the bots `choice` names.
  async fn save_bots(client: &impl GenericClient, id: Uuid, choice: BotChoice) -> Result<()> {
    if matches!(choice, BotChoice::Unchanged) {
      return Ok(());
    }
    DeleteVaultItemBots::builder().item_id(id).build().query_many(client).await?;
    if let BotChoice::Chosen(bots) = choice {
      InsertVaultItemBots::builder()
        .item_id(id)
        .bot_ids(&bots)
        .build()
        .query_many(client)
        .await?;
    }
    Ok(())
  }

  /// Saves `request` in the vault `scope` names and answers the item as saved. Without a value it changes only what it gives of a saved
  /// item; with one it saves the value, a new item taking a free name from its title (rakazo `saveVaultCredential`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, is not in the space, names an item that is not saved or a bot the item can't
  /// be chosen for; a refusal when the space uses the account's vault, the vault is full, the item would change its destination, its
  /// command variable is another's, or the item can't be used as asked; or a database, cipher or stored-data error.
  pub async fn save(&self, caller: &Identity, scope: VaultScope<'_>, request: SaveVaultItem) -> Result<VaultItem> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::writable(&transaction, caller, scope).await?;
    let existing = match &request.destination.name {
      Some(name) => GetVaultItem::builder()
        .user_id(owner.user_id)
        .space_id(owner.space_id)
        .name(name)
        .build()
        .query_opt(&transaction)
        .await?
        .map(Stored::from),
      None => None,
    };
    let bots = Self::bot_choice(&transaction, owner, &request).await?;
    let name = match (&request.value, existing) {
      (None, None) => return Err(Error::NotFound),
      (None, Some(stored)) => Self::relabel(&transaction, stored, request, bots).await?,
      (Some(_), existing) => self.store(&transaction, owner, existing, request, bots).await?,
    };
    let item = self.item_named(&transaction, owner, &name).await?;
    transaction.commit().await?;
    Ok(item)
  }

  /// Changes only what people call a saved item, when to use it, when bots may use it and a login's other sites (rakazo
  /// `relabelVaultItem`). Answers its name.
  async fn relabel(client: &impl GenericClient, stored: Stored, request: SaveVaultItem, bots: BotChoice) -> Result<String> {
    let auth = stored.auth();
    if let Some(policy) = request.policy
      && !auth.as_ref().is_some_and(|auth| vault_policy_allowed(auth, policy))
    {
      return Err(Error::VaultUnsupportedAccess);
    }
    let also_on = match request.also_on {
      Some(sites) if !sites.is_empty() && auth != Some(VaultAuth::Login) => return Err(Error::VaultUnsupportedAccess),
      Some(sites) => sites.into_iter().filter(|site| *site != stored.origin).collect(),
      None => stored.also_on,
    };
    let policy = match request.policy {
      Some(policy) => spelled(policy)?,
      None => stored.policy,
    };
    UpdateVaultItem::builder()
      .origin(&stored.origin)
      .value(&stored.value)
      .title(request.title.as_deref().unwrap_or(&stored.title))
      .note(request.note.as_deref().unwrap_or(&stored.note))
      .policy(&policy)
      .all_bots(Self::all_bots(&bots, stored.all_bots))
      .also_on(&also_on)
      .id(stored.id)
      .build()
      .query_one(client)
      .await?;
    Self::save_bots(client, stored.id, bots).await?;
    Ok(stored.name)
  }

  /// Whether every bot may use an item after a save that leaves its bots to `bots`.
  fn all_bots(bots: &BotChoice, saved: bool) -> bool {
    match bots {
      BotChoice::All => true,
      BotChoice::Chosen(_) => false,
      BotChoice::Unchanged => saved,
    }
  }

  /// Saves the value of `request`, replacing the value of `existing` or as a new item (rakazo `prepareBotSecret`). Answers its name.
  async fn store(
    &self,
    client: &impl GenericClient,
    owner: Owner,
    existing: Option<Stored>,
    request: SaveVaultItem,
    bots: BotChoice,
  ) -> Result<String> {
    let SaveVaultItem {
      destination,
      value,
      title,
      note,
      policy,
      also_on,
      ..
    } = request;
    let Some(mut value) = value else {
      return Err(Error::NotFound);
    };
    let names = ListVaultNames::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(client)
      .await?;
    let taken: HashSet<String> = names.iter().map(|row| row.name.clone()).collect();
    let name = match (&existing, destination.name) {
      (Some(stored), _) => stored.name.clone(),
      (None, Some(name)) => name,
      (None, None) => {
        let base = title
          .clone()
          .filter(|title| !title.is_empty())
          .unwrap_or_else(|| item_title("", &destination.origin, "", preview(&value).as_ref()));
        new_item_name(&taken, &base, destination.auth.kind())
      }
    };
    if check_vault_destination(&name, &destination.origin, &destination.auth).is_err() {
      return Err(Error::InvalidVaultDestination);
    }
    if let Some(policy) = policy
      && !vault_policy_allowed(&destination.auth, policy)
    {
      return Err(Error::VaultUnsupportedAccess);
    }
    match &existing {
      Some(stored) if stored.origin != destination.origin || stored.auth() != Some(destination.auth.clone()) => {
        return Err(Error::VaultDestinationChanged);
      }
      None if i64::try_from(names.len()).unwrap_or(i64::MAX) >= VAULT_ITEM_LIMIT => return Err(Error::VaultFull),
      _ => {}
    }
    if destination.auth == VaultAuth::Command {
      let variable = command_variable(&name);
      if let Some(other) = names.iter().find(|row| {
        row.name != name
          && from_value::<VaultAuth>(row.auth.clone()).is_ok_and(|auth| auth == VaultAuth::Command)
          && command_variable(&row.name) == variable
      }) {
        return Err(Error::VaultVariableTaken { name: other.name.clone() });
      }
    }
    let id = existing.as_ref().map_or_else(Uuid::now_v7, |stored| stored.id);
    // A login saved without its authenticator key keeps the saved one; an empty key removes it.
    if let VaultValue::Login(login) = &mut value {
      match (&login.otp, &existing) {
        (None, Some(stored)) => {
          if let VaultValue::Login(VaultLogin { otp: saved, .. }) = self.open(owner, id, stored.value.clone()).await? {
            login.otp = saved;
          }
        }
        (Some(otp), _) if otp.is_empty() => login.otp = None,
        _ => {}
      }
    }
    let also_on: Vec<String> = match (also_on, &existing) {
      (Some(sites), _) => sites.into_iter().filter(|site| *site != destination.origin).collect(),
      (None, Some(stored)) => stored.also_on.iter().filter(|site| **site != destination.origin).cloned().collect(),
      (None, None) => Vec::new(),
    };
    let policy = match (policy, &existing) {
      (Some(policy), _) => spelled(policy)?,
      (None, Some(stored)) => stored.policy.clone(),
      (None, None) => spelled(VaultPolicy::default())?,
    };
    let sealed = self.seal(owner, id, value).await?;
    match existing {
      Some(stored) => {
        UpdateVaultItem::builder()
          .origin(&destination.origin)
          .value(&sealed)
          .title(title.as_deref().unwrap_or(&stored.title))
          .note(note.as_deref().unwrap_or(&stored.note))
          .policy(&policy)
          .all_bots(Self::all_bots(&bots, stored.all_bots))
          .also_on(&also_on)
          .id(id)
          .build()
          .query_one(client)
          .await?;
      }
      None => {
        InsertVaultItem::builder()
          .id(id)
          .user_id(owner.user_id)
          .space_id(owner.space_id)
          .name(&name)
          .origin(&destination.origin)
          .auth(&to_value(&destination.auth)?)
          .title(title.as_deref().unwrap_or_default())
          .note(note.as_deref().unwrap_or_default())
          .policy(&policy)
          .all_bots(Self::all_bots(&bots, true))
          .also_on(&also_on)
          .value(&sealed)
          .build()
          .query_one(client)
          .await?;
      }
    }
    Self::save_bots(client, id, bots).await?;
    Ok(name)
  }

  /// The value of the item `name` in the vault `scope` names, for its owner to read (rakazo `revealBotSecret`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, is not in the space or has no such item, or a database or cipher error.
  pub async fn reveal(&self, caller: &Identity, scope: VaultScope<'_>, name: &str) -> Result<VaultValue> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, scope).await?;
    let row = GetVaultItem::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .name(name)
      .build()
      .query_opt(&client)
      .await?
      .ok_or(Error::NotFound)?;
    self.open(owner, row.id, row.value).await
  }

  /// Removes the item `name` from the vault `scope` names.
  ///
  /// # Errors
  /// Returns not found when the caller has no user record, is not in the space or has no such item, or a database error.
  pub async fn remove(&self, caller: &Identity, scope: VaultScope<'_>, name: &str) -> Result<()> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, scope).await?;
    let removed = DeleteVaultItem::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .name(name)
      .build()
      .query_many(&client)
      .await?;
    if removed.is_empty() {
      return Err(Error::NotFound);
    }
    Ok(())
  }

  /// Saves each login read from an export as a new item, one at a time: a row whose site is not HTTPS, without a password, that can't
  /// be a login, saved already for its site and username, or past a full vault is counted and left out (rakazo `importVaultLogins`).
  ///
  /// # Errors
  /// Returns not found when the caller has no user record or is not in the space, a refusal when the space uses the account's vault, or
  /// a database or cipher error.
  pub async fn import(&self, caller: &Identity, scope: VaultScope<'_>, request: &VaultImport) -> Result<VaultImportResult> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::writable(&transaction, caller, scope).await?;
    let saved = ListVaultItems::builder()
      .user_id(owner.user_id)
      .space_id(owner.space_id)
      .build()
      .query_many(&transaction)
      .await?;
    let mut taken: HashSet<String> = saved.iter().map(|row| row.name.clone()).collect();
    let mut count = i64::try_from(saved.len()).unwrap_or(i64::MAX);
    // What makes two logins one: the site, its own or one it is also on, and the username, trimmed (rakazo `vaultLoginKey`).
    let mut logins: HashSet<(String, String)> = HashSet::new();
    for row in saved {
      let stored = Stored::from(row);
      if stored.auth() != Some(VaultAuth::Login) {
        continue;
      }
      let VaultValue::Login(login) = self.open(owner, stored.id, stored.value.clone()).await? else {
        continue;
      };
      let username = login.username().unwrap_or_default().trim().to_owned();
      for site in std::iter::once(&stored.origin).chain(&stored.also_on) {
        logins.insert((site.clone(), username.clone()));
      }
    }
    let policy = spelled(VaultPolicy::default())?;
    let mut result = VaultImportResult::default();
    let mut full = false;
    for (index, row) in request.rows.iter().enumerate() {
      let Some(origin) = vault_import_origin(&row.origin) else {
        result.skip(index, VaultImportReason::NotHttps);
        continue;
      };
      if row.password.is_empty() {
        result.skip(index, VaultImportReason::NoPassword);
        continue;
      }
      if full {
        result.skip(index, VaultImportReason::Limit);
        continue;
      }
      let value = vault_import_login(row);
      if !vault_login_valid(&value) {
        result.skip(index, VaultImportReason::Invalid);
        continue;
      }
      let key = (origin.clone(), row.username.trim().to_owned());
      if logins.contains(&key) {
        result.skip(index, VaultImportReason::Duplicate);
        continue;
      }
      if count >= VAULT_ITEM_LIMIT {
        full = true;
        result.skip(index, VaultImportReason::Limit);
        continue;
      }
      let base = if row.title.is_empty() {
        item_title("", &origin, "", None)
      } else {
        row.title.clone()
      };
      let name = new_item_name(&taken, &base, "login");
      if check_vault_destination(&name, &origin, &VaultAuth::Login).is_err() {
        result.skip(index, VaultImportReason::Invalid);
        continue;
      }
      let id = Uuid::now_v7();
      let sealed = self.seal(owner, id, value).await?;
      InsertVaultItem::builder()
        .id(id)
        .user_id(owner.user_id)
        .space_id(owner.space_id)
        .name(&name)
        .origin(&origin)
        .auth(&to_value(VaultAuth::Login)?)
        .title(&row.title)
        .note("")
        .policy(&policy)
        .all_bots(true)
        .also_on(&[])
        .value(&sealed)
        .build()
        .query_one(&transaction)
        .await?;
      taken.insert(name);
      logins.insert(key);
      count = count.saturating_add(1);
      result.added = result.added.saturating_add(1);
    }
    transaction.commit().await?;
    Ok(result)
  }

  /// Whether the space uses its own vault for the caller instead of their account's.
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space, or a database error.
  pub async fn space_override(&self, caller: &Identity, space: &str) -> Result<SpaceVault> {
    let client = self.pool.get().await?;
    let owner = Self::owner(&client, caller, VaultScope::Space(space)).await?;
    let row = GetVaultOverride::builder()
      .space_id(owner.space_id.unwrap_or_default())
      .user_id(owner.user_id)
      .build()
      .query_one(&client)
      .await?;
    Ok(SpaceVault {
      overridden: row.overridden,
    })
  }

  /// Makes the space use its own vault for the caller, starting empty, or their account's again, forgetting the space's own items.
  ///
  /// # Errors
  /// Returns not found when the caller is not in the space, or a database error.
  pub async fn set_space_override(&self, caller: &Identity, space: &str, overridden: bool) -> Result<()> {
    let mut client = self.pool.get().await?;
    let transaction = client.transaction().await?;
    let owner = Self::owner(&transaction, caller, VaultScope::Space(space)).await?;
    let space_id = owner.space_id.unwrap_or_default();
    LockVaultUser::builder()
      .user_id(owner.user_id)
      .build()
      .query_one(&transaction)
      .await?;
    if overridden {
      InsertVaultOverride::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
    } else {
      DeleteVaultOverride::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
      DeleteSpaceVaultItems::builder()
        .space_id(space_id)
        .user_id(owner.user_id)
        .build()
        .query_many(&transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
  }

  /// Seal again, under its keyring's active data key version, every vault value sealed under another. Answers how many were sealed again.
  ///
  /// # Errors
  /// Returns a database error, or a cipher error when a value does not open or seal.
  pub async fn reseal(&self) -> Result<u64> {
    let client = self.pool.get().await?;
    let mut resealed = 0_u64;
    let mut after = None;
    loop {
      let rows = ListSealedVaultItems::builder()
        .after(after)
        .page_limit(PAGE)
        .build()
        .query_many(&client)
        .await?;
      let Some(last) = rows.last() else {
        return Ok(resealed);
      };
      after = Some(last.id);
      for row in rows {
        let owner = Owner {
          user_id: row.user_id,
          space_id: row.space_id,
        };
        let location = ItemRow::new(owner, row.id);
        let Some(sealed) = self.cipher.reseal::<SealedValue>(&location.value(), row.value.clone()).await? else {
          continue;
        };
        let replaced = ResealVaultItem::builder()
          .sealed(&sealed)
          .id(row.id)
          .previous(&row.value)
          .build()
          .query_opt(&client)
          .await?;
        if replaced.is_some() {
          resealed = resealed.saturating_add(1);
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use std::collections::HashSet;

  use super::{item_title, new_item_name};

  #[test]
  fn a_new_item_takes_a_free_name_from_its_title() {
    let taken: HashSet<String> = ["home".to_owned(), "home-2".to_owned()].into();
    assert_eq!(new_item_name(&taken, "Home", "login"), "home-3");
    assert_eq!(new_item_name(&taken, "Café crème", "login"), "cafe-cre-me");
    assert_eq!(new_item_name(&taken, "123 ✓", "card"), "card");
    assert_eq!(new_item_name(&taken, "  Work card!  ", "card"), "work-card");
  }

  #[test]
  fn a_title_falls_back_to_the_site_without_www_then_the_name() {
    assert_eq!(item_title("", "https://www.example.com", "x", None), "example.com");
    assert_eq!(item_title("", "https://example.com:8443", "x", None), "example.com:8443");
    assert_eq!(item_title("", "", "deploy-key", None), "deploy-key");
    assert_eq!(item_title("Mine", "https://example.com", "x", None), "Mine");
  }
}
