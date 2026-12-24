import SwiftUI
import UIKit

struct CookView: View {
    let recipe: Recipe

    @State private var stepIndex = 0
    @State private var showIngredients = false
    @State private var keepScreenOn = false
    @State private var isVisible = false
    @State private var remainingSeconds: Int?
    @State private var timerRunning = false
    @State private var timerFinished = false
    @State private var timerTask: Task<Void, Never>?

    private var steps: [RecipeStep] { recipe.steps }

    private var currentStep: RecipeStep? {
        guard steps.indices.contains(stepIndex) else { return nil }
        return steps[stepIndex]
    }

    private var stepCountText: String {
        if steps.isEmpty { return "No steps" }
        return "Step \(stepIndex + 1) of \(steps.count)"
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            stepBody
            Divider()
            controls
        }
        .background(Color(.systemBackground))
        .navigationTitle(recipe.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    showIngredients = true
                } label: {
                    Label("Ingredients", systemImage: "list.bullet")
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Toggle(isOn: $keepScreenOn) {
                    Label("Keep screen on", systemImage: keepScreenOn ? "sun.max.fill" : "sun.max")
                }
                .toggleStyle(.button)
                .accessibilityLabel("Keep screen on")
            }
        }
        .sheet(isPresented: $showIngredients) {
            ingredientsSheet
        }
        .onAppear {
            isVisible = true
            syncIdleTimer()
        }
        .onDisappear {
            isVisible = false
            UIApplication.shared.isIdleTimerDisabled = false
            stopTimer()
        }
        .onChange(of: keepScreenOn) { _, _ in
            syncIdleTimer()
        }
        .onChange(of: stepIndex) { _, _ in
            stopTimer()
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(stepCountText)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(.secondary)
            Text(recipe.title)
                .font(.headline)
                .foregroundStyle(.primary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
        .accessibilityElement(children: .combine)
    }

    private var stepBody: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text(currentStep?.text ?? "This recipe has no steps yet. You can still read the ingredients.")
                    .font(.title2)
                    .foregroundStyle(.primary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)

                if let minutes = currentStep?.timerMinutes, minutes > 0 {
                    timerPanel(minutes: minutes)
                }
            }
            .padding(20)
        }
    }

    private func timerPanel(minutes: Double) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if let remainingSeconds {
                Text(timerFinished ? "Time's up" : clockText(remainingSeconds))
                    .font(.largeTitle.monospacedDigit().weight(.semibold))
                    .foregroundStyle(timerFinished ? Color.accentColor : Color.primary)
                    .accessibilityLabel(timerFinished ? "Timer finished" : "\(remainingSeconds) seconds remaining")
                HStack {
                    if timerRunning {
                        Button("Pause") { pauseTimer() }
                    } else if !timerFinished {
                        Button("Resume") { resumeTimer() }
                    }
                    Button("Cancel", role: .destructive) { stopTimer() }
                }
                .buttonStyle(.bordered)
            } else {
                Button {
                    startTimer(minutes: minutes)
                } label: {
                    Label("Start timer · \(timerLabel(minutes))", systemImage: "timer")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(.secondarySystemBackground), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private var controls: some View {
        HStack(spacing: 12) {
            Button("Previous") {
                stepIndex = max(0, stepIndex - 1)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(stepIndex == 0 || steps.isEmpty)

            Spacer()

            Button("Ingredients") {
                showIngredients = true
            }
            .buttonStyle(.bordered)
            .controlSize(.large)

            Spacer()

            Button("Next") {
                stepIndex = min(steps.count - 1, stepIndex + 1)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .disabled(steps.isEmpty || stepIndex + 1 >= steps.count)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 12)
        .background(.bar)
    }

    private var ingredientsSheet: some View {
        NavigationStack {
            List {
                if recipe.ingredients.isEmpty {
                    Text("No ingredients listed.")
                        .foregroundStyle(.secondary)
                } else {
                    ForEach(Array(recipe.ingredients.enumerated()), id: \.offset) { _, ingredient in
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text(ingredient.line)
                            if ingredient.optional {
                                Text("optional")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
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

    private func startTimer(minutes: Double) {
        remainingSeconds = max(1, Int((minutes * 60).rounded()))
        timerFinished = false
        resumeTimer()
    }

    private func resumeTimer() {
        guard let remainingSeconds, remainingSeconds > 0 else { return }
        timerRunning = true
        timerFinished = false
        timerTask?.cancel()
        timerTask = Task { @MainActor in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
                guard var remaining = self.remainingSeconds else { return }
                remaining -= 1
                self.remainingSeconds = remaining
                if remaining <= 0 {
                    timerRunning = false
                    timerFinished = true
                    UINotificationFeedbackGenerator().notificationOccurred(.success)
                    return
                }
            }
        }
    }

    private func pauseTimer() {
        timerTask?.cancel()
        timerTask = nil
        timerRunning = false
    }

    private func stopTimer() {
        timerTask?.cancel()
        timerTask = nil
        timerRunning = false
        timerFinished = false
        remainingSeconds = nil
    }

    private func syncIdleTimer() {
        UIApplication.shared.isIdleTimerDisabled = isVisible && keepScreenOn
    }
}
