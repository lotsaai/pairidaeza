import { Text, View } from "nsh";
import { Radio, RadioGroup } from "../../../components/Radio";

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
          <Radio checked={props.value === option().value} onChange={() => props.onChange(option().value)}>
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
