extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView, macCoreOffMain else { fatalError("missing worker") }
    func check(_ title: String) -> SceneControlView {
      let deadline = Date().addingTimeInterval(10)
      repeat {
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        window.layoutIfNeeded()
        if let id = host.testIds.first(where: { $0.value == "button-0" })?.key,
          let button = host.views[id] as? SceneControlView,
          let face = button.subviews.compactMap({ $0 as? MacButtonFace }).first,
          face.cell.title == title, face.cell.image != nil,
          button.bounds.width == ceil(face.cell.cellSize.width), !macImagesPending(host)
        {
          return button
        }
      } while Date() < deadline
      fatalError("worker did not fit \(title) \(host.sessionError())")
    }
    let first = check("Trail")
    let id = host.testIds.first(where: { $0.value == "rows" })!.key
    let list = host.views[id] as! SceneScrollView
    precondition(list.verticalScroller?.controlSize == .small)
    precondition(first.accessibilityPerformPress())
    precondition(check("Clear trail") === first)
    precondition(
      host.views[id] === list && !list.hasVerticalScroller && !list.hasHorizontalScroller)
    precondition(first.accessibilityPerformPress())
    precondition(check("Trail") === first)
    precondition(host.views[id] === list && list.hasVerticalScroller && list.hasHorizontalScroller)
    precondition(list.verticalScroller?.controlSize == .small)
  }
}
