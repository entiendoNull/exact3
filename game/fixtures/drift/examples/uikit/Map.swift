import UIKit

private struct Dot {
  let x: CGFloat
  let y: CGFloat
  let cell: Int
}

private final class Picture {
  var dots: [Dot] = []

  init() {
    drift_preview(Unmanaged.passUnretained(self).toOpaque()) { context, x, y, cell in
      let picture = Unmanaged<Picture>.fromOpaque(context!).takeUnretainedValue()
      picture.dots.append(Dot(x: CGFloat(x), y: CGFloat(y), cell: Int(cell)))
    }
  }
}

final class MapView: UIView {
  private let picture = Picture()
  private let palette: [UIColor]

  init(palette: [UIColor]) {
    self.palette = palette
    super.init(frame: .zero)
    backgroundColor = .black
    contentMode = .redraw
    isAccessibilityElement = true
    accessibilityLabel = "Drift map"
    accessibilityTraits = .image
  }

  required init?(coder: NSCoder) { nil }

  override func draw(_ rect: CGRect) {
    guard let context = UIGraphicsGetCurrentContext() else { return }
    let scale = contentScaleFactor
    let grid = floor(min(bounds.width / 32, bounds.height / 8) * scale) / scale
    guard grid > 0 else { return }
    let origin = CGPoint(x: bounds.midX - grid * 16, y: bounds.midY - grid * 4)
    context.setShouldAntialias(false)
    for dot in picture.dots where palette.indices.contains(dot.cell) {
      context.setFillColor(palette[dot.cell].cgColor)
      context.fill(
        CGRect(
          x: origin.x + (dot.x + 16) * grid - grid * 0.4,
          y: origin.y + (dot.y + 16) * grid - grid * 0.4,
          width: grid * 0.8, height: grid * 0.8))
    }
  }
}

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication, configurationForConnecting session: UISceneSession,
    options: UIScene.ConnectionOptions
  ) -> UISceneConfiguration {
    let config = UISceneConfiguration(name: "Drift", sessionRole: session.role)
    config.delegateClass = SceneDelegate.self
    return config
  }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene, willConnectTo session: UISceneSession,
    options: UIScene.ConnectionOptions
  ) {
    guard let scene = scene as? UIWindowScene else { return }
    let root = UIViewController()
    root.view.backgroundColor = .black
    do {
      guard let url = Bundle.main.url(forResource: "Palette", withExtension: "json") else {
        throw CocoaError(.fileNoSuchFile)
      }
      let colors = try JSONDecoder().decode([[UInt8]].self, from: Data(contentsOf: url))
      guard colors.count == 3, colors.allSatisfy({ $0.count == 3 }) else {
        throw CocoaError(.fileReadCorruptFile)
      }
      let map = MapView(
        palette: colors.map {
          UIColor(
            red: CGFloat($0[0]) / 255, green: CGFloat($0[1]) / 255,
            blue: CGFloat($0[2]) / 255, alpha: 1)
        })
      map.translatesAutoresizingMaskIntoConstraints = false
      root.view.addSubview(map)
      let safe = root.view.safeAreaLayoutGuide
      NSLayoutConstraint.activate([
        map.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
        map.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
        map.topAnchor.constraint(equalTo: safe.topAnchor),
        map.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
      ])
    } catch {
      let message = UILabel()
      message.text = "Cannot open the Drift palette: \(error.localizedDescription)"
      message.textColor = .white
      message.numberOfLines = 0
      root.view = message
    }
    let window = UIWindow(windowScene: scene)
    window.rootViewController = root
    self.window = window
    window.makeKeyAndVisible()
  }
}
