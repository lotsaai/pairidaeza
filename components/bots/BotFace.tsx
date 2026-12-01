import { View } from "nsh";
import type { Bot } from "../../store";

/** A bot's round face in its identity color. */
export function BotFace(props: { bot: Bot; size?: number }) {
  const size = () => props.size ?? 40;
  return (
    <View
      style={{ width: size(), height: size(), borderRadius: size() / 2, backgroundColor: props.bot.color, gap: size() / 8 }}
      class="flex-row items-center justify-center"
    >
      <View class="bg-(--bot-eye)" style={{ width: size() / 12, height: size() / 5, borderRadius: size() / 24 }} />
      <View class="bg-(--bot-eye)" style={{ width: size() / 12, height: size() / 5, borderRadius: size() / 24 }} />
    </View>
  );
}
