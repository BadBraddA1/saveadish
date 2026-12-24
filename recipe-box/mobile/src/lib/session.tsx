import { createContext, use, useCallback, useEffect, useMemo, useState, type PropsWithChildren } from "react";

import * as api from "./api";
import { ApiError } from "./api";
import { normalizeServer, parseConnectionInput } from "./invite";
import {
  clearLogin,
  loadServer,
  loadToken,
  saveSavedUser,
  saveServer,
  saveToken,
} from "./storage";
import type { ConnectionHint, PendingImport, User } from "./types";

type SessionValue = {
  ready: boolean;
  server: string;
  token: string;
  user: User | null;
  setupNeeded: boolean;
  inviteToken: string;
  pendingImport: PendingImport | null;
  bootError: string;
  applyConnection: (raw: string) => Promise<ConnectionHint>;
  saveServerAddress: (server: string) => Promise<void>;
  refreshSetup: () => Promise<boolean>;
  signIn: (username: string, password: string) => Promise<void>;
  completeSetup: (username: string, displayName: string, password: string) => Promise<void>;
  acceptInvite: (username: string, displayName: string, password: string) => Promise<void>;
  signOut: () => Promise<void>;
  setInviteToken: (token: string) => void;
  setPendingImport: (pending: PendingImport | null) => void;
  handleUnauthorized: () => Promise<void>;
};

const SessionContext = createContext<SessionValue | null>(null);

export function useSession() {
  const value = use(SessionContext);
  if (!value) {
    throw new Error("useSession must be used inside SessionProvider");
  }
  return value;
}

export function SessionProvider({ children }: PropsWithChildren) {
  const [ready, setReady] = useState(false);
  const [server, setServer] = useState("");
  const [token, setToken] = useState("");
  const [user, setUser] = useState<User | null>(null);
  const [setupNeeded, setSetupNeeded] = useState(false);
  const [inviteToken, setInviteToken] = useState("");
  const [pendingImport, setPendingImport] = useState<PendingImport | null>(null);
  const [bootError, setBootError] = useState("");

  const persistUser = useCallback(async (nextUser: User, nextToken: string) => {
    setUser(nextUser);
    setToken(nextToken);
    await saveToken(nextToken);
    await saveSavedUser(JSON.stringify(nextUser));
  }, []);

  const handleUnauthorized = useCallback(async () => {
    setUser(null);
    setToken("");
    await clearLogin();
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const savedServer = await loadServer();
        const savedToken = await loadToken();
        if (cancelled) return;
        setServer(savedServer);
        if (savedServer) {
          try {
            const setup = await api.getSetup(savedServer);
            if (!cancelled) setSetupNeeded(setup.needed);
          } catch (error) {
            if (!cancelled) {
              setBootError(error instanceof Error ? error.message : "Could not reach the family server.");
            }
          }
        }
        if (savedServer && savedToken) {
          try {
            const me = await api.getMe(savedServer, savedToken);
            if (cancelled) return;
            setToken(savedToken);
            setUser(me.user);
            await saveSavedUser(JSON.stringify(me.user));
          } catch (error) {
            await clearLogin();
            if (!(error instanceof ApiError && error.status === 401) && !cancelled) {
              setBootError(error instanceof Error ? error.message : "Could not check the saved login.");
            }
          }
        }
      } finally {
        if (!cancelled) setReady(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const saveServerAddress = useCallback(async (next: string) => {
    const normalized = normalizeServer(next);
    if (!normalized) {
      throw new Error("Enter a server address such as https://recipes.example.com");
    }
    await api.getHealth(normalized);
    await saveServer(normalized);
    setServer(normalized);
    setBootError("");
    try {
      const setup = await api.getSetup(normalized);
      setSetupNeeded(setup.needed);
    } catch {
      setSetupNeeded(false);
    }
  }, []);

  const applyConnection = useCallback(
    async (raw: string) => {
      const parsed = parseConnectionInput(raw);
      if (!parsed?.server) {
        throw new Error("That does not look like a server address or invite link.");
      }
      await saveServerAddress(parsed.server);
      if (parsed.inviteToken) {
        setInviteToken(parsed.inviteToken);
        try {
          await api.getInvite(parsed.server, parsed.inviteToken);
        } catch (error) {
          throw new Error(error instanceof Error ? error.message : "That invite is no longer good.");
        }
      }
      return parsed;
    },
    [saveServerAddress],
  );

  const refreshSetup = useCallback(async () => {
    if (!server) return false;
    const setup = await api.getSetup(server);
    setSetupNeeded(setup.needed);
    return setup.needed;
  }, [server]);

  const signIn = useCallback(
    async (username: string, password: string) => {
      if (!server) throw new Error("Enter the family server address first.");
      const result = await api.postLogin(server, username.trim(), password);
      await persistUser(result.user, result.token);
    },
    [persistUser, server],
  );

  const completeSetup = useCallback(
    async (username: string, displayName: string, password: string) => {
      if (!server) throw new Error("Enter the family server address first.");
      const result = await api.postSetup(server, username.trim(), displayName.trim(), password);
      setSetupNeeded(false);
      await persistUser(result.user, result.token);
    },
    [persistUser, server],
  );

  const acceptInvite = useCallback(
    async (username: string, displayName: string, password: string) => {
      if (!server) throw new Error("Enter the family server address first.");
      if (!inviteToken) throw new Error("That invite is missing.");
      const result = await api.postInvite(server, inviteToken, username.trim(), displayName.trim(), password);
      setInviteToken("");
      await persistUser(result.user, result.token);
    },
    [inviteToken, persistUser, server],
  );

  const signOut = useCallback(async () => {
    if (server && token) {
      await api.postLogout(server, token);
    }
    await handleUnauthorized();
  }, [handleUnauthorized, server, token]);

  const value = useMemo<SessionValue>(
    () => ({
      ready,
      server,
      token,
      user,
      setupNeeded,
      inviteToken,
      pendingImport,
      bootError,
      applyConnection,
      saveServerAddress,
      refreshSetup,
      signIn,
      completeSetup,
      acceptInvite,
      signOut,
      setInviteToken,
      setPendingImport,
      handleUnauthorized,
    }),
    [
      ready,
      server,
      token,
      user,
      setupNeeded,
      inviteToken,
      pendingImport,
      bootError,
      applyConnection,
      saveServerAddress,
      refreshSetup,
      signIn,
      completeSetup,
      acceptInvite,
      signOut,
      handleUnauthorized,
    ],
  );

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}
