import { AlertDialog } from "nsh/base";

/** Import, export, passkey, password and sign-in changes need the server, which this build does not talk to. */
export const needsServer = (title: string) =>
  void AlertDialog.show({
    title,
    description: "This needs the server, which this preview doesn't connect to.",
    actions: [{ label: "OK", role: "cancel", id: "ok" }],
  });
