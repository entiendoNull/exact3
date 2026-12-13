extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    applicationDidFinishLaunching(Notification(name: NSApplication.didFinishLaunchingNotification))
    guard let window, let host = sessionView else { fatalError("missing window") }
    func find(_ name: String) -> UInt32? { host.testIds.first { $0.value == name }?.key }
    func expect(_ name: String, _ value: String) {
      let deadline = Date().addingTimeInterval(10)
      while true {
        window.layoutIfNeeded()
        let actual = find(name).flatMap { host.snapshot?.text($0) }
        if actual == value { return }
        if Date() > deadline {
          fatalError("\(name) expected \(value), got \(actual ?? "missing")")
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    func move(_ name: String, _ offset: Double) {
      guard let id = find(name), scriptAppScroll(host, id, offset),
        scriptAppScrollSettle(host, id)
      else { fatalError("cannot scroll \(name)") }
    }
    expect("status", "1:80:0:-")
    precondition(macCoreOffMain == expectsWorker)
    move("rows", 83)
    expect("status", "1:80:1:row:0:83:r2:3")
    move("rows", 83)
    move("rows", 120)
    expect("status", "1:80:2:row:0:120:r3:0")
    move("rows", 3000)
    expect("status", "1:90:3:row:0:3000:r75:0")
    move("rows", 3400)
    expect("status", "1:100:4:row:0:3400:r85:0")
    expect("item-89", "Row 89")
    move("rows", 0)
    expect("status", "2:100:5:row:0:0:r0:0")
    move("strip", 240)
    expect("page", "240:0:240:720:240")
    func press(_ name: String) {
      guard let id = find(name), host.performAccessiblePress(id) else {
        fatalError("missing \(name)")
      }
    }
    func waitForOffset(_ name: String, _ desired: Double) {
      let deadline = Date().addingTimeInterval(4)
      let view = host.views[find(name)!] as! SceneScrollView
      while abs(view.mainAxis().offset - desired) > 0.01 {
        if Date() > deadline {
          fatalError("\(name) expected \(desired), got \(view.mainAxis().offset)")
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
      }
    }
    press("end")
    waitForOffset("rows", 2440)
    expect("item-65", "Row 65")
    press("center")
    waitForOffset("rows", 1240)
    press("visible")
    press("missing")
    press("reveal")
    waitForOffset("strip", 480)
    waitForOffset("rows", 1240)
    press("before")
    waitForOffset("rows", 480)
    press("after")
    waitForOffset("rows", 960)
    press("anchor")
    waitForOffset("rows", 2009)
    expect("item-50", "Row 50")
    press("earlier")
    waitForOffset("rows", 1993)
    precondition(window.makeFirstResponder(host))
    func repeatKey(_ key: String, _ count: Int) {
      for _ in 0..<count {
        window.sendEvent(
          NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
            context: nil, characters: key, charactersIgnoringModifiers: key,
            isARepeat: true, keyCode: key == "j" ? 38 : 40)!)
      }
    }
    repeatKey("j", 10)
    expect("selection", "60")
    waitForOffset("rows", 2240)
    repeatKey("k", 7)
    expect("selection", "53")
    waitForOffset("rows", 2120)
    print("Checked scroll callbacks, pagination, key repeat, list alignment and element reveal")
  }
}
