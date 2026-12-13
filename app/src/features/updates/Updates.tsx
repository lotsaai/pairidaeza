// Settings > Updates: rakazo's `UpdatesSettingsPanel`, which renders `DesktopUpdateSection`
// (apps/web/src/pages/settings/AccountSettingsOverlay.tsx:637-643, apps/web/src/components/DesktopUpdates.tsx:9-77, 162-205).
import { platform, signal, Text, View } from "nsh";
import { checkForUpdate, downloadUpdate, installAndRestart } from "nsh/updater";
import { TextButton } from "../../components/TextButton";
import { appVersion } from "./version";

/** Where an update stands (rakazo's `DesktopUpdatePhase`, packages/contracts/src/clients/desktop.ts:8-15; `unsupported` is a check that finds nothing). */
type Phase = "idle" | "checking" | "available" | "downloading" | "ready" | "error";

const phase = signal<Phase>("idle");
const busy = signal(false);
const error = signal<string | null>(null);
/** Download progress 0-100, only while downloading. */
const percent = signal<number | null>(null);
/** When the last check that found nothing finished; "Up to date" shows for it only. */
const confirmedCheck = signal<string | null>(null);
const checkedAt = signal<string | null>(null);

const ready = () => phase() === "ready";
const downloading = () => phase() === "available" || phase() === "downloading";

/** Checks for an update and downloads the one it finds, or installs the downloaded one (rakazo's `act`, DesktopUpdates.tsx:47-75). */
async function act(action: "check" | "install") {
  if (busy()) return;
  busy.set(true);
  error.set(null);
  try {
    if (action === "install") {
      await installAndRestart();
      return;
    }
    confirmedCheck.set(null);
    phase.set("checking");
    const update = await checkForUpdate();
    const finished = new Date().toISOString();
    checkedAt.set(finished);
    if (!update) {
      phase.set("idle");
      confirmedCheck.set(finished);
      return;
    }
    if (!update.canInstall) throw new Error("This install cannot update itself.");
    phase.set("available");
    await downloadUpdate((progress) => {
      phase.set("downloading");
      percent.set(progress.total ? Math.round((progress.received / progress.total) * 100) : null);
    });
    percent.set(null);
    phase.set("ready");
  } catch {
    phase.set(action === "install" ? "ready" : "error");
    error.set("Could not complete the update. Try again.");
  } finally {
    busy.set(false);
  }
}

/** The desktop app's version and the button that updates it (rakazo's `DesktopUpdateSection`). */
export function UpdatesSettings() {
  return (
    <If when={platform.desktop}>
      <View class="rounded-xl border border-border px-4 py-4" testID="desktop-update-settings">
        <Text role="header" class="text-lg font-medium text-foreground">
          Desktop app
        </Text>
        <View class="mt-3 flex-row flex-wrap items-center justify-between gap-3">
          <Text class="text-sm text-muted-foreground">{`v${appVersion}`}</Text>
          <TextButton
            label={
              ready()
                ? "Restart to update"
                : downloading()
                  ? "Downloading…"
                  : busy() || phase() === "checking"
                    ? "Checking…"
                    : "Check for updates"
            }
            disabled={busy() || downloading() || phase() === "checking"}
            onPress={() => void act(ready() ? "install" : "check")}
          />
        </View>
        <Text class="mt-2 text-sm text-muted-foreground">
          {error() ??
            (downloading()
              ? `${percent() ?? 0}%`
              : phase() === "idle" && confirmedCheck() && checkedAt() === confirmedCheck()
                ? "Up to date"
                : "")}
        </Text>
      </View>
    </If>
  );
}
