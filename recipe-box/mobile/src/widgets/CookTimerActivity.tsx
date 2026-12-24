import { Text, VStack } from "@expo/ui/swift-ui";
import { font, padding } from "@expo/ui/swift-ui/modifiers";
import { createLiveActivity, type LiveActivityEnvironment } from "expo-widgets";

export type CookTimerProps = {
  label: string;
  startedAt: number;
  endsAt: number;
  done: boolean;
};

const CookTimerActivity = (props: CookTimerProps, _environment: LiveActivityEnvironment) => {
  "widget";
  const lower = new Date(props.startedAt);
  const upper = new Date(props.endsAt);
  return {
    banner: (
      <VStack modifiers={[padding({ all: 12 })]}>
        <Text modifiers={[font({ weight: "bold" })]}>{props.done ? "Timer done" : "Cooking timer"}</Text>
        <Text>{props.label}</Text>
        {props.done ? (
          <Text>Time is up</Text>
        ) : (
          <Text timerInterval={{ lower, upper }} countsDown />
        )}
      </VStack>
    ),
    compactLeading: <Text>{props.done ? "Done" : "Timer"}</Text>,
    compactTrailing: props.done ? (
      <Text>0:00</Text>
    ) : (
      <Text timerInterval={{ lower, upper }} countsDown />
    ),
    minimal: <Text>{props.done ? "!" : "T"}</Text>,
    expandedBottom: (
      <VStack modifiers={[padding({ all: 12 })]}>
        <Text>{props.label}</Text>
      </VStack>
    ),
  };
};

export default createLiveActivity("CookTimerActivity", CookTimerActivity);
