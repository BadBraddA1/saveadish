import SwiftUI

struct RecipeDetailView: View {
    @EnvironmentObject var session: SessionStore
    @EnvironmentObject private var ingredientChecks: IngredientCheckStore
    let recipeID: Int

    @State private var recipe: Recipe?
    @State private var isLoading = true
    @State private var errorMessage = ""
    @State private var cookError = ""
    @State private var cookedMessage = ""
    @State private var isMarkingCooked = false
    @State private var editing = false
    @State private var shownServings: Double?
    @State private var scaledRecipe: Recipe?
    @State private var sharingOpen = false
    @State private var shareVisibility = "org"
    @State private var shareOrgIDs: Set<Int> = []
    @State private var shareNote = ""
    @State private var savingShare = false
    @Environment(\.colorScheme) private var scheme

    private var shownRecipe: Recipe? {
        scaledRecipe ?? recipe
    }

    var body: some View {
        Group {
            if isLoading && recipe == nil {
                ProgressView("Loading recipe…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if let recipe {
                recipeContent(shownRecipe ?? recipe, original: recipe)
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
                    scaledRecipe = nil
                    shownServings = saved.servingCount
                    applyShare(saved)
                    ingredientChecks.replace(
                        recipeID: recipeID,
                        keys: ingredientChecks.keys(recipeID: recipeID, ingredients: saved.ingredients),
                        ingredients: saved.ingredients
                    )
                }
                .environmentObject(session)
            }
        }
        .refreshable { await load() }
        .task(id: recipeID) { await load() }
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
                CookView(recipe: recipe, servings: shownServings)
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

    private func recipeContent(_ recipe: Recipe, original: Recipe) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                if !original.photoUrl.isEmpty {
                    RecipeRemoteImage(photoPath: original.photoUrl)
                        .frame(maxWidth: .infinity)
                        .frame(height: 240)
                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                }

                if !errorMessage.isEmpty {
                    Text(errorMessage)
                        .foregroundStyle(.red)
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text(original.title)
                        .font(Brand.title(.largeTitle).weight(.semibold))
                        .foregroundStyle(.primary)
                    if !original.categories.isEmpty {
                        Text(original.categories.map(\.name).joined(separator: " · "))
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(Color.accentColor)
                    }
                    metaRow(recipe)
                    servingsControl(original)
                    if !cookedMessage.isEmpty {
                        Label(cookedMessage, systemImage: "checkmark.circle.fill")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    } else if !original.lastCooked.isEmpty {
                        Label("Last cooked \(original.lastCooked)", systemImage: "checkmark.circle")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }

                recipeBlock(title: "Ingredients") {
                    if original.ingredients.isEmpty {
                        Text("No ingredients listed.")
                            .foregroundStyle(.secondary)
                    } else {
                        ingredientProgress(original)
                        ForEach(Array(original.ingredients.enumerated()), id: \.offset) { index, ingredient in
                            let shown = recipe.ingredients.indices.contains(index) ? recipe.ingredients[index] : ingredient
                            IngredientCheckRow(
                                ingredient: ingredient,
                                checked: ingredientChecks.isChecked(
                                    recipeID: recipeID,
                                    index: index,
                                    ingredient: ingredient,
                                    ingredients: original.ingredients
                                ),
                                displayLine: shown.line
                            ) {
                                ingredientChecks.toggle(
                                    recipeID: recipeID,
                                    index: index,
                                    ingredient: ingredient,
                                    ingredients: original.ingredients
                                )
                            }
                        }
                        if ingredientChecks.gatheredCount(recipeID: recipeID, ingredients: original.ingredients) > 0 {
                            Button("Uncheck all") {
                                ingredientChecks.clear(recipeID: recipeID)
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

                if hasSource(original) {
                    recipeBlock(title: "Source") {
                        sourceRow(original)
                    }
                }

                if original.canEdit != false {
                    sharingBlock(original)
                }
            }
            .padding(.horizontal, 20)
            .padding(.top, 12)
            .padding(.bottom, 24)
        }
    }

    @ViewBuilder
    private func servingsControl(_ recipe: Recipe) -> some View {
        if let base = recipe.servingCount {
            VStack(alignment: .leading, spacing: 8) {
                Text("Show amounts for")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.secondary)
                HStack(spacing: 10) {
                    Button {
                        Task { await changeServings((shownServings ?? base) - 1, base: base) }
                    } label: {
                        Image(systemName: "minus")
                            .frame(width: 44, height: 44)
                    }
                    .buttonStyle(.bordered)
                    .disabled((shownServings ?? base) <= 0.25)
                    Text(servingsLabel(shownServings ?? base))
                        .font(.headline)
                        .frame(minWidth: 72)
                    Button {
                        Task { await changeServings((shownServings ?? base) + 1, base: base) }
                    } label: {
                        Image(systemName: "plus")
                            .frame(width: 44, height: 44)
                    }
                    .buttonStyle(.bordered)
                }
                Text("Changing this scales the amounts on this page. It does not save a new recipe.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func servingsLabel(_ value: Double) -> String {
        if value == floor(value) {
            return "\(Int(value))"
        }
        return String(format: "%g", value)
    }

    private func sharingBlock(_ recipe: Recipe) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Button {
                sharingOpen.toggle()
            } label: {
                HStack {
                    Text("Sharing")
                        .font(Brand.title(.title3).weight(.semibold))
                        .foregroundStyle(.primary)
                    Spacer()
                    Text(sharingOpen ? "Close" : "Open")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                }
            }
            .buttonStyle(.plain)

            if sharingOpen {
                Text(recipe.share?.orgName.isEmpty == false
                     ? "This recipe belongs to \(recipe.share?.orgName ?? "")."
                     : "This recipe belongs to a family unit.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                shareChoice("Only this family unit", value: "org")
                shareChoice("Chosen family units", value: "shared")
                shareChoice("Everyone on this server", value: "community")
                if shareVisibility == "shared" {
                    ForEach(session.orgs.filter { $0.id != recipe.share?.orgId }) { org in
                        Button {
                            if shareOrgIDs.contains(org.id) {
                                shareOrgIDs.remove(org.id)
                            } else {
                                shareOrgIDs.insert(org.id)
                            }
                        } label: {
                            HStack {
                                Text(org.name)
                                    .foregroundStyle(.primary)
                                Spacer()
                                if shareOrgIDs.contains(org.id) {
                                    Image(systemName: "checkmark")
                                        .foregroundStyle(Color.accentColor)
                                }
                            }
                            .padding(12)
                            .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        }
                        .buttonStyle(.plain)
                    }
                }
                Button {
                    Task { await saveShare() }
                } label: {
                    Text(savingShare ? "Saving…" : "Save sharing")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .disabled(savingShare)
                if !shareNote.isEmpty {
                    Text(shareNote)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func shareChoice(_ title: String, value: String) -> some View {
        Button {
            shareVisibility = value
        } label: {
            HStack {
                Text(title)
                    .foregroundStyle(.primary)
                Spacer()
                if shareVisibility == value {
                    Image(systemName: "checkmark")
                        .foregroundStyle(Color.accentColor)
                }
            }
            .padding(12)
            .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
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
        let gathered = ingredientChecks.gatheredCount(recipeID: recipeID, ingredients: recipe.ingredients)
        return Text(gathered == 0
                    ? "Tap an ingredient when you have it."
                    : "\(gathered) of \(recipe.ingredients.count) gathered")
            .font(.subheadline)
            .foregroundStyle(.secondary)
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
            if let recipe {
                ingredientChecks.replace(
                    recipeID: recipeID,
                    keys: ingredientChecks.keys(recipeID: recipeID, ingredients: recipe.ingredients),
                    ingredients: recipe.ingredients
                )
                applyShare(recipe)
                if let shownServings, let base = recipe.servingCount, shownServings != base {
                    scaledRecipe = try await session.api.recipe(id: recipeID, servings: shownServings)
                } else {
                    shownServings = recipe.servingCount
                    scaledRecipe = nil
                }
            }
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
            scaledRecipe = nil
            shownServings = recipe?.servingCount
            if let recipe { applyShare(recipe) }
            ingredientChecks.clear(recipeID: recipeID)
            cookedMessage = "Marked as cooked today."
            cookError = ""
        } catch {
            cookError = error.localizedDescription
        }
    }

    private func applyShare(_ recipe: Recipe) {
        let share = recipe.share ?? RecipeShare()
        shareVisibility = share.visibility.isEmpty ? "org" : share.visibility
        shareOrgIDs = Set(share.sharedOrgIds)
    }

    @MainActor
    private func changeServings(_ value: Double, base: Double) async {
        let next = max(0.25, value)
        shownServings = next
        if next == base {
            scaledRecipe = nil
            return
        }
        do {
            scaledRecipe = try await session.api.recipe(id: recipeID, servings: next)
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    @MainActor
    private func saveShare() async {
        savingShare = true
        shareNote = ""
        defer { savingShare = false }
        do {
            let saved = try await session.api.shareRecipe(
                id: recipeID,
                visibility: shareVisibility,
                sharedOrgIds: Array(shareOrgIDs)
            )
            recipe = saved
            applyShare(saved)
            shareNote = "Sharing saved."
        } catch {
            shareNote = error.localizedDescription
        }
    }
}
