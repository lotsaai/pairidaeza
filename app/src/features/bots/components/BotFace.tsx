import { Image, reduceMotion, View } from "nsh";
import { Icon } from "../../../components/Icon";
import type { Bot } from "../definition";
import { avatarColor } from "../colors";

/** A bot's round face in its identity color, or its uploaded image (a data URL color). A working bot's face turns a ring around it;
 * with reduced motion the ring holds still. */
export function BotFace(props: { bot: Pick<Bot, "name" | "color">; size?: number; working?: boolean }) {
  const size = () => props.size ?? 40;
  return (
    <View class="items-center justify-center">
      <If when={props.working}>
        <View
          class="absolute"
          accessibilityElementsHidden
          style={{
            animationName: reduceMotion() ? "none" : "spin",
            animationDuration: 1200,
            animationTimingFunction: "linear",
            animationIterationCount: "infinite",
            animationFrameRate: 30,
          }}
        >
          <Icon name="loader-circle" size={size() + 8} tone="primary" />
        </View>
      </If>
      <If
        when={/^data:image\/[^;]+;base64,/iu.test(props.bot.color)}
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
    </View>
  );
}
