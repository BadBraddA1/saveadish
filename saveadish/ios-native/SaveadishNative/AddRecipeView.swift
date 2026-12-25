import PhotosUI
import SwiftUI
import UIKit

struct AddRecipeView: View {
    @EnvironmentObject var session: SessionStore
    @Environment(\.colorScheme) private var scheme

    @State private var method: AddRecipeMethod = .link
    @State private var phase: AddRecipePhase = .input
    @State private var linkText = ""
    @State private var pasteText = ""
    @State private var title = ""
    @State private var ingredientsText = ""
    @State private var stepsText = ""
    @State private var importStatus = ""
    @State private var errorMessage = ""
    @State private var savedTitle = ""
    @State private var busy = false
    @State private var pollTask: Task<Void, Never>?
    @State private var photoItem: PhotosPickerItem?
    @State private var showingCamera = false
    @State private var importID = ""
    @State private var photoName = ""
    @State private var photoUrl = ""
    @State private var sourceUrl = ""
    @State private var sourceName = ""
    @State private var notes = ""
    @State private var rawImport = ""
    @State private var warnings: [String] = []

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    if phase != .saved {
                        methodCard
                    }

                    switch phase {
                    case .input:
                        inputCard
                    case .importing:
                        importingCard
                    case .review:
                        reviewCards
                    case .saved:
                        savedCard
                    }

                    if !errorMessage.isEmpty {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                            .padding(16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
            .bookBackground()
            .navigationTitle(navigationTitle)
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                if phase == .review {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Save") {
                            Task { await saveRecipe() }
                        }
                        .disabled(busy || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
        }
        .onDisappear {
            pollTask?.cancel()
        }
        .fullScreenCover(isPresented: $showingCamera) {
            CameraPhotoPicker(
                onImage: { image in
                    showingCamera = false
                    Task { await startPhotoImport(image: image) }
                },
                onCancel: { showingCamera = false }
            )
            .ignoresSafeArea()
        }
        .onChange(of: photoItem) { _, item in
            guard let item else { return }
            Task { await startPhotoImport(item: item) }
        }
    }

    private var navigationTitle: String {
        switch phase {
        case .input, .importing:
            return "Add recipe"
        case .review:
            return "Review recipe"
        case .saved:
            return "Saved"
        }
    }

    private var methodCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("How to add")
                .font(Brand.title(.title3).weight(.semibold))
            HStack(spacing: 8) {
                ForEach(AddRecipeMethod.allCases) { item in
                    methodChip(item)
                }
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func methodChip(_ item: AddRecipeMethod) -> some View {
        let selected = method == item
        return Button {
            guard method != item else { return }
            method = item
            resetForMethod(item)
        } label: {
            Text(item.title)
                .font(.subheadline.weight(.semibold))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 10)
        }
        .buttonStyle(.plain)
        .foregroundStyle(selected ? Color("AccentInk") : Color.primary)
        .background(selected ? Color.accentColor : Brand.paper(scheme), in: Capsule())
        .disabled(busy || phase == .importing)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder
    private var inputCard: some View {
        switch method {
        case .link:
            VStack(alignment: .leading, spacing: 14) {
                Text("Link")
                    .font(Brand.title(.title3).weight(.semibold))
                labeledField("Recipe or video link") {
                    TextField("https://", text: $linkText)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .keyboardType(.URL)
                        .textContentType(.URL)
                        .disabled(busy)
                }
                Text("Paste a recipe or video link. Saveadish will read it, then you can review before saving.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Button {
                    Task { await startLinkImport() }
                } label: {
                    Label("Read this link", systemImage: "link")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(busy || linkText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        case .photo:
            VStack(alignment: .leading, spacing: 14) {
                Text("Photo")
                    .font(Brand.title(.title3).weight(.semibold))
                Text("A recipe card, a screenshot, or a page from a book.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Button {
                    showingCamera = true
                } label: {
                    Label("Take photo", systemImage: "camera")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(busy)
                PhotosPicker(selection: $photoItem, matching: .images) {
                    Label("Choose photo", systemImage: "photo")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(busy)
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        case .paste:
            VStack(alignment: .leading, spacing: 14) {
                Text("Paste")
                    .font(Brand.title(.title3).weight(.semibold))
                labeledField("Recipe text") {
                    TextEditor(text: $pasteText)
                        .scrollContentBackground(.hidden)
                        .frame(minHeight: 180)
                        .disabled(busy)
                }
                Text("Paste the recipe text. You can edit the title, ingredients, and steps before saving.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Button {
                    Task { await startPasteImport() }
                } label: {
                    Label("Read this text", systemImage: "doc.on.clipboard")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(busy || pasteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        case .type:
            EmptyView()
        }
    }

    private var importingCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                ProgressView()
                VStack(alignment: .leading, spacing: 4) {
                    Text("Reading the recipe")
                        .font(Brand.title(.headline).weight(.semibold))
                    Text(importStatus.isEmpty ? "Working on the import" : importStatus)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            Text("This can take a minute for a video or photo. Stay on this screen.")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var reviewCards: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !photoUrl.isEmpty {
                RecipeRemoteImage(photoPath: photoUrl)
                    .frame(maxWidth: .infinity)
                    .frame(height: 180)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
            if !warnings.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Check these before saving.")
                        .font(.subheadline.weight(.semibold))
                    ForEach(warnings, id: \.self) { warning in
                        Text(warning)
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
            VStack(alignment: .leading, spacing: 14) {
                Text("Title")
                    .font(Brand.title(.title3).weight(.semibold))
                labeledField("Recipe title") {
                    TextField("Recipe title", text: $title)
                        .disabled(busy)
                }
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

            VStack(alignment: .leading, spacing: 14) {
                Text("Ingredients")
                    .font(Brand.title(.title3).weight(.semibold))
                labeledField("One ingredient per line") {
                    TextEditor(text: $ingredientsText)
                        .scrollContentBackground(.hidden)
                        .frame(minHeight: 160)
                        .disabled(busy)
                }
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

            VStack(alignment: .leading, spacing: 14) {
                Text("Steps")
                    .font(Brand.title(.title3).weight(.semibold))
                labeledField("One step per line") {
                    TextEditor(text: $stepsText)
                        .scrollContentBackground(.hidden)
                        .frame(minHeight: 160)
                        .disabled(busy)
                }
            }
            .padding(16)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

            VStack(spacing: 10) {
                Button {
                    Task { await saveRecipe() }
                } label: {
                    Label("Save recipe", systemImage: "checkmark")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(busy || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                Button("Start over") {
                    resetForMethod(method)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(busy)
            }
        }
    }

    private var savedCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            Label("Saved recipe", systemImage: "checkmark.circle.fill")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(Color.accentColor)
            Text(savedTitle)
                .font(Brand.title(.title).weight(.semibold))
            Button {
                method = .link
                resetForMethod(.link)
            } label: {
                Label("Add another recipe", systemImage: "plus")
                    .font(.headline)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func labeledField<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            content()
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
    }

    private func resetForMethod(_ newMethod: AddRecipeMethod) {
        pollTask?.cancel()
        pollTask = nil
        busy = false
        errorMessage = ""
        importStatus = ""
        savedTitle = ""
        title = ""
        ingredientsText = ""
        stepsText = ""
        photoItem = nil
        importID = ""
        photoName = ""
        photoUrl = ""
        sourceUrl = ""
        sourceName = ""
        notes = ""
        rawImport = ""
        warnings = []
        if newMethod == .type {
            phase = .review
        } else {
            phase = .input
        }
    }

    private func startLinkImport() async {
        let url = linkText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !url.isEmpty else { return }
        await startImport(url: url, text: nil)
    }

    private func startPasteImport() async {
        let text = pasteText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        await startImport(url: nil, text: text)
    }

    private func startPhotoImport(item: PhotosPickerItem) async {
        photoItem = nil
        guard let jpeg = await RecipePhotoData.jpeg(from: item) else {
            errorMessage = "That photo could not be read."
            return
        }
        await startPhotoImport(jpeg: jpeg)
    }

    private func startPhotoImport(image: UIImage) async {
        guard let jpeg = RecipePhotoData.jpeg(from: image) else {
            errorMessage = "That photo could not be read."
            return
        }
        await startPhotoImport(jpeg: jpeg)
    }

    private func startPhotoImport(jpeg: Data) async {
        pollTask?.cancel()
        errorMessage = ""
        busy = true
        phase = .importing
        importStatus = "Sending the photo"
        do {
            let job = try await session.api.startPhotoImport(jpeg: jpeg)
            busy = false
            pollTask = Task { await pollImport(id: job.id) }
        } catch {
            busy = false
            phase = .input
            errorMessage = error.localizedDescription
        }
    }

    private func startImport(url: String?, text: String?) async {
        pollTask?.cancel()
        errorMessage = ""
        busy = true
        phase = .importing
        importStatus = "Starting the import"
        do {
            let job = try await session.api.startImport(url: url, text: text)
            busy = false
            pollTask = Task { await pollImport(id: job.id) }
        } catch {
            busy = false
            phase = .input
            errorMessage = error.localizedDescription
        }
    }

    private func pollImport(id: String) async {
        let deadline = Date().addingTimeInterval(240)
        while !Task.isCancelled {
            if Date() > deadline {
                phase = .input
                errorMessage = "The import took too long. Try again, or type the recipe in."
                return
            }
            do {
                let snapshot = try await loadImport(id: id)
                importStatus = snapshot.progressLabel
                switch snapshot.outcome {
                case .waiting:
                    try await Task.sleep(nanoseconds: 800_000_000)
                case .ready:
                    applyReview(snapshot)
                    phase = .review
                    return
                case .failed:
                    phase = .input
                    errorMessage = snapshot.errorMessage
                    return
                case .saved:
                    phase = .input
                    errorMessage = "This import is already in the book."
                    return
                }
            } catch is CancellationError {
                return
            } catch {
                phase = .input
                errorMessage = error.localizedDescription
                return
            }
        }
    }

    private func loadImport(id: String) async throws -> ImportSnapshot {
        do {
            let job = try await session.api.importJob(id: id)
            return ImportSnapshot(job: job)
        } catch {
            return try await loadImportFromRawJSON(id: id, fallbackError: error)
        }
    }

    private func loadImportFromRawJSON(id: String, fallbackError: Error) async throws -> ImportSnapshot {
        guard let url = URL(string: "/api/imports/\(id)", relativeTo: session.api.baseURL)?.absoluteURL else {
            throw fallbackError
        }
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if !session.api.token.isEmpty {
            request.setValue("Bearer \(session.api.token)", forHTTPHeaderField: "Authorization")
        }
        let (data, response) = try await URLSession.shared.data(for: request)
        let statusCode = (response as? HTTPURLResponse)?.statusCode ?? 0
        if !(200..<300).contains(statusCode) {
            throw fallbackError
        }
        guard
            let root = try JSONSerialization.jsonObject(with: data) as? [String: Any],
            let job = root["import"] as? [String: Any]
        else {
            throw fallbackError
        }
        return ImportSnapshot(rawJob: job)
    }

    private func applyReview(_ snapshot: ImportSnapshot) {
        title = snapshot.title
        ingredientsText = snapshot.ingredientLines.joined(separator: "\n")
        stepsText = snapshot.stepLines.joined(separator: "\n")
        importID = snapshot.id
        photoName = snapshot.photoName
        photoUrl = snapshot.photoUrl
        sourceUrl = snapshot.sourceUrl
        sourceName = snapshot.sourceName
        notes = snapshot.notes
        rawImport = snapshot.rawImport
        warnings = snapshot.warnings
        errorMessage = ""
    }

    private func saveRecipe() async {
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTitle.isEmpty else {
            errorMessage = "Give the recipe a title before saving."
            return
        }
        errorMessage = ""
        busy = true
        defer { busy = false }
        let ingredients = lines(from: ingredientsText)
        let steps = lines(from: stepsText)
        do {
            var draft: [String: Any] = [
                "title": trimmedTitle,
                "ingredients": ingredients,
                "steps": steps,
            ]
            if !photoName.isEmpty { draft["photo_name"] = photoName }
            if !sourceUrl.isEmpty { draft["source_url"] = sourceUrl }
            if !sourceName.isEmpty { draft["source_name"] = sourceName }
            if !notes.isEmpty { draft["notes"] = notes }
            if !rawImport.isEmpty { draft["raw_import"] = rawImport }
            if !importID.isEmpty { draft["import_id"] = importID }
            let recipe = try await session.api.saveRecipe(draft)
            savedTitle = recipe.title.isEmpty ? trimmedTitle : recipe.title
            phase = .saved
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    private func lines(from text: String) -> [String] {
        text
            .components(separatedBy: .newlines)
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
    }
}

private enum AddRecipeMethod: String, CaseIterable, Identifiable {
    case link
    case photo
    case paste
    case type

    var id: String { rawValue }

    var title: String {
        switch self {
        case .link: return "Link"
        case .photo: return "Photo"
        case .paste: return "Paste"
        case .type: return "Type"
        }
    }
}

private enum AddRecipePhase {
    case input
    case importing
    case review
    case saved
}

private enum ImportOutcome {
    case waiting
    case ready
    case failed
    case saved
}

private struct ImportSnapshot {
    var id: String
    var status: String
    var progress: String
    var error: String
    var title: String
    var ingredientLines: [String]
    var stepLines: [String]
    var photoName: String
    var photoUrl: String
    var sourceUrl: String
    var sourceName: String
    var notes: String
    var rawImport: String
    var warnings: [String]

    var progressLabel: String {
        if !progress.isEmpty { return progress }
        switch status {
        case "queued": return "Waiting to start"
        case "running": return "Reading the recipe"
        default: return status
        }
    }

    var errorMessage: String {
        let trimmed = error.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? "The import failed." : trimmed
    }

    var outcome: ImportOutcome {
        switch status {
        case "queued", "running":
            return .waiting
        case "done", "ready", "review":
            return .ready
        case "failed", "error":
            return .failed
        case "saved":
            return .saved
        default:
            if !title.isEmpty || !ingredientLines.isEmpty || !stepLines.isEmpty {
                return .ready
            }
            return .waiting
        }
    }

    init(job: ImportJob) {
        id = job.id
        status = job.status.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        progress = ""
        error = job.error ?? ""
        title = job.draft?.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        ingredientLines = (job.draft?.ingredients ?? []).map(\.line).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        stepLines = (job.draft?.steps ?? []).map(\.text).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        photoName = job.draft?.photoName?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        photoUrl = job.draft?.photoUrl?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        sourceUrl = job.draft?.sourceUrl?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        sourceName = job.draft?.sourceName?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        notes = job.draft?.notes?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        rawImport = job.draft?.rawImport ?? ""
        warnings = (job.draft?.warnings ?? []).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
    }

    init(rawJob: [String: Any]) {
        id = ((rawJob["id"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        status = ((rawJob["status"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        progress = ((rawJob["progress"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if let text = rawJob["error"] as? String {
            error = text
        } else {
            error = ""
        }
        let draft = rawJob["draft"] as? [String: Any]
        title = ((draft?["title"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        photoName = ((draft?["photo_name"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        photoUrl = ((draft?["photo_url"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        sourceUrl = ((draft?["source_url"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        sourceName = ((draft?["source_name"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        notes = ((draft?["notes"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        rawImport = (draft?["raw_import"] as? String) ?? ""
        warnings = ((draft?["warnings"] as? [String]) ?? []).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        ingredientLines = Self.stringLines(
            preferred: draft?["ingredient_lines"],
            fallback: draft?["ingredients"],
            objectKeys: ["original", "text", "item"]
        )
        stepLines = Self.stringLines(
            preferred: draft?["step_lines"],
            fallback: draft?["steps"],
            objectKeys: ["text", "original"]
        )
    }

    private static func stringLines(preferred: Any?, fallback: Any?, objectKeys: [String]) -> [String] {
        let preferredLines = lines(from: preferred, objectKeys: objectKeys)
        if !preferredLines.isEmpty { return preferredLines }
        return lines(from: fallback, objectKeys: objectKeys)
    }

    private static func lines(from value: Any?, objectKeys: [String]) -> [String] {
        if let text = value as? String {
            return text
                .components(separatedBy: .newlines)
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
        }
        guard let items = value as? [Any] else { return [] }
        return items.compactMap { item in
            if let text = item as? String {
                let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                return trimmed.isEmpty ? nil : trimmed
            }
            guard let object = item as? [String: Any] else { return nil }
            for key in objectKeys {
                if let text = object[key] as? String {
                    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !trimmed.isEmpty { return trimmed }
                }
            }
            let parts = ["amount", "unit", "item"].compactMap { key -> String? in
                guard let text = object[key] as? String else { return nil }
                let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                return trimmed.isEmpty ? nil : trimmed
            }
            let joined = parts.joined(separator: " ")
            return joined.isEmpty ? nil : joined
        }
    }
}
