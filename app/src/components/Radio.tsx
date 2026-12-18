import type { JSX } from "nsh";
import { View } from "nsh";
import { Radio as BaseRadio, RadioGroup as BaseRadioGroup } from "nsh/base";

/** A group of `Radio`s, one checked at a time; arrows move between them. `class` lays them out. */
export function RadioGroup(props: { label?: string; class?: string; children: JSX.Element }) {
  return (
    <BaseRadioGroup accessibilityLabel={props.label} class={props.class}>
      {props.children}
    </BaseRadioGroup>
  );
}

/** One choice of a `RadioGroup`: its dot, then `children`, its label. */
export function Radio(props: { checked: boolean; onChange: () => void; disabled?: boolean; children: JSX.Element }) {
  return (
    <BaseRadio
      checked={props.checked}
      disabled={props.disabled}
      onChange={props.onChange}
      class="group flex-row items-start gap-3 rounded-(--radius) p-2 hover:bg-accent disabled:opacity-40"
    >
      <View class="mt-0.5 size-4 items-center justify-center rounded-full border border-input group-checked:border-primary">
        <View class="size-2 rounded-full group-checked:bg-primary" />
      </View>
      {props.children}
    </BaseRadio>
  );
}
