import type { SearchSource } from "../search";
import { closePanel, type RouteDefs } from "../shell";
import { allBots, allPages, botById } from "../bots";
import { panelTab } from "../bots";
import { BotDetails, BotPage } from "../bots";
import { ChatList } from "./pages/ChatList";
import { ChatView, focusDetailsButton } from "./pages/ChatView";
import { NewGroupForm, NewGroupPage } from "./pages/NewGroup";
import { SectionDialog } from "./pages/SectionDialog";
import { openBotDetails, openChat, openChatAt, openChatId } from "./navigation";
import { allChats, chatById } from "./state";
import { foundMessages, messageSearchStatus, retryMessageSearch } from "./search";

/** How the chat routes show; `home` is the chat list. */
export const conversationsRoutes: RouteDefs = {
  home: {
    title: () => "Chats",
    page: () => <ChatList />,
    main: () => ({ name: "chat", id: openChatId() ?? "" }),
  },
  chat: {
    title: (route) => chatById(route.id)?.title ?? "",
    page: (route) => <ChatView chatId={route.id} />,
    exists: (route) => Boolean(chatById(route.id)),
  },
  bot: {
    panel: true,
    title: (route) => botById(route.id)?.name ?? "",
    page: (route) => <BotPage botId={route.id} onOpenMessage={openChatAt} />,
    wide: (route) => <BotDetails botId={route.id} onClose={closePanel} onOpenMessage={openChatAt} />,
    exists: (route) => Boolean(botById(route.id)),
    onEscape: () => {
      if (panelTab() !== "settings") return;
      closePanel();
      focusDetailsButton();
    },
  },
  "new-group": {
    panel: true,
    title: () => "New group",
    page: () => <NewGroupPage />,
    wide: () => <NewGroupForm onClose={closePanel} />,
  },
};

/** Chats, bot settings, pages and found messages in the palette. */
export const conversationsSearch: SearchSource = {
  order: 10,
  entries: () => [
    ...allChats().map((chat) => ({
      item: { id: `chat:${chat.id}`, label: chat.title, keywords: [chat.preview], group: "Chats" },
      choose: () => openChat(chat.id),
    })),
    ...allBots().map((bot) => ({
      item: { id: `bot:${bot.id}`, label: `${bot.name} settings`, keywords: [bot.instructions], group: "Bot settings" },
      choose: () => openBotDetails(bot.id),
    })),
    ...allPages().map((page) => ({
      item: { id: `page:${page.botId}/${page.id}`, label: page.title, group: "Pages" },
      choose: () => openBotDetails(page.botId, "pages", page.id),
    })),
    // A hit in a chat this device does not hold has nowhere to open.
    ...foundMessages().flatMap((hit) => {
      const chat = chatById(hit.threadId);
      return chat
        ? [
            {
              item: { id: `message:${hit.messageId}`, label: chat.title, group: "Messages" },
              detail: hit.snippet,
              found: true,
              choose: () => openChat(chat.id),
            },
          ]
        : [];
    }),
  ],
  status: messageSearchStatus,
  retry: retryMessageSearch,
};

/** The dialog chats draw above the shell. */
export const conversationsLayers = [SectionDialog];
