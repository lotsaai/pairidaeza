import { Text, View } from "nsh";
import { Button, MenuItem, MenuSeparator } from "nsh/base";
import type { Bot } from "../../bots";
import { AppMenu } from "../../../components/AppMenu";
import { BotFace } from "../../bots";
import { Icon } from "../../../components/Icon";
import { menuRowClass } from "../../../components/MenuRow";
import type { AgentAccess } from "../vaultModel";

const SHOWN_AVATARS = 4;

/**
 * Which bots can use something: all of them, or the ones picked, shown by their avatars. With one bot it only shows when
 * that bot is left out, since "all" already covers it (rakazo `AgentAccessControl`).
 */
export function AgentAccessControl(props: {
  bots: Bot[];
  access: AgentAccess;
  disabled?: boolean;
  /** Shown also for one bot: every bot then includes later ones, and none is a choice too. */
  withOneBot?: boolean;
  onChange: (next: AgentAccess) => void;
}) {
  const chosen = () => (props.access.allBots ? props.bots.map((bot) => bot.id) : props.access.botIds);
  const picked = () => props.bots.filter((bot) => chosen().includes(bot.id));
  const shown = () => props.bots.length > 0 && (props.withOneBot || props.bots.length !== 1 || chosen().length !== 1);
  const toggle = (botId: string) =>
    props.onChange({
      allBots: false,
      botIds: chosen().includes(botId) ? chosen().filter((id) => id !== botId) : [...chosen(), botId],
    });
  const label = () =>
    props.access.allBots
      ? "All bots"
      : picked().length === 0
        ? "No bots"
        : picked()
            .map((bot) => bot.name)
            .join(", ");
  return (
    <If when={shown()}>
      <View class="flex-row flex-wrap items-center gap-1" testID="agent-access">
        <AppMenu
          align="start"
          trigger={
            <Button
              accessibilityLabel={label()}
              disabled={props.disabled}
              class="min-h-8 flex-row items-center gap-1 rounded-full px-1.5 hover:bg-accent disabled:opacity-40"
            >
              <If
                when={!props.access.allBots && picked().length > 0}
                else={<Text class="text-xs text-foreground">{props.access.allBots ? "All bots" : "No bots"}</Text>}
              >
                <View class="flex-row gap-0.5">
                  <Each of={picked().slice(0, SHOWN_AVATARS)} key={(bot) => bot.id}>
                    {(bot) => <BotFace bot={bot()} size={18} />}
                  </Each>
                </View>
                <If when={picked().length > SHOWN_AVATARS}>
                  <Text class="text-xs text-muted-foreground">{`+${picked().length - SHOWN_AVATARS}`}</Text>
                </If>
              </If>
              <Icon name="chevron-down" size={14} tone="muted-foreground" />
            </Button>
          }
        >
          <>
            <MenuItem
              checked={props.access.allBots}
              closeOnSelect={false}
              onSelect={() => props.onChange({ ...props.access, allBots: !props.access.allBots })}
              class={menuRowClass}
              indicator={<Icon name="check" size={16} tone="popover-foreground" />}
              indicatorClass="size-4"
            >
              <Text class="flex-1 text-sm text-popover-foreground">All bots</Text>
            </MenuItem>
            <MenuSeparator class="my-1 h-px bg-border" />
            <Each of={props.bots} key={(bot) => bot.id}>
              {(bot) => (
                <MenuItem
                  checked={chosen().includes(bot().id)}
                  closeOnSelect={false}
                  onSelect={() => toggle(bot().id)}
                  class={menuRowClass}
                  indicator={<Icon name="check" size={16} tone="popover-foreground" />}
                  indicatorClass="size-4"
                >
                  <BotFace bot={bot()} size={18} />
                  <Text class="flex-1 text-sm text-popover-foreground">{bot().name}</Text>
                </MenuItem>
              )}
            </Each>
          </>
        </AppMenu>
      </View>
    </If>
  );
}
