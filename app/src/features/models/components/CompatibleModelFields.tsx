import { type JSX, signal, Text, View } from "nsh";
import { Button, Checkbox } from "nsh/base";
import { Disclosure } from "../../../components/Disclosure";
import { Icon } from "../../../components/Icon";
import { Input } from "../../../components/Input";
import { ListSearchInput } from "../../../components/ListSearchInput";
import { ModelHeadersEditor } from "./ModelHeadersEditor";
import type { ModelApiProtocol as ApiProtocol } from "pairidaeza/native";
import {
  apiProtocol,
  baseUrl,
  busy,
  cancelOAuthAttempt,
  compatibleRows,
  credential,
  discoverModels,
  enabledModelIds,
  endpointPreset,
  error,
  headerRows,
  modelId,
  notice,
  probeError,
  probeModels,
  probing,
  savedHeaderEndpointMatches,
  SEARCH_THRESHOLD,
  updateApiProtocol,
  updateBaseUrl,
} from "../state";
import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";

const protocols: { value: ApiProtocol; title: string }[] = [
  { value: "chat-completions", title: "Chat Completions" },
  { value: "responses", title: "Responses" },
  { value: "anthropic-messages", title: "Anthropic Messages" },
];

const edited = () => {
  cancelOAuthAttempt();
  error.set(null);
  notice.set(null);
};

/** An OpenAI-compatible connection's server, key, model, enabled models and advanced settings (rakazo compatible-model-fields.tsx). */
export function CompatibleModelFields(props: { keyField?: JSX.Element }) {
  const query = signal("");
  const enabledOpen = signal(false);
  const advancedOpen = signal(false);
  const needle = () => query().trim().toLowerCase();
  const selectedIds = () => [modelId(), ...enabledModelIds()];
  const showSearch = () => compatibleRows().length > SEARCH_THRESHOLD || needle() !== "";
  const visibleRows = () => compatibleRows().filter((id) => needle() === "" || id.toLowerCase().includes(needle()));
  const hiddenSelectedCount = () =>
    new Set(selectedIds().filter((id) => id && compatibleRows().includes(id) && !visibleRows().includes(id))).size;
  const toggle = (id: string, checked: boolean) =>
    enabledModelIds.update((current) => (checked ? [...new Set([...current, id])] : current.filter((entry) => entry !== id)));
  const unlisted = () => modelId().trim() !== "" && probeModels().length > 0 && !probeModels().includes(modelId().trim());
  return (
    <View>
      <If when={!endpointPreset()}>
        <View>
          <Text class="text-sm text-muted-foreground">Server URL</Text>
          <Input
            class="mt-2"
            accessibilityLabel="OpenAI-compatible server URL"
            placeholder="http://127.0.0.1:8000/v1"
            value={baseUrl()}
            onChange={({ value }) => updateBaseUrl(value)}
            autoComplete="off"
            autoCapitalize="none"
            autoCorrect={false}
          />
        </View>
      </If>
      {props.keyField}
      <View class="mt-4">
        <Text class="text-sm text-muted-foreground">Model</Text>
        <If
          when={compatibleRows().includes(modelId())}
          else={
            <Input
              class="mt-2"
              accessibilityLabel="Model id"
              placeholder="exact-model-id"
              value={modelId()}
              onChange={({ value }) => {
                edited();
                modelId.set(value);
              }}
              autoCapitalize="none"
              autoCorrect={false}
            />
          }
        >
          <View class="mt-2">
            <SelectField
              label="Models from server"
              items={[...compatibleRows().map((id) => ({ value: id, title: id })), { value: "", title: "Other model…" }]}
              value={modelId()}
              class="w-full"
              onChange={(value) => {
                edited();
                modelId.set(value);
              }}
            />
          </View>
        </If>
        <If when={compatibleRows().length > 0 || needle() !== ""}>
          <View class="mt-4">
            <Disclosure
              variant="summary"
              label="Enabled models"
              open={enabledOpen()}
              onToggle={() => enabledOpen.update((value) => !value)}
            >
              <View class="mt-3 gap-2" testID="compatible-model-rows">
                <If when={showSearch()}>
                  <ListSearchInput query={query()} onQueryChange={(next) => query.set(next)} label="Search models" placeholder="Search" />
                </If>
                <If when={hiddenSelectedCount() > 0}>
                  <Text class="text-[13px] text-muted-foreground">
                    {hiddenSelectedCount() === 1
                      ? `${hiddenSelectedCount()} selected model is hidden by your search.`
                      : `${hiddenSelectedCount()} selected models are hidden by your search.`}
                  </Text>
                </If>
                <Each of={visibleRows()} key={(id) => id}>
                  {(id) => (
                    <Checkbox
                      checked={id() === modelId() || enabledModelIds().includes(id())}
                      disabled={busy() || id() === modelId()}
                      onChange={({ checked }) => {
                        toggle(id(), checked);
                        notice.set(null);
                      }}
                      accessibilityLabel={id()}
                      class="min-h-8 flex-row items-center gap-2 disabled:opacity-40"
                      indicatorClass="size-4 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
                      indicator={
                        <If when={id() === modelId() || enabledModelIds().includes(id())}>
                          <Icon name="check" size={12} tone="primary-foreground" />
                        </If>
                      }
                    >
                      <Text class="min-w-0 shrink text-sm text-foreground">{id()}</Text>
                    </Checkbox>
                  )}
                </Each>
                <If when={visibleRows().length === 0}>
                  <Text class="text-sm text-muted-foreground">No matching models</Text>
                </If>
              </View>
            </Disclosure>
          </View>
        </If>
        <If when={probeModels().length > 0 && !compatibleRows().includes(modelId())}>
          <Button accessibilityLabel="Use a found model" onPress={() => modelId.set(probeModels()[0] ?? "")} class="mt-2 self-start">
            <Text class="text-[13px] text-muted-foreground underline">Use a found model</Text>
          </Button>
        </If>
      </View>
      <If when={unlisted()}>
        <Text class="mt-2 text-sm text-muted-foreground">The server didn’t list this model.</Text>
      </If>
      <If when={probing()}>
        <Text class="mt-2 text-sm text-muted-foreground">Finding…</Text>
      </If>
      <If when={probeError()}>
        {(message) => (
          <View class="mt-2 flex-row flex-wrap items-center gap-2">
            <Text class="text-sm text-destructive">{message()}</Text>
            <TextButton label="Try again" onPress={() => discoverModels()} />
          </View>
        )}
      </If>
      <If when={!endpointPreset() || credential()}>
        <View class="mt-4">
          <Disclosure
            variant="summary"
            labelClass="text-sm text-muted-foreground"
            label="Advanced"
            open={advancedOpen()}
            onToggle={() => advancedOpen.update((value) => !value)}
          >
            <View class="mt-4">
              <Text class="text-sm text-muted-foreground">Protocol</Text>
              <View class="mt-2">
                <SelectField
                  label="Protocol"
                  items={protocols}
                  value={apiProtocol()}
                  disabled={busy()}
                  class="w-full"
                  onChange={(value) => {
                    updateApiProtocol(value as ApiProtocol);
                    error.set(null);
                    notice.set(null);
                  }}
                />
              </View>
            </View>
            <ModelHeadersEditor
              rows={headerRows()}
              savedNames={savedHeaderEndpointMatches() ? (credential()?.headerNames ?? []) : []}
              disabled={busy()}
              onChange={(rows) => {
                headerRows.set(rows);
                notice.set(null);
              }}
            />
          </Disclosure>
        </View>
      </If>
    </View>
  );
}
