import type { ImportJob, MealPlan, PendingImport, Recipe, RecipeDraft, User } from "./types";

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.status = status;
  }
}

type RequestOptions = {
  method?: string;
  token?: string;
  body?: unknown;
  form?: FormData;
};

async function parseError(response: Response): Promise<string> {
  try {
    const data = (await response.json()) as { detail?: unknown };
    if (typeof data.detail === "string" && data.detail.trim()) {
      return data.detail;
    }
  } catch {
    // Use the fallback below.
  }
  if (response.status === 401) return "Sign in first.";
  return `The server returned ${response.status}.`;
}

export async function apiRequest<T>(server: string, path: string, options: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = {};
  if (options.token) {
    headers.Authorization = `Bearer ${options.token}`;
  }
  let body: BodyInit | undefined;
  if (options.form) {
    body = options.form;
  } else if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(options.body);
  }

  let response: Response;
  try {
    response = await fetch(`${server}${path}`, {
      method: options.method || "GET",
      headers,
      body,
    });
  } catch {
    throw new ApiError("Could not reach the family server. Check the address and your connection.", 0);
  }

  if (!response.ok) {
    throw new ApiError(await parseError(response), response.status);
  }
  if (response.status === 204) {
    return undefined as T;
  }
  return (await response.json()) as T;
}

export function photoSource(server: string, photoUrl: string, token: string) {
  if (!photoUrl) return null;
  const uri = photoUrl.startsWith("http") ? photoUrl : `${server}${photoUrl}`;
  return {
    uri,
    headers: token ? { Authorization: `Bearer ${token}` } : undefined,
  };
}

export async function getHealth(server: string) {
  return apiRequest<{ ok: boolean; name: string }>(server, "/api/health");
}

export async function getSetup(server: string) {
  return apiRequest<{ needed: boolean }>(server, "/api/setup");
}

export async function postSetup(server: string, username: string, displayName: string, password: string) {
  return apiRequest<{ user: User; token: string }>(server, "/api/setup", {
    method: "POST",
    body: { username, display_name: displayName, password },
  });
}

export async function postLogin(server: string, username: string, password: string) {
  return apiRequest<{ user: User; token: string }>(server, "/api/login", {
    method: "POST",
    body: { username, password },
  });
}

export async function postLogout(server: string, token: string) {
  try {
    await apiRequest<{ ok: boolean }>(server, "/api/logout", { method: "POST", token });
  } catch {
    // Local sign-out still proceeds if the server is unreachable.
  }
}

export async function getMe(server: string, token: string) {
  return apiRequest<{ user: User }>(server, "/api/me", { token });
}

export async function getInvite(server: string, inviteToken: string) {
  return apiRequest<{ ok: boolean; server: string }>(server, `/api/invites/${encodeURIComponent(inviteToken)}`);
}

export async function postInvite(
  server: string,
  inviteToken: string,
  username: string,
  displayName: string,
  password: string,
) {
  return apiRequest<{ user: User; token: string }>(server, `/api/invites/${encodeURIComponent(inviteToken)}`, {
    method: "POST",
    body: { username, display_name: displayName, password },
  });
}

export async function listRecipes(server: string, token: string, q = "", tag = "") {
  const params = new URLSearchParams();
  if (q) params.set("q", q);
  if (tag) params.set("tag", tag);
  const suffix = params.toString() ? `?${params.toString()}` : "";
  return apiRequest<{ recipes: Recipe[]; tags: string[] }>(server, `/api/recipes${suffix}`, { token });
}

export async function getRecipe(server: string, token: string, id: number) {
  return apiRequest<{ recipe: Recipe }>(server, `/api/recipes/${id}`, { token });
}

export async function markCooked(server: string, token: string, id: number) {
  return apiRequest<{ recipe: Recipe }>(server, `/api/recipes/${id}/cooked`, {
    method: "POST",
    token,
    body: {},
  });
}

export async function getPlan(server: string, token: string, week = "") {
  const suffix = week ? `?week=${encodeURIComponent(week)}` : "";
  return apiRequest<{ plan: MealPlan }>(server, `/api/plan${suffix}`, { token });
}

export async function setPlanSlot(
  server: string,
  token: string,
  weekStart: string,
  day: number,
  recipeId: number | null,
) {
  return apiRequest<{ plan: MealPlan }>(server, "/api/plan/slot", {
    method: "PUT",
    token,
    body: { week_start: weekStart, day, recipe_id: recipeId },
  });
}

export async function movePlanMeal(server: string, token: string, weekStart: string, fromDay: number, toDay: number) {
  return apiRequest<{ plan: MealPlan }>(server, "/api/plan/move", {
    method: "POST",
    token,
    body: { week_start: weekStart, from_day: fromDay, to_day: toDay },
  });
}

export async function autoPlan(server: string, token: string, weekStart: string) {
  return apiRequest<{ plan: MealPlan }>(server, "/api/plan/auto", {
    method: "POST",
    token,
    body: { week_start: weekStart },
  });
}

export async function createRecipe(server: string, token: string, draft: RecipeDraft, importId?: string) {
  return apiRequest<{ recipe: Recipe }>(server, "/api/recipes", {
    method: "POST",
    token,
    body: { ...draft, import_id: importId },
  });
}

export async function updateRecipe(server: string, token: string, id: number, draft: RecipeDraft) {
  return apiRequest<{ recipe: Recipe }>(server, `/api/recipes/${id}`, {
    method: "PUT",
    token,
    body: draft,
  });
}

export async function deleteRecipe(server: string, token: string, id: number) {
  return apiRequest<{ ok: boolean }>(server, `/api/recipes/${id}`, { method: "DELETE", token });
}

export async function startImport(server: string, token: string, pending: PendingImport) {
  if (pending.kind === "photo") {
    const form = new FormData();
    form.append("photo", {
      uri: pending.uri,
      name: pending.name || "recipe.jpg",
      type: pending.mimeType || "image/jpeg",
    } as unknown as Blob);
    return apiRequest<{ import: ImportJob }>(server, "/api/imports", {
      method: "POST",
      token,
      form,
    });
  }
  const body = pending.kind === "url" ? { url: pending.url } : { text: pending.text };
  return apiRequest<{ import: ImportJob }>(server, "/api/imports", {
    method: "POST",
    token,
    body,
  });
}

export async function getImport(server: string, token: string, importId: string) {
  return apiRequest<{ import: ImportJob }>(server, `/api/imports/${encodeURIComponent(importId)}`, { token });
}

export function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
