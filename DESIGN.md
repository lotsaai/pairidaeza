# Design

## Shell

The shell is a three-column layout on windows 768pt wide and up, and a navigation stack on phones.

### Structure

- **Wide windows:** one row: the sidebar, the chat column and the panel. The `Workspace` component of `crates/app` places
  them and owns their widths.
- **Phones:** the navigation stack: the chats, a chat, then a bot's details, New group or Artifacts as pages.

### State

Each fact has one owner. Everything else reads it.

| Fact | Owner |
| --- | --- |
| Open routes | `nav`, one stack on every width; a route naming a deleted chat or bot goes, with the routes above it |
| Open chat | The last `chat` route of `nav` that still exists; the first listed chat when there is none |
| Right panel | The top route of `nav` when it is bot details or New group; `chatPanels` keeps one entry per chat across launches, and New group is not kept |
| Full-screen overlay | `overlay`: Settings, Integrations or Skills |
| Sidebar folded | `sidebarCollapsed`, per user |
| Sidebar rail during a drag | `sidebarPreview`, reported by `Workspace` |
| Sidebar and panel widths | `Workspace`, kept across launches |
| Pending and failed actions | The control that starts the action, or state keyed by item id for reused list rows |
| Workspace data | Feature stores, each owning private signals |
| Transcripts | `lib/transcripts.ts`: each chat's held messages (the newest page, older pages, what this device sent) and the lines bots wrote on this device. Rows, dividers and folded reactions are computed when drawn (`conversations/transcript.ts`) |

### Sidebar

- Widths: the rail is 72, the sidebar 316 at first, from 240 to `min(480, window - 320)`. Each user keeps their own.
- Dragging its edge shows the rail while the edge is left of 144, or left of 176 once the rail shows. Letting go there
  folds it; letting go elsewhere keeps the width.
- A press on the edge that moves less than 4pt folds or unfolds it.
- Keys on the edge: Left and Right step 32. Stepping below 240 folds it, and stepping right from the rail opens it at
  240. Home folds it, End widens it to the most it can take, Return and Space fold or unfold it.
- Screen readers hear "Resize bots sidebar", an adjustable element whose value is its width.

### Panel

- Width 384 at first, kept across launches, from 320 to all the room the sidebar leaves (`window - sidebar`): no absolute maximum.
- Its edge resizes it beside the chat and over it.
- It sits beside the chat while `window - sidebar >= 640`, and over the chat at the trailing edge otherwise.
- When it leaves less than 48pt of the chat in view, the chat is out of reach of the pointer and screen readers, and the
  panel takes the focus, so Tab never lands on controls the user cannot see.
- Keys on its edge: Left widens it by 32, Right narrows it by 32, Home narrows it to 320, End widens it to the most it
  can take. Screen readers hear "Resize panel".
- Escape inside the panel closes it on the bot's Settings view, and the focus goes back to the chat header's bot button.
  Other views keep the panel open, because they may hold unsaved input.
- Each chat keeps its own panel. Switching chats shows the panel that chat was left with, closed unless it was left
  open there. Pages and Computer reopen on Settings; a routine left open in Routines reopens, and the Routines list shows
  in its place once the routine is gone.

### Operations

Feature stores own domain state in private signals and expose reads and async commands. View-local state, including drafts and a control's pending and error state, belongs to the component showing it. State for a reused list row is keyed by item id outside the row.

- **Reads.** The shell loads the workspace with a `resource` and gives each feature its bootstrap data. A resource retains its previous value while refreshing and exposes loading and error states for the UI.
- **Reversible settings.** A command updates its signal immediately and sends the request. On failure it rolls back its own change only if a newer choice has not replaced it, then rejects so the caller can show an error.
- **Consequential actions.** Creates, deletes, installs, permissions and credentials show pending state; their results appear only after the server confirms them. Follow-up actions, such as closing a dialog or opening a new chat, run after the command succeeds.
- **Mock documents.** Until those features have their own endpoints, `mockDocument` serializes PATCH requests for each document because the server assigns revisions to the whole document. A conflict retries against the newer revision. This queue goes away with the mock documents.
- **Chat state.** Partial updates change only the fields named by the request. Different fields can be saved concurrently; same-field writes and reorder requests are last-arrival-wins at the server.
- **Pending and failed states.** A pending control dims and keeps its size, is disabled, shows a `Spinner` in place of its icon or before its label, changes its label and sets `busy` for screen readers. A failure shows a `FailureNote` next to the control, with Dismiss and, when retryable, Try again. A message shows "Sending…" until saved and "Not sent." with Retry and Delete when it failed.

### Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Sidebar folds or unfolds (its button, a press on its edge, keys) | Width glides, 200ms, ease-out (`LayoutAnimation`) | Instant |
| Sidebar edge dragged | Follows the pointer 1:1; the rail swaps in at once at the band | Same |
| Panel opens or closes | Width glides, 150ms, ease-out (`LayoutAnimation`) | Instant |
| Panel edge dragged | Follows the pointer 1:1 | Same |
| Window resize moves the panel between beside and over the chat | None: not the user's doing | None |
| Edge hover and press | The edge fills with the border color, at once | Same |
| An operation becomes pending | The control dims, its label changes at once, and a `Spinner` turns (NSH's native `spin`, 800ms per turn, linear, 30 Hz) | The spinner holds still; dim and label stay |
| A failure note appears under its control | None (it must be noticed, not decorated) | Same |
| A message is sent, a reaction added, or a stand-in reply arrives | The new row, or the reaction chip, fades in, 200ms, ease-out, and the rows below make room (`LayoutAnimation`, `create` opacity, `update` easeOut) | Instant |
| The reader is at the end when a message arrives | The list stays at the end (`maintainVisibleContentPosition`); scrolled up, the reader's place holds | Same |
| An older page loads above the first message | None: the list keeps the reader's place and a recycled cell plays nothing | None |
| A page is being read (a chat opens, or the reader nears the top) | A `Spinner` in the empty list or above the first message while the request is on its way | The spinner holds still |
| A day or time divider joins the transcript | None: it arrives with its message | None |
| A reply of tool steps expands or folds | The chevron turns, 200ms (`Disclosure`) | Instant |
| A routine's schedule changes preset (Repeats) | The preset's own fields swap in place: none, it is the person's choice and the fields are read where they appear | Same |
| Save, Create routine or Run now is pending | The control's pending state above ("Saving…", "Starting…") | As above |
| A run of a routine works or waits in its history | None: its status text changes at once; the history reads again as the chat hears of the run | Same |
| The Active switch moves | The thumb moves at once; a refusal moves it back and shows the server's reason under it | Same |
| Open message on a routine's run | The chat's list scrolls to the message, animated (`scrollToIndex`); on a phone the chat comes forward as navigating back does | The list jumps |
| A bot works on a run in Activity | A ring turns around its face (NSH's native `spin`, 1200ms per turn, linear, 30 Hz) until the run settles or waits | The ring holds still |
| An Activity section folds or unfolds | The chevron swaps and the rows show or go at once: the header's count already says what is there | Same |
| The space's runs change | Rows move between sections at once as both lists are read again; nothing plays for a change the person did not make | Same |
| Stop is pending in a chat | The control's pending state above ("Stopping…") | As above |
