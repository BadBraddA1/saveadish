import AsyncStorage from "@react-native-async-storage/async-storage";
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { Platform } from "react-native";

import { formatRemain } from "./durations";

export type CookTimer = {
  id: string;
  label: string;
  startedAt: number;
  endsAt: number;
  done: boolean;
};

type TimerContextValue = {
  timers: CookTimer[];
  startTimer: (seconds: number, label: string) => Promise<void>;
  clearTimer: (id: string) => Promise<void>;
};

const TimerContext = createContext<TimerContextValue | null>(null);
const STORE = "family-recipes-timers";

async function showLive(timer: CookTimer) {
  if (Platform.OS === "ios") {
    try {
      const activity = (await import("../widgets/CookTimerActivity")).default;
      activity.start(
        {
          label: timer.label,
          startedAt: timer.startedAt,
          endsAt: timer.endsAt,
          done: false,
        },
        "familyrecipes://timers",
        new Date(timer.endsAt),
      );
    } catch {
      // Live Activities need a development build. The in-app timer still runs.
    }
  }
  if (Platform.OS === "android") {
    try {
      const notice = (await import("../widgets/CookTimerNotification")).default;
      await notice.post(
        { label: timer.label, remaining: formatRemain(timer.endsAt - Date.now()), done: false },
        { id: timer.id, ongoing: true },
      );
    } catch {
      // Ongoing notifications need a development build.
    }
  }
}

async function finishLive(timer: CookTimer) {
  if (Platform.OS === "ios") {
    try {
      const activity = (await import("../widgets/CookTimerActivity")).default;
      const current = activity.getInstances?.() || [];
      for (const instance of current) {
        await instance.update(
          { label: timer.label, startedAt: timer.startedAt, endsAt: timer.endsAt, done: true },
          new Date(Date.now() + 15 * 60 * 1000),
        );
      }
    } catch {
      // The in-app timer still shows that time is up.
    }
  }
  if (Platform.OS === "android") {
    try {
      const notice = (await import("../widgets/CookTimerNotification")).default;
      await notice.post(
        { label: timer.label, remaining: "0:00", done: true },
        { id: timer.id, ongoing: false, timeoutAfter: 15 * 60 * 1000 },
      );
    } catch {
      // The in-app timer still shows that time is up.
    }
  }
}

export function TimerProvider({ children }: { children: ReactNode }) {
  const [timers, setTimers] = useState<CookTimer[]>([]);

  useEffect(() => {
    AsyncStorage.getItem(STORE).then((raw) => {
      if (!raw) return;
      try {
        const saved = JSON.parse(raw) as CookTimer[];
        if (Array.isArray(saved)) setTimers(saved);
      } catch {
        setTimers([]);
      }
    });
  }, []);

  useEffect(() => {
    AsyncStorage.setItem(STORE, JSON.stringify(timers)).catch(() => undefined);
  }, [timers]);

  useEffect(() => {
    const tick = setInterval(() => {
      setTimers((current) => {
        let changed = false;
        const next = current.map((timer) => {
          if (!timer.done && timer.endsAt <= Date.now()) {
            changed = true;
            finishLive(timer);
            return { ...timer, done: true };
          }
          return timer;
        });
        return changed ? next : current;
      });
    }, 500);
    return () => clearInterval(tick);
  }, []);

  const value = useMemo<TimerContextValue>(
    () => ({
      timers,
      startTimer: async (seconds, label) => {
        const now = Date.now();
        const timer: CookTimer = {
          id: `${now}-${Math.random().toString(16).slice(2)}`,
          label,
          startedAt: now,
          endsAt: now + seconds * 1000,
          done: false,
        };
        setTimers((current) => [...current, timer]);
        await showLive(timer);
      },
      clearTimer: async (id) => {
        setTimers((current) => current.filter((timer) => timer.id !== id));
      },
    }),
    [timers],
  );

  return <TimerContext.Provider value={value}>{children}</TimerContext.Provider>;
}

export function useTimers() {
  const value = useContext(TimerContext);
  if (!value) throw new Error("Timers are not ready.");
  return value;
}
