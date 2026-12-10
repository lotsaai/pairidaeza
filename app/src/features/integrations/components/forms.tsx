// The ways to add something: a plugin from GitHub, a custom source, and the public MCP catalog.
import { signal, Text, View } from "nsh";
import { Disclosure } from "../../../components/Disclosure";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";

import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";

import { failureText } from "../../../components/FailureNote";
import type { CatalogPreset as Preset, SourceKind } from "pairidaeza/native";
import { addServer, addSource, presets, previewPlugin, searchMcp, servers } from "../catalog";
import { Row } from "./parts";
import { go, showManage } from "../route";

const github = signal("");
/** The source as `previewPlugin` names it, so a failure note follows the text being typed. */
const githubSource = () => github().trim().replace(/\/$/u, "");

/** Previewing a plugin from its GitHub URL; the URL stays while the overlay is open. */
export function GithubImport() {
  const loading = signal(false);
  const error = signal<string | null>(null);
  const preview = async () => {
    if (!githubSource() || loading()) return;
    loading.set(true);
    error.set(null);
    try {
      go({ name: "plugin", source: await previewPlugin(githubSource()) });
    } catch (e) {
      error.set(failureText(e));
    } finally {
      loading.set(false);
    }
  };
  return (
    <View class="max-w-xl gap-4">
      <Field label="Plugin GitHub URL">
        <Input
          accessibilityLabel="Plugin GitHub URL"
          placeholder="https://github.com/owner/plugin"
          value={github()}
          onChange={({ value }) => github.set(value)}
          onSubmit={preview}
          autoFocus
        />
      </Field>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void preview()} />
      <View class="items-start">
        <TextButton
          variant="primary"
          label="Preview"
          busyLabel="Previewing…"
          loading={loading()}
          disabled={!github().trim()}
          onPress={() => void preview()}
        />
      </View>
    </View>
  );
}

type AuthType = "none" | "bearer" | "header";
const authItems = [
  { value: "none", title: "No authentication" },
  { value: "bearer", title: "Bearer token" },
  { value: "header", title: "API key header" },
];
const sourceName = signal("");
const sourceUrl = signal("");
const credential = signal("");
const authType = signal<AuthType>("none");
const authName = signal("x-api-key");
const sourceError = signal(false);

/** Opens the form for a custom MCP, OpenAPI or GraphQL source; each start fills the fields afresh. */
export function beginSource(kind: SourceKind, preset?: Preset) {
  sourceName.set(preset?.name ?? "");
  sourceUrl.set(preset?.url ?? "");
  credential.set("");
  authType.set(preset ? "bearer" : "none");
  authName.set("x-api-key");
  sourceError.set(false);
  go({ name: "source", kind, preset });
}

const placeholders = { mcp: "https://example.com/mcp", graphql: "https://example.com/graphql", api: "https://example.com/openapi.json" };
const fallbackNames = { mcp: "Custom connector", graphql: "GraphQL", api: "Custom connector" };

/** The fields of a custom MCP, OpenAPI, or GraphQL connector. */
export function SourceForm(props: { kind: SourceKind; preset?: Preset }) {
  const adding = signal(false);
  const error = signal<string | null>(null);
  const custom = () => !props.preset;
  const add = async () => {
    if (!sourceUrl().trim()) {
      sourceError.set(true);
      return;
    }
    if (adding()) return;
    adding.set(true);
    error.set(null);
    try {
      await addSource(sourceName().trim() || (props.preset?.name ?? fallbackNames[props.kind]), props.kind, sourceUrl().trim());
      credential.set("");
      showManage();
    } catch (e) {
      error.set(failureText(e));
    } finally {
      adding.set(false);
    }
  };
  return (
    <View class="max-w-xl gap-4">
      <Field label="Name">
        <Input
          accessibilityLabel="Name"
          value={sourceName()}
          onChange={({ value }) => sourceName.set(value)}
          readonly={adding()}
          autoFocus
        />
      </Field>
      <If when={!props.preset?.url}>
        <Field label="URL">
          <Input
            accessibilityLabel="URL"
            value={sourceUrl()}
            onChange={({ value }) => {
              sourceUrl.set(value);
              sourceError.set(false);
            }}
            readonly={adding()}
            placeholder={props.preset?.urlPlaceholder ?? placeholders[props.kind]}
          />
        </Field>
      </If>
      <If when={custom()}>
        <Field label="Authentication">
          <SelectField
            label="Authentication"
            items={authItems}
            value={authType()}
            disabled={adding()}
            onChange={(v) => authType.set(v as AuthType)}
          />
        </Field>
      </If>
      <If when={custom() && authType() === "header"}>
        <Field label="Header name">
          <Input accessibilityLabel="Header name" value={authName()} onChange={({ value }) => authName.set(value)} readonly={adding()} />
        </Field>
      </If>
      <If when={!custom() || authType() !== "none"}>
        <Field label={props.preset ? "Bearer token" : "Credential"}>
          <Input
            accessibilityLabel={props.preset ? "Bearer token" : "Credential"}
            masked
            value={credential()}
            onChange={({ value }) => credential.set(value)}
            readonly={adding()}
          />
          <Text class="text-sm text-muted-foreground">Credentials are encrypted and never sent to the model.</Text>
        </Field>
      </If>
      <If when={sourceError()}>
        <Text role="alert" class="text-destructive">
          Could not install connector
        </Text>
      </If>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void add()} />
      <View class="items-start">
        <TextButton variant="primary" label="Verify and add" busyLabel="Verifying…" loading={adding()} onPress={() => void add()} />
      </View>
    </View>
  );
}

const mcpQuery = signal("");
const mcpResults = signal<{ name: string; endpoint: string }[]>([]);
const mcpSearched = signal(false);
const mcpUrl = signal("");
const mcpUrlOpen = signal(false);

const searchRemote = (text: string) => {
  mcpResults.set(searchMcp(text));
  mcpSearched.set(true);
};

/** Searches the public MCP catalog once on open when `initialQuery` is given. */
export function openMcpBrowse(initialQuery?: string) {
  mcpQuery.set(initialQuery ?? "");
  mcpResults.set([]);
  mcpSearched.set(false);
  mcpUrl.set("");
  if (initialQuery?.trim()) searchRemote(initialQuery);
  go({ name: "mcp", query: initialQuery });
}

export function McpBrowse() {
  const pending = signal<string | null>(null);
  const error = signal<string | null>(null);
  let lastName = "";
  let lastEndpoint = "";
  const connect = async (name: string, endpoint: string) => {
    if (pending()) return;
    lastName = name;
    lastEndpoint = endpoint;
    pending.set(endpoint);
    error.set(null);
    try {
      await addServer(name, endpoint);
    } catch (e) {
      error.set(failureText(e));
    } finally {
      pending.set(null);
    }
  };
  return (
    <View class="gap-6">
      <Text role="header" class="text-lg font-medium text-foreground">
        Add MCP server
      </Text>
      <View class="flex-row gap-2">
        <Input
          accessibilityLabel="Search apps"
          placeholder="Search apps"
          value={mcpQuery()}
          onChange={({ value }) => mcpQuery.set(value)}
          onSubmit={() => mcpQuery().trim() && searchRemote(mcpQuery())}
          class="min-w-0 flex-1"
        />
        <TextButton
          variant="primary"
          label="Search integrations.sh"
          disabled={!mcpQuery().trim()}
          onPress={() => searchRemote(mcpQuery())}
        />
      </View>
      <Each of={mcpResults()} key={(r) => r.endpoint}>
        {(result) => (
          <Row name={result().name}>
            <TextButton
              variant="secondary"
              label={servers().some((server) => server.endpoint === result().endpoint) ? "Connected" : "Connect"}
              busyLabel="Connecting…"
              loading={pending() === result().endpoint}
              disabled={!!pending() || servers().some((server) => server.endpoint === result().endpoint)}
              accessibilityLabel={`Connect ${result().name}`}
              onPress={() => void connect(result().name, result().endpoint)}
            />
          </Row>
        )}
      </Each>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void connect(lastName, lastEndpoint)} />
      <If when={mcpSearched() && mcpResults().length === 0}>
        <Text class="text-muted-foreground">No remote MCP servers found</Text>
      </If>
      <Disclosure label="Add server URL" open={mcpUrlOpen()} onToggle={() => mcpUrlOpen.update((o) => !o)}>
        <View class="gap-3 pt-3">
          <Input
            accessibilityLabel="Server URL"
            value={mcpUrl()}
            onChange={({ value }) => mcpUrl.set(value)}
            placeholder="https://example.com/mcp"
          />
          <View class="items-start">
            <TextButton
              variant="primary"
              label="Connect"
              busyLabel="Connecting…"
              loading={pending() === mcpUrl().trim()}
              disabled={!!pending() || !mcpUrl().trim()}
              onPress={() => void connect("MCP server", mcpUrl().trim())}
            />
          </View>
        </View>
      </Disclosure>
    </View>
  );
}

/** The sources the + menu offers first: a custom MCP server, OpenAPI, GraphQL, then the presets. */
export const sourceChoices = (): { label: string; kind: SourceKind; preset?: Preset }[] => [
  { label: "MCP server", kind: "mcp" },
  { label: "OpenAPI", kind: "api" },
  { label: "GraphQL", kind: "graphql" },
  ...presets().map((preset) => ({ label: preset.name, kind: "mcp" as const, preset })),
];
