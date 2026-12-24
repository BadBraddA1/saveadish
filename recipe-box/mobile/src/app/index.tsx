import * as Linking from "expo-linking";
import { Redirect, useRouter } from "expo-router";
import { useEffect, useState } from "react";

import { Loading } from "@/components/ui";
import { parseConnectionInput } from "@/lib/invite";
import { useSession } from "@/lib/session";

export default function IndexScreen() {
  const router = useRouter();
  const session = useSession();
  const [handledLink, setHandledLink] = useState(false);

  useEffect(() => {
    if (!session.ready) return;
    let cancelled = false;
    (async () => {
      try {
        const initial = await Linking.getInitialURL();
        if (initial) {
          const parsed = parseConnectionInput(initial);
          if (parsed?.server) {
            await session.applyConnection(initial);
            if (!cancelled && parsed.inviteToken && !session.user) {
              router.replace("/join");
              setHandledLink(true);
              return;
            }
          }
        }
      } catch {
        // Stay on the normal first screen if the opening link cannot be used.
      }
      if (!cancelled) setHandledLink(true);
    })();
    return () => {
      cancelled = true;
    };
  }, [router, session]);

  if (!session.ready || !handledLink) {
    return <Loading label="Opening Saveadish…" />;
  }
  if (!session.server || (session.bootError && !session.user)) {
    return <Redirect href="/server" />;
  }
  if (session.user) {
    return <Redirect href="/recipes" />;
  }
  if (session.setupNeeded) {
    return <Redirect href="/setup" />;
  }
  if (session.inviteToken) {
    return <Redirect href="/join" />;
  }
  return <Redirect href="/login" />;
}
