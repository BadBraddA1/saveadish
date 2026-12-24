//! Saveadish website models and serving helpers.

pub mod models;

pub use models::*;

pub fn ui_name() -> &'static str {
    "Saveadish"
}

#[cfg(test)]
mod tests {
    use super::*;
    use saveadish_core::parse_ingredient_line;

    #[test]
    fn scales_recipe_without_changing_unparsed_lines() {
        let recipe = Recipe {
            servings: "4 servings".into(),
            servings_count: Some(4.0),
            servings_label: "servings".into(),
            ingredients: vec![
                parse_ingredient_line("1/2 cup milk"),
                parse_ingredient_line("salt to taste"),
            ],
            ..Recipe::default()
        };
        let scaled = scale_recipe(&recipe, 8.0);
        assert_eq!(scaled.ingredients[0].amount, "1");
        assert_eq!(scaled.ingredients[1].item, "salt to taste");
        assert_eq!(recipe.ingredients[0].amount, "1/2");
    }

    #[test]
    fn reads_old_string_ingredient_lists() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"id":1,"title":"Milk","ingredients":["24 oz evaporated milk"],"steps":["Bake 45 min"]}"#,
        )
        .unwrap();
        assert_eq!(recipe.ingredients[0].amount, "24");
        assert_eq!(recipe.steps[0].timer_minutes, Some(45.0));
    }
}
