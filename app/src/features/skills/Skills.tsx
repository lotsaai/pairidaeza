// Skills: the SKILL.md files bots can use. Your skills list, then an editor for the one opened.
// Skipped until there is a backend: Templates, From GitHub, and the plugin skill pack Browse list.
import { Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Modal } from "../../components/Modal";
import { Input } from "../../components/Input";
import { FailureNote } from "../../components/FailureNote";

import { Icon } from "../../components/Icon";

import { SectionTitle } from "../../components/SectionTitle";
import { Spinner } from "../../components/Spinner";
import { TextButton } from "../../components/TextButton";
import { createOverlay } from "../shell";
import { failureText } from "../../components/FailureNote";
import { allSkills, createSkill, deleteSkill, saveSkill, type Skill } from "./state";

/** The skill in the editor, or null for the list. */
const openId = signal<string | null>(null);
const draft = signal("");
/** The first Delete press arms it; the second deletes. */
const confirmingDelete = signal(false);

const current = () => allSkills().find((k) => k.id === openId());

function edit(skill: Skill) {
  draft.set(skill.content);
  confirmingDelete.set(false);
  openId.set(skill.id);
}

const closeEditor = () => {
  openId.set(null);
  confirmingDelete.set(false);
};

export const skillsOverlay = createOverlay();

function close() {
  closeEditor();
  skillsOverlay.close();
}

function PluginBadge() {
  return (
    <View class="rounded-full bg-secondary px-2 py-0.5">
      <Text class="text-xs text-muted-foreground">Plugin</Text>
    </View>
  );
}

function Editor(props: { skill: Skill }) {
  const readOnly = () => props.skill.source === "plugin";
  /** Which of the editor's saves runs, and why the last one failed. */
  const running = signal<"save" | "delete" | null>(null);
  const error = signal<string | null>(null);
  const pending = () => running() !== null;
  const save = async () => {
    if (!draft().trim()) return;
    running.set("save");
    error.set(null);
    try {
      await saveSkill(props.skill.id, draft());
      closeEditor();
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  const remove = async () => {
    if (!confirmingDelete()) return confirmingDelete.set(true);
    running.set("delete");
    error.set(null);
    try {
      await deleteSkill(props.skill.id);
      closeEditor();
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      running.set(null);
    }
  };
  return (
    <View class="gap-3">
      <View class="min-h-7 flex-row items-center gap-2">
        <Text class="flex-1 font-medium text-popover-foreground">{props.skill.name}</Text>
        <If when={readOnly()}>
          <PluginBadge />
        </If>
      </View>
      <Input
        multiline
        value={draft()}
        onChange={({ value }) => draft.set(value)}
        readonly={readOnly() || pending()}
        accessibilityLabel="SKILL.md"
        variant="code"
        class="min-h-48"
      />
      <FailureNote message={error()} onDismiss={() => error.set(null)} />
      <View class="flex-row items-center gap-2">
        <If when={!readOnly()}>
          <TextButton label="Save" variant="primary" loading={running() === "save"} busyLabel="Saving…" onPress={() => void save()} />
        </If>
        <TextButton label={readOnly() ? "Close" : "Cancel"} disabled={pending()} onPress={closeEditor} />
        <View class="flex-1" />
        <If when={!readOnly()}>
          <TextButton
            label={confirmingDelete() ? "Confirm delete" : "Delete"}
            variant="ghost"
            loading={running() === "delete"}
            busyLabel="Deleting…"
            onPress={() => void remove()}
          />
        </If>
      </View>
    </View>
  );
}

function SkillList() {
  const creating = signal(false);
  const error = signal<string | null>(null);
  /** A new skill opens in the editor once it is saved. */
  const create = async () => {
    creating.set(true);
    error.set(null);
    try {
      edit(await createSkill());
    } catch (failure) {
      error.set(failureText(failure));
    } finally {
      creating.set(false);
    }
  };
  return (
    <View class="gap-2">
      <SectionTitle>Your skills</SectionTitle>
      <If when={allSkills().length === 0}>
        <Text class="px-1 text-muted-foreground">No skills yet</Text>
      </If>
      <Each of={allSkills()} key={(k) => k.id}>
        {(skill) => (
          <Button onPress={() => edit(skill())} class="gap-0.5 rounded-(--radius) px-2.5 py-2 hover:bg-accent active:bg-accent">
            <View class="flex-row items-center justify-between gap-3">
              <Text class="min-w-0 flex-1 truncate text-popover-foreground">{skill().name}</Text>
              <If when={skill().source === "plugin"}>
                <PluginBadge />
              </If>
            </View>
            <Text class="truncate text-sm text-muted-foreground">{skill().description}</Text>
          </Button>
        )}
      </Each>
      <Button
        onPress={() => void create()}
        disabled={creating()}
        busy={creating()}
        class="min-h-11 flex-row items-center justify-between rounded-(--radius) px-2.5 py-2 hover:bg-accent active:bg-accent disabled:opacity-40"
      >
        <Text class="text-popover-foreground">New skill</Text>
        <If when={creating()} else={<Icon name="plus" size={16} tone="muted-foreground" />}>
          <Spinner />
        </If>
      </Button>
      <FailureNote message={error()} onDismiss={() => error.set(null)} onRetry={() => void create()} class="px-1" />
    </View>
  );
}

export function SkillsDialog() {
  return (
    <Modal
      open={skillsOverlay.shown()}
      onOpenChange={({ open }) => !open && close()}
      size="xl"
      flush
      class="mt-16 h-[80%]"
      title="Skills"
      dismissLabel="Close skills"
      onDismiss={close}
    >
      <Scroll keyboardShouldPersistTaps="handled" class="flex-1" contentClass="p-5">
        <If when={current()} else={<SkillList />}>
          {(skill) => <Editor skill={skill()} />}
        </If>
      </Scroll>
    </Modal>
  );
}
