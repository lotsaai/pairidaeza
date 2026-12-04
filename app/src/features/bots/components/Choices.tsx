import { Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

/** One choice among a few, each with a line saying what it does. */
export function Choices<V extends string>(props: {
  options: { value: V; label: string; description?: string }[];
  value: V;
  onChange: (value: V) => void;
}) {
  return (
    <RadioGroup class="gap-1">
      <Each of={props.options} key={(o) => o.value}>
        {(option) => (
          <Radio
            checked={props.value === option().value}
            onChange={() => props.onChange(option().value)}
            class="group flex-row items-start gap-3 rounded-(--radius) p-2 hover:bg-accent"
          >
            <View class="mt-0.5 size-4 items-center justify-center rounded-full border border-input group-checked:border-primary">
              <View class="size-2 rounded-full group-checked:bg-primary" />
            </View>
            <View class="flex-1 gap-0.5">
              <Text class="text-foreground">{option().label}</Text>
              <If when={option().description}>{(d) => <Text class="text-sm text-muted-foreground">{d()}</Text>}</If>
            </View>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}
