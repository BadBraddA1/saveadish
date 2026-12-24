import SwiftUI

struct AddRecipeView: View {
    @EnvironmentObject var session: SessionStore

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

    var body: some View {
        NavigationStack {
            Form {
                if phase != .saved {
                    Section {
                        Picker("How to add", selection: $method) {
                            ForEach(AddRecipeMethod.allCases) { item in
                                Text(item.title).tag(item)
                            }
                        }
                        .pickerStyle(.segmented)
                        .disabled(busy || phase == .importing)
                        .onChange(of: method) { _, newMethod in
                            resetForMethod(newMethod)
                        }
                    }
                }

                switch phase {
                case .input:
                    inputSection
                case .importing:
                    importingSection
                case .review:
                    reviewSection
                case .saved:
                    savedSection
                }

                if !errorMessage.isEmpty {
                    Section {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                    }
                }
            }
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

    @ViewBuilder
    private var inputSection: some View {
        switch method {
        case .link:
            Section {
                TextField("https://", text: $linkText)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    .disabled(busy)
                Button("Read this link") {
                    Task { await startLinkImport() }
                }
                .disabled(busy || linkText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            } header: {
                Text("Link")
            } footer: {
                Text("Paste a recipe or video link. Saveadish will read it, then you can review before saving.")
            }
        case .paste:
            Section {
                TextEditor(text: $pasteText)
                    .frame(minHeight: 180)
                    .disabled(busy)
                Button("Read this text") {
                    Task { await startPasteImport() }
                }
                .disabled(busy || pasteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            } header: {
                Text("Paste")
            } footer: {
                Text("Paste the recipe text. You can edit the title, ingredients, and steps before saving.")
            }
        case .type:
            EmptyView()
        }
    }

    private var importingSection: some View {
        Section {
            HStack(spacing: 12) {
                ProgressView()
                VStack(alignment: .leading, spacing: 4) {
                    Text("Reading the recipe")
                    Text(importStatus.isEmpty ? "Working on the import" : importStatus)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            .padding(.vertical, 4)
        } footer: {
            Text("This can take a minute for a video. Stay on this screen.")
        }
    }

    private var reviewSection: some View {
        Group {
            Section("Title") {
                TextField("Recipe title", text: $title)
                    .disabled(busy)
            }
            Section {
                TextEditor(text: $ingredientsText)
                    .frame(minHeight: 160)
                    .disabled(busy)
            } header: {
                Text("Ingredients")
            } footer: {
                Text("One ingredient per line.")
            }
            Section {
                TextEditor(text: $stepsText)
                    .frame(minHeight: 160)
                    .disabled(busy)
            } header: {
                Text("Steps")
            } footer: {
                Text("One step per line.")
            }
            Section {
                Button("Save recipe") {
                    Task { await saveRecipe() }
                }
                .disabled(busy || title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                Button("Start over", role: .cancel) {
                    resetForMethod(method)
                }
                .disabled(busy)
            }
        }
    }

    private var savedSection: some View {
        Section {
            Text(savedTitle)
                .font(.title2)
            Button("Add another recipe") {
                method = .link
                resetForMethod(.link)
            }
        } header: {
            Text("Saved recipe")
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
            let recipe = try await session.api.saveRecipe([
                "title": trimmedTitle,
                "ingredients": ingredients,
                "steps": steps,
            ])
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
    case paste
    case type

    var id: String { rawValue }

    var title: String {
        switch self {
        case .link: return "Link"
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
    var status: String
    var progress: String
    var error: String
    var title: String
    var ingredientLines: [String]
    var stepLines: [String]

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
        status = job.status.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        progress = ""
        error = job.error ?? ""
        title = job.draft?.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        ingredientLines = (job.draft?.ingredients ?? []).map(\.line).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        stepLines = (job.draft?.steps ?? []).map(\.text).map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
    }

    init(rawJob: [String: Any]) {
        status = ((rawJob["status"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        progress = ((rawJob["progress"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if let text = rawJob["error"] as? String {
            error = text
        } else {
            error = ""
        }
        let draft = rawJob["draft"] as? [String: Any]
        title = ((draft?["title"] as? String) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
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
