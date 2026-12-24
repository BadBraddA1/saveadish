use dioxus::prelude::*;
use saveadish_core::{parse_step_line, Ingredient, Step};
use saveadish_ui::models::{Category, CategoryList, RecipeDraft};

#[component]
pub fn RecipeForm(
    draft: Signal<RecipeDraft>,
    error: Signal<String>,
    submit_label: String,
    cancel_to: Option<crate::app::Route>,
    on_save: EventHandler<RecipeDraft>,
) -> Element {
    let warnings = draft.read().warnings.clone();
    let photo_url = draft.read().photo_url.clone();
    let ingredients_len = draft.read().ingredients.len();
    let steps_len = draft.read().steps.len();
    let tags_text = draft.read().tags.join(", ");
    let mut categories = use_signal(Vec::<Category>::new);
    let state = use_context::<crate::state::AppState>();

    use_future(move || async move {
        if let Ok(data) = crate::api::get::<CategoryList>("/api/categories").await {
            let org_id = state.orgs.read().first().map(|org| org.id).unwrap_or(0);
            let mut next = data
                .categories
                .into_iter()
                .filter(|item| org_id == 0 || item.org_id == org_id)
                .collect::<Vec<_>>();
            next.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.name.cmp(&b.name)));
            if draft.read().category_ids.is_empty() {
                if let Some(meals) = next.iter().find(|item| item.name == "Meals") {
                    draft.write().category_ids = vec![meals.id];
                }
            }
            categories.set(next);
        }
    });

    rsx! {
        if !warnings.is_empty() {
            div { class: "warn",
                strong { "Check these before saving." }
                ul {
                    for warning in warnings {
                        li { "{warning}" }
                    }
                }
            }
        }
        if !photo_url.is_empty() {
            img { class: "photo", src: "{photo_url}", alt: "" }
        }
        form {
            class: "stack",
            onsubmit: move |evt| {
                evt.prevent_default();
                let mut next = draft.read().clone();
                next.prepare_for_save();
                on_save.call(next);
            },
            label { "Title"
                input {
                    value: "{draft.read().title}",
                    required: true,
                    autocomplete: "off",
                    oninput: move |evt| draft.write().title = evt.value(),
                }
            }
            div { class: "servings-pair",
                label { "Servings"
                    input {
                        r#type: "number",
                        min: "0",
                        step: "any",
                        inputmode: "decimal",
                        value: "{servings_count_text(&draft.read())}",
                        oninput: move |evt| {
                            let value = evt.value();
                            draft.write().servings_count = value.parse::<f64>().ok().filter(|n| *n > 0.0);
                        },
                    }
                }
                label { "Serving label"
                    input {
                        value: "{draft.read().servings_label}",
                        placeholder: "servings",
                        oninput: move |evt| draft.write().servings_label = evt.value(),
                    }
                }
            }
            div { class: "time-grid",
                label { "Prep"
                    input {
                        value: "{draft.read().prep_time}",
                        oninput: move |evt| draft.write().prep_time = evt.value(),
                    }
                }
                label { "Cook"
                    input {
                        value: "{draft.read().cook_time}",
                        oninput: move |evt| draft.write().cook_time = evt.value(),
                    }
                }
                label { "Total"
                    input {
                        value: "{draft.read().total_time}",
                        oninput: move |evt| draft.write().total_time = evt.value(),
                    }
                }
            }
            h2 { "Ingredients" }
            div { class: "ing-grid",
                for index in 0..ingredients_len {
                    IngredientRow { draft, index }
                }
            }
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| draft.write().ingredients.push(Ingredient::default()),
                "Add ingredient"
            }
            h2 { "Steps" }
            div { class: "step-grid",
                for index in 0..steps_len {
                    StepRow { draft, index }
                }
            }
            button {
                class: "btn-quiet",
                r#type: "button",
                onclick: move |_| draft.write().steps.push(Step::default()),
                "Add step"
            }
            h2 { "Categories" }
            p { class: "help", "Pick every category that fits. Desserts and appetizers stay out of Fill empty days unless that category is marked for meal planning." }
            if categories.read().is_empty() {
                p { class: "status", "Loading categories…" }
            } else {
                div { class: "category-picks",
                    for category in categories() {
                        {
                            let checked = draft.read().category_ids.contains(&category.id);
                            let category_id = category.id;
                            rsx! {
                                label { class: "check",
                                    input {
                                        r#type: "checkbox",
                                        checked,
                                        onchange: move |_| {
                                            let mut ids = draft.read().category_ids.clone();
                                            if ids.contains(&category_id) {
                                                ids.retain(|id| *id != category_id);
                                            } else {
                                                ids.push(category_id);
                                            }
                                            draft.write().category_ids = ids;
                                        },
                                    }
                                    span { "{category.name}" }
                                    if !category.meal_plan {
                                        span { class: "help", " · not a meal" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            label { "Tags, optional"
                input {
                    value: "{tags_text}",
                    placeholder: "optional",
                    oninput: move |evt| {
                        draft.write().tags = evt
                            .value()
                            .split([',', '\n'])
                            .map(|item| item.trim().to_string())
                            .filter(|item| !item.is_empty())
                            .collect();
                    },
                }
            }
            p { class: "help", "Tags are optional. You can save without them." }
            label { "Source name"
                input {
                    value: "{draft.read().source_name}",
                    oninput: move |evt| draft.write().source_name = evt.value(),
                }
            }
            label { "Source link"
                input {
                    value: "{draft.read().source_url}",
                    inputmode: "url",
                    oninput: move |evt| draft.write().source_url = evt.value(),
                }
            }
            label { "Notes"
                textarea {
                    value: "{draft.read().notes}",
                    oninput: move |evt| draft.write().notes = evt.value(),
                }
            }
            if !error.read().is_empty() {
                p { class: "error", role: "alert", "{error}" }
            }
            div { class: "row",
                button { r#type: "submit", "{submit_label}" }
                if let Some(route) = cancel_to {
                    Link { class: "btn btn-quiet", to: route, "Cancel" }
                }
            }
        }
    }
}

#[component]
fn IngredientRow(draft: Signal<RecipeDraft>, index: usize) -> Element {
    let ingredient = draft
        .read()
        .ingredients
        .get(index)
        .cloned()
        .unwrap_or_default();
    let last = draft.read().ingredients.len().saturating_sub(1);
    rsx! {
        article { class: "ing-card",
            div { class: "ing-fields",
                label { "Amount"
                    input {
                        value: "{ingredient.amount}",
                        oninput: move |evt| {
                            if let Some(item) = draft.write().ingredients.get_mut(index) {
                                item.amount = evt.value();
                            }
                        },
                    }
                }
                label { "Unit"
                    input {
                        value: "{ingredient.unit}",
                        placeholder: "oz, cup, Tbsp",
                        oninput: move |evt| {
                            if let Some(item) = draft.write().ingredients.get_mut(index) {
                                item.unit = evt.value();
                            }
                        },
                    }
                }
                label { class: "item-span", "Item"
                    input {
                        value: "{ingredient.item}",
                        oninput: move |evt| {
                            if let Some(item) = draft.write().ingredients.get_mut(index) {
                                item.item = evt.value();
                            }
                        },
                    }
                }
                label { class: "item-span", "Prep"
                    input {
                        value: "{ingredient.prep}",
                        placeholder: "chopped, drained",
                        oninput: move |evt| {
                            if let Some(item) = draft.write().ingredients.get_mut(index) {
                                item.prep = evt.value();
                            }
                        },
                    }
                }
            }
            label { class: "optional-flag",
                input {
                    r#type: "checkbox",
                    checked: ingredient.optional,
                    onchange: move |evt| {
                        if let Some(item) = draft.write().ingredients.get_mut(index) {
                            item.optional = evt.checked();
                        }
                    },
                }
                "Optional"
            }
            div { class: "row-actions",
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: index == 0,
                    onclick: move |_| move_item(&mut draft.write().ingredients, index, index.saturating_sub(1)),
                    "Up"
                }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: index >= last,
                    onclick: move |_| move_item(&mut draft.write().ingredients, index, index + 1),
                    "Down"
                }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    onclick: move |_| {
                        let mut draft = draft.write();
                        if draft.ingredients.len() > 1 {
                            draft.ingredients.remove(index);
                        } else {
                            draft.ingredients[0] = Ingredient::default();
                        }
                    },
                    "Remove"
                }
            }
        }
    }
}

#[component]
fn StepRow(draft: Signal<RecipeDraft>, index: usize) -> Element {
    let step = draft.read().steps.get(index).cloned().unwrap_or_default();
    let last = draft.read().steps.len().saturating_sub(1);
    let timer_text = step
        .timer_minutes
        .map(|value| {
            if (value - value.round()).abs() < 1e-9 {
                format!("{}", value.round() as i64)
            } else {
                format!("{value}")
            }
        })
        .unwrap_or_default();
    rsx! {
        article { class: "step-card",
            label { "Instruction"
                textarea {
                    value: "{step.text}",
                    oninput: move |evt| {
                        if let Some(item) = draft.write().steps.get_mut(index) {
                            item.text = evt.value();
                            if item.timer_minutes.is_none() {
                                item.timer_minutes = parse_step_line(&item.text).timer_minutes;
                            }
                        }
                    },
                }
            }
            label { "Timer minutes, optional"
                input {
                    r#type: "number",
                    min: "0",
                    step: "any",
                    inputmode: "decimal",
                    value: "{timer_text}",
                    oninput: move |evt| {
                        if let Some(item) = draft.write().steps.get_mut(index) {
                            let value = evt.value();
                            item.timer_minutes = value.parse::<f64>().ok().filter(|n| *n > 0.0);
                        }
                    },
                }
            }
            div { class: "row-actions",
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: index == 0,
                    onclick: move |_| move_item(&mut draft.write().steps, index, index.saturating_sub(1)),
                    "Up"
                }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    disabled: index >= last,
                    onclick: move |_| move_item(&mut draft.write().steps, index, index + 1),
                    "Down"
                }
                button {
                    class: "btn-quiet",
                    r#type: "button",
                    onclick: move |_| {
                        let mut draft = draft.write();
                        if draft.steps.len() > 1 {
                            draft.steps.remove(index);
                        } else {
                            draft.steps[0] = Step::default();
                        }
                    },
                    "Remove"
                }
            }
        }
    }
}

fn servings_count_text(draft: &RecipeDraft) -> String {
    match draft.servings_count {
        Some(count) if (count - count.round()).abs() < 1e-9 => format!("{}", count.round() as i64),
        Some(count) => format!("{count}"),
        None => String::new(),
    }
}

fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from == to || from >= items.len() || to >= items.len() {
        return;
    }
    items.swap(from, to);
}
