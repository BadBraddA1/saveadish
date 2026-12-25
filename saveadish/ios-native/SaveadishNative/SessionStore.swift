import Foundation
import SwiftUI

@MainActor
final class SessionStore: ObservableObject {
    @Published var server: String
    @Published var token: String
    @Published var user: UserAccount?
    @Published var orgs: [Org] = []
    @Published var bootError: String = ""

    let api: APIClient

    init() {
        let savedServer = UserDefaults.standard.string(forKey: "saveadish.native.server") ?? "https://saveadish.bradd.us"
        let savedToken = UserDefaults.standard.string(forKey: "saveadish.native.token") ?? ""
        server = savedServer
        token = savedToken
        api = APIClient(baseURL: URL(string: savedServer) ?? URL(string: "https://saveadish.bradd.us")!, token: savedToken)
    }

    var isSignedIn: Bool { user != nil && !token.isEmpty }

    func updateServer(_ raw: String) throws {
        let cleaned = try Self.cleanedServer(raw)
        server = cleaned
        UserDefaults.standard.set(cleaned, forKey: "saveadish.native.server")
        api.baseURL = URL(string: cleaned)!
    }

    func signIn(username: String, password: String) async throws {
        let response = try await api.login(username: username, password: password)
        token = response.token
        user = response.user
        api.token = response.token
        UserDefaults.standard.set(response.token, forKey: "saveadish.native.token")
        if let me = try? await api.me() {
            user = me.user
            orgs = me.orgs
        }
    }

    func restore() async {
        guard !token.isEmpty else { return }
        do {
            let me = try await api.me()
            user = me.user
            orgs = me.orgs
            bootError = ""
        } catch {
            token = ""
            user = nil
            orgs = []
            api.token = ""
            UserDefaults.standard.removeObject(forKey: "saveadish.native.token")
            bootError = error.localizedDescription
        }
    }

    func signOut() async {
        try? await api.logout()
        token = ""
        user = nil
        orgs = []
        api.token = ""
        UserDefaults.standard.removeObject(forKey: "saveadish.native.token")
    }

    static func cleanedServer(_ raw: String) throws -> String {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { throw APIClientError.badServer }
        if !text.contains("://") { text = "https://\(text)" }
        guard let url = URL(string: text), let host = url.host, !host.isEmpty else {
            throw APIClientError.badServer
        }
        let scheme = url.scheme?.lowercased() ?? ""
        guard scheme == "https" || scheme == "http" else { throw APIClientError.badServer }
        var cleaned = url.absoluteString
        while cleaned.hasSuffix("/") { cleaned.removeLast() }
        return cleaned
    }
}
