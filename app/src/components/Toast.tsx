import { Overlay, safeArea, signal, Text, View } from "nsh";
import { Toast as BaseToast, type ToastEntry, ToastManager, ToastStack } from "nsh/base";
import { newId } from "../lib/id";
import { TextButton } from "./TextButton";

type ToastContent = { title: string; action?: { label: string; onAction: () => void } };

const DEFAULT_TIMEOUT_MS = 4000;
const manager = new ToastManager();
const contents = signal<Readonly<Record<string, ToastContent>>>({});
const shown = signal<ToastEntry[]>([]);
const expanded = signal(false);
let timer: number | undefined;

const sync = () => {
  shown.set(manager.visible(3));
  if (manager.isEmpty() && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  }
};

// The manager runs no timer: advance it while any toast is mounted, paused while the stack is expanded.
const advance = () => {
  const result = manager.advance(expanded());
  if (result.removed.length > 0) {
    const gone = new Set(result.removed.map((entry) => entry.id));
    contents.update((all) => Object.fromEntries(Object.entries(all).filter(([id]) => !gone.has(id))));
  }
  if (result.changed) sync();
};

export function toast(title: string, options: { id?: string; action?: ToastContent["action"]; timeout?: number } = {}) {
  const id = options.id ?? newId();
  contents.update((all) => ({ ...all, [id]: { title, ...(options.action ? { action: options.action } : {}) } }));
  manager.push(id, null, { timeout: options.timeout ?? DEFAULT_TIMEOUT_MS });
  sync();
  timer ??= setInterval(advance, 50);
}

export function dismissToast(id: string) {
  if (manager.dismiss(id)) sync();
}

/** The host every toast shows in: mount it once at the app root, inside the window's content, after everything it must show over. */
export function Toaster() {
  return (
    <If when={shown().length > 0}>
      <Overlay class="inset-x-0 bottom-0 items-center p-4" style={{ pointerEvents: "box-none", paddingBottom: safeArea().bottom + 16 }}>
        <ToastStack
          placement="bottomCenter"
          class="w-80"
          onExpandedChange={(event) => expanded.set(event.expanded)}
          onCancel={() => {
            const newest = shown()
              .filter((entry) => entry.status !== "ending")
              .at(-1);
            if (newest) dismissToast(newest.id);
          }}
        >
          <Each of={shown()} key={(entry: ToastEntry) => entry.id}>
            {(entry) => (
              <BaseToast
                transitionStatus={entry().status}
                accessibilityLabel={contents()[entry().id]?.title ?? ""}
                onDismissRequest={() => dismissToast(entry().id)}
                class="rounded-xl border border-border bg-popover px-4 py-3 shadow-lg transition-all duration-200"
                startingClass="opacity-0 translate-y-4"
                endingClass="opacity-0 scale-95"
              >
                <View class="flex-row items-center gap-3">
                  <Text class="min-w-0 flex-1 text-sm text-popover-foreground">{contents()[entry().id]?.title ?? ""}</Text>
                  <If when={contents()[entry().id]?.action}>
                    {(action) => (
                      <TextButton
                        variant="secondary"
                        label={action().label}
                        onPress={() => {
                          dismissToast(entry().id);
                          action().onAction();
                        }}
                      />
                    )}
                  </If>
                </View>
              </BaseToast>
            )}
          </Each>
        </ToastStack>
      </Overlay>
    </If>
  );
}
