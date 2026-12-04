import { reduceMotion, type JSX, Text, View } from "nsh";
import { Icon } from "../../../components/Icon";

export type StepperStatus = "complete" | "current" | "upcoming";

export type StepperStep = {
  id: string;
  title: string;
  description?: JSX.Element;
  status: StepperStatus;
};

/** A vertical list of steps that shows which are done, which is open, and which are left. `completeLabel` is read out after a completed step's title. */
export function Stepper(props: { steps: readonly StepperStep[]; completeLabel: string; class?: string }) {
  const move = () => (reduceMotion() ? 0 : 300);
  return (
    <View role="list" class={`flex-col ${props.class ?? ""}`}>
      <Each of={props.steps} key={(step) => step.id}>
        {(step, index) => (
          <View class="relative">
            <If when={index() < props.steps.length - 1}>
              <View class="absolute top-9 bottom-1 left-[15.5px] w-px overflow-hidden bg-border">
                <View
                  class="absolute inset-0 bg-primary"
                  style={{
                    transform: [{ scaleY: step().status === "complete" ? 1 : 0 }],
                    transformOrigin: "50% 0%",
                    transitionProperty: "transform",
                    transitionDuration: move(),
                    transitionDelay: step().status === "complete" ? move() : 0,
                    transitionTimingFunction: "ease-out",
                  }}
                />
              </View>
            </If>
            <View class="flex-row gap-4">
              <View
                importantForAccessibility="no-hide-descendants"
                class={`relative size-8 shrink-0 items-center justify-center overflow-hidden rounded-full ${
                  step().status === "upcoming" ? "border border-border" : "border-2 border-primary"
                }`}
              >
                <View
                  class="absolute inset-0 bg-primary"
                  style={{
                    clipPath: step().status === "complete" ? "inset(0)" : "inset(0 0 100% 0)",
                    transitionProperty: "clip-path",
                    transitionDuration: move(),
                    transitionDelay: step().status === "complete" ? 0 : move(),
                    transitionTimingFunction: "ease-in-out",
                  }}
                />
                <Text
                  class={`text-sm font-medium ${step().status === "upcoming" ? "text-muted-foreground" : "text-foreground"}`}
                  style={{
                    opacity: step().status === "complete" ? 0 : 1,
                    transitionProperty: "opacity",
                    transitionDuration: reduceMotion() ? 0 : 200,
                  }}
                >
                  {index() + 1}
                </Text>
                <View
                  class="absolute"
                  style={{
                    opacity: step().status === "complete" ? 1 : 0,
                    transitionProperty: "opacity",
                    transitionDuration: reduceMotion() ? 0 : 200,
                    transitionDelay: reduceMotion() ? 0 : 200,
                  }}
                >
                  <Icon name="check" size={16} tone="primary-foreground" />
                </View>
              </View>
              <View class="min-w-0 flex-1 flex-col gap-1 pt-1.5 pb-6">
                <Text
                  accessibilityLabel={step().status === "complete" ? `${step().title} ${props.completeLabel}` : step().title}
                  class={`text-sm font-medium ${step().status === "upcoming" ? "text-muted-foreground" : "text-foreground"}`}
                >
                  {step().title}
                </Text>
                <If when={step().description}>{(description) => description()}</If>
              </View>
            </View>
          </View>
        )}
      </Each>
    </View>
  );
}
