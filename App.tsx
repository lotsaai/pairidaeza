// The shell: the Workspace row on wide windows, a navigation stack on phones; both render one navigation record (nav.ts).
import "./fonts/IBMPlexSans[wdth,wght].ttf";
import "./fonts/IBMPlexSerif-Regular.ttf";
import "./fonts/IBMPlexMono-Regular.ttf";
import { mount, Text, UrlScheme, View } from "nsh";
import { Workspace } from "pairidaeza/native";
import { NavPage, NavStack } from "nsh/base";
import { boot, bootStage, reloadBoot } from "./api";
import { finishSignIn, sessionUser } from "./auth";
import { Spinner } from "./components/ui/Spinner";
import { TextButton } from "./components/ui/TextButton";
import { closePanel, mainView, nav, openChatId, panel, panelTab, sidebarCollapsed, sidebarPreview, wide } from "./nav";
import { BotPage } from "./pages/BotPanel";
import { ChatList } from "./pages/ChatList";
import { ChatView, focusDetailsButton } from "./pages/ChatView";
import { NewBotDialog } from "./pages/NewBot";
import { SearchPalette } from "./pages/Search";
import { SectionDialog } from "./pages/SectionDialog";
import { NewGroupPage } from "./pages/NewGroup";
import { PanelContent } from "./pages/Panel";
import { NewSpaceDialog } from "./pages/NewSpace";
import { SpaceSettingsDialog } from "./pages/SpaceSettings";
import { SettingsModal } from "./pages/Settings";
import { Toaster } from "./components/ui/Toast";
import { botById, chatById } from "./store";
import { InviteDialog, MobileAppDialog } from "./pages/AccountDialogs";
import { ArtifactsPage } from "./pages/Artifacts";
import { SignedOut } from "./pages/SignedOut";
import { SkillsDialog } from "./pages/Skills";
import { IntegrationsModal } from "./pages/Integrations";

function Shell(props: { userId: string }) {
  return (
    <View class="flex-1 bg-background">
      <If
        when={wide()}
        else={
          <View class="flex-1 pt-[env(safe-area-inset-top)]">
            <NavStack state={nav} class="flex-1">
              {(route) => {
                switch (route.name) {
                  case "chats":
                    return (
                      <NavPage title="Chats" headerVisible={false}>
                        <ChatList />
                      </NavPage>
                    );
                  case "chat":
                    return (
                      <NavPage title={chatById(route.id)?.title ?? ""} headerVisible={false}>
                        <ChatView chatId={route.id} />
                      </NavPage>
                    );
                  case "bot":
                    return (
                      <NavPage title={botById(route.id)?.name ?? ""} headerVisible={false}>
                        <BotPage botId={route.id} />
                      </NavPage>
                    );
                  case "new-group":
                    return (
                      <NavPage title="New group" headerVisible={false}>
                        <NewGroupPage />
                      </NavPage>
                    );
                  case "artifacts":
                    return (
                      <NavPage title="Artifacts" headerVisible={false}>
                        <ArtifactsPage />
                      </NavPage>
                    );
                }
              }}
            </NavStack>
          </View>
        }
      >
        <Workspace
          class="flex-1 pt-[env(safe-area-inset-top)]"
          userId={props.userId}
          collapsed={sidebarCollapsed()}
          panelOpen={panel() !== null}
          onCollapsedChange={({ collapsed }) => sidebarCollapsed.set(collapsed)}
          onPreviewChange={({ collapsed }) => sidebarPreview.set(collapsed)}
          onPreviewEnd={() => sidebarPreview.set(null)}
          onPanelEscape={() => {
            if (panel()?.name !== "bot" || panelTab() !== "settings") return;
            closePanel();
            focusDetailsButton();
          }}
          sidebar={<ChatList />}
          panel={<PanelContent />}
        >
          <If
            when={mainView() === "artifacts"}
            else={
              // Keyed by chat, so switching chats starts a fresh transcript and draft.
              <Each of={[openChatId() ?? ""]} key={(id) => id}>
                {(id) => <ChatView chatId={id()} />}
              </Each>
            }
          >
            <ArtifactsPage />
          </If>
        </Workspace>
      </If>
      <SettingsModal />
      <SearchPalette />
      <NewBotDialog />
      <SectionDialog />
      <NewSpaceDialog />
      <SpaceSettingsDialog />
      <SkillsDialog />
      <IntegrationsModal />
      <InviteDialog />
      <MobileAppDialog />
      <Toaster />
    </View>
  );
}

function App() {
  UrlScheme.on("open", ({ url }) => {
    void finishSignIn(url, async () => reloadBoot());
  });
  return (
    <View class="flex-1 bg-background">
      <If
        when={bootStage() === "ready"}
        else={
          <View class="flex-1 items-center justify-center gap-3 p-6">
            <If
              when={bootStage() === "error"}
              else={
                <>
                  <Spinner size={20} />
                  <Text class="text-muted-foreground">Loading workspace</Text>
                </>
              }
            >
              <Text class="text-destructive">Couldn't load your workspace. Check your connection and try again.</Text>
              <TextButton
                label="Retry"
                busy={boot.loading()}
                onPress={() => {
                  void boot.refetch();
                }}
              />
            </If>
          </View>
        }
      >
        <If when={sessionUser()} else={<SignedOut />}>
          {(user) => <Shell userId={user().id} />}
        </If>
      </If>
    </View>
  );
}

mount(App);
