import { AtkinsonHyperlegible_400Regular, AtkinsonHyperlegible_700Bold } from "../lib/fontAssets";
import { useFonts } from "expo-font";
import { Stack, useRouter } from "expo-router";
import * as SplashScreen from "expo-splash-screen";
import { StatusBar } from "expo-status-bar";
import { ShareIntentProvider, useShareIntentContext } from "expo-share-intent";
import Constants from "expo-constants";
import { useEffect } from "react";
import { GestureHandlerRootView } from "react-native-gesture-handler";

import { Loading } from "@/components/ui";
import { SessionProvider, useSession } from "@/lib/session";
import { TimerProvider } from "@/lib/timers";
import { colors } from "@/lib/theme";

SplashScreen.preventAutoHideAsync().catch(() => undefined);

const shareIntentDisabled = Constants.appOwnership === "expo";

function ShareIntentRouter() {
  const router = useRouter();
  const { ready } = useSession();
  const { hasShareIntent, isReady } = useShareIntentContext();

  useEffect(() => {
    if (ready && isReady && hasShareIntent) {
      router.replace("/share");
    }
  }, [hasShareIntent, isReady, ready, router]);

  return null;
}

function RootStack() {
  const { ready, user } = useSession();
  const signedIn = Boolean(user);

  if (!ready) {
    return <Loading label="Opening Saveadish…" />;
  }

  return (
    <>
      <ShareIntentRouter />
      <Stack
        screenOptions={{
          headerStyle: { backgroundColor: colors.bg },
          headerTintColor: colors.text,
          headerTitleStyle: { fontFamily: "AtkinsonBold", fontSize: 22 },
          headerShadowVisible: false,
          contentStyle: { backgroundColor: colors.bg },
        }}
      >
        <Stack.Screen name="index" options={{ headerShown: false }} />
        <Stack.Screen name="server" options={{ title: "Family server" }} />
        <Stack.Screen name="scan" options={{ title: "Scan invite" }} />
        <Stack.Screen name="login" options={{ title: "Sign in" }} />
        <Stack.Screen name="setup" options={{ title: "First account" }} />
        <Stack.Screen name="join" options={{ title: "Join the family" }} />
        <Stack.Screen name="invite/[token]" options={{ title: "Invite" }} />
        <Stack.Screen name="share" options={{ title: "Shared recipe" }} />
        <Stack.Protected guard={signedIn}>
          <Stack.Screen name="recipes/index" options={{ title: "Saveadish" }} />
          <Stack.Screen name="plan" options={{ title: "This week" }} />
          <Stack.Screen name="recipes/[id]/index" options={{ title: "Recipe" }} />
          <Stack.Screen name="recipes/[id]/cook" options={{ title: "Cook" }} />
          <Stack.Screen name="recipes/[id]/edit" options={{ title: "Edit recipe" }} />
          <Stack.Screen name="add/index" options={{ title: "Add a recipe" }} />
          <Stack.Screen name="add/working" options={{ title: "Reading recipe" }} />
          <Stack.Screen name="add/review" options={{ title: "Review recipe" }} />
        </Stack.Protected>
      </Stack>
    </>
  );
}

export default function RootLayout() {
  const [fontsLoaded] = useFonts({
    Atkinson: AtkinsonHyperlegible_400Regular,
    AtkinsonBold: AtkinsonHyperlegible_700Bold,
  });

  useEffect(() => {
    if (fontsLoaded) {
      SplashScreen.hideAsync().catch(() => undefined);
    }
  }, [fontsLoaded]);

  if (!fontsLoaded) {
    return null;
  }

  return (
    <GestureHandlerRootView style={{ flex: 1 }}>
      <ShareIntentProvider options={{ disabled: shareIntentDisabled, resetOnBackground: false }}>
        <SessionProvider>
          <TimerProvider>
            <StatusBar style="dark" />
            <RootStack />
          </TimerProvider>
        </SessionProvider>
      </ShareIntentProvider>
    </GestureHandlerRootView>
  );
}
