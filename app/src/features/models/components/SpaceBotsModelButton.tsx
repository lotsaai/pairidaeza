import { cleanup, effect, signal, Text, untracked, View } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import { TextButton } from "../../../components/TextButton";
import { dismissToast, toast } from "../../../components/Toast";
import { refreshBots } from "../../bots";
import { botsWithOwnModel, useMainModelForBots } from "../state";

const TOAST_ID = "space-bots-model";

/**
 * Bots that ignore the main model. They stay out of sight behind a small icon by the heading, and come up as a toast when
 * the main model changes and they would not follow.
 */
export function SpaceBotsModelButton(props: { mainModelKey: string }) {
  const open = signal(false);
  const pinned = () => botsWithOwnModel();
  const pending = signal(false);
  // Each bot saves on its own; any that fail are named and stay listed to retry.
  const switchAll = () => {
    if (pending()) return;
    pending.set(true);
    void useMainModelForBots()
      .then(async (failed) => {
        open.set(false);
        if (failed.length > 0) toast(`Could not switch ${failed.join(", ")}. Try again.`);
        await refreshBots();
      })
      .catch(() => {})
      .finally(() => pending.set(false));
  };
  // The first read is what was already there; later ones follow a main model change. Each reads the bots again first.
  let shownKey: string | null = null;
  effect(() => {
    const key = props.mainModelKey;
    untracked(() => {
      const changed = shownKey !== null && shownKey !== key;
      shownKey = key;
      // A failed read leaves the list as it was and raises nothing.
      void Promise.resolve(refreshBots()).then(
        () => {
          const stay = pinned();
          if (!changed || stay.length === 0) return;
          const names = stay.map((bot) => bot.name).join(", ");
          toast(stay.length === 1 ? `${names} keeps its own model` : `${names} keep their own model`, {
            id: TOAST_ID,
            action: { label: "Use main model", onAction: switchAll },
          });
        },
        () => {},
      );
    });
  });
  // The notice acts on this Space's bots, so it goes when this view does.
  cleanup(() => dismissToast(TOAST_ID));
  return (
    <If when={pinned().length > 0}>
      <Popover
        open={open()}
        onOpenChange={({ open: next }) => open.set(next)}
        placement="bottom"
        align="end"
        popupClass="w-64 gap-2 p-2"
        trigger={
          <Button
            testID="space-bots-model"
            accessibilityLabel="Bots with their own model"
            class="min-h-7 flex-row items-center gap-1 rounded-md px-2 hover:bg-accent"
          >
            <Icon name="bot" size={14} tone="muted-foreground" />
            <Text class="text-[13px] text-muted-foreground">{String(pinned().length)}</Text>
          </Button>
        }
      >
        <View class="gap-2">
          <Text class="px-1 text-xs text-muted-foreground">Bots with their own model</Text>
          <Each of={pinned()} key={(bot) => bot.id}>
            {(bot) => <Text class="truncate px-1 py-1 text-[13px] text-foreground">{bot().name}</Text>}
          </Each>
          <View class="flex-row">
            <TextButton label="Use main model" busyLabel="Switching…" loading={pending()} onPress={switchAll} />
          </View>
        </View>
      </Popover>
    </If>
  );
}
