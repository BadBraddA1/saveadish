import SwiftUI

struct SignInView: View {
    @EnvironmentObject var session: SessionStore

    @State private var serverDraft = ""
    @State private var changingServer = false
    @State private var username = ""
    @State private var password = ""
    @State private var errorMessage = ""
    @State private var busy = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Saveadish")
                            .font(.largeTitle.weight(.semibold))
                        Text("Family recipe book")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    .padding(.vertical, 8)
                    .listRowBackground(Color.clear)
                }

                Section {
                    LabeledContent("Server") {
                        Text(session.server)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.trailing)
                    }
                    if changingServer {
                        TextField("https://saveadish.bradd.us", text: $serverDraft)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .keyboardType(.URL)
                            .textContentType(.URL)
                            .disabled(busy)
                        Button("Save server") {
                            saveServer()
                        }
                        .disabled(busy)
                        Button("Cancel", role: .cancel) {
                            cancelServerChange()
                        }
                        .disabled(busy)
                    } else {
                        Button("Change server") {
                            beginServerChange()
                        }
                        .disabled(busy)
                    }
                } header: {
                    Text("Family server")
                } footer: {
                    Text("Save the family server here before you sign in. After that, this address stays put.")
                }

                Section("Account") {
                    TextField("Username", text: $username)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .textContentType(.username)
                        .disabled(busy || changingServer)
                    SecureField("Password", text: $password)
                        .textContentType(.password)
                        .disabled(busy || changingServer)
                }

                if !visibleError.isEmpty {
                    Section {
                        Text(visibleError)
                            .foregroundStyle(.red)
                            .accessibilityAddTraits(.isStaticText)
                    }
                }

                Section {
                    Button {
                        Task { await signIn() }
                    } label: {
                        if busy {
                            ProgressView()
                                .frame(maxWidth: .infinity)
                        } else {
                            Text("Sign in")
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .disabled(busy || changingServer || username.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || password.isEmpty)
                }
            }
            .navigationTitle("Sign in")
            .navigationBarTitleDisplayMode(.inline)
            .onAppear {
                if !changingServer {
                    serverDraft = session.server
                }
            }
        }
    }

    private var visibleError: String {
        if !errorMessage.isEmpty { return errorMessage }
        return session.bootError
    }

    private func beginServerChange() {
        serverDraft = session.server
        changingServer = true
        errorMessage = ""
    }

    private func cancelServerChange() {
        serverDraft = session.server
        changingServer = false
        errorMessage = ""
    }

    private func saveServer() {
        do {
            try session.updateServer(serverDraft)
            serverDraft = session.server
            changingServer = false
            errorMessage = ""
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    private func signIn() async {
        errorMessage = ""
        busy = true
        defer { busy = false }
        do {
            try await session.signIn(
                username: username.trimmingCharacters(in: .whitespacesAndNewlines),
                password: password
            )
            password = ""
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}
