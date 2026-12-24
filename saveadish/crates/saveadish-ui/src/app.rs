use crate::api;
use crate::pages::*;
use crate::state::AppState;
use dioxus::prelude::*;
use saveadish_ui::models::{format_remain, AuthResponse, CookTimer, SetupStatus, UserWrap};

const CSS: Asset = asset!("/assets/app.css");
const MARK: Asset = asset!("/assets/mark.svg");
const FONT: Asset = asset!("/assets/fonts/AtkinsonHyperlegibleNext-Variable.ttf");

pub fn launch() {
    dioxus::launch(App);
}

#[derive(Clone, Routable, Debug, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        Home {},
        #[route("/signin")]
        SignIn {},
        #[route("/setup")]
        Setup {},
        #[route("/invite/:token")]
        Invite { token: String },
        #[route("/add")]
        Add {},
        #[route("/plan")]
        Plan {},
        #[route("/list")]
        Grocery {},
        #[route("/admin")]
        Admin {},
        #[route("/admin/:section")]
        AdminSection { section: String },
        #[route("/imports/:id")]
        ImportReview { id: String },
        #[route("/recipes/:id")]
        RecipePage { id: i64 },
        #[route("/recipes/:id/edit")]
        EditRecipe { id: i64 },
        #[route("/recipes/:id/cook")]
        Cook { id: i64 },
        #[route("/:..route")]
        NotFound { route: Vec<String> },
}

#[component]
fn App() -> Element {
    use_context_provider(AppState::new);
    rsx! {
        document::Link { rel: "stylesheet", href: CSS }
        document::Link { rel: "icon", href: MARK }
        document::Link { rel: "preload", href: FONT, r#as: "font", r#type: "font/ttf", crossorigin: "anonymous" }
        document::Title { "Saveadish" }
        Router::<Route> {}
    }
}

#[component]
fn Shell() -> Element {
    let mut state = use_context::<AppState>();
    let route = use_route::<Route>();
    let nav = navigator();

    use_future(move || async move {
        boot(state).await;
        spawn_timer_loop(state);
    });

    let route_for_auth = route.clone();
    use_effect(move || {
        if !*state.booted.read() {
            return;
        }
        if !state.boot_error.read().is_empty() {
            return;
        }
        let current = route_for_auth.clone();
        let open_link = matches!(current, Route::Invite { .. });
        if open_link {
            return;
        }
        if *state.setup_needed.read() && state.user.read().is_none() {
            if !matches!(current, Route::Setup {}) {
                nav.replace(Route::Setup {});
            }
            return;
        }
        if state.user.read().is_none() {
            if !matches!(current, Route::SignIn {}) {
                nav.replace(Route::SignIn {});
            }
            return;
        }
        if matches!(current, Route::SignIn {} | Route::Setup {}) {
            nav.replace(Route::Home {});
        }
    });

    let cook = matches!(route, Route::Cook { .. });
    let signed_in = state.signed_in();
    let admin = state.can_manage();
    let display_name = state
        .user
        .read()
        .as_ref()
        .map(|user| user.display_name.clone())
        .unwrap_or_default();

    let route_for_wake = route.clone();
    use_effect(move || {
        let on_cook = matches!(route_for_wake, Route::Cook { .. });
        let keep = *state.keep_screen_on.read();
        spawn(async move {
            if on_cook && keep {
                match api::request_wake_lock().await {
                    Ok(()) => state.wake_note.set(
                        "The screen will stay on until you turn this off or leave cook mode.".into(),
                    ),
                    Err(message) => {
                        state.keep_screen_on.set(false);
                        state.wake_note.set(message);
                    }
                }
            } else {
                api::release_wake_lock().await;
                if !on_cook {
                    if *state.keep_screen_on.peek() {
                        state.keep_screen_on.set(false);
                    }
                    if !state.wake_note.peek().is_empty() {
                        state.wake_note.set(String::new());
                    }
                }
            }
        });
    });

    rsx! {
        div { class: "shell",
            header { class: "top",
                Link { class: "brand", to: Route::Home {}, aria_label: "Saveadish",
                    img { src: "/mark.svg", width: "32", height: "32", alt: "" }
                    span { class: "brand-name", "Saveadish" }
                }
                if !signed_in && in_saveadish_app() {
                    a { class: "btn btn-quiet", href: "saveadish://change-server", "Change server" }
                }
                if signed_in {
                    p { class: "who", "{display_name}" }
                    nav { class: "top-actions", aria_label: "Main",
                        span { class: "desktop-nav",
                            Link { class: "btn btn-quiet", to: Route::Home {}, "Recipes" }
                            Link { class: "btn btn-quiet", to: Route::Plan {}, "This week" }
                            Link { class: "btn btn-quiet", to: Route::Grocery {}, "List" }
                            Link { class: "btn", to: Route::Add {}, "Add recipe" }
                            if admin {
                                Link { class: "btn btn-quiet", to: Route::Admin {}, "Admin" }
                            }
                        }
                        if in_saveadish_app() {
                            a { class: "btn btn-quiet", href: "saveadish://change-server", "Change server" }
                        }
                        button {
                            class: "btn btn-quiet sign-out",
                            r#type: "button",
                            onclick: move |_| {
                                spawn(async move {
                                    let _ = api::post_empty::<serde_json::Value>("/api/logout").await;
                                    api::set_token("");
                                    state.user.set(None);
                                    navigator().replace(Route::SignIn {});
                                });
                            },
                            "Sign out"
                        }
                    }
                }
            }
            main { id: "main", class: if cook { "cook-main" } else { "" }, tabindex: "-1",
                TimerStrip {}
                if !*state.booted.read() {
                    p { class: "status", "Loading Saveadish…" }
                } else if !state.boot_error.read().is_empty() {
                    h1 { "Saveadish" }
                    p { class: "error", role: "alert", "{state.boot_error}" }
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            spawn(async move { boot(state).await; });
                        },
                        "Try again"
                    }
                } else {
                    Outlet::<Route> {}
                }
            }
            if signed_in && !cook {
                nav { class: "dock", aria_label: "Main",
                    Link { to: Route::Home {}, "Recipes" }
                    Link { to: Route::Plan {}, "Week" }
                    Link { to: Route::Grocery {}, "List" }
                    Link { to: Route::Add {}, "Add" }
                    Link { to: Route::Admin {}, "Admin" }
                }
            }
        }
    }
}

#[component]
fn TimerStrip() -> Element {
    let mut state = use_context::<AppState>();
    let timers = state.timers.read().clone();
    if timers.is_empty() {
        return rsx! {};
    }
    let now = api::now_ms();
    rsx! {
        div { class: "timer-strip", role: "status",
            for timer in timers {
                {
                    let left = timer.ends_at - now;
                    let done = left <= 0.0;
                    let id = timer.id.clone();
                    rsx! {
                        div { class: if done { "timer-chip done" } else { "timer-chip" },
                            strong { if done { "Done" } else { "{format_remain(left)}" } }
                            span { "{timer.label}" }
                            button {
                                class: "btn-quiet",
                                r#type: "button",
                                onclick: move |_| {
                                    state.timers.write().retain(|item| item.id != id);
                                    api::save_timers(&state.timers.read());
                                },
                                if done { "Clear" } else { "Stop" }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn start_timer(state: &mut AppState, seconds: f64, label: String) {
    if seconds <= 0.0 {
        return;
    }
    api::ask_notification_permission();
    let timer = CookTimer {
        id: format!("{}-{}", api::now_ms(), label.len()),
        label,
        ends_at: api::now_ms() + seconds * 1000.0,
        rang: false,
    };
    state.timers.write().push(timer);
    api::save_timers(&state.timers.read());
}

async fn boot(mut state: AppState) {
    state.boot_error.set(String::new());
    match api::get::<SetupStatus>("/api/setup").await {
        Ok(setup) => state.setup_needed.set(setup.needed),
        Err(error) => {
            state.boot_error.set(error.message);
            state.booted.set(true);
            return;
        }
    }
    match api::get::<UserWrap>("/api/me").await {
        Ok(me) => {
            state.user.set(Some(me.user));
            state.orgs.set(me.orgs);
            state.setup_needed.set(false);
        }
        Err(error) if error.status == 401 => state.user.set(None),
        Err(error) => {
            state.boot_error.set(error.message);
        }
    }
    state.booted.set(true);
}

pub async fn after_auth(mut state: AppState, data: AuthResponse) {
    if !data.token.is_empty() {
        api::set_token(&data.token);
    }
    state.user.set(Some(data.user));
    if let Ok(me) = api::get::<saveadish_ui::models::UserWrap>("/api/me").await {
        state.user.set(Some(me.user));
        state.orgs.set(me.orgs);
    }
    state.setup_needed.set(false);
    navigator().replace(Route::Home {});
}

fn spawn_timer_loop(mut state: AppState) {
    spawn(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(500).await;
            let now = api::now_ms();
            let mut changed = false;
            {
                let mut timers = state.timers.write();
                for timer in timers.iter_mut() {
                    if !timer.rang && timer.ends_at <= now {
                        timer.rang = true;
                        api::ring_timer(&timer.label);
                        changed = true;
                    }
                }
                if changed {
                    api::save_timers(&timers);
                } else if timers.iter().any(|timer| timer.ends_at > now) {
                    drop(timers);
                    state.timers.write();
                }
            }
        }
    });
}

#[component]
fn NotFound(route: Vec<String>) -> Element {
    let _ = route;
    rsx! {
        h1 { "Page not found" }
        Link { class: "btn", to: Route::Home {}, "Back to recipes" }
    }
}
