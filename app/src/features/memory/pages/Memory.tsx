import { batch, linkedSignal, resource, signal, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import type { MemoryConfig, MemoryDoc, MemoryProvider, MemoryScope } from "pairidaeza/native";
import { ConfirmDialog } from "../../../components/ConfirmDialog";
import { Field } from "../../../components/Field";
import { IconButton } from "../../../components/IconButton";
import { Input } from "../../../components/Input";
import { Notice } from "../../../components/Notice";
import { SectionHeading } from "../../../components/SectionHeading";
import { Segmented } from "../../../components/Segmented";
import { SelectField } from "../../../components/SelectField";
import { SettingsPageHeader } from "../../../components/SettingsPageHeader";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { Tooltip } from "../../../components/Tooltip";
import { errorText } from "../../../lib/requests";
import { allSpaces } from "../../spaces";
import { ProviderSettingsForm, type SettingsDraft } from "../components/ProviderSettingsForm";
import {
  connect,
  disconnect,
  downloadDoc,
  isConflict,
  readConfig,
  readDocs,
  readProviders,
  removeDoc,
  saveDoc,
  setScope,
  update,
} from "../state";

type OpenSpace = { id: string; name: string };

const PREVIEW_MAX_LENGTH = 160;
const PREVIEW_SCAN_LIMIT = 4096;
const MEMORY_INDEX_PATH = "MEMORY.md";
const LABELS = { main: "Main memory", archive: "Archive" };

function memoryDocumentLabel(path: string, allPaths?: readonly string[]): string {
  const baseTitle = (value: string) =>
    value === MEMORY_INDEX_PATH ? LABELS.main : value === "ARCHIVE.md" ? LABELS.archive : value.replace(/\.md$/iu, "");
  const base = baseTitle(path);
  if (!allPaths) return base;
  return allPaths.some((other) => other !== path && baseTitle(other) === base) ? path : base;
}

function memoryPreviewLine(content: string): string | null {
  const scanLimit = Math.min(content.length, PREVIEW_SCAN_LIMIT);
  let start = 0;
  while (start < scanLimit) {
    const end = content.indexOf("\n", start);
    const sliceEnd = end === -1 ? scanLimit : Math.min(end, scanLimit);
    const line = content.slice(start, Math.min(sliceEnd, start + PREVIEW_MAX_LENGTH + 64)).trim();
    if (line && !line.startsWith("#")) {
      return line.length > PREVIEW_MAX_LENGTH ? `${line.slice(0, PREVIEW_MAX_LENGTH).trimEnd()}…` : line;
    }
    if (end === -1) break;
    start = end + 1;
  }
  return null;
}

function ScopePicker(props: { value: MemoryScope; onChange: (scope: MemoryScope) => void; disabled: boolean }) {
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

const Skeleton = (props: { class: string }) => <View class={`rounded-md bg-muted ${props.class}`} />;

function SharedNotesSpaceRow(props: { space: OpenSpace; label: string; first: boolean; onOpen: () => void }) {
  const list = resource(({ signal: abort }) => readDocs(props.space.id, abort));
  const docs = () => list() ?? [];
  const preview = () => {
    const primary = docs().find((doc) => doc.path === MEMORY_INDEX_PATH) ?? docs()[0];
    const first = primary ? memoryPreviewLine(primary.content) : null;
    if (first) return first;
    for (const doc of docs()) {
      if (doc.id === primary?.id) continue;
      const line = memoryPreviewLine(doc.content);
      if (line) return line;
    }
    return null;
  };
  return (
    <Pressable
      variant="focusRow"
      divided={!props.first}
      testID={`space-memory-${props.space.id}`}
      accessibilityLabel={props.label}
      onPress={props.onOpen}
      class="w-full flex-row items-center gap-4"
    >
      <View class="min-w-0 flex-1">
        <Text class="truncate font-medium text-foreground">{props.label}</Text>
        <If
          when={list.loading() && list() === undefined}
          else={
            <Text class="mt-0.5 truncate text-sm text-muted-foreground">
              {list.error() !== undefined && docs().length === 0 ? "Could not load" : (preview() ?? "Nothing remembered yet")}
            </Text>
          }
        >
          <Skeleton class="mt-1.5 h-4 w-48" />
        </If>
      </View>
      <If when={docs().length > 1}>
        <Text class="shrink-0 text-sm text-muted-foreground">{`${docs().length} memories`}</Text>
      </If>
    </Pressable>
  );
}

function SharedNotesSettings(props: { onOpenSpace: (space: OpenSpace) => void }) {
  const spaces = () => allSpaces();
  const singleSpace = () => spaces().length === 1;
  return (
    <If when={spaces().length > 0}>
      <View class="gap-3" testID="space-memory-documents">
        <View>
          <SectionHeading variant="heading">Shared memory</SectionHeading>
          <Text class="mt-1 text-sm text-muted-foreground">
            {singleSpace()
              ? "Every bot reads this memory and keeps it up to date."
              : "Every bot in a space reads its memory and keeps it up to date."}
          </Text>
        </View>
        <View class="overflow-hidden rounded-xl bg-muted/50">
          <Each of={spaces()} key={(space) => space.id}>
            {(space, index) => (
              <SharedNotesSpaceRow
                space={{ id: space().id, name: space().name }}
                label={singleSpace() ? "Memory" : space().name}
                first={index() === 0}
                onOpen={() =>
                  props.onOpenSpace(singleSpace() ? { id: space().id, name: "Shared memory" } : { id: space().id, name: space().name })
                }
              />
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}

type DocChange = "save" | "remove" | "download";
type RunDocChange = (kind: DocChange, work: () => Promise<void>) => Promise<void>;

// One document's editor: its draft, the revision the draft started from, and its confirmations, while it stays open.
function SharedNoteEditor(props: {
  spaceId: string;
  doc: MemoryDoc;
  label: string;
  autoFocus: boolean;
  busy: boolean;
  running: DocChange | null;
  run: RunDocChange;
  onSaved: (doc: MemoryDoc) => void;
  onRemoved: (id: string) => void;
  onConflict: () => void;
}) {
  const draft = signal(props.doc.content);
  const revision = signal(props.doc.revision);
  const conflicted = signal(false);
  const confirmingDelete = signal(false);
  const rows = () => Math.min(18, Math.max(6, draft().split("\n").length + 2));

  const save = () =>
    props.run("save", async () => {
      try {
        const saved = await saveDoc(props.spaceId, props.doc.id, draft(), revision());
        batch(() => {
          revision.set(saved.revision);
          conflicted.set(false);
          confirmingDelete.set(false);
        });
        props.onSaved(saved);
      } catch (error) {
        if (!isConflict(error)) throw error;
        conflicted.set(true);
        props.onConflict();
      }
    });
  const remove = () => {
    if (!confirmingDelete()) return confirmingDelete.set(true);
    void props.run("remove", async () => {
      await removeDoc(props.spaceId, props.doc.id);
      props.onRemoved(props.doc.id);
    });
  };

  return (
    <View class="gap-6">
      <If when={conflicted()}>
        <Notice>Document changed. Reopen to edit the latest version.</Notice>
      </If>
      <View>
        <Input
          multiline
          class="w-full bg-background leading-relaxed"
          style={{ height: rows() * 24 + 16 }}
          accessibilityLabel={props.label}
          autoFocus={props.autoFocus}
          readonly={props.busy}
          value={draft()}
          onChange={(e) => draft.set(e.value)}
        />
        <View class="mt-4 flex-row items-center gap-2">
          <If when={props.doc.path !== MEMORY_INDEX_PATH}>
            <TextButton
              label={confirmingDelete() ? "Confirm delete" : "Delete"}
              icon="trash"
              variant="destructive-secondary"
              disabled={props.busy}
              loading={props.running === "remove"}
              onPress={remove}
            />
          </If>
          <View class="ms-auto">
            <TextButton
              label="Save"
              variant="secondary"
              disabled={props.busy || conflicted() || draft() === props.doc.content}
              loading={props.running === "save"}
              onPress={() => void save()}
            />
          </View>
        </View>
      </View>
    </View>
  );
}

function SpaceSharedNotesPage(props: { space: OpenSpace; onBack: () => void }) {
  const list = resource(({ signal: abort }) => readDocs(props.space.id, abort));
  const docs = () => list() ?? [];
  const selectedId = signal<string | null>(null);
  const running = signal<DocChange | null>(null);
  const failed = signal<DocChange | null>(null);
  const busy = () => running() !== null;

  const activeDoc = (): MemoryDoc | null => {
    const selected = selectedId();
    if (selected !== null) return docs().find((doc) => doc.id === selected) ?? null;
    return docs().length === 1 ? (docs()[0] ?? null) : null;
  };
  const showingList = () => docs().length > 1 && !activeDoc();
  async function run(kind: DocChange, work: () => Promise<void>) {
    running.set(kind);
    failed.set(null);
    try {
      await work();
    } catch {
      failed.set(kind);
    } finally {
      running.set(null);
    }
  }

  const actionError = () => {
    const kind = failed();
    return kind === "remove" ? "Could not remove" : kind === "save" ? "Could not save" : kind === "download" ? "Could not load" : null;
  };
  const error = () => actionError() ?? (list.error() !== undefined ? "Could not load" : null);

  function handleBack() {
    if (busy()) return;
    if (docs().length > 1 && activeDoc()) {
      selectedId.set(null);
      failed.set(null);
      return;
    }
    props.onBack();
  }

  const allPaths = () => docs().map((doc) => doc.path);
  const pageTitle = () => {
    const doc = activeDoc();
    return docs().length > 1 && doc ? memoryDocumentLabel(doc.path, allPaths()) : props.space.name;
  };
  const pageSubtitle = () =>
    docs().length > 1 && activeDoc() ? props.space.name : props.space.name === "Shared memory" ? undefined : "Shared memory";

  return (
    <View class="gap-6" testID="space-memory-documents">
      <SettingsPageHeader
        title={pageTitle()}
        subtitle={pageSubtitle()}
        onBack={handleBack}
        trailing={
          <If when={activeDoc()}>
            {(doc) => (
              <View tooltip={<Tooltip label="Download" />}>
                <IconButton
                  icon="download"
                  label="Download"
                  disabled={busy()}
                  onPress={() => void run("download", () => downloadDoc(props.space.id, doc().id))}
                />
              </View>
            )}
          </If>
        }
      />
      <If when={error()}>{(message) => <Notice>{message()}</Notice>}</If>
      <If
        when={!(list.loading() && list() === undefined)}
        else={
          <View class="rounded-xl bg-muted/50 p-4">
            <Skeleton class="h-24 w-full" />
          </View>
        }
      >
        <If
          when={showingList()}
          else={
            <If
              when={activeDoc()}
              else={
                <If when={!error()}>
                  <View class="rounded-xl bg-muted/50 p-4">
                    <Text class="text-sm text-muted-foreground">Nothing remembered yet</Text>
                  </View>
                </If>
              }
            >
              {(doc) => (
                <Each of={[doc().id]} key={(id) => id}>
                  {() => (
                    <SharedNoteEditor
                      spaceId={props.space.id}
                      doc={doc()}
                      label={pageTitle()}
                      autoFocus={docs().length > 1}
                      busy={busy()}
                      running={running()}
                      run={run}
                      onSaved={(saved) => list.mutate(docs().map((entry) => (entry.id === saved.id ? saved : entry)))}
                      onRemoved={(id) => {
                        list.mutate(docs().filter((entry) => entry.id !== id));
                        if (selectedId() === id) selectedId.set(null);
                      }}
                      onConflict={() => list.refetch()}
                    />
                  )}
                </Each>
              )}
            </If>
          }
        >
          <View class="overflow-hidden rounded-xl bg-muted/50">
            <Each of={docs()} key={(doc) => doc.id}>
              {(doc, index) => (
                <Pressable
                  variant="focusRow"
                  divided={index() !== 0}
                  accessibilityLabel={memoryDocumentLabel(doc().path, allPaths())}
                  disabled={busy()}
                  onPress={() => selectedId.set(doc().id)}
                  class="w-full flex-row items-center gap-4"
                >
                  <View class="min-w-0 flex-1">
                    <Text class="truncate font-medium text-foreground">{memoryDocumentLabel(doc().path, allPaths())}</Text>
                    <Text class="mt-0.5 truncate text-sm text-muted-foreground">
                      {memoryPreviewLine(doc().content) ?? "Nothing remembered yet"}
                    </Text>
                  </View>
                </Pressable>
              )}
            </Each>
          </View>
        </If>
      </If>
    </View>
  );
}

type ProviderChange =
  | { kind: "connect"; provider: string; draft: SettingsDraft; scope: MemoryScope }
  | { kind: "update"; draft: SettingsDraft }
  | { kind: "scope"; scope: MemoryScope }
  | { kind: "disconnect" };

export function MemoryProviderSettings(props: { spaceId?: string }) {
  const inSpace = props.spaceId !== undefined;
  const config = resource<MemoryConfig | null>(({ signal: abort }) => readConfig(props.spaceId, abort));
  const providers = resource<MemoryProvider[]>(({ signal: abort }) => readProviders(abort));
  // The saved provider and scope, until the person picks others here.
  const selectedProvider = linkedSignal(() => config()?.provider);
  const defaultScope = linkedSignal<MemoryScope>(() => config()?.defaultMemoryScope ?? "isolated");
  const adding = signal(inSpace);
  const editing = signal(false);
  const confirmingDisconnect = signal(false);
  const running = signal<ProviderChange | null>(null);
  const failure = signal<{ change: ProviderChange; error: Error } | null>(null);
  const busy = () => running() !== null;

  async function change(input: ProviderChange) {
    const scopeBefore = defaultScope();
    running.set(input);
    failure.set(null);
    if (input.kind === "scope") defaultScope.set(input.scope);
    try {
      if (input.kind === "disconnect") {
        await disconnect(props.spaceId);
        config.mutate(null);
      } else {
        config.mutate(
          input.kind === "connect"
            ? await connect(props.spaceId, input.provider, input.draft, input.scope)
            : input.kind === "update"
              ? await update(props.spaceId, input.draft)
              : await setScope(props.spaceId, input.scope),
        );
      }
      confirmingDisconnect.set(false);
      if (input.kind === "disconnect") adding.set(false);
      if (input.kind === "disconnect" || input.kind === "update") editing.set(false);
    } catch (error) {
      if (input.kind === "scope" && defaultScope() === input.scope) defaultScope.set(scopeBefore);
      failure.set({ change: input, error: error instanceof Error ? error : new Error(String(error)) });
      confirmingDisconnect.set(false);
    } finally {
      running.set(null);
    }
  }

  const descriptor = () =>
    providers()?.find((entry) => entry.id === (config()?.provider ?? selectedProvider())) ?? (config() ? undefined : providers()?.[0]);
  const nameOf = (id: string | undefined) => providers()?.find((entry) => entry.id === id)?.displayName ?? id;
  const error = () => {
    const failed = failure();
    if (!failed) return null;
    const { change: input, error: cause } = failed;
    return input.kind === "connect"
      ? errorText(cause, `Could not connect ${nameOf(input.provider)}`)
      : input.kind === "update"
        ? errorText(cause, `Could not save ${nameOf(config()?.provider)}`)
        : input.kind === "scope"
          ? errorText(cause, "Could not update the default memory scope")
          : errorText(cause, "Could not disconnect memory provider");
  };
  const loadError = () => (providers() === undefined && providers.error() !== undefined) || config.error() !== undefined;
  const resetAdding = () => {
    adding.set(false);
    selectedProvider.set(undefined);
    defaultScope.set("isolated");
    failure.set(null);
  };

  return (
    <>
      <If
        when={!loadError()}
        else={
          <View role="alert" class="flex-row items-center gap-2 rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2.5">
            <Text class="min-w-0 flex-1 text-sm text-foreground">{errorText(config.error() ?? providers.error(), "Could not load")}</Text>
            <TextButton
              label="Retry"
              variant="ghost"
              onPress={() => {
                if (providers.error() !== undefined) providers.refetch();
                if (config.error() !== undefined) config.refetch();
              }}
            />
          </View>
        }
      >
        <If
          when={config() !== undefined && providers() !== undefined}
          else={
            <View class="items-start">
              <Spinner size={16} tone="muted-foreground" />
            </View>
          }
        >
          <View class="gap-3">
            <If when={!inSpace}>
              <View class="flex-row items-center justify-between gap-3">
                <SectionHeading variant="heading">Memory provider</SectionHeading>
                <If
                  when={config()}
                  else={
                    <If when={!adding()}>
                      <TextButton label="Connect" icon="plus" variant="secondary" onPress={() => adding.set(true)} />
                    </If>
                  }
                >
                  <Text class="text-sm text-success">Connected</Text>
                </If>
              </View>
            </If>
            <If when={error()}>{(message) => <Notice>{message()}</Notice>}</If>
            <If
              when={config()}
              else={
                <If when={adding()}>
                  <If when={descriptor()} else={<Notice>The selected memory provider is not available in this build.</Notice>}>
                    {(d) => (
                      <View class="rounded-xl bg-muted/50 p-4">
                        <SectionHeading variant="label">Provider</SectionHeading>
                        <If when={(providers()?.length ?? 0) > 1} else={<Text class="mt-3 text-foreground">{d().displayName}</Text>}>
                          <View class="mt-3">
                            <SelectField
                              label="Provider"
                              class="w-full"
                              disabled={busy()}
                              value={d().id}
                              items={(providers() ?? []).map((entry) => ({ value: entry.id, title: entry.displayName }))}
                              onChange={(value) => selectedProvider.set(value)}
                            />
                          </View>
                        </If>
                        <Text class="mt-3 text-sm text-muted-foreground">
                          An external memory service for storing and recalling context across chats.
                        </Text>
                        <Each of={[d().id]} key={(id) => id}>
                          {() => (
                            <ProviderSettingsForm
                              fields={d().fields}
                              busy={busy()}
                              onSubmit={(draft) => void change({ kind: "connect", provider: d().id, draft, scope: defaultScope() })}
                              advancedSettings={
                                <View class="mt-4">
                                  <ScopePicker value={defaultScope()} disabled={busy()} onChange={(scope) => defaultScope.set(scope)} />
                                </View>
                              }
                              trailing={
                                inSpace ? undefined : <TextButton label="Cancel" variant="ghost" disabled={busy()} onPress={resetAdding} />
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
                <View class="rounded-xl bg-muted/50 p-4">
                  <Text class="font-medium text-foreground">{nameOf(current().provider) ?? current().provider}</Text>
                  <Text class="mt-1 text-sm text-muted-foreground">{current().connectionLabel}</Text>
                  <View class="mt-4">
                    <ScopePicker
                      value={defaultScope()}
                      disabled={busy()}
                      onChange={(scope) => {
                        if (scope !== defaultScope()) void change({ kind: "scope", scope });
                      }}
                    />
                  </View>
                  <If
                    when={editing() ? descriptor() : undefined}
                    else={
                      <View class="mt-5 flex-row items-center gap-2">
                        <If when={!inSpace}>
                          <TextButton
                            label="Disconnect"
                            busyLabel="Disconnecting…"
                            variant="secondary"
                            disabled={busy()}
                            loading={running()?.kind === "disconnect"}
                            onPress={() => confirmingDisconnect.set(true)}
                          />
                        </If>
                        <If when={descriptor()}>
                          <View class="ms-auto">
                            <TextButton label="Edit" variant="secondary" disabled={busy()} onPress={() => editing.set(true)} />
                          </View>
                        </If>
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
                            onSubmit={(draft) => void change({ kind: "update", draft })}
                            trailing={
                              <TextButton
                                label="Cancel"
                                variant="ghost"
                                disabled={busy()}
                                onPress={() => {
                                  editing.set(false);
                                  failure.set(null);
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
        </If>
      </If>
      <If when={confirmingDisconnect()}>
        <ConfirmDialog
          onCancel={() => confirmingDisconnect.set(false)}
          title="Disconnect your memory provider?"
          description="Bots in every Space without their own provider stop using it."
          busy={busy()}
          onConfirm={() => void change({ kind: "disconnect" })}
          confirmLabel="Disconnect"
        />
      </If>
    </>
  );
}

export function MemorySettings() {
  const openSpace = signal<OpenSpace | null>(null);
  return (
    <View class="w-full max-w-2xl gap-8" testID="memory-settings">
      <If when={openSpace()} else={<SharedNotesSettings onOpenSpace={(space) => openSpace.set(space)} />}>
        {(space) => (
          <Each of={[space().id]} key={(id) => id}>
            {() => <SpaceSharedNotesPage space={space()} onBack={() => openSpace.set(null)} />}
          </Each>
        )}
      </If>
      <View style={openSpace() ? { display: "none" } : undefined}>
        <MemoryProviderSettings />
      </View>
    </View>
  );
}
