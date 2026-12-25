import SwiftUI
import UIKit

struct CookView: View {
    @EnvironmentObject private var session: SessionStore
    @EnvironmentObject private var cookTimer: CookTimerController
    @EnvironmentObject private var ingredientChecks: IngredientCheckStore
    @Environment(\.colorScheme) private var scheme
    let recipe: Recipe
    var servings: Double? = nil

    @State private var stepIndex = 0
    @State private var showIngredients = false
    @State private var keepScreenOn = false
    @State private var isVisible = false
    @State private var isMarkingCooked = false
    @State private var cookedMessage = ""
    @State private var cookError = ""
    @State private var shownIngredients: [Ingredient] = []

    private var steps: [RecipeStep] { recipe.steps }

    private var currentStep: RecipeStep? {
        guard steps.indices.contains(stepIndex) else { return nil }
        return steps[stepIndex]
    }

    private var isLastStep: Bool {
        steps.isEmpty || stepIndex + 1 >= steps.count
    }

    private var stepCountText: String {
        if steps.isEmpty { return "No steps" }
        return "Step \(stepIndex + 1) of \(steps.count)"
    }

    private var timerBelongsHere: Bool {
        cookTimer.recipeID == nil || cookTimer.recipeID == recipe.id
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            stepBody
        }
        .bookBackground()
        .navigationTitle(recipe.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    showIngredients = true
                } label: {
                    Label("Ingredients", systemImage: "list.bullet")
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            controls
        }
        .sheet(isPresented: $showIngredients) {
            ingredientsSheet
                .environmentObject(session)
                .environmentObject(ingredientChecks)
        }
        .onAppear {
            isVisible = true
            syncIdleTimer()
            cookTimer.prepareAlerts()
            cookTimer.restoreIfNeeded()
            cookTimer.refreshFromClock()
        }
        .task {
            await loadScaledIngredients()
        }
        .onDisappear {
            isVisible = false
            UIApplication.shared.isIdleTimerDisabled = false
        }
        .onChange(of: keepScreenOn) { _, _ in
            syncIdleTimer()
        }
        .alert("Could not mark as cooked", isPresented: cookErrorPresented) {
            Button("OK", role: .cancel) { cookError = "" }
        } message: {
            Text(cookError)
        }
    }

    private var cookErrorPresented: Binding<Bool> {
        Binding(
            get: { !cookError.isEmpty },
            set: { if !$0 { cookError = "" } }
        )
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(stepCountText)
                    .font(Brand.title(.title3).weight(.semibold))
                    .foregroundStyle(Color.accentColor)
                Spacer(minLength: 8)
                Button {
                    keepScreenOn.toggle()
                } label: {
                    Label(keepScreenOn ? "Screen stays on" : "Keep screen on", systemImage: keepScreenOn ? "sun.max.fill" : "sun.max")
                        .font(.subheadline.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                }
                .buttonStyle(.plain)
                .foregroundStyle(keepScreenOn ? Color("AccentInk") : Color.primary)
                .background(keepScreenOn ? Color.accentColor : Brand.card(scheme), in: Capsule())
                .accessibilityAddTraits(keepScreenOn ? .isSelected : [])
            }

            if !steps.isEmpty {
                progressTrack
            }
        }
        .padding(.horizontal, 20)
        .padding(.top, 8)
        .padding(.bottom, 12)
        .accessibilityElement(children: .contain)
    }

    private var progressTrack: some View {
        GeometryReader { proxy in
            let progress = steps.isEmpty ? 0 : CGFloat(stepIndex + 1) / CGFloat(steps.count)
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(Brand.ground.opacity(scheme == .dark ? 0.28 : 0.7))
                Capsule()
                    .fill(Color.accentColor)
                    .frame(width: max(10, proxy.size.width * progress))
            }
        }
        .frame(height: 8)
        .accessibilityHidden(true)
        .animation(.easeOut(duration: 0.22), value: stepIndex)
    }

    private var stepBody: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                stepCard
                if cookTimer.isActive {
                    timerPanel(minutes: currentStep?.timerMinutes)
                } else if let minutes = currentStep?.timerMinutes, minutes > 0 {
                    timerPanel(minutes: minutes)
                }
                if !cookedMessage.isEmpty {
                    Label(cookedMessage, systemImage: "checkmark.circle.fill")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                }
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 24)
        }
    }

    private var stepCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            if !steps.isEmpty {
                Text("\(stepIndex + 1)")
                    .font(Brand.title(.largeTitle).weight(.semibold))
                    .foregroundStyle(Color.accentColor)
                    .accessibilityHidden(true)
            }
            Text(currentStep?.text ?? "This recipe has no steps yet. You can still read the ingredients.")
                .font(Brand.title(.title).weight(.semibold))
                .foregroundStyle(.primary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
                .lineSpacing(4)
        }
        .padding(20)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .id(stepIndex)
        .transition(.opacity.combined(with: .move(edge: .trailing)))
        .accessibilityElement(children: .combine)
        .accessibilityLabel(stepCountText)
        .accessibilityValue(currentStep?.text ?? "This recipe has no steps yet.")
    }

    private func timerPanel(minutes: Double?) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if cookTimer.isActive {
                TimelineView(.periodic(from: .now, by: 1)) { context in
                    let remaining = cookTimer.remainingSeconds(at: context.date) ?? 0
                    let finished = cookTimer.finished || (cookTimer.isRunning && remaining <= 0)
                    Text(finished ? "Time's up" : clockText(remaining))
                        .font(.largeTitle.monospacedDigit().weight(.semibold))
                        .foregroundStyle(finished ? Color.accentColor : Color.primary)
                        .accessibilityLabel(cookTimer.finished ? "Timer finished" : "\(remaining) seconds remaining")
                        .task(id: context.date) {
                            cookTimer.refreshFromClock()
                        }
                }
                if !timerBelongsHere {
                    Text("This timer is for \(cookTimer.recipeTitle).")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                } else if !cookTimer.stepLabel.isEmpty {
                    Text(cookTimer.stepLabel)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                if cookTimer.finished {
                    Text(cookTimer.alarmPlaying
                         ? "The alarm keeps ringing until you dismiss it."
                         : "Time's up.")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                } else if cookTimer.isRunning || cookTimer.pausedRemaining != nil {
                    Text("This timer stays on the Lock Screen and Dynamic Island.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                if !cookTimer.liveActivityNote.isEmpty {
                    Text(cookTimer.liveActivityNote)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                if !cookTimer.alertNote.isEmpty {
                    Text(cookTimer.alertNote)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                HStack(spacing: 10) {
                    if cookTimer.isRunning {
                        Button("Pause") { cookTimer.pause() }
                            .buttonStyle(.bordered)
                            .controlSize(.large)
                    } else if cookTimer.pausedRemaining != nil {
                        Button("Resume") { cookTimer.resume() }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.large)
                    }
                    if cookTimer.finished {
                        Button("Dismiss") { cookTimer.cancel() }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.large)
                    } else {
                        Button("Cancel", role: .destructive) { cookTimer.cancel() }
                            .buttonStyle(.bordered)
                            .controlSize(.large)
                    }
                }
            } else if let minutes, minutes > 0 {
                Button {
                    cookTimer.start(recipe: recipe, stepIndex: stepIndex, minutes: minutes)
                } label: {
                    Label("Start \(timerLabel(minutes)) timer", systemImage: "timer")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
    }

    private var controls: some View {
        HStack(spacing: 12) {
            Button("Previous") {
                goToStep(stepIndex - 1)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(stepIndex == 0 || steps.isEmpty)
            .frame(maxWidth: .infinity)

            if isLastStep {
                Button {
                    Task { await markCooked() }
                } label: {
                    if isMarkingCooked {
                        ProgressView()
                            .frame(maxWidth: .infinity)
                    } else {
                        Text(cookedMessage.isEmpty ? "We cooked this" : "Cooked")
                            .frame(maxWidth: .infinity)
                    }
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(isMarkingCooked || !cookedMessage.isEmpty)
                .frame(maxWidth: .infinity)
            } else {
                Button("Next") {
                    goToStep(stepIndex + 1)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .frame(maxWidth: .infinity)
            }
        }
        .padding(.horizontal, 20)
        .padding(.top, 10)
        .padding(.bottom, 8)
        .background(Brand.paper(scheme).opacity(0.96))
    }

    private var ingredientsSheet: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    if recipe.ingredients.isEmpty {
                        Text("No ingredients listed.")
                            .foregroundStyle(.secondary)
                            .padding(16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Brand.card(scheme), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    } else {
                        if let servings, let base = recipe.servingCount, servings != base {
                            Text("Amounts for \(servingsLabel(servings)).")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                        HStack {
                            Text(ingredientProgressText)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                            Spacer()
                            if ingredientChecks.gatheredCount(recipeID: recipe.id, ingredients: recipe.ingredients) > 0 {
                                Button("Uncheck all") {
                                    ingredientChecks.clear(recipeID: recipe.id)
                                }
                                .font(.subheadline.weight(.semibold))
                            }
                        }
                        ForEach(Array(recipe.ingredients.enumerated()), id: \.offset) { index, ingredient in
                            let shown = shownIngredients.indices.contains(index) ? shownIngredients[index] : ingredient
                            IngredientCheckRow(
                                ingredient: ingredient,
                                checked: ingredientChecks.isChecked(
                                    recipeID: recipe.id,
                                    index: index,
                                    ingredient: ingredient,
                                    ingredients: recipe.ingredients
                                ),
                                showsCard: true,
                                displayLine: shown.line
                            ) {
                                ingredientChecks.toggle(
                                    recipeID: recipe.id,
                                    index: index,
                                    ingredient: ingredient,
                                    ingredients: recipe.ingredients
                                )
                            }
                        }
                    }
                }
                .padding(20)
            }
            .bookBackground()
            .navigationTitle("Ingredients")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { showIngredients = false }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private var ingredientProgressText: String {
        let gathered = ingredientChecks.gatheredCount(recipeID: recipe.id, ingredients: recipe.ingredients)
        if gathered == 0 {
            return "Tap an ingredient when you have it."
        }
        return "\(gathered) of \(recipe.ingredients.count) gathered"
    }

    private func goToStep(_ next: Int) {
        guard steps.indices.contains(next) else { return }
        withAnimation(.easeOut(duration: 0.22)) {
            stepIndex = next
        }
    }

    private func servingsLabel(_ value: Double) -> String {
        if value == floor(value) {
            return "\(Int(value))"
        }
        return String(format: "%g", value)
    }

    private func timerLabel(_ minutes: Double) -> String {
        if minutes == floor(minutes) {
            return "\(Int(minutes)) min"
        }
        return String(format: "%g min", minutes)
    }

    private func clockText(_ seconds: Int) -> String {
        let clamped = max(0, seconds)
        return String(format: "%d:%02d", clamped / 60, clamped % 60)
    }

    private func syncIdleTimer() {
        UIApplication.shared.isIdleTimerDisabled = isVisible && keepScreenOn
    }

    @MainActor
    private func loadScaledIngredients() async {
        shownIngredients = recipe.ingredients
        guard let servings, let base = recipe.servingCount, servings != base else { return }
        if let scaled = try? await session.api.recipe(id: recipe.id, servings: servings) {
            shownIngredients = scaled.ingredients
        }
    }

    @MainActor
    private func markCooked() async {
        isMarkingCooked = true
        defer { isMarkingCooked = false }
        do {
            try await session.api.markCooked(id: recipe.id)
            ingredientChecks.clear(recipeID: recipe.id)
            cookedMessage = "Marked as cooked today."
            cookError = ""
        } catch {
            cookError = error.localizedDescription
        }
    }
}
