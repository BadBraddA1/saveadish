import { useRouter } from "expo-router";
import { useEffect, useRef, useState } from "react";

import { Body, Button, ErrorText, Loading, Screen, Title } from "@/components/ui";
import { ApiError, getImport, sleep, startImport } from "@/lib/api";
import { useSession } from "@/lib/session";
import type { ImportJob } from "@/lib/types";

export default function ImportWorkingScreen() {
  const router = useRouter();
  const session = useSession();
  const [job, setJob] = useState<ImportJob | null>(null);
  const [error, setError] = useState("");
  const pending = session.pendingImport;
  const startedRef = useRef(false);

  useEffect(() => {
    if (!pending) {
      setError("Nothing to import. Paste a link, choose a photo, or paste text.");
      return;
    }
    if (startedRef.current) return;
    startedRef.current = true;
    let cancelled = false;
    (async () => {
      try {
        const started = await startImport(session.server, session.token, pending);
        if (cancelled) return;
        let current = started.import;
        setJob(current);
        const deadline = Date.now() + 3 * 60 * 1000;
        while (!cancelled && current.status !== "review" && current.status !== "failed" && current.status !== "saved") {
          if (Date.now() > deadline) {
            throw new Error("This import is taking too long. Try a photo or pasted text instead.");
          }
          await sleep(1000);
          const next = await getImport(session.server, session.token, current.id);
          current = next.import;
          if (!cancelled) setJob(current);
        }
        if (cancelled) return;
        if (current.status === "review") {
          session.setPendingImport(null);
          router.replace({ pathname: "/add/review", params: { importId: current.id } });
          return;
        }
        if (current.status === "failed") {
          setError(current.error || "The server could not read that recipe.");
        }
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          await session.handleUnauthorized();
          router.replace("/login");
          return;
        }
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "The import failed.");
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [pending, router, session.server, session.token]);

  if (error) {
    return (
      <Screen>
        <Title>Could not read that recipe</Title>
        <ErrorText>{error}</ErrorText>
        <Body>Try a photo of the recipe, or paste the text instead.</Body>
        <Button
          label="Take or choose a photo"
          onPress={() => {
            session.setPendingImport(null);
            router.replace("/add");
          }}
        />
        <Button
          label="Paste text instead"
          kind="secondary"
          onPress={() => {
            session.setPendingImport(null);
            router.replace("/add");
          }}
        />
      </Screen>
    );
  }

  return (
    <Screen>
      <Title>Reading recipe</Title>
      <Loading label={job?.progress || "Sending this to the family server…"} />
      <Body>This can take a minute for a video or a photo. You will review the recipe before it is saved.</Body>
    </Screen>
  );
}
