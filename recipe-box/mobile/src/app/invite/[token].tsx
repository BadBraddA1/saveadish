import { useLocalSearchParams, useRouter } from "expo-router";
import { useEffect, useState } from "react";

import { Body, Button, ErrorText, Loading, Screen, Title } from "@/components/ui";
import { firstParam } from "@/lib/invite";
import { useSession } from "@/lib/session";

export default function InviteTokenScreen() {
  const router = useRouter();
  const session = useSession();
  const params = useLocalSearchParams<{ token?: string; server?: string }>();
  const token = firstParam(params.token);
  const server = firstParam(params.server);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        if (server) {
          await session.applyConnection(
            token ? `${server.replace(/\/+$/, "")}/invite/${token}` : server,
          );
        } else if (token) {
          session.setInviteToken(token);
        }
        if (!cancelled) {
          router.replace(session.user ? "/recipes" : "/join");
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "That invite could not be opened.");
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [router, server, session, token]);

  if (!error) {
    return <Loading label="Opening invite…" />;
  }

  return (
    <Screen>
      <Title>Invite</Title>
      <ErrorText>{error}</ErrorText>
      <Body>Paste the invite link on the server screen if this link did not open.</Body>
      <Button label="Enter server address" onPress={() => router.replace("/server")} />
    </Screen>
  );
}
