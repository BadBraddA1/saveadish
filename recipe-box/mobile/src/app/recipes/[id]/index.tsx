import { useLocalSearchParams, useRouter } from "expo-router";
import { useEffect, useState } from "react";
import { Alert, Linking } from "react-native";

import { RecipePhoto } from "@/components/RecipePhoto";
import { Body, Button, ErrorText, Heading, Loading, Muted, Screen, Title } from "@/components/ui";
import { ApiError, deleteRecipe, getRecipe, markCooked } from "@/lib/api";
import { firstParam } from "@/lib/invite";
import { useSession } from "@/lib/session";
import type { Recipe } from "@/lib/types";

export default function RecipeScreen() {
  const router = useRouter();
  const session = useSession();
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(firstParam(params.id));
  const [recipe, setRecipe] = useState<Recipe | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await getRecipe(session.server, session.token, id);
        if (!cancelled) setRecipe(data.recipe);
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          await session.handleUnauthorized();
          router.replace("/login");
          return;
        }
        if (!cancelled) setError(err instanceof Error ? err.message : "Could not open that recipe.");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [id, router, session]);

  if (!recipe && !error) {
    return <Loading label="Opening recipe…" />;
  }

  if (!recipe) {
    return (
      <Screen>
        <ErrorText>{error}</ErrorText>
        <Button label="Back to recipes" onPress={() => router.replace("/recipes")} />
      </Screen>
    );
  }

  const times = [recipe.prep_time && `Prep ${recipe.prep_time}`, recipe.cook_time && `Cook ${recipe.cook_time}`, recipe.total_time && `Total ${recipe.total_time}`]
    .filter(Boolean)
    .join(" · ");

  return (
    <Screen>
      <Title>{recipe.title}</Title>
      <RecipePhoto server={session.server} token={session.token} photoUrl={recipe.photo_url} />
      {recipe.servings ? <Body>Servings: {recipe.servings}</Body> : null}
      {times ? <Muted>{times}</Muted> : null}
      {recipe.tags.length ? <Muted>{recipe.tags.join(" · ")}</Muted> : null}
      <Button label="Cook this recipe" onPress={() => router.push(`/recipes/${recipe.id}/cook`)} />
      <Button
        label="We cooked this"
        kind="secondary"
        onPress={async () => {
          try {
            const data = await markCooked(session.server, session.token, recipe.id);
            setRecipe(data.recipe);
          } catch (err) {
            setError(err instanceof Error ? err.message : "Could not mark that meal as cooked.");
          }
        }}
      />
      {recipe.last_cooked ? (
        <Muted>
          {recipe.days_since_cooked === 0
            ? "Cooked today."
            : `Last cooked ${recipe.days_since_cooked} day${recipe.days_since_cooked === 1 ? "" : "s"} ago.`}
        </Muted>
      ) : (
        <Muted>Not cooked yet.</Muted>
      )}
      <Button label="Edit recipe" kind="secondary" onPress={() => router.push(`/recipes/${recipe.id}/edit`)} />
      <Heading>Ingredients</Heading>
      {recipe.ingredients.length ? (
        recipe.ingredients.map((item, index) => <Body key={`${index}-${item}`}>{item}</Body>)
      ) : (
        <Muted>No ingredients listed.</Muted>
      )}
      <Heading>Steps</Heading>
      {recipe.steps.length ? (
        recipe.steps.map((item, index) => (
          <Body key={`${index}-${item}`}>
            {index + 1}. {item}
          </Body>
        ))
      ) : (
        <Muted>No steps listed.</Muted>
      )}
      <Heading>Source</Heading>
      {recipe.source_name ? <Body>{recipe.source_name}</Body> : null}
      {recipe.source_url ? (
        <Button label="Open source link" kind="secondary" onPress={() => Linking.openURL(recipe.source_url)} />
      ) : (
        <Muted>No source link.</Muted>
      )}
      <Heading>Notes</Heading>
      {recipe.notes ? <Body>{recipe.notes}</Body> : <Muted>No notes.</Muted>}
      <Button
        label="Delete recipe"
        kind="danger"
        onPress={() => {
          Alert.alert("Delete this recipe?", "This removes it from the family book.", [
            { text: "Keep", style: "cancel" },
            {
              text: "Delete",
              style: "destructive",
              onPress: async () => {
                try {
                  await deleteRecipe(session.server, session.token, recipe.id);
                  router.replace("/recipes");
                } catch (err) {
                  setError(err instanceof Error ? err.message : "Could not delete that recipe.");
                }
              },
            },
          ]);
        }}
      />
      <ErrorText>{error}</ErrorText>
    </Screen>
  );
}
