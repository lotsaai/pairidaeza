// The panel slot's content on wide windows: bot details or New group, whichever the stack's top route names.
import { closePanel, panel } from "../nav";
import { BotDetails } from "./BotPanel";
import { NewGroupForm } from "./NewGroup";

/** The open panel's route while it shows bot details. */
const botRoute = () => {
  const open = panel();
  return open?.name === "bot" ? open : undefined;
};

/** What the open panel shows; `Workspace` places it beside or over the chat. */
export function PanelContent() {
  return (
    <>
      <If when={botRoute()}>{(route) => <BotDetails botId={route().id} onClose={closePanel} />}</If>
      <If when={panel()?.name === "new-group"}>
        <NewGroupForm onClose={closePanel} />
      </If>
    </>
  );
}
