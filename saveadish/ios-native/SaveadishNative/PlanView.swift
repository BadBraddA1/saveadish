import SwiftUI

struct PlanView: View {
    @EnvironmentObject var session: SessionStore
    @Environment(\.colorScheme) private var scheme

    @State private var plan: MealPlan?
    @State private var selectedWeek = ""
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""
    @State private var note = ""
    @State private var picking: PlanPickTarget?
    @State private var dropTargetDay: Int?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    statusRows
                    weekContent
                    suggestionsContent
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
            .bookBackground()
            .navigationTitle(navigationTitle)
            .navigationBarTitleDisplayMode(.large)
            .navigationDestination(for: Int.self) { recipeID in
                RecipeDetailView(recipeID: recipeID)
            }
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

    private var navigationTitle: String {
        if selectedWeek.isEmpty { return "This week" }
        if let plan, isCurrentWeek(plan) { return "This week" }
        return "Week"
    }

    @ViewBuilder
    private var statusRows: some View {
        if !note.isEmpty {
            Text(note)
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        if !errorMessage.isEmpty, plan != nil {
            VStack(alignment: .leading, spacing: 8) {
                Label(errorMessage, systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.red)
                Button("Try again") {
                    Task { await load(quiet: false) }
                }
            }
        }
    }

    @ViewBuilder
    private var weekContent: some View {
        if loading && plan == nil {
            ProgressView("Loading this week…")
                .frame(maxWidth: .infinity)
                .padding(.vertical, 32)
        } else if let plan {
            weekIntro(plan)

            if plan.days.isEmpty {
                ContentUnavailableView(
                    "No days this week",
                    systemImage: "calendar",
                    description: Text("The server did not send any days for this week.")
                )
                .frame(maxWidth: .infinity)
            } else {
                Text("Tap a meal to open it. Drag a meal onto another day to move it.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                ForEach(plan.days) { day in
                    dayCard(day)
                }
            }
        } else {
            ContentUnavailableView(
                "Could not load this week",
                systemImage: "exclamationmark.triangle",
                description: Text(errorMessage.isEmpty ? "Try again in a moment." : errorMessage)
            )
            .frame(maxWidth: .infinity)
            Button("Try again") {
                Task { await load(quiet: false) }
            }
            .buttonStyle(.borderedProminent)
        }
    }

    private func weekIntro(_ plan: MealPlan) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center, spacing: 12) {
                Text(weekRange(plan))
                    .font(Brand.title(.title3).weight(.semibold))
                Spacer(minLength: 8)
                Button {
                    Task { await fillEmptyDays() }
                } label: {
                    Text("Auto")
                        .font(.subheadline.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                }
                .buttonStyle(.plain)
                .foregroundStyle(Color("AccentInk"))
                .background(Color.accentColor, in: Capsule())
                .disabled(busy || loading)
                .accessibilityLabel("Fill empty days")
                .accessibilityHint("Fills empty meals with recipes that have not been cooked lately.")
            }
            HStack(spacing: 8) {
                weekChip("Previous") {
                    selectedWeek = shiftWeek(plan.weekStart, days: -7)
                    Task { await load(quiet: false) }
                }
                weekChip("This week", selected: selectedWeek.isEmpty || isCurrentWeek(plan)) {
                    selectedWeek = ""
                    Task { await load(quiet: false) }
                }
                weekChip("Next") {
                    selectedWeek = shiftWeek(plan.weekStart, days: 7)
                    Task { await load(quiet: false) }
                }
            }
            Text("Choose a recipe for each day, move a meal, or fill the empty days.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func weekChip(_ title: String, selected: Bool = false, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 8)
        }
        .buttonStyle(.plain)
        .foregroundStyle(selected ? Color("AccentInk") : Color.primary)
        .background(selected ? Color.accentColor : Brand.paper(scheme), in: Capsule())
        .disabled(busy || loading)
    }

    private func dayCard(_ day: PlanDay) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            dayHeader(day)
            dayRows(day, mealsPerDay: max(day.meals.count, 1))
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(
                    dropTargetDay == day.day ? Color.accentColor : (isToday(day.date) ? Color.accentColor.opacity(0.45) : Color.clear),
                    lineWidth: 2
                )
        }
        .dropDestination(for: String.self) { payloads, _ in
            handleDrop(payloads, onto: day.day)
        } isTargeted: { targeted in
            dropTargetDay = targeted ? day.day : (dropTargetDay == day.day ? nil : dropTargetDay)
        }
    }

    @ViewBuilder
    private var suggestionsContent: some View {
        if let plan, !plan.suggestions.isEmpty {
            Text("Suggestions")
                .font(Brand.title(.title3).weight(.semibold))
                .padding(.top, 8)

            Text("These meals have not been cooked lately.")
                .font(.footnote)
                .foregroundStyle(.secondary)

            ForEach(plan.suggestions) { suggestion in
                VStack(alignment: .leading, spacing: 10) {
                    Text(suggestion.title)
                        .font(Brand.title(.headline).weight(.semibold))
                    if !suggestion.reason.isEmpty {
                        Text(suggestion.reason)
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    Button {
                        Task { await addSuggestion(suggestion) }
                    } label: {
                        Label("Add to this week", systemImage: "plus")
                            .font(.subheadline.weight(.semibold))
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.large)
                    .disabled(busy)
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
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
                HStack(spacing: 12) {
                    Image(systemName: "calendar.badge.plus")
                        .font(.title3)
                        .foregroundStyle(Color.accentColor)
                        .frame(width: 44, height: 44)
                        .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(day.name) is open")
                            .font(.body.weight(.semibold))
                            .foregroundStyle(.primary)
                        Text("Choose a recipe")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    Text("Choose")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                }
                .padding(10)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            .buttonStyle(.plain)
            .disabled(busy)
        } else {
            ForEach(meals, id: \.slot) { meal in
                mealRow(day: day, meal: meal, showLabel: mealsPerDay > 1)
            }
        }
    }

    @ViewBuilder
    private func mealRow(day: PlanDay, meal: PlanMeal, showLabel: Bool) -> some View {
        if let recipe = meal.recipe {
            NavigationLink(value: recipe.id) {
                mealLabel(day: day, meal: meal, showLabel: showLabel)
            }
            .buttonStyle(.plain)
            .disabled(busy)
            .draggable(movePayload(day: day.day, slot: meal.slot)) {
                Text(recipe.title)
                    .font(.body.weight(.semibold))
                    .padding(12)
                    .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
            .contextMenu {
                NavigationLink(value: recipe.id) {
                    Label("Open recipe", systemImage: "book")
                }
                Button {
                    openPicker(for: day, meal: meal)
                } label: {
                    Label("Change recipe", systemImage: "arrow.triangle.2.circlepath")
                }
                if day.day > 0 {
                    Button {
                        Task { await moveMeal(from: day.day, to: day.day - 1, slot: meal.slot) }
                    } label: {
                        Label("Earlier", systemImage: "arrow.up")
                    }
                }
                if day.day < 6 {
                    Button {
                        Task { await moveMeal(from: day.day, to: day.day + 1, slot: meal.slot) }
                    } label: {
                        Label("Later", systemImage: "arrow.down")
                    }
                }
                Button(role: .destructive) {
                    Task { await assign(day: day.day, slot: meal.slot, recipeId: nil) }
                } label: {
                    Label("Clear", systemImage: "xmark")
                }
            }
        } else {
            Button {
                openPicker(for: day, meal: meal)
            } label: {
                mealLabel(day: day, meal: meal, showLabel: showLabel)
            }
            .buttonStyle(.plain)
            .disabled(busy)
        }
    }

    private func mealLabel(day: PlanDay, meal: PlanMeal, showLabel: Bool) -> some View {
        HStack(alignment: .center, spacing: 12) {
            mealThumb(meal)
            VStack(alignment: .leading, spacing: 2) {
                if showLabel, !meal.label.isEmpty {
                    Text(meal.label)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                }
                if let recipe = meal.recipe {
                    Text(recipe.title)
                        .font(Brand.title(.headline).weight(.semibold))
                        .foregroundStyle(.primary)
                        .multilineTextAlignment(.leading)
                } else {
                    Text(showLabel && !meal.label.isEmpty ? "\(meal.label) is open" : "\(day.name) is open")
                        .font(.body.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 8)
            Image(systemName: "chevron.right")
                .font(.footnote.weight(.semibold))
                .foregroundStyle(.tertiary)
        }
        .padding(10)
        .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    @ViewBuilder
    private func mealThumb(_ meal: PlanMeal) -> some View {
        if let photo = meal.recipe?.photoUrl, !photo.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            RecipeRemoteImage(photoPath: photo)
                .frame(width: 56, height: 56)
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        } else {
            Image(systemName: meal.recipe == nil ? "circle" : "fork.knife")
                .font(.title3)
                .foregroundStyle(meal.recipe == nil ? Color.secondary : Color.accentColor)
                .frame(width: 56, height: 56)
                .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .accessibilityHidden(true)
        }
    }

    private func dayHeader(_ day: PlanDay) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(day.name)
                .font(Brand.title(.title3).weight(.semibold))
            Spacer()
            Text(prettyDate(day.date))
                .font(.subheadline)
                .foregroundStyle(.secondary)
            if isToday(day.date) {
                Text("Today")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(Color("AccentInk"))
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(Color.accentColor, in: Capsule())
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

    private func isCurrentWeek(_ plan: MealPlan) -> Bool {
        let today = Self.isoDay.string(from: Date())
        return plan.days.contains { $0.date == today }
    }

    private func shiftWeek(_ weekStart: String, days: Int) -> String {
        guard let date = Self.isoDay.date(from: weekStart),
              let shifted = Calendar.current.date(byAdding: .day, value: days, to: date)
        else {
            return weekStart
        }
        return Self.isoDay.string(from: shifted)
    }

    private func movePayload(day: Int, slot: Int) -> String {
        "\(day):\(slot)"
    }

    private func handleDrop(_ payloads: [String], onto day: Int) -> Bool {
        guard let raw = payloads.first else { return false }
        let parts = raw.split(separator: ":")
        guard parts.count == 2, let fromDay = Int(parts[0]), let slot = Int(parts[1]) else { return false }
        guard fromDay != day else { return false }
        Task { await moveMeal(from: fromDay, to: day, slot: slot) }
        return true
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
            plan = try await session.api.plan(week: selectedWeek.isEmpty ? nil : selectedWeek)
            if let plan {
                selectedWeek = plan.weekStart
            }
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

    private func moveMeal(from fromDay: Int, to toDay: Int, slot: Int) async {
        guard let weekStart = plan?.weekStart, !weekStart.isEmpty else {
            errorMessage = "This week is not loaded yet."
            return
        }
        busy = true
        errorMessage = ""
        note = ""
        do {
            plan = try await session.api.movePlanMeal(
                weekStart: weekStart,
                fromDay: fromDay,
                toDay: toDay,
                slot: slot
            )
            note = "Moved that meal."
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func fillEmptyDays() async {
        guard let weekStart = plan?.weekStart, !weekStart.isEmpty else {
            errorMessage = "This week is not loaded yet."
            return
        }
        busy = true
        errorMessage = ""
        note = ""
        do {
            let filled = try await session.api.autoPlan(weekStart: weekStart)
            plan = filled
            if filled.filledDays?.isEmpty == false {
                note = "Empty days are filled. Move anything that does not fit."
            } else {
                note = "Every day already has a meal, or there are no recipes left to add."
            }
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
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
    @Environment(\.colorScheme) private var scheme

    let target: PlanPickTarget
    let hasRecipe: Bool
    let onPicked: (Int) async -> Bool
    let onClear: () async -> Bool

    @State private var query = ""
    @State private var recipes: [Recipe] = []
    @State private var showAllRecipes = false
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""

    private var visibleRecipes: [Recipe] {
        let meals = recipes.filter(\.countsAsMeal)
        let others = recipes.filter { !$0.countsAsMeal }
        if showAllRecipes {
            return meals + others
        }
        return meals
    }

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
                } else if visibleRecipes.isEmpty {
                    ContentUnavailableView(
                        query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            ? (showAllRecipes ? "The book is empty" : "No meal recipes yet")
                            : "No recipes match",
                        systemImage: "book",
                        description: Text(
                            query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                ? "Add a recipe first, or show every recipe."
                                : "Try a different search."
                        )
                    )
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 12) {
                            Toggle("Show every recipe", isOn: $showAllRecipes)
                                .font(.subheadline.weight(.semibold))
                            ForEach(visibleRecipes) { recipe in
                                Button {
                                    Task { await pick(recipe) }
                                } label: {
                                    pickerRow(recipe)
                                }
                                .buttonStyle(.plain)
                                .disabled(busy)
                            }
                        }
                        .padding(.horizontal, 16)
                        .padding(.vertical, 12)
                    }
                }
            }
            .bookBackground()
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
                        .background(Brand.card(scheme))
                }
            }
            .task(id: query) {
                await loadRecipes()
            }
        }
    }

    private func pickerRow(_ recipe: Recipe) -> some View {
        HStack(alignment: .center, spacing: 14) {
            RecipeRemoteImage(photoPath: recipe.photoUrl)
                .frame(width: 56, height: 56)
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            VStack(alignment: .leading, spacing: 2) {
                Text(recipe.title)
                    .font(Brand.title(.headline).weight(.semibold))
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.leading)
                if !recipe.countsAsMeal {
                    Text("Not a meal")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else if !recipe.totalTime.isEmpty {
                    Text(recipe.totalTime)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else if !recipe.lastCooked.isEmpty {
                    Text("Last cooked \(recipe.lastCooked)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 8)
            Image(systemName: "plus.circle.fill")
                .font(.title3)
                .foregroundStyle(Color.accentColor)
        }
        .padding(12)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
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
