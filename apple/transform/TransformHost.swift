import ObjectiveC
import UIKit

private final class TransformHostAssocKey {
  static let token = TransformHostAssocKey()
}

/// Opt-in UIKit compositor presenter (`P9` opt-in link unit, `P12` session-scoped via
/// associated object on `SessionView`).
///
/// Applies `Table::Transform` (`tx`, `ty`, `tx_pct`, `ty_pct`, `tz`) directly to `CALayer.transform`
/// inside a single batched `CATransaction.setDisableActions(true)` without touching `view.frame` or
/// triggering layout, and apps without these styles link zero symbols (`0 B` on `apps/hello`).
@MainActor
final class TransformHost {
  private var active: Set<UInt32> = []
  private var policies: [UInt32: PresentationPolicy] = [:]
  private func clear(_ id: UInt32) { policies.removeValue(forKey: id)?.clear() }
  func finish(in session: SessionView) {
    for policy in policies.values { policy.finish(in: session) }
  }

  private static func assocKey() -> UnsafeRawPointer {
    UnsafeRawPointer(Unmanaged.passUnretained(TransformHostAssocKey.token).toOpaque())
  }

  static func attached(to view: SessionView) -> TransformHost? {
    objc_getAssociatedObject(view, assocKey()) as? TransformHost
  }

  static func ensure(on view: SessionView) -> TransformHost {
    if let existing = attached(to: view) { return existing }
    let host = TransformHost()
    objc_setAssociatedObject(view, assocKey(), host, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return host
  }

  static func detach(from view: SessionView) {
    guard let host = attached(to: view) else { return }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for id in host.active {
      host.applyMatrix(CATransform3DIdentity, to: id, on: view)
    }
    CATransaction.commit()
    host.active.removeAll()
    for policy in host.policies.values { policy.clear() }
    objc_setAssociatedObject(view, assocKey(), nil, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
  }

  private func applyMatrix(_ matrix: CATransform3D, to id: UInt32, on session: SessionView) {
    if let view = session.views[id] {
      view.layer.transform = matrix
    }
    #if APPEARANCE
      if !session.layers.isEmpty, let paintLayer = session.layers[id] {
        paintLayer.transform = matrix
      }
    #endif
    syncBoxShadowTransformHook(session, id, matrix)
  }

  /// Fast-path for pure 2D pixel translations with no shadow/paint layers: avoids per-node
  /// `Set<UInt32>` hashing, redundant `views[id]` lookups, and extra layer checks.
  private func applyPixelOnlyDelta(
    _ upserts: UnsafeBufferPointer<ExactSceneTransform>,
    on session: SessionView
  ) {
    let views = session.views
    #if APPEARANCE
      let hasPaintLayers = !session.layers.isEmpty
    #else
      let hasPaintLayers = false
    #endif
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    if !hasPaintLayers {
      for row in upserts {
        guard let view = views[row.node] else { continue }
        let dx = CGFloat(row.tx)
        let dy = CGFloat(row.ty)
        let dz = CGFloat(row.tz)
        if dx == 0 && dy == 0 && dz == 0 {
          view.layer.transform = CATransform3DIdentity
          active.remove(row.node)
        } else {
          view.layer.transform = CATransform3DMakeTranslation(dx, dy, dz)
          if !active.contains(row.node) { active.insert(row.node) }
        }
        syncBoxShadowTransformHook(session, row.node, view.layer.transform)
      }
    } else {
      for row in upserts {
        applyRow(row, on: session)
      }
    }
    CATransaction.commit()
  }

  private func applyRow(_ row: ExactSceneTransform, on session: SessionView) {
    let id = row.node
    let dx: CGFloat
    let dy: CGFloat
    if row.tx_pct == 0 && row.ty_pct == 0 {
      dx = CGFloat(row.tx)
      dy = CGFloat(row.ty)
    } else {
      let bounds: CGSize
      if let view = session.views[id] {
        bounds = view.bounds.size
      } else if let n = session.snapshot?.node(id) {
        bounds = CGSize(width: CGFloat(n.width), height: CGFloat(n.height))
      } else {
        bounds = .zero
      }
      dx = CGFloat(row.tx) + CGFloat(row.tx_pct) * 0.01 * bounds.width
      dy = CGFloat(row.ty) + CGFloat(row.ty_pct) * 0.01 * bounds.height
    }
    let dz = CGFloat(row.tz)
    if row.continuous != 0 || row.touch_action != 0 || row.transitions != 0 {
      let policy = policies[id] ?? PresentationPolicy(row)
      policies[id] = policy
      policy.sync(row, in: session)
    } else {
      clear(id)
    }
    let scale = CGFloat(row.scale)
    let matrix = CATransform3DScale(CATransform3DMakeTranslation(dx, dy, dz), scale, scale, 1)
    if CATransform3DIsIdentity(matrix) {
      active.remove(id)
    } else {
      active.insert(id)
    }
    applyMatrix(matrix, to: id, on: session)
  }

  func sync(_ id: UInt32, on session: SessionView) {
    guard let snapshot = session.snapshot,
      let row: ExactSceneTransform = snapshot.row(id, .transform)
    else {
      clear(id)
      if active.remove(id) != nil {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        applyMatrix(CATransform3DIdentity, to: id, on: session)
        CATransaction.commit()
      }
      return
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    applyRow(row, on: session)
    CATransaction.commit()
  }

  func applyDelta(_ revision: SceneRevision, on session: SessionView) {
    let upserts = revision.transforms
    var removedIds: [UInt32] = []
    for r in revision.removals where r.table == SceneTable.transform.rawValue {
      removedIds.append(UInt32(truncatingIfNeeded: r.key))
    }
    guard !upserts.isEmpty || !removedIds.isEmpty else { return }
    if removedIds.isEmpty {
      var allPixel = true
      for row in upserts {
        if row.tx_pct != 0 || row.ty_pct != 0 || row.scale != 1 || row.continuous != 0
          || row.touch_action != 0 || row.transitions != 0 || policies[row.node] != nil
        {
          allPixel = false
          break
        }
      }
      if allPixel {
        applyPixelOnlyDelta(upserts, on: session)
        return
      }
    }
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for id in removedIds {
      clear(id)
      active.remove(id)
      applyMatrix(CATransform3DIdentity, to: id, on: session)
    }
    for row in upserts {
      applyRow(row, on: session)
    }
    CATransaction.commit()
  }

  func retire(_ id: UInt32, on session: SessionView) {
    clear(id)
    if active.remove(id) != nil {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      applyMatrix(CATransform3DIdentity, to: id, on: session)
      CATransaction.commit()
    }
  }

  func resetRecycled(_ id: UInt32, _ view: UIView) {
    clear(id)
    active.remove(id)
    if !CATransform3DIsIdentity(view.layer.transform) {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      view.layer.transform = CATransform3DIdentity
      CATransaction.commit()
    }
  }
}

extension SessionView {
  func tryApplyTransformOnly(_ revision: SceneRevision, tables: UInt64, whole: Bool) -> Bool {
    guard !whole,
      tables == (UInt64(1) << UInt64(SceneTable.transform.rawValue))
    else {
      return false
    }
    for row in revision.transforms {
      if views[row.node] == nil { return false }
    }
    for r in revision.removals where r.table == SceneTable.transform.rawValue {
      let id = UInt32(truncatingIfNeeded: r.key)
      if views[id] == nil { return false }
      if let n = snapshot?.node(id), snapshot?.tier(n) != .view { return false }
    }
    TransformHost.ensure(on: self).applyDelta(revision, on: self)
    TransformHost.attached(to: self)?.finish(in: self)
    return true
  }

  func applyTransformDelta(_ revision: SceneRevision) {
    if !revision.transforms.isEmpty
      || revision.removals.contains(where: { $0.table == SceneTable.transform.rawValue })
    {
      TransformHost.ensure(on: self).applyDelta(revision, on: self)
    }
    TransformHost.attached(to: self)?.finish(in: self)
  }

  func syncTransform(_ id: UInt32) {
    if let snapshot, snapshot.row(id, .transform) as ExactSceneTransform? != nil {
      TransformHost.ensure(on: self).sync(id, on: self)
    } else {
      TransformHost.attached(to: self)?.retire(id, on: self)
    }
  }

  func retireTransform(_ id: UInt32) {
    TransformHost.attached(to: self)?.retire(id, on: self)
  }

  func resetRecycledTransformView(_ id: UInt32, _ view: UIView) {
    TransformHost.attached(to: self)?.resetRecycled(id, view)
  }

  func detachTransformHost() {
    TransformHost.detach(from: self)
  }
}

// A pan must fail before the nearest scroller starts on a permitted axis.
// Taps, custom gestures and controls are independent of scroll arbitration.
@MainActor
final class ScrollPolicyPan: UIPanGestureRecognizer, UIGestureRecognizerDelegate {
  var policy: UInt32 = 0

  override func canPrevent(_ other: UIGestureRecognizer) -> Bool {
    guard let scroll = other.view as? UIScrollView else { return false }
    return scroll.panGestureRecognizer === other || scroll.pinchGestureRecognizer === other
  }

  func gestureRecognizer(
    _ gestureRecognizer: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
  ) -> Bool { canPrevent(other) }

  func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
    let v = velocity(in: nil)
    if policy == 2 { return abs(v.y) > abs(v.x) }
    if policy == 3 { return abs(v.x) > abs(v.y) }
    return policy == 1
  }

  func gestureRecognizer(
    _ gestureRecognizer: UIGestureRecognizer,
    shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
  ) -> Bool { !canPrevent(other) }
}

@MainActor
private final class PresentationPolicy {
  weak var view: UIView?
  var pan: ScrollPolicyPan?
  var row: ExactSceneTransform
  private var previous: [ObjectIdentifier: [String: CGFloat]] = [:]
  private var layers: [CALayer] = []
  private let keys = [
    "transform.scale.x", "transform.scale.y", "opacity", "transform.translation.x",
    "transform.translation.y", "bounds.size.height", "position.y",
  ]
  init(_ row: ExactSceneTransform) { self.row = row }

  func clear() {
    if let pan { view?.removeGestureRecognizer(pan) }
    pan = nil
    for layer in layers {
      if row.continuous != 0 { layer.cornerCurve = .circular }
      for key in keys { layer.removeAnimation(forKey: "exact." + key) }
    }
    layers.removeAll()
    previous.removeAll()
  }

  func sync(_ next: ExactSceneTransform, in host: SessionView) {
    let target = host.views[next.node]
    if target !== view || row.touch_action != next.touch_action || row.continuous != next.continuous
      || row.transitions != next.transitions
    {
      clear()
    }
    row = next
    view = target
    if let target, row.touch_action != 0, pan == nil {
      let gate = ScrollPolicyPan(target: nil, action: nil)
      gate.delegate = gate
      gate.cancelsTouchesInView = false
      gate.policy = row.touch_action
      target.addGestureRecognizer(gate)
      pan = gate
    }
  }

  // Commit model values first. Only changes to an existing model value animate.
  // A replacement takes its starting point from the displayed presentation.
  func finish(in host: SessionView) {
    var next: [CALayer] = []
    if let view { next.append(view.layer) }
    #if APPEARANCE
      if let paint = host.layers[row.node] { next.append(paint) }
    #endif
    if layers != next {
      previous.removeAll()
      layers = next
    }
    for layer in layers {
      if row.continuous != 0 { layer.cornerCurve = .continuous }
      guard row.transitions != 0 else { continue }
      let id = ObjectIdentifier(layer)
      var values = previous[id] ?? [:]
      func update(_ key: String, _ value: CGFloat) {
        let old = values.updateValue(value, forKey: key)
        let name = "exact." + key
        if UIAccessibility.isReduceMotionEnabled || row.duration <= 0 {
          layer.removeAnimation(forKey: name)
          return
        }
        guard let old, old != value else { return }
        let animation = CABasicAnimation(keyPath: key)
        animation.fromValue = layer.presentation()?.value(forKeyPath: key) ?? old
        animation.toValue = value
        animation.duration = Double(row.duration)
        switch row.curve {
        case 1: animation.timingFunction = CAMediaTimingFunction(controlPoints: 0.25, 0.1, 0.25, 1)
        case 2: animation.timingFunction = CAMediaTimingFunction(name: .easeIn)
        case 3: animation.timingFunction = CAMediaTimingFunction(name: .easeOut)
        case 4: animation.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        default: animation.timingFunction = CAMediaTimingFunction(name: .linear)
        }
        layer.add(animation, forKey: name)
      }
      if row.transitions & 1 != 0 {
        update(keys[0], layer.transform.m11)
        update(keys[1], layer.transform.m22)
      }
      if row.transitions & 2 != 0 { update(keys[2], CGFloat(layer.opacity)) }
      if row.transitions & 4 != 0 {
        update(keys[3], layer.transform.m41)
        update(keys[4], layer.transform.m42)
      }
      if row.transitions & 8 != 0 {
        update(keys[5], layer.bounds.height)
        update(keys[6], layer.position.y)
      }
      previous[id] = values
    }
  }
}
