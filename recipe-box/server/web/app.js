(() => {
  const TOKEN_KEY = "rb_token";
  const SOCIAL_HOSTS = [
    "tiktok.com",
    "instagram.com",
    "youtube.com",
    "youtu.be",
    "facebook.com",
    "fb.watch",
    "fb.com",
  ];

  const state = {
    user: null,
    setupNeeded: false,
    bootError: "",
    flash: "",
    error: "",
    loading: false,
    recipes: [],
    tags: [],
    query: "",
    tag: "",
    recipe: null,
    importJob: null,
    importBusy: false,
    cookStep: 0,
    showIngredients: false,
    keepScreenOn: false,
    wakeNote: "",
    invite: null,
    plan: null,
    planWeek: "",
    admin: {
      users: [],
      settings: null,
      imports: [],
      invite: null,
    },
    deleteArmed: false,
    timers: [],
    timerDraftMinutes: "10",
    timerDraftLabel: "",
  };

  let wakeLock = null;
  let pollTimer = 0;
  let searchTimer = 0;
  let renderToken = 0;

  const app = document.getElementById("app");

  function esc(value) {
    return String(value ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#39;");
  }

  function token() {
    return sessionStorage.getItem(TOKEN_KEY) || "";
  }

  function setToken(value) {
    if (value) sessionStorage.setItem(TOKEN_KEY, value);
    else sessionStorage.removeItem(TOKEN_KEY);
  }

  function parseRoute(path = location.pathname) {
    const parts = path.replace(/\/+$/, "").split("/").filter(Boolean);
    if (parts[0] === "invite" && parts[1]) return { name: "invite", token: parts[1] };
    if (parts[0] === "signin") return { name: "signin" };
    if (parts[0] === "setup") return { name: "setup" };
    if (parts[0] === "add") return { name: "add" };
    if (parts[0] === "plan") return { name: "plan" };
    if (parts[0] === "admin") return { name: "admin" };
    if (parts[0] === "imports" && parts[1]) return { name: "import", id: parts[1] };
    if (parts[0] === "recipes" && parts[1]) {
      if (parts[2] === "cook") return { name: "cook", id: parts[1] };
      if (parts[2] === "edit") return { name: "edit", id: parts[1] };
      return { name: "recipe", id: parts[1] };
    }
    return { name: "list" };
  }

  function go(path, replace = false) {
    if (replace) history.replaceState({}, "", path);
    else history.pushState({}, "", path);
    route();
  }

  async function api(path, options = {}) {
    const headers = new Headers(options.headers || {});
    if (token() && !headers.has("Authorization")) {
      headers.set("Authorization", "Bearer " + token());
    }
    if (options.json !== undefined) {
      headers.set("Content-Type", "application/json");
    }
    const response = await fetch(path, {
      credentials: "include",
      ...options,
      headers,
      body: options.json !== undefined ? JSON.stringify(options.json) : options.body,
    });
    const type = response.headers.get("content-type") || "";
    let data = null;
    if (type.includes("application/json")) data = await response.json();
    else if (!response.ok) data = { detail: "The server could not complete that request." };
    if (!response.ok) {
      const error = new Error((data && data.detail) || "Something went wrong.");
      error.status = response.status;
      error.data = data;
      throw error;
    }
    return data;
  }

  function lines(text) {
    return String(text || "")
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
  }

  function tagList(text) {
    return String(text || "")
      .split(/[,\n]/)
      .map((item) => item.trim())
      .filter(Boolean);
  }

  function isSocialUrl(url) {
    try {
      const host = new URL(url).hostname.toLowerCase();
      return SOCIAL_HOSTS.some((item) => host === item || host.endsWith("." + item));
    } catch {
      return false;
    }
  }

  function recipePayload(form) {
    return {
      title: form.title.value,
      servings: form.servings.value,
      prep_time: form.prep_time.value,
      cook_time: form.cook_time.value,
      total_time: form.total_time.value,
      ingredients: lines(form.ingredients.value),
      steps: lines(form.steps.value),
      tags: tagList(form.tags.value),
      notes: form.notes.value,
      source_url: form.source_url.value,
      source_name: form.source_name.value,
      raw_import: form.raw_import.value,
      photo_name: form.photo_name.value,
    };
  }

  function stopPoll() {
    if (pollTimer) {
      clearTimeout(pollTimer);
      pollTimer = 0;
    }
  }

  async function releaseWakeLock() {
    if (!wakeLock) return;
    try {
      await wakeLock.release();
    } catch {
      /* already released */
    }
    wakeLock = null;
  }

  async function requestWakeLock() {
    if (!("wakeLock" in navigator)) {
      state.wakeNote = "This browser cannot keep the screen on. Leave the phone unlocked if you need it to stay awake.";
      state.keepScreenOn = false;
      return;
    }
    try {
      wakeLock = await navigator.wakeLock.request("screen");
      state.wakeNote = "The screen will stay on until you turn this off or leave cook mode.";
      wakeLock.addEventListener("release", () => {
        wakeLock = null;
      });
    } catch {
      state.wakeNote = "The screen could not be kept on. Leave the phone unlocked if you need it to stay awake.";
      state.keepScreenOn = false;
    }
  }

  async function syncWakeLock(routeName) {
    if (routeName !== "cook" || !state.keepScreenOn) {
      await releaseWakeLock();
      if (routeName !== "cook") {
        state.keepScreenOn = false;
        state.wakeNote = "";
      }
      return;
    }
    await requestWakeLock();
  }

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && parseRoute().name === "cook" && state.keepScreenOn) {
      requestWakeLock();
    }
  });

  window.addEventListener("pagehide", () => {
    releaseWakeLock();
  });

  function shell(content, options = {}) {
    const cook = options.cook;
    const signedIn = Boolean(state.user);
    const admin = state.user && state.user.role === "admin";
    const current = parseRoute().name;
    const nav = signedIn
      ? `<nav class="top-actions" aria-label="Main">
          <span class="desktop-nav">
            <a class="btn btn-quiet" href="/" data-link ${current === "list" ? 'aria-current="page"' : ""}>Recipes</a>
            <a class="btn btn-quiet" href="/plan" data-link ${current === "plan" ? 'aria-current="page"' : ""}>This week</a>
            <a class="btn" href="/add" data-link>Add recipe</a>
            ${admin ? `<a class="btn btn-quiet" href="/admin" data-link ${current === "admin" ? 'aria-current="page"' : ""}>Admin</a>` : ""}
          </span>
          <button class="btn btn-quiet" type="button" data-action="logout">Sign out</button>
        </nav>`
      : "";
    const dock =
      signedIn && !cook
        ? `<nav class="dock" aria-label="Main">
            <a href="/" data-link ${current === "list" ? 'aria-current="page"' : ""}>Recipes</a>
            <a href="/plan" data-link ${current === "plan" ? 'aria-current="page"' : ""}>Week</a>
            <a href="/add" data-link ${current === "add" ? 'aria-current="page"' : ""}>Add</a>
            ${admin ? `<a href="/admin" data-link ${current === "admin" ? 'aria-current="page"' : ""}>Admin</a>` : ""}
          </nav>`
        : "";
    return `<div class="shell">
      <header class="top">
        <a class="brand" href="${signedIn ? "/" : "/"}" data-link><img src="/assets/mark.svg" width="32" height="32" alt="">Saveadish</a>
        ${signedIn ? `<p class="who">${esc(state.user.display_name)}</p>` : ""}
        ${nav}
      </header>
      <main id="main" class="${cook ? "cook-main" : ""}" tabindex="-1">${timerStrip()}${content}</main>
      ${dock}
    </div>`;
  }

  function field(name, label, value, extra = "") {
    return `<label>${esc(label)}<input name="${esc(name)}" value="${esc(value || "")}" ${extra}></label>`;
  }

  function recipeForm(recipe, options = {}) {
    const warnings = recipe.warnings || [];
    return `${warnings.length ? `<div class="warn"><strong>Check these before saving.</strong><ul>${warnings.map((item) => `<li>${esc(item)}</li>`).join("")}</ul></div>` : ""}
      ${recipe.photo_url ? `<img class="photo" src="${esc(recipe.photo_url)}" alt="">` : ""}
      <form class="stack" data-form="${options.form || "save-recipe"}">
        <input type="hidden" name="photo_name" value="${esc(recipe.photo_name || "")}">
        <input type="hidden" name="raw_import" value="${esc(recipe.raw_import || "")}">
        ${options.importId ? `<input type="hidden" name="import_id" value="${esc(options.importId)}">` : ""}
        ${field("title", "Title", recipe.title, "required autocomplete='off'")}
        <div class="row">
          ${field("servings", "Servings", recipe.servings)}
          ${field("prep_time", "Prep time", recipe.prep_time)}
          ${field("cook_time", "Cook time", recipe.cook_time)}
          ${field("total_time", "Total time", recipe.total_time)}
        </div>
        <label>Ingredients, one per line
          <textarea name="ingredients">${esc((recipe.ingredients || []).join("\n"))}</textarea>
        </label>
        <label>Steps, one per line
          <textarea name="steps">${esc((recipe.steps || []).join("\n"))}</textarea>
        </label>
        <label>Tags, optional
          <input name="tags" value="${esc((recipe.tags || []).join(", "))}" placeholder="optional">
        </label>
        <p class="help">Tags are optional. You can save without them.</p>
        ${field("source_name", "Source name", recipe.source_name)}
        ${field("source_url", "Source link", recipe.source_url, "inputmode='url'")}
        <label>Notes
          <textarea name="notes">${esc(recipe.notes || "")}</textarea>
        </label>
        ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
        <div class="row">
          <button type="submit">${options.submit || "Save recipe"}</button>
          ${options.cancelHref ? `<a class="btn btn-quiet" href="${esc(options.cancelHref)}" data-link>Cancel</a>` : ""}
        </div>
      </form>`;
  }

  function renderSetup() {
    app.innerHTML = shell(`<section class="auth">
      <h1>Set up Saveadish</h1>
      <p class="help">Create the first admin account for this recipe box.</p>
      <form class="stack" data-form="setup">
        ${field("display_name", "Your name", "", "required autocomplete='name'")}
        ${field("username", "Username", "", "required autocomplete='username'")}
        ${field("password", "Password", "", "required type='password' minlength='8' autocomplete='new-password'")}
        <p class="help">Use at least 8 characters.</p>
        ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
        <button type="submit">Create admin account</button>
      </form>
    </section>`);
  }

  function renderSignin() {
    app.innerHTML = shell(`<section class="auth">
      <h1>Sign in</h1>
      <form class="stack" data-form="login">
        ${field("username", "Username", "", "required autocomplete='username'")}
        ${field("password", "Password", "", "required type='password' autocomplete='current-password'")}
        ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
        <button type="submit">Sign in</button>
      </form>
    </section>`);
  }

  function renderInvite() {
    const invite = state.invite || {};
    app.innerHTML = shell(`<section class="auth">
      <h1>Join the recipe box</h1>
      ${invite.server ? `<p class="help">Server address</p><p class="server-address">${esc(invite.server)}</p>` : ""}
      ${invite.bad ? `<p class="error" role="alert">${esc(invite.bad)}</p>` : `<form class="stack" data-form="join">
        ${field("display_name", "Your name", "", "required autocomplete='name'")}
        ${field("username", "Username", "", "required autocomplete='username'")}
        ${field("password", "Password", "", "required type='password' minlength='8' autocomplete='new-password'")}
        <p class="help">Use at least 8 characters.</p>
        ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
        <button type="submit">Join</button>
      </form>`}
    </section>`);
  }

  function renderList() {
    const tags = state.tags
      .map(
        (tag) =>
          `<button class="tag" type="button" data-action="tag" data-tag="${esc(tag)}" aria-pressed="${state.tag === tag ? "true" : "false"}">${esc(tag)}</button>`
      )
      .join("");
    let body = "";
    if (state.loading && !state.recipes.length) {
      body = `<div class="skeleton" aria-hidden="true"><span></span><span></span><span></span></div><p class="status">Loading recipes…</p>`;
    } else if (state.error) {
      body = `<p class="error" role="alert">${esc(state.error)}</p><button type="button" data-action="reload-list">Try again</button>`;
    } else if (!state.recipes.length && (state.query || state.tag)) {
      body = `<div class="empty"><h2>No recipes match</h2><p>Clear the search or tag to see the whole book.</p><button type="button" class="btn-quiet" data-action="clear-filters">Clear search</button></div>`;
    } else if (!state.recipes.length) {
      body = `<div class="empty"><h2>The book is empty</h2><p>Add a recipe from a link, a photo, or pasted text. Nothing is saved until you review it.</p><a class="btn" href="/add" data-link>Add recipe</a></div>`;
    } else {
      body = `<ul class="recipe-list">${state.recipes
        .map((recipe) => {
          const thumb = recipe.photo_url
            ? `<img class="thumb" src="${esc(recipe.photo_url)}" alt="">`
            : `<span class="thumb" aria-hidden="true"></span>`;
          const meta = [recipe.total_time, (recipe.tags || []).join(", ")].filter(Boolean).join(" · ");
          return `<li><a href="/recipes/${recipe.id}" data-link>${thumb}<span><span class="recipe-title">${esc(recipe.title)}</span>${meta ? `<span class="meta">${esc(meta)}</span>` : ""}</span></a></li>`;
        })
        .join("")}</ul>`;
    }
    app.innerHTML = shell(`<h1>Recipes</h1>
      ${state.flash ? `<p class="ok">${esc(state.flash)}</p>` : ""}
      <form class="search" data-form="search">
        <label>Search
          <input name="q" value="${esc(state.query)}" placeholder="Title, ingredient, or note" autocomplete="off">
        </label>
        ${tags ? `<div class="tags" role="group" aria-label="Tags">${tags}</div>` : ""}
      </form>
      ${body}`);
  }

  function renderAdd() {
    app.innerHTML = shell(`<h1>Add a recipe</h1>
      <p class="help">Paste a link, take a photo, or paste the text. You will review it before it is saved.</p>
      ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
      <section class="panel stack">
        <h2>Paste a link</h2>
        <form class="stack" data-form="import-url">
          <label>Recipe or video link
            <input name="url" inputmode="url" autocomplete="off" placeholder="https://" required>
          </label>
          <button type="submit">Read this link</button>
        </form>
      </section>
      <section class="panel stack" style="margin-top:1rem">
        <h2>Photo</h2>
        <p class="help">A recipe card, a screenshot, or a page from a book.</p>
        <div class="row">
          <label class="file-btn">Take photo
            <input type="file" accept="image/*" capture="environment" data-action="import-photo">
          </label>
          <label class="file-btn btn-quiet">Choose photo
            <input type="file" accept="image/*" data-action="import-photo">
          </label>
        </div>
      </section>
      <section class="panel stack" style="margin-top:1rem">
        <h2>Paste text</h2>
        <form class="stack" data-form="import-text">
          <label>Recipe text
            <textarea name="text" required placeholder="Paste the recipe here"></textarea>
          </label>
          <button type="submit">Read this text</button>
        </form>
      </section>`);
  }

  function renderImport() {
    const job = state.importJob;
    if (!job) {
      app.innerHTML = shell(`<h1>Reading the recipe</h1><p class="status">Loading the import…</p>`);
      return;
    }
    if (job.status === "queued" || job.status === "running") {
      app.innerHTML = shell(`<h1>Reading the recipe</h1>
        <p class="progress-live status" aria-live="polite">${esc(job.progress || "Working on the import")}</p>
        <p class="help">This can take a minute for a video. Stay on this screen.</p>`);
      return;
    }
    if (job.status === "failed") {
      const social = job.kind === "url";
      app.innerHTML = shell(`<h1>The import failed</h1>
        <p class="error" role="alert">${esc(job.error || "The import failed.")}</p>
        <p>${social ? "A link, especially a social video, often cannot be read. Use a photo or pasted text instead." : "Try a photo of the recipe, or paste the text."}</p>
        <div class="row">
          <a class="btn" href="/add" data-link>Use a photo or pasted text</a>
        </div>
        <section class="panel stack" style="margin-top:1rem">
          <h2>Photo</h2>
          <div class="row">
            <label class="file-btn">Take photo
              <input type="file" accept="image/*" capture="environment" data-action="import-photo">
            </label>
            <label class="file-btn btn-quiet">Choose photo
              <input type="file" accept="image/*" data-action="import-photo">
            </label>
          </div>
        </section>
        <section class="panel stack" style="margin-top:1rem">
          <h2>Paste text</h2>
          <form class="stack" data-form="import-text">
            <label>Recipe text
              <textarea name="text" required></textarea>
            </label>
            <button type="submit">Read this text</button>
          </form>
        </section>`);
      return;
    }
    if (job.status === "saved") {
      app.innerHTML = shell(`<h1>Already saved</h1><p>This import is already in the book.</p><a class="btn" href="/" data-link>Back to recipes</a>`);
      return;
    }
    const draft = job.draft || {};
    app.innerHTML = shell(`<h1>Review before saving</h1>
      <p class="help">Edit anything that looks wrong. The recipe is not saved until you tap Save recipe.</p>
      ${recipeForm(draft, { form: "save-import", importId: job.id, cancelHref: "/add" })}`);
  }

  function renderRecipe() {
    const recipe = state.recipe;
    if (state.loading || !recipe) {
      app.innerHTML = shell(state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : `<p class="status">Loading recipe…</p>`);
      return;
    }
    const times = [
      recipe.servings && `Serves ${recipe.servings}`,
      recipe.prep_time && `Prep ${recipe.prep_time}`,
      recipe.cook_time && `Cook ${recipe.cook_time}`,
      recipe.total_time && `Total ${recipe.total_time}`,
    ].filter(Boolean);
    app.innerHTML = shell(`
      ${recipe.photo_url ? `<img class="photo" src="${esc(recipe.photo_url)}" alt="">` : ""}
      <h1>${esc(recipe.title)}</h1>
      ${state.flash ? `<p class="ok">${esc(state.flash)}</p>` : ""}
      ${times.length ? `<p class="times">${times.map((item) => `<span>${esc(item)}</span>`).join("")}</p>` : ""}
      ${(recipe.tags || []).length ? `<p class="meta">${esc(recipe.tags.join(", "))}</p>` : ""}
      <p class="help">${cookedLine(recipe)}</p>
      <div class="row">
        <a class="btn" href="/recipes/${recipe.id}/cook" data-link>Cook</a>
        <button class="btn-quiet" type="button" data-action="mark-cooked">We cooked this</button>
        <a class="btn btn-quiet" href="/recipes/${recipe.id}/edit" data-link>Edit</a>
        <a class="btn btn-quiet" href="/api/recipes/${recipe.id}/print" target="_blank" rel="noopener">Print</a>
      </div>
      <div class="recipe-body">
        <section>
          <h2>Ingredients</h2>
          ${recipe.ingredients.length ? `<ul>${recipe.ingredients.map((item) => `<li>${esc(item)}</li>`).join("")}</ul>` : `<p class="help">No ingredients listed.</p>`}
        </section>
        <section>
          <h2>Steps</h2>
          ${recipe.steps.length ? `<ol>${recipe.steps.map((item) => `<li>${esc(item)}</li>`).join("")}</ol>` : `<p class="help">No steps listed.</p>`}
          ${recipe.notes ? `<h2>Notes</h2><p>${esc(recipe.notes)}</p>` : ""}
          ${recipe.source_url || recipe.source_name ? `<h2>Source</h2><p>${recipe.source_url ? `<a href="${esc(recipe.source_url)}">${esc(recipe.source_name || recipe.source_url)}</a>` : esc(recipe.source_name)}</p>` : ""}
        </section>
      </div>
      <p style="margin-top:2rem">
        <button class="btn-danger" type="button" data-action="delete-recipe">${state.deleteArmed ? "Tap again to delete" : "Delete recipe"}</button>
      </p>
      ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
    `);
  }

  function renderEdit() {
    const recipe = state.recipe;
    if (!recipe) {
      app.innerHTML = shell(state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : `<p class="status">Loading recipe…</p>`);
      return;
    }
    app.innerHTML = shell(`<h1>Edit recipe</h1>${recipeForm(recipe, { form: "save-edit", cancelHref: "/recipes/" + recipe.id, submit: "Save changes" })}`);
  }

  function renderCook() {
    const recipe = state.recipe;
    if (!recipe) {
      app.innerHTML = shell(state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : `<p class="status">Loading recipe…</p>`, { cook: true });
      return;
    }
    const steps = recipe.steps || [];
    const index = Math.min(state.cookStep, Math.max(steps.length - 1, 0));
    const step = steps[index] || "This recipe has no steps yet. You can still read the ingredients.";
    const wakeAvailable = "wakeLock" in navigator;
    app.innerHTML = shell(`
      <p><a href="/recipes/${recipe.id}" data-link>Back to recipe</a></p>
      <h1>${esc(recipe.title)}</h1>
      <p class="step-count">${steps.length ? `Step ${index + 1} of ${steps.length}` : "No steps"}</p>
      <div class="cook-step"><p>${esc(step)}</p></div>
      ${timerOffer(step, recipe.title)}
      <label class="keep-on">
        <input type="checkbox" data-action="keep-screen" ${state.keepScreenOn ? "checked" : ""} ${wakeAvailable ? "" : ""}>
        Keep screen on
      </label>
      <p class="help">${esc(state.wakeNote || (wakeAvailable ? "Off until you turn it on." : "This browser cannot keep the screen on. Leave the phone unlocked if you need it to stay awake."))}</p>
      <button class="btn-quiet" type="button" data-action="toggle-ingredients">${state.showIngredients ? "Hide ingredients" : "Show ingredients"}</button>
      ${state.showIngredients ? `<div class="ingredients-panel"><h2>Ingredients</h2>${recipe.ingredients.length ? `<ul>${recipe.ingredients.map((item) => `<li>${esc(item)}</li>`).join("")}</ul>` : `<p>No ingredients listed.</p>`}</div>` : ""}
      <div class="cook-nav">
        <button class="btn-quiet" type="button" data-action="prev-step" ${index <= 0 ? "disabled" : ""}>Previous</button>
        <button type="button" data-action="next-step" ${index >= steps.length - 1 ? "disabled" : ""}>Next</button>
      </div>
      ${index >= steps.length - 1 ? `<p style="margin-top:1rem"><button type="button" data-action="mark-cooked">We cooked this</button></p>` : ""}
    `, { cook: true });
  }

  const TIMER_KEY = "rb_timers";
  let timerTick = 0;

  function loadTimers() {
    try {
      const saved = JSON.parse(localStorage.getItem(TIMER_KEY) || "[]");
      state.timers = Array.isArray(saved) ? saved : [];
    } catch {
      state.timers = [];
    }
  }

  function saveTimers() {
    localStorage.setItem(TIMER_KEY, JSON.stringify(state.timers));
  }

  function findDurations(text) {
    const found = [];
    const pattern = /(?:(\d+)\s*(?:-|–|to)\s*)?(\d+(?:\.\d+)?)\s*(hours?|hrs?|minutes?|mins?|seconds?|secs?)\b/gi;
    let match;
    while ((match = pattern.exec(text))) {
      const unit = match[3].toLowerCase();
      const scale = unit.startsWith("h") ? 3600 : unit.startsWith("s") ? 1 : 60;
      const low = match[1] ? Number(match[1]) : null;
      const high = Number(match[2]);
      const seconds = Math.round((low == null ? high : Math.max(low, high)) * scale);
      if (seconds > 0) {
        found.push({
          seconds,
          label: match[0].replace(/\s+/g, " "),
        });
      }
    }
    return found;
  }

  function formatRemain(ms) {
    const total = Math.max(0, Math.ceil(ms / 1000));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    if (hours) return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
    return `${minutes}:${String(seconds).padStart(2, "0")}`;
  }

  function timerOffer(step, recipeTitle) {
    const durations = findDurations(step);
    const buttons = durations
      .map(
        (item, index) =>
          `<button type="button" data-action="start-step-timer" data-seconds="${item.seconds}" data-label="${esc(recipeTitle + ": " + step)}">Start ${esc(item.label)} timer</button>`,
      )
      .join("");
    return `<div class="timer-offer">
      ${buttons || `<p class="help">This step does not name a time. You can still set a timer.</p>`}
      <label>Minutes
        <input name="timer-minutes" inputmode="decimal" value="${esc(state.timerDraftMinutes)}">
      </label>
      <label>What it is for
        <input name="timer-label" value="${esc(state.timerDraftLabel || recipeTitle)}">
      </label>
      <button class="btn-quiet" type="button" data-action="start-manual-timer">Start this timer</button>
    </div>`;
  }

  function timerStrip() {
    if (!state.timers.length) return "";
    return `<div class="timer-strip" role="status">${state.timers
      .map((timer) => {
        const left = timer.endsAt - Date.now();
        const done = left <= 0;
        return `<div class="timer-chip ${done ? "done" : ""}">
          <strong>${esc(done ? "Done" : formatRemain(left))}</strong>
          <span>${esc(timer.label)}</span>
          <button class="btn-quiet" type="button" data-action="clear-timer" data-id="${esc(timer.id)}">${done ? "Clear" : "Stop"}</button>
        </div>`;
      })
      .join("")}</div>`;
  }

  function startTimer(seconds, label) {
    const timer = {
      id: String(Date.now()) + Math.random().toString(16).slice(2),
      label: label || "Kitchen timer",
      endsAt: Date.now() + seconds * 1000,
      rang: false,
    };
    state.timers.push(timer);
    saveTimers();
    if ("Notification" in window && Notification.permission === "default") {
      Notification.requestPermission().catch(() => {});
    }
    scheduleTimerTick();
  }

  function ringTimer(timer) {
    timer.rang = true;
    saveTimers();
    try {
      const audio = new AudioContext();
      const osc = audio.createOscillator();
      const gain = audio.createGain();
      osc.frequency.value = 880;
      gain.gain.value = 0.05;
      osc.connect(gain);
      gain.connect(audio.destination);
      osc.start();
      osc.stop(audio.currentTime + 0.4);
    } catch {
      /* sound is optional */
    }
    if ("Notification" in window && Notification.permission === "granted") {
      new Notification("Timer done", { body: timer.label });
    }
  }

  function scheduleTimerTick() {
    if (timerTick) return;
    timerTick = window.setInterval(() => {
      let changed = false;
      for (const timer of state.timers) {
        if (!timer.rang && timer.endsAt <= Date.now()) {
          ringTimer(timer);
          changed = true;
        }
      }
      const strip = document.querySelector(".timer-strip");
      if (state.timers.length && !strip) changed = true;
      if (changed || state.timers.some((timer) => timer.endsAt > Date.now())) {
        const host = document.querySelector(".timer-strip");
        if (host) host.outerHTML = timerStrip();
        else if (state.timers.length) routeSoftTimers();
      }
      if (!state.timers.length) {
        clearInterval(timerTick);
        timerTick = 0;
      }
    }, 500);
  }

  function routeSoftTimers() {
    const main = document.getElementById("main");
    if (main && state.timers.length) main.insertAdjacentHTML("afterbegin", timerStrip());
  }

  function cookedLine(recipe) {
    if (!recipe.last_cooked) return "Not cooked yet.";
    if (recipe.days_since_cooked === 0) return "Cooked today.";
    if (recipe.days_since_cooked === 1) return "Last cooked yesterday.";
    return `Last cooked ${recipe.days_since_cooked} days ago.`;
  }

  function renderPlan() {
    const plan = state.plan;
    if (!plan) {
      app.innerHTML = shell(state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : `<p class="status">Loading this week…</p>`);
      return;
    }
    const options = (state.recipes || [])
      .map((recipe) => `<option value="${recipe.id}">${esc(recipe.title)}</option>`)
      .join("");
    const days = plan.days
      .map((day) => {
        const recipe = day.recipe;
        return `<article class="plan-day">
          <h2>${esc(day.name)}</h2>
          <p class="help">${esc(day.date)}</p>
          ${recipe ? `<p class="plan-title"><a href="/recipes/${recipe.id}" data-link>${esc(recipe.title)}</a></p>
            <p class="help">${esc(cookedLine(recipe))}</p>` : `<p class="help">Nothing planned.</p>`}
          <div class="row">
            <button class="btn-quiet" type="button" data-action="move-meal" data-from="${day.day}" data-to="${day.day - 1}" ${day.day === 0 || !recipe ? "disabled" : ""}>Earlier</button>
            <button class="btn-quiet" type="button" data-action="move-meal" data-from="${day.day}" data-to="${day.day + 1}" ${day.day === 6 || !recipe ? "disabled" : ""}>Later</button>
            ${recipe ? `<button class="btn-quiet" type="button" data-action="clear-meal" data-day="${day.day}">Clear</button>` : ""}
          </div>
          <label>Put a recipe here
            <select data-action="pick-meal" data-day="${day.day}">
              <option value="">Choose a recipe</option>
              ${options}
            </select>
          </label>
        </article>`;
      })
      .join("");
    const suggestions = (plan.suggestions || [])
      .map(
        (item) => `<li>
          <strong>${esc(item.title)}</strong>
          <p class="help">${esc(item.reason)}</p>
          <button type="button" data-action="add-suggestion" data-id="${item.id}">Add to this week</button>
        </li>`,
      )
      .join("");
    app.innerHTML = shell(`
      <h1>This week</h1>
      <p class="help">${esc(plan.week_start)} to ${esc(plan.week_end)}. Move a meal, or let the book fill the empty days.</p>
      ${state.flash ? `<p class="ok">${esc(state.flash)}</p>` : ""}
      ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
      <div class="row">
        <button class="btn-quiet" type="button" data-action="week-shift" data-days="-7">Previous week</button>
        <button class="btn-quiet" type="button" data-action="week-shift" data-days="7">Next week</button>
        <button type="button" data-action="auto-plan">Fill empty days</button>
      </div>
      <div class="plan-grid">${days}</div>
      <h2>Haven't cooked lately</h2>
      ${suggestions ? `<ul class="suggest-list">${suggestions}</ul>` : `<p class="help">Nothing is waiting. Cook a few meals and the book will remember.</p>`}
    `);
  }

  function providerFields(settings) {
    const reader = (settings && settings.reader) || {};
    const provider = reader.provider || "gemini";
    const keyHint = (set) => (set ? "Saved. Leave blank to keep it." : "Paste the key");
    return `<div class="choice" role="radiogroup" aria-label="Recipe reader">
        <label><input type="radio" name="ai_provider" value="gemini" ${provider === "gemini" ? "checked" : ""}> Google Gemini (preferred reader)</label>
        <label><input type="radio" name="ai_provider" value="local" ${provider === "local" ? "checked" : ""}> Local model</label>
        <label><input type="radio" name="ai_provider" value="openai" ${provider === "openai" ? "checked" : ""}> OpenAI</label>
        <label><input type="radio" name="ai_provider" value="anthropic" ${provider === "anthropic" ? "checked" : ""}> Anthropic</label>
        <label><input type="radio" name="ai_provider" value="custom" ${provider === "custom" ? "checked" : ""}> Custom address</label>
        <label><input type="radio" name="ai_provider" value="none" ${provider === "none" ? "checked" : ""}> None</label>
      </div>
      <p class="help">${reader.ready ? "The reader is ready." : "The reader is not ready yet. Imports can still be typed in on the review screen."}</p>
      ${field("gemini_model", "Gemini model", reader.gemini_model || "gemini-3.8-flash")}
      <label>Gemini key<input name="gemini_key" type="password" autocomplete="off" placeholder="${esc(keyHint(reader.gemini_key_set))}"></label>
      ${field("openai_model", "OpenAI model", reader.openai_model || "")}
      <label>OpenAI key<input name="openai_key" type="password" autocomplete="off" placeholder="${esc(keyHint(reader.openai_key_set))}"></label>
      ${field("anthropic_model", "Anthropic model", reader.anthropic_model || "")}
      <label>Anthropic key<input name="anthropic_key" type="password" autocomplete="off" placeholder="${esc(keyHint(reader.anthropic_key_set))}"></label>
      ${field("local_url", "Local model address", reader.local_url || "")}
      ${field("local_model", "Local model name", reader.local_model || "")}
      ${field("custom_url", "Custom address", reader.custom_url || "")}
      ${field("custom_model", "Custom model name", reader.custom_model || "")}
      <label>Custom key<input name="custom_key" type="password" autocomplete="off" placeholder="${esc(keyHint(reader.custom_key_set))}"></label>
      ${field("public_url", "Public server address", settings.public_url || "", "inputmode='url'")}
      <label>Instagram cookies, optional
        <textarea name="instagram_cookies" placeholder="${settings.instagram_cookies_set ? "Saved. Leave blank to keep them." : "Optional"}"></textarea>
      </label>`;
  }

  function renderAdmin() {
    if (state.user && state.user.role !== "admin") {
      app.innerHTML = shell(`<h1>Admin</h1><p class="error">Only the family admin can open this screen.</p>`);
      return;
    }
    const settings = state.admin.settings;
    const failed = (state.admin.imports || []).filter((item) => item.status === "failed");
    const invite = state.admin.invite;
    app.innerHTML = shell(`<h1>Admin</h1>
      ${state.flash ? `<p class="ok">${esc(state.flash)}</p>` : ""}
      ${state.error ? `<p class="error" role="alert">${esc(state.error)}</p>` : ""}
      <section class="admin-block">
        <h2>People</h2>
        ${state.admin.users.length ? `<ul>${state.admin.users.map((user) => `<li>${esc(user.display_name)} (${esc(user.username)}, ${esc(user.role)})</li>`).join("")}</ul>` : `<p class="status">Loading people…</p>`}
        <form class="stack" data-form="add-user">
          ${field("display_name", "Name", "", "required")}
          ${field("username", "Username", "", "required")}
          ${field("password", "Password", "", "required type='password' minlength='8'")}
          <label>Role
            <select name="role">
              <option value="member">Member</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <button type="submit">Add person</button>
        </form>
      </section>
      <section class="admin-block">
        <h2>Invites</h2>
        <p class="help">Create a link a family member can open to join. The link and server address are shown in large type.</p>
        <button type="button" data-action="create-invite">Create invite</button>
        ${invite ? `<div class="invite-box" style="margin-top:1rem">
          <p>Invite link</p>
          <p class="invite-link">${esc(invite.link)}</p>
          <p>Server address</p>
          <p class="server-address">${esc(invite.server)}</p>
          <button class="btn-quiet" type="button" data-action="copy-invite">Copy invite link</button>
        </div>` : ""}
      </section>
      <section class="admin-block">
        <h2>Recipe reader</h2>
        ${settings ? `<form class="stack" data-form="settings">${providerFields(settings)}<button type="submit">Save reader settings</button></form>` : `<p class="status">Loading settings…</p>`}
      </section>
      <section class="admin-block">
        <h2>Backup</h2>
        <div class="row">
          <button type="button" data-action="backup">Download backup</button>
          <button class="btn-quiet" type="button" data-action="export">Export recipes</button>
        </div>
      </section>
      <section class="admin-block">
        <h2>Import failures</h2>
        ${failed.length ? `<ul>${failed.map((item) => `<li><a href="/imports/${esc(item.id)}" data-link>${esc(item.display_name || "Import")} · ${esc(item.kind)}</a>: ${esc(item.error || "Failed")}</li>`).join("")}</ul>` : `<p class="help">No failed imports right now.</p>`}
      </section>`);
  }

  function renderBootError() {
    app.innerHTML = shell(`<h1>Saveadish</h1><p class="error" role="alert">${esc(state.bootError)}</p><button type="button" data-action="reboot">Try again</button>`);
  }

  async function loadList() {
    const active = document.activeElement;
    const keepSearch = Boolean(active && active.name === "q");
    const caret = keepSearch ? active.selectionStart : 0;
    state.loading = true;
    state.error = "";
    renderList();
    restoreSearchFocus(keepSearch, caret);
    try {
      const params = new URLSearchParams();
      if (state.query) params.set("q", state.query);
      if (state.tag) params.set("tag", state.tag);
      const data = await api("/api/recipes?" + params.toString());
      state.recipes = data.recipes || [];
      state.tags = data.tags || [];
    } catch (error) {
      if (error.status === 401) {
        state.user = null;
        go("/signin", true);
        return;
      }
      state.error = error.message;
    } finally {
      state.loading = false;
    }
    if (parseRoute().name === "list") {
      renderList();
      restoreSearchFocus(keepSearch, caret);
    }
  }

  function restoreSearchFocus(keepSearch, caret) {
    if (!keepSearch) return;
    const input = app.querySelector('input[name="q"]');
    if (!input) return;
    input.focus();
    input.setSelectionRange(caret, caret);
  }

  async function loadRecipe(id) {
    state.loading = true;
    state.recipe = null;
    state.error = "";
    const routeName = parseRoute().name;
    if (routeName === "cook") renderCook();
    else if (routeName === "edit") renderEdit();
    else renderRecipe();
    try {
      const data = await api("/api/recipes/" + id);
      state.recipe = data.recipe;
    } catch (error) {
      state.error = error.message;
    } finally {
      state.loading = false;
    }
    const now = parseRoute();
    if (now.name === "cook") renderCook();
    else if (now.name === "edit") renderEdit();
    else if (now.name === "recipe") renderRecipe();
  }

  async function pollImport(id, tokenAtStart) {
    stopPoll();
    try {
      const data = await api("/api/imports/" + id);
      if (tokenAtStart !== renderToken) return;
      state.importJob = data.import;
      renderImport();
      const status = data.import.status;
      if (status === "queued" || status === "running") {
        pollTimer = setTimeout(() => pollImport(id, tokenAtStart), 700);
      }
    } catch (error) {
      if (tokenAtStart !== renderToken) return;
      state.error = error.message;
      app.innerHTML = shell(`<h1>The import failed</h1><p class="error" role="alert">${esc(error.message)}</p><a class="btn" href="/add" data-link>Use a photo or pasted text</a>`);
    }
  }

  async function startImport(payload) {
    state.error = "";
    state.importBusy = true;
    try {
      const data = await api("/api/imports", payload);
      const job = data.import;
      go("/imports/" + job.id);
    } catch (error) {
      state.error = error.message;
      if (parseRoute().name === "add" || parseRoute().name === "import") {
        if (parseRoute().name === "add") renderAdd();
        else renderImport();
      }
    } finally {
      state.importBusy = false;
    }
  }

  async function loadAdmin() {
    state.error = "";
    renderAdmin();
    try {
      const [users, settings, imports] = await Promise.all([
        api("/api/users"),
        api("/api/settings"),
        api("/api/imports"),
      ]);
      state.admin.users = users.users || [];
      state.admin.settings = settings;
      state.admin.imports = imports.imports || [];
    } catch (error) {
      state.error = error.message;
    }
    if (parseRoute().name === "admin") renderAdmin();
  }

  async function loadPlan() {
    state.error = "";
    renderPlan();
    try {
      const query = state.planWeek ? "?week=" + encodeURIComponent(state.planWeek) : "";
      const data = await api("/api/plan" + query);
      state.plan = data.plan;
      state.planWeek = data.plan.week_start;
      if (!state.recipes.length) {
        const recipes = await api("/api/recipes");
        state.recipes = recipes.recipes || [];
      }
    } catch (error) {
      state.error = error.message || "This week could not be loaded.";
    }
    if (parseRoute().name === "plan") renderPlan();
  }

  function shiftWeek(days) {
    const start = new Date((state.planWeek || state.plan.week_start) + "T12:00:00");
    start.setDate(start.getDate() + days);
    const month = String(start.getMonth() + 1).padStart(2, "0");
    const day = String(start.getDate()).padStart(2, "0");
    state.planWeek = `${start.getFullYear()}-${month}-${day}`;
    loadPlan();
  }

  async function loadInvite(inviteToken) {
    state.invite = { token: inviteToken };
    state.error = "";
    renderInvite();
    try {
      const data = await api("/api/invites/" + inviteToken);
      state.invite = { token: inviteToken, server: data.server || location.origin };
    } catch (error) {
      state.invite = { token: inviteToken, bad: error.message || "That invite is no longer good." };
    }
    if (parseRoute().name === "invite") renderInvite();
  }

  async function afterAuth(data) {
    if (data.token) setToken(data.token);
    state.user = data.user;
    state.setupNeeded = false;
    state.error = "";
    go("/", true);
  }

  loadTimers();
  if (state.timers.length) scheduleTimerTick();

  async function boot() {
    state.bootError = "";
    try {
      const setup = await api("/api/setup");
      state.setupNeeded = Boolean(setup.needed);
      try {
        const me = await api("/api/me");
        state.user = me.user;
      } catch (error) {
        if (error.status !== 401) throw error;
        state.user = null;
      }
    } catch (error) {
      state.bootError = error.message || "The recipe box could not be reached.";
      renderBootError();
      return;
    }
    route();
  }

  async function route() {
    stopPoll();
    renderToken += 1;
    const current = parseRoute();
    state.flash = current.name === "list" ? state.flash : "";
    state.deleteArmed = false;
    await syncWakeLock(current.name);

    if (current.name === "invite") {
      loadInvite(current.token);
      return;
    }
    if (state.bootError) {
      renderBootError();
      return;
    }
    if (state.setupNeeded && !state.user) {
      if (current.name !== "setup") {
        go("/setup", true);
        return;
      }
      renderSetup();
      focusMain();
      return;
    }
    if (!state.user) {
      if (current.name !== "signin") {
        go("/signin", true);
        return;
      }
      renderSignin();
      focusMain();
      return;
    }
    if (current.name === "signin" || current.name === "setup") {
      go("/", true);
      return;
    }
    if (current.name === "list") {
      loadList();
      focusMain();
      return;
    }
    if (current.name === "add") {
      renderAdd();
      focusMain();
      return;
    }
    if (current.name === "plan") {
      loadPlan();
      focusMain();
      return;
    }
    if (current.name === "import") {
      state.importJob = null;
      renderImport();
      pollImport(current.id, renderToken);
      focusMain();
      return;
    }
    if (current.name === "recipe" || current.name === "edit" || current.name === "cook") {
      if (current.name === "cook") {
        state.cookStep = 0;
        state.showIngredients = false;
      }
      loadRecipe(current.id);
      focusMain();
      return;
    }
    if (current.name === "admin") {
      loadAdmin();
      focusMain();
      return;
    }
    go("/", true);
  }

  function focusMain() {
    const main = document.getElementById("main");
    if (main) main.focus({ preventScroll: true });
  }

  async function download(path, filename) {
    const headers = new Headers();
    if (token()) headers.set("Authorization", "Bearer " + token());
    const response = await fetch(path, { credentials: "include", headers });
    if (!response.ok) {
      let detail = "The download failed.";
      try {
        const data = await response.json();
        detail = data.detail || detail;
      } catch {
        /* keep default */
      }
      throw new Error(detail);
    }
    const blob = await response.blob();
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
  }

  app.addEventListener("click", async (event) => {
    const link = event.target.closest("a[data-link]");
    if (link) {
      event.preventDefault();
      go(link.getAttribute("href"));
      return;
    }
    const actionEl = event.target.closest("[data-action]");
    if (!actionEl) return;
    const action = actionEl.getAttribute("data-action");
    if (action === "logout") {
      try {
        await api("/api/logout", { method: "POST" });
      } catch {
        /* cookie may already be gone */
      }
      setToken("");
      state.user = null;
      go("/signin", true);
    }
    if (action === "reboot") boot();
    if (action === "reload-list") loadList();
    if (action === "clear-filters") {
      state.query = "";
      state.tag = "";
      loadList();
    }
    if (action === "tag") {
      const tag = actionEl.getAttribute("data-tag") || "";
      state.tag = state.tag === tag ? "" : tag;
      loadList();
    }
    if (action === "start-step-timer") {
      startTimer(Number(actionEl.getAttribute("data-seconds")), actionEl.getAttribute("data-label") || "Kitchen timer");
      renderCook();
    }
    if (action === "start-manual-timer") {
      const minutes = Number(document.querySelector("input[name=timer-minutes]")?.value || 0);
      const label = document.querySelector("input[name=timer-label]")?.value || state.recipe?.title || "Kitchen timer";
      state.timerDraftMinutes = String(minutes || 10);
      state.timerDraftLabel = label;
      if (minutes > 0) startTimer(Math.round(minutes * 60), label);
      renderCook();
    }
    if (action === "clear-timer") {
      const id = actionEl.getAttribute("data-id");
      state.timers = state.timers.filter((timer) => timer.id !== id);
      saveTimers();
      if (parseRoute().name === "cook") renderCook();
      else route();
    }
    if (action === "toggle-ingredients") {
      state.showIngredients = !state.showIngredients;
      renderCook();
    }
    if (action === "prev-step") {
      state.cookStep = Math.max(0, state.cookStep - 1);
      renderCook();
    }
    if (action === "next-step") {
      const max = ((state.recipe && state.recipe.steps) || []).length - 1;
      state.cookStep = Math.min(max, state.cookStep + 1);
      renderCook();
    }
    if (action === "delete-recipe") {
      if (!state.deleteArmed) {
        state.deleteArmed = true;
        renderRecipe();
        return;
      }
      try {
        await api("/api/recipes/" + state.recipe.id, { method: "DELETE" });
        state.flash = "Recipe deleted.";
        go("/");
      } catch (error) {
        state.error = error.message;
        state.deleteArmed = false;
        renderRecipe();
      }
    }
    if (action === "mark-cooked" && state.recipe) {
      try {
        const data = await api("/api/recipes/" + state.recipe.id + "/cooked", { method: "POST", json: {} });
        state.recipe = data.recipe;
        state.flash = "Marked as cooked today.";
        if (parseRoute().name === "cook") renderCook();
        else renderRecipe();
      } catch (error) {
        state.error = error.message;
        if (parseRoute().name === "cook") renderCook();
        else renderRecipe();
      }
    }
    if (action === "week-shift") {
      shiftWeek(Number(actionEl.getAttribute("data-days") || 0));
    }
    if (action === "auto-plan") {
      try {
        const data = await api("/api/plan/auto", { method: "POST", json: { week_start: state.planWeek } });
        state.plan = data.plan;
        state.flash = data.plan.filled_days && data.plan.filled_days.length
          ? "Empty days are filled. Move anything that does not fit."
          : "Every day already has a meal, or there are no recipes left to add.";
        renderPlan();
      } catch (error) {
        state.error = error.message;
        renderPlan();
      }
    }
    if (action === "move-meal") {
      try {
        const data = await api("/api/plan/move", {
          method: "POST",
          json: {
            week_start: state.planWeek,
            from_day: Number(actionEl.getAttribute("data-from")),
            to_day: Number(actionEl.getAttribute("data-to")),
          },
        });
        state.plan = data.plan;
        renderPlan();
      } catch (error) {
        state.error = error.message;
        renderPlan();
      }
    }
    if (action === "clear-meal") {
      try {
        const data = await api("/api/plan/slot", {
          method: "PUT",
          json: { week_start: state.planWeek, day: Number(actionEl.getAttribute("data-day")), recipe_id: null },
        });
        state.plan = data.plan;
        renderPlan();
      } catch (error) {
        state.error = error.message;
        renderPlan();
      }
    }
    if (action === "add-suggestion") {
      const empty = (state.plan.days || []).find((day) => !day.recipe);
      if (!empty) {
        state.error = "Every day already has a meal. Clear or move one first.";
        renderPlan();
        return;
      }
      try {
        const data = await api("/api/plan/slot", {
          method: "PUT",
          json: { week_start: state.planWeek, day: empty.day, recipe_id: Number(actionEl.getAttribute("data-id")) },
        });
        state.plan = data.plan;
        state.flash = "Added to the first empty day. Move it if you want another night.";
        renderPlan();
      } catch (error) {
        state.error = error.message;
        renderPlan();
      }
    }
    if (action === "create-invite") {
      try {
        state.admin.invite = await api("/api/invites", { method: "POST" });
        state.flash = "Invite created.";
        renderAdmin();
      } catch (error) {
        state.error = error.message;
        renderAdmin();
      }
    }
    if (action === "copy-invite") {
      try {
        await navigator.clipboard.writeText(state.admin.invite.link);
        state.flash = "Invite link copied.";
      } catch {
        state.flash = "Copy the invite link from the screen.";
      }
      renderAdmin();
    }
    if (action === "backup") {
      try {
        await download("/api/backup.zip", "saveadish-backup.zip");
      } catch (error) {
        state.error = error.message;
        renderAdmin();
      }
    }
    if (action === "export") {
      try {
        await download("/api/export.json", "saveadish.json");
      } catch (error) {
        state.error = error.message;
        renderAdmin();
      }
    }
  });

  app.addEventListener("change", async (event) => {
    const target = event.target;
    if (target.matches("[data-action='import-photo']") && target.files && target.files[0]) {
      const body = new FormData();
      body.append("photo", target.files[0]);
      await startImport({ method: "POST", body });
    }
    if (target.matches("[data-action='pick-meal']") && target.value) {
      try {
        const data = await api("/api/plan/slot", {
          method: "PUT",
          json: {
            week_start: state.planWeek,
            day: Number(target.getAttribute("data-day")),
            recipe_id: Number(target.value),
          },
        });
        state.plan = data.plan;
        renderPlan();
      } catch (error) {
        state.error = error.message;
        renderPlan();
      }
    }
    if (target.matches("[data-action='keep-screen']")) {
      state.keepScreenOn = target.checked;
      if (state.keepScreenOn) await requestWakeLock();
      else {
        await releaseWakeLock();
        state.wakeNote = "Off until you turn it on.";
      }
      renderCook();
    }
  });

  app.addEventListener("input", (event) => {
    if (event.target.name === "q" && parseRoute().name === "list") {
      state.query = event.target.value;
      clearTimeout(searchTimer);
      searchTimer = setTimeout(() => loadList(), 250);
    }
  });

  app.addEventListener("submit", async (event) => {
    const form = event.target.closest("form");
    if (!form) return;
    event.preventDefault();
    const kind = form.getAttribute("data-form");
    state.error = "";
    try {
      if (kind === "setup") {
        const data = await api("/api/setup", {
          method: "POST",
          json: {
            username: form.username.value,
            display_name: form.display_name.value,
            password: form.password.value,
          },
        });
        await afterAuth(data);
      }
      if (kind === "login") {
        const data = await api("/api/login", {
          method: "POST",
          json: { username: form.username.value, password: form.password.value },
        });
        await afterAuth(data);
      }
      if (kind === "join") {
        const inviteToken = parseRoute().token;
        const data = await api("/api/invites/" + inviteToken, {
          method: "POST",
          json: {
            username: form.username.value,
            display_name: form.display_name.value,
            password: form.password.value,
          },
        });
        await afterAuth(data);
      }
      if (kind === "search") {
        state.query = form.q.value;
        loadList();
      }
      if (kind === "import-url") {
        await startImport({ method: "POST", json: { url: form.url.value } });
      }
      if (kind === "import-text") {
        await startImport({ method: "POST", json: { text: form.text.value } });
      }
      if (kind === "save-import") {
        const payload = recipePayload(form);
        payload.import_id = form.import_id.value;
        const data = await api("/api/recipes", { method: "POST", json: payload });
        state.flash = "Recipe saved.";
        go("/recipes/" + data.recipe.id);
      }
      if (kind === "save-edit") {
        const payload = recipePayload(form);
        const data = await api("/api/recipes/" + state.recipe.id, { method: "PUT", json: payload });
        state.recipe = data.recipe;
        go("/recipes/" + data.recipe.id);
      }
      if (kind === "add-user") {
        await api("/api/users", {
          method: "POST",
          json: {
            username: form.username.value,
            display_name: form.display_name.value,
            password: form.password.value,
            role: form.role.value,
          },
        });
        state.flash = "Person added.";
        loadAdmin();
      }
      if (kind === "settings") {
        const body = {
          ai_provider: form.ai_provider.value,
          gemini_model: form.gemini_model.value,
          openai_model: form.openai_model.value,
          anthropic_model: form.anthropic_model.value,
          local_url: form.local_url.value,
          local_model: form.local_model.value,
          custom_url: form.custom_url.value,
          custom_model: form.custom_model.value,
          public_url: form.public_url.value,
        };
        if (form.gemini_key.value) body.gemini_key = form.gemini_key.value;
        if (form.openai_key.value) body.openai_key = form.openai_key.value;
        if (form.anthropic_key.value) body.anthropic_key = form.anthropic_key.value;
        if (form.custom_key.value) body.custom_key = form.custom_key.value;
        if (form.instagram_cookies.value) body.instagram_cookies = form.instagram_cookies.value;
        state.admin.settings = await api("/api/settings", { method: "PUT", json: body });
        state.flash = "Reader settings saved.";
        renderAdmin();
      }
    } catch (error) {
      state.error = error.message;
      const name = parseRoute().name;
      if (name === "setup") renderSetup();
      else if (name === "signin") renderSignin();
      else if (name === "invite") renderInvite();
      else if (name === "import") renderImport();
      else if (name === "edit") renderEdit();
      else if (name === "admin") renderAdmin();
      else if (name === "add") renderAdd();
    }
  });

  window.addEventListener("popstate", () => route());
  boot();
})();
