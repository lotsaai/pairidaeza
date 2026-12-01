// Settings take over the window. Wide windows: the sections in a sidebar beside the one shown.
// Phones: the sections as a list, each pushed as a page of the settings stack.
import { type JSX, platform, Scroll, Text, View } from "nsh";
import { Button, NavPage, NavStack } from "nsh/base";
import { Modal } from "../components/ui/Modal";
import { AccountAvatar } from "../components/ui/AccountAvatar";

import { Icon } from "../components/ui/Icon";
import { IconButton } from "../components/ui/IconButton";
import { type IconName } from "../components/ui/icons";
import { NavRow } from "../components/ui/NavRow";

import { overlay, type SettingsSection, settingsNav, wide } from "../nav";
import { currentAccount } from "../store";
import { ApprovalsSettings } from "./settings/Approvals";
import { ComputerSettings } from "./settings/Computer";
import { GeneralSettings } from "./settings/General";
import { MemorySettings } from "./settings/Memory";
import { ModelsSettings } from "./settings/Models";
import { OrganizationSettings } from "./settings/Organization";
import { UpdatesSettings } from "./settings/Updates";
import { UsageSettings } from "./settings/Usage";
import { VaultSettings } from "./settings/Vault";
import { VoiceSettings } from "./settings/Voice";

/** The sections in nav order, with the line under a page's title where the name alone doesn't say what it is for. */
const sections: { id: SettingsSection; label: string; icon: IconName; description?: string }[] = [
  { id: "general", label: "General", icon: "settings" },
  { id: "models", label: "Models", icon: "cpu", description: "Which LLMs your bots use." },
  { id: "approvals", label: "Approvals", icon: "shield-check", description: "When bots check with you before acting." },
  { id: "vault", label: "Vault", icon: "key-round", description: "Logins and keys your bots can use." },
  { id: "memory", label: "Memory", icon: "brain", description: "What your bots remember between chats." },
  { id: "voice", label: "Voice", icon: "volume-2", description: "Calls, dictation, and replies read aloud." },
  { id: "computer", label: "Computers", icon: "monitor" },
  { id: "usage", label: "Usage", icon: "gauge" },
  { id: "organization", label: "Organization", icon: "building-2" },
  { id: "updates", label: "Updates", icon: "cloud-download" },
];

/** The close button's name, by the section shown. */
const closeLabel = () =>
  ({ models: "Close model settings", memory: "Close memory settings", voice: "Close voice settings" })[shown() as string] ??
  "Close user settings";
const sectionOf = (id: SettingsSection) => sections.find((s) => s.id === id)!;

/** The section shown: the stack's top, General while at its root (wide windows show a page there). */
const shown = (): SettingsSection => {
  const top = settingsNav.routes().at(-1)!;
  return top.name === "root" ? "general" : top.name;
};
const show = (id: SettingsSection) => settingsNav.setRoutes([{ name: "root" }, { name: id }]);
const close = () => {
  if (overlay() === "settings") overlay.set(null);
};

const pages: Record<SettingsSection, () => JSX.Element> = {
  general: GeneralSettings,
  organization: OrganizationSettings,
  models: ModelsSettings,
  voice: VoiceSettings,
  approvals: ApprovalsSettings,
  vault: VaultSettings,
  memory: MemorySettings,
  usage: UsageSettings,
  computer: ComputerSettings,
  updates: UpdatesSettings,
};

function Body(props: { id: SettingsSection }) {
  const Page = pages[props.id];
  // Memory and Usage take the full width; every other page keeps the settings column.
  return (
    <View class={`w-full gap-8 ${props.id === "memory" || props.id === "usage" ? "" : "max-w-2xl"}`}>
      <Page />
    </View>
  );
}

/** Wide windows: the sections down the side, the shown one's title, its line and the close button above it. */
function Wide() {
  const section = () => sectionOf(shown());
  return (
    <View class="min-h-0 flex-1 flex-row">
      <View class="w-[200px] gap-1 border-e border-border bg-sidebar px-3 py-4" role="navigation" accessibilityLabel="Settings">
        <Each of={sections} key={(s) => s.id}>
          {(s) => (
            <Button
              accessibilityLabel={s().label}
              selected={shown() === s().id}
              onPress={() => show(s().id)}
              class="group flex-row items-center gap-2.5 rounded-lg px-2.5 py-2 hover:bg-accent selected:bg-accent"
            >
              <Icon name={s().icon} size={16} tone={shown() === s().id ? "accent-foreground" : "muted-foreground"} />
              <Text class="text-sm text-muted-foreground group-hover:text-foreground group-selected:text-accent-foreground">
                {s().label}
              </Text>
            </Button>
          )}
        </Each>
      </View>
      <View class="min-h-0 min-w-0 flex-1">
        <View class="flex-row items-start justify-between gap-4 border-b border-border px-8 pt-7 pb-5">
          <View class="min-w-0 flex-1">
            <Text role="header" class="text-xl font-medium text-foreground">
              {section().label}
            </Text>
            <If when={section().description}>{(d) => <Text class="mt-1 text-sm text-muted-foreground">{d()}</Text>}</If>
          </View>
          <IconButton icon="x" label={closeLabel()} onPress={close} />
        </View>
        <Each of={[shown()]} key={(id) => id}>
          {(id) => (
            <Scroll class="flex-1" contentClass="px-8 pt-6 pb-8">
              <Body id={id()} />
            </Scroll>
          )}
        </Each>
      </View>
    </View>
  );
}

/** The header desktops and the web draw on phone-sized windows; iOS and Android show the system's from `title`. */
function Header(props: { title: string }) {
  return (
    <View class="h-14 flex-row items-center gap-2 border-b border-border px-3">
      <View class="w-9">
        <If when={settingsNav.routes().length > 1} else={<IconButton icon="chevron-left" label="Back to workspace" onPress={close} />}>
          <IconButton icon="chevron-left" label="Back" onPress={() => settingsNav.pop()} />
        </If>
      </View>
      <Text role="header" class="flex-1 text-center font-semibold text-foreground">
        {props.title}
      </Text>
      <IconButton icon="x" label={closeLabel()} onPress={close} />
    </View>
  );
}

function Page(props: { title: string; children: JSX.Element }) {
  return (
    <NavPage
      title={props.title}
      header={platform.desktop ? <Header title={props.title} /> : undefined}
      headerLeft={
        !platform.desktop && settingsNav.routes().length === 1 ? (
          <IconButton icon="chevron-left" label="Back to workspace" onPress={close} />
        ) : undefined
      }
      headerRight={platform.desktop ? undefined : <IconButton icon="x" label={closeLabel()} onPress={close} />}
      ios={{ headerRightSystemItem: "close" }}
      class="bg-background"
    >
      <Scroll class="flex-1" contentClass="gap-6 p-4 pb-[env(safe-area-inset-bottom)]">
        {props.children}
      </Scroll>
    </NavPage>
  );
}

function Root() {
  return (
    <Page title="Settings">
      <View class="flex-row items-center gap-3 px-1">
        <AccountAvatar name={currentAccount().name} size={44} />
        <View class="flex-1 gap-0.5">
          <Text class="font-medium text-foreground">{currentAccount().name}</Text>
          <Text class="text-sm text-muted-foreground">{currentAccount().email}</Text>
        </View>
      </View>
      <View class="gap-1">
        <Each of={sections} key={(s) => s.id}>
          {(s) => <NavRow icon={s().icon} label={s().label} onPress={() => settingsNav.push({ name: s().id })} />}
        </Each>
      </View>
    </Page>
  );
}

/** Phones: the list, each section pushed as a page with a way back. */
function Narrow() {
  return (
    <NavStack state={settingsNav} class="flex-1">
      {(route) => {
        if (route.name === "root") return <Root />;
        const section = sectionOf(route.name);
        return (
          <Page title={section.label}>
            <If when={section.description}>{(d) => <Text class="px-1 text-sm text-muted-foreground">{d()}</Text>}</If>
            <Body id={section.id} />
          </Page>
        );
      }}
    </NavStack>
  );
}

export function SettingsModal() {
  return (
    <Modal
      open={overlay() === "settings"}
      onOpenChange={({ open }) => (open ? overlay.set("settings") : close())}
      closeOnEscape={wide()}
      onCancel={() => {
        if (wide()) return;
        if (settingsNav.routes().length > 1) settingsNav.pop();
        else close();
      }}
      size={wide() ? "2xl" : "full"}
      flush
      testID="settings"
    >
      <If when={wide()} else={<Narrow />}>
        <Wide />
      </If>
    </Modal>
  );
}
