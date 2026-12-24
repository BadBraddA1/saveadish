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
                    countdown(context.state, font: .title3.weight(.semibold))
                        .frame(width: 64, alignment: .trailing)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.attributes.recipeTitle)
                            .font(.headline)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                        Text(context.attributes.stepLabel)
                            .font(.caption)
                            .foregroundStyle(.white.opacity(0.8))
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            } compactLeading: {
                Image(systemName: context.state.finished ? "checkmark.circle.fill" : "timer")
                    .foregroundStyle(Brand.ground)
            } compactTrailing: {
                countdown(context.state, font: .caption.weight(.semibold))
                    .frame(width: 46, alignment: .trailing)
            } minimal: {
                Image(systemName: context.state.finished ? "checkmark.circle.fill" : "timer")
                    .foregroundStyle(Brand.ground)
            }
            .keylineTint(Brand.ground)
        }
    }

    private func lockScreen(_ context: ActivityViewContext<CookTimerAttributes>) -> some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(context.state.finished ? "Time's up" : "Cook timer")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(Brand.ground)
                    .lineLimit(1)
                Text(context.attributes.recipeTitle)
                    .font(.headline)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                Text(context.attributes.stepLabel)
                    .font(.subheadline)
                    .foregroundStyle(.white.opacity(0.82))
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            countdown(context.state, font: .title.weight(.semibold))
                .frame(width: 78, alignment: .trailing)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 14)
    }

    private func countdown(_ state: CookTimerAttributes.ContentState, font: Font) -> some View {
        timerText(state)
            .font(font)
            .monospacedDigit()
            .foregroundStyle(.white)
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .multilineTextAlignment(.trailing)
    }

    @ViewBuilder
    private func timerText(_ state: CookTimerAttributes.ContentState) -> some View {
        if state.finished {
            Text("Done")
        } else if let paused = state.pausedRemaining {
            Text(clockText(paused))
        } else if state.endDate > Date() {
            Text(
                timerInterval: Date.now...state.endDate,
                pauseTime: nil,
                countsDown: true,
                showsHours: false
            )
        } else {
            Text("Done")
        }
    }

    private func clockText(_ seconds: Int) -> String {
        let clamped = max(0, seconds)
        return String(format: "%d:%02d", clamped / 60, clamped % 60)
    }
}
