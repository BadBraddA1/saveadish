import { useRouter } from "expo-router";

import { Body, Button, Screen, Title } from "@/components/ui";

export default function NotFoundScreen() {
  const router = useRouter();
  return (
    <Screen>
      <Title>Page not found</Title>
      <Body>That screen is not in Saveadish.</Body>
      <Button label="Go back" onPress={() => router.replace("/")} />
    </Screen>
  );
}
