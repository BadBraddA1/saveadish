import SwiftUI

struct GroceryView: View {
    @EnvironmentObject var session: SessionStore
    @AppStorage("saveadish.native.lastGroceryStore") private var lastGroceryStore = ""

    @State private var items: [GroceryItem] = []
    @State private var quantity = ""
    @State private var itemText = ""
    @State private var store = ""
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""
    @State private var note = ""
    @State private var editingItem: GroceryItem?
    @FocusState private var focusedField: AddField?

    private enum AddField {
        case item, quantity, store
    }

    private var openCount: Int {
        items.filter { !$0.checked }.count
    }

    private var checkedCount: Int {
        items.filter(\.checked).count
    }

    private var knownStores: [String] {
        var names: [String] = []
        for item in items {
            let trimmed = item.store.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { continue }
            if !names.contains(where: { $0.compare(trimmed, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }) {
                names.append(trimmed)
            }
        }
        names.sort { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }
        return names
    }

    private var storeGroups: [(name: String, items: [GroceryItem])] {
        var groups: [(name: String, items: [GroceryItem])] = []
        for item in items {
            let trimmed = item.store.trimmingCharacters(in: .whitespacesAndNewlines)
            let label = trimmed.isEmpty ? "Any store" : trimmed
            if let index = groups.firstIndex(where: { $0.name.compare(label, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }) {
                groups[index].items.append(item)
            } else {
                groups.append((label, [item]))
            }
        }
        for index in groups.indices {
            groups[index].items.sort { left, right in
                if left.checked != right.checked { return !left.checked && right.checked }
                return left.text.localizedCaseInsensitiveCompare(right.text) == .orderedAscending
            }
        }
        groups.sort { left, right in
            let leftAny = left.name == "Any store"
            let rightAny = right.name == "Any store"
            if leftAny != rightAny { return !leftAny && rightAny }
            return left.name.localizedCaseInsensitiveCompare(right.name) == .orderedAscending
        }
        return groups
    }

    var body: some View {
        NavigationStack {
            List {
                addSection
                toolsSection
                statusSection
                listSection
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Grocery list")
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    if busy {
                        ProgressView()
                    }
                }
            }
            .refreshable { await load(quiet: true) }
            .task {
                if store.isEmpty {
                    store = lastGroceryStore
                }
                await load(quiet: false)
            }
            .sheet(item: $editingItem) { item in
                GroceryEditSheet(item: item, knownStores: knownStores) { text, amount, shop in
                    await saveEdit(id: item.id, text: text, quantity: amount, store: shop)
                }
            }
        }
    }

    private var addSection: some View {
        Section {
            TextField("Item", text: $itemText)
                .textInputAutocapitalization(.sentences)
                .focused($focusedField, equals: .item)
                .disabled(busy)
                .onSubmit { focusedField = .quantity }
            TextField("How many", text: $quantity)
                .textInputAutocapitalization(.never)
                .focused($focusedField, equals: .quantity)
                .disabled(busy)
                .onSubmit { focusedField = .store }
            TextField("Store", text: $store)
                .textInputAutocapitalization(.words)
                .focused($focusedField, equals: .store)
                .disabled(busy)
                .onSubmit { Task { await addItem() } }
            if !knownStores.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        storeChip("Any store", selected: store.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) {
                            store = ""
                        }
                        ForEach(knownStores, id: \.self) { name in
                            storeChip(name, selected: store.compare(name, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame) {
                                store = name
                            }
                        }
                    }
                    .padding(.vertical, 2)
                }
                .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))
            }
            Button {
                Task { await addItem() }
            } label: {
                Label("Add to list", systemImage: "plus.circle.fill")
            }
            .disabled(busy || itemText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        } header: {
            Text("Add an item")
        } footer: {
            Text("The store stays filled after you add, so the next item can go to the same place.")
        }
    }

    private func storeChip(_ title: String, selected: Bool, action: @escaping () -> Void) -> some View {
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

    private var toolsSection: some View {
        Section {
            Button {
                Task { await addFromWeek() }
            } label: {
                Label("Add this week's meals", systemImage: "calendar.badge.plus")
            }
            .disabled(busy)

            if checkedCount > 0 {
                Button(role: .destructive) {
                    Task { await clearChecked() }
                } label: {
                    Label("Clear checked", systemImage: "checkmark.circle")
                }
                .disabled(busy)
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
        if !errorMessage.isEmpty, !items.isEmpty {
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
    private var listSection: some View {
        if loading && items.isEmpty {
            Section {
                HStack {
                    Spacer()
                    ProgressView("Loading the list…")
                    Spacer()
                }
                .padding(.vertical, 24)
            }
        } else if items.isEmpty && errorMessage.isEmpty {
            Section {
                ContentUnavailableView(
                    "The list is empty",
                    systemImage: "cart",
                    description: Text("Add an item, or copy this week's meals if you want those ingredients.")
                )
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
            }
        } else if items.isEmpty {
            Section {
                ContentUnavailableView(
                    "Could not load the list",
                    systemImage: "exclamationmark.triangle",
                    description: Text(errorMessage)
                )
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
                Button("Try again") {
                    Task { await load(quiet: false) }
                }
            }
        } else {
            Section {
                Text(openCount == 1 ? "1 item left" : "\(openCount) items left")
                    .foregroundStyle(.secondary)
                    .font(.subheadline)
            }

            ForEach(storeGroups, id: \.name) { group in
                Section(group.name) {
                    ForEach(group.items) { item in
                        groceryRow(item)
                            .swipeActions(edge: .trailing, allowsFullSwipe: true) {
                                Button(role: .destructive) {
                                    Task { await deleteItem(item) }
                                } label: {
                                    Label("Delete", systemImage: "trash")
                                }
                                Button {
                                    editingItem = item
                                } label: {
                                    Label("Edit", systemImage: "pencil")
                                }
                                .tint(Color.accentColor)
                            }
                    }
                }
            }
        }
    }

    private func groceryRow(_ item: GroceryItem) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Button {
                Task { await toggleChecked(item) }
            } label: {
                Image(systemName: item.checked ? "checkmark.circle.fill" : "circle")
                    .font(.title2)
                    .foregroundStyle(item.checked ? Color.accentColor : Color.secondary)
                    .accessibilityLabel(item.checked ? "Checked" : "Not checked")
            }
            .buttonStyle(.plain)
            .disabled(busy)

            VStack(alignment: .leading, spacing: 2) {
                Text(amountLine(item))
                    .font(.body)
                    .strikethrough(item.checked)
                    .foregroundStyle(item.checked ? .secondary : .primary)
                if !item.source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Text(item.source)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            Spacer(minLength: 8)

            Button {
                editingItem = item
            } label: {
                Image(systemName: "pencil")
                    .foregroundStyle(.secondary)
                    .accessibilityLabel("Edit \(item.text)")
            }
            .buttonStyle(.plain)
            .disabled(busy)
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    private func amountLine(_ item: GroceryItem) -> String {
        let amount = item.quantity.trimmingCharacters(in: .whitespacesAndNewlines)
        let name = item.text.trimmingCharacters(in: .whitespacesAndNewlines)
        if amount.isEmpty { return name }
        return "\(amount) \(name)"
    }

    private func load(quiet: Bool) async {
        if !quiet {
            loading = true
            errorMessage = ""
        }
        do {
            let response = try await session.api.grocery()
            items = response.items
            if !quiet { errorMessage = "" }
        } catch {
            if !quiet || items.isEmpty {
                errorMessage = error.localizedDescription
            }
        }
        loading = false
    }

    private func addItem() async {
        let text = itemText.trimmingCharacters(in: .whitespacesAndNewlines)
        let amount = quantity.trimmingCharacters(in: .whitespacesAndNewlines)
        let shop = store.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            errorMessage = "Type an item to add."
            return
        }
        busy = true
        errorMessage = ""
        note = ""
        do {
            let response = try await session.api.addGrocery(text: text, quantity: amount, store: shop)
            items = response.items
            itemText = ""
            quantity = ""
            store = shop
            lastGroceryStore = shop
            focusedField = .item
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func toggleChecked(_ item: GroceryItem) async {
        busy = true
        errorMessage = ""
        do {
            let response = try await session.api.updateGrocery(id: item.id, checked: !item.checked)
            items = response.items
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func saveEdit(id: Int, text: String, quantity: String, store: String) async -> Bool {
        let name = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else {
            errorMessage = "Type the item name."
            return false
        }
        busy = true
        errorMessage = ""
        note = ""
        do {
            let response = try await session.api.updateGrocery(
                id: id,
                text: name,
                quantity: quantity.trimmingCharacters(in: .whitespacesAndNewlines),
                store: store.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            items = response.items
            busy = false
            return true
        } catch {
            errorMessage = error.localizedDescription
            busy = false
            return false
        }
    }

    private func deleteItem(_ item: GroceryItem) async {
        busy = true
        errorMessage = ""
        do {
            let response = try await session.api.deleteGrocery(id: item.id)
            items = response.items
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func addFromWeek() async {
        busy = true
        errorMessage = ""
        note = ""
        do {
            let response = try await session.api.groceryFromWeek()
            items = response.items
            let added = response.added ?? 0
            if added == 0 {
                note = "Nothing new from this week's meals. Plan a meal, or those items are already on the list."
            } else if added == 1 {
                note = "Added 1 item from this week's meals."
            } else {
                note = "Added \(added) items from this week's meals."
            }
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func clearChecked() async {
        busy = true
        errorMessage = ""
        note = ""
        do {
            let response = try await session.api.clearCheckedGrocery()
            items = response.items
            note = "Checked items are off the list."
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }
}

private struct GroceryEditSheet: View {
    let item: GroceryItem
    let knownStores: [String]
    let onSave: (String, String, String) async -> Bool

    @Environment(\.dismiss) private var dismiss
    @State private var text: String
    @State private var quantity: String
    @State private var store: String
    @State private var saving = false
    @State private var localError = ""

    init(item: GroceryItem, knownStores: [String], onSave: @escaping (String, String, String) async -> Bool) {
        self.item = item
        self.knownStores = knownStores
        self.onSave = onSave
        _text = State(initialValue: item.text)
        _quantity = State(initialValue: item.quantity)
        _store = State(initialValue: item.store)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("How many") {
                        TextField("Optional", text: $quantity)
                            .textInputAutocapitalization(.never)
                            .multilineTextAlignment(.trailing)
                    }
                    LabeledContent("Item") {
                        TextField("Item", text: $text)
                            .multilineTextAlignment(.trailing)
                    }
                    LabeledContent("Store") {
                        TextField("Any store", text: $store)
                            .textInputAutocapitalization(.words)
                            .multilineTextAlignment(.trailing)
                    }
                } footer: {
                    Text("Leave the store blank to file this under Any store.")
                }
                if !knownStores.isEmpty {
                    Section("Stores already on the list") {
                        Button("Any store") { store = "" }
                        ForEach(knownStores, id: \.self) { name in
                            Button(name) { store = name }
                        }
                    }
                }
                if !localError.isEmpty {
                    Section {
                        Text(localError)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Edit item")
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
                    .disabled(saving || text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .presentationDetents([.large])
    }

    private func save() async {
        saving = true
        localError = ""
        let ok = await onSave(text, quantity, store)
        saving = false
        if ok {
            dismiss()
        } else {
            localError = "Could not save that item."
        }
    }
}
