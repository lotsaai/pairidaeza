import { signal, View } from "nsh";
import { failureText } from "../../../components/FailureNote";
import { SectionHeading } from "../../../components/SectionHeading";
import { ModelError } from "./ModelError";
import { RoleModelPicker, rolePickerTrigger } from "./RoleModelPicker";
import type { ModelMediaOption as MediaOption } from "pairidaeza/native";
import { media, saveMedia } from "../state";

const titles = { image: "Image model", video: "Video model" } as const;

/** The image and video models bots use, shown once one of the member's connections makes them (rakazo media-model-settings.tsx). */
export function MediaModelSettings() {
  const errors = signal<Partial<Record<"image" | "video", string>>>({});
  return (
    <Each of={["image", "video"] as const} key={(role) => role}>
      {(role) => {
        const view = () => media()[role()];
        const shown = (): MediaOption | undefined =>
          view().options.find(
            (option) => option.credentialId === view().selected?.credentialId && option.modelId === view().selected?.modelId,
          );
        const current = () => {
          const option = shown();
          return option && { provider: option.provider, modelId: option.modelId, credentialId: option.credentialId };
        };
        return (
          <If when={view().options.length > 0}>
            <View class="gap-2.5" testID={`model-role-${role()}`}>
              <View class="min-h-7 flex-row items-center">
                <SectionHeading variant="heading">{titles[role()]}</SectionHeading>
              </View>
              <View class="overflow-hidden rounded-xl border border-border">
                <View class="min-h-[52px] flex-row items-center gap-2.5 py-2 ps-3 pe-2">
                  <RoleModelPicker
                    trigger={rolePickerTrigger({
                      label: shown()?.label ?? " ",
                      sub: shown()?.connectionLabel,
                      accessibilityLabel: `Change ${titles[role()]}`,
                    })}
                    options={view().options.map((option) => ({
                      provider: option.provider,
                      id: option.modelId,
                      label: option.label,
                      providerName: option.connectionLabel,
                      credentialId: option.credentialId,
                    }))}
                    current={current()}
                    providers={[]}
                    onPick={(picked) => {
                      const option = view().options.find(
                        (entry) => entry.credentialId === picked?.credentialId && entry.modelId === picked.id,
                      );
                      if (option) {
                        const key = role();
                        errors.update((current) => ({ ...current, [key]: undefined }));
                        void saveMedia(key, option).catch((cause) =>
                          errors.update((current) => ({ ...current, [key]: failureText(cause) })),
                        );
                      }
                    }}
                    onConnect={() => undefined}
                  />
                </View>
              </View>
              <ModelError message={errors()[role()]} />
            </View>
          </If>
        );
      }}
    </Each>
  );
}
