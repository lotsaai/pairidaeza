import { Image, token } from "nsh";
import { Icon } from "../../../components/Icon";
import type { ModelMark } from "../model-marks";

export function ModelMarkIcon(props: { mark?: ModelMark; size: number }) {
  return (
    <If when={props.mark} else={<Icon name="cpu" size={props.size} tone="foreground" />}>
      {(mark) => (
        <Image
          src={mark().src}
          accessibilityElementsHidden
          style={{
            pointerEvents: "none",
            width: props.size,
            height: props.size,
            tintColor: mark().color ?? (token("foreground") as string),
          }}
        />
      )}
    </If>
  );
}
