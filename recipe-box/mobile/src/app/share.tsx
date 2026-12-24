import { useRouter } from "expo-router";
import { useShareIntentContext } from "expo-share-intent";
import { useEffect, useState } from "react";

import { Body, Button, ErrorText, Loading, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";
import { readShareIntent } from "@/lib/share";

export default function ShareScreen() {
  const router = useRouter();
  const session = useSession();
  const { hasShareIntent, shareIntent, resetShareIntent } = useShareIntentContext();
  const [error, setError] = useState("");
  const [handled, setHandled] = useState(false);

  useEffect(() => {
    if (!session.ready || handled) return;
    if (!hasShareIntent && !session.pendingImport) {
      setHandled(true);
      return;
    }

    (async () => {
      try {
        if (hasShareIntent) {
          const payload = readShareIntent(shareIntent);
          resetShareIntent();
          if (payload.type === "invite") {
            await session.applyConnection(payload.raw);
            setHandled(true);
            router.replace(session.user ? "/recipes" : "/join");
            return;
          }
          if (payload.type === "import") {
            session.setPendingImport(payload.pending);
          }
        }

        setHandled(true);
        if (!session.server) {
          router.replace("/server");
          return;
        }
        if (!session.user) {
          router.replace(session.inviteToken ? "/join" : "/login");
          return;
        }
        router.replace("/add/working");
      } catch (err) {
        setError(err instanceof Error ? err.message : "Could not read what was shared.");
        setHandled(true);
      }
    })();
  }, [handled, hasShareIntent, resetShareIntent, router, session, shareIntent]);

  if (error) {
    return (
      <Screen>
        <Title>Shared recipe</Title>
        <ErrorText>{error}</ErrorText>
        <Button label="Add a recipe another way" onPress={() => router.replace(session.user ? "/add" : "/")} />
      </Screen>
    );
  }

  if (handled && !hasShareIntent && !session.pendingImport) {
    return (
      <Screen>
        <Title>Shared recipe</Title>
        <Body>Nothing was shared. You can paste a link, take a photo, or paste text.</Body>
        <Button label="Add a recipe" onPress={() => router.replace(session.user ? "/add" : "/")} />
      </Screen>
    );
  }

  return <Loading label="Opening the shared recipe…" />;
}
