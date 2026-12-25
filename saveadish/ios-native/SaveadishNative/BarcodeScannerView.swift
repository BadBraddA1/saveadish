import SwiftUI
import VisionKit

struct BarcodeScannerView: View {
    var onCode: (String) -> Void
    var onCancel: () -> Void

    var body: some View {
        NavigationStack {
            Group {
                if DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
                    BarcodeScannerRepresentable(onCode: onCode)
                        .ignoresSafeArea()
                } else {
                    ContentUnavailableView {
                        Label("Camera scanning is unavailable", systemImage: "barcode.viewfinder")
                    } description: {
                        Text("This iPhone cannot scan barcodes right now. Type the item instead.")
                    }
                }
            }
            .navigationTitle("Scan barcode")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", action: onCancel)
                }
            }
        }
    }
}

private struct BarcodeScannerRepresentable: UIViewControllerRepresentable {
    var onCode: (String) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onCode: onCode)
    }

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [
                .barcode(symbologies: [.ean8, .ean13, .upce, .code128, .code39, .itf14])
            ],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isHighFrameRateTrackingEnabled: false,
            isHighlightingEnabled: true
        )
        scanner.delegate = context.coordinator
        return scanner
    }

    func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {
        context.coordinator.onCode = onCode
        guard DataScannerViewController.isAvailable, !scanner.isScanning else { return }
        try? scanner.startScanning()
    }

    static func dismantleUIViewController(_ scanner: DataScannerViewController, coordinator: Coordinator) {
        scanner.stopScanning()
    }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        var onCode: (String) -> Void
        private var didScan = false

        init(onCode: @escaping (String) -> Void) {
            self.onCode = onCode
        }

        func dataScanner(_ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem], allItems: [RecognizedItem]) {
            handle(addedItems, scanner: dataScanner)
        }

        func dataScanner(_ dataScanner: DataScannerViewController, didTapOn item: RecognizedItem) {
            handle([item], scanner: dataScanner)
        }

        private func handle(_ items: [RecognizedItem], scanner: DataScannerViewController) {
            guard !didScan else { return }
            for item in items {
                guard case .barcode(let barcode) = item else { continue }
                let value = BarcodeLookup.normalized(barcode.payloadStringValue ?? "")
                guard !value.isEmpty else { continue }
                didScan = true
                scanner.stopScanning()
                onCode(value)
                return
            }
        }
    }
}

struct ScannedGroceryConfirmSheet: View {
    let product: ScannedGroceryProduct
    let knownStores: [String]
    let onAdd: (String, String, String) async -> Bool

    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme
    @State private var name: String
    @State private var quantity: String
    @State private var store: String
    @State private var saving = false
    @State private var localError = ""

    init(
        product: ScannedGroceryProduct,
        knownStores: [String],
        store: String,
        onAdd: @escaping (String, String, String) async -> Bool
    ) {
        self.product = product
        self.knownStores = knownStores
        self.onAdd = onAdd
        _name = State(initialValue: product.name)
        _quantity = State(initialValue: product.packageSize)
        _store = State(initialValue: store)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text(product.found ? "Found this product" : "Barcode not in the product list")
                        .font(Brand.title(.title3).weight(.semibold))
                    Text(product.found
                         ? "Check the name, then add it to the list."
                         : "Type the item name, then add it to the list.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    Text("Barcode \(product.barcode)")
                        .font(.footnote)
                        .foregroundStyle(.secondary)

                    field(title: "Item", text: $name, capitalization: .sentences)
                    field(title: "How many", text: $quantity, capitalization: .never)
                    field(title: "Store", text: $store, capitalization: .words)

                    if !knownStores.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                storeChip("Any store", selected: store.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) {
                                    store = ""
                                }
                                ForEach(knownStores, id: \.self) { known in
                                    storeChip(known, selected: store.compare(known, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame) {
                                        store = known
                                    }
                                }
                            }
                        }
                    }

                    if !localError.isEmpty {
                        Text(localError)
                            .foregroundStyle(.red)
                    }

                    Button {
                        Task { await add() }
                    } label: {
                        if saving {
                            ProgressView()
                                .frame(maxWidth: .infinity)
                        } else {
                            Text("Add to list")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .disabled(saving || name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
                .padding(20)
            }
            .bookBackground()
            .navigationTitle("Scanned item")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                        .disabled(saving)
                }
            }
        }
        .presentationDetents([.large])
    }

    private func field(title: String, text: Binding<String>, capitalization: TextInputAutocapitalization) -> some View {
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

    private func storeChip(_ title: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
        }
        .buttonStyle(.plain)
        .foregroundStyle(selected ? Color("AccentInk") : Color.primary)
        .background(selected ? Color.accentColor : Brand.card(scheme), in: Capsule())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func add() async {
        saving = true
        localError = ""
        let ok = await onAdd(name, quantity, store)
        saving = false
        if ok {
            dismiss()
        } else {
            localError = "Could not add that item."
        }
    }
}
