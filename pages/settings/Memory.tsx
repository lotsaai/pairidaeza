import { cleanup, effect, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { defineNamespace } from "../../api";
import { Field } from "../../components/ui/Field";
import { IconButton } from "../../components/ui/IconButton";
import { Input } from "../../components/ui/Input";
import { ProviderSettingsForm, type SettingsField } from "../../components/settings/ProviderSettingsForm";
import { Segmented } from "../../components/ui/Segmented";
import { SelectField } from "../../components/ui/SelectField";
import { TextButton } from "../../components/ui/TextButton";
import { Tooltip } from "../../components/ui/Tooltip";
import { dismiss, failedOp, isPending, onConfirmed } from "../../ops";
import { needsServer } from "../../components/settings/needsServer";

type Scope = "isolated" | "shared";
type Provider = { id: string; displayName: string; fields: SettingsField[] };
type Config = { provider: string; settings: Record<string, string>; defaultMemoryScope: Scope; connectionLabel: string };
type Doc = { id: string; path: string; content: string; revision: number };
type MemoryState = { providers: Provider[]; config: Config | null; docs: Doc[] };

const memory = defineNamespace<MemoryState>("memory", { providers: [], config: null, docs: [] });
const providers = memory.field("providers");
const config = memory.field("config");
const docs = memory.field("docs");

/** One line naming a connection, written by the provider (rakazo packages/adapters/src/providers/memory/*-memory.ts `connectionLabel`). */
function connectionLabel(provider: string, settings: Record<string, string>): string {
  const selfHosted = `Self-hosted (${settings.baseUrl})`;
  switch (provider) {
    case "supermemory":
      return settings.mode === "cloud" ? "Supermemory Cloud" : selfHosted;
    case "serenity":
      return `${settings.brainLabel?.trim() || (settings.endpoint ?? "Serenity")}, ${settings.allowWrites === "true" ? "read/write" : "recall only"}`;
    case "honcho":
      return settings.mode === "local"
        ? [selfHosted, settings.workspaceId].filter(Boolean).join(", ")
        : settings.workspaceId
          ? `Honcho Cloud (${settings.workspaceId})`
          : "Honcho Cloud";
    case "hindsight":
      return settings.mode === "local" ? selfHosted : "Hindsight Cloud";
    default:
      return "Mnemoverse";
  }
}

// Connecting, editing, the scope and disconnecting change what bots can reach: each waits for the server. The entered keys are never part of an operation.
const configKinds = ["memory.connect", "memory.update", "memory.scope", "memory.disconnect"];
const connect = (provider: string, settings: Record<string, string>, scope: Scope) =>
  memory.run({
    kind: "memory.connect",
    mode: "pessimistic",
    fields: ["config"],
    target: provider,
    apply: (s) => ({
      ...s,
      config: { provider, settings, defaultMemoryScope: scope, connectionLabel: connectionLabel(provider, settings) },
    }),
  });
const update = (settings: Record<string, string>) =>
  memory.run({
    kind: "memory.update",
    mode: "pessimistic",
    fields: ["config"],
    apply: (s) =>
      s.config ? { ...s, config: { ...s.config, settings, connectionLabel: connectionLabel(s.config.provider, settings) } } : s,
  });
const setScope = (value: Scope) =>
  memory.run({
    kind: "memory.scope",
    mode: "pessimistic",
    fields: ["config"],
    apply: (s) => (s.config ? { ...s, config: { ...s.config, defaultMemoryScope: value } } : s),
  });
const disconnect = () =>
  memory.run({
    kind: "memory.disconnect",
    mode: "pessimistic",
    fields: ["config"],
    apply: (s) => (s.config === null ? s : { ...s, config: null }),
  });
const saveDoc = (id: string, content: string) =>
  memory.run({
    kind: "memory.saveDoc",
    mode: "pessimistic",
    fields: ["docs"],
    apply: (s) => ({ ...s, docs: s.docs.map((doc) => (doc.id === id ? { ...doc, content, revision: doc.revision + 1 } : doc)) }),
  });
const removeDoc = (id: string) =>
  memory.run({
    kind: "memory.removeDoc",
    mode: "pessimistic",
    fields: ["docs"],
    apply: (s) => ({ ...s, docs: s.docs.filter((doc) => doc.id !== id) }),
  });

const adding = signal(false);
const editing = signal(false);
const openId = signal<string | null>(null);
const draft = signal("");
const confirmingDelete = signal(false);
onConfirmed("pages/settings/Memory", "memory.connect", () => adding.set(false));
onConfirmed("pages/settings/Memory", "memory.disconnect", () => {
  adding.set(false);
  editing.set(false);
});
onConfirmed("pages/settings/Memory", "memory.update", () => editing.set(false));
const closeDoc = () => {
  openId.set(null);
  confirmingDelete.set(false);
};
onConfirmed("pages/settings/Memory", "memory.saveDoc", closeDoc);
onConfirmed("pages/settings/Memory", "memory.removeDoc", closeDoc);

const busy = () => isPending({ kind: configKinds });
const nameOf = (id: string | undefined) => providers().find((entry) => entry.id === id)?.displayName ?? id;

function ScopePicker(props: { value: Scope; onChange: (scope: Scope) => void; disabled: boolean }) {
  return (
    <Field label="Default scope">
      <Segmented
        class="w-full"
        disabled={props.disabled}
        value={props.value}
        options={[
          { value: "isolated", label: "Isolated" },
          { value: "shared", label: "Shared" },
        ]}
        onChange={props.onChange}
      />
    </Field>
  );
}

/** The space's shared memory documents (rakazo's SpaceMemorySection). */
function SharedMemory() {
  const docBusy = () => isPending({ kind: ["memory.saveDoc", "memory.removeDoc"] });
  const conflicted = () => failedOp({ kind: "memory.saveDoc" })?.error?.code === "conflict";
  const error = () => {
    const failed = failedOp({ kind: ["memory.saveDoc", "memory.removeDoc"] });
    if (!failed || conflicted()) return null;
    return failed.kind === "memory.removeDoc" ? "Could not remove" : "Could not save";
  };
  const open = (doc: Doc) => {
    const failed = failedOp({ kind: "memory.saveDoc" });
    if (failed) dismiss(failed.id);
    openId.set(doc.id);
    draft.set(doc.content);
    confirmingDelete.set(false);
  };
  const rows = () => Math.min(16, Math.max(4, draft().split("\n").length + 1));
  return (
    <View class="rounded-xl border border-border px-4 py-4">
      <Text role="header" class="text-lg font-medium text-foreground">
        Shared memory
      </Text>
      <Text class="mt-1 text-[13px] text-muted-foreground">Every bot in this space reads these notes and keeps them up to date.</Text>
      <View class="mt-3">
        <If when={error()}>
          {(message) => (
            <Text role="alert" class="pb-2 text-[13px] text-destructive">
              {message()}
            </Text>
          )}
        </If>
        <If when={conflicted()}>
          <Text role="alert" class="pb-2 text-[13px] text-destructive">
            Document changed. Reopen to edit the latest version.
          </Text>
        </If>
        <If when={docs().length === 0 && !error()}>
          <Text class="py-1 text-[13px] text-muted-foreground">Nothing remembered yet</Text>
        </If>
        <Each of={docs()} key={(doc) => doc.id}>
          {(doc, index) => (
            <View class={index() === docs().length - 1 ? "" : "border-b border-border"}>
              <View class="flex-row items-center gap-2">
                <Button
                  accessibilityLabel={doc().path}
                  disabled={docBusy()}
                  onPress={() => (openId() === doc().id ? closeDoc() : open(doc()))}
                  class="-ms-2 min-w-0 flex-1 flex-row items-center justify-start rounded-md px-2 py-2.5 hover:bg-accent disabled:opacity-40"
                >
                  <Text class="min-w-0 shrink truncate text-sm text-foreground">{doc().path}</Text>
                </Button>
                <View tooltip={<Tooltip label="Download" />}>
                  <IconButton icon="download" label="Download" disabled={docBusy()} onPress={() => needsServer("Download")} />
                </View>
              </View>
              <If when={openId() === doc().id}>
                <View class="gap-2 pb-2">
                  <Input
                    multiline
                    variant="code"
                    class="mt-2 w-full text-[13px]"
                    style={{ height: rows() * 21 + 16 }}
                    accessibilityLabel={doc().path}
                    readonly={docBusy()}
                    value={draft()}
                    onChange={(e) => draft.set(e.value)}
                  />
                  <View class="flex-row items-center gap-2">
                    <TextButton
                      label="Save"
                      variant="secondary"
                      disabled={conflicted() || draft() === doc().content}
                      busy={isPending({ kind: "memory.saveDoc" })}
                      onPress={() => void saveDoc(doc().id, draft())}
                    />
                    <TextButton label="Cancel" variant="ghost" disabled={docBusy()} onPress={closeDoc} />
                    <If when={doc().path !== "MEMORY.md"}>
                      <View class="ms-auto">
                        <TextButton
                          label={confirmingDelete() ? "Confirm delete" : "Delete"}
                          variant="danger"
                          disabled={docBusy()}
                          onPress={() => (confirmingDelete() ? void removeDoc(doc().id) : confirmingDelete.set(true))}
                        />
                      </View>
                    </If>
                  </View>
                </View>
              </If>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

export function MemorySettings() {
  const selectedProvider = signal<string | undefined>(config()?.provider);
  const defaultScope = signal<Scope>(config()?.defaultMemoryScope ?? "isolated");
  cleanup(() => {
    adding.set(false);
    editing.set(false);
    closeDoc();
  });
  effect(() => {
    const current = config();
    if (!current) return;
    selectedProvider.set(current.provider);
    defaultScope.set(current.defaultMemoryScope);
  });
  const descriptor = () =>
    providers().find((entry) => entry.id === (config()?.provider ?? selectedProvider())) ?? (config() ? undefined : providers()[0]);
  const error = () => {
    const failed = failedOp({ kind: configKinds });
    if (!failed) return null;
    switch (failed.kind) {
      case "memory.connect":
        return `Could not connect ${nameOf(failed.target)}`;
      case "memory.update":
        return `Could not save ${nameOf(config()?.provider)}`;
      case "memory.scope":
        return "Could not update the default memory scope";
      default:
        return "Could not disconnect memory provider";
    }
  };
  const resetFailure = () => {
    const failed = failedOp({ kind: configKinds });
    if (failed) dismiss(failed.id);
  };
  return (
    <View class="w-full max-w-2xl gap-5">
      <If when={error()}>
        {(message) => (
          <Text role="alert" class="text-[13px] text-destructive">
            {message()}
          </Text>
        )}
      </If>
      <SharedMemory />
      <If
        when={config()}
        else={
          <If
            when={adding()}
            else={
              <View class="items-start">
                <TextButton label="Connect memory provider" onPress={() => adding.set(true)} />
              </View>
            }
          >
            <If
              when={descriptor()}
              else={<Text class="text-[13px] text-destructive">The selected memory provider is not available in this build.</Text>}
            >
              {(d) => (
                <View class="rounded-xl border border-border px-4 py-4">
                  <Text role="header" class="text-lg font-medium text-foreground">
                    Provider
                  </Text>
                  <If when={providers().length > 1} else={<Text class="mt-3 text-sm text-foreground">{d().displayName}</Text>}>
                    <View class="mt-3">
                      <SelectField
                        label="Provider"
                        class="w-full"
                        disabled={busy()}
                        value={d().id}
                        items={providers().map((entry) => ({ value: entry.id, title: entry.displayName }))}
                        onChange={(value) => selectedProvider.set(value)}
                      />
                    </View>
                  </If>
                  <Text class="mt-3 text-[13px] text-muted-foreground">
                    An external memory service for storing and recalling context across chats.
                  </Text>
                  <Each of={[d().id]} key={(id) => id}>
                    {() => (
                      <ProviderSettingsForm
                        fields={d().fields}
                        busy={busy()}
                        onSubmit={(draftValues) => void connect(d().id, draftValues.settings, defaultScope())}
                        advancedSettings={
                          <View class="mt-4">
                            <ScopePicker value={defaultScope()} disabled={busy()} onChange={(scope) => defaultScope.set(scope)} />
                          </View>
                        }
                      />
                    )}
                  </Each>
                </View>
              )}
            </If>
          </If>
        }
      >
        {(current) => (
          <View class="rounded-xl border border-border px-4 py-4">
            <View class="flex-row items-center justify-between gap-3">
              <Text role="header" class="text-lg font-medium text-foreground">
                {nameOf(current().provider)}
              </Text>
              <Text class="text-[13px] text-success">Connected</Text>
            </View>
            <Text class="mt-1 text-[13px] text-muted-foreground">{current().connectionLabel ?? current().provider}</Text>
            <View class="mt-4">
              <ScopePicker
                value={defaultScope()}
                disabled={busy()}
                onChange={(scope) => {
                  if (scope !== defaultScope()) void setScope(scope);
                }}
              />
            </View>
            <If
              when={editing() ? descriptor() : undefined}
              else={
                <View class="mt-5 flex-row gap-2">
                  <If when={descriptor()}>
                    <TextButton label="Edit" disabled={busy()} onPress={() => editing.set(true)} />
                  </If>
                  <TextButton
                    label="Disconnect"
                    busyLabel="Disconnecting…"
                    disabled={busy()}
                    busy={isPending({ kind: "memory.disconnect" })}
                    onPress={() => void disconnect()}
                  />
                </View>
              }
            >
              {(d) => (
                <Each of={[d().id]} key={(id) => id}>
                  {() => (
                    <ProviderSettingsForm
                      fields={d().fields}
                      saved={current().settings}
                      busy={busy()}
                      onSubmit={(draftValues) => void update(draftValues.settings)}
                      trailing={
                        <TextButton
                          label="Cancel"
                          variant="ghost"
                          disabled={busy()}
                          onPress={() => {
                            editing.set(false);
                            resetFailure();
                          }}
                        />
                      }
                    />
                  )}
                </Each>
              )}
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
