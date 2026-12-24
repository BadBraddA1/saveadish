import ActivityKit
import Foundation
import UIKit
import UserNotifications

@MainActor
final class CookTimerController: ObservableObject {
    @Published private(set) var recipeID: Int?
    @Published private(set) var recipeTitle = ""
    @Published private(set) var stepLabel = ""
    @Published private(set) var stepText = ""
    @Published private(set) var endDate: Date?
    @Published private(set) var pausedRemaining: Int?
    @Published private(set) var finished = false
    @Published private(set) var liveActivityNote = ""

    private var activity: Activity<CookTimerAttributes>?
    private var finishTask: Task<Void, Never>?
    private let notificationID = "saveadish.native.cook-timer"

    var isActive: Bool {
        endDate != nil || pausedRemaining != nil || finished
    }

    var isRunning: Bool {
        endDate != nil && pausedRemaining == nil && !finished
    }

    func remainingSeconds(at date: Date = Date()) -> Int? {
        if finished { return 0 }
        if let pausedRemaining { return pausedRemaining }
        guard let endDate else { return nil }
        return max(0, Int(endDate.timeIntervalSince(date).rounded(.up)))
    }

    func start(recipe: Recipe, stepIndex: Int, minutes: Double) {
        let seconds = max(1, Int((minutes * 60).rounded()))
        recipeID = recipe.id
        recipeTitle = recipe.title
        stepLabel = recipe.steps.isEmpty ? "Cook timer" : "Step \(stepIndex + 1) of \(recipe.steps.count)"
        stepText = recipe.steps.indices.contains(stepIndex) ? recipe.steps[stepIndex].text : recipe.title
        pausedRemaining = nil
        finished = false
        endDate = Date().addingTimeInterval(TimeInterval(seconds))
        liveActivityNote = ""
        Task { await beginLiveActivity() }
        scheduleFinishWatch()
        scheduleNotification(after: seconds)
    }

    func pause() {
        guard isRunning, let remaining = remainingSeconds(), remaining > 0 else { return }
        pausedRemaining = remaining
        endDate = nil
        finishTask?.cancel()
        finishTask = nil
        cancelNotification()
        Task { await updateLiveActivity() }
    }

    func resume() {
        guard let pausedRemaining, pausedRemaining > 0 else { return }
        endDate = Date().addingTimeInterval(TimeInterval(pausedRemaining))
        self.pausedRemaining = nil
        finished = false
        Task { await updateLiveActivity() }
        scheduleFinishWatch()
        scheduleNotification(after: pausedRemaining)
    }

    func cancel() {
        finishTask?.cancel()
        finishTask = nil
        cancelNotification()
        recipeID = nil
        recipeTitle = ""
        stepLabel = ""
        stepText = ""
        endDate = nil
        pausedRemaining = nil
        finished = false
        liveActivityNote = ""
        Task { await endLiveActivity() }
    }

    func restoreIfNeeded() {
        guard activity == nil else { return }
        guard let existing = Activity<CookTimerAttributes>.activities.first else { return }
        activity = existing
        recipeID = existing.attributes.recipeID
        recipeTitle = existing.attributes.recipeTitle
        stepLabel = existing.attributes.stepLabel
        stepText = existing.attributes.stepText
        let state = existing.content.state
        endDate = state.finished || state.pausedRemaining != nil ? nil : state.endDate
        pausedRemaining = state.pausedRemaining
        finished = state.finished || (!state.finished && state.pausedRemaining == nil && state.endDate <= Date())
        if finished {
            endDate = nil
            pausedRemaining = nil
        } else if isRunning {
            scheduleFinishWatch()
        }
    }

    func refreshFromClock() {
        guard isRunning, let remaining = remainingSeconds(), remaining <= 0 else { return }
        markFinished()
    }

    private func scheduleFinishWatch() {
        finishTask?.cancel()
        guard let endDate else { return }
        let delay = max(0, endDate.timeIntervalSinceNow)
        finishTask = Task { @MainActor in
            try? await Task.sleep(for: .seconds(delay))
            if Task.isCancelled { return }
            self.markFinished()
        }
    }

    private func markFinished() {
        guard !finished, pausedRemaining == nil else { return }
        finished = true
        endDate = nil
        finishTask = nil
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        Task { await updateLiveActivity() }
    }

    private func beginLiveActivity() async {
        await endLiveActivity()
        guard ActivityAuthorizationInfo().areActivitiesEnabled else {
            liveActivityNote = "Live Activities are off for Saveadish. The timer still runs in the app."
            return
        }
        let attributes = CookTimerAttributes(
            recipeID: recipeID ?? 0,
            recipeTitle: recipeTitle,
            stepLabel: stepLabel,
            stepText: stepText
        )
        do {
            activity = try Activity.request(
                attributes: attributes,
                content: currentContent(),
                pushType: nil
            )
            liveActivityNote = ""
        } catch {
            liveActivityNote = "The timer is running, but the Lock Screen activity could not start."
        }
    }

    private func updateLiveActivity() async {
        guard let activity else { return }
        await activity.update(currentContent())
    }

    private func endLiveActivity() async {
        let ending = Activity<CookTimerAttributes>.activities
        activity = nil
        for item in ending {
            await item.end(nil, dismissalPolicy: .immediate)
        }
    }

    private func currentContent() -> ActivityContent<CookTimerAttributes.ContentState> {
        let state = CookTimerAttributes.ContentState(
            endDate: endDate ?? Date(),
            pausedRemaining: pausedRemaining,
            finished: finished
        )
        let stale = finished ? Date().addingTimeInterval(15 * 60) : (endDate ?? Date().addingTimeInterval(60))
        return ActivityContent(state: state, staleDate: stale)
    }

    private func scheduleNotification(after seconds: Int) {
        cancelNotification()
        Task {
            let center = UNUserNotificationCenter.current()
            let granted = (try? await center.requestAuthorization(options: [.alert, .sound])) ?? false
            guard granted else { return }
            let content = UNMutableNotificationContent()
            content.title = "Time's up"
            content.body = recipeTitle.isEmpty ? "The cook timer finished." : "\(recipeTitle) timer finished."
            content.sound = .default
            let trigger = UNTimeIntervalNotificationTrigger(timeInterval: TimeInterval(max(1, seconds)), repeats: false)
            let request = UNNotificationRequest(identifier: notificationID, content: content, trigger: trigger)
            try? await center.add(request)
        }
    }

    private func cancelNotification() {
        UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: [notificationID])
    }
}
