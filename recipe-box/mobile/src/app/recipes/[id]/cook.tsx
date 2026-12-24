import { useKeepAwake } from "expo-keep-awake";
import { useLocalSearchParams, useRouter } from "expo-router";
import { useEffect, useState } from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";

import { Body, Button, ErrorText, Field, Loading, Screen, Title } from "@/components/ui";
import { getRecipe, markCooked } from "@/lib/api";
import { findDurations, formatRemain } from "@/lib/durations";
import { firstParam } from "@/lib/invite";
import { useSession } from "@/lib/session";
import { useTimers } from "@/lib/timers";
import { colors, fonts, tap, type } from "@/lib/theme";
import type { Recipe } from "@/lib/types";

function CookKeepAwake() {
  useKeepAwake("family-recipes-cook");
  return null;
}

export default function CookScreen() {
  const router = useRouter();
  const session = useSession();
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(firstParam(params.id));
  const [recipe, setRecipe] = useState<Recipe | null>(null);
  const [error, setError] = useState("");
  const [stepIndex, setStepIndex] = useState(0);
  const [keepOn, setKeepOn] = useState(false);
  const [showIngredients, setShowIngredients] = useState(false);
  const [minutes, setMinutes] = useState("10");
  const [timerLabel, setTimerLabel] = useState("");
  const timers = useTimers();
  const [, setNow] = useState(Date.now());

  useEffect(() => {
    const tick = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(tick);
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await getRecipe(session.server, session.token, id);
        if (!cancelled) setRecipe(data.recipe);
      } catch (err) {
        if (!cancelled) setError(err instanceof Error ? err.message : "Could not open cook mode.");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [id, session.server, session.token]);

  if (!recipe && !error) {
    return <Loading label="Opening cook mode…" />;
  }
  if (!recipe) {
    return (
      <Screen>
        <ErrorText>{error}</ErrorText>
        <Button label="Back" onPress={() => router.back()} />
      </Screen>
    );
  }

  const steps = recipe.steps.length ? recipe.steps : ["No steps are listed for this recipe."];
  const step = steps[Math.min(stepIndex, steps.length - 1)];
  const last = stepIndex >= steps.length - 1;

  return (
    <Screen>
      {keepOn ? <CookKeepAwake /> : null}
      <Title>{recipe.title}</Title>
      <Text style={styles.progress}>
        Step {stepIndex + 1} of {steps.length}
      </Text>
      {showIngredients ? (
        <View style={styles.ingredients}>
          {recipe.ingredients.map((item, index) => (
            <Body key={`${index}-${item}`}>{item}</Body>
          ))}
        </View>
      ) : null}
      <Text style={styles.step}>{step}</Text>
      {timers.timers.map((timer) => (
        <View key={timer.id} style={styles.timer}>
          <Text style={styles.timerTime}>{timer.done ? "Done" : formatRemain(timer.endsAt - Date.now())}</Text>
          <Body>{timer.label}</Body>
          <Button label={timer.done ? "Clear timer" : "Stop timer"} kind="secondary" onPress={() => timers.clearTimer(timer.id)} />
        </View>
      ))}
      {findDurations(step).map((item) => (
        <Button
          key={item.label}
          label={`Start ${item.label} timer`}
          onPress={() => timers.startTimer(item.seconds, `${recipe.title}: ${step}`)}
        />
      ))}
      <Field label="Minutes" value={minutes} onChangeText={setMinutes} keyboardType="decimal-pad" />
      <Field
        label="What the timer is for"
        value={timerLabel || recipe.title}
        onChangeText={setTimerLabel}
      />
      <Button
        label="Start this timer"
        kind="secondary"
        onPress={() => {
          const value = Number(minutes);
          if (value > 0) timers.startTimer(Math.round(value * 60), timerLabel || recipe.title);
        }}
      />
      <Pressable
        accessibilityRole="switch"
        accessibilityState={{ checked: keepOn }}
        accessibilityLabel="Keep screen on"
        onPress={() => setKeepOn((value) => !value)}
        style={[styles.toggle, keepOn ? styles.toggleOn : null]}
      >
        <Text style={[styles.toggleLabel, keepOn ? styles.toggleLabelOn : null]}>
          Keep screen on: {keepOn ? "On" : "Off"}
        </Text>
      </Pressable>
      <Button
        label={showIngredients ? "Hide ingredients" : "Show ingredients"}
        kind="secondary"
        onPress={() => setShowIngredients((value) => !value)}
      />
      <View style={styles.nav}>
        <View style={styles.navItem}>
          <Button
            label="Previous"
            kind="secondary"
            onPress={() => setStepIndex((value) => Math.max(0, value - 1))}
            disabled={stepIndex === 0}
          />
        </View>
        <View style={styles.navItem}>
          <Button
            label={last ? "Done" : "Next"}
            onPress={() => {
              if (last) {
                setKeepOn(false);
                router.back();
                return;
              }
              setStepIndex((value) => value + 1);
            }}
          />
        </View>
      </View>
      {last ? (
        <Button
          label="We cooked this"
          kind="secondary"
          onPress={async () => {
            try {
              await markCooked(session.server, session.token, recipe.id);
              setKeepOn(false);
              router.back();
            } catch (err) {
              setError(err instanceof Error ? err.message : "Could not mark that meal as cooked.");
            }
          }}
        />
      ) : null}
      <ErrorText>{error}</ErrorText>
    </Screen>
  );
}

const styles = StyleSheet.create({
  progress: {
    fontFamily: fonts.bold,
    fontSize: type.heading,
    color: colors.text,
  },
  step: {
    fontFamily: fonts.bold,
    fontSize: type.cook,
    lineHeight: 44,
    color: colors.text,
  },
  ingredients: {
    gap: 8,
    padding: 12,
    borderWidth: 2,
    borderColor: colors.line,
    borderRadius: 12,
    backgroundColor: colors.card,
  },
  toggle: {
    minHeight: tap.minHeight,
    borderRadius: tap.radius,
    borderWidth: 2,
    borderColor: colors.line,
    backgroundColor: colors.secondary,
    alignItems: "center",
    justifyContent: "center",
    paddingHorizontal: 16,
  },
  toggleOn: {
    backgroundColor: colors.primary,
  },
  toggleLabel: {
    fontFamily: fonts.bold,
    fontSize: type.button,
    color: colors.text,
  },
  toggleLabelOn: {
    color: colors.primaryText,
  },
  timer: {
    gap: 8,
    padding: 12,
    borderWidth: 2,
    borderColor: colors.line,
    borderRadius: 12,
    backgroundColor: colors.card,
  },
  timerTime: {
    fontFamily: fonts.bold,
    fontSize: type.title,
    color: colors.text,
  },
  nav: {
    flexDirection: "row",
    gap: 12,
  },
  navItem: {
    flex: 1,
  },
});
