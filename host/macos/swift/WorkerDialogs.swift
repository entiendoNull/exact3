func acknowledgeAppRevision(
  _ host: SessionView, _ session: UnsafeMutableRawPointer, _ ack: inout ExactSceneAcknowledgement
) -> Bool {
  exact_session_acknowledge(session, &ack)
}

func publishAppDialogStack(_ session: UnsafeMutableRawPointer, _ open: [UInt32]) -> Bool {
  open.withUnsafeBufferPointer {
    exact_worker_set_presented_dialogs(session, $0.baseAddress, $0.count) >= 0
  }
}

func queryAppNativeDecisionAllowed(
  _ session: UnsafeMutableRawPointer, _ reqId: UInt64, _ nodeId: UInt32
) -> Bool? { nil }

// Copy the batch before AppKit can deliver another event into this session.
func drainWorkerDialogs(_ host: SessionView) {
  guard let session = host.session, let dialogs = host.dialogHostStorage as? MacDialogHost else {
    return
  }
  typealias Update = (node: UInt32, value: Bool, request: UInt64, generation: UInt32)
  var updates: [Update] = []
  withUnsafeMutablePointer(to: &updates) { buffer in
    exact_worker_take_dialogs(session, buffer) { context, node, value, request, generation in
      context!.assumingMemoryBound(to: [Update].self).pointee.append(
        (node, value, request, generation))
    }
  }
  for update in updates {
    if update.request == 0 {
      dialogs.applyDialogCommands([(update.node, update.value)])
    } else {
      dialogs.resolveClose(
        update.node, request: update.request, generation: update.generation, allowed: update.value)
    }
  }
}
