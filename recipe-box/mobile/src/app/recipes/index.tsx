import { useFocusEffect, useRouter } from "expo-router";
import { useCallback, useState } from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";

import { RecipePhoto } from "@/components/RecipePhoto";
import { Body, Button, Chip, ErrorText, Field, Loading, Muted, Screen, Title } from "@/components/ui";
import { ApiError, listRecipes } from "@/lib/api";
import { useSession } from "@/lib/session";
import { colors, fonts, type } from "@/lib/theme";
import type { Recipe } from "@/lib/types";

export default function RecipeListScreen() {
  const router = useRouter();
  const session = useSession();
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("");
  const [recipes, setRecipes] = useState<Recipe[]>([]);
  const [tags, setTags] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    if (!session.server || !session.token) return;
    setError("");
    try {
      const data = await listRecipes(session.server, session.token, query, tag);
      setRecipes(data.recipes);
      setTags(data.tags);
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        await session.handleUnauthorized();
        router.replace("/login");
        return;
      }
      setError(err instanceof Error ? err.message : "Could not load recipes.");
    } finally {
      setLoading(false);
    }
  }, [query, router, session, tag]);

  useFocusEffect(
    useCallback(() => {
      setLoading(true);
      const timer = setTimeout(() => {
        load();
      }, 200);
      return () => clearTimeout(timer);
    }, [load]),
  );

  return (
    <Screen>
      <Title>Saveadish</Title>
      <Muted>{session.user?.display_name ? `Signed in as ${session.user.display_name}` : session.server}</Muted>
      <Button label="Add a recipe" onPress={() => router.push("/add")} />
      <Button label="This week" kind="secondary" onPress={() => router.push("/plan" as never)} />
      <Field
        label="Search"
        value={query}
        onChangeText={setQuery}
        placeholder="Search recipes"
        autoCorrect={false}
      />
      {tags.length ? (
        <View style={styles.tags}>
          <Chip label="All" selected={!tag} onPress={() => setTag("")} />
          {tags.map((item) => (
            <Chip key={item} label={item} selected={tag === item} onPress={() => setTag(item)} />
          ))}
        </View>
      ) : null}
      <ErrorText>{error}</ErrorText>
      {loading ? <Loading label="Loading recipes…" /> : null}
      {!loading && recipes.length === 0 ? (
        <Body>No recipes yet. Add one with a link, a photo, or pasted text.</Body>
      ) : null}
      {recipes.map((recipe) => (
        <Pressable
          key={recipe.id}
          onPress={() => router.push(`/recipes/${recipe.id}`)}
          style={styles.card}
        >
          <RecipePhoto
            server={session.server}
            token={session.token}
            photoUrl={recipe.photo_url}
            height={160}
          />
          <Text style={styles.cardTitle}>{recipe.title}</Text>
          {recipe.tags.length ? <Muted>{recipe.tags.join(" · ")}</Muted> : null}
        </Pressable>
      ))}
      <Button
        label="Sign out"
        kind="secondary"
        onPress={async () => {
          await session.signOut();
          router.replace("/login");
        }}
      />
      <Button label="Change server address" kind="secondary" onPress={() => router.push("/server")} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  tags: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 10,
  },
  card: {
    backgroundColor: colors.card,
    borderWidth: 2,
    borderColor: colors.line,
    borderRadius: 16,
    padding: 12,
    gap: 10,
  },
  cardTitle: {
    fontFamily: fonts.bold,
    fontSize: type.heading,
    color: colors.text,
  },
});
