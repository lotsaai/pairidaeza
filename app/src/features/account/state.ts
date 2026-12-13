import { signal } from "nsh";
import { AccountDecoder, type User } from "pairidaeza/native";
import { sessionUser } from "../../lib/auth";
import { answer } from "../../lib/requests";

/** The name the person saved in Settings during this sign-in, with the signed-in user it belongs to. */
const savedName = signal<{ owner: User; name: string } | null>(null);

export const currentAccount = () => {
  const user = sessionUser();
  const saved = savedName();
  return {
    name: saved && saved.owner === user ? saved.name : (user?.name ?? ""),
    email: user?.email ?? "",
    picture: user?.picture ?? null,
  };
};

/** Saves the name the person chose; the shell shows it once the server holds it. */
export async function renameAccount(name: string): Promise<void> {
  const owner = sessionUser();
  const profile = AccountDecoder.profile(await answer("/api/v1/me/profile", "PUT", { name }));
  if (owner && sessionUser() === owner) savedName.set({ owner, name: profile.name });
}

/** The user's invite link: a friend who signs up with it gets a longer trial (placeholder URL). */
export const referral = { url: "https://pairidaeza.example/sign-up?ref=ALEX42", trialWeeks: 2 };
export const mobileAppUrls = {
  ios: "https://apps.apple.com/app/pairidaeza/id0000000000",
  android: "https://play.google.com/store/apps/details?id=com.example.pairidaeza",
};
export const docsUrl = "https://pairidaeza.example/docs";

export const inviteOpen = signal(false);
export const mobileAppOpen = signal(false);
