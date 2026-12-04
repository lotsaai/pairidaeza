import { openUrl, Text } from "nsh";
import { Button } from "nsh/base";
import { Icon } from "../../../components/Icon";

/** A link out of the app: its label, then an arrow saying it opens elsewhere. */
export function ExternalLink(props: { label: string; href: string }) {
  return (
    <Button accessibilityLabel={props.label} onPress={() => void openUrl(props.href)} class="flex-row items-center gap-1">
      <Text class="text-sm text-muted-foreground">{props.label}</Text>
      <Icon name="arrow-up-right" size={14} tone="muted-foreground" />
    </Button>
  );
}
