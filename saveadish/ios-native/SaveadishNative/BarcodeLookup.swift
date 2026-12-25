import Foundation

struct ScannedGroceryProduct: Identifiable, Equatable {
    var barcode: String
    var name: String
    var packageSize: String
    var imageURL: String
    var found: Bool

    var id: String { barcode }
}

enum BarcodeLookupError: LocalizedError {
    case badBarcode
    case lookupFailed

    var errorDescription: String? {
        switch self {
        case .badBarcode:
            return "That barcode could not be read."
        case .lookupFailed:
            return "The product lookup did not answer. You can still type the name."
        }
    }
}

enum BarcodeLookup {
    static func lookup(_ rawCode: String) async throws -> ScannedGroceryProduct {
        let barcode = normalized(rawCode)
        guard !barcode.isEmpty else { throw BarcodeLookupError.badBarcode }

        var components = URLComponents(string: "https://world.openfoodfacts.org/api/v3/product/\(barcode).json")
        components?.queryItems = [
            URLQueryItem(name: "fields", value: "product_name,generic_name,brands,quantity,image_front_url,image_front_small_url,image_url")
        ]
        guard let url = components?.url else { throw BarcodeLookupError.badBarcode }

        var request = URLRequest(url: url)
        request.setValue("SaveadishNative/0.1 (https://saveadish.bradd.us)", forHTTPHeaderField: "User-Agent")
        request.timeoutInterval = 12

        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) || status == 404 else {
            throw BarcodeLookupError.lookupFailed
        }

        let decoded = try JSONDecoder().decode(OFFResponse.self, from: data)
        let product = decoded.product
        let name = displayName(
            productName: product?.productName ?? "",
            genericName: product?.genericName ?? "",
            brands: product?.brands ?? ""
        )
        let imageURL = [product?.imageFrontURL, product?.imageFrontSmallURL, product?.imageURL]
            .compactMap { $0?.trimmingCharacters(in: .whitespacesAndNewlines) }
            .first { !$0.isEmpty } ?? ""
        return ScannedGroceryProduct(
            barcode: barcode,
            name: name,
            packageSize: (product?.quantity ?? "").trimmingCharacters(in: .whitespacesAndNewlines),
            imageURL: imageURL,
            found: !name.isEmpty
        )
    }

    static func normalized(_ rawCode: String) -> String {
        rawCode.filter(\.isNumber)
    }

    private static func displayName(productName: String, genericName: String, brands: String) -> String {
        let name = [productName, genericName]
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .first { !$0.isEmpty } ?? ""
        let brand = brands
            .split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .first { !$0.isEmpty } ?? ""
        if name.isEmpty { return brand }
        if brand.isEmpty { return name }
        if name.localizedCaseInsensitiveContains(brand) { return name }
        return "\(brand) \(name)"
    }
}

private struct OFFResponse: Decodable {
    var product: OFFProduct?
}

private struct OFFProduct: Decodable {
    var productName: String?
    var genericName: String?
    var brands: String?
    var quantity: String?
    var imageFrontURL: String?
    var imageFrontSmallURL: String?
    var imageURL: String?

    enum CodingKeys: String, CodingKey {
        case brands, quantity
        case productName = "product_name"
        case genericName = "generic_name"
        case imageFrontURL = "image_front_url"
        case imageFrontSmallURL = "image_front_small_url"
        case imageURL = "image_url"
    }
}
