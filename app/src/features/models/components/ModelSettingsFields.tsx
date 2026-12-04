import { Text, View } from "nsh";
import { Checkbox } from "nsh/base";
import { Icon } from "../../../components/Icon";
import { NumberFieldRow } from "./NumberFieldRow";
import { SelectField } from "../../../components/SelectField";

/** One model's limits and, where the catalog cannot tell, what it reads and how hard it thinks (rakazo ui-web model-settings-fields.tsx). */
export function ModelSettingsFields(props: {
  disabled?: boolean;
  contextWindow: string;
  onContextWindowChange: (value: string) => void;
  contextWindowLabel: string;
  contextWindowPlaceholder?: string;
  maxTokens: string;
  onMaxTokensChange: (value: string) => void;
  maxTokensLabel: string;
  maxTokensPlaceholder?: string;
  /** Show the image and thinking settings. */
  capabilities?: boolean;
  images: boolean;
  onImagesChange: (images: boolean) => void;
  imagesLabel: string;
  maxImagesPerPrompt: string;
  onMaxImagesPerPromptChange: (value: string) => void;
  maxImagesLabel: string;
  thinkingLevel: string;
  thinkingLevels: { value: string; title: string }[];
  onThinkingLevelChange: (value: string) => void;
  thinkingLabel: string;
}) {
  return (
    <View class="gap-3">
      <NumberFieldRow
        label={props.contextWindowLabel}
        value={props.contextWindow}
        placeholder={props.contextWindowPlaceholder}
        disabled={props.disabled}
        onChange={props.onContextWindowChange}
      />
      <NumberFieldRow
        label={props.maxTokensLabel}
        value={props.maxTokens}
        placeholder={props.maxTokensPlaceholder}
        disabled={props.disabled}
        onChange={props.onMaxTokensChange}
      />
      <If when={props.capabilities}>
        <Checkbox
          checked={props.images}
          disabled={props.disabled}
          onChange={({ checked }) => props.onImagesChange(checked)}
          accessibilityLabel={props.imagesLabel}
          class="mt-1 flex-row items-center gap-2 disabled:opacity-40"
          indicatorClass="size-4 items-center justify-center rounded-sm border border-input checked:border-primary checked:bg-primary"
          indicator={
            <If when={props.images}>
              <Icon name="check" size={12} tone="primary-foreground" />
            </If>
          }
        >
          <Text class="text-sm text-muted-foreground">{props.imagesLabel}</Text>
        </Checkbox>
      </If>
      <If when={props.images}>
        <NumberFieldRow
          label={props.maxImagesLabel}
          value={props.maxImagesPerPrompt}
          disabled={props.disabled}
          onChange={props.onMaxImagesPerPromptChange}
        />
      </If>
      <If when={props.capabilities}>
        <View class="flex-row items-center justify-between gap-3">
          <Text class="min-w-0 shrink text-sm text-muted-foreground">{props.thinkingLabel}</Text>
          <SelectField
            label={props.thinkingLabel}
            items={props.thinkingLevels}
            value={props.thinkingLevel}
            disabled={props.disabled}
            class="w-28"
            onChange={props.onThinkingLevelChange}
          />
        </View>
      </If>
    </View>
  );
}
