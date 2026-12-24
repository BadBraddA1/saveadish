import { useLocalSearchParams, useRouter } from "expo-router";
import { useEffect, useState } from "react";

import { cleanDraft, RecipeForm, useDraftTexts } from "@/components/RecipeForm";
import { Button, ErrorText, Loading, Screen, Title } from "@/components/ui";
import { getRecipe, updateRecipe } from "@/lib/api";
import { firstParam } from "@/lib/invite";
import { useSession } from "@/lib/session";
import { blankDraft, recipeToDraft, type RecipeDraft } from "@/lib/types";

export default function EditRecipeScreen() {
  const router = useRouter();
  const session = useSession();
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(firstParam(params.id));
  const [draft, setDraft] = useState<RecipeDraft>(blankDraft());
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const texts = useDraftTexts(draft);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const data = await getRecipe(session.server, session.token, id);
        if (!cancelled) {
          const next = recipeToDraft(data.recipe);
          setDraft(next);
          texts.syncFromDraft(next);
          setReady(true);
        }
      } catch (err) {
        if (!cancelled) setError(err instanceof Error ? err.message : "Could not open that recipe.");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [id, session.server, session.token]);

  if (!ready && !error) return <Loading label="Opening recipe…" />;

  const save = async () => {
    setBusy(true);
    setError("");
    try {
      const payload = cleanDraft(draft, texts.ingredientsText, texts.stepsText, texts.tagsText);
      await updateRecipe(session.server, session.token, id, payload);
      router.replace(`/recipes/${id}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save that recipe.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>Edit recipe</Title>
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
      <Button label={busy ? "Saving…" : "Save changes"} onPress={save} disabled={busy} />
      <Button label="Cancel" kind="secondary" onPress={() => router.back()} />
    </Screen>
  );
}
