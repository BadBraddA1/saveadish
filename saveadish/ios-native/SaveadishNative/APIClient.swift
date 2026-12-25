import Foundation

enum APIClientError: LocalizedError {
    case badServer
    case message(String)

    var errorDescription: String? {
        switch self {
        case .badServer: return "That server address could not be used."
        case .message(let text): return text
        }
    }
}

@MainActor
final class APIClient {
    var baseURL: URL
    var token: String

    init(baseURL: URL, token: String = "") {
        self.baseURL = baseURL
        self.token = token
    }

    func login(username: String, password: String) async throws -> LoginResponse {
        try await send("POST", "/api/login", body: ["username": username, "password": password])
    }

    func logout() async throws {
        let _: OkResponse = try await send("POST", "/api/logout", body: [String: String]())
    }

    func me() async throws -> MeResponse {
        try await send("GET", "/api/me")
    }

    func recipes(query: String = "") async throws -> RecipeListResponse {
        var path = "/api/recipes"
        if !query.isEmpty, let encoded = query.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) {
            path += "?q=\(encoded)"
        }
        return try await send("GET", path)
    }

    func recipe(id: Int, servings: Double? = nil) async throws -> Recipe {
        var path = "/api/recipes/\(id)"
        if let servings, servings > 0 {
            path += "?servings=\(servings)"
        }
        let wrap: RecipeWrap = try await send("GET", path)
        return wrap.recipe
    }

    func markCooked(id: Int) async throws {
        let _: OkResponse = try await send("POST", "/api/recipes/\(id)/cooked", body: [String: String]())
    }

    func grocery() async throws -> GroceryListResponse {
        try await send("GET", "/api/grocery")
    }

    func addGrocery(text: String, quantity: String, store: String) async throws -> GroceryListResponse {
        try await send("POST", "/api/grocery", body: ["text": text, "quantity": quantity, "store": store])
    }

    func updateGrocery(id: Int, text: String? = nil, quantity: String? = nil, store: String? = nil, checked: Bool? = nil) async throws -> GroceryListResponse {
        var body: [String: Any] = [:]
        if let text { body["text"] = text }
        if let quantity { body["quantity"] = quantity }
        if let store { body["store"] = store }
        if let checked { body["checked"] = checked }
        return try await sendJSON("PUT", "/api/grocery/\(id)", body: body)
    }

    func deleteGrocery(id: Int) async throws -> GroceryListResponse {
        try await send("DELETE", "/api/grocery/\(id)")
    }

    func groceryFromWeek() async throws -> GroceryListResponse {
        try await send("POST", "/api/grocery/from-week", body: [String: String]())
    }

    func clearCheckedGrocery() async throws -> GroceryListResponse {
        try await send("POST", "/api/grocery/clear-checked", body: [String: String]())
    }

    func plan(week: String? = nil) async throws -> MealPlan {
        var path = "/api/plan"
        if let week, !week.isEmpty {
            path += "?week=\(week)"
        }
        let wrap: PlanWrap = try await send("GET", path)
        return wrap.plan
    }

    func setPlanSlot(weekStart: String, day: Int, slot: Int, recipeId: Int?) async throws -> MealPlan {
        var body: [String: Any] = ["week_start": weekStart, "day": day, "slot": slot]
        if let recipeId { body["recipe_id"] = recipeId } else { body["recipe_id"] = NSNull() }
        let wrap: PlanWrap = try await sendJSON("PUT", "/api/plan/slot", body: body)
        return wrap.plan
    }

    func autoPlan(weekStart: String) async throws -> MealPlan {
        let wrap: PlanWrap = try await sendJSON("POST", "/api/plan/auto", body: ["week_start": weekStart])
        return wrap.plan
    }

    func movePlanMeal(weekStart: String, fromDay: Int, toDay: Int, slot: Int) async throws -> MealPlan {
        let wrap: PlanWrap = try await sendJSON(
            "POST",
            "/api/plan/move",
            body: [
                "week_start": weekStart,
                "from_day": fromDay,
                "to_day": toDay,
                "slot": slot,
            ]
        )
        return wrap.plan
    }

    func startImport(url: String?, text: String?) async throws -> ImportJob {
        var body: [String: String] = [:]
        if let url, !url.isEmpty { body["url"] = url }
        if let text, !text.isEmpty { body["text"] = text }
        let wrap: ImportWrap = try await send("POST", "/api/imports", body: body)
        return wrap.import
    }

    func startPhotoImport(jpeg: Data, filename: String = "recipe.jpg") async throws -> ImportJob {
        let boundary = "saveadish-\(UUID().uuidString)"
        var body = Data()
        body.append(Data("--\(boundary)\r\n".utf8))
        body.append(Data("Content-Disposition: form-data; name=\"photo\"; filename=\"\(filename)\"\r\n".utf8))
        body.append(Data("Content-Type: image/jpeg\r\n\r\n".utf8))
        body.append(jpeg)
        body.append(Data("\r\n--\(boundary)--\r\n".utf8))
        var request = try makeRequest("POST", "/api/imports")
        request.httpBody = body
        request.setValue("multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
        let wrap: ImportWrap = try await perform(request)
        return wrap.import
    }

    func shareRecipe(id: Int, visibility: String, sharedOrgIds: [Int]) async throws -> Recipe {
        let wrap: RecipeWrap = try await sendJSON(
            "PUT",
            "/api/recipes/\(id)/share",
            body: [
                "visibility": visibility,
                "shared_org_ids": sharedOrgIds,
            ]
        )
        return wrap.recipe
    }

    func importJob(id: String) async throws -> ImportJob {
        let wrap: ImportWrap = try await send("GET", "/api/imports/\(id)")
        return wrap.import
    }

    func saveRecipe(_ draft: [String: Any]) async throws -> Recipe {
        let wrap: RecipeWrap = try await sendJSON("POST", "/api/recipes", body: draft)
        return wrap.recipe
    }

    func updateRecipe(id: Int, draft: [String: Any]) async throws -> Recipe {
        let wrap: RecipeWrap = try await sendJSON("PUT", "/api/recipes/\(id)", body: draft)
        return wrap.recipe
    }

    private struct OkResponse: Codable {
        var ok: Bool?
    }

    private func send<T: Decodable>(_ method: String, _ path: String, body: [String: String]? = nil) async throws -> T {
        var request = try makeRequest(method, path)
        if let body {
            request.httpBody = try JSONEncoder().encode(body)
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        return try await perform(request)
    }

    private func sendJSON<T: Decodable>(_ method: String, _ path: String, body: [String: Any]) async throws -> T {
        var request = try makeRequest(method, path)
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        return try await perform(request)
    }

    private func makeRequest(_ method: String, _ path: String) throws -> URLRequest {
        guard let url = URL(string: path, relativeTo: baseURL)?.absoluteURL else {
            throw APIClientError.badServer
        }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if !token.isEmpty {
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        return request
    }

    private func perform<T: Decodable>(_ request: URLRequest) async throws -> T {
        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        if !(200..<300).contains(status) {
            let detail = (try? JSONDecoder().decode(APIErrorBody.self, from: data))?.detail
            throw APIClientError.message(detail ?? "The server could not complete that request.")
        }
        if T.self == OkResponse.self, data.isEmpty {
            return OkResponse(ok: true) as! T
        }
        do {
            return try JSONDecoder().decode(T.self, from: data)
        } catch {
            throw APIClientError.message("The server sent a reply Saveadish could not read.")
        }
    }
}
