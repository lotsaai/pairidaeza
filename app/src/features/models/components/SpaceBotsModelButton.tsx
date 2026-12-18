import { cleanup, signal, Text, View } from "nsh";
import { Pressable } from "../../../components/Pressable";
import { Icon } from "../../../components/Icon";
import { Popover } from "../../../components/Popover";
import { TextButton } from "../../../components/TextButton";
import { dismissToast, toast } from "../../../components/Toast";
import { errorText } from "../../../lib/requests";
import { botsWithOwnModel, useMainModelForBots } from "../state";

const TOAST_ID = "space-bots-model";

async function switchToMainModel(): Promise<void> {
  try {
    const failed = await useMainModelForBots();
    if (failed.length > 0) toast(`Could not switch ${failed.join(", ")}. Try again.`);
  } catch (error) {
    toast(errorText(error, "Could not switch the bots"));
  }
}

/** After the main model changed, names the bots that stay on their own model, with a way to switch them. */
export function noticeBotsWithOwnModel(): void {
  const stay = botsWithOwnModel();
  if (stay.length === 0) return;
  const names = stay.map((bot) => bot.name).join(", ");
  toast(stay.length === 1 ? `${names} keeps its own model` : `${names} keep their own model`, {
    id: TOAST_ID,
    action: { label: "Use main model", onAction: () => void switchToMainModel() },
  });
}

/** Bots that ignore the main model, out of sight behind a small icon by the heading. */
export function SpaceBotsModelButton() {
  const open = signal(false);
  const pinned = () => botsWithOwnModel();
  const pending = signal(false);
  const switchAll = async () => {
    if (pending()) return;
    pending.set(true);
    await switchToMainModel();
    open.set(false);
    pending.set(false);
  };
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
          <Pressable
            variant="smallTrigger"
            testID="space-bots-model"
            accessibilityLabel="Bots with their own model"
            class="flex-row items-center gap-1"
          >
            <Icon name="bot" size={14} tone="muted-foreground" />
            <Text class="text-[13px] text-muted-foreground">{String(pinned().length)}</Text>
          </Pressable>
        }
      >
        <View class="gap-2">
          <Text class="px-1 text-xs text-muted-foreground">Bots with their own model</Text>
          <Each of={pinned()} key={(bot) => bot.id}>
            {(bot) => <Text class="truncate px-1 py-1 text-[13px] text-foreground">{bot().name}</Text>}
          </Each>
          <View class="flex-row">
            <TextButton label="Use main model" busyLabel="Switching…" loading={pending()} onPress={() => void switchAll()} />
          </View>
        </View>
      </Popover>
    </If>
  );
}
