// Search: a command palette over chats, bots and actions, opened from the sidebar or with mod+k.
import { keymap } from "nsh";
import { CommandMenu } from "../components/ui/CommandMenu";
import { Modal } from "../components/ui/Modal";
import { newBotOpen, openBotDetails, openChat, openSettings, searchOpen } from "../nav";
import { allBots, allChats, allPages } from "../store";

keymap.bind("mod+k", () => searchOpen.set(!searchOpen()), { when: "always" });

const actions: Record<string, () => void> = {
  "action:new-bot": () => newBotOpen.set(true),
  "action:settings": () => openSettings(),
};

function choose(id: string) {
  searchOpen.set(false);
  const [kind, rest] = [id.slice(0, id.indexOf(":")), id.slice(id.indexOf(":") + 1)];
  if (kind === "chat") openChat(rest);
  else if (kind === "bot") openBotDetails(rest);
  else if (kind === "page") {
    const [botId, pageId] = rest.split("/");
    openBotDetails(botId, "pages", pageId);
  } else actions[id]?.();
}

export function SearchPalette() {
  const items = () => [
    ...allChats().map((c) => ({ id: `chat:${c.id}`, label: c.title, keywords: [c.preview], group: "Chats" })),
    ...allBots().map((b) => ({ id: `bot:${b.id}`, label: `${b.name} settings`, keywords: [b.instructions], group: "Bot settings" })),
    ...allPages().map((p) => ({ id: `page:${p.botId}/${p.id}`, label: p.title, group: "Pages" })),
    { id: "action:new-bot", label: "New bot", group: "Actions" },
    { id: "action:settings", label: "Settings", group: "Actions" },
  ];
  return (
    <Modal open={searchOpen()} onOpenChange={({ open }) => searchOpen.set(open)} size="lg" flush>
      <CommandMenu
        items={items()}
        autoFocus
        placeholder="Search chats, bots and pages"
        accessibilityLabel="Search"
        onSelect={({ id }) => choose(id)}
        onCancel={() => searchOpen.set(false)}
        emptyLabel="Nothing matches"
      />
    </Modal>
  );
}
