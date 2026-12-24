use saveadish_core::{parse_ingredient_line, parse_servings_count, parse_step_line, Ingredient, Step};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct User {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub role: String,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Recipe {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub servings: String,
    #[serde(default)]
    pub servings_count: Option<f64>,
    #[serde(default)]
    pub servings_label: String,
    #[serde(default)]
    pub prep_time: String,
    #[serde(default)]
    pub cook_time: String,
    #[serde(default)]
    pub total_time: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub source_name: String,
    #[serde(default)]
    pub raw_import: String,
    #[serde(default)]
    pub photo_name: String,
    #[serde(default)]
    pub photo_url: String,
    #[serde(default, deserialize_with = "ingredients_from_json")]
    pub ingredients: Vec<Ingredient>,
    #[serde(default, deserialize_with = "steps_from_json")]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default = "default_true")]
    pub meal_plan: bool,
    #[serde(default)]
    pub last_cooked: String,
    #[serde(default)]
    pub days_since_cooked: Option<i64>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub share: RecipeShare,
    #[serde(default)]
    pub can_edit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RecipeShare {
    #[serde(default)]
    pub org_id: Option<i64>,
    #[serde(default)]
    pub org_name: String,
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub shared_org_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Org {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub meals_per_day: i64,
}

impl Recipe {
    pub fn serving_count(&self) -> Option<f64> {
        self.servings_count
            .filter(|value| *value > 0.0)
            .or_else(|| parse_servings_count(&self.servings))
    }

    pub fn serving_label(&self) -> String {
        if self.servings_label.trim().is_empty() {
            "servings".to_string()
        } else {
            self.servings_label.clone()
        }
    }

    pub fn to_draft(&self) -> RecipeDraft {
        RecipeDraft {
            title: self.title.clone(),
            servings: self.servings.clone(),
            servings_count: self.serving_count(),
            servings_label: self.serving_label(),
            prep_time: self.prep_time.clone(),
            cook_time: self.cook_time.clone(),
            total_time: self.total_time.clone(),
            notes: self.notes.clone(),
            source_url: self.source_url.clone(),
            source_name: self.source_name.clone(),
            raw_import: self.raw_import.clone(),
            photo_name: self.photo_name.clone(),
            photo_url: self.photo_url.clone(),
            ingredients: if self.ingredients.is_empty() {
                vec![Ingredient::default()]
            } else {
                self.ingredients.clone()
            },
            steps: if self.steps.is_empty() {
                vec![Step::default()]
            } else {
                self.steps.clone()
            },
            tags: self.tags.clone(),
            category_ids: self.categories.iter().map(|item| item.id).collect(),
            warnings: self.warnings.clone(),
            import_id: None,
        }
    }

    pub fn category_line(&self) -> String {
        self.categories
            .iter()
            .map(|item| item.name.clone())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Category {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub org_id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub meal_plan: bool,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CategoryList {
    #[serde(default)]
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CategoryWrap {
    pub category: Category,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RecipeDraft {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub servings: String,
    #[serde(default)]
    pub servings_count: Option<f64>,
    #[serde(default)]
    pub servings_label: String,
    #[serde(default)]
    pub prep_time: String,
    #[serde(default)]
    pub cook_time: String,
    #[serde(default)]
    pub total_time: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub source_name: String,
    #[serde(default)]
    pub raw_import: String,
    #[serde(default)]
    pub photo_name: String,
    #[serde(default)]
    pub photo_url: String,
    #[serde(default, deserialize_with = "ingredients_from_json")]
    pub ingredients: Vec<Ingredient>,
    #[serde(default, deserialize_with = "steps_from_json")]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub category_ids: Vec<i64>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import_id: Option<String>,
}

impl RecipeDraft {
    pub fn blank() -> Self {
        Self {
            servings_label: "servings".to_string(),
            ingredients: vec![Ingredient::default()],
            steps: vec![Step::default()],
            ..Self::default()
        }
    }

    pub fn from_core(draft: saveadish_core::RecipeDraft) -> Self {
        Self {
            title: draft.title,
            servings: draft.servings,
            servings_count: draft.servings_count,
            servings_label: if draft.servings_label.is_empty() {
                "servings".to_string()
            } else {
                draft.servings_label
            },
            prep_time: draft.prep_time,
            cook_time: draft.cook_time,
            total_time: draft.total_time,
            notes: draft.notes,
            source_url: draft.source_url,
            source_name: draft.source_name,
            raw_import: draft.raw_import,
            photo_name: draft.photo_name,
            photo_url: draft.photo_url,
            ingredients: if draft.ingredients.is_empty() {
                vec![Ingredient::default()]
            } else {
                draft.ingredients
            },
            steps: if draft.steps.is_empty() {
                vec![Step::default()]
            } else {
                draft.steps
            },
            tags: draft.tags,
            category_ids: Vec::new(),
            warnings: draft.warnings,
            import_id: None,
        }
    }

    pub fn prepare_for_save(&mut self) {
        self.ingredients.retain(|item| {
            !(item.amount.trim().is_empty()
                && item.unit.trim().is_empty()
                && item.item.trim().is_empty()
                && item.prep.trim().is_empty()
                && item.original.trim().is_empty())
        });
        for item in &mut self.ingredients {
            item.original = item.display_line();
        }
        self.steps.retain(|step| !step.text.trim().is_empty());
        if self.servings_label.trim().is_empty() {
            self.servings_label = "servings".to_string();
        }
        if let Some(count) = self.servings_count.filter(|value| *value > 0.0) {
            self.servings = format_servings(count, &self.servings_label);
        } else if self.servings_count.is_none() {
            self.servings_count = parse_servings_count(&self.servings);
        }
    }
}

pub fn format_servings(count: f64, label: &str) -> String {
    let count_text = if (count - count.round()).abs() < 1e-9 {
        format!("{}", count.round() as i64)
    } else {
        format!("{count}")
    };
    let label = label.trim();
    if label.is_empty() {
        count_text
    } else {
        format!("{count_text} {label}")
    }
}

pub fn scale_recipe(recipe: &Recipe, servings: f64) -> Recipe {
    let mut scaled = recipe.clone();
    let Some(base) = recipe.serving_count() else {
        return scaled;
    };
    if base <= 0.0 || servings <= 0.0 {
        return scaled;
    }
    let factor = servings / base;
    for ingredient in &mut scaled.ingredients {
        if !ingredient.amount.trim().is_empty() {
            ingredient.amount = saveadish_core::scale_amount(&ingredient.amount, factor);
        }
    }
    scaled.servings_count = Some(servings);
    scaled.servings = format_servings(servings, &recipe.serving_label());
    scaled
}

pub fn cooked_line(last_cooked: &str, days_since_cooked: Option<i64>) -> String {
    if last_cooked.trim().is_empty() {
        return "Not cooked yet.".to_string();
    }
    match days_since_cooked {
        Some(0) => "Cooked today.".to_string(),
        Some(1) => "Last cooked yesterday.".to_string(),
        Some(days) => format!("Last cooked {days} days ago."),
        None => format!("Last cooked {last_cooked}."),
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RecipeList {
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecipeWrap {
    pub recipe: Recipe,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserWrap {
    pub user: User,
    #[serde(default)]
    pub orgs: Vec<Org>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthResponse {
    pub user: User,
    #[serde(default)]
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetupStatus {
    #[serde(default)]
    pub needed: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ImportJob {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub progress: String,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub draft: Option<RecipeDraft>,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportWrap {
    pub import: ImportJob,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ImportList {
    #[serde(default)]
    pub imports: Vec<ImportJob>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlanRecipe {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub photo_url: String,
    #[serde(default)]
    pub last_cooked: String,
    #[serde(default)]
    pub days_since_cooked: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlanDay {
    #[serde(default)]
    pub day: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub recipe: Option<PlanRecipe>,
    #[serde(default)]
    pub meals: Vec<PlanMeal>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlanMeal {
    #[serde(default)]
    pub slot: i64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub recipe: Option<PlanRecipe>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlanSuggestion {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct MealPlan {
    #[serde(default)]
    pub week_start: String,
    #[serde(default)]
    pub week_end: String,
    #[serde(default)]
    pub days: Vec<PlanDay>,
    #[serde(default)]
    pub meals_per_day: i64,
    #[serde(default)]
    pub suggestions: Vec<PlanSuggestion>,
    #[serde(default)]
    pub filled_days: Vec<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlanWrap {
    pub plan: MealPlan,
}

#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
pub struct GroceryItem {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub quantity: String,
    #[serde(default)]
    pub store: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GroceryList {
    #[serde(default)]
    pub items: Vec<GroceryItem>,
    #[serde(default)]
    pub added: i64,
    #[serde(default)]
    pub cleared: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UserList {
    #[serde(default)]
    pub users: Vec<ManagedUser>,
    #[serde(default)]
    pub orgs: Vec<Org>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ManagedUser {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub orgs: Vec<Org>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ReaderStatus {
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub gemini_model: String,
    #[serde(default)]
    pub gemini_key_set: bool,
    #[serde(default)]
    pub openai_model: String,
    #[serde(default)]
    pub openai_key_set: bool,
    #[serde(default)]
    pub anthropic_model: String,
    #[serde(default)]
    pub anthropic_key_set: bool,
    #[serde(default)]
    pub local_url: String,
    #[serde(default)]
    pub local_model: String,
    #[serde(default)]
    pub custom_url: String,
    #[serde(default)]
    pub custom_model: String,
    #[serde(default)]
    pub custom_key_set: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub reader: ReaderStatus,
    #[serde(default)]
    pub public_url: String,
    #[serde(default)]
    pub instagram_cookies_set: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct InviteCreated {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub app_link: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct InviteInfo {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum IngredientWire {
    Structured(Ingredient),
    Line(String),
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum StepWire {
    Structured(Step),
    Line(String),
}

fn ingredients_from_json<'de, D>(deserializer: D) -> Result<Vec<Ingredient>, D::Error>
where
    D: Deserializer<'de>,
{
    let items = Vec::<IngredientWire>::deserialize(deserializer)?;
    Ok(items
        .into_iter()
        .map(|item| match item {
            IngredientWire::Structured(value) => value,
            IngredientWire::Line(line) => parse_ingredient_line(&line),
        })
        .collect())
}

fn steps_from_json<'de, D>(deserializer: D) -> Result<Vec<Step>, D::Error>
where
    D: Deserializer<'de>,
{
    let items = Vec::<StepWire>::deserialize(deserializer)?;
    Ok(items
        .into_iter()
        .map(|item| match item {
            StepWire::Structured(value) => value,
            StepWire::Line(line) => parse_step_line(&line),
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CookTimer {
    pub id: String,
    pub label: String,
    pub ends_at: f64,
    pub rang: bool,
}

pub fn format_remain(ms: f64) -> String {
    let total = (ms / 1000.0).ceil().max(0.0) as i64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn step_timer_minutes(step: &Step) -> Option<f64> {
    step.timer_minutes
        .filter(|value| *value > 0.0)
        .or_else(|| parse_step_line(&step.text).timer_minutes)
}
