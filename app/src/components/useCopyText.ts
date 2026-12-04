import { cleanup, Clipboard, signal } from "nsh";

/** Copies text and reports a short-lived "copied" flag for button feedback: it shows for two seconds (rakazo `useCopyText`). */
export function useCopyText() {
  const copied = signal(false);
  let timer: number | undefined;
  cleanup(() => clearTimeout(timer));
  const copy = async (text: string) => {
    clearTimeout(timer);
    copied.set(false);
    if ((await Clipboard.writeText(text)) === "failed") return;
    copied.set(true);
    timer = setTimeout(() => copied.set(false), 2000);
  };
  return { copied, copy };
}
