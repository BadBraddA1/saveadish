import SwiftUI

struct RecipeDetailView: View {
    @EnvironmentObject var session: SessionStore
    let recipeID: Int

    @State private var recipe: Recipe?
    @State private var isLoading = true
    @State private var errorMessage = ""
    @State private var cookError = ""
    @State private var cookedMessage = ""
    @State private var isMarkingCooked = false
    @State private var editing = false
    @State private var checkedIngredients: Set<String> = []
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Group {
            if isLoading && recipe == nil {
                ProgressView("Loading recipe…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if let recipe {
                recipeContent(recipe)
            } else {
                ContentUnavailableView {
                    Label("Could not load recipe", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(errorMessage.isEmpty ? "That recipe could not be opened." : errorMessage)
                } actions: {
                    Button("Try again") {
                        Task { await load() }
                    }
                }
            }
        }
        .bookBackground()
        .navigationTitle(recipe?.title ?? "Recipe")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if recipe?.canEdit != false, recipe != nil {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Edit") { editing = true }
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            if let recipe {
                actionBar(recipe)
            }
        }
        .sheet(isPresented: $editing) {
            if let recipe {
                RecipeEditView(recipe: recipe) { saved in
                    self.recipe = saved
                    checkedIngredients = IngredientChecks.pruned(checkedIngredients, ingredients: saved.ingredients)
                    IngredientChecks.save(recipeID: recipeID, keys: checkedIngredients)
                }
                .environmentObject(session)
            }
        }
        .refreshable { await load() }
        .task(id: recipeID) { await load() }
        .onAppear { loadIngredientChecks() }
        .alert("Could not mark as cooked", isPresented: cookErrorPresented) {
            Button("OK", role: .cancel) { cookError = "" }
        } message: {
            Text(cookError)
        }
    }

    private var cookErrorPresented: Binding<Bool> {
        Binding(
            get: { !cookError.isEmpty },
            set: { if !$0 { cookError = "" } }
        )
    }

    private func actionBar(_ recipe: Recipe) -> some View {
        VStack(spacing: 10) {
            NavigationLink {
                CookView(recipe: recipe)
            } label: {
                Label("Cook", systemImage: "flame")
                    .font(.headline)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)

            Button {
                Task { await markCooked() }
            } label: {
                if isMarkingCooked {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                } else {
                    Label("We cooked this", systemImage: "checkmark.circle")
                        .frame(maxWidth: .infinity)
                }
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(isMarkingCooked)
        }
        .padding(.horizontal, 16)
        .padding(.top, 10)
        .padding(.bottom, 8)
        .background(.bar)
    }

    private func recipeContent(_ recipe: Recipe) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                if !recipe.photoUrl.isEmpty {
                    RecipeRemoteImage(photoPath: recipe.photoUrl)
                        .frame(maxWidth: .infinity)
                        .frame(height: 240)
                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                }

                if !errorMessage.isEmpty {
                    Text(errorMessage)
                        .foregroundStyle(.red)
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text(recipe.title)
                        .font(Brand.title(.largeTitle).weight(.semibold))
                        .foregroundStyle(.primary)
                    if !recipe.categories.isEmpty {
                        Text(recipe.categories.map(\.name).joined(separator: " · "))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(Color.accentColor)
                    }
                    metaRow(recipe)
                    if !cookedMessage.isEmpty {
                        Label(cookedMessage, systemImage: "checkmark.circle.fill")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    } else if !recipe.lastCooked.isEmpty {
                        Label("Last cooked \(recipe.lastCooked)", systemImage: "checkmark.circle")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }

                recipeBlock(title: "Ingredients") {
                    if recipe.ingredients.isEmpty {
                        Text("No ingredients listed.")
                            .foregroundStyle(.secondary)
                    } else {
                        ingredientProgress(recipe)
                        ForEach(Array(recipe.ingredients.enumerated()), id: \.offset) { index, ingredient in
                            IngredientCheckRow(
                                ingredient: ingredient,
                                checked: checkedIngredients.contains(IngredientChecks.itemKey(index: index, ingredient: ingredient))
                            ) {
                                toggleIngredient(index: index, ingredient: ingredient)
                            }
                        }
                        if !checkedIngredients.isEmpty {
                            Button("Uncheck all") {
                                checkedIngredients = []
                                IngredientChecks.clear(recipeID: recipeID)
                            }
                            .font(.subheadline.weight(.semibold))
                        }
                    }
                }

                recipeBlock(title: "Steps") {
                    if recipe.steps.isEmpty {
                        Text("No steps listed.")
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(Array(recipe.steps.enumerated()), id: \.offset) { index, step in
                            stepRow(index: index, step: step)
                        }
                    }
                }

                if !recipe.notes.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    recipeBlock(title: "Notes") {
                        Text(recipe.notes)
                    }
                }

                if hasSource(recipe) {
                    recipeBlock(title: "Source") {
                        sourceRow(recipe)
                    }
                }
            }
            .padding(.horizontal, 20)
            .padding(.top, 12)
            .padding(.bottom, 24)
        }
    }

    private func recipeBlock<Content: View>(title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title)
                .font(Brand.title(.title3).weight(.semibold))
            content()
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    @ViewBuilder
    private func metaRow(_ recipe: Recipe) -> some View {
        let items = metaItems(recipe)
        if !items.isEmpty {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) {
                    ForEach(items, id: \.text) { item in
                        Label(item.text, systemImage: item.symbol)
                    }
                }
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(items, id: \.text) { item in
                        Label(item.text, systemImage: item.symbol)
                    }
                }
            }
            .font(.subheadline)
            .foregroundStyle(.secondary)
            .labelStyle(.titleAndIcon)
        }
    }

    private func metaItems(_ recipe: Recipe) -> [(symbol: String, text: String)] {
        var items: [(symbol: String, text: String)] = []
        if !recipe.servings.isEmpty {
            items.append(("person.2", "Serves \(recipe.servings)"))
        }
        if !recipe.prepTime.isEmpty {
            items.append(("clock", "Prep \(recipe.prepTime)"))
        }
        if !recipe.cookTime.isEmpty {
            items.append(("flame", "Cook \(recipe.cookTime)"))
        }
        if !recipe.totalTime.isEmpty {
            items.append(("timer", "Total \(recipe.totalTime)"))
        }
        return items
    }

    private func ingredientProgress(_ recipe: Recipe) -> some View {
        let gathered = recipe.ingredients.enumerated().filter { index, ingredient in
            checkedIngredients.contains(IngredientChecks.itemKey(index: index, ingredient: ingredient))
        }.count
        return Text(gathered == 0
                    ? "Tap an ingredient when you have it."
                    : "\(gathered) of \(recipe.ingredients.count) gathered")
            .font(.subheadline)
            .foregroundStyle(.secondary)
    }

    private func toggleIngredient(index: Int, ingredient: Ingredient) {
        let key = IngredientChecks.itemKey(index: index, ingredient: ingredient)
        if checkedIngredients.contains(key) {
            checkedIngredients.remove(key)
        } else {
            checkedIngredients.insert(key)
        }
        IngredientChecks.save(recipeID: recipeID, keys: checkedIngredients)
    }

    private func loadIngredientChecks() {
        checkedIngredients = IngredientChecks.load(recipeID: recipeID)
        if let recipe {
            checkedIngredients = IngredientChecks.pruned(checkedIngredients, ingredients: recipe.ingredients)
        }
    }

    private func stepRow(index: Int, step: RecipeStep) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("\(index + 1). \(step.text)")
            if let minutes = step.timerMinutes, minutes > 0 {
                Label(timerLabel(minutes), systemImage: "timer")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 2)
    }

    @ViewBuilder
    private func sourceRow(_ recipe: Recipe) -> some View {
        let name = recipe.sourceName.trimmingCharacters(in: .whitespacesAndNewlines)
        let urlText = recipe.sourceUrl.trimmingCharacters(in: .whitespacesAndNewlines)
        if let url = URL(string: urlText), url.scheme != nil {
            Link(destination: url) {
                Label(name.isEmpty ? urlText : name, systemImage: "link")
            }
        } else if !name.isEmpty {
            Text(name)
        } else if !urlText.isEmpty {
            Text(urlText)
        }
    }

    private func hasSource(_ recipe: Recipe) -> Bool {
        !recipe.sourceName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || !recipe.sourceUrl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private func timerLabel(_ minutes: Double) -> String {
        if minutes == floor(minutes) {
            return "\(Int(minutes)) min timer"
        }
        return String(format: "%g min timer", minutes)
    }

    @MainActor
    private func load() async {
        if recipe == nil {
            isLoading = true
        }
        do {
            recipe = try await session.api.recipe(id: recipeID)
            loadIngredientChecks()
            errorMessage = ""
        } catch is CancellationError {
            return
        } catch {
            errorMessage = error.localizedDescription
        }
        isLoading = false
    }

    @MainActor
    private func markCooked() async {
        isMarkingCooked = true
        defer { isMarkingCooked = false }
        do {
            try await session.api.markCooked(id: recipeID)
            recipe = try await session.api.recipe(id: recipeID)
            checkedIngredients = []
            IngredientChecks.clear(recipeID: recipeID)
            cookedMessage = "Marked as cooked today."
            cookError = ""
        } catch {
            cookError = error.localizedDescription
        }
    }
}
