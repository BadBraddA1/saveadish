import SwiftUI

enum Brand {
    static let header = Color(red: 0.102, green: 0.220, blue: 0.188)
    static let ground = Color(red: 0.773, green: 0.816, blue: 0.796)
    static let ink = Color(red: 0.071, green: 0.129, blue: 0.110)
    static let sage = Color(red: 0.490, green: 0.580, blue: 0.541)

    static func paper(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 0.067, green: 0.102, blue: 0.090)
            : Color(red: 0.910, green: 0.933, blue: 0.922)
    }

    static func card(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 0.118, green: 0.173, blue: 0.153)
            : Color(red: 0.973, green: 0.984, blue: 0.980)
    }

    static func title(_ style: Font.TextStyle = .title) -> Font {
        .custom("Atkinson Hyperlegible Next", size: size(for: style), relativeTo: style)
    }

    private static func size(for style: Font.TextStyle) -> CGFloat {
        switch style {
        case .largeTitle: return 34
        case .title: return 28
        case .title2: return 22
        case .title3: return 20
        case .headline: return 17
        default: return 17
        }
    }
}

struct BookBackground: ViewModifier {
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content.background(Brand.paper(scheme).ignoresSafeArea())
    }
}

extension View {
    func bookBackground() -> some View {
        modifier(BookBackground())
    }
}
