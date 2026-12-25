import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var session: SessionStore
    @Environment(\.colorScheme) private var scheme

    @State private var signingOut = false
    @State private var errorMessage = ""

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    accountCard
                    serverCard
                    aboutCard

                    if !errorMessage.isEmpty {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                            .padding(16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }

                    Button(role: .destructive) {
                        Task { await signOut() }
                    } label: {
                        if signingOut {
                            ProgressView()
                                .frame(maxWidth: .infinity)
                        } else {
                            Text("Sign out")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.large)
                    .disabled(signingOut)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
            .bookBackground()
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.large)
        }
    }

    private var accountCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Account")
                .font(Brand.title(.title3).weight(.semibold))
            settingsRow("Name", value: signedInName)
            if let username = session.user?.username, !username.isEmpty {
                settingsRow("Username", value: username)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var serverCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Family server")
                .font(Brand.title(.title3).weight(.semibold))
            settingsRow("Address", value: session.server)
            Text("Recipes, the week, and the grocery list all come from this server.")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private var aboutCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("About")
                .font(Brand.title(.title3).weight(.semibold))
            settingsRow("App", value: "Saveadish")
            settingsRow("Version", value: appVersion)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func settingsRow(_ title: String, value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            Spacer(minLength: 8)
            Text(value)
                .font(.body)
                .multilineTextAlignment(.trailing)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .accessibilityElement(children: .combine)
    }

    private var signedInName: String {
        let displayName = session.user?.displayName.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !displayName.isEmpty { return displayName }
        return session.user?.username ?? ""
    }

    private var appVersion: String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.1"
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "1"
        return "\(version) (\(build))"
    }

    private func signOut() async {
        errorMessage = ""
        signingOut = true
        defer { signingOut = false }
        await session.signOut()
    }
}
