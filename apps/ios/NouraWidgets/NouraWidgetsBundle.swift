import SwiftUI
import WidgetKit

@main
struct NouraWidgetsBundle: WidgetBundle {
    var body: some Widget {
        QuickCaptureWidget()
        TodayTasksWidget()
    }
}
