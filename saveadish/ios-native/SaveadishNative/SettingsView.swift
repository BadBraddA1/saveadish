import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var session: SessionStore

    @State private var signingOut = false
    @State private var errorMessage = ""

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Name", value: signedInName)
                    if let username = session.user?.username, !username.isEmpty {
                        LabeledContent("Username", value: username)
                    }
                } header: {
                    Text("Account")
                }

                Section {
                    LabeledContent("Address", value: session.server)
                } header: {
                    Text("Family server")
                } footer: {
                    Text("This address was saved when you signed in. The recipes, week, and grocery list all come from that server.")
                }

                Section {
                    LabeledContent("App", value: "Saveadish")
                    LabeledContent("Version", value: appVersion)
                } header: {
                    Text("About")
                }

                if !errorMessage.isEmpty {
                    Section {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                    }
                }

                Section {
                    Button(role: .destructive) {
                        Task { await signOut() }
                    } label: {
                        if signingOut {
                            ProgressView()
                                .frame(maxWidth: .infinity)
                        } else {
                            Text("Sign out")
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .disabled(signingOut)
                }
            }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.large)
        }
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
