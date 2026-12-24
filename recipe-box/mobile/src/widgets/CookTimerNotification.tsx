import { Column, Text } from "@expo/ui/jetpack-compose";
import { createCustomNotification } from "expo-widgets";

export type CookTimerNotice = {
  label: string;
  remaining: string;
  done: boolean;
};

const CookTimerNotification = createCustomNotification("CookTimerNotification", (props: CookTimerNotice) => {
  "widget";
  return {
    collapsed: (
      <Column>
        <Text>{props.done ? "Timer done" : props.remaining}</Text>
        <Text>{props.label}</Text>
      </Column>
    ),
    expanded: (
      <Column>
        <Text>{props.done ? "Timer done" : `Time left ${props.remaining}`}</Text>
        <Text>{props.label}</Text>
      </Column>
    ),
  };
});

export default CookTimerNotification;
