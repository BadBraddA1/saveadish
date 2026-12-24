import { useState } from "react";
import { View } from "react-native";

import { Field } from "@/components/ui";
import type { RecipeDraft } from "@/lib/types";

export function cleanDraft(draft: RecipeDraft, ingredientsText: string, stepsText: string, tagsText: string): RecipeDraft {
  return {
    ...draft,
    ingredients: ingredientsText
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean),
    steps: stepsText
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean),
    tags: tagsText
      .split(",")
      .map((tag) => tag.trim())
      .filter(Boolean),
  };
}

export function RecipeForm({
  draft,
  onChange,
  ingredientsText,
  stepsText,
  tagsText,
  onIngredientsText,
  onStepsText,
  onTagsText,
}: {
  draft: RecipeDraft;
  onChange: (next: RecipeDraft) => void;
  ingredientsText: string;
  stepsText: string;
  tagsText: string;
  onIngredientsText: (value: string) => void;
  onStepsText: (value: string) => void;
  onTagsText: (value: string) => void;
}) {
  const set = (patch: Partial<RecipeDraft>) => onChange({ ...draft, ...patch });

  return (
    <View style={{ gap: 16 }}>
      <Field label="Title" value={draft.title} onChangeText={(title) => set({ title })} />
      <Field label="Servings" value={draft.servings} onChangeText={(servings) => set({ servings })} />
      <Field label="Prep time" value={draft.prep_time} onChangeText={(prep_time) => set({ prep_time })} />
      <Field label="Cook time" value={draft.cook_time} onChangeText={(cook_time) => set({ cook_time })} />
      <Field label="Total time" value={draft.total_time} onChangeText={(total_time) => set({ total_time })} />
      <Field label="Tags" value={tagsText} onChangeText={onTagsText} placeholder="dinner, soup" />
      <Field
        label="Ingredients, one per line"
        value={ingredientsText}
        onChangeText={onIngredientsText}
        multiline
      />
      <Field label="Steps, one per line" value={stepsText} onChangeText={onStepsText} multiline />
      <Field label="Source name" value={draft.source_name} onChangeText={(source_name) => set({ source_name })} />
      <Field
        label="Source link"
        value={draft.source_url}
        onChangeText={(source_url) => set({ source_url })}
        autoCapitalize="none"
      />
      <Field label="Notes" value={draft.notes} onChangeText={(notes) => set({ notes })} multiline />
    </View>
  );
}

export function useDraftTexts(draft: RecipeDraft) {
  const [ingredientsText, setIngredientsText] = useState(draft.ingredients.join("\n"));
  const [stepsText, setStepsText] = useState(draft.steps.join("\n"));
  const [tagsText, setTagsText] = useState(draft.tags.join(", "));

  const syncFromDraft = (next: RecipeDraft) => {
    setIngredientsText((next.ingredients || []).join("\n"));
    setStepsText((next.steps || []).join("\n"));
    setTagsText((next.tags || []).join(", "));
  };

  return {
    ingredientsText,
    stepsText,
    tagsText,
    setIngredientsText,
    setStepsText,
    setTagsText,
    syncFromDraft,
  };
}
