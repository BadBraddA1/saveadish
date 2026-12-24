//! Shared Saveadish recipe types, parsing, and serving math.

mod amount;
mod ingredient;
mod servings;
mod step;

use serde::{Deserialize, Serialize};

pub use amount::scale_amount;
pub use ingredient::parse_ingredient_line;
pub use servings::parse_servings_count;
pub use step::parse_step_line;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Ingredient {
    #[serde(default)]
    pub amount: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub prep: String,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub original: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Step {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub timer_minutes: Option<f64>,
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
    #[serde(default)]
    pub ingredients: Vec<Ingredient>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_parsers_cover_family_examples() {
        let milk = parse_ingredient_line("24 oz evaporated milk");
        assert_eq!(milk.amount, "24");
        assert_eq!(milk.unit, "oz");
        assert_eq!(milk.item, "evaporated milk");

        let step = parse_step_line("Bake uncovered for 45 min");
        assert_eq!(step.timer_minutes, Some(45.0));

        assert_eq!(scale_amount("1/2", 2.0), "1");
        assert_eq!(scale_amount("1", 1.5), "1 1/2");
        assert_eq!(parse_servings_count("Serves 4-6"), Some(4.0));
        assert_eq!(milk.display_line(), "24 oz evaporated milk");
    }

    #[test]
    fn recipe_draft_keeps_structured_fields() {
        let draft = RecipeDraft {
            title: "White Queso".to_string(),
            servings: "8".to_string(),
            servings_count: parse_servings_count("8"),
            ingredients: vec![parse_ingredient_line("24 oz evaporated milk")],
            steps: vec![parse_step_line("Bake uncovered for 45 min")],
            ..RecipeDraft::default()
        };
        assert_eq!(draft.servings_count, Some(8.0));
        assert_eq!(draft.ingredients[0].original, "24 oz evaporated milk");
        assert_eq!(draft.steps[0].timer_minutes, Some(45.0));
    }
}
