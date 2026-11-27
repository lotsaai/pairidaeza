import { signal, Text, View } from "nsh";
import { Disclosure } from "../../../components/ui/Disclosure";
import { Input } from "../../../components/ui/Input";
import { SelectField } from "../../../components/ui/SelectField";
import { SubscriptionSignInSteps } from "../../../components/settings/SubscriptionSignInSteps";
import { SwitchRow } from "../../../components/ui/SwitchRow";
import { TextButton } from "../../../components/ui/TextButton";
import { useCopyText } from "../../../components/settings/useCopyText";
import {
  acceptsKey,
  accountId,
  apiKey,
  beginSelectedSubscriptionSignIn,
  busy,
  cancelOAuthAttempt,
  connectKey,
  credential,
  gatewayId,
  isOpenAiCompatible,
  modelId,
  modelsForProvider,
  oauth,
  oauthPending,
  pasteCode,
  pendingKind,
  projectId,
  region,
  routing,
  selected,
  subscriptionSignIn,
  submitOAuthCode,
  thinkingLevel,
  updateApiKey,
  zeroDataRetention,
} from "./state";

/** A connection's sign-in or key controls (rakazo connection-controls.tsx `ConnectionControls`). */
export function ConnectionControls() {
  const { copied, copy } = useCopyText();
  // Signed in with a subscription, a key is an alternative, so it stays folded until asked for.
  const keyShownFor = signal<string | null>(null);
  const keyFolded = () => subscriptionSignIn() && credential()?.authKind === "oauth" && keyShownFor() !== (selected()?.provider ?? null);
  const keyLabel = () => (credential()?.hasKey ? "Replace API key" : subscriptionSignIn() ? "Or paste an API key" : "API key");
  return (
    <If when={!isOpenAiCompatible()}>
      <View class="gap-5">
        <If when={subscriptionSignIn() && (credential()?.authKind !== "oauth" || credential()?.reconnectRequired)}>
          <SubscriptionSignInSteps
            oauth={oauth()}
            setup={selected()?.signInSetup}
            startLabel={credential()?.authKind === "oauth" ? "Sign in again" : (selected()?.oauthLabel ?? "Sign in")}
            starting={oauthPending()}
            disabled={busy()}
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
        </If>
        <If
          when={acceptsKey() && keyFolded()}
          else={
            <If when={acceptsKey()}>
              <View>
                <If when={routing().needsRouting}>
                  <View>
                    <Text class="text-sm text-muted-foreground">{routing().needsProject ? "Project ID" : "Account ID"}</Text>
                    <Input
                      class="mt-2"
                      accessibilityLabel={routing().needsProject ? "Project ID" : "Account ID"}
                      value={routing().needsProject ? projectId() : accountId()}
                      onChange={({ value }) => (routing().needsProject ? projectId : accountId).set(value)}
                      autoComplete="off"
                      autoCorrect={false}
                    />
                    <If when={routing().needsGateway || routing().needsProject}>
                      <View class="mt-4">
                        <Text class="text-sm text-muted-foreground">{routing().needsProject ? "Region" : "Gateway ID"}</Text>
                        <Input
                          class="mt-2"
                          accessibilityLabel={routing().needsProject ? "Region" : "Gateway ID"}
                          value={routing().needsProject ? region() : gatewayId()}
                          onChange={({ value }) => (routing().needsProject ? region : gatewayId).set(value)}
                          autoComplete="off"
                          autoCorrect={false}
                        />
                      </View>
                    </If>
                  </View>
                </If>
                <View class={routing().needsRouting ? "mt-4" : ""}>
                  <Text class="text-sm text-muted-foreground">{keyLabel()}</Text>
                  <Input
                    class="mt-2"
                    accessibilityLabel={keyLabel()}
                    value={apiKey()}
                    onChange={({ value }) => updateApiKey(value)}
                    placeholder={credential()?.hasKey ? "Paste a replacement key" : "sk-…"}
                    masked
                    autoFocus={keyShownFor() !== null}
                    autoComplete="new-password"
                  />
                </View>
                <If when={!credential() && modelsForProvider().length > 0}>
                  <View class="mt-4">
                    <Text class="text-sm text-muted-foreground">Model</Text>
                    <View class="mt-2">
                      <SelectField
                        label="Model"
                        items={modelsForProvider().map((entry) => ({ value: entry.id, title: entry.label }))}
                        value={modelId()}
                        disabled={busy()}
                        class="w-full"
                        onChange={(value) => {
                          modelId.set(value);
                          thinkingLevel.set(null);
                        }}
                      />
                    </View>
                  </View>
                </If>
                <If when={selected()?.dataRetentionControl}>
                  <View class="mt-4">
                    <SwitchRow
                      label="Zero data retention"
                      checked={zeroDataRetention()}
                      onChange={(checked) => zeroDataRetention.set(checked)}
                    />
                  </View>
                </If>
                <View class="mt-3 flex-row flex-wrap items-center gap-2">
                  <TextButton
                    variant="secondary"
                    label={credential()?.hasKey ? "Replace API key" : "Connect API key"}
                    busyLabel="Saving…"
                    busy={pendingKind() === "connect"}
                    disabled={busy() || !routing().routingReady || apiKey().trim().length < 8}
                    onPress={() => void connectKey()}
                  />
                </View>
              </View>
            </If>
          }
        >
          {/* Only the summary shows here; opening it swaps in the key form. */}
          <Disclosure
            variant="summary"
            labelClass="text-[13px] leading-[1.5] text-muted-foreground"
            label="Or paste an API key"
            open={false}
            onToggle={() => keyShownFor.set(selected()?.provider ?? null)}
          >
            <View />
          </Disclosure>
        </If>
        <If when={selected()?.auth === "oauth" && !subscriptionSignIn()}>
          <Text class="text-[13px] text-muted-foreground">
            This subscription sign-in is not available in Rakazo yet. Use a deployment credential or choose another provider.
          </Text>
        </If>
      </View>
    </If>
  );
}
