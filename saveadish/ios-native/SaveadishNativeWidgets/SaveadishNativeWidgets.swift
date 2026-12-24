import ActivityKit
import SwiftUI
import WidgetKit

@main
struct SaveadishNativeWidgets: WidgetBundle {
    var body: some Widget {
        CookTimerLiveActivity()
    }
}

struct CookTimerLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: CookTimerAttributes.self) { context in
            lockScreen(context)
                .activityBackgroundTint(Brand.header)
                .activitySystemActionForegroundColor(.white)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Label("Saveadish", systemImage: "timer")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.white)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    timerText(context.state)
                        .font(.title3.monospacedDigit().weight(.semibold))
                        .foregroundStyle(.white)
                        .frame(minWidth: 56, alignment: .trailing)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.attributes.recipeTitle)
                            .font(.headline)
                            .foregroundStyle(.white)
                        Text(context.attributes.stepLabel)
                            .font(.caption)
                            .foregroundStyle(.white.opacity(0.8))
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            } compactLeading: {
                Image(systemName: context.state.finished ? "checkmark.circle.fill" : "timer")
                    .foregroundStyle(Brand.ground)
            } compactTrailing: {
                timerText(context.state)
                    .font(.caption.monospacedDigit().weight(.semibold))
                    .foregroundStyle(.white)
                    .frame(width: 52)
            } minimal: {
                Image(systemName: context.state.finished ? "checkmark.circle.fill" : "timer")
                    .foregroundStyle(Brand.ground)
            }
            .keylineTint(Brand.ground)
        }
    }

    private func lockScreen(_ context: ActivityViewContext<CookTimerAttributes>) -> some View {
        HStack(alignment: .center, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(context.state.finished ? "Time's up" : "Cook timer")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(Brand.ground)
                Text(context.attributes.recipeTitle)
                    .font(.headline)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                Text(context.attributes.stepLabel)
                    .font(.subheadline)
                    .foregroundStyle(.white.opacity(0.8))
            }
            Spacer(minLength: 8)
            timerText(context.state)
                .font(.largeTitle.monospacedDigit().weight(.semibold))
                .foregroundStyle(.white)
                .minimumScaleFactor(0.7)
        }
        .padding(16)
    }

    @ViewBuilder
    private func timerText(_ state: CookTimerAttributes.ContentState) -> some View {
        if state.finished {
            Text("Done")
        } else if let paused = state.pausedRemaining {
            Text(clockText(paused))
        } else if state.endDate > Date() {
            Text(timerInterval: Date.now...state.endDate, countsDown: true)
        } else {
            Text("Done")
        }
    }

    private func clockText(_ seconds: Int) -> String {
        let clamped = max(0, seconds)
        return String(format: "%d:%02d", clamped / 60, clamped % 60)
    }
}
