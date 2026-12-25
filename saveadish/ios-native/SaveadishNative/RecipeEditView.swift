import PhotosUI
import SwiftUI
import UIKit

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
    @State private var photoName: String
    @State private var photoUrl: String
    @State private var photoItem: PhotosPickerItem?
    @State private var showingCamera = false
    @State private var photoBusy = false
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
        _photoName = State(initialValue: recipe.photoName ?? "")
        _photoUrl = State(initialValue: recipe.photoUrl)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    photoCard
                    detailsCard
                    if !categories.isEmpty {
                        categoriesCard
                    }
                    ingredientsCard
                    stepsCard
                    notesCard
                    if !errorMessage.isEmpty {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                            .padding(16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }
                }
                .padding(16)
            }
            .bookBackground()
            .navigationTitle("Edit recipe")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                        .disabled(saving || photoBusy)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        Task { await save() }
                    }
                    .disabled(saving || photoBusy || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .task { await loadCategories() }
            .fullScreenCover(isPresented: $showingCamera) {
                CameraPhotoPicker(
                    onImage: { image in
                        showingCamera = false
                        Task { await attachPhoto(image: image) }
                    },
                    onCancel: { showingCamera = false }
                )
                .ignoresSafeArea()
            }
            .onChange(of: photoItem) { _, item in
                guard let item else { return }
                Task { await attachPhoto(item: item) }
            }
        }
    }

    private var photoCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Photo")
                .font(Brand.title(.title3).weight(.semibold))
            if !photoUrl.isEmpty {
                RecipeRemoteImage(photoPath: photoUrl)
                    .frame(maxWidth: .infinity)
                    .frame(height: 180)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            } else {
                Text("No photo yet.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            if photoBusy {
                HStack(spacing: 8) {
                    ProgressView()
                    Text("Saving the photo…")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            Button {
                showingCamera = true
            } label: {
                Label(photoUrl.isEmpty ? "Take photo" : "Replace with a photo", systemImage: "camera")
                    .font(.headline)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .disabled(saving || photoBusy)
            PhotosPicker(selection: $photoItem, matching: .images) {
                Label("Choose photo", systemImage: "photo")
                    .font(.headline)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(saving || photoBusy)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var detailsCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Recipe")
                .font(Brand.title(.title3).weight(.semibold))
            editField("Title", text: $title)
            editField("Servings", text: $servings)
            editField("Prep time", text: $prepTime)
            editField("Cook time", text: $cookTime)
            editField("Total time", text: $totalTime)
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var categoriesCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Categories")
                .font(Brand.title(.title3).weight(.semibold))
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
                    .padding(12)
                    .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var ingredientsCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Ingredients")
                .font(Brand.title(.title3).weight(.semibold))
            TextEditor(text: $ingredientLines)
                .scrollContentBackground(.hidden)
                .frame(minHeight: 140)
                .padding(8)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            Text("One ingredient per line.")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var stepsCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Steps")
                .font(Brand.title(.title3).weight(.semibold))
            ForEach($steps) { $step in
                VStack(alignment: .leading, spacing: 8) {
                    TextField("Step", text: $step.text, axis: .vertical)
                    TextField("Timer minutes", text: timerBinding($step))
                        .keyboardType(.decimalPad)
                        .textInputAutocapitalization(.never)
                }
                .padding(12)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
            Button("Add a step") {
                steps.append(DraftStep(text: "", timerMinutes: nil))
            }
            .font(.subheadline.weight(.semibold))
            Text("Leave the timer blank if that step does not need one.")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var notesCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Notes")
                .font(Brand.title(.title3).weight(.semibold))
            TextEditor(text: $notes)
                .scrollContentBackground(.hidden)
                .frame(minHeight: 90)
                .padding(8)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func editField(_ title: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            TextField(title, text: text)
                .padding(12)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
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

    private func attachPhoto(item: PhotosPickerItem) async {
        photoItem = nil
        guard let jpeg = await RecipePhotoData.jpeg(from: item) else {
            errorMessage = "That photo could not be read."
            return
        }
        await attachPhoto(jpeg: jpeg)
    }

    private func attachPhoto(image: UIImage) async {
        guard let jpeg = RecipePhotoData.jpeg(from: image) else {
            errorMessage = "That photo could not be read."
            return
        }
        await attachPhoto(jpeg: jpeg)
    }

    private func attachPhoto(jpeg: Data) async {
        photoBusy = true
        errorMessage = ""
        defer { photoBusy = false }
        do {
            let draft = try await RecipePhotoImport.photoDraft(jpeg: jpeg, api: session.api)
            photoName = draft.photoName ?? ""
            photoUrl = draft.photoUrl ?? ""
        } catch {
            errorMessage = error.localizedDescription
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

        let draft: [String: Any] = [
            "title": trimmedTitle,
            "servings": servings.trimmingCharacters(in: .whitespacesAndNewlines),
            "prep_time": prepTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "cook_time": cookTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "total_time": totalTime.trimmingCharacters(in: .whitespacesAndNewlines),
            "notes": notes.trimmingCharacters(in: .whitespacesAndNewlines),
            "source_url": recipe.sourceUrl,
            "source_name": recipe.sourceName,
            "photo_name": photoName,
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
