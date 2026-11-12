import { Image, View } from "nsh";
import type { Bot } from "../../store";
import { avatarColor } from "./colors";

/** A bot's round face in its identity color, or its uploaded image (a data URL color). */
export function BotFace(props: { bot: Pick<Bot, "name" | "color">; size?: number }) {
  const size = () => props.size ?? 40;
  return (
    <If
      when={/^data:image\/(?:png|jpeg|webp|gif);base64,/i.test(props.bot.color)}
      else={
        <View
          style={{
            width: size(),
            height: size(),
            borderRadius: size() / 2,
            backgroundColor: avatarColor(props.bot.color),
            gap: size() / 8,
          }}
          class="flex-row items-center justify-center"
        >
          <View class="bg-(--bot-eye)" style={{ width: size() / 12, height: size() / 5, borderRadius: size() / 24 }} />
          <View class="bg-(--bot-eye)" style={{ width: size() / 12, height: size() / 5, borderRadius: size() / 24 }} />
        </View>
      }
    >
      <Image src={props.bot.color} style={{ width: size(), height: size(), borderRadius: size() / 2 }} />
    </If>
  );
}
