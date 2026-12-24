import { useRouter } from "expo-router";
import { useState } from "react";

import { Body, Button, ErrorText, Field, Muted, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";

export default function LoginScreen() {
  const router = useRouter();
  const session = useSession();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    setError("");
    try {
      await session.signIn(username, password);
      if (session.pendingImport) {
        router.replace("/add/working");
      } else {
        router.replace("/recipes");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not sign in.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>Sign in</Title>
      <Body>Use the username and password for this family recipe box.</Body>
      <Muted>{session.server}</Muted>
      <Field
        label="Username"
        value={username}
        onChangeText={setUsername}
        autoCapitalize="none"
        autoCorrect={false}
      />
      <Field label="Password" value={password} onChangeText={setPassword} secureTextEntry />
      <ErrorText>{error}</ErrorText>
      <Button label={busy ? "Signing in…" : "Sign in"} onPress={submit} disabled={busy} />
      {session.inviteToken ? (
        <Button label="Create an account with the invite" kind="secondary" onPress={() => router.push("/join")} />
      ) : null}
      <Button label="Change server address" kind="secondary" onPress={() => router.push("/server")} />
    </Screen>
  );
}
