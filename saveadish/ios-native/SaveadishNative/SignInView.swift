import SwiftUI

struct SignInView: View {
    @EnvironmentObject var session: SessionStore
    @Environment(\.colorScheme) private var scheme

    @State private var serverDraft = ""
    @State private var changingServer = false
    @State private var username = ""
    @State private var password = ""
    @State private var errorMessage = ""
    @State private var busy = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Saveadish")
                            .font(Brand.title(.largeTitle).weight(.semibold))
                        Text("Family recipe book")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

                    VStack(alignment: .leading, spacing: 12) {
                        Text("Family server")
                            .font(Brand.title(.title3).weight(.semibold))
                        HStack {
                            Text("Server")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.secondary)
                            Spacer()
                            Text(session.server)
                                .foregroundStyle(.secondary)
                                .multilineTextAlignment(.trailing)
                        }
                        .padding(12)
                        .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        if changingServer {
                            TextField("https://saveadish.bradd.us", text: $serverDraft)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .keyboardType(.URL)
                                .textContentType(.URL)
                                .disabled(busy)
                                .padding(12)
                                .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                            Button("Save server") {
                                saveServer()
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(busy)
                            Button("Cancel") {
                                cancelServerChange()
                            }
                            .disabled(busy)
                        } else {
                            Button("Change server") {
                                beginServerChange()
                            }
                            .disabled(busy)
                        }
                        Text("Save the family server here before you sign in. After that, this address stays put.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

                    VStack(alignment: .leading, spacing: 12) {
                        Text("Account")
                            .font(Brand.title(.title3).weight(.semibold))
                        TextField("Username", text: $username)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .textContentType(.username)
                            .disabled(busy || changingServer)
                            .padding(12)
                            .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        SecureField("Password", text: $password)
                            .textContentType(.password)
                            .disabled(busy || changingServer)
                            .padding(12)
                            .background(Brand.paper(scheme), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))

                    if !visibleError.isEmpty {
                        Text(visibleError)
                            .foregroundStyle(.red)
                            .padding(16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                            .accessibilityAddTraits(.isStaticText)
                    }

                    Button {
                        Task { await signIn() }
                    } label: {
                        if busy {
                            ProgressView()
                                .frame(maxWidth: .infinity)
                        } else {
                            Text("Sign in")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .disabled(busy || changingServer || username.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || password.isEmpty)
                }
                .padding(16)
            }
            .bookBackground()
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
