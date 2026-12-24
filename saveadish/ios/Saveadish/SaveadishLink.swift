import Foundation

enum SaveadishLink {
    static let serverKey = "saveadish.server"
    static let pathKey = "saveadish.path"

    static func handle(_ url: URL) {
        if url.scheme == "saveadish" {
            handleAppScheme(url)
            return
        }
        guard let scheme = url.scheme?.lowercased(), scheme == "https" || scheme == "http" else {
            return
        }
        guard let host = url.host, !host.isEmpty else { return }
        apply(server: cleanedServer("\(scheme)://\(host)") ?? "https://\(host)", path: path(from: url))
    }

    private static func handleAppScheme(_ url: URL) {
        let host = (url.host ?? "").lowercased()
        if host.isEmpty || host == "change-server" {
            NotificationCenter.default.post(name: .saveadishChangeServer, object: nil)
            return
        }
        let server = query(url, "server").flatMap(cleanedServer) ?? "https://saveadish.bradd.us"
        if host == "invite" {
            let token = url.path.split(separator: "/").first.map(String.init) ?? ""
            let path = token.isEmpty ? "/signin" : "/invite/\(token)"
            apply(server: server, path: path)
            return
        }
        if host == "setup" || host == "signin" {
            apply(server: server, path: "/signin")
            return
        }
        apply(server: server, path: "")
    }

    private static func path(from url: URL) -> String {
        let path = url.path
        if path.hasPrefix("/invite/") || path == "/signin" {
            return path
        }
        return ""
    }

    private static func apply(server: String, path: String) {
        UserDefaults.standard.set(server, forKey: serverKey)
        UserDefaults.standard.set(path, forKey: pathKey)
        NotificationCenter.default.post(name: .saveadishOpenLink, object: nil)
    }

    private static func query(_ url: URL, _ name: String) -> String? {
        URLComponents(url: url, resolvingAgainstBaseURL: false)?
            .queryItems?
            .first(where: { $0.name == name })?
            .value
    }
}
