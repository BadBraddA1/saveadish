import ActivityKit
import Foundation

struct CookTimerAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var endDate: Date
        var pausedRemaining: Int?
        var finished: Bool
    }

    var recipeID: Int
    var recipeTitle: String
    var stepLabel: String
    var stepText: String
}
