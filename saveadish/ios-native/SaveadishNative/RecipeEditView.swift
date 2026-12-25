import SwiftUI

struct RecipeEditView: View {
    @EnvironmentObject private var session: SessionStore
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme

    let recipe: Recipe
    let onSaved: (Recipe) -> Void

    @State private var title: String
    @State private var servings: String
    @State private var prepTime: String
    @State private var cookTime: String
    @State private var totalTime: String
    @State private var notes: String
    @State private var ingredientLines: String
    @State private var steps: [DraftStep]
    @State private var categories: [Category] = []
    @State private var selectedCategoryIDs: Set<Int>
    @State private var saving = false
    @State private var errorMessage = ""

    init(recipe: Recipe, onSaved: @escaping (Recipe) -> Void) {
        self.recipe = recipe
        self.onSaved = onSaved
        _title = State(initialValue: recipe.title)
        _servings = State(initialValue: recipe.servings)
        _prepTime = State(initialValue: recipe.prepTime)
        _cookTime = State(initialValue: recipe.cookTime)
        _totalTime = State(initialValue: recipe.totalTime)
        _notes = State(initialValue: recipe.notes)
        _ingredientLines = State(initialValue: recipe.ingredients.map(\.line).joined(separator: "\n"))
        _steps = State(initialValue: recipe.steps.map { DraftStep(text: $0.text, timerMinutes: $0.timerMinutes) })
        _selectedCategoryIDs = State(initialValue: Set(recipe.categories.map(\.id)))
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("Recipe") {
                    TextField("Title", text: $title)
                    TextField("Servings", text: $servings)
                    TextField("Prep time", text: $prepTime)
                    TextField("Cook time", text: $cookTime)
                    TextField("Total time", text: $totalTime)
                }

                if !categories.isEmpty {
                    Section("Categories") {
                        ForEach(categories) { category in
                            Button {
                                if selectedCategoryIDs.contains(category.id) {
                                    selectedCategoryIDs.remove(category.id)
                                } else {
                                    selectedCategoryIDs.insert(category.id)
                                }
                            } label: {
                                HStack {
                                    Text(category.name)
                                        .foregroundStyle(.primary)
                                    Spacer()
                                    if selectedCategoryIDs.contains(category.id) {
                                        Image(systemName: "checkmark")
                                            .foregroundStyle(Color.accentColor)
                                    }
                                }
                            }
                        }
                    }
                }

                Section {
                    TextEditor(text: $ingredientLines)
                        .frame(minHeight: 140)
                } header: {
                    Text("Ingredients")
                } footer: {
                    Text("One ingredient per line.")
                }

                Section {
                    ForEach($steps) { $step in
                        VStack(alignment: .leading, spacing: 8) {
                            TextField("Step", text: $step.text, axis: .vertical)
                            TextField("Timer minutes", text: timerBinding($step))
                                .keyboardType(.decimalPad)
                                .textInputAutocapitalization(.never)
                        }
                        .padding(.vertical, 4)
                    }
                    .onDelete { steps.remove(atOffsets: $0) }
                    Button("Add a step") {
                        steps.append(DraftStep(text: "", timerMinutes: nil))
                    }
                } header: {
                    Text("Steps")
                } footer: {
                    Text("Leave the timer blank if that step does not need one.")
                }

                Section("Notes") {
                    TextEditor(text: $notes)
                        .frame(minHeight: 90)
                }

                if !errorMessage.isEmpty {
                    Section {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Brand.paper(scheme))
            .navigationTitle("Edit recipe")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                        .disabled(saving)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        Task { await save() }
                    }
                    .disabled(saving || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .task { await loadCategories() }
        }
    }

    private func timerBinding(_ step: Binding<DraftStep>) -> Binding<String> {
        Binding(
            get: {
                guard let minutes = step.wrappedValue.timerMinutes, minutes > 0 else { return "" }
                if minutes == floor(minutes) { return String(Int(minutes)) }
                return String(minutes)
            },
            set: { value in
                let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
                step.wrappedValue.timerMinutes = trimmed.isEmpty ? nil : Double(trimmed)
            }
        )
    }

    private func loadCategories() async {
        do {
            let response = try await session.api.recipes()
            categories = response.categories.sorted {
                ($0.sortOrder ?? Int.max, $0.name) < ($1.sortOrder ?? Int.max, $1.name)
            }
        } catch {
            if categories.isEmpty {
                categories = recipe.categories
            }
        }
    }

    private func save() async {
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTitle.isEmpty else {
            errorMessage = "Give the recipe a title before saving."
            return
        }
        saving = true
        errorMessage = ""
        defer { saving = false }

        let ingredients = ingredientLines
            .components(separatedBy: .newlines)
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
        let stepPayload: [[String: Any]] = steps.compactMap { step in
            let text = step.text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { return nil }
            var item: [String: Any] = ["text": text]
            if let minutes = step.timerMinutes, minutes > 0 {
                item["timer_minutes"] = minutes
            }
            return item
        }

        var draft: [String: Any] = [
            "title": trimmedTitle,
            "servings": servings.trimmingCharacters(in: .whitespacesAndNewlines),
            "prep_time": prepTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "cook_time": cookTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "total_time": totalTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "notes": notes.trimmingCharacters(in: .whitespacesAndNewlines),
            "source_url": recipe.sourceUrl,
            "source_name": recipe.sourceName,
            "photo_name": recipe.photoName ?? "",
            "raw_import": recipe.rawImport ?? "",
            "ingredients": ingredients,
            "steps": stepPayload,
            "category_ids": Array(selectedCategoryIDs),
        ]

        do {
            let saved = try await session.api.updateRecipe(id: recipe.id, draft: draft)
            onSaved(saved)
            dismiss()
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}

private struct DraftStep: Identifiable {
    let id = UUID()
    var text: String
    var timerMinutes: Double?
}
