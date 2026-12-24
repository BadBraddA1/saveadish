import { useRouter } from "expo-router";
import { useState } from "react";

import { Body, Button, ErrorText, Field, Muted, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";

export default function JoinScreen() {
  const router = useRouter();
  const session = useSession();
  const [displayName, setDisplayName] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    setError("");
    try {
      await session.acceptInvite(username, displayName || username, password);
      if (session.pendingImport) {
        router.replace("/add/working");
      } else {
        router.replace("/recipes");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not join with that invite.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>Join the family</Title>
      <Body>Create your login for this recipe box. After that you can open the shared family recipes.</Body>
      <Muted>{session.server}</Muted>
      <Field label="Your name" value={displayName} onChangeText={setDisplayName} />
      <Field
        label="Username"
        value={username}
        onChangeText={setUsername}
        autoCapitalize="none"
        autoCorrect={false}
      />
      <Field label="Password" value={password} onChangeText={setPassword} secureTextEntry />
      <ErrorText>{error}</ErrorText>
      <Button label={busy ? "Joining…" : "Create my login"} onPress={submit} disabled={busy} />
      <Button label="I already have a login" kind="secondary" onPress={() => router.replace("/login")} />
    </Screen>
  );
}
