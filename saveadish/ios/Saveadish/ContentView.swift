import SwiftUI

private let enamelGround = Color(red: 0.773, green: 0.816, blue: 0.796)
private let enamelInk = Color(red: 0.071, green: 0.129, blue: 0.110)
private let enamelHeader = Color(red: 0.102, green: 0.220, blue: 0.188)
private let enamelAccent = Color(red: 0.761, green: 0.255, blue: 0.047)

struct ContentView: View {
    @AppStorage("saveadish.server") private var savedServer = ""
    @AppStorage("saveadish.path") private var openPath = ""
    @State private var draftServer = "https://saveadish.bradd.us"
    @State private var editingServer = false
    @State private var launchedURL: URL?

    var body: some View {
        Group {
            if savedServer.isEmpty || editingServer {
                serverForm
            } else if let url = launchedURL ?? bookURL {
                BookView(url: url, home: URL(string: savedServer) ?? url) {
                    draftServer = savedServer
                    editingServer = true
                }
                .id(url.absoluteString)
            } else {
                serverForm
            }
        }
        .background(enamelGround.ignoresSafeArea())
        .onAppear {
            openPendingLink()
        }
        .onChange(of: openPath) { _, newPath in
            if !newPath.isEmpty {
                openPendingLink()
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .saveadishChangeServer)) { _ in
            draftServer = savedServer.isEmpty ? draftServer : savedServer
            editingServer = true
        }
        .onReceive(NotificationCenter.default.publisher(for: .saveadishOpenLink)) { _ in
            openPendingLink()
        }
    }

    private func openPendingLink() {
        launchedURL = bookURL
        editingServer = false
        if !openPath.isEmpty {
            openPath = ""
        }
    }

    private var bookURL: URL? {
        guard let home = URL(string: savedServer) else { return nil }
        let path = openPath.trimmingCharacters(in: .whitespacesAndNewlines)
        if path.isEmpty { return home }
        return URL(string: path, relativeTo: home)?.absoluteURL ?? home
    }

    private var serverForm: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 20) {
                Image("LaunchMark")
                    .resizable()
                    .scaledToFit()
                    .frame(width: 72, height: 72)
                    .accessibilityHidden(true)
                Text("Saveadish")
                    .font(.largeTitle.weight(.bold))
                    .foregroundStyle(enamelInk)
                Text("Enter the family server. This phone talks only to that server.")
                    .foregroundStyle(enamelInk.opacity(0.8))
                TextField("https://saveadish.bradd.us", text: $draftServer)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    .padding(14)
                    .background(.white.opacity(0.72), in: RoundedRectangle(cornerRadius: 14))
                Button("Open the book") {
                    if let cleaned = cleanedServer(draftServer) {
                        savedServer = cleaned
                        editingServer = false
                    }
                }
                .buttonStyle(.borderedProminent)
                .tint(enamelAccent)
                .disabled(cleanedServer(draftServer) == nil)
                if !savedServer.isEmpty {
                    Button("Keep the current server") {
                        editingServer = false
                    }
                    .foregroundStyle(enamelHeader)
                }
                Spacer()
            }
            .padding(24)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(enamelGround)
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

func cleanedServer(_ raw: String) -> String? {
    var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    if text.isEmpty { return nil }
    if !text.contains("://") {
        text = "https://\(text)"
    }
    guard let url = URL(string: text), let host = url.host, !host.isEmpty else {
        return nil
    }
    let scheme = url.scheme?.lowercased() ?? ""
    guard scheme == "https" || scheme == "http" else { return nil }
    var cleaned = url.absoluteString
    while cleaned.hasSuffix("/") {
        cleaned.removeLast()
    }
    return cleaned
}

struct BookView: View {
    let url: URL
    let home: URL
    let changeServer: () -> Void
    @State private var loading = true
    @State private var failure = ""

    var body: some View {
        ZStack {
            BookWebView(url: url, home: home, loading: $loading, failure: $failure)
                .ignoresSafeArea()
            if loading && failure.isEmpty {
                ProgressView("Opening the book…")
                    .padding()
                    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16))
            }
            if !failure.isEmpty {
                VStack(spacing: 12) {
                    Text(failure)
                        .multilineTextAlignment(.center)
                    Button("Try again") {
                        failure = ""
                        loading = true
                        NotificationCenter.default.post(name: .saveadishReload, object: nil)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(enamelAccent)
                    Button("Change server", action: changeServer)
                }
                .padding()
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16))
                .padding()
            }
        }
        .background(enamelGround)
    }
}
