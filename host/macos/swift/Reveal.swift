// Walk scene parents so a layout-only row can be revealed without giving it a view.
@MainActor func revealMacTarget(_ host: SessionView, _ id: UInt32, _ kind: UInt32) {
  guard let snapshot = host.snapshot, let node = snapshot.node(id), !snapshot.inert(id) else {
    return
  }
  let intraRow = kind >= Float.leastNormalMagnitude.bitPattern
  let smooth = !intraRow && kind >= 32 && !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
  var rect = node.frame
  var parent = snapshot.parent(id)
  while parent >= 0 {
    let key = UInt32(parent)
    guard let ancestor = snapshot.node(key) else { return }
    if let scroll = host.views[key] as? SceneScrollView {
      guard !scroll.isHiddenOrHasHiddenAncestor, scroll.window === macInputWindow(host) else {
        return
      }
      let clip = scroll.contentView
      let range = clip.scrollRange
      let current = clip.scrollPosition
      let port = clip.bounds.size
      var next = current
      if intraRow {
        let offset = CGFloat(Float(bitPattern: kind ^ Float.infinity.bitPattern))
        guard offset.isFinite else { return }
        if scroll.mainAxis().across {
          next.x = rect.minX + offset
        } else {
          next.y = rect.minY + offset
        }
      } else {
        next.x = macRevealOrigin(current.x, port.width, rect.minX, rect.maxX, (kind >> 2) & 3)
        next.y = macRevealOrigin(current.y, port.height, rect.minY, rect.maxY, kind & 3)
      }
      next.x = min(range.width, max(0, next.x))
      next.y = min(range.height, max(0, next.y))
      if next != current {
        // A distant virtual window has no intermediate rows to animate through.
        if smooth && abs(current.y - next.y) < port.height && abs(current.x - next.x) < port.width {
          let origin = CGPoint(x: range.minX + next.x, y: range.minY + next.y)
          clip.animator().setBoundsOrigin(origin)
        } else {
          scroll.revealPosition(next)
        }
      }
      rect = rect.offsetBy(dx: -next.x, dy: -next.y)
      if intraRow { return }
    }
    rect = rect.offsetBy(dx: CGFloat(ancestor.x), dy: CGFloat(ancestor.y))
    parent = snapshot.parent(key)
  }
}

private func macRevealOrigin(
  _ current: CGFloat, _ size: CGFloat, _ lo: CGFloat, _ hi: CGFloat, _ alignment: UInt32
) -> CGFloat {
  switch alignment {
  case 0: return lo
  case 1: return (lo + hi - size) / 2
  case 2: return hi - size
  default:
    // Nearest preserves both a fully visible target and one spanning the viewport.
    let leading = lo < current
    let trailing = hi > current + size
    if leading == trailing { return current }
    return leading == (hi - lo <= size) ? lo : hi - size
  }
}
