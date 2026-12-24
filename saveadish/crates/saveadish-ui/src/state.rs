use dioxus::prelude::*;
use saveadish_ui::models::{CookTimer, Org, User};

#[derive(Clone, Copy)]
pub struct AppState {
    pub booted: Signal<bool>,
    pub boot_error: Signal<String>,
    pub setup_needed: Signal<bool>,
    pub user: Signal<Option<User>>,
    pub orgs: Signal<Vec<Org>>,
    pub flash: Signal<String>,
    pub timers: Signal<Vec<CookTimer>>,
    pub keep_screen_on: Signal<bool>,
    pub wake_note: Signal<String>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            booted: Signal::new(false),
            boot_error: Signal::new(String::new()),
            setup_needed: Signal::new(false),
            user: Signal::new(None),
            orgs: Signal::new(Vec::new()),
            flash: Signal::new(String::new()),
            timers: Signal::new(crate::api::load_timers()),
            keep_screen_on: Signal::new(false),
            wake_note: Signal::new(String::new()),
        }
    }

    pub fn signed_in(&self) -> bool {
        self.user.read().is_some()
    }

    pub fn is_admin(&self) -> bool {
        self.user
            .read()
            .as_ref()
            .map(|user| user.is_admin())
            .unwrap_or(false)
    }

    pub fn can_manage(&self) -> bool {
        self.is_admin()
            || self
                .orgs
                .read()
                .iter()
                .any(|org| org.role == "admin")
    }
}
