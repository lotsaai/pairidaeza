// The "Connect a model" step a new account meets before the app, without the credits option. It shows over the app: when the workspace in view is new and nothing could run a bot there (`needsModel`), and in the browser from
// the address /onboarding/model or /onboarding.
import { effect, type JSX, platform, resource, Scroll, signal, Text, untracked, View } from "nsh";
import { Button } from "nsh/base";
import { Input } from "../../../components/Input";
import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";
import { useCopyText } from "../../../components/useCopyText";
import { chats } from "../../../lib/sidebar";
import { allBots } from "../../bots";
import { currentSpaceId } from "../../spaces";
import { CompatibleKeyInput } from "../components/CompatibleKeyInput";
import { CompatibleModelFields } from "../components/CompatibleModelFields";
import { ModelMarkIcon } from "../components/ModelMarkIcon";
import { SubscriptionSignInSteps } from "../components/SubscriptionSignInSteps";
import { modelMark } from "../model-marks";
import {
  accountId,
  apiKey,
  beginSelectedSubscriptionSignIn,
  cancelOAuthAttempt,
  catalogStatus,
  endpointPreset,
  error,
  gatewayId,
  groups,
  isOpenAiCompatible,
  loadModels,
  modelId,
  loadSetup,
  modelsForProvider,
  needsModel,
  oauth,
  oauthPending,
  OPENAI_COMPATIBLE,
  openAiCompatibleReady,
  openConnection,
  pasteCode,
  pendingKind,
  popularFirst,
  presets,
  projectId,
  provider,
  providerDisplayName,
  region,
  routing,
  selected,
  submitOAuthCode,
  thinkingLevel,
  updateApiKey,
  spaceHasOwnModels,
  useSpaceModels,
  connectKey,
} from "../state";

/** A provider whose catalog entry offers both sign-in and a key appears once per way to connect. */
type ProviderAuth = "sign-in" | "key";

/** Top providers shown first (its openai-codex is this catalog's chatgpt). */
const MAIN_PROVIDER_OPTIONS: readonly { provider: string; auth?: ProviderAuth; apiLabel?: string }[] = [
  { provider: "chatgpt" },
  { provider: "anthropic", auth: "sign-in" },
  { provider: "openai", apiLabel: "OpenAI API" },
  { provider: "anthropic", auth: "key", apiLabel: "Anthropic API" },
  { provider: "openrouter" },
  { provider: "google" },
];

/** Select value for a hosted compatible service; the rest of the value is its base URL. */
const ENDPOINT_PRESET_OPTION = "endpoint-preset:";

const optionValue = (id: string, auth?: ProviderAuth) => (auth ? `${id}:${auth}` : id);

/** Whether the step shows, and the step its address asked for until the app can read what the space needs. */
const shown = signal(false);
const requested = signal<"model" | "decide" | null>(null);
const providerAuth = signal<ProviderAuth | undefined>(undefined);
const showMoreProviders = signal(false);
/** The person skipped the step; it shows again only when an address asks for it, or in the next session. */
let skipped = false;
/** Opens the step its address names: /onboarding/model always shows it, /onboarding only when a model is needed, read afresh. Any other path changes nothing. */
export function openOnboardingAt(path: string) {
  if (path === "/onboarding/model") requested.set("model");
  else if (path === "/onboarding") requested.set("decide");
}

let addressRead = false;
/** In the browser, opens the step its address names, once per page load. */
export function openOnboardingFromAddress() {
  if (addressRead || platform.os !== "web") return;
  addressRead = true;
  openOnboardingAt(globalThis.top?.location.pathname ?? "");
}

/** The providers to offer: the main ones first, the rest by popularity then name with the hosted compatible services after the
 * compatible provider. */
function providerOptions() {
  const byId = new Map(groups().map((group) => [group.id, group.entries[0]]));
  const main = MAIN_PROVIDER_OPTIONS.filter((option) => byId.has(option.provider)).map((option) => ({
    value: optionValue(option.provider, option.auth),
    label: option.apiLabel ?? providerDisplayName(byId.get(option.provider) ?? { provider: option.provider }, option.auth),
  }));
  const rest = popularFirst(
    groups().flatMap((group) =>
      MAIN_PROVIDER_OPTIONS.some((option) => option.provider === group.id)
        ? []
        : [
            { value: group.id, label: group.entries[0].providerName },
            ...(group.id === OPENAI_COMPATIBLE
              ? presets().map((preset) => ({ value: `${ENDPOINT_PRESET_OPTION}${preset.baseUrl}`, label: preset.name }))
              : []),
          ],
    ),
    (option) => option.value,
    (option) => option.label,
  );
  return { main, rest };
}

const providerValue = () => {
  const preset = endpointPreset();
  if (preset) return `${ENDPOINT_PRESET_OPTION}${preset.baseUrl}`;
  return provider() ? optionValue(provider(), providerAuth()) : null;
};
const subscriptionSignIn = () => selected()?.signIn !== undefined && providerAuth() !== "key";
const acceptsKey = () => selected()?.auth !== "oauth" && providerAuth() !== "sign-in";
const canSaveModel = () =>
  Boolean(
    selected() &&
    modelId().trim() &&
    !oauthPending() &&
    pendingKind() !== "connect" &&
    routing().routingReady &&
    (isOpenAiCompatible() ? openAiCompatibleReady() : acceptsKey() && apiKey().trim()),
  );

/** The step's form, held for the step's whole life: a new connection that becomes the main model, in the space's own models while the
 * space has them. */
function ModelStep(props: { onConnected: () => void; onSkip: () => void }) {
  const { copied, copy } = useCopyText();
  const space = untracked(currentSpaceId);
  const overrides = resource(({ signal: abort }) => spaceHasOwnModels(space, abort));
  effect(() => {
    if (overrides()) untracked(() => useSpaceModels(space));
  });
  const choose = (value: string) => {
    const [id = value, auth] = value.startsWith(ENDPOINT_PRESET_OPTION)
      ? [OPENAI_COMPATIBLE]
      : (value.split(":") as [string, ProviderAuth?]);
    const preset = value.startsWith(ENDPOINT_PRESET_OPTION) ? value.slice(ENDPOINT_PRESET_OPTION.length) : undefined;
    if (value === optionValue(provider(), providerAuth()) && !preset && !endpointPreset()) return;
    cancelOAuthAttempt();
    providerAuth.set(auth);
    openConnection(
      { id, name: id, ...(preset ? { baseUrl: preset } : {}) },
      { makeDefault: true, onConnected: () => props.onConnected() },
      null,
      "onboarding",
    );
  };
  const moreOpen = () => showMoreProviders() || providerOptions().rest.some((option) => option.value === providerValue());
  return (
    <View>
      <Text role="header" class="text-3xl font-medium text-foreground">
        Connect a model
      </Text>
      <If when={catalogStatus() === "failed"}>
        <View class="mt-8 flex-row flex-wrap items-center gap-2 rounded-(--radius) border border-destructive/40 p-3">
          <Text class="text-sm text-destructive">Could not load models.</Text>
          <TextButton variant="ghost" label="Try again" onPress={() => loadModels()} />
        </View>
      </If>
      <View class="mt-8">
        <If when={providerOptions().main.length > 0}>
          <View class="flex-row flex-wrap gap-2.5">
            <Each of={providerOptions().main} key={(option) => option.value}>
              {(option) => (
                <Button
                  selected={providerValue() === option().value}
                  onPress={() => choose(option().value)}
                  class="group min-w-[45%] flex-1 flex-row items-center gap-2.5 rounded-xl border border-border px-3.5 py-3 hover:bg-muted/60 selected:border-foreground selected:bg-foreground"
                >
                  <ModelMarkIcon mark={modelMark({ provider: option().value.split(":")[0] })} size={16} />
                  <Text class="truncate text-base font-medium text-foreground group-selected:text-background">{option().label}</Text>
                </Button>
              )}
            </Each>
          </View>
        </If>
        <If when={providerOptions().rest.length > 0}>
          <If
            when={moreOpen()}
            else={
              <Button onPress={() => showMoreProviders.set(true)} class="group mt-4 self-start">
                <Text class="text-base font-medium text-muted-foreground group-hover:text-foreground">More providers</Text>
              </Button>
            }
          >
            <View class="mt-5 gap-2">
              <Text class="text-base font-medium text-foreground">More providers</Text>
              <SelectField
                label="Provider"
                class="w-full"
                searchable
                searchLabel="Search providers"
                items={[...providerOptions().main, ...providerOptions().rest].map((option) => ({
                  value: option.value,
                  title: option.label,
                }))}
                value={providerValue()}
                onChange={(value) => choose(value)}
              />
            </View>
          </If>
        </If>
      </View>
      <If when={provider()}>
        <View>
          <If when={isOpenAiCompatible()}>
            <View class="mt-4">
              <CompatibleModelFields keyField={<CompatibleKeyInput />} />
            </View>
          </If>
          <If when={!isOpenAiCompatible() && subscriptionSignIn()}>
            <View class="mt-4">
              <SubscriptionSignInSteps
                oauth={oauth()}
                setup={selected()?.signInSetup}
                startLabel={selected()?.oauthLabel ?? "Sign in"}
                starting={oauthPending()}
                onStart={() => void beginSelectedSubscriptionSignIn()}
                onRestart={() => {
                  cancelOAuthAttempt();
                  void beginSelectedSubscriptionSignIn();
                }}
                codeCopied={copied()}
                onCopyCode={(code) => void copy(code)}
                pasteCode={pasteCode()}
                onPasteCodeChange={(code) => pasteCode.set(code)}
                onSubmitCode={() => submitOAuthCode()}
              />
            </View>
          </If>
          <If when={!isOpenAiCompatible() && acceptsKey()}>
            <View>
              <If when={routing().needsRouting}>
                <View class="mt-4 gap-4">
                  <Labeled label={routing().needsProject ? "Project ID" : "Account ID"}>
                    <Input
                      accessibilityLabel={routing().needsProject ? "Project ID" : "Account ID"}
                      value={routing().needsProject ? projectId() : accountId()}
                      onChange={({ value }) => (routing().needsProject ? projectId : accountId).set(value)}
                      autoComplete="off"
                      autoCorrect={false}
                    />
                  </Labeled>
                  <If when={routing().needsGateway || routing().needsProject}>
                    <Labeled label={routing().needsProject ? "Region" : "Gateway ID"}>
                      <Input
                        accessibilityLabel={routing().needsProject ? "Region" : "Gateway ID"}
                        value={routing().needsProject ? region() : gatewayId()}
                        onChange={({ value }) => (routing().needsProject ? region : gatewayId).set(value)}
                        autoComplete="off"
                        autoCorrect={false}
                      />
                    </Labeled>
                  </If>
                </View>
              </If>
              <View class="mt-4">
                <Labeled label={subscriptionSignIn() ? "Or paste an API key" : "API key"}>
                  <Input
                    accessibilityLabel={subscriptionSignIn() ? "Or paste an API key" : "API key"}
                    value={apiKey()}
                    onChange={({ value }) => updateApiKey(value)}
                    placeholder="sk-…"
                    masked
                    autoComplete="new-password"
                  />
                </Labeled>
              </View>
              <If when={apiKey().trim() !== "" || !subscriptionSignIn()}>
                <Text class="mt-2 text-sm text-muted-foreground">
                  Use a dedicated API key and set a spending limit with your provider if available.
                </Text>
              </If>
              <If when={modelsForProvider().length > 0}>
                <View class="mt-6">
                  <Labeled label="Model">
                    <SelectField
                      label="Model"
                      class="w-full"
                      items={modelsForProvider().map((entry) => ({ value: entry.id, title: entry.label }))}
                      value={selected()?.id ?? modelId()}
                      onChange={(value) => {
                        if (value === modelId()) return;
                        cancelOAuthAttempt();
                        modelId.set(value);
                        thinkingLevel.set(null);
                      }}
                    />
                  </Labeled>
                </View>
              </If>
            </View>
          </If>
        </View>
      </If>
      <If when={error()}>{(message) => <Text class="mt-3 text-base text-destructive">{message()}</Text>}</If>
      <View class="mt-6 flex-row items-center gap-2">
        <TextButton
          variant="primary"
          label="Continue"
          // Until the space says whether it has its own models, a save would not know which main model it sets.
          disabled={!canSaveModel() || overrides() === undefined}
          loading={pendingKind() === "connect"}
          onPress={() => {
            if (!canSaveModel() || overrides() === undefined) return;
            error.set(null);
            void connectKey();
          }}
        />
        <TextButton
          variant="ghost"
          label="Skip for now"
          onPress={() => {
            cancelOAuthAttempt();
            props.onSkip();
          }}
        />
      </View>
    </View>
  );
}

/** A field's label above it. */
function Labeled(props: { label: string; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <Text class="text-base font-medium text-foreground">{props.label}</Text>
      {props.children}
    </View>
  );
}

/** The onboarding step over the app, with the account menu in its corner. It shows when the workspace in view is
 * new, holding no bot but the default one, no group and no chat with a line in it, or when its address asked; then only while a model is needed, unless /onboarding/model asked. After a
 * connection it leads on to the app, at the default bot's chat when there is one. */
export function Onboarding(props: { account: JSX.Element; onDone: (botId: string) => void }) {
  effect(() => {
    const fresh = allBots().every((bot) => bot.isDefault) && chats().every((chat) => chat.botIds.length === 1 && !chat.preview);
    if (fresh && needsModel() && !skipped) untracked(() => shown.set(true));
  });
  // An address waits for the spaces, then reads what the space needs; a failed read leads on to the app.
  effect(() => {
    const asked = requested();
    if (!asked || !currentSpaceId()) return;
    untracked(() => {
      requested.set(null);
      if (asked === "model") shown.set(true);
      else
        void loadSetup().then(
          () => needsModel() && shown.set(true),
          () => {},
        );
    });
  });
  const done = () => {
    shown.set(false);
    providerAuth.set(undefined);
    showMoreProviders.set(false);
    const first = allBots().find((bot) => bot.isDefault && bot.spaceId === currentSpaceId());
    if (first) props.onDone(first.id);
  };
  return (
    <If when={shown()}>
      <View class="absolute inset-0 bg-background">
        <Scroll class="flex-1" contentClass="px-6 py-12" keyboardShouldPersistTaps="handled">
          <View class="w-full max-w-[560px] self-center">
            <ModelStep
              onConnected={done}
              onSkip={() => {
                skipped = true;
                done();
              }}
            />
          </View>
        </Scroll>
        <View class="absolute end-3 top-3">{props.account}</View>
      </View>
    </If>
  );
}
