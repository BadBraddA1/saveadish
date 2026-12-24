import SwiftUI
import WebKit

struct BookWebView: UIViewRepresentable {
    let url: URL
    let home: URL
    @Binding var loading: Bool
    @Binding var failure: String

    func makeCoordinator() -> Coordinator {
        Coordinator(home: home, loading: $loading, failure: $failure)
    }

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.defaultWebpagePreferences.allowsContentJavaScript = true
        config.websiteDataStore = .default()
        config.applicationNameForUserAgent = "SaveadishApp"
        let view = WKWebView(frame: .zero, configuration: config)
        view.navigationDelegate = context.coordinator
        view.uiDelegate = context.coordinator
        view.allowsBackForwardNavigationGestures = true
        view.scrollView.contentInsetAdjustmentBehavior = .never
        view.scrollView.keyboardDismissMode = .interactive
        view.scrollView.minimumZoomScale = 1
        view.scrollView.maximumZoomScale = 1
        view.scrollView.bouncesZoom = false
        view.scrollView.pinchGestureRecognizer?.isEnabled = false
        let refresh = UIRefreshControl()
        refresh.addTarget(context.coordinator, action: #selector(Coordinator.reload), for: .valueChanged)
        view.scrollView.refreshControl = refresh
        context.coordinator.webView = view
        context.coordinator.loadedStart = url.absoluteString
        view.load(URLRequest(url: url))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        context.coordinator.loading = $loading
        context.coordinator.failure = $failure
        context.coordinator.home = home
        if view.url == nil || view.url?.absoluteString != url.absoluteString {
            if context.coordinator.loadedStart != url.absoluteString {
                context.coordinator.loadedStart = url.absoluteString
                view.load(URLRequest(url: url))
            }
        }
    }

    final class Coordinator: NSObject, WKNavigationDelegate, WKUIDelegate {
        var home: URL
        var loading: Binding<Bool>
        var failure: Binding<String>
        var loadedStart = ""
        weak var webView: WKWebView?

        init(home: URL, loading: Binding<Bool>, failure: Binding<String>) {
            self.home = home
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
            failure.wrappedValue = ""
            loading.wrappedValue = true
            if let current = webView?.url {
                webView?.load(URLRequest(url: current))
            } else {
                webView?.load(URLRequest(url: home))
            }
        }

        func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
            loading.wrappedValue = true
            failure.wrappedValue = ""
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            loading.wrappedValue = false
            webView.scrollView.refreshControl?.endRefreshing()
        }

        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
            finishFailure(error)
        }

        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
            finishFailure(error)
        }

        func webView(
            _ webView: WKWebView,
            decidePolicyFor navigationAction: WKNavigationAction,
            decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
        ) {
            guard let target = navigationAction.request.url else {
                decisionHandler(.allow)
                return
            }
            if target.scheme == "saveadish" {
                SaveadishLink.handle(target)
                decisionHandler(.cancel)
                return
            }
            if target.scheme == "http" || target.scheme == "https" {
                if let host = target.host, let homeHost = home.host, host != homeHost {
                    UIApplication.shared.open(target)
                    decisionHandler(.cancel)
                    return
                }
            }
            decisionHandler(.allow)
        }

        func webView(
            _ webView: WKWebView,
            createWebViewWith configuration: WKWebViewConfiguration,
            for navigationAction: WKNavigationAction,
            windowFeatures: WKWindowFeatures
        ) -> WKWebView? {
            if let target = navigationAction.request.url {
                if target.host == home.host {
                    webView.load(URLRequest(url: target))
                } else {
                    UIApplication.shared.open(target)
                }
            }
            return nil
        }

        func webView(
            _ webView: WKWebView,
            runJavaScriptAlertPanelWithMessage message: String,
            initiatedByFrame frame: WKFrameInfo,
            completionHandler: @escaping () -> Void
        ) {
            presentAlert(message: message) { _ in completionHandler() }
        }

        func webView(
            _ webView: WKWebView,
            runJavaScriptConfirmPanelWithMessage message: String,
            initiatedByFrame frame: WKFrameInfo,
            completionHandler: @escaping (Bool) -> Void
        ) {
            presentAlert(message: message, confirm: true, completion: completionHandler)
        }

        private func finishFailure(_ error: Error) {
            let nsError = error as NSError
            if nsError.domain == NSURLErrorDomain && nsError.code == NSURLErrorCancelled {
                return
            }
            loading.wrappedValue = false
            webView?.scrollView.refreshControl?.endRefreshing()
            failure.wrappedValue = "The book could not be opened. Check the server address and the network."
        }

        private func presentAlert(message: String, confirm: Bool = false, completion: @escaping (Bool) -> Void) {
            guard let presenter = webView?.window?.rootViewController else {
                completion(false)
                return
            }
            let alert = UIAlertController(title: "Saveadish", message: message, preferredStyle: .alert)
            if confirm {
                alert.addAction(UIAlertAction(title: "Cancel", style: .cancel) { _ in completion(false) })
            }
            alert.addAction(UIAlertAction(title: "OK", style: .default) { _ in completion(true) })
            presenter.present(alert, animated: true)
        }
    }
}
