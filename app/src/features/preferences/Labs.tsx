// Settings > Labs (rakazo apps/web/src/pages/settings/LabsSettingsPanel.tsx): a switch per feature this deployment lets the person turn on.
import { View } from "nsh";
import { SettingsGroup } from "../../components/SettingsGroup";
import { SwitchSetting } from "../../components/SwitchSetting";
import { toast } from "../../components/Toast";
import { currentPreferences, type LabFeature, labSaving, toggleLab } from "./state";

/** Each feature's title and line (LabsSettingsPanel.tsx:23-44), in Labs' order. */
const labs: readonly { feature: LabFeature; title: string; description: string }[] = [
  { feature: "mail", title: "Mail", description: "Read, reply to, and approve your bots' email conversations" },
  { feature: "calendar", title: "Calendar", description: "A unified calendar of dated records, routines, and meetings" },
  { feature: "board", title: "Tasks", description: "A shared task list and kanban board your bots can work on" },
  { feature: "collections", title: "CRM", description: "Track contacts, deals, projects, and custom lists your bots keep up to date" },
  {
    feature: "brief_updates",
    title: "Short texts",
    description: "A bot setting to reply in a few short messages, like texting, with its working kept out of the chat",
  },
];

/** The Labs switches (LabsSettingsPanel.tsx:46-59). */
export function LabsSettings() {
  return (
    <View testID="settings-labs">
      <SettingsGroup>
        <Each of={labs} key={(lab) => lab.feature}>
          {(lab, index) => (
            <SwitchSetting
              first={index() === 0}
              label={lab().title}
              detail={lab().description}
              checked={currentPreferences().labs.includes(lab().feature)}
              disabled={labSaving()}
              onChange={(on) => void toggleLab(lab().feature, on).catch(() => toast("Couldn't update Labs"))}
            />
          )}
        </Each>
      </SettingsGroup>
    </View>
  );
}
