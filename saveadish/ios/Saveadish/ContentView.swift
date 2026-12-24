import SwiftUI
import WebKit

struct ContentView: View {
    @AppStorage("saveadish.server") private var savedServer = ""
    @State private var draftServer = "https://saveadish.bradd.us"
    @State private var editingServer = false

    var body: some View {
        Group {
            if savedServer.isEmpty || editingServer {
                serverForm
            } else if let url = URL(string: savedServer) {
                BookView(url: url) {
                    draftServer = savedServer
                    editingServer = true
                }
            } else {
                serverForm
            }
        }
        .background(Color(red: 0.773, green: 0.816, blue: 0.796))
    }

    private var serverForm: some View {
        NavigationStack {
            Form {
                Section {
                    Text("Enter the family Saveadish server. The phone talks only to that server.")
                        .foregroundStyle(.secondary)
                    TextField("https://saveadish.bradd.us", text: $draftServer)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .keyboardType(.URL)
                }
                Section {
                    Button("Open the book") {
                        if let cleaned = cleanedServer(draftServer) {
                            savedServer = cleaned
                            editingServer = false
                        }
                    }
                    .disabled(cleanedServer(draftServer) == nil)
                }
            }
            .navigationTitle("Saveadish")
        }
    }
}

private func cleanedServer(_ raw: String) -> String? {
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
    return url.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
}

struct BookView: View {
    let url: URL
    let changeServer: () -> Void
    @State private var loading = true
    @State private var failure = ""

    var body: some View {
        NavigationStack {
            ZStack {
                BookWebView(url: url, loading: $loading, failure: $failure)
                if loading {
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
                    }
                    .padding()
                    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16))
                    .padding()
                }
            }
            .navigationTitle("Saveadish")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Server", action: changeServer)
                }
            }
        }
    }
}

extension Notification.Name {
    static let saveadishReload = Notification.Name("saveadishReload")
}

struct BookWebView: UIViewRepresentable {
    let url: URL
    @Binding var loading: Bool
    @Binding var failure: String

    func makeCoordinator() -> Coordinator {
        Coordinator(loading: $loading, failure: $failure)
    }

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.defaultWebpagePreferences.allowsContentJavaScript = true
        let view = WKWebView(frame: .zero, configuration: config)
        view.navigationDelegate = context.coordinator
        view.allowsBackForwardNavigationGestures = true
        view.scrollView.contentInsetAdjustmentBehavior = .automatic
        context.coordinator.webView = view
        view.load(URLRequest(url: url))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        context.coordinator.loading = $loading
        context.coordinator.failure = $failure
        if view.url == nil {
            view.load(URLRequest(url: url))
        }
    }

    final class Coordinator: NSObject, WKNavigationDelegate {
        var loading: Binding<Bool>
        var failure: Binding<String>
        weak var webView: WKWebView?

        init(loading: Binding<Bool>, failure: Binding<String>) {
            self.loading = loading
            self.failure = failure
            super.init()
            NotificationCenter.default.addObserver(
                self,
                selector: #selector(reload),
                name: .saveadishReload,
                object: nil
            )
        }

        @objc func reload() {
            webView?.reload()
        }

        func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
            loading.wrappedValue = true
            failure.wrappedValue = ""
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            loading.wrappedValue = false
        }

        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
            loading.wrappedValue = false
            failure.wrappedValue = "The book could not be opened. Check the server address and the network."
        }

        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
            loading.wrappedValue = false
            failure.wrappedValue = "The book could not be opened. Check the server address and the network."
        }
    }
}
