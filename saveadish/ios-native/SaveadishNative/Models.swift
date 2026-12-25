import Foundation

struct UserAccount: Codable, Hashable {
    var id: Int
    var username: String
    var displayName: String
    var role: String

    enum CodingKeys: String, CodingKey {
        case id, username, role
        case displayName = "display_name"
    }
}

struct LoginResponse: Codable {
    var token: String
    var user: UserAccount
}

struct MeResponse: Codable {
    var user: UserAccount
    var orgs: [Org]
}

struct Org: Codable, Hashable, Identifiable {
    var id: Int
    var name: String
}

struct Category: Codable, Hashable, Identifiable {
    var id: Int
    var name: String
    var mealPlan: Bool?
    var sortOrder: Int?

    enum CodingKeys: String, CodingKey {
        case id, name
        case mealPlan = "meal_plan"
        case sortOrder = "sort_order"
    }
}

struct Ingredient: Codable, Hashable, Identifiable {
    var amount: String
    var unit: String
    var item: String
    var prep: String
    var optional: Bool
    var original: String

    var id: String { original.isEmpty ? "\(amount) \(unit) \(item) \(prep)" : original }

    var line: String {
        if !original.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
           amount.isEmpty, unit.isEmpty, item.isEmpty {
            return original
        }
        let parts = [amount, unit, item].map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        var text = parts.joined(separator: " ")
        let prepText = prep.trimmingCharacters(in: .whitespacesAndNewlines)
        if !prepText.isEmpty {
            text += text.isEmpty ? prepText : ", \(prepText)"
        }
        return text.isEmpty ? original : text
    }
}

struct RecipeStep: Codable, Hashable, Identifiable {
    var text: String
    var timerMinutes: Double?

    var id: String { text }

    enum CodingKeys: String, CodingKey {
        case text
        case timerMinutes = "timer_minutes"
    }
}

struct RecipeShare: Codable, Hashable {
    var orgId: Int?
    var orgName: String
    var visibility: String
    var sharedOrgIds: [Int]

    enum CodingKeys: String, CodingKey {
        case visibility
        case orgId = "org_id"
        case orgName = "org_name"
        case sharedOrgIds = "shared_org_ids"
    }

    init(orgId: Int? = nil, orgName: String = "", visibility: String = "org", sharedOrgIds: [Int] = []) {
        self.orgId = orgId
        self.orgName = orgName
        self.visibility = visibility
        self.sharedOrgIds = sharedOrgIds
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        orgId = try container.decodeIfPresent(Int.self, forKey: .orgId)
        orgName = try container.decodeIfPresent(String.self, forKey: .orgName) ?? ""
        visibility = try container.decodeIfPresent(String.self, forKey: .visibility) ?? "org"
        sharedOrgIds = try container.decodeIfPresent([Int].self, forKey: .sharedOrgIds) ?? []
    }
}

struct Recipe: Codable, Hashable, Identifiable {
    var id: Int
    var title: String
    var servings: String
    var servingsCount: Double?
    var prepTime: String
    var cookTime: String
    var totalTime: String
    var notes: String
    var sourceUrl: String
    var sourceName: String
    var photoUrl: String
    var photoName: String?
    var rawImport: String?
    var ingredients: [Ingredient]
    var steps: [RecipeStep]
    var categories: [Category]
    var mealPlan: Bool?
    var lastCooked: String
    var canEdit: Bool?
    var share: RecipeShare?

    enum CodingKeys: String, CodingKey {
        case id, title, servings, notes, ingredients, steps, categories, share
        case servingsCount = "servings_count"
        case prepTime = "prep_time"
        case cookTime = "cook_time"
        case totalTime = "total_time"
        case sourceUrl = "source_url"
        case sourceName = "source_name"
        case photoUrl = "photo_url"
        case photoName = "photo_name"
        case rawImport = "raw_import"
        case mealPlan = "meal_plan"
        case lastCooked = "last_cooked"
        case canEdit = "can_edit"
    }

    var servingCount: Double? {
        if let servingsCount, servingsCount > 0 { return servingsCount }
        let trimmed = servings.trimmingCharacters(in: .whitespacesAndNewlines)
        if let value = Double(trimmed), value > 0 { return value }
        let number = trimmed.split(separator: " ").first.flatMap { Double($0) }
        if let number, number > 0 { return number }
        return nil
    }

    var countsAsMeal: Bool {
        mealPlan ?? true
    }
}

struct RecipeListResponse: Codable {
    var recipes: [Recipe]
    var categories: [Category]
}

struct RecipeWrap: Codable {
    var recipe: Recipe
}

struct GroceryItem: Codable, Hashable, Identifiable {
    var id: Int
    var text: String
    var quantity: String
    var store: String
    var checked: Bool
    var source: String
}

struct GroceryListResponse: Codable {
    var items: [GroceryItem]
    var added: Int?
    var cleared: Int?
}

struct PlanRecipe: Codable, Hashable, Identifiable {
    var id: Int
    var title: String
    var photoUrl: String?

    enum CodingKeys: String, CodingKey {
        case id, title
        case photoUrl = "photo_url"
    }
}

struct PlanMeal: Codable, Hashable {
    var label: String
    var slot: Int
    var recipe: PlanRecipe?
}

struct PlanDay: Codable, Hashable, Identifiable {
    var date: String
    var day: Int
    var name: String
    var meals: [PlanMeal]

    var id: String { date }
}

struct MealPlan: Codable {
    var weekStart: String
    var weekEnd: String
    var days: [PlanDay]
    var suggestions: [PlanSuggestion]
    var filledDays: [Int]?

    enum CodingKeys: String, CodingKey {
        case days, suggestions
        case weekStart = "week_start"
        case weekEnd = "week_end"
        case filledDays = "filled_days"
    }
}

struct PlanSuggestion: Codable, Hashable, Identifiable {
    var id: Int
    var title: String
    var reason: String
}

struct PlanWrap: Codable {
    var plan: MealPlan
}

struct ImportJob: Codable, Identifiable {
    var id: String
    var status: String
    var error: String?
    var draft: ImportDraft?
}

struct ImportDraft: Codable {
    var title: String?
    var ingredients: [Ingredient]?
    var steps: [RecipeStep]?
    var notes: String?
    var sourceUrl: String?
    var sourceName: String?
    var rawImport: String?
    var photoName: String?
    var photoUrl: String?
    var warnings: [String]?

    enum CodingKeys: String, CodingKey {
        case title, ingredients, steps, notes, warnings
        case sourceUrl = "source_url"
        case sourceName = "source_name"
        case rawImport = "raw_import"
        case photoName = "photo_name"
        case photoUrl = "photo_url"
    }
}

struct ImportWrap: Codable {
    var `import`: ImportJob
}

struct APIErrorBody: Codable {
    var detail: String?
}
