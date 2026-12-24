use crate::api::{self, ApiError};
use crate::app::{after_auth, start_timer, Route};
use crate::form::RecipeForm;
use crate::state::AppState;
use dioxus::prelude::*;
use saveadish_ui::models::{
    cooked_line, scale_recipe, step_timer_minutes, AuthResponse, ImportWrap, InviteCreated,
    InviteInfo, MealPlan, PlanWrap, Recipe, RecipeDraft, RecipeList, RecipeWrap, Settings, UserList,
    Category, CategoryList, GroceryItem, GroceryList, ImportList,
};

pub fn in_saveadish_app() -> bool {
    js_sys::eval("navigator.userAgent")
        .ok()
        .and_then(|value| value.as_string())
        .map(|agent| agent.contains("SaveadishApp"))
        .unwrap_or(false)
}

fn current_server() -> String {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_default()
}

fn handle_unauth(error: &ApiError, mut state: AppState) -> bool {
    if error.status == 401 {
        state.user.set(None);
        navigator().replace(Route::SignIn {});
        true
    } else {
        false
    }
}

#[component]
pub fn SignIn() -> Element {
    let state = use_context::<AppState>();
    let mut username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(String::new);
    rsx! {
        section { class: "auth",
            h1 { "Sign in" }
            if in_saveadish_app() {
                p { class: "help", "Server address" }
                p { class: "server-address", "{current_server()}" }
                p { class: "server-change",
                    a { href: "saveadish://change-server", "Change server" }
                }
            }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        error.set(String::new());
                        match api::send_json::<AuthResponse, _>(
                            "POST",
                            "/api/login",
                            &serde_json::json!({
                                "username": username(),
                                "password": password(),
                            }),
                        )
                        .await
                        {
                            Ok(data) => after_auth(state, data).await,
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                label { "Username"
                    input {
                        value: "{username}",
                        required: true,
                        autocomplete: "username",
                        oninput: move |evt| username.set(evt.value()),
                    }
                }
                label { "Password"
                    input {
                        r#type: "password",
                        value: "{password}",
                        required: true,
                        autocomplete: "current-password",
                        oninput: move |evt| password.set(evt.value()),
                    }
                }
                if !error.read().is_empty() {
                    p { class: "error", role: "alert", "{error}" }
                }
                button { r#type: "submit", "Sign in" }
            }
        }
    }
}

#[component]
pub fn Setup() -> Element {
    let state = use_context::<AppState>();
    let mut display_name = use_signal(String::new);
    let mut username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(String::new);
    rsx! {
        section { class: "auth",
            h1 { "Set up Saveadish" }
            p { class: "help", "Create the first admin account for this recipe box." }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        error.set(String::new());
                        match api::send_json::<AuthResponse, _>(
                            "POST",
                            "/api/setup",
                            &serde_json::json!({
                                "username": username(),
                                "display_name": display_name(),
                                "password": password(),
                            }),
                        )
                        .await
                        {
                            Ok(data) => after_auth(state, data).await,
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                label { "Your name"
                    input {
                        value: "{display_name}",
                        required: true,
                        autocomplete: "name",
                        oninput: move |evt| display_name.set(evt.value()),
                    }
                }
                label { "Username"
                    input {
                        value: "{username}",
                        required: true,
                        autocomplete: "username",
                        oninput: move |evt| username.set(evt.value()),
                    }
                }
                label { "Password"
                    input {
                        r#type: "password",
                        value: "{password}",
                        required: true,
                        minlength: "8",
                        autocomplete: "new-password",
                        oninput: move |evt| password.set(evt.value()),
                    }
                }
                p { class: "help", "Use at least 8 characters." }
                if !error.read().is_empty() {
                    p { class: "error", role: "alert", "{error}" }
                }
                button { r#type: "submit", "Create admin account" }
            }
        }
    }
}

#[component]
pub fn Invite(token: String) -> Element {
    let state = use_context::<AppState>();
    let mut password = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut server = use_signal(String::new);
    let mut display_name = use_signal(String::new);
    let mut kind = use_signal(String::new);
    let mut bad = use_signal(String::new);
    let token_for_load = token.clone();
    use_future(move || {
        let token = token_for_load.clone();
        async move {
            match api::get::<InviteInfo>(&format!("/api/invites/{token}")).await {
                Ok(info) => {
                    let origin = web_sys::window()
                        .and_then(|window| window.location().origin().ok())
                        .unwrap_or_default();
                    server.set(if info.server.is_empty() { origin } else { info.server });
                    display_name.set(info.display_name);
                    kind.set(info.kind);
                }
                Err(err) => bad.set(if err.message.is_empty() {
                    "That invite is no longer good.".into()
                } else {
                    err.message
                }),
            }
        }
    });
    let joining = kind() != "signin";
    rsx! {
        section { class: "auth",
            h1 { if joining { "Join the recipe box" } else { "Open the recipe box" } }
            if !display_name.read().is_empty() {
                p { class: "help", "This invite is for {display_name}." }
            }
            if !server.read().is_empty() {
                p { class: "help", "Server address" }
                p { class: "server-address", "{server}" }
            }
            if !bad.read().is_empty() {
                p { class: "error", role: "alert", "{bad}" }
            } else {
                p { class: "help", "This link works once. Enter a password and you are in." }
                if in_saveadish_app() {
                    p { class: "server-change",
                        a { href: "saveadish://change-server", "Change server" }
                    }
                } else {
                    a {
                        class: "btn",
                        href: invite_app_link(&token, &server()),
                        "Open in the Saveadish app"
                    }
                }
                form {
                    class: "stack",
                    onsubmit: {
                        let token = token.clone();
                        move |evt| {
                            evt.prevent_default();
                            let token = token.clone();
                            spawn(async move {
                                error.set(String::new());
                                match api::send_json::<AuthResponse, _>(
                                    "POST",
                                    &format!("/api/invites/{token}"),
                                    &serde_json::json!({
                                        "password": password(),
                                    }),
                                )
                                .await
                                {
                                    Ok(data) => after_auth(state, data).await,
                                    Err(err) => error.set(err.message),
                                }
                            });
                        }
                    },
                    label { if joining { "Choose a password" } else { "Password" }
                        input {
                            r#type: "password",
                            value: "{password}",
                            required: true,
                            minlength: "8",
                            autocomplete: if joining { "new-password" } else { "current-password" },
                            oninput: move |evt| password.set(evt.value()),
                        }
                    }
                    if joining {
                        p { class: "help", "Use at least 8 characters." }
                    }
                    if !error.read().is_empty() {
                        p { class: "error", role: "alert", "{error}" }
                    }
                    button { r#type: "submit", if joining { "Join" } else { "Sign in" } }
                }
            }
        }
    }
}

fn invite_app_link(token: &str, server: &str) -> String {
    format!(
        "saveadish://invite/{token}?server={}",
        urlencoding_lite(server)
    )
}

#[component]
pub fn Home() -> Element {
    let state = use_context::<AppState>();
    let mut query = use_signal(String::new);
    let mut tag = use_signal(String::new);
    let mut category = use_signal(String::new);
    let mut recipes = use_signal(Vec::<Recipe>::new);
    let mut tags = use_signal(Vec::<String>::new);
    let mut categories = use_signal(Vec::<Category>::new);
    let mut error = use_signal(String::new);
    let mut loading = use_signal(|| true);

    let load = move || {
        spawn(async move {
            loading.set(true);
            error.set(String::new());
            let mut path = "/api/recipes".to_string();
            let q = query();
            let selected = tag();
            let selected_category = category();
            let mut params = Vec::new();
            if !q.is_empty() {
                params.push(format!("q={}", urlencoding_lite(&q)));
            }
            if !selected.is_empty() {
                params.push(format!("tag={}", urlencoding_lite(&selected)));
            }
            if !selected_category.is_empty() {
                params.push(format!("category={}", urlencoding_lite(&selected_category)));
            }
            if !params.is_empty() {
                path.push('?');
                path.push_str(&params.join("&"));
            }
            match api::get::<RecipeList>(&path).await {
                Ok(data) => {
                    recipes.set(data.recipes);
                    tags.set(data.tags);
                    categories.set(data.categories);
                }
                Err(err) => {
                    if !handle_unauth(&err, state) {
                        error.set(err.message);
                    }
                }
            }
            loading.set(false);
        });
    };

    use_future(move || async move {
        load();
    });

    let flash = state.flash.read().clone();
    rsx! {
        h1 { "Recipes" }
        if !flash.is_empty() {
            p { class: "ok", "{flash}" }
        }
        form { class: "search",
            onsubmit: move |evt| {
                evt.prevent_default();
                load();
            },
            label { "Search"
                input {
                    value: "{query}",
                    placeholder: "Title, ingredient, or note",
                    autocomplete: "off",
                    oninput: move |evt| {
                        query.set(evt.value());
                        spawn(async move {
                            gloo_timers::future::TimeoutFuture::new(250).await;
                            load();
                        });
                    },
                }
            }
            if !categories.read().is_empty() {
                div { class: "tags", role: "group", aria_label: "Categories",
                    for item in categories() {
                        {
                            let pressed = category() == item.name;
                            let value = item.name.clone();
                            rsx! {
                                button {
                                    class: "tag",
                                    r#type: "button",
                                    aria_pressed: if pressed { "true" } else { "false" },
                                    onclick: move |_| {
                                        if category() == value {
                                            category.set(String::new());
                                        } else {
                                            category.set(value.clone());
                                        }
                                        load();
                                    },
                                    "{item.name}"
                                }
                            }
                        }
                    }
                }
            }
            if !tags.read().is_empty() {
                div { class: "tags", role: "group", aria_label: "Tags",
                    for item in tags() {
                        {
                            let pressed = tag() == item;
                            let value = item.clone();
                            rsx! {
                                button {
                                    class: "tag",
                                    r#type: "button",
                                    aria_pressed: if pressed { "true" } else { "false" },
                                    onclick: move |_| {
                                        if tag() == value {
                                            tag.set(String::new());
                                        } else {
                                            tag.set(value.clone());
                                        }
                                        load();
                                    },
                                    "{item}"
                                }
                            }
                        }
                    }
                }
            }
        }
        if loading() && recipes.read().is_empty() {
            div { class: "skeleton", aria_hidden: "true", span {} span {} span {} }
            p { class: "status", "Loading recipes…" }
        } else if !error.read().is_empty() {
            p { class: "error", role: "alert", "{error}" }
            button { r#type: "button", onclick: move |_| load(), "Try again" }
        } else if recipes.read().is_empty() && (!query.read().is_empty() || !tag.read().is_empty() || !category.read().is_empty()) {
            div { class: "empty",
                h2 { "No recipes match" }
                p { "Clear the search or category to see the whole book." }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    onclick: move |_| {
                        query.set(String::new());
                        tag.set(String::new());
                        category.set(String::new());
                        load();
                    },
                    "Clear search"
                }
            }
        } else if recipes.read().is_empty() {
            div { class: "empty",
                h2 { "The book is empty" }
                p { "Add a recipe by typing it in, or start from a link, a photo, or pasted text. Nothing from an import is saved until you review it." }
                Link { class: "btn", to: Route::Add {}, "Add recipe" }
            }
        } else {
            ul { class: "recipe-list",
                for recipe in recipes() {
                    li {
                        Link { to: Route::RecipePage { id: recipe.id },
                            if recipe.photo_url.is_empty() {
                                span { class: "thumb", aria_hidden: "true" }
                            } else {
                                img { class: "thumb", src: "{recipe.photo_url}", alt: "" }
                            }
                            span {
                                span { class: "recipe-title", "{recipe.title}" }
                                {
                                    let share_label = match recipe.share.visibility.as_str() {
                                        "community" => "Community".to_string(),
                                        "shared" => "Shared".to_string(),
                                        _ => recipe.share.org_name.clone(),
                                    };
                                    let meta = [recipe.total_time.clone(), recipe.category_line(), recipe.tags.join(", "), share_label]
                                        .into_iter()
                                        .filter(|item| !item.is_empty())
                                        .collect::<Vec<_>>()
                                        .join(" · ");
                                    rsx! {
                                        if !meta.is_empty() {
                                            span { class: "meta", "{meta}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn timer_label_text(minutes: f64) -> String {
    if minutes < 1.0 {
        let seconds = (minutes * 60.0).round() as i64;
        format!("{seconds} sec")
    } else if (minutes - minutes.round()).abs() < 0.05 {
        format!("{} min", minutes.round() as i64)
    } else {
        format!("{minutes:.1} min")
    }
}

fn timer_input_text(minutes: f64) -> String {
    if (minutes - minutes.round()).abs() < 0.05 {
        format!("{}", minutes.round() as i64)
    } else {
        format!("{minutes:.1}")
    }
}

fn urlencoding_lite(value: &str) -> String {
    js_sys::encode_uri_component(value).into()
}

#[component]
pub fn RecipePage(id: i64) -> Element {
    let mut state = use_context::<AppState>();
    let mut recipe = use_signal(|| None::<Recipe>);
    let mut error = use_signal(String::new);
    let mut loading = use_signal(|| true);
    let mut servings = use_signal(|| 0.0);
    let mut delete_armed = use_signal(|| false);

    use_future(move || async move {
        loading.set(true);
        match api::get::<RecipeWrap>(&format!("/api/recipes/{id}")).await {
            Ok(data) => {
                servings.set(data.recipe.serving_count().unwrap_or(0.0));
                recipe.set(Some(data.recipe));
            }
            Err(err) => {
                if !handle_unauth(&err, state) {
                    error.set(err.message);
                }
            }
        }
        loading.set(false);
    });

    if loading() {
        return rsx! { p { class: "status", "Loading recipe…" } };
    }
    if recipe.read().is_none() {
        return rsx! { p { class: "error", role: "alert", "{error}" } };
    }
    let current = recipe.read().clone().unwrap();
    let shown = if servings() > 0.0 {
        scale_recipe(&current, servings())
    } else {
        current.clone()
    };
    let times = [
        (!shown.servings.is_empty()).then(|| format!("Serves {}", shown.servings)),
        (!shown.prep_time.is_empty()).then(|| format!("Prep {}", shown.prep_time)),
        (!shown.cook_time.is_empty()).then(|| format!("Cook {}", shown.cook_time)),
        (!shown.total_time.is_empty()).then(|| format!("Total {}", shown.total_time)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let cooked = cooked_line(&current.last_cooked, current.days_since_cooked);
    let flash = state.flash.read().clone();
    let can_scale = current.serving_count().is_some();

    rsx! {
        if !current.photo_url.is_empty() {
            img { class: "photo", src: "{current.photo_url}", alt: "" }
        }
        h1 { "{current.title}" }
        if !flash.is_empty() {
            p { class: "ok", "{flash}" }
        }
        if !times.is_empty() {
            p { class: "times",
                for item in times {
                    span { "{item}" }
                }
            }
        }
        if !current.categories.is_empty() {
            p { class: "meta", "{current.category_line()}" }
        }
        if !current.tags.is_empty() {
            p { class: "meta", "{current.tags.join(\", \")}" }
        }
        p { class: "help", "{cooked}" }
        if can_scale {
            div { class: "scaler",
                label { "Show amounts for"
                    input {
                        r#type: "number",
                        min: "0.25",
                        step: "any",
                        inputmode: "decimal",
                        value: "{servings}",
                        oninput: move |evt| {
                            if let Ok(value) = evt.value().parse::<f64>() {
                                if value > 0.0 {
                                    servings.set(value);
                                }
                            }
                        },
                    }
                }
                p { class: "help", "Changing this scales the amounts on this page. It does not save a new recipe." }
            }
        }
        div { class: "row",
            Link { class: "btn", to: Route::Cook { id }, "Cook" }
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| {
                    spawn(async move {
                        match api::send_json::<RecipeWrap, _>(
                            "POST",
                            &format!("/api/recipes/{id}/cooked"),
                            &serde_json::json!({}),
                        )
                        .await
                        {
                            Ok(data) => {
                                recipe.set(Some(data.recipe));
                                state.flash.set("Marked as cooked today.".into());
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                "We cooked this"
            }
            if current.can_edit {
                Link { class: "btn btn-quiet", to: Route::EditRecipe { id }, "Edit" }
            }
            a { class: "btn btn-quiet", href: "/api/recipes/{id}/print", target: "_blank", rel: "noopener", "Print" }
        }
        if current.can_edit {
            details { class: "share-fold",
                summary { "Sharing" }
                RecipeShareBox { id, recipe, orgs: state.orgs }
            }
        }
        div { class: "recipe-body",
            section {
                h2 { "Ingredients" }
                if shown.ingredients.is_empty() {
                    p { class: "help", "No ingredients listed." }
                } else {
                    ul { class: "compact-list",
                        for item in shown.ingredients.iter() {
                            li { "{item.display_line()}" }
                        }
                    }
                }
            }
            section {
                h2 { "Steps" }
                if shown.steps.is_empty() {
                    p { class: "help", "No steps listed." }
                } else {
                    ol { class: "compact-list",
                        for step in shown.steps.iter() {
                            li { "{step.text}" }
                        }
                    }
                }
                if !current.notes.is_empty() {
                    h2 { "Notes" }
                    p { "{current.notes}" }
                }
                if !current.source_url.is_empty() || !current.source_name.is_empty() {
                    h2 { "Source" }
                    p {
                        if !current.source_url.is_empty() {
                            a { href: "{current.source_url}",
                                if current.source_name.is_empty() { "{current.source_url}" } else { "{current.source_name}" }
                            }
                        } else {
                            "{current.source_name}"
                        }
                    }
                }
            }
        }
        p { style: "margin-top:2rem",
            button {
                class: "btn-danger",
                r#type: "button",
                onclick: move |_| {
                    if !delete_armed() {
                        delete_armed.set(true);
                        return;
                    }
                    spawn(async move {
                        match api::delete(&format!("/api/recipes/{id}")).await {
                            Ok(()) => {
                                state.flash.set("Recipe deleted.".into());
                                navigator().push(Route::Home {});
                            }
                            Err(err) => {
                                error.set(err.message);
                                delete_armed.set(false);
                            }
                        }
                    });
                },
                if delete_armed() { "Tap again to delete" } else { "Delete recipe" }
            }
        }
        if !error.read().is_empty() {
            p { class: "error", role: "alert", "{error}" }
        }
    }
}

#[component]
pub fn EditRecipe(id: i64) -> Element {
    let state = use_context::<AppState>();
    let mut draft = use_signal(RecipeDraft::blank);
    let mut error = use_signal(String::new);
    let mut loading = use_signal(|| true);
    use_future(move || async move {
        match api::get::<RecipeWrap>(&format!("/api/recipes/{id}")).await {
            Ok(data) => draft.set(data.recipe.to_draft()),
            Err(err) => {
                if !handle_unauth(&err, state) {
                    error.set(err.message);
                }
            }
        }
        loading.set(false);
    });
    rsx! {
        h1 { "Edit recipe" }
        if loading() {
            p { class: "status", "Loading recipe…" }
        } else {
            RecipeForm {
                draft,
                error,
                submit_label: "Save changes".to_string(),
                cancel_to: Some(Route::RecipePage { id }),
                on_save: move |payload: RecipeDraft| {
                    spawn(async move {
                        match api::send_json::<RecipeWrap, _>("PUT", &format!("/api/recipes/{id}"), &payload).await {
                            Ok(data) => {
                                navigator().push(Route::RecipePage { id: data.recipe.id });
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
            }
        }
    }
}

#[component]
pub fn Add() -> Element {
    let state = use_context::<AppState>();
    let mut draft = use_signal(RecipeDraft::blank);
    let mut error = use_signal(String::new);
    let mut import_error = use_signal(String::new);
    let mut url = use_signal(String::new);
    let mut text = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut method = use_signal(|| "link".to_string());

    rsx! {
        h1 { "Add a recipe" }
        p { class: "help", "Pick one way in. Imports stop on a review screen before anything is saved." }
        div { class: "method-picks", role: "tablist", aria_label: "How to add a recipe",
            for (value, label) in [("link", "Link"), ("photo", "Photo"), ("text", "Paste"), ("type", "Type")] {
                button {
                    class: if method() == value { "method-pick on" } else { "method-pick" },
                    r#type: "button",
                    role: "tab",
                    aria_selected: if method() == value { "true" } else { "false" },
                    onclick: move |_| method.set(value.to_string()),
                    "{label}"
                }
            }
        }
        if !import_error.read().is_empty() {
            p { class: "error", role: "alert", "{import_error}" }
            p { class: "help", "You can still type the recipe in." }
        }
        if method() == "link" {
        section { class: "panel stack import-block",
            h2 { "Paste a link" }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        busy.set(true);
                        import_error.set(String::new());
                        match api::send_json::<ImportWrap, _>("POST", "/api/imports", &serde_json::json!({ "url": url() })).await {
                            Ok(data) => { navigator().push(Route::ImportReview { id: data.import.id }); }
                            Err(err) => {
                                if !handle_unauth(&err, state) {
                                    import_error.set(err.message);
                                }
                            }
                        }
                        busy.set(false);
                    });
                },
                label { "Recipe or video link"
                    input {
                        value: "{url}",
                        inputmode: "url",
                        autocomplete: "off",
                        placeholder: "https://",
                        required: true,
                        oninput: move |evt| url.set(evt.value()),
                    }
                }
                button { r#type: "submit", disabled: busy(), "Read this link" }
            }
        }
        }
        if method() == "photo" {
        section { class: "panel stack import-block",
            h2 { "Photo" }
            p { class: "help", "A recipe card, a screenshot, or a page from a book." }
            div { class: "row",
                label { class: "file-btn", "Take photo"
                    input {
                        r#type: "file",
                        accept: "image/*",
                        capture: "environment",
                        onchange: move |evt| start_photo_import(evt, import_error, busy, state),
                    }
                }
                label { class: "file-btn btn-quiet", "Choose photo"
                    input {
                        r#type: "file",
                        accept: "image/*",
                        onchange: move |evt| start_photo_import(evt, import_error, busy, state),
                    }
                }
            }
        }
        }
        if method() == "text" {
        section { class: "panel stack import-block",
            h2 { "Paste text" }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        busy.set(true);
                        import_error.set(String::new());
                        match api::send_json::<ImportWrap, _>("POST", "/api/imports", &serde_json::json!({ "text": text() })).await {
                            Ok(data) => { navigator().push(Route::ImportReview { id: data.import.id }); }
                            Err(err) => {
                                if !handle_unauth(&err, state) {
                                    import_error.set(err.message);
                                }
                            }
                        }
                        busy.set(false);
                    });
                },
                label { "Recipe text"
                    textarea {
                        value: "{text}",
                        required: true,
                        placeholder: "Paste the recipe here",
                        oninput: move |evt| text.set(evt.value()),
                    }
                }
                button { r#type: "submit", disabled: busy(), "Read this text" }
            }
        }
        }
        if method() == "type" {
        section { class: "panel stack import-block",
            h2 { "Type it in" }
            RecipeForm {
                draft,
                error,
                submit_label: "Save recipe".to_string(),
                cancel_to: Some(Route::Home {}),
                on_save: move |payload: RecipeDraft| {
                    spawn(async move {
                        match api::send_json::<RecipeWrap, _>("POST", "/api/recipes", &payload).await {
                            Ok(data) => {
                                navigator().push(Route::RecipePage { id: data.recipe.id });
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
            }
        }
        }
    }
}

fn start_photo_import(
    evt: Event<FormData>,
    mut import_error: Signal<String>,
    mut busy: Signal<bool>,
    state: AppState,
) {
    let files = evt.files();
    spawn(async move {
        let Some(file) = files.into_iter().next() else { return };
        busy.set(true);
        import_error.set(String::new());
        match file.read_bytes().await {
            Ok(bytes) => {
                let mime = file.content_type().unwrap_or_else(|| "image/jpeg".into());
                match api::post_photo(&bytes, &file.name(), &mime).await {
                    Ok(data) => {
                        navigator().push(Route::ImportReview { id: data.import.id });
                    }
                    Err(err) => {
                        if !handle_unauth(&err, state) {
                            import_error.set(err.message);
                        }
                    }
                }
            }
            Err(_) => import_error.set("The photo could not be read.".into()),
        }
        busy.set(false);
    });
}

#[component]
pub fn ImportReview(id: String) -> Element {
    let state = use_context::<AppState>();
    let mut job = use_signal(|| None::<saveadish_ui::models::ImportJob>);
    let mut draft = use_signal(RecipeDraft::blank);
    let mut error = use_signal(String::new);
    let poll_id = id.clone();
    use_future(move || {
        let id = poll_id.clone();
        async move {
            loop {
                match api::get::<ImportWrap>(&format!("/api/imports/{id}")).await {
                    Ok(data) => {
                        let status = data.import.status.clone();
                        if let Some(next) = data.import.draft.clone() {
                            let mut ready = next;
                            ready.import_id = Some(id.clone());
                            if ready.ingredients.is_empty() {
                                ready.ingredients.push(Default::default());
                            }
                            if ready.steps.is_empty() {
                                ready.steps.push(Default::default());
                            }
                            draft.set(ready);
                        }
                        job.set(Some(data.import));
                        if status != "queued" && status != "running" {
                            break;
                        }
                    }
                    Err(err) => {
                        if !handle_unauth(&err, state) {
                            error.set(err.message);
                        }
                        break;
                    }
                }
                gloo_timers::future::TimeoutFuture::new(700).await;
            }
        }
    });

    let current = job.read().clone();
    rsx! {
        if !error.read().is_empty() && current.is_none() {
            h1 { "The import failed" }
            p { class: "error", role: "alert", "{error}" }
            p { "You can type the recipe in yourself." }
            Link { class: "btn", to: Route::Add {}, "Type a recipe" }
        } else if current.is_none() {
            h1 { "Reading the recipe" }
            p { class: "status", "Loading the import…" }
        } else if matches!(current.as_ref().map(|item| item.status.as_str()), Some("queued" | "running")) {
            h1 { "Reading the recipe" }
            p { class: "progress-live status", aria_live: "polite",
                "{current.as_ref().map(|item| item.progress.clone()).unwrap_or_else(|| \"Working on the import\".into())}"
            }
            p { class: "help", "This can take a minute for a video. Stay on this screen." }
        } else if current.as_ref().map(|item| item.status.as_str()) == Some("failed") {
            h1 { "The import failed" }
            p { class: "error", role: "alert",
                "{current.as_ref().map(|item| item.error.clone()).filter(|item| !item.is_empty()).unwrap_or_else(|| \"The import failed.\".into())}"
            }
            p { "You can type the recipe in on the review form, or go back and try a photo or pasted text." }
            RecipeForm {
                draft,
                error,
                submit_label: "Save recipe".to_string(),
                cancel_to: Some(Route::Add {}),
                on_save: {
                    let id = id.clone();
                    move |mut payload: RecipeDraft| {
                        payload.import_id = Some(id.clone());
                        spawn(async move {
                            match api::send_json::<RecipeWrap, _>("POST", "/api/recipes", &payload).await {
                                Ok(data) => { navigator().push(Route::RecipePage { id: data.recipe.id }); }
                                Err(err) => error.set(err.message),
                            }
                        });
                    }
                },
            }
        } else if current.as_ref().map(|item| item.status.as_str()) == Some("saved") {
            h1 { "Already saved" }
            p { "This import is already in the book." }
            Link { class: "btn", to: Route::Home {}, "Back to recipes" }
        } else {
            h1 { "Review before saving" }
            p { class: "help", "Edit anything that looks wrong. The recipe is not saved until you tap Save recipe." }
            RecipeForm {
                draft,
                error,
                submit_label: "Save recipe".to_string(),
                cancel_to: Some(Route::Add {}),
                on_save: {
                    let id = id.clone();
                    move |mut payload: RecipeDraft| {
                        payload.import_id = Some(id.clone());
                        spawn(async move {
                            match api::send_json::<RecipeWrap, _>("POST", "/api/recipes", &payload).await {
                                Ok(data) => { navigator().push(Route::RecipePage { id: data.recipe.id }); }
                                Err(err) => error.set(err.message),
                            }
                        });
                    }
                },
            }
        }
    }
}

fn grocery_amount_line(item: &GroceryItem) -> String {
    let quantity = item.quantity.trim();
    if quantity.is_empty() {
        item.text.clone()
    } else {
        format!("{quantity} {}", item.text.trim())
    }
}

fn grocery_store_groups(items: &[GroceryItem]) -> Vec<(String, Vec<GroceryItem>)> {
    let mut groups: Vec<(String, Vec<GroceryItem>)> = Vec::new();
    for item in items {
        let store = item.store.trim();
        let label = if store.is_empty() {
            "Any store".to_string()
        } else {
            store.to_string()
        };
        if let Some((_, rows)) = groups
            .iter_mut()
            .find(|(name, _)| name.eq_ignore_ascii_case(&label))
        {
            rows.push(item.clone());
        } else {
            groups.push((label, vec![item.clone()]));
        }
    }
    groups.sort_by(|left, right| {
        let left_any = left.0 == "Any store";
        let right_any = right.0 == "Any store";
        left_any
            .cmp(&right_any)
            .then_with(|| left.0.to_lowercase().cmp(&right.0.to_lowercase()))
    });
    groups
}

#[component]
pub fn Grocery() -> Element {
    let state = use_context::<AppState>();
    let mut items = use_signal(Vec::<GroceryItem>::new);
    let mut draft = use_signal(String::new);
    let mut quantity = use_signal(String::new);
    let mut store = use_signal(String::new);
    let mut editing = use_signal(|| None::<i64>);
    let mut edit_text = use_signal(String::new);
    let mut edit_quantity = use_signal(String::new);
    let mut edit_store = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut note = use_signal(String::new);
    let mut loading = use_signal(|| true);
    let mut busy = use_signal(|| false);

    let org_id = move || state.orgs.read().first().map(|org| org.id);

    let load = move |quiet: bool| {
        spawn(async move {
            if !quiet {
                loading.set(true);
            }
            if !quiet {
                error.set(String::new());
            }
            let path = match org_id() {
                Some(org) => format!("/api/grocery?org={org}"),
                None => "/api/grocery".to_string(),
            };
            match api::get::<GroceryList>(&path).await {
                Ok(data) => items.set(data.items),
                Err(err) => {
                    if !handle_unauth(&err, state) && !quiet {
                        error.set(err.message);
                    }
                }
            }
            loading.set(false);
        });
    };

    use_future(move || async move {
        load(false);
        loop {
            gloo_timers::future::TimeoutFuture::new(4000).await;
            if !*busy.peek() && editing.peek().is_none() {
                load(true);
            }
        }
    });

    if loading() && items.read().is_empty() {
        return rsx! { p { class: "status", "Loading the list…" } };
    }

    let open_count = items.read().iter().filter(|item| !item.checked).count();
    let checked_count = items.read().iter().filter(|item| item.checked).count();
    let store_choices = {
        let mut names: Vec<String> = items
            .read()
            .iter()
            .map(|item| item.store.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
        names
    };
    let groups = grocery_store_groups(&items.read());
    rsx! {
        h1 { "Grocery list" }
        p { class: "help", "Add how many, the item, and the store. Check items off as you shop, or copy this week's meals onto the list." }
        if !note.read().is_empty() { p { class: "ok", "{note}" } }
        if !error.read().is_empty() { p { class: "error", role: "alert", "{error}" } }
        form {
            class: "grocery-add",
            onsubmit: move |evt| {
                evt.prevent_default();
                let text = draft().trim().to_string();
                let amount = quantity().trim().to_string();
                let shop = store().trim().to_string();
                if text.is_empty() {
                    error.set("Type an item to add.".into());
                    return;
                }
                spawn(async move {
                    busy.set(true);
                    error.set(String::new());
                    note.set(String::new());
                    let mut body = serde_json::json!({
                        "text": text,
                        "quantity": amount,
                        "store": shop,
                    });
                    if let Some(org) = org_id() {
                        body["org_id"] = serde_json::json!(org);
                    }
                    match api::send_json::<GroceryList, _>("POST", "/api/grocery", &body).await {
                        Ok(data) => {
                            items.set(data.items);
                            draft.set(String::new());
                            quantity.set(String::new());
                        }
                        Err(err) => {
                            if !handle_unauth(&err, state) {
                                error.set(err.message);
                            }
                        }
                    }
                    busy.set(false);
                });
            },
            div { class: "grocery-add-fields",
                label { "How many"
                    input {
                        value: "{quantity}",
                        placeholder: "2 or 1 gal",
                        autocomplete: "off",
                        oninput: move |evt| quantity.set(evt.value()),
                    }
                }
                label { "Item"
                    input {
                        value: "{draft}",
                        placeholder: "Milk, bread, onions…",
                        autocomplete: "off",
                        oninput: move |evt| draft.set(evt.value()),
                    }
                }
                label { "Store"
                    input {
                        value: "{store}",
                        placeholder: "Walmart, Costco…",
                        autocomplete: "off",
                        list: "grocery-stores",
                        oninput: move |evt| store.set(evt.value()),
                    }
                }
            }
            datalist { id: "grocery-stores",
                for name in store_choices {
                    option { value: "{name}" }
                }
            }
            button { r#type: "submit", disabled: busy(), "Add" }
        }
        div { class: "row grocery-tools",
            button {
                class: "btn-quiet",
                r#type: "button",
                disabled: busy(),
                onclick: move |_| {
                    spawn(async move {
                        busy.set(true);
                        error.set(String::new());
                        note.set(String::new());
                        let mut body = serde_json::json!({});
                        if let Some(org) = org_id() {
                            body["org_id"] = serde_json::json!(org);
                        }
                        match api::send_json::<GroceryList, _>("POST", "/api/grocery/from-week", &body).await {
                            Ok(data) => {
                                let added = data.added;
                                items.set(data.items);
                                note.set(if added == 0 {
                                    "Nothing new from this week's meals. Plan a meal, or those items are already on the list.".into()
                                } else if added == 1 {
                                    "Added 1 item from this week's meals.".into()
                                } else {
                                    format!("Added {added} items from this week's meals.")
                                });
                            }
                            Err(err) => {
                                if !handle_unauth(&err, state) {
                                    error.set(err.message);
                                }
                            }
                        }
                        busy.set(false);
                    });
                },
                "Add this week's meals"
            }
            if checked_count > 0 {
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: busy(),
                    onclick: move |_| {
                        spawn(async move {
                            busy.set(true);
                            error.set(String::new());
                            let mut body = serde_json::json!({});
                            if let Some(org) = org_id() {
                                body["org_id"] = serde_json::json!(org);
                            }
                            match api::send_json::<GroceryList, _>("POST", "/api/grocery/clear-checked", &body).await {
                                Ok(data) => {
                                    items.set(data.items);
                                    note.set("Checked items are off the list.".into());
                                }
                                Err(err) => {
                                    if !handle_unauth(&err, state) {
                                        error.set(err.message);
                                    }
                                }
                            }
                            busy.set(false);
                        });
                    },
                    "Clear checked"
                }
            }
        }
        if items.read().is_empty() {
            p { class: "help", "The list is empty. Add an item, or copy this week's meals if you want those ingredients." }
        } else {
            p { class: "grocery-count",
                if open_count == 1 { "1 item left" } else { "{open_count} items left" }
            }
            for (store_name, store_items) in groups {
                h2 { class: "grocery-store", "{store_name}" }
                ul { class: "grocery-list",
                    for item in store_items {
                        li { class: if item.checked { "grocery-item done" } else { "grocery-item" },
                            if editing() == Some(item.id) {
                                form {
                                    class: "grocery-edit",
                                    onsubmit: {
                                        let id = item.id;
                                        move |evt| {
                                            evt.prevent_default();
                                            let text = edit_text().trim().to_string();
                                            let amount = edit_quantity().trim().to_string();
                                            let shop = edit_store().trim().to_string();
                                            if text.is_empty() {
                                                error.set("Type the item name.".into());
                                                return;
                                            }
                                            spawn(async move {
                                                busy.set(true);
                                                match api::send_json::<GroceryList, _>(
                                                    "PUT",
                                                    &format!("/api/grocery/{id}"),
                                                    &serde_json::json!({
                                                        "text": text,
                                                        "quantity": amount,
                                                        "store": shop,
                                                    }),
                                                ).await {
                                                    Ok(data) => {
                                                        items.set(data.items);
                                                        editing.set(None);
                                                    }
                                                    Err(err) => {
                                                        if !handle_unauth(&err, state) {
                                                            error.set(err.message);
                                                        }
                                                    }
                                                }
                                                busy.set(false);
                                            });
                                        }
                                    },
                                    div { class: "grocery-add-fields",
                                        label { "How many"
                                            input {
                                                value: "{edit_quantity}",
                                                autocomplete: "off",
                                                oninput: move |evt| edit_quantity.set(evt.value()),
                                            }
                                        }
                                        label { "Item"
                                            input {
                                                value: "{edit_text}",
                                                autocomplete: "off",
                                                oninput: move |evt| edit_text.set(evt.value()),
                                            }
                                        }
                                        label { "Store"
                                            input {
                                                value: "{edit_store}",
                                                autocomplete: "off",
                                                list: "grocery-stores",
                                                oninput: move |evt| edit_store.set(evt.value()),
                                            }
                                        }
                                    }
                                    div { class: "row",
                                        button { r#type: "submit", disabled: busy(), "Save" }
                                        button {
                                            class: "btn-quiet",
                                            r#type: "button",
                                            onclick: move |_| editing.set(None),
                                            "Cancel"
                                        }
                                    }
                                }
                            } else {
                                label { class: "check",
                                    input {
                                        r#type: "checkbox",
                                        checked: item.checked,
                                        onchange: {
                                            let id = item.id;
                                            let checked = item.checked;
                                            move |_| {
                                                spawn(async move {
                                                    busy.set(true);
                                                    match api::send_json::<GroceryList, _>(
                                                        "PUT",
                                                        &format!("/api/grocery/{id}"),
                                                        &serde_json::json!({ "checked": !checked }),
                                                    ).await {
                                                        Ok(data) => items.set(data.items),
                                                        Err(err) => {
                                                            if !handle_unauth(&err, state) {
                                                                error.set(err.message);
                                                            }
                                                        }
                                                    }
                                                    busy.set(false);
                                                });
                                            }
                                        },
                                    }
                                    span {
                                        "{grocery_amount_line(&item)}"
                                        if !item.source.is_empty() {
                                            small { class: "grocery-source", "{item.source}" }
                                        }
                                    }
                                }
                                div { class: "grocery-item-actions",
                                    button {
                                        class: "btn-quiet",
                                        r#type: "button",
                                        disabled: busy(),
                                        onclick: {
                                            let id = item.id;
                                            let text = item.text.clone();
                                            let amount = item.quantity.clone();
                                            let shop = item.store.clone();
                                            move |_| {
                                                edit_text.set(text.clone());
                                                edit_quantity.set(amount.clone());
                                                edit_store.set(shop.clone());
                                                editing.set(Some(id));
                                            }
                                        },
                                        "Edit"
                                    }
                                    button {
                                        class: "btn-quiet grocery-remove",
                                        r#type: "button",
                                        disabled: busy(),
                                        onclick: {
                                            let id = item.id;
                                            move |_| {
                                                spawn(async move {
                                                    busy.set(true);
                                                    match api::delete(&format!("/api/grocery/{id}")).await {
                                                        Ok(()) => load(true),
                                                        Err(err) => {
                                                            if !handle_unauth(&err, state) {
                                                                error.set(err.message);
                                                            }
                                                        }
                                                    }
                                                    busy.set(false);
                                                });
                                            }
                                        },
                                        "Remove"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Plan() -> Element {
    let mut state = use_context::<AppState>();
    let mut plan = use_signal(|| None::<MealPlan>);
    let mut recipes = use_signal(Vec::<Recipe>::new);
    let mut week = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut loading = use_signal(|| true);
    let mut picking = use_signal(|| None::<(i64, i64)>);
    let mut pick_query = use_signal(String::new);
    let mut show_all_recipes = use_signal(|| false);

    let load = move || {
        spawn(async move {
            loading.set(true);
            error.set(String::new());
            let org = state.orgs.read().first().map(|org| org.id);
            let path = match (week.read().is_empty(), org) {
                (true, Some(org)) => format!("/api/plan?org={org}"),
                (true, None) => "/api/plan".to_string(),
                (false, Some(org)) => format!("/api/plan?week={}&org={org}", week()),
                (false, None) => format!("/api/plan?week={}", week()),
            };
            match api::get::<PlanWrap>(&path).await {
                Ok(data) => {
                    week.set(data.plan.week_start.clone());
                    plan.set(Some(data.plan));
                }
                Err(err) => {
                    if !handle_unauth(&err, state) {
                        error.set(err.message);
                    }
                }
            }
            if recipes.read().is_empty() {
                if let Ok(list) = api::get::<RecipeList>("/api/recipes").await {
                    recipes.set(list.recipes);
                }
            }
            loading.set(false);
        });
    };

    use_future(move || async move { load(); });

    if loading() && plan.read().is_none() {
        return rsx! { p { class: "status", "Loading this week…" } };
    }
    let Some(current) = plan.read().clone() else {
        return rsx! { p { class: "error", role: "alert", "{error}" } };
    };
    let flash = state.flash.read().clone();
    let today = today_iso();
    let picking_day = picking();
    let pick_name = picking_day
        .and_then(|(day_num, slot)| {
            current.days.iter().find(|day| day.day == day_num).map(|day| {
                let label = day
                    .meals
                    .iter()
                    .find(|meal| meal.slot == slot)
                    .map(|meal| meal.label.clone())
                    .unwrap_or_default();
                if current.meals_per_day > 1 && !label.is_empty() {
                    format!("{} {}", day.name, label)
                } else {
                    day.name.clone()
                }
            })
        })
        .unwrap_or_default();
    let needle = pick_query().trim().to_lowercase();
    let choices = recipes()
        .into_iter()
        .filter(|recipe| show_all_recipes() || recipe.meal_plan)
        .filter(|recipe| needle.is_empty() || recipe.title.to_lowercase().contains(&needle))
        .collect::<Vec<_>>();
    rsx! {
        h1 { "This week" }
        p { class: "week-range", "{pretty_range(&current.week_start, &current.week_end)}" }
        p { class: "help", "Choose a recipe for each day. Move a meal, or fill the empty days." }
        if !flash.is_empty() { p { class: "ok", "{flash}" } }
        if !error.read().is_empty() { p { class: "error", role: "alert", "{error}" } }
        div { class: "row week-tools",
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| {
                    week.set(shift_week(&week(), -7));
                    load();
                },
                "Previous week"
            }
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| {
                    week.set(String::new());
                    load();
                },
                "This week"
            }
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| {
                    week.set(shift_week(&week(), 7));
                    load();
                },
                "Next week"
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    spawn(async move {
                        match api::send_json::<PlanWrap, _>("POST", "/api/plan/auto", &serde_json::json!({ "week_start": week() })).await {
                            Ok(data) => {
                                let filled = !data.plan.filled_days.is_empty();
                                plan.set(Some(data.plan));
                                state.flash.set(if filled {
                                    "Empty days are filled. Move anything that does not fit.".into()
                                } else {
                                    "Every day already has a meal, or there are no recipes left to add.".into()
                                });
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                "Fill empty days"
            }
        }
        div { class: "plan-grid",
            for day in current.days.clone() {
                article { class: if day.date == today { "plan-day today" } else { "plan-day" },
                    div { class: "plan-day-head",
                        h2 { "{day.name}" }
                        p { class: "plan-date",
                            "{pretty_date(&day.date)}"
                            if day.date == today { span { class: "today-mark", "Today" } }
                        }
                    }
                    for meal_slot in day_meals(&day) {
                        if current.meals_per_day > 1 {
                            p { class: "meal-slot-label", "{meal_slot.label}" }
                        }
                        if let Some(meal) = meal_slot.recipe.clone() {
                            Link { class: "plan-meal", to: Route::RecipePage { id: meal.id },
                                if meal.photo_url.is_empty() {
                                    span { class: "thumb", aria_hidden: "true" }
                                } else {
                                    img { class: "thumb", src: "{meal.photo_url}", alt: "" }
                                }
                                span {
                                    span { class: "plan-title", "{meal.title}" }
                                    span { class: "help", "{cooked_line(&meal.last_cooked, meal.days_since_cooked)}" }
                                }
                            }
                            div { class: "row",
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    onclick: {
                                        let day_num = day.day;
                                        let slot = meal_slot.slot;
                                        move |_| {
                                            pick_query.set(String::new());
                                            picking.set(Some((day_num, slot)));
                                        }
                                    },
                                    "Change recipe"
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    disabled: day.day == 0,
                                    onclick: {
                                        let from = day.day;
                                        let slot = meal_slot.slot;
                                        move |_| move_meal(week(), from, from - 1, slot, plan, error)
                                    },
                                    "Earlier"
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    disabled: day.day == 6,
                                    onclick: {
                                        let from = day.day;
                                        let slot = meal_slot.slot;
                                        move |_| move_meal(week(), from, from + 1, slot, plan, error)
                                    },
                                    "Later"
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    onclick: {
                                        let day_num = day.day;
                                        let slot = meal_slot.slot;
                                        move |_| {
                                            spawn(async move {
                                                match api::send_json::<PlanWrap, _>(
                                                    "PUT",
                                                    "/api/plan/slot",
                                                    &serde_json::json!({
                                                        "week_start": week(),
                                                        "day": day_num,
                                                        "slot": slot,
                                                        "recipe_id": serde_json::Value::Null,
                                                    }),
                                                ).await {
                                                    Ok(data) => plan.set(Some(data.plan)),
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                    "Clear"
                                }
                            }
                        } else {
                            button {
                                class: "plan-choose",
                                r#type: "button",
                                onclick: {
                                    let day_num = day.day;
                                    let slot = meal_slot.slot;
                                    move |_| {
                                        pick_query.set(String::new());
                                        picking.set(Some((day_num, slot)));
                                    }
                                },
                                if current.meals_per_day > 1 { "Choose {meal_slot.label}" } else { "Choose a recipe" }
                            }
                        }
                    }
                }
            }
        }
        if let Some((day_num, slot)) = picking_day {
            div { class: "picker-sheet",
                button {
                    class: "picker-backdrop",
                    r#type: "button",
                    aria_label: "Close recipe picker",
                    onclick: move |_| picking.set(None),
                }
                div { class: "picker-panel", role: "dialog", aria_modal: "true", aria_label: "Choose a recipe for {pick_name}",
                    div { class: "picker-head",
                        h2 { "Choose for {pick_name}" }
                        button {
                            class: "btn-quiet",
                            r#type: "button",
                            onclick: move |_| picking.set(None),
                            "Close"
                        }
                    }
                    label { "Search recipes"
                        input {
                            r#type: "search",
                            value: "{pick_query}",
                            placeholder: "Title",
                            oninput: move |evt| pick_query.set(evt.value()),
                        }
                    }
                    label { class: "check",
                        input {
                            r#type: "checkbox",
                            checked: show_all_recipes(),
                            onchange: move |_| show_all_recipes.set(!show_all_recipes()),
                        }
                        span { "Show desserts, appetizers, and other recipes" }
                    }
                    if recipes.read().is_empty() {
                        p { class: "help", "The book is empty. Add a recipe first." }
                    } else if choices.is_empty() {
                        p { class: "help", "No recipes match that search." }
                    } else {
                        ul { class: "picker-list",
                            for recipe in choices {
                                li {
                                    button {
                                        class: "picker-recipe",
                                        r#type: "button",
                                        onclick: {
                                            let recipe_id = recipe.id;
                                            move |_| {
                                                picking.set(None);
                                                spawn(async move {
                                                    match api::send_json::<PlanWrap, _>(
                                                        "PUT",
                                                        "/api/plan/slot",
                                                        &serde_json::json!({
                                                            "week_start": week(),
                                                            "day": day_num,
                                                            "slot": slot,
                                                            "recipe_id": recipe_id,
                                                        }),
                                                    ).await {
                                                        Ok(data) => plan.set(Some(data.plan)),
                                                        Err(err) => error.set(err.message),
                                                    }
                                                });
                                            }
                                        },
                                        if recipe.photo_url.is_empty() {
                                            span { class: "thumb", aria_hidden: "true" }
                                        } else {
                                            img { class: "thumb", src: "{recipe.photo_url}", alt: "" }
                                        }
                                        span {
                                            span { class: "recipe-title", "{recipe.title}" }
                                            span { class: "help", "{cooked_line(&recipe.last_cooked, recipe.days_since_cooked)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        h2 { "Haven't cooked lately" }
        if current.suggestions.is_empty() {
            p { class: "help", "Nothing is waiting. Cook a few meals and the book will remember." }
        } else {
            ul { class: "suggest-list",
                for item in current.suggestions.clone() {
                    li {
                        strong { "{item.title}" }
                        p { class: "help", "{item.reason}" }
                        button {
                            r#type: "button",
                            onclick: {
                                let recipe_id = item.id;
                                move |_| {
                                    let empty = plan.read().as_ref().and_then(|plan| {
                                        plan.days.iter().find_map(|day| {
                                            day_meals(day).into_iter().find(|meal| meal.recipe.is_none()).map(|meal| (day.day, meal.slot))
                                        })
                                    });
                                    let Some((day_num, slot)) = empty else {
                                        error.set("Every meal slot already has a recipe. Clear or move one first.".into());
                                        return;
                                    };
                                    spawn(async move {
                                        match api::send_json::<PlanWrap, _>(
                                            "PUT",
                                            "/api/plan/slot",
                                            &serde_json::json!({
                                                "week_start": week(),
                                                "day": day_num,
                                                "slot": slot,
                                                "recipe_id": recipe_id,
                                            }),
                                        ).await {
                                            Ok(data) => {
                                                plan.set(Some(data.plan));
                                                state.flash.set("Added to the first empty day. Move it if you want another night.".into());
                                            }
                                            Err(err) => error.set(err.message),
                                        }
                                    });
                                }
                            },
                            "Add to this week"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecipeShareBox(id: i64, recipe: Signal<Option<Recipe>>, orgs: Signal<Vec<saveadish_ui::models::Org>>) -> Element {
    let current = recipe.read().clone().unwrap_or_default();
    let mut visibility = use_signal(|| {
        if current.share.visibility.is_empty() {
            "org".to_string()
        } else {
            current.share.visibility.clone()
        }
    });
    let mut picked = use_signal(|| current.share.shared_org_ids.clone());
    let mut note = use_signal(String::new);
    rsx! {
        section { class: "share-box",
            h2 { "Who can see this" }
            p { class: "help",
                if current.share.org_name.is_empty() {
                    "This recipe belongs to a family unit."
                } else {
                    "This recipe belongs to {current.share.org_name}."
                }
            }
            label { "Sharing"
                select {
                    value: "{visibility}",
                    onchange: move |evt| visibility.set(evt.value()),
                    option { value: "org", "Only this family unit" }
                    option { value: "shared", "Chosen family units" }
                    option { value: "community", "Everyone on this server" }
                }
            }
            if visibility() == "shared" {
                div { class: "choice",
                    for org in orgs() {
                        if Some(org.id) != current.share.org_id {
                            label {
                                input {
                                    r#type: "checkbox",
                                    checked: picked().contains(&org.id),
                                    onchange: {
                                        let org_id = org.id;
                                        move |evt| {
                                            let mut next = picked();
                                            if evt.checked() {
                                                if !next.contains(&org_id) { next.push(org_id); }
                                            } else {
                                                next.retain(|id| *id != org_id);
                                            }
                                            picked.set(next);
                                        }
                                    },
                                }
                                "{org.name}"
                            }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    spawn(async move {
                        match api::send_json::<RecipeWrap, _>(
                            "PUT",
                            &format!("/api/recipes/{id}/share"),
                            &serde_json::json!({
                                "visibility": visibility(),
                                "shared_org_ids": picked(),
                            }),
                        ).await {
                            Ok(data) => {
                                recipe.set(Some(data.recipe));
                                note.set("Sharing saved.".into());
                            }
                            Err(err) => note.set(err.message),
                        }
                    });
                },
                "Save sharing"
            }
            if !note.read().is_empty() {
                p { class: "help", "{note}" }
            }
        }
    }
}

fn day_meals(day: &saveadish_ui::models::PlanDay) -> Vec<saveadish_ui::models::PlanMeal> {
    if day.meals.is_empty() {
        vec![saveadish_ui::models::PlanMeal {
            slot: 0,
            label: "Meal".into(),
            recipe: day.recipe.clone(),
        }]
    } else {
        day.meals.clone()
    }
}

fn move_meal(week: String, from: i64, to: i64, slot: i64, mut plan: Signal<Option<MealPlan>>, mut error: Signal<String>) {
    spawn(async move {
        match api::send_json::<PlanWrap, _>(
            "POST",
            "/api/plan/move",
            &serde_json::json!({
                "week_start": week,
                "from_day": from,
                "to_day": to,
                "slot": slot,
            }),
        )
        .await
        {
            Ok(data) => plan.set(Some(data.plan)),
            Err(err) => error.set(err.message),
        }
    });
}

fn today_iso() -> String {
    let now = js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        now.get_full_year(),
        now.get_month() + 1,
        now.get_date()
    )
}

fn pretty_date(iso: &str) -> String {
    let mut parts = iso.split('-');
    let _year = parts.next();
    let month = match parts.next().unwrap_or("") {
        "01" => "Jan",
        "02" => "Feb",
        "03" => "Mar",
        "04" => "Apr",
        "05" => "May",
        "06" => "Jun",
        "07" => "Jul",
        "08" => "Aug",
        "09" => "Sep",
        "10" => "Oct",
        "11" => "Nov",
        "12" => "Dec",
        other => other,
    };
    let day = parts.next().unwrap_or("").trim_start_matches('0');
    if month.is_empty() || day.is_empty() {
        iso.to_string()
    } else {
        format!("{month} {day}")
    }
}

fn pretty_range(start: &str, end: &str) -> String {
    format!("{} – {}", pretty_date(start), pretty_date(end))
}

fn shift_week(week: &str, days: i64) -> String {
    let stamp = js_sys::Date::parse(&format!("{week}T12:00:00"));
    if stamp.is_nan() {
        return week.to_string();
    }
    let next = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(stamp + (days as f64) * 86_400_000.0));
    format!(
        "{:04}-{:02}-{:02}",
        next.get_full_year(),
        next.get_month() + 1,
        next.get_date()
    )
}

#[component]
pub fn Cook(id: i64) -> Element {
    let mut state = use_context::<AppState>();
    let mut recipe = use_signal(|| None::<Recipe>);
    let mut error = use_signal(String::new);
    let mut step = use_signal(|| 0usize);
    let mut show_ingredients = use_signal(|| false);
    let mut timer_minutes = use_signal(|| "10".to_string());
    let mut timer_label = use_signal(String::new);
    let mut timed_step = use_signal(|| None::<usize>);

    use_future(move || async move {
        match api::get::<RecipeWrap>(&format!("/api/recipes/{id}")).await {
            Ok(data) => {
                if timer_label.read().is_empty() {
                    timer_label.set(data.recipe.title.clone());
                }
                recipe.set(Some(data.recipe));
            }
            Err(err) => {
                if !handle_unauth(&err, state) {
                    error.set(err.message);
                }
            }
        }
    });

    let Some(current) = recipe.read().clone() else {
        return rsx! {
            if error.read().is_empty() {
                p { class: "status", "Loading recipe…" }
            } else {
                p { class: "error", role: "alert", "{error}" }
            }
        };
    };
    let steps = current.steps.clone();
    let index = if steps.is_empty() { 0 } else { step().min(steps.len() - 1) };
    let current_step = steps.get(index).cloned();
    let step_text = current_step
        .as_ref()
        .map(|item| item.text.clone())
        .unwrap_or_else(|| "This recipe has no steps yet. You can still read the ingredients.".into());
    let timer_mins = current_step.as_ref().and_then(step_timer_minutes);
    let keep = *state.keep_screen_on.read();
    let wake_note = state.wake_note.read().clone();
    let programmed = timer_mins.map(timer_input_text);
    use_effect(move || {
        if timed_step() == Some(index) {
            return;
        }
        timed_step.set(Some(index));
        if let Some(value) = programmed.clone() {
            timer_minutes.set(value);
        }
    });

    rsx! {
        div { class: "cook-screen",
            div { class: "cook-head",
                Link { class: "cook-back", to: Route::RecipePage { id }, "Back" }
                h1 { "{current.title}" }
                p { class: "step-count",
                    if steps.is_empty() { "No steps" } else { "Step {index + 1} of {steps.len()}" }
                }
            }
            div { class: "cook-step",
                p {
                    "{step_text}"
                    if let Some(minutes) = timer_mins {
                        button {
                            class: "step-timer",
                            r#type: "button",
                            aria_label: "Start {timer_label_text(minutes)} timer",
                            onclick: {
                                let label = format!("{}: {}", current.title, step_text);
                                move |_| start_timer(&mut state, minutes * 60.0, label.clone())
                            },
                            svg {
                                view_box: "0 0 24 24",
                                width: "22",
                                height: "22",
                                circle { cx: "12", cy: "13", r: "7.25", fill: "none", stroke: "currentColor", stroke_width: "2" }
                                path { d: "M12 13V9.2", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round" }
                                path { d: "M12 13l3.1 1.8", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round" }
                                path { d: "M9 4.5h6", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round" }
                            }
                            span { "{timer_label_text(minutes)}" }
                        }
                    }
                }
            }
            div { class: "cook-tools",
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    onclick: move |_| show_ingredients.set(!show_ingredients()),
                    if show_ingredients() { "Hide ingredients" } else { "Ingredients" }
                }
                label { class: "keep-on",
                    input {
                        r#type: "checkbox",
                        checked: keep,
                        onchange: move |evt| {
                            state.keep_screen_on.set(evt.checked());
                            if !evt.checked() {
                                state.wake_note.set(String::new());
                            }
                        },
                    }
                    "Keep screen on"
                }
            }
            if !wake_note.is_empty() {
                p { class: "help", "{wake_note}" }
            }
            details { class: "timer-more",
                summary { "Set a timer" }
                div { class: "timer-offer",
                    label { "Minutes"
                        input {
                            inputmode: "decimal",
                            value: "{timer_minutes}",
                            oninput: move |evt| timer_minutes.set(evt.value()),
                        }
                    }
                    label { "What it is for"
                        input {
                            value: "{timer_label}",
                            oninput: move |evt| timer_label.set(evt.value()),
                        }
                    }
                    button {
                        class: "btn-quiet",
                        r#type: "button",
                        onclick: move |_| {
                            if let Ok(minutes) = timer_minutes().parse::<f64>() {
                                start_timer(&mut state, minutes * 60.0, timer_label());
                            }
                        },
                        "Start this timer"
                    }
                }
            }
            if show_ingredients() {
                div { class: "ingredients-panel",
                    if current.ingredients.is_empty() {
                        p { "No ingredients listed." }
                    } else {
                        ul { class: "compact-list",
                            for item in current.ingredients.iter() {
                                li { "{item.display_line()}" }
                            }
                        }
                    }
                }
            }
            div { class: "cook-nav",
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: index == 0,
                    onclick: move |_| step.set(step().saturating_sub(1)),
                    "Previous"
                }
                if !steps.is_empty() && index + 1 >= steps.len() {
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            spawn(async move {
                                match api::send_json::<RecipeWrap, _>(
                                    "POST",
                                    &format!("/api/recipes/{id}/cooked"),
                                    &serde_json::json!({}),
                                ).await {
                                    Ok(data) => {
                                        recipe.set(Some(data.recipe));
                                        state.flash.set("Marked as cooked today.".into());
                                    }
                                    Err(err) => error.set(err.message),
                                }
                            });
                        },
                        "We cooked this"
                    }
                } else {
                    button {
                        r#type: "button",
                        disabled: steps.is_empty() || index + 1 >= steps.len(),
                        onclick: move |_| step.set(step() + 1),
                        "Next"
                    }
                }
            }
        }
    }
}

#[component]
pub fn Admin() -> Element {
    rsx! { AdminBody { section: String::new() } }
}

#[component]
pub fn AdminSection(section: String) -> Element {
    rsx! { AdminBody { section } }
}

fn admin_section_title(section: &str) -> &'static str {
    match section {
        "people" => "People",
        "invites" => "Invites",
        "units" => "Family units",
        "categories" => "Categories",
        "reader" => "Recipe reader",
        "backup" => "Backup",
        "failures" => "Import failures",
        _ => "Admin",
    }
}

#[component]
fn AdminBody(section: String) -> Element {
    let mut state = use_context::<AppState>();
    let mut users = use_signal(Vec::<saveadish_ui::models::ManagedUser>::new);
    let mut orgs = use_signal(Vec::<saveadish_ui::models::Org>::new);
    let mut org_name = use_signal(String::new);
    let mut org_id = use_signal(|| 0i64);
    let mut reset_password = use_signal(String::new);
    let mut settings = use_signal(|| None::<Settings>);
    let mut imports = use_signal(Vec::<saveadish_ui::models::ImportJob>::new);
    let mut invite = use_signal(|| None::<InviteCreated>);
    let mut setup_user = use_signal(|| None::<i64>);
    let mut setup_busy = use_signal(|| None::<i64>);
    let mut setup_error = use_signal(String::new);
    let mut open_person = use_signal(|| None::<i64>);
    let mut invite_name = use_signal(String::new);
    let mut invite_username = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut display_name = use_signal(String::new);
    let mut username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut role = use_signal(|| "member".to_string());
    let mut provider = use_signal(|| "gemini".to_string());
    let mut gemini_model = use_signal(|| "gemini-3.8-flash".to_string());
    let mut gemini_key = use_signal(String::new);
    let mut openai_model = use_signal(String::new);
    let mut openai_key = use_signal(String::new);
    let mut anthropic_model = use_signal(String::new);
    let mut anthropic_key = use_signal(String::new);
    let mut local_url = use_signal(String::new);
    let mut local_model = use_signal(String::new);
    let mut custom_url = use_signal(String::new);
    let mut custom_model = use_signal(String::new);
    let mut custom_key = use_signal(String::new);
    let mut public_url = use_signal(String::new);
    let mut instagram_cookies = use_signal(String::new);

    use_future(move || async move {
        if !state.can_manage() {
            return;
        }
        match api::get::<UserList>("/api/users").await {
            Ok(data) => {
                if org_id() == 0 {
                    if let Some(first) = data.orgs.first() {
                        org_id.set(first.id);
                    }
                }
                orgs.set(data.orgs);
                users.set(data.users);
            }
            Err(err) => {
                if !handle_unauth(&err, state) {
                    error.set(err.message);
                }
                return;
            }
        }
        if state.is_admin() {
        match api::get::<Settings>("/api/settings").await {
            Ok(data) => {
                provider.set(if data.reader.provider.is_empty() { "gemini".into() } else { data.reader.provider.clone() });
                if !data.reader.gemini_model.is_empty() {
                    gemini_model.set(data.reader.gemini_model.clone());
                }
                openai_model.set(data.reader.openai_model.clone());
                anthropic_model.set(data.reader.anthropic_model.clone());
                local_url.set(data.reader.local_url.clone());
                local_model.set(data.reader.local_model.clone());
                custom_url.set(data.reader.custom_url.clone());
                custom_model.set(data.reader.custom_model.clone());
                public_url.set(data.public_url.clone());
                settings.set(Some(data));
            }
            Err(err) => error.set(err.message),
        }
        }
        if state.is_admin() {
            if let Ok(data) = api::get::<ImportList>("/api/imports").await {
                imports.set(data.imports);
            }
        }
    });

    if !state.can_manage() {
        return rsx! {
            h1 { "Admin" }
            p { class: "error", "Only a family admin can open this screen." }
        };
    }

    let flash = state.flash.read().clone();
    let failed = imports
        .read()
        .iter()
        .filter(|item| item.status == "failed")
        .cloned()
        .collect::<Vec<_>>();
    let reader_ready = settings.read().as_ref().map(|item| item.reader.ready).unwrap_or(false);
    let gemini_set = settings.read().as_ref().map(|item| item.reader.gemini_key_set).unwrap_or(false);
    let openai_set = settings.read().as_ref().map(|item| item.reader.openai_key_set).unwrap_or(false);
    let anthropic_set = settings.read().as_ref().map(|item| item.reader.anthropic_key_set).unwrap_or(false);
    let custom_set = settings.read().as_ref().map(|item| item.reader.custom_key_set).unwrap_or(false);
    let cookies_set = settings.read().as_ref().map(|item| item.instagram_cookies_set).unwrap_or(false);

    let known = matches!(
        section.as_str(),
        "people" | "invites" | "units" | "categories" | "reader" | "backup" | "failures"
    );
    let show_menu = section.is_empty() || !known;
    let server_admin = state.is_admin();
    let failure_note = if failed.is_empty() {
        "None right now".to_string()
    } else {
        format!("{} waiting", failed.len())
    };

    rsx! {
        if show_menu {
            h1 { "Admin" }
            p { class: "help", "Choose what you need." }
        } else {
            p { class: "admin-back",
                Link { to: Route::Admin {}, "Admin" }
            }
            h1 { "{admin_section_title(&section)}" }
        }
        if !flash.is_empty() { p { class: "ok", "{flash}" } }
        if !error.read().is_empty() { p { class: "error", role: "alert", "{error}" } }
        if show_menu {
            nav { class: "admin-menu", aria_label: "Admin",
                Link { to: Route::AdminSection { section: "people".into() },
                    strong { "People" }
                    span { "Logins, passwords, and setup links" }
                }
                Link { to: Route::AdminSection { section: "invites".into() },
                    strong { "Invites" }
                    span { "One-time links for someone new" }
                }
                Link { to: Route::AdminSection { section: "units".into() },
                    strong { "Family units" }
                    span { "Units and meals a day" }
                }
                Link { to: Route::AdminSection { section: "categories".into() },
                    strong { "Categories" }
                    span { "Meals, sides, desserts, and the rest" }
                }
                if server_admin {
                    Link { to: Route::AdminSection { section: "reader".into() },
                        strong { "Recipe reader" }
                        span { "How hard imports get cleaned up" }
                    }
                    Link { to: Route::AdminSection { section: "backup".into() },
                        strong { "Backup" }
                        span { "Download the book" }
                    }
                    Link { to: Route::AdminSection { section: "failures".into() },
                        strong { "Import failures" }
                        span { "{failure_note}" }
                    }
                }
            }
        }
        if section == "units" {
        section { class: "admin-block",
            p { class: "help", "Each unit keeps its own recipes and week." }
            if orgs.read().is_empty() {
                p { class: "status", "Loading family units…" }
            } else {
                ul { class: "people-list",
                    for org in orgs() {
                        li {
                            strong { "{org.name}" }
                            label { "Meals a day"
                                select {
                                    value: "{org.meals_per_day.max(1)}",
                                    onchange: {
                                        let org_id = org.id;
                                        move |evt| {
                                            let count = evt.value().parse::<i64>().unwrap_or(1);
                                            spawn(async move {
                                                match api::send_json::<serde_json::Value, _>(
                                                    "PUT",
                                                    &format!("/api/orgs/{org_id}"),
                                                    &serde_json::json!({ "meals_per_day": count }),
                                                ).await {
                                                    Ok(_) => {
                                                        let mut next = orgs();
                                                        if let Some(org) = next.iter_mut().find(|item| item.id == org_id) {
                                                            org.meals_per_day = count;
                                                        }
                                                        orgs.set(next);
                                                        state.flash.set("Meals a day saved.".into());
                                                        if let Ok(data) = api::get::<UserList>("/api/users").await {
                                                            orgs.set(data.orgs);
                                                            users.set(data.users);
                                                        }
                                                    }
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                    option { value: "1", "1 meal" }
                                    option { value: "2", "2 meals" }
                                    option { value: "3", "3 meals" }
                                    option { value: "4", "4 meals" }
                                }
                            }
                        }
                    }
                }
            }
            if state.is_admin() {
                form {
                    class: "stack",
                    onsubmit: move |evt| {
                        evt.prevent_default();
                        spawn(async move {
                            match api::send_json::<serde_json::Value, _>(
                                "POST",
                                "/api/orgs",
                                &serde_json::json!({ "name": org_name() }),
                            ).await {
                                Ok(_) => {
                                    state.flash.set("Family unit added.".into());
                                    org_name.set(String::new());
                                    if let Ok(data) = api::get::<UserList>("/api/users").await {
                                        orgs.set(data.orgs);
                                        users.set(data.users);
                                    }
                                }
                                Err(err) => error.set(err.message),
                            }
                        });
                    },
                    label { "New family unit"
                        input { value: "{org_name}", required: true, oninput: move |evt| org_name.set(evt.value()) }
                    }
                    button { r#type: "submit", "Add family unit" }
                }
            }
        }
        }
        if section == "categories" {
            CategoryAdmin { error }
        }
        if section == "people" {
        section { class: "admin-block",
            if users.read().is_empty() {
                p { class: "status", "Loading people…" }
            } else {
                ul { class: "people-list",
                    for user in users() {
                        li { class: "person-row",
                            button {
                                class: "person-toggle",
                                r#type: "button",
                                aria_expanded: if open_person() == Some(user.id) || setup_user() == Some(user.id) { "true" } else { "false" },
                                onclick: {
                                    let user_id = user.id;
                                    move |_| {
                                        if open_person() == Some(user_id) {
                                            open_person.set(None);
                                        } else {
                                            open_person.set(Some(user_id));
                                        }
                                    }
                                },
                                strong { "{user.display_name}" }
                                span { class: "help",
                                    "{user.username}"
                                    if user.disabled { " · turned off" }
                                    if user.role == "admin" { " · server admin" }
                                }
                            }
                            if open_person() == Some(user.id) || setup_user() == Some(user.id) {
                            p { class: "help",
                                "{user.orgs.iter().map(|org| org.name.clone()).collect::<Vec<_>>().join(\", \")}"
                            }
                            div { class: "row",
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    onclick: {
                                        let user_id = user.id;
                                        let disabled = user.disabled;
                                        move |_| {
                                            spawn(async move {
                                                match api::send_json::<serde_json::Value, _>(
                                                    "PUT",
                                                    &format!("/api/users/{user_id}"),
                                                    &serde_json::json!({ "disabled": !disabled }),
                                                ).await {
                                                    Ok(_) => {
                                                        if let Ok(data) = api::get::<UserList>("/api/users").await {
                                                            users.set(data.users);
                                                        }
                                                    }
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                    if user.disabled { "Turn on" } else { "Turn off" }
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    onclick: {
                                        let user_id = user.id;
                                        move |_| {
                                            let password = reset_password();
                                            spawn(async move {
                                                match api::send_json::<serde_json::Value, _>(
                                                    "PUT",
                                                    &format!("/api/users/{user_id}"),
                                                    &serde_json::json!({ "password": password }),
                                                ).await {
                                                    Ok(_) => state.flash.set("Password updated.".into()),
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                    "Set password"
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    disabled: setup_busy() == Some(user.id),
                                    onclick: {
                                        let user_id = user.id;
                                        move |_| {
                                            setup_busy.set(Some(user_id));
                                            setup_error.set(String::new());
                                            spawn(async move {
                                                match api::send_json::<InviteCreated, _>(
                                                    "POST",
                                                    "/api/invites",
                                                    &serde_json::json!({ "user_id": user_id }),
                                                ).await {
                                                    Ok(data) => {
                                                        invite.set(Some(data));
                                                        setup_user.set(Some(user_id));
                                                        setup_busy.set(None);
                                                        state.flash.set("One-time setup link created. Copy it and send it. It works once.".into());
                                                        let mut eval = dioxus::document::eval(&format!(
                                                            "requestAnimationFrame(() => document.getElementById('setup-link-{user_id}')?.scrollIntoView({{behavior:'smooth', block:'center'}})); dioxus.send(true);"
                                                        ));
                                                        let _ = eval.recv::<bool>().await;
                                                    }
                                                    Err(err) => {
                                                        setup_busy.set(None);
                                                        setup_user.set(Some(user_id));
                                                        setup_error.set(err.message.clone());
                                                        error.set(err.message);
                                                    }
                                                }
                                            });
                                        }
                                    },
                                    if setup_busy() == Some(user.id) { "Making link…" } else { "Send setup link" }
                                }
                            }
                            if setup_user() == Some(user.id) {
                                if !setup_error.read().is_empty() {
                                    p { class: "error", role: "alert", "{setup_error}" }
                                } else if let Some(created) = invite() {
                                    div { class: "invite-box setup-link-box", id: "setup-link-{user.id}",
                                        p { "One-time setup link for {user.display_name}" }
                                        p { class: "invite-link", "{created.link}" }
                                        p { class: "help", "Send this link. They enter a password, and they are in. After that the link stops working." }
                                        button {
                                            class: "btn-quiet",
                                            r#type: "button",
                                            onclick: {
                                                let link = created.link.clone();
                                                move |_| {
                                                    let link = link.clone();
                                                    spawn(async move {
                                                        if api::copy_text(&link).await {
                                                            state.flash.set("Setup link copied.".into());
                                                        } else {
                                                            state.flash.set("Copy the setup link from the screen.".into());
                                                        }
                                                    });
                                                }
                                            },
                                            "Copy setup link"
                                        }
                                    }
                                }
                            }
                            }
                        }
                    }
                }
            }
            if open_person().is_some() {
                label { "Password for Set password"
                    input { r#type: "password", value: "{reset_password}", minlength: "8", oninput: move |evt| reset_password.set(evt.value()) }
                }
            }
            details { class: "admin-fold",
                summary { "Add a person" }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        match api::send_json::<serde_json::Value, _>(
                            "POST",
                            "/api/users",
                            &serde_json::json!({
                                "username": username(),
                                "display_name": display_name(),
                                "password": password(),
                                "role": role(),
                                "org_id": org_id(),
                                "org_role": "member",
                            }),
                        ).await {
                            Ok(_) => {
                                state.flash.set("Person added.".into());
                                display_name.set(String::new());
                                username.set(String::new());
                                password.set(String::new());
                                if let Ok(data) = api::get::<UserList>("/api/users").await {
                                    users.set(data.users);
                                    orgs.set(data.orgs);
                                }
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                label { "Name" input { value: "{display_name}", required: true, oninput: move |evt| display_name.set(evt.value()) } }
                label { "Username" input { value: "{username}", required: true, oninput: move |evt| username.set(evt.value()) } }
                label { "Password" input { r#type: "password", value: "{password}", required: true, minlength: "8", oninput: move |evt| password.set(evt.value()) } }
                label { "Family unit"
                    select {
                        onchange: move |evt| org_id.set(evt.value().parse().unwrap_or(0)),
                        for org in orgs() {
                            option { value: "{org.id}", selected: org.id == org_id(), "{org.name}" }
                        }
                    }
                }
                if state.is_admin() {
                    label { "Server role"
                        select {
                            value: "{role}",
                            onchange: move |evt| role.set(evt.value()),
                            option { value: "member", "Member" }
                            option { value: "admin", "Server admin" }
                        }
                    }
                }
                button { r#type: "submit", "Add person" }
            }
            }
        }
        }
        if section == "invites" {
        section { class: "admin-block",
            p { class: "help", "Make a one-time link on this server's address. The person opens it, enters a password, and they are in. After that the link stops working." }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        match api::send_json::<InviteCreated, _>(
                            "POST",
                            "/api/invites",
                            &serde_json::json!({
                                "display_name": invite_name(),
                                "username": invite_username(),
                            }),
                        ).await {
                            Ok(data) => {
                                invite.set(Some(data));
                                setup_user.set(None);
                                setup_error.set(String::new());
                                invite_name.set(String::new());
                                invite_username.set(String::new());
                                state.flash.set("One-time invite created.".into());
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                label { "Their name"
                    input { value: "{invite_name}", required: true, oninput: move |evt| invite_name.set(evt.value()) }
                }
                label { "Username"
                    input { value: "{invite_username}", required: true, oninput: move |evt| invite_username.set(evt.value()) }
                }
                button { r#type: "submit", "Create invite" }
            }
            if let Some(created) = invite() {
                div { class: "invite-box", style: "margin-top:1rem",
                    p { "One-time link" }
                    p { class: "invite-link", "{created.link}" }
                    p { "Server address" }
                    p { class: "server-address", "{created.server}" }
                    button {
                        class: "btn-quiet",
                        r#type: "button",
                        onclick: {
                            let link = created.link.clone();
                            move |_| {
                                let link = link.clone();
                                spawn(async move {
                                    if api::copy_text(&link).await {
                                        state.flash.set("Invite link copied.".into());
                                    } else {
                                        state.flash.set("Copy the invite link from the screen.".into());
                                    }
                                });
                            }
                        },
                        "Copy invite link"
                    }
                }
            }
        }
        }
        if section == "reader" && state.is_admin() {
        section { class: "admin-block",
            if settings.read().is_none() {
                p { class: "status", "Loading settings…" }
            } else {
                form {
                    class: "stack",
                    onsubmit: move |evt| {
                        evt.prevent_default();
                        spawn(async move {
                            let mut body = serde_json::json!({
                                "ai_provider": provider(),
                                "gemini_model": gemini_model(),
                                "openai_model": openai_model(),
                                "anthropic_model": anthropic_model(),
                                "local_url": local_url(),
                                "local_model": local_model(),
                                "custom_url": custom_url(),
                                "custom_model": custom_model(),
                                "public_url": public_url(),
                            });
                            if !gemini_key().is_empty() { body["gemini_key"] = gemini_key().into(); }
                            if !openai_key().is_empty() { body["openai_key"] = openai_key().into(); }
                            if !anthropic_key().is_empty() { body["anthropic_key"] = anthropic_key().into(); }
                            if !custom_key().is_empty() { body["custom_key"] = custom_key().into(); }
                            if !instagram_cookies().is_empty() { body["instagram_cookies"] = instagram_cookies().into(); }
                            match api::send_json::<Settings, _>("PUT", "/api/settings", &body).await {
                                Ok(data) => {
                                    settings.set(Some(data));
                                    gemini_key.set(String::new());
                                    openai_key.set(String::new());
                                    anthropic_key.set(String::new());
                                    custom_key.set(String::new());
                                    instagram_cookies.set(String::new());
                                    state.flash.set("Reader settings saved.".into());
                                }
                                Err(err) => error.set(err.message),
                            }
                        });
                    },
                    div { class: "choice", role: "radiogroup", aria_label: "Recipe reader",
                        for (value, label) in [
                            ("gemini", "Google Gemini (preferred reader)"),
                            ("local", "Local model"),
                            ("openai", "OpenAI"),
                            ("anthropic", "Anthropic"),
                            ("custom", "Custom address"),
                            ("none", "None"),
                        ] {
                            label {
                                input {
                                    r#type: "radio",
                                    name: "ai_provider",
                                    checked: provider() == value,
                                    onchange: move |_| provider.set(value.to_string()),
                                }
                                "{label}"
                            }
                        }
                    }
                    p { class: "help",
                        if reader_ready { "The reader is ready." } else { "The reader is not ready yet. Imports can still be typed in on the review screen." }
                    }
                    if provider() == "gemini" {
                        label { "Gemini model" input { value: "{gemini_model}", oninput: move |evt| gemini_model.set(evt.value()) } }
                        label { "Gemini key" input { r#type: "password", value: "{gemini_key}", autocomplete: "off", placeholder: if gemini_set { "Saved. Leave blank to keep it." } else { "Paste the key" }, oninput: move |evt| gemini_key.set(evt.value()) } }
                    }
                    if provider() == "openai" {
                        label { "OpenAI model" input { value: "{openai_model}", oninput: move |evt| openai_model.set(evt.value()) } }
                        label { "OpenAI key" input { r#type: "password", value: "{openai_key}", autocomplete: "off", placeholder: if openai_set { "Saved. Leave blank to keep it." } else { "Paste the key" }, oninput: move |evt| openai_key.set(evt.value()) } }
                    }
                    if provider() == "anthropic" {
                        label { "Anthropic model" input { value: "{anthropic_model}", oninput: move |evt| anthropic_model.set(evt.value()) } }
                        label { "Anthropic key" input { r#type: "password", value: "{anthropic_key}", autocomplete: "off", placeholder: if anthropic_set { "Saved. Leave blank to keep it." } else { "Paste the key" }, oninput: move |evt| anthropic_key.set(evt.value()) } }
                    }
                    if provider() == "local" {
                        label { "Local model address" input { value: "{local_url}", oninput: move |evt| local_url.set(evt.value()) } }
                        label { "Local model name" input { value: "{local_model}", oninput: move |evt| local_model.set(evt.value()) } }
                    }
                    if provider() == "custom" {
                        label { "Custom address" input { value: "{custom_url}", oninput: move |evt| custom_url.set(evt.value()) } }
                        label { "Custom model name" input { value: "{custom_model}", oninput: move |evt| custom_model.set(evt.value()) } }
                        label { "Custom key" input { r#type: "password", value: "{custom_key}", autocomplete: "off", placeholder: if custom_set { "Saved. Leave blank to keep it." } else { "Paste the key" }, oninput: move |evt| custom_key.set(evt.value()) } }
                    }
                    label { "Public server address" input { value: "{public_url}", inputmode: "url", oninput: move |evt| public_url.set(evt.value()) } }
                    label { "Instagram cookies, optional"
                        textarea {
                            value: "{instagram_cookies}",
                            placeholder: if cookies_set { "Saved. Leave blank to keep them." } else { "Optional" },
                            oninput: move |evt| instagram_cookies.set(evt.value()),
                        }
                    }
                    button { r#type: "submit", "Save reader settings" }
                }
            }
        }
        }
        if section == "backup" && state.is_admin() {
        section { class: "admin-block",
            div { class: "row",
                button {
                    r#type: "button",
                    onclick: move |_| {
                        spawn(async move {
                            if let Err(err) = api::download("/api/backup.zip", "saveadish-backup.zip").await {
                                error.set(err.message);
                            }
                        });
                    },
                    "Download backup"
                }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    onclick: move |_| {
                        spawn(async move {
                            if let Err(err) = api::download("/api/export.json", "saveadish.json").await {
                                error.set(err.message);
                            }
                        });
                    },
                    "Export recipes"
                }
            }
        }
        }
        if section == "failures" && state.is_admin() {
        section { class: "admin-block",
            if failed.is_empty() {
                p { class: "help", "No failed imports right now." }
            } else {
                ul {
                    for item in failed {
                        li {
                            Link { to: Route::ImportReview { id: item.id.clone() },
                                "{item.display_name} · {item.kind}"
                            }
                            ": {item.error}"
                        }
                    }
                }
            }
        }
        }
    }
}

#[component]
fn CategoryAdmin(mut error: Signal<String>) -> Element {
    let mut state = use_context::<AppState>();
    let mut categories = use_signal(Vec::<Category>::new);
    let mut orgs = use_signal(Vec::<saveadish_ui::models::Org>::new);
    let mut org_id = use_signal(|| 0i64);
    let mut name = use_signal(String::new);
    let mut meal_plan = use_signal(|| false);

    let reload = move || {
        spawn(async move {
            if let Ok(data) = api::get::<UserList>("/api/users").await {
                if org_id() == 0 {
                    if let Some(first) = data.orgs.first() {
                        org_id.set(first.id);
                    }
                }
                orgs.set(data.orgs);
            }
            match api::get::<CategoryList>("/api/categories").await {
                Ok(data) => categories.set(data.categories),
                Err(err) => {
                    if !handle_unauth(&err, state) {
                        error.set(err.message);
                    }
                }
            }
        });
    };

    use_future(move || async move {
        reload();
    });

    let visible = categories()
        .into_iter()
        .filter(|item| org_id() == 0 || item.org_id == org_id())
        .collect::<Vec<_>>();

    rsx! {
        section { class: "admin-block",
            p { class: "help", "Turn on meal planning only for categories that belong on the week." }
            if orgs.read().len() > 1 {
                label { "Family unit"
                    select {
                        value: "{org_id}",
                        onchange: move |evt| org_id.set(evt.value().parse().unwrap_or(0)),
                        for org in orgs() {
                            option { value: "{org.id}", "{org.name}" }
                        }
                    }
                }
            }
            if visible.is_empty() {
                p { class: "status", "Loading categories…" }
            } else {
                ul { class: "people-list",
                    for category in visible {
                        li { class: "category-row",
                            strong { "{category.name}" }
                            label { class: "check",
                                input {
                                    r#type: "checkbox",
                                    checked: category.meal_plan,
                                    onchange: {
                                        let category_id = category.id;
                                        let next = !category.meal_plan;
                                        move |_| {
                                            spawn(async move {
                                                match api::send_json::<saveadish_ui::models::CategoryWrap, _>(
                                                    "PUT",
                                                    &format!("/api/categories/{category_id}"),
                                                    &serde_json::json!({ "meal_plan": next }),
                                                ).await {
                                                    Ok(_) => {
                                                        state.flash.set("Category saved.".into());
                                                        reload();
                                                    }
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                }
                                span { "Use for meal planning" }
                            }
                            div { class: "row",
                                input {
                                    value: "{category.name}",
                                    aria_label: "Rename {category.name}",
                                    onchange: {
                                        let category_id = category.id;
                                        move |evt: Event<FormData>| {
                                            let next = evt.value();
                                            spawn(async move {
                                                match api::send_json::<saveadish_ui::models::CategoryWrap, _>(
                                                    "PUT",
                                                    &format!("/api/categories/{category_id}"),
                                                    &serde_json::json!({ "name": next }),
                                                ).await {
                                                    Ok(_) => {
                                                        state.flash.set("Category renamed.".into());
                                                        reload();
                                                    }
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                }
                                button {
                                    class: "btn-quiet",
                                    r#type: "button",
                                    onclick: {
                                        let category_id = category.id;
                                        move |_| {
                                            spawn(async move {
                                                match api::delete(&format!("/api/categories/{category_id}")).await {
                                                    Ok(()) => {
                                                        state.flash.set("Category removed.".into());
                                                        reload();
                                                    }
                                                    Err(err) => error.set(err.message),
                                                }
                                            });
                                        }
                                    },
                                    "Remove"
                                }
                            }
                        }
                    }
                }
            }
            form {
                class: "stack",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    spawn(async move {
                        match api::send_json::<saveadish_ui::models::CategoryWrap, _>(
                            "POST",
                            "/api/categories",
                            &serde_json::json!({
                                "org_id": org_id(),
                                "name": name(),
                                "meal_plan": meal_plan(),
                            }),
                        ).await {
                            Ok(_) => {
                                state.flash.set("Category added.".into());
                                name.set(String::new());
                                meal_plan.set(false);
                                reload();
                            }
                            Err(err) => error.set(err.message),
                        }
                    });
                },
                label { "New category"
                    input {
                        value: "{name}",
                        required: true,
                        oninput: move |evt| name.set(evt.value()),
                    }
                }
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: meal_plan(),
                        onchange: move |_| meal_plan.set(!meal_plan()),
                    }
                    span { "Use for meal planning" }
                }
                button { r#type: "submit", "Add category" }
            }
        }
    }
}
