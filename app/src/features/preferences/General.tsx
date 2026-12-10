// Settings > General: rakazo's `GeneralSettingsPanels` (apps/web/src/pages/settings/AccountSettingsOverlay.tsx:83-594) and the rows it renders.
import { localeSettings, platform, signal, Text, View } from "nsh";
import { AccountAccess, accountSecurity, LinkSsoRow, type SignInProvider } from "../account";
import { accountDisplay, displayName } from "../account";
import { AccountDataSettings } from "../account";
import { ApiKeysSettings } from "../account";
import { Field } from "../../components/Field";
import { Input } from "../../components/Input";
import { needsServer } from "../../components/needsServer";
import { PasskeySettings } from "../account";
import { Segmented } from "../../components/Segmented";
import { SelectField } from "../../components/SelectField";
import { SettingsGroup } from "../../components/SettingsGroup";
import { SettingsNodeRow } from "../../components/SettingsNodeRow";
import { SettingsRow } from "../../components/SettingsRow";
import { SuccessPop } from "../../components/SuccessPop";
import { SwitchSetting } from "../../components/SwitchSetting";
import { TextButton } from "../../components/TextButton";
import { TrustedLinkSitesSettings } from "../account";
import { failureText } from "../../components/FailureNote";
import { setSidebarDensity, sidebarDensity } from "./state";
import { type Appearance, currentAppearance, currentPreferences, type Preferences, setAppearance, setPreference } from "./state";
import { currentAccount } from "../account";

/** Preferences whose save is on its way, and those whose last save failed: a pending one disables its control, a failed one shows
 * its row's message. */
const savingPrefs = signal<ReadonlySet<keyof Preferences>>(new Set());
const failedPrefs = signal<ReadonlySet<keyof Preferences>>(new Set());
const without = <T,>(set: ReadonlySet<T>, item: T) => new Set([...set].filter((other) => other !== item));

/** Changes one preference from its row. */
async function changePreference<K extends keyof Preferences>(key: K, value: Preferences[K]) {
  savingPrefs.update((keys) => new Set([...keys, key]));
  failedPrefs.update((keys) => without(keys, key));
  try {
    await setPreference(key, value);
  } catch {
    failedPrefs.update((keys) => new Set([...keys, key]));
  } finally {
    savingPrefs.update((keys) => without(keys, key));
  }
}

const appearanceError = signal<string | null>(null);
async function changeAppearance(value: Appearance) {
  appearanceError.set(null);
  try {
    await setAppearance(value);
  } catch (error) {
    appearanceError.set(failureText(error));
  }
}

// Account.

const account = () => accountDisplay(currentAccount(), "You").label;
const editingName = signal(false);
const nameDraft = signal("");
const nameError = signal<string | null>(null);

function saveName() {
  const next = nameDraft().trim();
  if (!next || next.length > 80) return;
  if (!displayName(next, "")) {
    nameError.set("Could not update name");
    return;
  }
  nameError.set(null);
  // Nothing to save, so close without a request that could only fail.
  if (next === (account() === currentAccount().email ? "" : displayName(currentAccount().name, ""))) {
    editingName.set(false);
    return;
  }
  needsServer("Update name");
}

function AccountGroup() {
  return (
    <SettingsGroup title="Account">
      <If
        when={editingName()}
        else={
          <SettingsNodeRow
            first
            label={
              <>
                <Text class="text-foreground">{account()}</Text>
                <If when={currentAccount().email && account() !== currentAccount().email}>
                  <Text class="mt-0.5 text-[13px] text-muted-foreground">{currentAccount().email}</Text>
                </If>
              </>
            }
            control={
              <TextButton
                label="Edit"
                variant="ghost"
                onPress={() => {
                  nameDraft.set(account() === currentAccount().email ? "" : displayName(currentAccount().name, ""));
                  nameError.set(null);
                  editingName.set(true);
                }}
              />
            }
          />
        }
      >
        {/* Escape cancels the edit (rakazo AccountSettingsOverlay.tsx:240-246); capturing it keeps Settings open. */}
        <View class="gap-3 px-4 py-4" captureKeys={["escape"]} onKeyDown={(event) => event.key === "Escape" && editingName.set(false)}>
          <Field label="Name">
            <Input
              autoComplete="name"
              autoFocus
              maxLength={80}
              value={nameDraft()}
              onChange={({ value }) => {
                nameDraft.set(value);
                nameError.set(null);
              }}
              onSubmit={saveName}
            />
          </Field>
          <If when={nameError()}>
            {(error) => (
              <Text role="alert" class="text-[13px] text-destructive">
                {error()}
              </Text>
            )}
          </If>
          <View class="flex-row items-center gap-3">
            <TextButton label="Save" variant="primary" disabled={!nameDraft().trim()} onPress={saveName} />
            <TextButton label="Cancel" variant="ghost" onPress={() => editingName.set(false)} />
          </View>
        </View>
      </If>
    </SettingsGroup>
  );
}

// Preferences.

const appearances: { value: Appearance; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** Each app language named in itself, in the order rakazo lists them (packages/core/src/locale/ui-locale.ts:4-21; order: packages/contracts/src/account/preferences.ts:51-68). */
const languages = [
  { value: "en", title: "English" },
  { value: "de", title: "Deutsch" },
  { value: "ko", title: "한국어" },
  { value: "tr", title: "Türkçe" },
  { value: "hi", title: "हिन्दी" },
  { value: "pt-BR", title: "Português (Brasil)" },
  { value: "zh-CN", title: "简体中文" },
  { value: "zh-TW", title: "繁體中文" },
  { value: "es", title: "Español" },
  { value: "ru", title: "Русский" },
  { value: "fr", title: "Français" },
  { value: "he", title: "עברית" },
  { value: "nl", title: "Nederlands" },
  { value: "ja", title: "日本語" },
  { value: "pl", title: "Polski" },
  { value: "th", title: "ไทย" },
];

/** The device's IANA timezone as the runtime reports it (rakazo's `localTimezone`; NSH reports it in `localeSettings`). */
const deviceTimezone = () => localeSettings().timeZone || "UTC";

/** The runtime's own spelling of a zone, so aliases such as Asia/Kolkata and Asia/Calcutta match (packages/core/src/locale/device-timezone.ts:7). */
function canonicalTimeZone(zone: string): string {
  try {
    return new Intl.DateTimeFormat("en-US", { timeZone: zone }).resolvedOptions().timeZone;
  } catch {
    return zone;
  }
}

const sameTimeZone = (a: string, b: string) => a === b || canonicalTimeZone(a) === canonicalTimeZone(b);

/** Timezones to offer in pickers: the runtime's IANA list, always including `current` (apps/web/src/lib/locale/local-timezone.ts:2). */
function timezoneOptions(current: string): string[] {
  const zones = new Set<string>(typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("timeZone") : []);
  zones.add("UTC");
  zones.add(current);
  return [...zones].sort((a, b) => a.localeCompare(b));
}

const selectedTimezone = () => currentPreferences().timezone || deviceTimezone();
const timezonePending = () => savingPrefs().has("timezone");

function chooseTimezone(next: string) {
  if (timezonePending() || next === currentPreferences().timezone) return;
  void changePreference("timezone", next);
}

function PreferencesGroup() {
  return (
    <SettingsGroup title="Preferences">
      <>
        <SettingsRow
          first
          label="Appearance"
          error={appearanceError()}
          onDismiss={() => appearanceError.set(null)}
          control={<Segmented options={appearances} value={currentAppearance()} onChange={(v) => void changeAppearance(v)} />}
        />
        <SettingsRow
          label="Bot style"
          control={
            <View class="gap-1">
              <Segmented
                options={[
                  { value: "original", label: "Original" },
                  { value: "pairidaeza", label: "Pairidaeza" },
                ]}
                value={currentPreferences().botStyle}
                onChange={(v) => void changePreference("botStyle", v)}
              />
              <If when={failedPrefs().has("botStyle")}>
                <Text role="alert" class="text-[13px] text-destructive">
                  Couldn't update bot style
                </Text>
              </If>
            </View>
          }
        />
        <SettingsRow
          label="Sidebar density"
          control={
            <Segmented
              options={[
                { value: "comfortable", label: "Comfortable" },
                { value: "compact", label: "Compact" },
              ]}
              value={sidebarDensity()}
              onChange={(v) => setSidebarDensity(v)}
            />
          }
        />
        <SettingsRow
          label="Language"
          control={
            <SelectField
              label="Language"
              items={languages}
              value={currentPreferences().language}
              onChange={(v) => void changePreference("language", v)}
            />
          }
        />
        <SettingsRow
          label="Timezone"
          control={
            <SelectField
              label="Timezone"
              disabled={timezonePending()}
              items={timezoneOptions(selectedTimezone()).map((zone) => ({ value: zone, title: zone.replaceAll("_", " ") }))}
              value={selectedTimezone()}
              onChange={chooseTimezone}
            />
          }
        >
          <>
            <If when={!sameTimeZone(selectedTimezone(), deviceTimezone())}>
              <View class="mt-2 flex-row justify-end">
                <TextButton
                  label={`Use ${deviceTimezone().replaceAll("_", " ")}`}
                  disabled={timezonePending()}
                  onPress={() => chooseTimezone(deviceTimezone())}
                />
              </View>
            </If>
            <If when={failedPrefs().has("timezone")}>
              <Text role="alert" class="mt-2 text-right text-[13px] text-destructive">
                Couldn't update your timezone
              </Text>
            </If>
          </>
        </SettingsRow>
      </>
    </SettingsGroup>
  );
}

// Chat and notifications.

/** The preferences rakazo saves through its `chatSave`: one save at a time. */
const savedPrefs: (keyof Preferences)[] = ["composerModelPicker", "streamReplies", "notificationSounds"];
const chatSaveDisabled = () => savedPrefs.some((key) => savingPrefs().has(key));
// Rakazo keeps these three on the device; here the server saves them too, so their failures need the same line.
const failablePrefs: (keyof Preferences)[] = [...savedPrefs, "sendWithEnter", "showToolActivity", "loadWebImages"];
const chatSaveFailed = () => failablePrefs.some((key) => failedPrefs().has(key));

function ChatGroup() {
  const p = currentPreferences;
  return (
    <SettingsGroup title="Chat">
      <>
        <SwitchSetting
          first
          label="Send with Enter"
          checked={p().sendWithEnter}
          onChange={(on) => void changePreference("sendWithEnter", on)}
        />
        <SwitchSetting
          label="Model picker in chat"
          disabled={chatSaveDisabled()}
          checked={p().composerModelPicker}
          onChange={(on) => void changePreference("composerModelPicker", on)}
        />
        <SwitchSetting
          label="Stream replies"
          disabled={chatSaveDisabled()}
          checked={p().streamReplies}
          onChange={(on) => void changePreference("streamReplies", on)}
        />
        <SwitchSetting
          label="Show tool activity"
          checked={p().showToolActivity}
          onChange={(on) => void changePreference("showToolActivity", on)}
        />
        <SwitchSetting
          label="Load web images automatically"
          checked={p().loadWebImages}
          onChange={(on) => void changePreference("loadWebImages", on)}
        />
      </>
    </SettingsGroup>
  );
}

function NotificationsGroup() {
  return (
    <If when={platform.desktop}>
      <SettingsGroup title="Notifications">
        <SwitchSetting
          first
          label="Sound for alerts that need attention"
          disabled={chatSaveDisabled()}
          checked={currentPreferences().notificationSounds}
          onChange={(on) => void changePreference("notificationSounds", on)}
        />
      </SettingsGroup>
    </If>
  );
}

// Security.

/** The provider's sign-in buttons. The server lists them; this build has none to read, so there are none. */
const providers = signal<SignInProvider[]>([]);

/** WebAuthn passkeys: the server offers them (rakazo reads this from the browser and `authCapabilities.passkeyRpId`); this build has nothing to ask. */
const passkeysSupported = true;

const showPassword = () => {
  const security = accountSecurity();
  return Boolean(security?.hasPassword && security.passwordChangeEnabled !== false);
};
const canLinkSso = () => {
  const security = accountSecurity();
  return Boolean(security?.sso && !security.ssoLinked);
};
const unlinkedProviders = () => {
  const linked = accountSecurity()?.linkedProviderIds;
  return linked ? providers().filter((provider) => provider.id !== "oidc" && !linked.includes(provider.id)) : [];
};

/** The password dialog's fields, in rakazo's `ChangePasswordRow` (AccountSettingsOverlay.tsx:645-777). */
const passwordOpen = signal(false);
const currentPassword = signal("");
const newPassword = signal("");
const confirmation = signal("");
const passwordSaved = signal(false);
const mismatch = signal(false);

/** The longest password rakazo takes (packages/core/src/account/password-policy.ts:3). */
const MAX_PASSWORD_LENGTH = 128;

function changePassword() {
  if (newPassword() !== confirmation()) {
    mismatch.set(true);
    return;
  }
  mismatch.set(false);
  passwordSaved.set(false);
  needsServer("Change password");
}

function closePassword() {
  passwordOpen.set(false);
  currentPassword.set("");
  newPassword.set("");
  confirmation.set("");
  mismatch.set(false);
}

function SettingsPasswordInput(props: {
  label: string;
  autoComplete: "current-password" | "new-password";
  autoFocus?: boolean;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <Field label={props.label}>
      <Input
        masked
        autoComplete={props.autoComplete}
        autoFocus={props.autoFocus}
        maxLength={MAX_PASSWORD_LENGTH}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        onSubmit={changePassword}
      />
    </Field>
  );
}

function ChangePasswordRow() {
  return (
    <SettingsNodeRow
      first
      label={<Text class="text-foreground">Password</Text>}
      control={
        passwordOpen() ? undefined : (
          <>
            <If when={passwordSaved()}>
              <SuccessPop label="Password updated" />
            </If>
            <TextButton
              label="Change password"
              variant="secondary"
              onPress={() => {
                passwordSaved.set(false);
                passwordOpen.set(true);
              }}
            />
          </>
        )
      }
    >
      <If when={passwordOpen()}>
        {/* Escape closes the form (rakazo AccountSettingsOverlay.tsx:722-727); capturing it keeps Settings open. */}
        <View class="mt-3" captureKeys={["escape"]} onKeyDown={(event) => event.key === "Escape" && closePassword()}>
          <View class="gap-3">
            <SettingsPasswordInput
              label="Current password"
              autoComplete="current-password"
              autoFocus
              value={currentPassword()}
              onChange={(value) => currentPassword.set(value)}
            />
            <SettingsPasswordInput
              label="New password"
              autoComplete="new-password"
              value={newPassword()}
              onChange={(value) => newPassword.set(value)}
            />
            <SettingsPasswordInput
              label="Confirm password"
              autoComplete="new-password"
              value={confirmation()}
              onChange={(value) => confirmation.set(value)}
            />
          </View>
          <If when={mismatch()}>
            <Text role="alert" class="mt-3 text-[13px] text-destructive">
              Passwords do not match
            </Text>
          </If>
          <View class="mt-4 flex-row items-center gap-3">
            <TextButton label="Save" variant="primary" disabled={!currentPassword() || !newPassword()} onPress={changePassword} />
            <TextButton label="Cancel" variant="ghost" onPress={closePassword} />
          </View>
        </View>
      </If>
    </SettingsNodeRow>
  );
}

function SecurityGroup() {
  return (
    <If when={showPassword() || canLinkSso() || passkeysSupported || unlinkedProviders().length > 0}>
      <SettingsGroup title="Security">
        <>
          <If when={showPassword()}>
            <ChangePasswordRow />
          </If>
          <If when={canLinkSso()}>
            <LinkSsoRow
              first={!showPassword()}
              provider={accountSecurity()?.sso ? { id: "oidc", name: accountSecurity()?.sso?.name ?? "" } : undefined}
            />
          </If>
          <Each of={unlinkedProviders()} key={(provider) => provider.id}>
            {(provider, index) => <LinkSsoRow first={index() === 0 && !showPassword() && !canLinkSso()} provider={provider()} />}
          </Each>
          <If when={passkeysSupported}>
            <PasskeySettings first={!showPassword() && !canLinkSso() && unlinkedProviders().length === 0} />
          </If>
        </>
      </SettingsGroup>
    </If>
  );
}

/** Settings > General. */
export function GeneralSettings() {
  return (
    <>
      <AccountGroup />
      <PreferencesGroup />
      <ChatGroup />
      <NotificationsGroup />
      <If when={chatSaveFailed()}>
        <Text role="alert" class="text-[13px] text-destructive">
          Could not save
        </Text>
      </If>
      <TrustedLinkSitesSettings />
      <SecurityGroup />
      <ApiKeysSettings />
      <SettingsGroup title="Data">
        <>
          <AccountDataSettings />
          <AccountAccess />
        </>
      </SettingsGroup>
    </>
  );
}
