import { type JSX, Text, View } from "nsh";

/** A titled list of rows on one bordered surface; `action` sits at the end of the title. */
export function SettingsGroup(props: { title?: string; action?: JSX.Element; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <If when={props.title}>
        {(title) => (
          <View class="min-h-6 flex-row items-center justify-between gap-3 px-1">
            <Text role="header" class="font-medium text-foreground">
              {title()}
            </Text>
            {props.action}
          </View>
        )}
      </If>
      <View class="overflow-hidden rounded-xl border border-border">{props.children}</View>
    </View>
  );
}
