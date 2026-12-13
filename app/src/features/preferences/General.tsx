// Settings > General: rakazo's `GeneralSettingsPanels` (apps/web/src/pages/settings/AccountSettingsOverlay.tsx:91-496) and the rows it
// renders.
import { cleanup, effect, keymap, localeSettings, platform, signal, Text, View } from "nsh";
import { Field } from "../../components/Field";
import { Input } from "../../components/Input";
import { Segmented } from "../../components/Segmented";
import { SelectField } from "../../components/SelectField";
import { SettingsGroup } from "../../components/SettingsGroup";
import { SettingsNodeRow } from "../../components/SettingsNodeRow";
import { SettingsRow } from "../../components/SettingsRow";
import { SwitchSetting } from "../../components/SwitchSetting";
import { TextButton } from "../../components/TextButton";
import { toast } from "../../components/Toast";
import {
  AccountDataSettings,
  accountDisplay,
  ApiKeysSettings,
  currentAccount,
  displayName,
  McpClientsSettings,
  renameAccount,
  TrustedLinkSitesSettings,
} from "../account";
import { type Appearance, currentPreferences, type Preferences, savePreference, setPreference, type SidebarDensity } from "./state";

// Account (AccountSettingsOverlay.tsx:104-140, 233-308).

const account = () => accountDisplay(currentAccount(), "You").label;
const editingName = signal(false);
const nameDraft = signal("");
const nameError = signal<string | null>(null);
const namePending = signal(false);

/** The name the form starts with: none when the account shows its email (AccountSettingsOverlay.tsx:297). */
const savedName = () => (account() === currentAccount().email ? "" : displayName(currentAccount().name, ""));

async function saveName() {
  const next = nameDraft().trim();
  if (namePending() || !next || next.length > 80) return;
  if (!displayName(next, "")) {
    nameError.set("Could not update name");
    return;
  }
  nameError.set(null);
  // Nothing to save, so close without a request that could only fail.
  if (next === savedName()) {
    editingName.set(false);
    return;
  }
  namePending.set(true);
  try {
    await renameAccount(next);
    editingName.set(false);
  } catch {
    nameError.set("Could not update name");
  } finally {
    namePending.set(false);
  }
}

function AccountGroup() {
  // Escape cancels the edit unless it is saving (AccountSettingsOverlay.tsx:241-246), even from inside the field; the binding takes it
  // before Settings would close on it.
  effect(() => {
    if (editingName() && !namePending()) cleanup(keymap.bind("escape", () => editingName.set(false), { when: "always" }));
  });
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
                  nameDraft.set(savedName());
                  nameError.set(null);
                  editingName.set(true);
                }}
              />
            }
          />
        }
      >
        <View class="gap-3 px-4 py-4">
          <Field label="Name">
            <Input
              accessibilityLabel="Name"
              autoComplete="name"
              autoFocus
              maxLength={80}
              disabled={namePending()}
              value={nameDraft()}
              onChange={({ value }) => {
                nameDraft.set(value);
                nameError.set(null);
              }}
              onSubmit={() => void saveName()}
            />
          </Field>
          <If when={nameError()}>
            {(error) => (
              <Text role="alert" class="text-[13px] text-destructive">
                {error()}
              </Text>
            )}
          </If>
          <View class="flex-row items-center justify-end gap-2">
            <TextButton label="Cancel" variant="ghost" disabled={namePending()} onPress={() => editingName.set(false)} />
            <TextButton label="Save" variant="primary" disabled={namePending() || !nameDraft().trim()} onPress={() => void saveName()} />
          </View>
        </View>
      </If>
    </SettingsGroup>
  );
}

// Preferences (AccountSettingsOverlay.tsx:310-419).

/** Changes a preference shown at once; a refused save goes back and says so (rakazo keeps these on the device, so its save never
 * fails). */
function change<K extends keyof Preferences>(key: K, value: Preferences[K]) {
  setPreference(key, value).catch(() => toast("Could not save"));
}

const appearances: { value: Appearance; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const densities: { value: SidebarDensity; label: string }[] = [
  { value: "comfortable", label: "Comfortable" },
  { value: "compact", label: "Compact" },
];

/** Each app language named in itself (rakazo `APP_LOCALE_LABELS`, packages/core/src/locale/ui-locale.ts:4-26), in the order of
 * `UI_LOCALES` (packages/contracts/src/account/preferences.ts:51-73). */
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
  { value: "ar", title: "العربية" },
  { value: "he", title: "עברית" },
  { value: "id", title: "Bahasa Indonesia" },
  { value: "it", title: "Italiano" },
  { value: "nl", title: "Nederlands" },
  { value: "ja", title: "日本語" },
  { value: "pl", title: "Polski" },
  { value: "th", title: "ไทย" },
  { value: "uk", title: "Українська" },
  { value: "vi", title: "Tiếng Việt" },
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

const botStylePending = signal(false);
const timezonePending = signal(false);
const selectedTimezone = () => currentPreferences().timezone ?? deviceTimezone();

async function chooseBotStyle(next: Preferences["botAvatarSet"]) {
  if (botStylePending() || next === currentPreferences().botAvatarSet) return;
  botStylePending.set(true);
  try {
    await savePreference("botAvatarSet", next);
  } catch {
    toast("Couldn't update bot style");
  } finally {
    botStylePending.set(false);
  }
}

async function chooseTimezone(next: string) {
  if (timezonePending() || next === currentPreferences().timezone) return;
  timezonePending.set(true);
  try {
    await savePreference("timezone", next);
  } catch {
    toast("Couldn't update your timezone");
  } finally {
    timezonePending.set(false);
  }
}

function PreferencesGroup() {
  return (
    <SettingsGroup title="Preferences">
      <>
        <SettingsRow
          first
          label="Appearance"
          control={<Segmented options={appearances} value={currentPreferences().appearance} onChange={(v) => change("appearance", v)} />}
        />
        <SettingsRow
          label="Bot style"
          control={
            <Segmented
              options={[
                { value: "organic", label: "Original" },
                { value: "pairidaeza", label: "Pairidaeza" },
              ]}
              value={currentPreferences().botAvatarSet}
              onChange={(v) => void chooseBotStyle(v)}
            />
          }
        />
        <SettingsRow
          label="Sidebar density"
          control={
            <Segmented options={densities} value={currentPreferences().sidebarDensity} onChange={(v) => change("sidebarDensity", v)} />
          }
        />
        <SettingsRow
          label="Language"
          control={
            <SelectField label="Language" items={languages} value={currentPreferences().language} onChange={(v) => change("language", v)} />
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
              onChange={(zone) => void chooseTimezone(zone)}
            />
          }
        >
          <If when={!sameTimeZone(selectedTimezone(), deviceTimezone())}>
            <View class="mt-2 flex-row justify-end">
              <TextButton
                label={`Use ${deviceTimezone().replaceAll("_", " ")}`}
                variant="secondary"
                disabled={timezonePending()}
                onPress={() => void chooseTimezone(deviceTimezone())}
              />
            </View>
          </If>
        </SettingsRow>
      </>
    </SettingsGroup>
  );
}

// Chat and notifications (AccountSettingsOverlay.tsx:181-197, 421-465).

/** Rakazo saves these on the account, one save at a time; the switches wait for it. */
const chatSavePending = signal(false);

async function chatSave<K extends "composerModelPicker" | "streamReplies" | "notificationSounds">(key: K, value: Preferences[K]) {
  if (chatSavePending()) return;
  chatSavePending.set(true);
  try {
    await savePreference(key, value);
  } catch {
    toast("Could not save");
  } finally {
    chatSavePending.set(false);
  }
}

function ChatGroup() {
  return (
    <SettingsGroup title="Chat">
      <>
        <SwitchSetting
          first
          label="Send with Enter"
          checked={currentPreferences().sendWithEnter}
          onChange={(on) => change("sendWithEnter", on)}
        />
        <SwitchSetting
          label="Model picker in chat"
          disabled={chatSavePending()}
          checked={currentPreferences().composerModelPicker}
          onChange={(on) => void chatSave("composerModelPicker", on)}
        />
        <SwitchSetting
          label="Stream replies"
          disabled={chatSavePending()}
          checked={currentPreferences().streamReplies}
          onChange={(on) => void chatSave("streamReplies", on)}
        />
        <SwitchSetting
          label="Show tool activity and thinking"
          checked={currentPreferences().showToolActivity}
          onChange={(on) => change("showToolActivity", on)}
        />
        <SwitchSetting
          label="Load web images automatically"
          checked={currentPreferences().loadWebImages}
          onChange={(on) => change("loadWebImages", on)}
        />
      </>
    </SettingsGroup>
  );
}

/** Only the desktop app plays the sound (rakazo shows the group with its desktop bridge). */
function NotificationsGroup() {
  return (
    <If when={platform.desktop}>
      <SettingsGroup title="Notifications">
        <SwitchSetting
          first
          label="Sound for alerts that need attention"
          disabled={chatSavePending()}
          checked={currentPreferences().notificationSounds}
          onChange={(on) => void chatSave("notificationSounds", on)}
        />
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
      <TrustedLinkSitesSettings />
      <ApiKeysSettings />
      <McpClientsSettings />
      <SettingsGroup title="Data">
        <AccountDataSettings />
      </SettingsGroup>
    </>
  );
}
