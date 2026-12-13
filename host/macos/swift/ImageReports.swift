func macWindowImages(_ host: SessionView) -> MacWindowImages {
  if let existing = host.imageLoaderStorage as? MacWindowImages { return existing }
  let images = MacWindowImages()
  #if DEVELOPMENT
    let args = ProcessInfo.processInfo.arguments
    if let idx = args.firstIndex(of: "--transport-origin"), idx + 1 < args.count {
      images.loader.originOverride = args[idx + 1]
    }
  #endif
  host.imageLoaderStorage = images
  return images
}

final class MacWindowImages {
  let loader = MacImageLoader()
  private var pendingSizes: [UInt32: (ExactSceneNaturalImageSize, String)] = [:]

  var hasPendingLoads: Bool {
    loader.hasPendingLoads || !pendingSizes.isEmpty
  }

  // Cached images can finish inside apply(). Wait until the scene is mounted
  // and send all the rows from that turn in one batch.
  func report(_ record: ExactSceneNaturalImageSize, source: String, to host: SessionView) {
    let schedule = pendingSizes.isEmpty
    pendingSizes[record.node] = (record, source)
    if schedule {
      DispatchQueue.main.async { [weak self, weak host] in self?.flushSizes(host) }
    }
  }

  private func flushSizes(_ host: SessionView?) {
    guard let host, !host.retired, let session = host.session, let snapshot = host.snapshot else {
      pendingSizes.removeAll()
      return
    }
    var records: [ExactSceneNaturalImageSize] = []
    var arena: [UInt8] = []
    for (record, source) in pendingSizes.values {
      guard record.session == snapshot.header.session,
        snapshot.node(record.node)?.generation == record.generation
      else { continue }
      var row = record
      row.source_offset = UInt32(arena.count)
      row.source_count = UInt32(source.utf8.count)
      arena.append(contentsOf: source.utf8)
      records.append(row)
    }
    if records.isEmpty {
      pendingSizes.removeAll()
      return
    }
    let result = records.withUnsafeBufferPointer { rows in
      arena.withUnsafeBufferPointer { postMacImageSizes(session, rows, $0) }
    }
    if result < 0 {
      DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(1)) { [weak self, weak host] in
        self?.flushSizes(host)
      }
      return
    }
    pendingSizes.removeAll(keepingCapacity: true)
    if result == 0 {
      host.presentRefusal(host.sessionError())
    } else if !macCoreOffMain {
      host.take()
    }
  }
}
