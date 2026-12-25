import AVFoundation
import SwiftUI

struct GroceryView: View {
    @EnvironmentObject var session: SessionStore
    @AppStorage("saveadish.native.lastGroceryStore") private var lastGroceryStore = ""
    @Environment(\.colorScheme) private var scheme

    @State private var items: [GroceryItem] = []
    @State private var quantity = ""
    @State private var itemText = ""
    @State private var store = ""
    @State private var loading = true
    @State private var busy = false
    @State private var errorMessage = ""
    @State private var note = ""
    @State private var editingItem: GroceryItem?
    @State private var showingScanner = false
    @State private var lookingUpBarcode = false
    @State private var scannedProduct: ScannedGroceryProduct?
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
                addCard
                toolsRow
                statusRows
                listRows
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .bookBackground()
            .navigationTitle("List")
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
            .fullScreenCover(isPresented: $showingScanner) {
                BarcodeScannerView(
                    onCode: { code in
                        showingScanner = false
                        Task { await lookUpBarcode(code) }
                    },
                    onCancel: { showingScanner = false }
                )
            }
            .sheet(item: $scannedProduct) { product in
                ScannedGroceryConfirmSheet(
                    product: product,
                    knownStores: knownStores,
                    store: store
                ) { text, amount, shop in
                    await addScannedItem(text: text, quantity: amount, store: shop)
                }
            }
        }
    }

    private var addCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Add an item")
                .font(Brand.title(.title3).weight(.semibold))
            TextField("Milk, bread, onions…", text: $itemText)
                .textInputAutocapitalization(.sentences)
                .focused($focusedField, equals: .item)
                .disabled(busy)
                .padding(12)
                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .onSubmit { focusedField = .quantity }
            HStack(spacing: 10) {
                TextField("How many", text: $quantity)
                    .textInputAutocapitalization(.never)
                    .focused($focusedField, equals: .quantity)
                    .disabled(busy)
                    .padding(12)
                    .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .onSubmit { focusedField = .store }
                TextField("Store", text: $store)
                    .textInputAutocapitalization(.words)
                    .focused($focusedField, equals: .store)
                    .disabled(busy)
                    .padding(12)
                    .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .onSubmit { Task { await addItem() } }
            }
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
                }
            }
            HStack(spacing: 10) {
                Button {
                    Task { await openScanner() }
                } label: {
                    Label("Scan", systemImage: "barcode.viewfinder")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(busy || lookingUpBarcode)

                Button {
                    Task { await addItem() }
                } label: {
                    Label("Add to list", systemImage: "plus")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(busy || lookingUpBarcode || itemText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            if lookingUpBarcode {
                HStack(spacing: 8) {
                    ProgressView()
                    Text("Looking up that barcode…")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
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
        .background(selected ? Color.accentColor : Brand.paper(scheme), in: Capsule())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var toolsRow: some View {
        HStack(spacing: 10) {
            Button {
                Task { await addFromWeek() }
            } label: {
                Label("This week's meals", systemImage: "calendar.badge.plus")
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(busy)

            if checkedCount > 0 {
                Button(role: .destructive) {
                    Task { await clearChecked() }
                } label: {
                    Label("Clear checked", systemImage: "checkmark.circle")
                        .font(.subheadline.weight(.semibold))
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(busy)
            }
        }
        .listRowInsets(EdgeInsets(top: 4, leading: 16, bottom: 8, trailing: 16))
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    @ViewBuilder
    private var statusRows: some View {
        if !note.isEmpty {
            Text(note)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .listRowInsets(EdgeInsets(top: 0, leading: 20, bottom: 8, trailing: 20))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
        }
        if !errorMessage.isEmpty, !items.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                Label(errorMessage, systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.red)
                Button("Try again") {
                    Task { await load(quiet: false) }
                }
            }
            .listRowInsets(EdgeInsets(top: 0, leading: 20, bottom: 8, trailing: 20))
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
        }
    }

    @ViewBuilder
    private var listRows: some View {
        if loading && items.isEmpty {
            ProgressView("Loading the list…")
                .frame(maxWidth: .infinity)
                .padding(.vertical, 32)
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
        } else if items.isEmpty && errorMessage.isEmpty {
            ContentUnavailableView(
                "The list is empty",
                systemImage: "cart",
                description: Text("Add an item, or copy this week's meals if you want those ingredients.")
            )
            .frame(maxWidth: .infinity)
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
        } else if items.isEmpty {
            ContentUnavailableView(
                "Could not load the list",
                systemImage: "exclamationmark.triangle",
                description: Text(errorMessage)
            )
            .frame(maxWidth: .infinity)
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            Button("Try again") {
                Task { await load(quiet: false) }
            }
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
        } else {
            Text(openCount == 1 ? "1 item left" : "\(openCount) items left")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(Color.accentColor)
                .listRowInsets(EdgeInsets(top: 8, leading: 20, bottom: 4, trailing: 20))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)

            ForEach(storeGroups, id: \.name) { group in
                Text(group.name)
                    .font(Brand.title(.title3).weight(.semibold))
                    .listRowInsets(EdgeInsets(top: 14, leading: 20, bottom: 6, trailing: 20))
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)

                ForEach(group.items) { item in
                    groceryRow(item)
                        .listRowInsets(EdgeInsets(top: 5, leading: 16, bottom: 5, trailing: 16))
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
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

    private func groceryRow(_ item: GroceryItem) -> some View {
        HStack(alignment: .center, spacing: 12) {
            Button {
                Task { await toggleChecked(item) }
            } label: {
                HStack(alignment: .center, spacing: 12) {
                    Image(systemName: item.checked ? "checkmark.circle.fill" : "circle")
                        .font(.title2)
                        .foregroundStyle(item.checked ? Color.accentColor : Color.secondary)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(amountLine(item))
                            .font(.body.weight(.semibold))
                            .strikethrough(item.checked)
                            .foregroundStyle(item.checked ? Color.secondary : Color.primary)
                            .multilineTextAlignment(.leading)
                        if !item.source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            Text(item.source)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Spacer(minLength: 8)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(busy)
            .accessibilityLabel(item.checked ? "\(amountLine(item)), checked" : amountLine(item))
            .accessibilityHint(item.checked ? "Unchecks this item" : "Checks this item off")

            Button {
                editingItem = item
            } label: {
                Image(systemName: "pencil")
                    .font(.body.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: 44, height: 44)
                    .accessibilityLabel("Edit \(item.text)")
            }
            .buttonStyle(.plain)
            .disabled(busy)
        }
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .padding(.vertical, 8)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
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

    private func openScanner() async {
        errorMessage = ""
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            showingScanner = true
        case .notDetermined:
            let granted = await AVCaptureDevice.requestAccess(for: .video)
            if granted {
                showingScanner = true
            } else {
                errorMessage = "Camera access is needed to scan a barcode."
            }
        default:
            errorMessage = "Camera access is off for Saveadish. Turn it on in Settings to scan a barcode."
        }
    }

    private func lookUpBarcode(_ code: String) async {
        lookingUpBarcode = true
        errorMessage = ""
        note = ""
        defer { lookingUpBarcode = false }
        do {
            scannedProduct = try await BarcodeLookup.lookup(code)
        } catch {
            scannedProduct = ScannedGroceryProduct(
                barcode: BarcodeLookup.normalized(code),
                name: "",
                packageSize: "",
                found: false
            )
            errorMessage = error.localizedDescription
        }
    }

    private func addScannedItem(text: String, quantity: String, store: String) async -> Bool {
        let name = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let amount = quantity.trimmingCharacters(in: .whitespacesAndNewlines)
        let shop = store.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else {
            errorMessage = "Type the item name."
            return false
        }
        busy = true
        errorMessage = ""
        note = ""
        defer { busy = false }
        do {
            let response = try await session.api.addGrocery(text: name, quantity: amount, store: shop)
            items = response.items
            self.store = shop
            lastGroceryStore = shop
            note = "Added \(name) from the barcode."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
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
    @Environment(\.colorScheme) private var scheme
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
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    editField(title: "How many", text: $quantity, capitalization: .never)
                    editField(title: "Item", text: $text, capitalization: .sentences)
                    editField(title: "Store", text: $store, capitalization: .words)
                    if !knownStores.isEmpty {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Stores already on the list")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.secondary)
                            storePick("Any store", selected: store.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) {
                                store = ""
                            }
                            ForEach(knownStores, id: \.self) { name in
                                storePick(name, selected: store.compare(name, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame) {
                                    store = name
                                }
                            }
                        }
                    }
                    if !localError.isEmpty {
                        Text(localError)
                            .foregroundStyle(.red)
                    }
                }
                .padding(20)
            }
            .bookBackground()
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

    private func editField(title: String, text: Binding<String>, capitalization: TextInputAutocapitalization) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            TextField(title, text: text)
                .textInputAutocapitalization(capitalization)
                .padding(12)
                .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
    }

    private func storePick(_ title: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack {
                Text(title)
                Spacer()
                if selected {
                    Image(systemName: "checkmark")
                        .foregroundStyle(Color.accentColor)
                }
            }
            .padding(14)
            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(.plain)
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
