import SwiftUI
import UIKit

@main
struct SaveadishApp: App {
    @UIApplicationDelegateAdaptor(SaveadishDelegate.self) private var delegate

    var body: some Scene {
        WindowGroup {
            ContentView()
                .onOpenURL { url in
                    SaveadishLink.handle(url)
                }
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                    if let url = activity.webpageURL {
                        SaveadishLink.handle(url)
                    }
                }
        }
    }
}

final class SaveadishDelegate: NSObject, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        performActionFor shortcutItem: UIApplicationShortcutItem,
        completionHandler: @escaping (Bool) -> Void
    ) {
        SaveadishShortcut.handle(shortcutItem)
        completionHandler(true)
    }

    func application(
        _ app: UIApplication,
        open url: URL,
        options: [UIApplication.OpenURLOptionsKey: Any] = [:]
    ) -> Bool {
        SaveadishLink.handle(url)
        return true
    }

    func application(
        _ application: UIApplication,
        continue userActivity: NSUserActivity,
        restorationHandler: @escaping ([UIUserActivityRestoring]?) -> Void
    ) -> Bool {
        guard userActivity.activityType == NSUserActivityTypeBrowsingWeb,
              let url = userActivity.webpageURL
        else {
            return false
        }
        SaveadishLink.handle(url)
        return true
    }
}

enum SaveadishShortcut {
    static let changeServer = "us.saveadish.app.change-server"

    static func handle(_ item: UIApplicationShortcutItem) {
        guard item.type == changeServer else { return }
        NotificationCenter.default.post(name: .saveadishChangeServer, object: nil)
    }
}

extension Notification.Name {
    static let saveadishChangeServer = Notification.Name("saveadishChangeServer")
    static let saveadishReload = Notification.Name("saveadishReload")
    static let saveadishOpenLink = Notification.Name("saveadishOpenLink")
}
