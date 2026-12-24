import * as Linking from "expo-linking";
import { useRouter } from "expo-router";
import { useEffect, useState } from "react";

import { Body, Button, ErrorText, Field, Muted, Screen, Title } from "@/components/ui";
import { parseConnectionInput } from "@/lib/invite";
import { useSession } from "@/lib/session";

export default function ServerScreen() {
  const router = useRouter();
  const session = useSession();
  const [address, setAddress] = useState(session.server);
  const [invite, setInvite] = useState("");
  const [error, setError] = useState(session.bootError);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const sub = Linking.addEventListener("url", ({ url }) => {
      const parsed = parseConnectionInput(url);
      if (parsed?.server) {
        setAddress(parsed.server);
        setInvite(url);
      }
    });
    return () => sub.remove();
  }, []);

  const goNext = () => {
    if (session.user) {
      router.replace("/recipes");
      return;
    }
    if (session.setupNeeded) {
      router.replace("/setup");
      return;
    }
    if (session.inviteToken) {
      router.replace("/join");
      return;
    }
    router.replace("/login");
  };

  const saveAddress = async () => {
    setBusy(true);
    setError("");
    try {
      await session.saveServerAddress(address);
      goNext();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save that server address.");
    } finally {
      setBusy(false);
    }
  };

  const useInvite = async (raw: string) => {
    setBusy(true);
    setError("");
    try {
      const parsed = await session.applyConnection(raw);
      setAddress(parsed.server);
      if (parsed.inviteToken) {
        router.replace("/join");
      } else {
        goNext();
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not use that invite link.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>Saveadish</Title>
      <Body>Enter the family server address. You only need to do this once.</Body>
      <Field
        label="Server address"
        value={address}
        onChangeText={setAddress}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        placeholder="https://recipes.example.com"
      />
      <Button label={busy ? "Checking…" : "Save and continue"} onPress={saveAddress} disabled={busy} />
      <Muted>Or paste an invite link. The app will fill in the server address.</Muted>
      <Field
        label="Invite link"
        value={invite}
        onChangeText={setInvite}
        autoCapitalize="none"
        autoCorrect={false}
        placeholder="https://recipes.example.com/invite/…"
      />
      <Button
        label="Use invite link"
        kind="secondary"
        onPress={() => useInvite(invite)}
        disabled={busy || !invite.trim()}
      />
      <Button label="Scan invite QR code" kind="secondary" onPress={() => router.push("/scan")} />
      <ErrorText>{error}</ErrorText>
    </Screen>
  );
}
