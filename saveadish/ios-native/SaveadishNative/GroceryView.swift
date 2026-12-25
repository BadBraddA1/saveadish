import AVFoundation
import SwiftUI
import UIKit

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
    @State private var scanNote = ""
    @State private var scannedImageURL = ""
    @State private var dropTargetStore: String?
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
        let remembered = lastGroceryStore.trimmingCharacters(in: .whitespacesAndNewlines)
        if !remembered.isEmpty,
           !groups.contains(where: { $0.name.compare(remembered, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }) {
            groups.append((remembered, []))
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
        }
    }

    private var addCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Add an item")
                .font(Brand.title(.title3).weight(.semibold))

            labeledField("Item") {
                HStack(spacing: 8) {
                    TextField("Milk, bread, onions…", text: $itemText)
                        .textInputAutocapitalization(.sentences)
                        .focused($focusedField, equals: .item)
                        .disabled(busy || lookingUpBarcode)
                        .onSubmit { focusedField = .quantity }
                    Button {
                        Task { await toggleScanner() }
                    } label: {
                        Image(systemName: showingScanner ? "xmark" : "barcode.viewfinder")
                            .font(.title3.weight(.semibold))
                            .frame(width: 44, height: 44)
                            .foregroundStyle(showingScanner ? Color.primary : Color.accentColor)
                    }
                    .buttonStyle(.plain)
                    .disabled(busy || lookingUpBarcode)
                    .accessibilityLabel(showingScanner ? "Close scanner" : "Scan barcode")
                }
            }

            if showingScanner {
                InlineBarcodeScanner(
                    onCode: { code in
                        showingScanner = false
                        Task { await lookUpBarcode(code) }
                    },
                    onCancel: { showingScanner = false }
                )
                Text("Point the camera at the barcode. The item name fills in here.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }

            if lookingUpBarcode {
                HStack(spacing: 8) {
                    ProgressView()
                    Text("Looking up that barcode…")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            } else if !scanNote.isEmpty || !scannedImageURL.isEmpty {
                scannedProductPreview
            }

            labeledField("How many") {
                HStack(spacing: 8) {
                    quantityButton("minus", enabled: canDecreaseQuantity) {
                        bumpQuantity(-1)
                    }
                    TextField("1, 2 bags…", text: $quantity)
                        .textInputAutocapitalization(.never)
                        .multilineTextAlignment(.center)
                        .focused($focusedField, equals: .quantity)
                        .disabled(busy)
                        .onSubmit { focusedField = .store }
                    quantityButton("plus", enabled: true) {
                        bumpQuantity(1)
                    }
                }
                HStack(spacing: 8) {
                    ForEach(["1", "2", "3", "4"], id: \.self) { amount in
                        storeChip(amount, selected: quantity.trimmingCharacters(in: .whitespacesAndNewlines) == amount) {
                            quantity = amount
                        }
                    }
                }
            }

            labeledField("Store") {
                TextField("Any store", text: $store)
                    .textInputAutocapitalization(.words)
                    .focused($focusedField, equals: .store)
                    .disabled(busy)
                    .onSubmit { Task { await addItem() } }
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
        .padding(16)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
        .animation(.easeOut(duration: 0.2), value: showingScanner)
    }

    private var scannedProductPreview: some View {
        HStack(alignment: .center, spacing: 12) {
            ScannedProductPhoto(imageURL: scannedImageURL)
                .frame(width: 84, height: 84)
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            VStack(alignment: .leading, spacing: 4) {
                Text(scannedImageURL.isEmpty ? "No picture listed" : "Listed picture")
                    .font(.subheadline.weight(.semibold))
                Text(scanNote.isEmpty ? "Check the picture and name before adding." : scanNote)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .padding(10)
        .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .accessibilityElement(children: .combine)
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

    private func quantityButton(_ systemName: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: systemName)
                .font(.body.weight(.semibold))
                .frame(width: 44, height: 44)
        }
        .buttonStyle(.plain)
        .foregroundStyle(enabled ? Color.accentColor : Color.secondary)
        .disabled(!enabled || busy)
        .accessibilityLabel(systemName == "plus" ? "Increase how many" : "Decrease how many")
    }

    private var canDecreaseQuantity: Bool {
        (Int(quantity.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 0) > 1
            || quantity.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private func bumpQuantity(_ delta: Int) {
        let trimmed = quantity.trimmingCharacters(in: .whitespacesAndNewlines)
        let current = Int(trimmed) ?? (trimmed.isEmpty ? 0 : 1)
        quantity = String(max(1, current + delta))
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
                .listRowInsets(EdgeInsets(top: 8, leading: 20, bottom: 2, trailing: 20))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)

            Text("Drag an item onto a store to move it.")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .listRowInsets(EdgeInsets(top: 0, leading: 20, bottom: 4, trailing: 20))
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)

            ForEach(storeGroups, id: \.name) { group in
                storeHeader(group.name)
                    .listRowInsets(EdgeInsets(top: 14, leading: 16, bottom: 6, trailing: 16))
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)

                if group.items.isEmpty {
                    Text("Drop items here")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                        .padding(.horizontal, 14)
                        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay {
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .stroke(dropTargetStore == group.name ? Color.accentColor : Color.clear, lineWidth: 2)
                        }
                        .dropDestination(for: String.self) { payloads, _ in
                            handleDrop(payloads, onto: group.name)
                        } isTargeted: { targeted in
                            dropTargetStore = targeted ? group.name : (dropTargetStore == group.name ? nil : dropTargetStore)
                        }
                        .listRowInsets(EdgeInsets(top: 5, leading: 16, bottom: 5, trailing: 16))
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                }

                ForEach(group.items) { item in
                    groceryRow(item)
                        .draggable(String(item.id)) {
                            groceryRow(item)
                                .frame(width: 280)
                        }
                        .dropDestination(for: String.self) { payloads, _ in
                            handleDrop(payloads, onto: group.name)
                        } isTargeted: { targeted in
                            dropTargetStore = targeted ? group.name : (dropTargetStore == group.name ? nil : dropTargetStore)
                        }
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

    private func storeHeader(_ name: String) -> some View {
        Text(name)
            .font(Brand.title(.title3).weight(.semibold))
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .padding(.horizontal, 8)
            .background(
                dropTargetStore == name ? Color.accentColor.opacity(0.18) : Color.clear,
                in: RoundedRectangle(cornerRadius: 12, style: .continuous)
            )
            .dropDestination(for: String.self) { payloads, _ in
                handleDrop(payloads, onto: name)
            } isTargeted: { targeted in
                dropTargetStore = targeted ? name : (dropTargetStore == name ? nil : dropTargetStore)
            }
            .accessibilityHint("Drop an item here to move it to \(name)")
    }

    private func handleDrop(_ payloads: [String], onto storeName: String) -> Bool {
        guard let raw = payloads.first, let id = Int(raw) else { return false }
        Task { await moveItem(id: id, toStoreLabel: storeName) }
        return true
    }

    private func groceryRow(_ item: GroceryItem) -> some View {
        HStack(alignment: .center, spacing: 12) {
            Image(systemName: "line.3.horizontal")
                .font(.body.weight(.semibold))
                .foregroundStyle(.tertiary)
                .frame(width: 28, height: 44)
                .accessibilityHidden(true)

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
        .padding(.leading, 10)
        .padding(.trailing, 6)
        .padding(.vertical, 8)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(dropTargetStore == storeLabel(for: item) ? Color.accentColor : Color.clear, lineWidth: 2)
        }
        .accessibilityHint("Drag to move this item to another store")
    }

    private func storeLabel(for item: GroceryItem) -> String {
        let trimmed = item.store.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? "Any store" : trimmed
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

    private func toggleScanner() async {
        if showingScanner {
            showingScanner = false
            return
        }
        await openScanner()
    }

    private func openScanner() async {
        errorMessage = ""
        scanNote = ""
        scannedImageURL = ""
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
        scanNote = ""
        scannedImageURL = ""
        defer { lookingUpBarcode = false }
        do {
            let product = try await BarcodeLookup.lookup(code)
            scannedImageURL = product.imageURL
            if product.found {
                itemText = product.name
                if quantity.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    quantity = "1"
                }
                if product.imageURL.isEmpty {
                    scanNote = product.packageSize.isEmpty
                        ? "Scanned \(product.name). No picture is listed, so check the name before adding."
                        : "Scanned \(product.name), \(product.packageSize). No picture is listed, so check the name before adding."
                } else if product.packageSize.isEmpty {
                    scanNote = "Scanned \(product.name). Check the picture, how many, and the store, then add it."
                } else {
                    scanNote = "Scanned \(product.name), \(product.packageSize). Check the picture, how many, and the store, then add it."
                }
                focusedField = .quantity
            } else {
                scanNote = "That barcode is not in the product list. Type the item name, then add it."
                focusedField = .item
            }
        } catch {
            scanNote = "Could not look up that barcode. Type the item name, then add it."
            errorMessage = error.localizedDescription
            focusedField = .item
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
            scanNote = ""
            scannedImageURL = ""
            focusedField = .item
        } catch {
            errorMessage = error.localizedDescription
        }
        busy = false
    }

    private func moveItem(id: Int, toStoreLabel: String) async {
        guard let item = items.first(where: { $0.id == id }) else { return }
        let nextStore = toStoreLabel == "Any store" ? "" : toStoreLabel
        let currentStore = item.store.trimmingCharacters(in: .whitespacesAndNewlines)
        if currentStore.compare(nextStore, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame {
            return
        }
        if let index = items.firstIndex(where: { $0.id == id }) {
            items[index].store = nextStore
        }
        busy = true
        errorMessage = ""
        note = ""
        defer { busy = false }
        do {
            let response = try await session.api.updateGrocery(id: id, store: nextStore)
            items = response.items
            if !nextStore.isEmpty {
                lastGroceryStore = nextStore
            }
            note = "Moved \(item.text) to \(toStoreLabel)."
        } catch {
            errorMessage = error.localizedDescription
            await load(quiet: true)
        }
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

private struct ScannedProductPhoto: View {
    let imageURL: String

    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        ZStack {
            Brand.ground.opacity(0.35)
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .scaledToFill()
            } else if imageURL.isEmpty || failed {
                Image(systemName: "photo")
                    .font(.title3)
                    .foregroundStyle(.secondary)
            } else {
                ProgressView()
            }
        }
        .clipped()
        .task(id: imageURL) {
            await load()
        }
        .accessibilityLabel(image == nil ? "No product picture" : "Listed product picture")
    }

    @MainActor
    private func load() async {
        image = nil
        failed = false
        guard let url = URL(string: imageURL), !imageURL.isEmpty else {
            failed = true
            return
        }
        var request = URLRequest(url: url)
        request.setValue("SaveadishNative/0.1 (https://saveadish.bradd.us)", forHTTPHeaderField: "User-Agent")
        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard (200..<300).contains(status), let loaded = UIImage(data: data) else {
                failed = true
                return
            }
            image = loaded
        } catch {
            failed = true
        }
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
