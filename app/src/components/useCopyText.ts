import { cleanup, Clipboard, signal } from "nsh";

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
