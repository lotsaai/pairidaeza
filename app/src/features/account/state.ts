import { signal } from "nsh";
import { sessionUser, signOutSession } from "../../lib/auth";
import { track } from "../../lib/ops";

export const currentAccount = () => {
  const user = sessionUser();
  return { name: user?.name ?? "", email: user?.email ?? "", picture: user?.picture ?? null };
};

/** The user's invite link: a friend who signs up with it gets a longer trial (placeholder URL). */
export const referral = { url: "https://pairidaeza.example/sign-up?ref=ALEX42", trialWeeks: 2 };
export const mobileAppUrls = {
  ios: "https://apps.apple.com/app/pairidaeza/id0000000000",
  android: "https://play.google.com/store/apps/details?id=com.example.pairidaeza",
};
export const docsUrl = "https://pairidaeza.example/docs";

/** Ends the session; it is in the ledger as `session.signOut` while it runs, and fails there when it cannot. */
export const signOut = (): Promise<void> => track({ kind: "session.signOut" }, signOutSession);

export const inviteOpen = signal(false);
export const mobileAppOpen = signal(false);
