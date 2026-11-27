import { type JSX, signal, Text, View } from "nsh";
import { ListSearchInput } from "../../../components/ui/ListSearchInput";
import { SectionHeading } from "../../../components/ui/SectionHeading";
import { SettingsPageHeader } from "../../../components/settings/SettingsPageHeader";
import { SettingsListRow } from "./SettingsListRow";
import { SEARCH_THRESHOLD } from "./state";

/** One connection: its own settings, then the models that have settings of their own (rakazo provider-page.tsx). */
export function ProviderPage(props: {
  title: string;
  /** The connection's sign-in or key controls. */
  connection: JSX.Element;
  /** Rename and disconnect, after everything else. */
  footer: JSX.Element;
  models: { id: string; label: string }[];
  onBack: () => void;
  onOpenModel: (modelId: string) => void;
}) {
  const query = signal("");
  const needle = () => query().trim().toLowerCase();
  const showSearch = () => props.models.length > SEARCH_THRESHOLD || needle() !== "";
  const matching = () => props.models.filter((model) => needle() === "" || `${model.label} ${model.id}`.toLowerCase().includes(needle()));
  return (
    <View testID="model-provider-page">
      <View class="mb-6">
        <SettingsPageHeader title={props.title} onBack={props.onBack} />
      </View>
      {props.connection}
      <If when={props.models.length > 0}>
        <View class="mt-8 gap-2.5" testID="model-provider-models">
          <SectionHeading>Models</SectionHeading>
          <If when={showSearch()}>
            <ListSearchInput query={query()} onQueryChange={(next) => query.set(next)} label="Search models" placeholder="Search" />
          </If>
          <View class="overflow-hidden rounded-xl border border-border">
            <Each of={matching()} key={(model) => model.id}>
              {(model, index) => (
                <SettingsListRow first={index() === 0} label={model().label} onPress={() => props.onOpenModel(model().id)} />
              )}
            </Each>
            <If when={matching().length === 0}>
              <View class="px-3 py-3">
                <Text class="text-sm text-muted-foreground">No matching models</Text>
              </View>
            </If>
          </View>
        </View>
      </If>
      {props.footer}
    </View>
  );
}
