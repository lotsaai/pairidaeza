import { cleanup, effect, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { RequestError } from "../../../lib/auth";
import { failureText, FailureNote } from "../../../components/FailureNote";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { ProviderSettingsForm } from "../components/ProviderSettingsForm";
import { Segmented } from "../../../components/Segmented";
import { SelectField } from "../../../components/SelectField";
import { TextButton } from "../../../components/TextButton";
import { Tooltip } from "../../../components/Tooltip";
import { needsServer } from "../../../components/needsServer";
import { type MemoryDoc, type MemoryScope } from "pairidaeza/native";
import { config, connect, disconnect, docs, providers, removeDoc, saveDoc, setScope, update } from "../state";

type Scope = MemoryScope;
type Doc = MemoryDoc;

const adding = signal(false);
const editing = signal(false);
const openId = signal<string | null>(null);
const draft = signal("");
const confirmingDelete = signal(false);
const closeDoc = () => {
  openId.set(null);
  confirmingDelete.set(false);
};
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

/** The space's shared memory documents. */
function SharedMemory() {
  const running = signal<"save" | "delete" | null>(null);
  const failed = signal<"save" | "delete" | null>(null);
  const error = signal<string | null>(null);
  const conflicted = signal(false);
  const docBusy = () => running() !== null;
  const save = async (id: string) => {
    running.set("save");
    error.set(null);
    try {
      await saveDoc(id, draft());
      closeDoc();
    } catch (failure) {
      failed.set("save");
      conflicted.set(failure instanceof RequestError && failure.code === "conflict");
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  const remove = async (id: string) => {
    running.set("delete");
    error.set(null);
    try {
      await removeDoc(id);
      closeDoc();
    } catch (failure) {
      failed.set("delete");
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  const open = (doc: Doc) => {
    error.set(null);
    conflicted.set(false);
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
        <FailureNote
          message={error()}
          onDismiss={() => error.set(null)}
          onRetry={
            !conflicted()
              ? () => {
                  const id = openId();
                  if (id) void (failed() === "delete" ? remove(id) : save(id));
                }
              : undefined
          }
        />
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
                      loading={running() === "save"}
                      onPress={() => void save(doc().id)}
                    />
                    <TextButton label="Cancel" variant="ghost" disabled={docBusy()} onPress={closeDoc} />
                    <If when={doc().path !== "MEMORY.md"}>
                      <View class="ms-auto">
                        <TextButton
                          label={confirmingDelete() ? "Confirm delete" : "Delete"}
                          variant="danger"
                          disabled={docBusy()}
                          loading={running() === "delete"}
                          onPress={() => (confirmingDelete() ? void remove(doc().id) : confirmingDelete.set(true))}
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
  const running = signal<"connect" | "update" | "scope" | "disconnect" | null>(null);
  const error = signal<string | null>(null);
  const retry = signal<(() => void) | null>(null);
  const busy = () => running() !== null;
  const connectProvider = async (provider: string, settings: Record<string, string>, scope: Scope) => {
    running.set("connect");
    error.set(null);
    try {
      await connect(provider, settings, scope);
      adding.set(false);
    } catch (failure) {
      error.set(failureText(failure));
      retry.set(() => void connectProvider(provider, settings, scope));
    } finally {
      running.set(null);
    }
  };
  const updateProvider = async (settings: Record<string, string>) => {
    running.set("update");
    error.set(null);
    try {
      await update(settings);
      editing.set(false);
    } catch (failure) {
      error.set(failureText(failure));
      retry.set(() => void updateProvider(settings));
    } finally {
      running.set(null);
    }
  };
  const changeScope = async (scope: Scope) => {
    running.set("scope");
    error.set(null);
    try {
      await setScope(scope);
    } catch (failure) {
      error.set(failureText(failure));
      retry.set(() => void changeScope(scope));
    } finally {
      running.set(null);
    }
  };
  const disconnectProvider = async () => {
    running.set("disconnect");
    error.set(null);
    try {
      await disconnect();
      adding.set(false);
      editing.set(false);
    } catch (failure) {
      error.set(failureText(failure));
      retry.set(() => void disconnectProvider());
    } finally {
      running.set(null);
    }
  };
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
  const resetFailure = () => error.set(null);
  return (
    <View class="w-full max-w-2xl gap-5">
      <FailureNote message={error()} onDismiss={resetFailure} onRetry={retry() ?? undefined} />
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
                        onSubmit={(draftValues) => void connectProvider(d().id, draftValues.settings, defaultScope())}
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
                  if (scope !== defaultScope()) void changeScope(scope);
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
                    loading={running() === "disconnect"}
                    onPress={() => void disconnectProvider()}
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
                      onSubmit={(draftValues) => void updateProvider(draftValues.settings)}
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
