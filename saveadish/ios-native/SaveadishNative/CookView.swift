import SwiftUI
import UIKit

struct CookView: View {
    @EnvironmentObject private var cookTimer: CookTimerController
    let recipe: Recipe

    @State private var stepIndex = 0
    @State private var showIngredients = false
    @State private var keepScreenOn = false
    @State private var isVisible = false

    private var steps: [RecipeStep] { recipe.steps }

    private var currentStep: RecipeStep? {
        guard steps.indices.contains(stepIndex) else { return nil }
        return steps[stepIndex]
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
            cookTimer.restoreIfNeeded()
            cookTimer.refreshFromClock()
        }
        .onDisappear {
            isVisible = false
            UIApplication.shared.isIdleTimerDisabled = false
        }
        .onChange(of: keepScreenOn) { _, _ in
            syncIdleTimer()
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

                if cookTimer.isActive {
                    timerPanel(minutes: currentStep?.timerMinutes)
                } else if let minutes = currentStep?.timerMinutes, minutes > 0 {
                    timerPanel(minutes: minutes)
                }
            }
            .padding(20)
        }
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
                if cookTimer.isRunning || cookTimer.pausedRemaining != nil {
                    Text("This timer stays on the Lock Screen and Dynamic Island.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                if !cookTimer.liveActivityNote.isEmpty {
                    Text(cookTimer.liveActivityNote)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                HStack {
                    if cookTimer.isRunning {
                        Button("Pause") { cookTimer.pause() }
                    } else if cookTimer.pausedRemaining != nil {
                        Button("Resume") { cookTimer.resume() }
                    }
                    Button(cookTimer.finished ? "Dismiss" : "Cancel", role: cookTimer.finished ? nil : .destructive) {
                        cookTimer.cancel()
                    }
                }
                .buttonStyle(.bordered)
            } else if let minutes, minutes > 0 {
                Button {
                    cookTimer.start(recipe: recipe, stepIndex: stepIndex, minutes: minutes)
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

    private func syncIdleTimer() {
        UIApplication.shared.isIdleTimerDisabled = isVisible && keepScreenOn
    }
}
