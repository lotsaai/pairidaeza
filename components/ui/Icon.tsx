import { Image, type Tokens, token } from "nsh";
import { type IconName, icons } from "./icons";

/** A Lucide icon tinted with a theme color (or `color`, for a color that is data). */
export function Icon(props: { name: IconName; size?: number; tone?: keyof Tokens; color?: string }) {
  return (
    <Image
      src={icons[props.name]}
      style={{
        pointerEvents: "none",
        width: props.size ?? 20,
        height: props.size ?? 20,
        tintColor: props.color ?? (token(props.tone ?? "foreground") as string),
      }}
    />
  );
}
