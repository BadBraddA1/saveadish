import SwiftUI

@MainActor
final class IngredientCheckStore: ObservableObject {
    @Published private var checksByRecipe: [Int: Set<String>] = [:]

    func keys(recipeID: Int, ingredients: [Ingredient]) -> Set<String> {
        let stored = checksByRecipe[recipeID] ?? IngredientChecks.load(recipeID: recipeID)
        return IngredientChecks.pruned(stored, ingredients: ingredients)
    }

    func isChecked(recipeID: Int, index: Int, ingredient: Ingredient, ingredients: [Ingredient]) -> Bool {
        keys(recipeID: recipeID, ingredients: ingredients)
            .contains(IngredientChecks.itemKey(index: index, ingredient: ingredient))
    }

    func gatheredCount(recipeID: Int, ingredients: [Ingredient]) -> Int {
        let checked = keys(recipeID: recipeID, ingredients: ingredients)
        return ingredients.enumerated().filter { index, ingredient in
            checked.contains(IngredientChecks.itemKey(index: index, ingredient: ingredient))
        }.count
    }

    func toggle(recipeID: Int, index: Int, ingredient: Ingredient, ingredients: [Ingredient]) {
        var checked = keys(recipeID: recipeID, ingredients: ingredients)
        let key = IngredientChecks.itemKey(index: index, ingredient: ingredient)
        if checked.contains(key) {
            checked.remove(key)
        } else {
            checked.insert(key)
        }
        checksByRecipe[recipeID] = checked
        IngredientChecks.save(recipeID: recipeID, keys: checked)
    }

    func replace(recipeID: Int, keys: Set<String>, ingredients: [Ingredient]) {
        let pruned = IngredientChecks.pruned(keys, ingredients: ingredients)
        checksByRecipe[recipeID] = pruned
        IngredientChecks.save(recipeID: recipeID, keys: pruned)
    }

    func clear(recipeID: Int) {
        checksByRecipe[recipeID] = []
        IngredientChecks.clear(recipeID: recipeID)
    }
}

enum IngredientChecks {
    static func storageKey(recipeID: Int) -> String {
        "saveadish.native.ingredientChecks.\(recipeID)"
    }

    static func itemKey(index: Int, ingredient: Ingredient) -> String {
        "\(index)|\(ingredient.line)"
    }

    static func load(recipeID: Int) -> Set<String> {
        Set(UserDefaults.standard.stringArray(forKey: storageKey(recipeID: recipeID)) ?? [])
    }

    static func save(recipeID: Int, keys: Set<String>) {
        if keys.isEmpty {
            UserDefaults.standard.removeObject(forKey: storageKey(recipeID: recipeID))
        } else {
            UserDefaults.standard.set(Array(keys), forKey: storageKey(recipeID: recipeID))
        }
    }

    static func clear(recipeID: Int) {
        UserDefaults.standard.removeObject(forKey: storageKey(recipeID: recipeID))
    }

    static func pruned(_ keys: Set<String>, ingredients: [Ingredient]) -> Set<String> {
        let valid = Set(ingredients.enumerated().map { itemKey(index: $0.offset, ingredient: $0.element) })
        return keys.intersection(valid)
    }
}

struct IngredientCheckRow: View {
    let ingredient: Ingredient
    let checked: Bool
    var showsCard = false
    var displayLine: String? = nil
    let action: () -> Void

    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Button(action: action) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Image(systemName: checked ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(checked ? Color.accentColor : Color.secondary)
                    .accessibilityHidden(true)
                Text(displayLine ?? ingredient.line)
                    .font(.body)
                    .strikethrough(checked)
                    .foregroundStyle(checked ? Color.secondary : Color.primary)
                    .multilineTextAlignment(.leading)
                if ingredient.optional {
                    Text("optional")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }
            .padding(showsCard ? 14 : 0)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .background {
                if showsCard {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(Brand.card(scheme))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityLabel)
        .accessibilityHint(checked ? "Unchecks this ingredient" : "Marks this ingredient as gathered")
        .accessibilityAddTraits(checked ? .isSelected : [])
    }

    private var accessibilityLabel: String {
        var parts = [displayLine ?? ingredient.line]
        if ingredient.optional {
            parts.append("optional")
        }
        parts.append(checked ? "gathered" : "not gathered")
        return parts.joined(separator: ", ")
    }
}
