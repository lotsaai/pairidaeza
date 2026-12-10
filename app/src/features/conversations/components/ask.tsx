// A bot's card in the chat: a question with lettered options, an approval, or a proposed change to its instructions.
import { computed, signal, Text, View } from "nsh";
import { Button, TextView } from "nsh/base";
import { Input } from "../../../components/Input";
import { FailureNote } from "../../../components/FailureNote";
import { Icon } from "../../../components/Icon";
import { Spinner } from "../../../components/Spinner";
import { TextButton } from "../../../components/TextButton";
import { failureText } from "../../../components/FailureNote";
import { answerAsk, answerFailure, answeringOf, type AskAction, type AskBlock, dismissAnswerFailure, type ThreadMessage } from "../state";

// A failed answer shows under its card (`answerFailure`); the buttons move on.
const shownUnderCard = () => {};

/** What the card is: a proposed change to a bot's instructions, an approval of what `detail` says, or a question with options. */
type Variant = "options" | "approval" | "instructions";

/** A card as it draws: the message's id, and its question. */
interface Ask {
  id: string;
  variant: Variant;
  text: string;
  /** The action's details, or the proposed instructions. */
  detail?: string;
  actions: AskAction[];
  /** The chosen action's id, once answered. */
  answer?: string;
}

const variantOf = (block: AskBlock): Variant => (block.instructionUpdate ? "instructions" : block.detail ? "approval" : "options");

const askOf = (message: ThreadMessage, block: AskBlock): Ask => ({
  id: message.id,
  variant: variantOf(block),
  text: block.text,
  detail: block.instructionUpdate?.after ?? block.detail ?? undefined,
  actions: block.actions,
  answer: block.answer ?? undefined,
});

const letter = (index: number) => String.fromCharCode(65 + index);

/** A lettered answer: it fills only on hover or once chosen, and spins while it is on its way. */
function OptionRow(props: { letter: string; label: string; selected: boolean; disabled: boolean; busy: boolean; onPress: () => void }) {
  return (
    <Button
      accessibilityLabel={props.label}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      selected={props.selected}
      onPress={props.onPress}
      class="-mx-2 flex-row items-center gap-3 rounded-(--radius) px-2 py-2 hover:bg-accent active:bg-accent selected:bg-accent"
    >
      <View class="size-7 items-center justify-center rounded-md border border-border bg-muted">
        <Text class="text-sm text-muted-foreground">{props.letter}</Text>
      </View>
      <Text class="flex-1 text-foreground">{props.label}</Text>
      <If when={props.busy}>
        <Spinner />
      </If>
      <If when={props.selected}>
        <Icon name="check" size={16} tone="muted-foreground" />
      </If>
    </Button>
  );
}

/** What a card says once answered. */
function answeredLabel(card: Ask) {
  const chosen = card.actions.find((a) => a.id === card.answer);
  if (card.variant === "instructions") return card.answer === "deny" ? "Dismissed" : "Allowed once";
  if (card.answer === "allow") return "Allowed once";
  if (card.answer === "always") return "Always allowed";
  if (card.answer === "deny") return "Denied";
  return chosen?.label ?? "Answered";
}

function ActionButton(props: { card: Ask; action: AskAction; onPress: () => void }) {
  return (
    <TextButton
      label={props.action.label}
      accessibilityLabel={props.action.label}
      variant={props.action.id === "allow" ? "primary" : "default"}
      disabled={answeringOf(props.card.id) !== undefined}
      loading={answeringOf(props.card.id) === props.action.id}
      onPress={props.onPress}
    />
  );
}

/** Instruction drafts by card id: a card being edited has an entry. A list cell is reused for other cards, so a draft never lives in a cell. */
const drafts = signal<Record<string, string>>({});

/** Starts, or replaces, a card's draft. */
function setDraft(id: string, text: string) {
  drafts.update((current) => ({ ...current, [id]: text }));
}

/** Drops a card's draft, which ends its editing. */
function closeDraft(id: string) {
  drafts.update((current) => {
    const next = { ...current };
    delete next[id];
    return next;
  });
}

/** The new instructions, editable before they are applied. */
function InstructionsEditor(props: { chatId: string; message: ThreadMessage; card: Ask }) {
  return (
    <View class="mt-3 gap-2">
      <Input
        accessibilityLabel="Instructions"
        value={drafts()[props.card.id] ?? ""}
        onChange={({ value }) => setDraft(props.card.id, value)}
        multiline
        readonly={answeringOf(props.card.id) !== undefined}
        class="min-h-24"
      />
      <View class="flex-row gap-2">
        <ActionButton
          card={props.card}
          action={{ id: "allow", label: "Apply" }}
          onPress={() => answerAsk(props.chatId, props.message, "allow", drafts()[props.card.id]).catch(shownUnderCard)}
        />
        <ActionButton card={props.card} action={{ id: "cancel", label: "Cancel" }} onPress={() => closeDraft(props.card.id)} />
      </View>
    </View>
  );
}

export function AskCard(props: { chatId: string; message: ThreadMessage; block: AskBlock }) {
  const card = () => askOf(props.message, props.block);
  const editing = () => drafts()[card().id] !== undefined && !answered();
  const answered = computed(() => card().answer !== undefined);
  return (
    <View class="w-full max-w-xl rounded-2xl bg-card px-5 py-4">
      <TextView markdown={card().text} class="text-card-foreground" />
      <If when={card().detail && card().variant !== "options"}>
        <View class="mt-2.5 max-h-72 rounded-lg bg-background px-3 py-2">
          <Text class="font-mono text-sm text-foreground">{card().detail}</Text>
        </View>
      </If>
      <If
        when={card().variant === "options"}
        else={
          <If
            when={answered()}
            else={
              <If
                when={editing()}
                else={
                  <View class="mt-3.5 flex-row flex-wrap gap-2">
                    <Each of={card().actions} key={(a) => a.id}>
                      {(action) => (
                        <ActionButton
                          card={card()}
                          action={action()}
                          onPress={() => {
                            if (action().id === "edit") setDraft(card().id, card().detail ?? "");
                            else answerAsk(props.chatId, props.message, action().id).catch(shownUnderCard);
                          }}
                        />
                      )}
                    </Each>
                  </View>
                }
              >
                <InstructionsEditor chatId={props.chatId} message={props.message} card={card()} />
              </If>
            }
          >
            <View class="mt-3.5 flex-row items-center gap-1.5">
              <If when={card().answer !== "deny"}>
                <Icon name="check" size={16} tone="muted-foreground" />
              </If>
              <Text class="text-sm font-medium text-muted-foreground">{answeredLabel(card())}</Text>
            </View>
          </If>
        }
      >
        {/* Options stay in place once answered: the chosen one is marked, the rest dim. */}
        <View class="mt-2.5 gap-0.5">
          <Each of={card().actions} key={(a) => a.id}>
            {(action) => (
              <OptionRow
                letter={letter(card().actions.indexOf(action()))}
                label={action().label}
                selected={card().answer === action().id}
                disabled={answered() || answeringOf(card().id) !== undefined}
                busy={answeringOf(card().id) === action().id}
                onPress={() => answerAsk(props.chatId, props.message, action().id).catch(shownUnderCard)}
              />
            )}
          </Each>
        </View>
      </If>
      <FailureNote
        message={answerFailure(card().id) ? failureText(answerFailure(card().id)) : null}
        onDismiss={() => dismissAnswerFailure(card().id)}
        class="mt-2"
      />
    </View>
  );
}
