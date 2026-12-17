import { effect, type JSX, Scroll, type ScrollRef, signal, Text, View, type ViewRef, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Modal } from "../../components/Modal";

import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import type { IconName } from "../../components/icons";

import { createOverlay, wide } from "../shell";

export interface SettingsSection {
  id: string;
  order: number;
  label: string;
  icon: IconName;
  description?: string;
  keywords?: string[];
  available?: () => boolean;
  closeLabel?: string;
  fullWidth?: boolean;
  headerAction?: () => JSX.Element;
  subpage?: () => { title: string; back: () => void } | null;
  page: () => JSX.Element;
}

export const settingsOverlay = createOverlay();

const requested = signal("general");
const busy = signal(false);

export function openSettings(id = "general") {
  requested.set(id);
  settingsOverlay.open();
}

export const setSettingsBusy = (value: boolean) => busy.set(value);

export const offeredSections = (sections: readonly SettingsSection[]) =>
  sections.filter((section) => section.available?.() ?? true).sort((a, b) => a.order - b.order);

export const sectionFor = (offered: readonly SettingsSection[], id: string) =>
  offered.find((section) => section.id === id) ?? offered.find((section) => section.id === "general");

const show = (id: string) => {
  if (!busy()) requested.set(id);
};
const close = () => {
  if (!busy()) settingsOverlay.close();
};

const dialogSize = () => {
  const { width, height } = windowSize();
  return { width: Math.min(936, width - 32), height: Math.min(760, height - (width >= 640 ? 80 : 32)) };
};

function Body(props: { section: SettingsSection }) {
  const Page = props.section.page;
  return (
    <View class={`w-full gap-8 ${props.section.fullWidth ? "" : "max-w-2xl"}`}>
      <Page />
    </View>
  );
}

export function SettingsModal(props: { sections: readonly SettingsSection[] }) {
  const offered = () => offeredSections(props.sections);
  const shown = () => sectionFor(offered(), requested());
  const closeLabel = () => shown()?.closeLabel ?? "Close user settings";

  let strip: ScrollRef | undefined;
  const offset = signal(0);
  const viewport = signal(0);
  const content = signal(0);
  const previous = () => offset() > 1;
  const next = () => content() - viewport() - offset() > 1;
  const scrollSections = (direction: number) =>
    strip?.scrollTo({ x: Math.max(0, Math.min(content() - viewport(), offset() + viewport() * 0.75 * direction)), animated: true });

  const buttons = new Map<string, ViewRef>();
  effect(() => {
    windowSize();
    const id = shown()?.id;
    if (id) buttons.get(id)?.reveal({ vertical: "nearest", horizontal: "nearest" });
  });

  const NavItems = (nav: { strip: boolean }) => (
    <Each of={offered()} key={(s) => s.id}>
      {(s) => (
        <Button
          ref={(node: ViewRef) => buttons.set(s().id, node)}
          testID={`settings-nav-${s().id}`}
          accessibilityLabel={s().label}
          selected={shown()?.id === s().id}
          disabled={busy()}
          onPress={() => show(s().id)}
          class="group shrink-0 flex-row items-center gap-2.5 rounded-lg px-2.5 py-2 hover:bg-accent selected:bg-accent disabled:opacity-50"
        >
          <Icon name={s().icon} size={16} tone={shown()?.id === s().id ? "accent-foreground" : "muted-foreground"} />
          <Text
            class={`text-sm text-muted-foreground group-hover:text-foreground group-selected:text-accent-foreground ${nav.strip ? "whitespace-nowrap" : ""}`}
          >
            {s().label}
          </Text>
        </Button>
      )}
    </Each>
  );

  const Strip = () => (
    <View class="flex-row items-center gap-1 border-b border-border px-3">
      <View class={previous() || next() ? "" : "invisible"}>
        <IconButton
          icon="chevron-left"
          label="Previous settings sections"
          small
          disabled={!previous() || busy()}
          onPress={() => scrollSections(-1)}
        />
      </View>
      <Scroll
        ref={(node: ScrollRef) => (strip = node)}
        horizontal
        scrollbar={false}
        class="min-w-0 flex-1"
        role="navigation"
        accessibilityLabel="Settings"
        testID="settings-nav"
        onLayout={(e) => viewport.set(e.bounds.size.width)}
        onScroll={(e) => {
          offset.set(Math.abs(e.offset.x));
          viewport.set(e.size.width);
          content.set(e.contentSize.width);
        }}
      >
        <View class="flex-row gap-1 py-3" onLayout={(e) => content.set(e.bounds.size.width)}>
          <NavItems strip />
        </View>
      </Scroll>
      <View class={previous() || next() ? "" : "invisible"}>
        <IconButton
          icon="chevron-right"
          label="Next settings sections"
          small
          disabled={!next() || busy()}
          onPress={() => scrollSections(1)}
        />
      </View>
    </View>
  );

  const Sidebar = () => (
    <Scroll
      class="w-[216px] shrink-0 border-e border-border bg-sidebar"
      contentClass="gap-1 px-3 py-4"
      role="navigation"
      accessibilityLabel="Settings"
      testID="settings-nav"
    >
      <NavItems strip={false} />
    </Scroll>
  );

  return (
    <Modal
      open={settingsOverlay.shown()}
      onOpenChange={({ open }) => (open ? settingsOverlay.open() : close())}
      closeOnEscape={!busy()}
      size="2xl"
      style={dialogSize()}
      flush
      testID="settings"
    >
      <View class={`min-h-0 flex-1 ${wide() ? "flex-row" : ""}`}>
        <If when={wide()} else={<Strip />}>
          <Sidebar />
        </If>
        <View class="min-h-0 min-w-0 flex-1">
          <View
            testID="settings-header"
            class="flex-row items-start justify-between gap-4 border-b border-border px-6 pt-6 pb-5 sm:px-8 sm:pt-7"
          >
            <View class="min-w-0 flex-1 flex-row items-center gap-2">
              <If when={shown()?.subpage?.()}>
                {(sub) => (
                  <View class="-ms-2 shrink-0">
                    <IconButton icon="chevron-left" label="Back" small disabled={busy()} onPress={() => sub().back()} />
                  </View>
                )}
              </If>
              <View class="min-w-0 flex-1">
                <Text role="header" class="text-xl font-medium text-foreground">
                  {shown()?.subpage?.()?.title ?? shown()?.label ?? "Settings"}
                </Text>
                <If when={shown()?.subpage?.() ? undefined : shown()?.description}>
                  {(d) => <Text class="mt-1 text-sm text-muted-foreground">{d()}</Text>}
                </If>
              </View>
            </View>
            <View class="shrink-0 flex-row items-center gap-1">
              {shown()?.headerAction?.()}
              <IconButton icon="x" label={closeLabel()} small disabled={busy()} onPress={close} />
            </View>
          </View>
          <If when={shown()}>
            {(current) => (
              <Each of={[current()]} key={(section) => section.id}>
                {(section) => (
                  <Scroll testID="settings-scroll" class="flex-1" contentClass="px-6 pt-6 pb-6 sm:px-8 sm:pb-8">
                    <Body section={section()} />
                  </Scroll>
                )}
              </Each>
            )}
          </If>
        </View>
      </View>
    </Modal>
  );
}
