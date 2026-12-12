import UIKit
import XCTest

final class PreviewTests: XCTestCase {
  @MainActor func testMapShowsFirstPublishedSprites() throws {
    let app = XCUIApplication()
    app.launch()
    let map = app.images["Drift map"]
    XCTAssertTrue(map.waitForExistence(timeout: 10))
    let image = try XCTUnwrap(map.screenshot().image.cgImage)
    let width = image.width
    let height = image.height
    let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB))
    let bitmap = try XCTUnwrap(
      CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: space,
        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue))
    bitmap.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    let bytes = try XCTUnwrap(bitmap.data).assumingMemoryBound(to: UInt8.self)
    let cell = min(width / 32, height / 8)
    XCTAssertGreaterThan(cell, 2)
    // The first row starts with a drifter, a still body and a mover.
    for (column, rgb) in [[230, 200, 40], [60, 90, 200], [60, 200, 90]].enumerated() {
      let x = (width - cell * 32) / 2 + column * cell + cell / 2
      let y = (height - cell * 8) / 2 + cell / 2
      let offset = (y * width + x) * 4
      for channel in 0..<3 {
        XCTAssertEqual(
          Int(bytes[offset + channel]), rgb[channel], accuracy: 3,
          "sprite \(column), channel \(channel)")
      }
    }
  }
}
