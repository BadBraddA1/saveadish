import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var session: SessionStore

    @State private var signingOut = false
    @State private var errorMessage = ""

    var body: some View {
        NavigationStack {
            Form {
                Section("Signed in") {
                    LabeledContent("Name", value: signedInName)
                    if let username = session.user?.username, !username.isEmpty {
                        LabeledContent("Username", value: username)
                    }
                }

                Section {
                    Text(session.server)
                        .textSelection(.enabled)
                        .foregroundStyle(.primary)
                } header: {
                    Text("Server")
                } footer: {
                    Text("This phone stays on the family server saved at sign-in.")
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
        }
    }

    private var signedInName: String {
        let displayName = session.user?.displayName.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !displayName.isEmpty { return displayName }
        return session.user?.username ?? ""
    }

    private func signOut() async {
        errorMessage = ""
        signingOut = true
        defer { signingOut = false }
        await session.signOut()
    }
}
