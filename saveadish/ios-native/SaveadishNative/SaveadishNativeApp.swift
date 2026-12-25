import SwiftUI
import UserNotifications

@main
struct SaveadishNativeApp: App {
    @StateObject private var session = SessionStore()
    @StateObject private var cookTimer = CookTimerController()
    @StateObject private var ingredientChecks = IngredientCheckStore()
    @Environment(\.scenePhase) private var scenePhase

    init() {
        UNUserNotificationCenter.current().delegate = CookTimerNotificationDelegate.shared
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(session)
                .environmentObject(cookTimer)
                .environmentObject(ingredientChecks)
                .tint(Color("AccentColor"))
                .bookBackground()
                .task {
                    cookTimer.restoreIfNeeded()
                    await session.restore()
                }
                .onChange(of: scenePhase) { _, phase in
                    cookTimer.handleScenePhase(phase)
                }
        }
    }
}

struct RootView: View {
    @EnvironmentObject private var session: SessionStore

    var body: some View {
        Group {
            if session.isSignedIn {
                MainTabView()
            } else {
                SignInView()
            }
        }
    }
}

struct MainTabView: View {
    var body: some View {
        TabView {
            RecipesView()
                .tabItem { Label("Recipes", systemImage: "book") }
            PlanView()
                .tabItem { Label("Week", systemImage: "calendar") }
            GroceryView()
                .tabItem { Label("List", systemImage: "cart") }
            AddRecipeView()
                .tabItem { Label("Add", systemImage: "plus") }
            SettingsView()
                .tabItem { Label("Settings", systemImage: "gearshape") }
        }
    }
}
