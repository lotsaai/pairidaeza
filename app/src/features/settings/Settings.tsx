// Settings take over the window. Wide windows: the sections in a sidebar beside the one shown.
// Phones: the sections as a list, each pushed as a page of the settings stack.
import { computed, type JSX, platform, Scroll, Text, View } from "nsh";
import { Button, createNavStack, NavPage, NavStack } from "nsh/base";
import { Modal } from "../../components/Modal";

import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import type { IconName } from "../../components/icons";
import { NavRow } from "../../components/NavRow";

import { registry } from "../../lib/registry";
import { createOverlay, wide } from "../shell";

/** A page of settings a feature adds. */
export interface SettingsSection {
  id: string;
  /** Where it sits in the list: lower first. */
  order: number;
  label: string;
  icon: IconName;
  /** The line under its title, where the name alone doesn't say what it is for. */
  description?: string;
  /** The close button's name while it shows; "Close user settings" otherwise. */
  closeLabel?: string;
  /** Takes the full width instead of the settings column. */
  fullWidth?: boolean;
  page: () => JSX.Element;
}

/** Every feature's sections; the list shows them by `order`. */
export const settingsSections = registry<SettingsSection>();
/** What features show above the list's sections on phones. */
export const settingsHeaders = registry<() => JSX.Element>();

const sections = computed(() => [...settingsSections.items()].sort((a, b) => a.order - b.order));

export const settingsOverlay = createOverlay();

type SettingsRoute = { name: "root" } | { name: "section"; id: string };

/** Settings takes over the window with its own stack: on phones a list of sections, each pushed as a page;
 * on wide windows the sections beside the one shown, which is the stack's top (the first section at the root). */
const settingsNav = createNavStack<SettingsRoute>([{ name: "root" }]);

/** Opens settings at its list (the first section beside it on wide windows), or straight at section `id`. */
export function openSettings(id?: string) {
  settingsNav.setRoutes(id ? [{ name: "root" }, { name: "section", id }] : [{ name: "root" }]);
  settingsOverlay.open();
}

/** The section shown: the stack's top, the first section while at its root (wide windows show a page there). */
const shown = (): SettingsSection | undefined => {
  const top = settingsNav.routes().at(-1);
  return !top || top.name === "root" ? sections()[0] : sections().find((s) => s.id === top.id);
};
const closeLabel = () => shown()?.closeLabel ?? "Close user settings";
const show = (id: string) => settingsNav.setRoutes([{ name: "root" }, { name: "section", id }]);
const close = () => settingsOverlay.close();

function Body(props: { section: SettingsSection }) {
  const Page = props.section.page;
  return (
    <View class={`w-full gap-8 ${props.section.fullWidth ? "" : "max-w-2xl"}`}>
      <Page />
    </View>
  );
}

/** Wide windows: the sections down the side, the shown one's title, its line and the close button above it. */
function Wide() {
  return (
    <View class="min-h-0 flex-1 flex-row">
      <View class="w-[200px] gap-1 border-e border-border bg-sidebar px-3 py-4" role="navigation" accessibilityLabel="Settings">
        <Each of={sections()} key={(s) => s.id}>
          {(s) => (
            <Button
              accessibilityLabel={s().label}
              selected={shown()?.id === s().id}
              onPress={() => show(s().id)}
              class="group flex-row items-center gap-2.5 rounded-lg px-2.5 py-2 hover:bg-accent selected:bg-accent"
            >
              <Icon name={s().icon} size={16} tone={shown()?.id === s().id ? "accent-foreground" : "muted-foreground"} />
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
              {shown()?.label ?? ""}
            </Text>
            <If when={shown()?.description}>{(d) => <Text class="mt-1 text-sm text-muted-foreground">{d()}</Text>}</If>
          </View>
          <IconButton icon="x" label={closeLabel()} onPress={close} />
        </View>
        <If when={shown()}>
          {(current) => (
            <Each of={[current()]} key={(section) => section.id}>
              {(section) => (
                <Scroll class="flex-1" contentClass="px-8 pt-6 pb-8">
                  <Body section={section()} />
                </Scroll>
              )}
            </Each>
          )}
        </If>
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
      <Each of={settingsHeaders.items()}>{(draw) => draw()()}</Each>
      <View class="gap-1">
        <Each of={sections()} key={(s) => s.id}>
          {(s) => <NavRow icon={s().icon} label={s().label} onPress={() => settingsNav.push({ name: "section", id: s().id })} />}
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
        const section = sections().find((s) => s.id === route.id);
        return (
          <Page title={section?.label ?? ""}>
            <If when={section}>
              {(found) => (
                <>
                  <If when={found().description}>{(d) => <Text class="px-1 text-sm text-muted-foreground">{d()}</Text>}</If>
                  <Body section={found()} />
                </>
              )}
            </If>
          </Page>
        );
      }}
    </NavStack>
  );
}

export function SettingsModal() {
  return (
    <Modal
      open={settingsOverlay.shown()}
      onOpenChange={({ open }) => (open ? settingsOverlay.open() : close())}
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
