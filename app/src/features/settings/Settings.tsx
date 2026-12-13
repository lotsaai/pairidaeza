// Settings: one dialog on every width (rakazo apps/web/src/pages/settings/SettingsOverlay.tsx:278-528). Wide windows: the sections
// down a sidebar beside the one shown. Narrow ones: the sections in a strip that scrolls sideways between Previous and Next buttons.
import { effect, type JSX, Scroll, type ScrollRef, signal, Text, View, type ViewRef, windowSize } from "nsh";
import { Button } from "nsh/base";
import { Modal } from "../../components/Modal";

import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import type { IconName } from "../../components/icons";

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
  /** More words the palette finds it by. */
  keywords?: string[];
  /** Whether this deployment offers it now; it is hidden while it does not. Always offered without it. */
  available?: () => boolean;
  /** The close button's name while it shows; "Close user settings" otherwise. */
  closeLabel?: string;
  /** Takes the full width instead of the settings column. */
  fullWidth?: boolean;
  /** Beside the close button in the dialog's header while the section shows (SettingsOverlay.tsx:384-387). */
  headerAction?: () => JSX.Element;
  /** A page under the section: its title in place of the section's, with Back to the section, which stays marked in the nav
   * (SettingsOverlay.tsx:245-252, 321-322, 361-371). */
  subpage?: () => { title: string; back: () => void } | null;
  page: () => JSX.Element;
}

export const settingsOverlay = createOverlay();

/** The section asked for; General shows while it is not offered (SettingsOverlay.tsx:168-177). */
const requested = signal("general");
/** A section's work that settings must not be left or switched during (SettingsOverlay.tsx:178). */
const busy = signal(false);

/** Opens settings at section `id`, General by default. */
export function openSettings(id = "general") {
  requested.set(id);
  settingsOverlay.open();
}

/** A section's page says whether its work is running: while it is, settings can't be closed or switched. */
export const setSettingsBusy = (value: boolean) => busy.set(value);

/** The sections offered now, in nav order (settings-nav.ts:43-115). */
export const offeredSections = (sections: readonly SettingsSection[]) =>
  sections.filter((section) => section.available?.() ?? true).sort((a, b) => a.order - b.order);

/** The section shown for `id`: General while `id` is not offered. */
export const sectionFor = (offered: readonly SettingsSection[], id: string) =>
  offered.find((section) => section.id === id) ?? offered.find((section) => section.id === "general");

const show = (id: string) => {
  if (!busy()) requested.set(id);
};
const close = () => {
  if (!busy()) settingsOverlay.close();
};

/** The dialog's size: at most 936 × 760, a margin of 1rem around it, 2.5rem above and below from `sm` (SettingsOverlay.tsx:298). */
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

/** Settings over the window. `sections` are what the features add; the app's entry composes them once. */
export function SettingsModal(props: { sections: readonly SettingsSection[] }) {
  const offered = () => offeredSections(props.sections);
  const shown = () => sectionFor(offered(), requested());
  const closeLabel = () => shown()?.closeLabel ?? "Close user settings";

  // The strip's scroll position, for its Previous and Next buttons (SettingsOverlay.tsx:203-210).
  let strip: ScrollRef | undefined;
  const offset = signal(0);
  const viewport = signal(0);
  const content = signal(0);
  const previous = () => offset() > 1;
  const next = () => content() - viewport() - offset() > 1;
  const scrollSections = (direction: number) =>
    strip?.scrollTo({ x: Math.max(0, Math.min(content() - viewport(), offset() + viewport() * 0.75 * direction)), animated: true });

  // The shown section's button scrolls into view when it changes or the window does (SettingsOverlay.tsx:212-237).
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

  /** Narrow windows: the sections in a strip, the arrows kept in place (invisible) so showing them moves nothing. */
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

  /** Wide windows: the sections down the side. */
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
