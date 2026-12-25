import SwiftUI
import UIKit

struct RecipesView: View {
    @EnvironmentObject var session: SessionStore

    @State private var query = ""
    @State private var recipes: [Recipe] = []
    @State private var categories: [Category] = []
    @State private var selectedCategoryID: Int?
    @State private var isLoading = true
    @State private var errorMessage = ""
    @Environment(\.colorScheme) private var scheme

    private var visibleRecipes: [Recipe] {
        guard let selectedCategoryID else { return recipes }
        return recipes.filter { recipe in
            recipe.categories.contains { $0.id == selectedCategoryID }
        }
    }

    private var hasActiveFilter: Bool {
        !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || selectedCategoryID != nil
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if !categories.isEmpty {
                    categoryChips
                }
                recipeContent
            }
            .bookBackground()
            .navigationTitle("Recipes")
            .navigationBarTitleDisplayMode(.large)
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Title, ingredient, or note")
            .navigationDestination(for: Int.self) { recipeID in
                RecipeDetailView(recipeID: recipeID)
            }
        }
        .task(id: query) {
            await load(debounce: !recipes.isEmpty || !query.isEmpty)
        }
    }

    @ViewBuilder
    private var recipeContent: some View {
        if isLoading && recipes.isEmpty && errorMessage.isEmpty {
            ProgressView("Loading recipes…")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if !errorMessage.isEmpty && recipes.isEmpty {
            ContentUnavailableView {
                Label("Could not load recipes", systemImage: "exclamationmark.triangle")
            } description: {
                Text(errorMessage)
            } actions: {
                Button("Try again") {
                    Task { await load() }
                }
            }
        } else if visibleRecipes.isEmpty {
            emptyState
        } else {
            recipeList
        }
    }

    private var recipeList: some View {
        ScrollView {
            LazyVStack(spacing: 12) {
                ForEach(visibleRecipes) { recipe in
                    NavigationLink(value: recipe.id) {
                        RecipeRow(recipe: recipe)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .refreshable { await load() }
        .overlay(alignment: .top) {
            if !errorMessage.isEmpty {
                Text(errorMessage)
                    .font(.footnote)
                    .foregroundStyle(.white)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .frame(maxWidth: .infinity)
                    .background(Color.red.opacity(0.9))
            }
        }
    }

    private var emptyState: some View {
        ContentUnavailableView {
            Label(hasActiveFilter ? "No recipes match" : "No recipes yet", systemImage: "book")
        } description: {
            Text(hasActiveFilter
                 ? "Clear the search or category to see the whole book."
                 : "Recipes saved on the family server will show up here.")
        } actions: {
            if hasActiveFilter {
                Button("Clear filters") {
                    query = ""
                    selectedCategoryID = nil
                }
            }
        }
    }

    private var categoryChips: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                categoryChip(title: "All", selected: selectedCategoryID == nil) {
                    selectedCategoryID = nil
                }
                ForEach(sortedCategories) { category in
                    categoryChip(title: category.name, selected: selectedCategoryID == category.id) {
                        selectedCategoryID = selectedCategoryID == category.id ? nil : category.id
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .background(Brand.paper(scheme).opacity(0.96))
    }

    private var sortedCategories: [Category] {
        categories.sorted { lhs, rhs in
            let left = lhs.sortOrder ?? Int.max
            let right = rhs.sortOrder ?? Int.max
            if left != right { return left < right }
            return lhs.name.localizedCaseInsensitiveCompare(rhs.name) == .orderedAscending
        }
    }

    private func categoryChip(title: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
        }
        .buttonStyle(.plain)
        .foregroundStyle(selected ? Color("AccentInk") : Color.primary)
        .background(selected ? Color.accentColor : Color(.secondarySystemFill), in: Capsule())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @MainActor
    private func load(debounce: Bool = false) async {
        if debounce {
            do {
                try await Task.sleep(for: .milliseconds(250))
            } catch {
                return
            }
        }
        if recipes.isEmpty {
            isLoading = true
        }
        do {
            let response = try await session.api.recipes(query: query.trimmingCharacters(in: .whitespacesAndNewlines))
            recipes = response.recipes
            categories = response.categories
            if let selectedCategoryID, !categories.contains(where: { $0.id == selectedCategoryID }) {
                self.selectedCategoryID = nil
            }
            errorMessage = ""
        } catch is CancellationError {
            return
        } catch {
            errorMessage = error.localizedDescription
        }
        isLoading = false
    }
}

private struct RecipeRow: View {
    let recipe: Recipe
    @Environment(\.colorScheme) private var scheme
    @ScaledMetric(relativeTo: .body) private var thumbSize = 72

    var body: some View {
        HStack(alignment: .center, spacing: 14) {
            RecipeRemoteImage(photoPath: recipe.photoUrl)
                .frame(width: thumbSize, height: thumbSize)
                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            VStack(alignment: .leading, spacing: 5) {
                Text(recipe.title)
                    .font(Brand.title(.headline).weight(.semibold))
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.leading)
                if !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                }
            }
            Spacer(minLength: 8)
            Image(systemName: "chevron.right")
                .font(.footnote.weight(.semibold))
                .foregroundStyle(.tertiary)
        }
        .padding(12)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .accessibilityElement(children: .combine)
    }

    private var subtitle: String {
        var parts: [String] = []
        let names = recipe.categories.map(\.name).filter { !$0.isEmpty }
        if !names.isEmpty {
            parts.append(names.joined(separator: ", "))
        }
        if !recipe.totalTime.isEmpty {
            parts.append(recipe.totalTime)
        } else if !recipe.cookTime.isEmpty {
            parts.append(recipe.cookTime)
        }
        if !recipe.lastCooked.isEmpty {
            parts.append("Cooked \(recipe.lastCooked)")
        }
        return parts.joined(separator: " · ")
    }
}

struct RecipeRemoteImage: View {
    @EnvironmentObject var session: SessionStore
    let photoPath: String

    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        ZStack {
            Color(.tertiarySystemFill)
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .scaledToFill()
            } else {
                Image(systemName: failed || photoPath.isEmpty ? "fork.knife" : "photo")
                    .font(.title3)
                    .foregroundStyle(.secondary)
            }
        }
        .clipped()
        .task(id: photoPath) {
            await load()
        }
        .accessibilityHidden(true)
    }

    @MainActor
    private func load() async {
        image = nil
        failed = false
        guard let url = resolvedURL else {
            failed = photoPath.isEmpty ? false : true
            return
        }
        var request = URLRequest(url: url)
        if !session.api.token.isEmpty {
            request.setValue("Bearer \(session.api.token)", forHTTPHeaderField: "Authorization")
        }
        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard (200..<300).contains(status), let loaded = UIImage(data: data) else {
                failed = true
                return
            }
            image = loaded
        } catch {
            failed = true
        }
    }

    private var resolvedURL: URL? {
        let trimmed = photoPath.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        if let absolute = URL(string: trimmed), absolute.scheme != nil {
            return absolute
        }
        return URL(string: trimmed, relativeTo: session.api.baseURL)?.absoluteURL
    }
}
