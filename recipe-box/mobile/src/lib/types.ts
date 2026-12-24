export type User = {
  id: number;
  username: string;
  display_name: string;
  role: "admin" | "member";
};

export type Recipe = {
  id: number;
  title: string;
  servings: string;
  prep_time: string;
  cook_time: string;
  total_time: string;
  notes: string;
  source_url: string;
  source_name: string;
  raw_import: string;
  photo_name: string;
  photo_url: string;
  ingredients: string[];
  steps: string[];
  tags: string[];
  last_cooked?: string;
  days_since_cooked?: number | null;
};

export type PlanDay = {
  day: number;
  name: string;
  date: string;
  recipe: {
    id: number;
    title: string;
    photo_url: string;
    last_cooked: string;
    days_since_cooked: number | null;
  } | null;
};

export type MealPlan = {
  week_start: string;
  week_end: string;
  days: PlanDay[];
  suggestions: {
    id: number;
    title: string;
    reason: string;
  }[];
  filled_days?: number[];
};

export type RecipeDraft = {
  title: string;
  servings: string;
  prep_time: string;
  cook_time: string;
  total_time: string;
  notes: string;
  source_url: string;
  source_name: string;
  raw_import: string;
  photo_name: string;
  photo_url: string;
  ingredients: string[];
  steps: string[];
  tags: string[];
  warnings: string[];
};

export type ImportJob = {
  id: string;
  kind: string;
  status: "queued" | "running" | "review" | "failed" | "saved" | string;
  progress: string;
  error: string;
  draft: RecipeDraft | null;
};

export type PendingImport =
  | { kind: "url"; url: string }
  | { kind: "text"; text: string }
  | { kind: "photo"; uri: string; name: string; mimeType: string };

export type ConnectionHint = {
  server: string;
  inviteToken?: string;
};

export function blankDraft(): RecipeDraft {
  return {
    title: "",
    servings: "",
    prep_time: "",
    cook_time: "",
    total_time: "",
    notes: "",
    source_url: "",
    source_name: "",
    raw_import: "",
    photo_name: "",
    photo_url: "",
    ingredients: [],
    steps: [],
    tags: [],
    warnings: [],
  };
}

export function recipeToDraft(recipe: Recipe): RecipeDraft {
  return {
    title: recipe.title || "",
    servings: recipe.servings || "",
    prep_time: recipe.prep_time || "",
    cook_time: recipe.cook_time || "",
    total_time: recipe.total_time || "",
    notes: recipe.notes || "",
    source_url: recipe.source_url || "",
    source_name: recipe.source_name || "",
    raw_import: recipe.raw_import || "",
    photo_name: recipe.photo_name || "",
    photo_url: recipe.photo_url || "",
    ingredients: recipe.ingredients || [],
    steps: recipe.steps || [],
    tags: recipe.tags || [],
    warnings: [],
  };
}
