import { useLocalSearchParams, useRouter } from "expo-router";
import { useEffect, useState } from "react";
import { StyleSheet, Text, View } from "react-native";

import { cleanDraft, RecipeForm, useDraftTexts } from "@/components/RecipeForm";
import { RecipePhoto } from "@/components/RecipePhoto";
import { Body, Button, ErrorText, Loading, Screen, Title } from "@/components/ui";
import { createRecipe, getImport } from "@/lib/api";
import { firstParam } from "@/lib/invite";
import { useSession } from "@/lib/session";
import { colors, fonts, type } from "@/lib/theme";
import { blankDraft, type RecipeDraft } from "@/lib/types";

export default function ReviewScreen() {
  const router = useRouter();
  const session = useSession();
  const params = useLocalSearchParams<{ importId?: string }>();
  const importId = firstParam(params.importId);
  const [draft, setDraft] = useState<RecipeDraft>(blankDraft());
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const texts = useDraftTexts(draft);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await getImport(session.server, session.token, importId);
        if (cancelled) return;
        if (data.import.status === "failed") {
          setError(data.import.error || "The server could not read that recipe.");
          return;
        }
        const next = { ...blankDraft(), ...(data.import.draft || {}) };
        const loaded = {
          ...next,
          ingredients: next.ingredients || [],
          steps: next.steps || [],
          tags: next.tags || [],
          warnings: next.warnings || [],
        };
        setDraft(loaded);
        texts.syncFromDraft(loaded);
        setReady(true);
      } catch (err) {
        if (!cancelled) setError(err instanceof Error ? err.message : "Could not open the review.");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [importId, session.server, session.token]);

  if (error && !ready) {
    return (
      <Screen>
        <Title>Could not read that recipe</Title>
        <ErrorText>{error}</ErrorText>
        <Body>Try a photo of the recipe, or paste the text instead.</Body>
        <Button label="Take or choose a photo" onPress={() => router.replace("/add")} />
        <Button label="Paste text instead" kind="secondary" onPress={() => router.replace("/add")} />
      </Screen>
    );
  }

  if (!ready) return <Loading label="Opening review…" />;

  const save = async () => {
    setBusy(true);
    setError("");
    try {
      const payload = cleanDraft(draft, texts.ingredientsText, texts.stepsText, texts.tagsText);
      const saved = await createRecipe(session.server, session.token, payload, importId);
      router.replace(`/recipes/${saved.recipe.id}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save that recipe.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>Review recipe</Title>
      <Body>Check the recipe and fix anything that looks wrong. It is saved only after you tap Save.</Body>
      {draft.warnings.length ? (
        <View style={styles.warnings}>
          {draft.warnings.map((warning) => (
            <Text key={warning} style={styles.warningText}>
              {warning}
            </Text>
          ))}
        </View>
      ) : null}
      <RecipePhoto server={session.server} token={session.token} photoUrl={draft.photo_url} />
      <RecipeForm
        draft={draft}
        onChange={setDraft}
        ingredientsText={texts.ingredientsText}
        stepsText={texts.stepsText}
        tagsText={texts.tagsText}
        onIngredientsText={texts.setIngredientsText}
        onStepsText={texts.setStepsText}
        onTagsText={texts.setTagsText}
      />
      <ErrorText>{error}</ErrorText>
      <Button label={busy ? "Saving…" : "Save recipe"} onPress={save} disabled={busy} />
      <Button label="Do not save" kind="secondary" onPress={() => router.replace("/recipes")} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  warnings: {
    backgroundColor: colors.warningBg,
    borderWidth: 2,
    borderColor: colors.line,
    borderRadius: 12,
    padding: 12,
    gap: 8,
  },
  warningText: {
    fontFamily: fonts.bold,
    fontSize: type.body,
    color: colors.text,
  },
});
