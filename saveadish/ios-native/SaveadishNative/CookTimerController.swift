import ActivityKit
import AVFoundation
import Foundation
import SwiftUI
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
    @Published private(set) var alertNote = ""
    @Published private(set) var alarmPlaying = false

    private var activity: Activity<CookTimerAttributes>?
    private var finishTask: Task<Void, Never>?
    private var alarmPlayer: AVAudioPlayer?
    private var notificationGeneration = 0
    private let notificationID = "saveadish.native.cook-timer"

    init() {
        CookTimerNotificationDelegate.shared.controller = self
    }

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

    func prepareAlerts() {
        Task { await ensureNotificationPermission() }
    }

    func start(recipe: Recipe, stepIndex: Int, minutes: Double) {
        let seconds = max(1, Int((minutes * 60).rounded()))
        stopAlarm()
        recipeID = recipe.id
        recipeTitle = recipe.title
        stepLabel = recipe.steps.isEmpty ? "Cook timer" : "Step \(stepIndex + 1) of \(recipe.steps.count)"
        stepText = recipe.steps.indices.contains(stepIndex) ? recipe.steps[stepIndex].text : recipe.title
        pausedRemaining = nil
        finished = false
        endDate = Date().addingTimeInterval(TimeInterval(seconds))
        liveActivityNote = ""
        alertNote = ""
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
        stopAlarm()
        recipeID = nil
        recipeTitle = ""
        stepLabel = ""
        stepText = ""
        endDate = nil
        pausedRemaining = nil
        finished = false
        liveActivityNote = ""
        alertNote = ""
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
            if UIApplication.shared.applicationState == .active {
                startAlarm()
            }
        } else if isRunning {
            scheduleFinishWatch()
        }
    }

    func refreshFromClock() {
        guard isRunning, let remaining = remainingSeconds(), remaining <= 0 else { return }
        markFinished()
    }

    func handleScenePhase(_ phase: ScenePhase) {
        switch phase {
        case .active:
            refreshFromClock()
            if finished {
                startAlarm()
            }
        case .background:
            stopAlarm()
        default:
            break
        }
    }

    func notificationArrived() {
        refreshFromClock()
        if !finished, let endDate, endDate <= Date() {
            markFinished()
        } else if finished, UIApplication.shared.applicationState == .active {
            startAlarm()
        }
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
        if UIApplication.shared.applicationState == .active {
            startAlarm()
        }
        Task { await updateLiveActivity() }
    }

    private func startAlarm() {
        guard finished else { return }
        if alarmPlayer?.isPlaying == true {
            alarmPlaying = true
            return
        }
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .default, options: [.duckOthers])
            try session.setActive(true)
            guard let url = Bundle.main.url(forResource: "CookTimerAlarm", withExtension: "wav") else {
                alertNote = "The timer finished, but the alarm sound is missing from the app."
                return
            }
            let player = try AVAudioPlayer(contentsOf: url)
            player.numberOfLoops = -1
            player.volume = 1
            player.prepareToPlay()
            guard player.play() else {
                alertNote = "The timer finished, but the alarm could not start."
                return
            }
            alarmPlayer = player
            alarmPlaying = true
            if alertNote.hasPrefix("The timer finished") {
                alertNote = ""
            }
        } catch {
            alertNote = "The timer finished, but the alarm sound could not play."
        }
    }

    private func stopAlarm() {
        alarmPlayer?.stop()
        alarmPlayer = nil
        alarmPlaying = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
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
        if finished, UIApplication.shared.applicationState != .active {
            let alert = AlertConfiguration(
                title: "Time's up",
                body: LocalizedStringResource(stringLiteral: recipeTitle.isEmpty ? "The cook timer finished." : "\(recipeTitle) timer finished."),
                sound: .named("CookTimerChime.caf")
            )
            await activity.update(currentContent(), alertConfiguration: alert)
        } else {
            await activity.update(currentContent())
        }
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
        notificationGeneration += 1
        let generation = notificationGeneration
        Task {
            let granted = await ensureNotificationPermission()
            guard generation == notificationGeneration else { return }
            guard granted else {
                alertNote = "Notifications are off for Saveadish. The timer will still ring while the app is open."
                return
            }
            let content = UNMutableNotificationContent()
            content.title = "Time's up"
            content.body = recipeTitle.isEmpty ? "The cook timer finished." : "\(recipeTitle) timer finished."
            content.sound = UNNotificationSound(named: UNNotificationSoundName("CookTimerChime.caf"))
            content.interruptionLevel = .timeSensitive
            let trigger = UNTimeIntervalNotificationTrigger(timeInterval: TimeInterval(max(1, seconds)), repeats: false)
            let request = UNNotificationRequest(identifier: notificationID, content: content, trigger: trigger)
            try? await UNUserNotificationCenter.current().add(request)
        }
    }

    private func cancelNotification() {
        notificationGeneration += 1
        UNUserNotificationCenter.current().removePendingNotificationRequests(withIdentifiers: [notificationID])
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: [notificationID])
    }

    @discardableResult
    private func ensureNotificationPermission() async -> Bool {
        let center = UNUserNotificationCenter.current()
        let settings = await center.notificationSettings()
        switch settings.authorizationStatus {
        case .authorized, .provisional, .ephemeral:
            return true
        case .denied:
            return false
        case .notDetermined:
            return (try? await center.requestAuthorization(options: [.alert, .sound, .badge])) ?? false
        @unknown default:
            return false
        }
    }
}

final class CookTimerNotificationDelegate: NSObject, UNUserNotificationCenterDelegate {
    static let shared = CookTimerNotificationDelegate()
    weak var controller: CookTimerController?

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        await MainActor.run {
            controller?.notificationArrived()
        }
        // The in-app alarm is already looping, so the banner should not add a second chime.
        return [.banner, .list]
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse
    ) async {
        await MainActor.run {
            controller?.notificationArrived()
        }
    }
}
