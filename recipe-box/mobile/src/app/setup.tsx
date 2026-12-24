import { useRouter } from "expo-router";
import { useState } from "react";

import { Body, Button, ErrorText, Field, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";

export default function SetupScreen() {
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
      await session.completeSetup(username, displayName || username, password);
      router.replace("/recipes");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create the first account.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>First account</Title>
      <Body>This recipe box does not have an account yet. Create the family admin login.</Body>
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
      <Button label={busy ? "Saving…" : "Create account"} onPress={submit} disabled={busy} />
    </Screen>
  );
}
