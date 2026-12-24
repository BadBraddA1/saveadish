import { useFocusEffect, useRouter } from "expo-router";
import { useCallback, useState } from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";

import { Body, Button, ErrorText, Heading, Loading, Muted, Screen, Title } from "@/components/ui";
import { ApiError, autoPlan, getPlan, listRecipes, movePlanMeal, setPlanSlot } from "@/lib/api";
import { useSession } from "@/lib/session";
import { colors, fonts, type } from "@/lib/theme";
import type { MealPlan, Recipe } from "@/lib/types";

function shiftWeek(weekStart: string, days: number) {
  const start = new Date(weekStart + "T12:00:00");
  start.setDate(start.getDate() + days);
  const month = String(start.getMonth() + 1).padStart(2, "0");
  const day = String(start.getDate()).padStart(2, "0");
  return `${start.getFullYear()}-${month}-${day}`;
}

export default function PlanScreen() {
  const router = useRouter();
  const session = useSession();
  const [plan, setPlan] = useState<MealPlan | null>(null);
  const [recipes, setRecipes] = useState<Recipe[]>([]);
  const [week, setWeek] = useState("");
  const [picking, setPicking] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [loading, setLoading] = useState(true);

  const load = useCallback(
    async (nextWeek = week) => {
      if (!session.server || !session.token) return;
      setError("");
      try {
        const [planData, recipeData] = await Promise.all([
          getPlan(session.server, session.token, nextWeek),
          listRecipes(session.server, session.token),
        ]);
        setPlan(planData.plan);
        setWeek(planData.plan.week_start);
        setRecipes(recipeData.recipes);
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          await session.handleUnauthorized();
          router.replace("/login");
          return;
        }
        setError(err instanceof Error ? err.message : "Could not load this week.");
      } finally {
        setLoading(false);
      }
    },
    [router, session, week],
  );

  useFocusEffect(
    useCallback(() => {
      setLoading(true);
      load(week);
    }, [load, week]),
  );

  async function run(action: () => Promise<{ plan: MealPlan }>, message = "") {
    setError("");
    try {
      const data = await action();
      setPlan(data.plan);
      setNote(message);
      setPicking(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "That change did not save.");
    }
  }

  if (loading && !plan) {
    return <Loading label="Loading this week…" />;
  }

  return (
    <Screen>
      <Title>This week</Title>
      <Muted>{plan ? `${plan.week_start} to ${plan.week_end}` : ""}</Muted>
      <Body>Move a meal, or fill the empty days from recipes you have not cooked lately.</Body>
      <View style={styles.row}>
        <View style={styles.rowItem}>
          <Button label="Previous week" kind="secondary" onPress={() => week && load(shiftWeek(week, -7))} />
        </View>
        <View style={styles.rowItem}>
          <Button label="Next week" kind="secondary" onPress={() => week && load(shiftWeek(week, 7))} />
        </View>
      </View>
      <Button
        label="Fill empty days"
        onPress={() =>
          run(() => autoPlan(session.server, session.token, week), "Empty days are filled. Move anything that does not fit.")
        }
      />
      {note ? <Muted>{note}</Muted> : null}
      <ErrorText>{error}</ErrorText>
      {plan?.days.map((day) => (
        <View key={day.day} style={styles.day}>
          <Heading>{day.name}</Heading>
          <Muted>{day.date}</Muted>
          {day.recipe ? (
            <Pressable onPress={() => router.push(`/recipes/${day.recipe?.id}`)}>
              <Text style={styles.meal}>{day.recipe.title}</Text>
            </Pressable>
          ) : (
            <Muted>Nothing planned.</Muted>
          )}
          <View style={styles.row}>
            <View style={styles.rowItem}>
              <Button
                label="Earlier"
                kind="secondary"
                disabled={!day.recipe || day.day === 0}
                onPress={() => run(() => movePlanMeal(session.server, session.token, week, day.day, day.day - 1))}
              />
            </View>
            <View style={styles.rowItem}>
              <Button
                label="Later"
                kind="secondary"
                disabled={!day.recipe || day.day === 6}
                onPress={() => run(() => movePlanMeal(session.server, session.token, week, day.day, day.day + 1))}
              />
            </View>
          </View>
          <Button label="Choose a recipe" kind="secondary" onPress={() => setPicking(day.day)} />
          {day.recipe ? (
            <Button
              label="Clear"
              kind="secondary"
              onPress={() => run(() => setPlanSlot(session.server, session.token, week, day.day, null))}
            />
          ) : null}
          {picking === day.day
            ? recipes.map((recipe) => (
                <Button
                  key={recipe.id}
                  label={recipe.title}
                  kind="secondary"
                  onPress={() => run(() => setPlanSlot(session.server, session.token, week, day.day, recipe.id))}
                />
              ))
            : null}
        </View>
      ))}
      <Heading>Haven't cooked lately</Heading>
      {plan?.suggestions.length ? (
        plan.suggestions.map((item) => (
          <View key={item.id} style={styles.day}>
            <Text style={styles.meal}>{item.title}</Text>
            <Muted>{item.reason}</Muted>
            <Button
              label="Add to this week"
              onPress={() => {
                const empty = plan.days.find((day) => !day.recipe);
                if (!empty) {
                  setError("Every day already has a meal. Clear or move one first.");
                  return;
                }
                run(
                  () => setPlanSlot(session.server, session.token, week, empty.day, item.id),
                  "Added to the first empty day. Move it if you want another night.",
                );
              }}
            />
          </View>
        ))
      ) : (
        <Muted>Nothing is waiting. Cook a few meals and the book will remember.</Muted>
      )}
    </Screen>
  );
}

const styles = StyleSheet.create({
  row: {
    flexDirection: "row",
    gap: 12,
  },
  rowItem: {
    flex: 1,
  },
  day: {
    gap: 8,
    paddingVertical: 8,
  },
  meal: {
    fontFamily: fonts.bold,
    fontSize: type.heading,
    color: colors.text,
  },
});
