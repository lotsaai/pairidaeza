import { View } from "nsh";
import type { Bot } from "../../store";
import { BotFace } from "./BotFace";

/** One face, or a small cluster of faces for a group chat. */
export function ChatAvatar(props: { bots: Bot[]; size?: number }) {
  const size = () => props.size ?? 40;
  return (
    <If when={props.bots.length > 0}>
      <If when={props.bots.length > 1} else={<BotFace bot={props.bots[0]} size={size()} />}>
        <View style={{ width: size(), height: size() }}>
          <View class="absolute top-0" style={{ left: size() / 4 }}>
            <BotFace bot={props.bots[0]} size={size() / 2} />
          </View>
          <View class="absolute bottom-0 left-0">
            <BotFace bot={props.bots[1]} size={size() / 2} />
          </View>
          <If when={props.bots[2]}>
            {(bot) => (
              <View class="absolute right-0 bottom-0">
                <BotFace bot={bot()} size={size() / 2} />
              </View>
            )}
          </If>
        </View>
      </If>
    </If>
  );
}
