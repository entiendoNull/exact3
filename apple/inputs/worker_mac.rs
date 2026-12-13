//! AppKit projections and queued input for the Apple engine owner (LLP 1252 §8).
use super::*;
use exact_apple_session::identifiers;

#[cfg(exact_host_appkit)]
pub(super) fn apply_window(
    core: &mut WorkerCore,
    event: exact_engine_worker::WindowEvent,
) -> Verdict {
    use exact_engine_worker::WindowEvent;
    match event {
        WindowEvent::Focus(focused) if exact_apple_session::PAGE_LINKED => {
            match core.loaded.engine.set_window_focus(focused) {
                Verdict::Accepted => core.run(),
                other => other,
            }
        }
        #[cfg(exact_native)]
        WindowEvent::PresentedDialogs(open) => {
            core.loaded.engine.set_presented_dialogs(&open);
            Verdict::Accepted
        }
        _ => Verdict::AppRefused,
    }
}

/// # Safety
/// The caller owns this live worker session on the main thread.
#[cfg(exact_host_appkit)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_window_focus(raw: *mut c_void, focused: bool) -> i32 {
    let session = &mut *raw.cast::<WorkerSession>();
    let Some(worker) = &session.worker else {
        return 0;
    };
    match worker.set_window_focus(focused) {
        Ok(_) => 1,
        Err(Verdict::QueueFull) => -1,
        Err(error) => {
            session.error = format!("window focus refused ({error:?})");
            0
        }
    }
}

#[cfg(exact_native)]
pub(super) enum WindowUpdate {
    Dialog(DialogCommand),
    Host((u32, u32)),
    Decision(exact_scene::NativeDecision),
}

#[cfg(all(exact_native, exact_host_appkit))]
impl WorkerCore {
    pub(super) fn acknowledge_window(&mut self, ack: Acknowledgement) -> Verdict {
        let commands = match self.loaded.engine.acknowledge_dialogs(ack) {
            Ok(commands) => commands,
            Err(verdict) => return verdict,
        };
        let host = self.loaded.engine.take_acknowledged_host_commands(ack);
        if !commands.is_empty() || !host.is_empty() {
            let dialogs = commands.into_iter().map(WindowUpdate::Dialog);
            let effects = host.into_iter().map(exact_apple_session::host_command_wire);
            self.publish_updates(dialogs.chain(effects.map(WindowUpdate::Host)));
        }
        Verdict::Accepted
    }

    pub(super) fn publish_command_turn(&mut self) {
        let host = self.loaded.engine.take_host_commands();
        if !host.is_empty() {
            let effects = host.into_iter().map(exact_apple_session::host_command_wire);
            self.publish_updates(effects.map(WindowUpdate::Host));
        }
    }

    pub(super) fn publish_close_decision(&mut self) {
        let decision = self.loaded.engine.native_decision();
        if decision.request > self.last_close_request {
            self.last_close_request = decision.request;
            self.publish_updates([WindowUpdate::Decision(decision)]);
        }
    }

    // Neither a successful acknowledgement nor a cancel decision needs a new frame.
    fn publish_updates(&self, updates: impl IntoIterator<Item = WindowUpdate>) {
        let wake = {
            let mut meta = self.meta.0.lock().unwrap();
            let empty = meta.appkit.updates.is_empty();
            meta.appkit.updates.extend(updates);
            if !empty {
                return;
            }
            meta.wake.clone()
        };
        if let Some(wake) = wake {
            wake.call();
        }
    }
}

/// # Safety
/// Main owns the worker session. The receiver only copies updates during the call.
/// Kind zero carries a dialog command (request zero) or a close decision.
/// Other kinds use the same kind and argument as the direct presenter.
#[cfg(exact_native)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_take_window_updates(
    raw: *mut c_void,
    ctx: *mut c_void,
    receive: extern "C" fn(*mut c_void, u32, u32, bool, u64, u32),
) {
    let session = &*raw.cast::<WorkerSession>();
    let updates = std::mem::take(&mut session.meta.0.lock().unwrap().appkit.updates);
    for update in updates {
        match update {
            WindowUpdate::Host((kind, arg)) => receive(ctx, kind, arg, false, 0, 0),
            WindowUpdate::Dialog(c) => {
                receive(ctx, 0, c.target, c.action == DialogAction::ShowModal, 0, 0)
            }
            WindowUpdate::Decision(d) => {
                receive(ctx, 0, d.node, d.allowed != 0, d.request, d.generation)
            }
        }
    }
}

/// # Safety
/// The session is live. A nonempty stack supplies count readable node IDs.
#[cfg(exact_native)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_set_presented_dialogs(
    raw: *mut c_void,
    nodes: *const u32,
    count: usize,
) -> i32 {
    let session = &mut *raw.cast::<WorkerSession>();
    let Some(worker) = &session.worker else {
        return 0;
    };
    let open = if count == 0 {
        Vec::new()
    } else {
        slice::from_raw_parts(nodes, count).to_vec()
    };
    match worker.set_presented_dialogs(open) {
        Ok(_) => 1,
        Err(Verdict::QueueFull) => -1,
        Err(error) => {
            session.error = format!("dialog stack refused ({error:?})");
            0
        }
    }
}

#[derive(Default)]
pub(super) struct Projection {
    pub(super) pending: Option<Arc<Frame>>,
    pub(super) visible: Option<Arc<Frame>>,
    #[cfg(exact_native)]
    bound: Option<fn(exact_scene::NativeEvent, usize) -> Result<(), &'static str>>,
    #[cfg(exact_native)]
    pub(super) updates: Vec<WindowUpdate>,
    #[cfg(exact_mac_calls)]
    calls: Vec<Call<<CoreEngine as Engine>::Capability>>,
}

#[derive(Default)]
pub(super) struct Frame {
    pub(super) quiet: BTreeMap<u32, (f64, f64)>,
    pub(super) shown: Option<ShownIdentity>,
    stamp: Option<(u64, u64)>,
    rows: Vec<(u32, u32, Box<str>)>,
}

impl Projection {
    pub(super) fn take(&mut self) {
        self.visible = self.pending.take();
    }
}

impl WorkerCore {
    // The one-in-flight rule keeps this table pinned until the presenter
    // finishes applying and acknowledges or refuses the revision.
    pub(super) fn prepare_frame(&mut self) {
        let mut names = Frame {
            shown: Some(self.loaded.engine.shown_identity()),
            quiet: self.quiet_intervals(),
            ..Frame::default()
        };
        names.stamp = self.loaded.engine.test_identifiers(None, |slot, id, text| {
            names.rows.push((slot, id, text.into()))
        });
        self.meta.0.lock().unwrap().appkit.pending = Some(Arc::new(names));
    }

    #[cfg(exact_mac_calls)]
    pub(super) fn publish_calls(&mut self) {
        let calls = self.loaded.engine.take_calls();
        if calls.is_empty() {
            return;
        }
        // A request may have no accompanying visual revision.
        let wake = {
            let mut meta = self.meta.0.lock().unwrap();
            meta.appkit.calls.extend(calls);
            meta.wake.clone()
        };
        if let Some(wake) = wake {
            wake.call();
        }
    }
}

/// # Safety
/// Main owns the worker handle and cursor. The callback borrows its bytes during the call.
#[no_mangle]
pub unsafe extern "C" fn exact_worker_identifiers(
    raw: *mut c_void,
    cursor: *mut identifiers::Cursor,
    ctx: *mut c_void,
    receive: identifiers::Receive,
) -> *mut identifiers::Cursor {
    let s = &*raw.cast::<WorkerSession>();
    let Some(names) = s.meta.0.lock().unwrap().appkit.visible.clone() else {
        return cursor;
    };
    identifiers::read_test_identifiers(
        |since, visit| {
            if since == names.stamp {
                return None;
            }
            for (slot, id, name) in &names.rows {
                visit(*slot, *id, name)
            }
            names.stamp
        },
        cursor,
        ctx,
        receive,
    )
}

/// # Safety
/// The session and application worker are live and belong to this window.
#[cfg(exact_mac_calls)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_mac_calls_pump(
    raw: *mut c_void,
    session: *mut c_void,
) -> bool {
    let s = &mut *session.cast::<WorkerSession>();
    let Some(worker) = &s.worker else {
        return false;
    };
    let result = exact_apple_session::mac_calls::exchange_worker_calls(raw, |answers| {
        for (cap, reply) in answers {
            let info = CoreEngine::info(&cap);
            let token = WorkerCapability {
                ticket: info.ticket,
                info,
                app_call: Some(cap),
            };
            worker
                .deliver(token, reply)
                .map_err(|e| format!("app reply refused: {e:?}"))?;
        }
        Ok(std::mem::take(&mut s.meta.0.lock().unwrap().appkit.calls))
    });
    if let Err(error) = result {
        s.error = error;
        return false;
    }
    true
}

#[cfg(exact_native)]
pub(super) fn install_inputs(
    mut engine: CoreEngine,
    meta: &Arc<(Mutex<PublishedMeta>, Condvar)>,
) -> Result<CoreEngine, String> {
    engine.select_dialog_commands()?;
    engine.install_key_receiver();
    engine.install_hover_receiver();
    engine.install_field_policy();
    engine.install_field_submit();
    meta.0.lock().unwrap().appkit.bound = engine.key_payload_bound();
    Ok(engine)
}

/// # Safety
/// The session and shown target are live. The value is readable and queued is writable.
#[cfg(exact_native)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_native(
    raw: *mut c_void,
    target: *const Target,
    identity: *const ShownIdentity,
    kind: u32,
    request: u64,
    value: *const u8,
    len: usize,
    queued: *mut bool,
) -> bool {
    let s = &mut *raw.cast::<WorkerSession>();
    *queued = false;
    let bound = s.meta.0.lock().unwrap().appkit.bound;
    match exact_apple_session::captured_session::native_input(
        *target, kind, request, value, len, bound,
    ) {
        Ok(input) => s.queue_input(*target, *identity, input, queued),
        Err(error) => {
            s.error = error;
            false
        }
    }
}

/// # Safety
/// The caller holds the live session and shown target. queued is writable.
#[cfg(exact_native)]
#[no_mangle]
pub unsafe extern "C" fn exact_worker_submit(
    raw: *mut c_void,
    target: *const Target,
    identity: *const ShownIdentity,
    queued: *mut bool,
) -> bool {
    let s = &mut *raw.cast::<WorkerSession>();
    s.queue_input(
        *target,
        *identity,
        Event::Submit { target: *target },
        queued,
    )
}
