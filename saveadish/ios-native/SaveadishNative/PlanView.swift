import SwiftUI

struct PlanView: View {
    @EnvironmentObject var session: SessionStore

    @State private var plan: MealPlan?
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""
    @State private var note = ""
    @State private var picking: PlanPickTarget?

    var body: some View {
        NavigationStack {
            List {
                statusSection
                weekSection
                suggestionsSection
            }
            .listStyle(.insetGrouped)
            .navigationTitle("This week")
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    if busy {
                        ProgressView()
                    }
                }
            }
            .refreshable { await load(quiet: true) }
            .task { await load(quiet: false) }
            .sheet(item: $picking) { target in
                RecipePickerSheet(
                    target: target,
                    hasRecipe: targetHasRecipe(target),
                    onPicked: { recipeId in
                        await assign(day: target.day, slot: target.slot, recipeId: recipeId)
                    },
                    onClear: {
                        await assign(day: target.day, slot: target.slot, recipeId: nil)
                    }
                )
                .environmentObject(session)
            }
        }
    }

    @ViewBuilder
    private var statusSection: some View {
        if !note.isEmpty {
            Section {
                Text(note)
                    .foregroundStyle(.secondary)
            }
        }
        if !errorMessage.isEmpty, plan != nil {
            Section {
                Label(errorMessage, systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.red)
                Button("Try again") {
                    Task { await load(quiet: false) }
                }
            }
        }
    }

    @ViewBuilder
    private var weekSection: some View {
        if loading && plan == nil {
            Section {
                HStack {
                    Spacer()
                    ProgressView("Loading this week…")
                    Spacer()
                }
                .padding(.vertical, 24)
            }
        } else if let plan {
            Section {
                Text(weekRange(plan))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                Text("Choose a recipe for each day.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }

            if plan.days.isEmpty {
                Section {
                    ContentUnavailableView(
                        "No days this week",
                        systemImage: "calendar",
                        description: Text("The server did not send any days for this week.")
                    )
                    .frame(maxWidth: .infinity)
                    .listRowBackground(Color.clear)
                }
            } else {
                ForEach(plan.days) { day in
                    Section {
                        dayRows(day, mealsPerDay: max(day.meals.count, 1))
                    } header: {
                        dayHeader(day)
                    }
                }
            }
        } else {
            Section {
                ContentUnavailableView(
                    "Could not load this week",
                    systemImage: "exclamationmark.triangle",
                    description: Text(errorMessage.isEmpty ? "Try again in a moment." : errorMessage)
                )
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
                Button("Try again") {
                    Task { await load(quiet: false) }
                }
            }
        }
    }

    @ViewBuilder
    private var suggestionsSection: some View {
        if let plan, !plan.suggestions.isEmpty {
            Section {
                ForEach(plan.suggestions) { suggestion in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(suggestion.title)
                            .font(.headline)
                        if !suggestion.reason.isEmpty {
                            Text(suggestion.reason)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                        Button {
                            Task { await addSuggestion(suggestion) }
                        } label: {
                            Label("Add to this week", systemImage: "plus.circle")
                        }
                        .disabled(busy)
                    }
                    .padding(.vertical, 4)
                }
            } header: {
                Text("Suggestions")
            } footer: {
                Text("These meals have not been cooked lately.")
            }
        }
    }

    @ViewBuilder
    private func dayRows(_ day: PlanDay, mealsPerDay: Int) -> some View {
        let meals = mealsForDay(day)
        if meals.allSatisfy({ $0.recipe == nil }) {
            Button {
                openPicker(for: day, meal: meals.first)
            } label: {
                HStack {
                    Image(systemName: "calendar.badge.plus")
                        .foregroundStyle(.secondary)
                    Text("\(day.name) is open")
                        .foregroundStyle(.secondary)
                    Spacer()
                    Text("Choose")
                        .font(.subheadline)
                }
            }
            .disabled(busy)
        } else {
            ForEach(meals, id: \.slot) { meal in
                mealRow(day: day, meal: meal, showLabel: mealsPerDay > 1)
            }
        }
    }

    private func mealRow(day: PlanDay, meal: PlanMeal, showLabel: Bool) -> some View {
        Button {
            openPicker(for: day, meal: meal)
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Image(systemName: meal.recipe == nil ? "circle" : "fork.knife")
                    .foregroundStyle(meal.recipe == nil ? Color.secondary : Color.accentColor)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    if showLabel, !meal.label.isEmpty {
                        Text(meal.label)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    if let recipe = meal.recipe {
                        Text(recipe.title)
                            .font(.body)
                            .foregroundStyle(.primary)
                    } else {
                        Text(showLabel && !meal.label.isEmpty ? "\(meal.label) is open" : "\(day.name) is open")
                            .font(.body)
                            .foregroundStyle(.secondary)
                    }
                }
                Spacer()
                Image(systemName: "chevron.right")
                    .font(.footnote)
                    .foregroundStyle(.tertiary)
            }
        }
        .disabled(busy)
        .swipeActions(edge: .trailing, allowsFullSwipe: meal.recipe != nil) {
            if meal.recipe != nil {
                Button(role: .destructive) {
                    Task { await assign(day: day.day, slot: meal.slot, recipeId: nil) }
                } label: {
                    Label("Clear", systemImage: "xmark")
                }
            }
            Button {
                openPicker(for: day, meal: meal)
            } label: {
                Label("Choose", systemImage: "book")
            }
            .tint(Color.accentColor)
        }
    }

    private func dayHeader(_ day: PlanDay) -> some View {
        HStack {
            Text(day.name)
            Spacer()
            Text(prettyDate(day.date))
            if isToday(day.date) {
                Text("Today")
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(Color.accentColor.opacity(0.15), in: Capsule())
            }
        }
    }

    private func mealsForDay(_ day: PlanDay) -> [PlanMeal] {
        if day.meals.isEmpty {
            return [PlanMeal(label: "Meal", slot: 0, recipe: nil)]
        }
        return day.meals
    }

    private func openPicker(for day: PlanDay, meal: PlanMeal?) {
        let slot = meal?.slot ?? 0
        picking = PlanPickTarget(
            day: day.day,
            slot: slot,
            dayName: day.name,
            mealLabel: meal?.label ?? ""
        )
    }

    private func targetHasRecipe(_ target: PlanPickTarget) -> Bool {
        guard let plan else { return false }
        return plan.days
            .first(where: { $0.day == target.day })?
            .meals
            .first(where: { $0.slot == target.slot })?
            .recipe != nil
    }

    private func weekRange(_ plan: MealPlan) -> String {
        let start = prettyDate(plan.weekStart)
        let end = prettyDate(plan.weekEnd)
        if start.isEmpty && end.isEmpty { return "Current week" }
        if end.isEmpty { return start }
        return "\(start) – \(end)"
    }

    private func prettyDate(_ iso: String) -> String {
        guard let date = Self.isoDay.date(from: iso) else { return iso }
        return Self.displayDay.string(from: date)
    }

    private func isToday(_ iso: String) -> Bool {
        iso == Self.isoDay.string(from: Date())
    }

    private static let isoDay: DateFormatter = {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone.current
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }()

    private static let displayDay: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "MMM d"
        return formatter
    }()

    private func load(quiet: Bool) async {
        if !quiet {
            loading = true
            errorMessage = ""
        }
        do {
            plan = try await session.api.plan()
            if !quiet { errorMessage = "" }
        } catch {
            if !quiet || plan == nil {
                errorMessage = error.localizedDescription
            }
        }
        loading = false
    }

    private func assign(day: Int, slot: Int, recipeId: Int?) async -> Bool {
        guard let weekStart = plan?.weekStart, !weekStart.isEmpty else {
            errorMessage = "This week is not loaded yet."
            return false
        }
        busy = true
        errorMessage = ""
        note = ""
        do {
            plan = try await session.api.setPlanSlot(
                weekStart: weekStart,
                day: day,
                slot: slot,
                recipeId: recipeId
            )
            busy = false
            return true
        } catch {
            errorMessage = error.localizedDescription
            busy = false
            return false
        }
    }

    private func addSuggestion(_ suggestion: PlanSuggestion) async {
        guard let plan else { return }
        let empty = plan.days.lazy.compactMap { day -> (Int, Int)? in
            mealsForDay(day).first(where: { $0.recipe == nil }).map { (day.day, $0.slot) }
        }.first
        guard let empty else {
            errorMessage = "Every meal already has a recipe. Clear one first."
            return
        }
        let ok = await assign(day: empty.0, slot: empty.1, recipeId: suggestion.id)
        if ok {
            note = "Added \(suggestion.title) to the first open meal."
        }
    }
}

private struct PlanPickTarget: Identifiable, Hashable {
    var day: Int
    var slot: Int
    var dayName: String
    var mealLabel: String

    var id: String { "\(day)-\(slot)" }

    var title: String {
        if mealLabel.isEmpty || mealLabel == "Meal" {
            return dayName
        }
        return "\(dayName) \(mealLabel)"
    }
}

private struct RecipePickerSheet: View {
    @EnvironmentObject var session: SessionStore
    @Environment(\.dismiss) private var dismiss

    let target: PlanPickTarget
    let hasRecipe: Bool
    let onPicked: (Int) async -> Bool
    let onClear: () async -> Bool

    @State private var query = ""
    @State private var recipes: [Recipe] = []
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""

    var body: some View {
        NavigationStack {
            Group {
                if loading && recipes.isEmpty {
                    ProgressView("Loading recipes…")
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if recipes.isEmpty && !errorMessage.isEmpty {
                    ContentUnavailableView(
                        "Could not load recipes",
                        systemImage: "exclamationmark.triangle",
                        description: Text(errorMessage)
                    )
                } else if recipes.isEmpty {
                    ContentUnavailableView(
                        query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            ? "The book is empty"
                            : "No recipes match",
                        systemImage: "book",
                        description: Text(
                            query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                ? "Add a recipe first."
                                : "Try a different search."
                        )
                    )
                } else {
                    List(recipes) { recipe in
                        Button {
                            Task { await pick(recipe) }
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(recipe.title)
                                    .font(.body)
                                    .foregroundStyle(.primary)
                                if !recipe.totalTime.isEmpty {
                                    Text(recipe.totalTime)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                } else if !recipe.lastCooked.isEmpty {
                                    Text("Last cooked \(recipe.lastCooked)")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                        .disabled(busy)
                    }
                    .listStyle(.insetGrouped)
                }
            }
            .navigationTitle("Choose for \(target.title)")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: "Search recipes")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { dismiss() }
                        .disabled(busy)
                }
                if hasRecipe {
                    ToolbarItem(placement: .destructiveAction) {
                        Button("Clear", role: .destructive) {
                            Task { await clearSlot() }
                        }
                        .disabled(busy)
                    }
                }
            }
            .safeAreaInset(edge: .bottom) {
                if !errorMessage.isEmpty, !recipes.isEmpty {
                    Text(errorMessage)
                        .font(.footnote)
                        .foregroundStyle(.red)
                        .frame(maxWidth: .infinity)
                        .padding()
                        .background(.bar)
                }
            }
            .task(id: query) {
                await loadRecipes()
            }
        }
    }

    private func loadRecipes() async {
        loading = true
        errorMessage = ""
        let needle = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if !needle.isEmpty {
            try? await Task.sleep(nanoseconds: 250_000_000)
            if Task.isCancelled { return }
        }
        do {
            let response = try await session.api.recipes(query: needle)
            recipes = response.recipes
        } catch {
            errorMessage = error.localizedDescription
        }
        loading = false
    }

    private func pick(_ recipe: Recipe) async {
        busy = true
        errorMessage = ""
        let ok = await onPicked(recipe.id)
        busy = false
        if ok {
            dismiss()
        } else {
            errorMessage = "Could not place that recipe."
        }
    }

    private func clearSlot() async {
        busy = true
        errorMessage = ""
        let ok = await onClear()
        busy = false
        if ok {
            dismiss()
        } else {
            errorMessage = "Could not clear that meal."
        }
    }
}
