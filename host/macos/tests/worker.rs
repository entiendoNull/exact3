use exact_macos::{
    build::{compile_app_plan, emit_links, select_for_plan},
    MacosAppConfig,
};
use std::path::Path;

#[test]
fn pointer_drag_input_is_selected_for_appkit_only() {
    let config = MacosAppConfig::defaults_for("Divider");
    for (binding, expected) in [
        ("", false),
        (r#"cursor="col-resize""#, true),
        ("pointerdown=track", true),
        ("pointermove=track", true),
        ("pointerup=track", true),
    ] {
        let plan = contract::compile(&format!(
            "component App:\n  state x = 0\n  action track(e: PointerEvent):\n    x = e.clientX\n  view:\n    column width=7 height=100 {binding}\n"
        )).unwrap();
        let selected = select_for_plan(&plan, &config, true);
        assert_eq!(selected.pointer, expected, "{binding}");
        let (_, swift) = emit_links(&selected);
        assert_eq!(swift.contains("SceneTable.pointertarget"), expected);
        if binding.starts_with("pointer") {
            assert!(selected.native_hints && selected.captured.is_some_and(|c| c.shown));
            exact_core_link::emit_appkit(&plan, false, false, true, selected.scene_admission)
                .unwrap_or_else(|error| panic!("{binding}: {error}"));
            assert!(exact_core_link::admit_ios(&plan, false).is_err());
        }
    }
}

#[test]
fn mac_capture_links_for_a_panel_without_field_keydown() {
    let config = MacosAppConfig::defaults_for("Palette");
    for (tag, editor) in [
        (r#"input aria-label="Search""#, true),
        (r#"textarea aria-label="Notes""#, true),
        (r#"text "Palette""#, false),
    ] {
        let plan = contract::compile(&format!(
            "component App:\n  state log = \"\"\n  action capture(k: string):\n    log = k\n  view:\n    column keycapture=capture:\n      {tag}\n"
        )).unwrap();
        let selected = select_for_plan(&plan, &config, true);
        assert!(
            selected.key_capture
                && selected.field_keys
                && selected.captured.is_some_and(|c| c.shown)
        );
        assert_eq!(selected.editor_keys, editor, "{tag}");
        let (_, swift) = emit_links(&selected);
        assert_eq!(swift.contains("SceneFlag.keyCapture"), editor);
    }
}

#[test]
fn editor_keys_link_only_for_fields_with_key_handlers() {
    let config = MacosAppConfig::defaults_for("Keys");
    for tag in ["input", "textarea"] {
        for (handler, expected) in [("", false), ("keydown=onKey", true)] {
            let plan = contract::compile(&format!(
                "component App:\n  state log = \"\"\n  action onKey(k: string):\n    log = k\n  view:\n    column keydown=onKey:\n      {tag} aria-label=\"Title\" {handler}\n"
            )).unwrap();
            let selected = select_for_plan(&plan, &config, true);
            let (_, swift) = emit_links(&selected);
            assert!(selected.field_keys);
            assert!(!selected.key_capture && !swift.contains("SceneFlag.keyCapture"));
            assert_eq!(selected.editor_keys, expected, "{tag} {handler}");
            assert_eq!(
                swift.contains("host.editorKeys.delivered = event"),
                expected
            );
        }
    }
}

#[test]
fn caret_paint_links_only_for_mac_fields_with_a_scope() {
    let config = MacosAppConfig::defaults_for("Caret");
    for (node, expected) in [
        (r#"input aria-label="Query""#, false),
        (r#"input aria-label="Query" color-scheme="dark""#, false),
        (
            r#"input aria-label="Query" caret-color="AccentColor""#,
            true,
        ),
        (
            r#"input type="password" aria-label="PIN" caret-color="transparent""#,
            true,
        ),
        (
            r##"column caret-color="#187c35":
      textarea aria-label="Draft""##,
            true,
        ),
    ] {
        let plan = contract::compile(&format!("component App:\n  view:\n    {node}\n")).unwrap();
        let selected = select_for_plan(&plan, &config, true);
        let (_, swift) = emit_links(&selected);
        assert_eq!(
            swift.contains("editor.insertionPointColor"),
            expected,
            "{node}"
        );
        let emitted = exact_core_link::emit_appkit(
            &plan,
            false,
            false,
            selected.native_hints,
            selected.scene_admission,
        )
        .unwrap_or_else(|error| panic!("{node}: {error}"));
        assert_eq!(
            emitted.contains("PaintOp::caret_color("),
            expected,
            "{node}"
        );
        if expected {
            assert!(selected.scene_admission);
            assert!(exact_core_link::admit_ios(&plan, false).is_err());
        }
    }
}

#[test]
fn idle_editor_preparation_requires_keyboard_focus_and_a_shared_editor() {
    let config = MacosAppConfig::defaults_for("Keys");
    for (tag, extra, command, shortcut, expect) in [
        ("input", "", "focus(\"query\")", true, true),
        ("input", "", "focus(\"query\")", false, false),
        ("textarea", "", "focus(\"query\")", true, false),
        (
            "input",
            "type=\"password\"",
            "focus(\"query\")",
            true,
            false,
        ),
        ("input", "", "blur()", true, false),
    ] {
        let attr = if shortcut {
            r#"aria-keyshortcuts="Meta+K""#
        } else {
            ""
        };
        let source = format!(
            r#"component App:
  state query = ""
  action show:
    {command}
  view:
    column:
      button press=show {attr}:
        text "Find"
      {tag} id="query" bind=query aria-label="Find" {extra}
"#
        );
        let plan = contract::compile(&source).unwrap();
        let selected = select_for_plan(&plan, &config, true);
        let (_, swift) = emit_links(&selected);
        assert_eq!(
            swift.contains("fieldEditor(true, for: nil)"),
            expect,
            "{source}"
        );
    }
}

#[test]
fn only_authored_mac_focus_rings_select_the_override() {
    let config = MacosAppConfig::defaults_for("Focus");
    for (node, expected) in [
        (r#"text "Hello""#, false),
        (r#"text "Hello" outline="none""#, false),
        (r#"input aria-label="Query""#, false),
        (r#"input aria-label="Query" outline="none""#, true),
        (
            r#"button outline-style="none":
      text "Search""#,
            true,
        ),
    ] {
        let plan = contract::compile(&format!("component App:\n  view:\n    {node}\n")).unwrap();
        let selected = select_for_plan(&plan, &config, true);
        assert_eq!(selected.focus_ring_override, expected, "{node}");
        let (_, swift) = emit_links(&selected);
        assert_eq!(
            swift.contains("SceneFlag.suppressFocusRing"),
            expected,
            "{node}"
        );
        exact_core_link::emit_appkit(&plan, false, false, selected.native_hints, false)
            .unwrap_or_else(|error| panic!("{node}: {error}"));
    }
}

#[test]
fn element_reveal_only_links_with_a_scroll_command() {
    for enabled in [false, true] {
        let action = if enabled {
            r#"scrollIntoView("end")"#
        } else {
            "n = n + 1"
        };
        let plan = contract::compile(&format!(
            r#"component App
  state n = 0
  action run
    {action}
  view
    scroll height=80
      column
        button "Run" press=run
        text "End" id="end"
"#
        ))
        .unwrap();
        let selected = select_for_plan(&plan, &MacosAppConfig::defaults_for("Reveal"), true);
        assert!(selected.scroll);
        assert_eq!(selected.host_commands, enabled);
        assert_eq!(selected.reveal, enabled);
        let (_, swift) = emit_links(&selected);
        assert_eq!(swift.contains("macRevealOrigin("), enabled);
    }
}

#[test]
fn window_commands_link_without_a_field_or_a_sibling() {
    for (action, window) in [
        ("focus()", true),
        ("hideWindow()", true),
        ("exitFullscreen()", true),
        ("setWindowOpacity(0.25)", true),
        (r#"focus("editor")"#, false),
        ("blur()", false),
        (r#"setScheme("dark")"#, false),
    ] {
        let plan = contract::compile(&format!(
            "component App:\n  action run:\n    {action}\n  view:\n    button press=run:\n      text \"Run\"\n"
        )).unwrap();
        let config = MacosAppConfig::defaults_for("Commands");
        let selected = select_for_plan(&plan, &config, true);
        assert!(selected.host_commands && !selected.no_std, "{action}");
        assert_eq!(selected.window_commands, window, "{action}");
        let (_, swift) = emit_links(&selected);
        assert_eq!(
            swift.contains("window.toggleFullScreen("),
            window,
            "{action}"
        );
        assert!(!swift.contains("applicationShouldHandleReopen"), "{action}");
        if window && action != "focus()" {
            assert!(
                exact_core_link::admit_ios(&plan, false).is_err(),
                "{action} leaked into UIKit"
            );
        }
        exact_core_link::emit_appkit(&plan, false, false, true, false)
            .unwrap_or_else(|error| panic!("{action}: {error}"));
    }
}

#[test]
fn worker_mail_links_have_one_owner_and_no_direct_session_borrows() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mail");
    let (plan, _) = compile_app_plan(&app).unwrap();
    let opt = MacosAppConfig::load(&app).unwrap();
    let direct = MacosAppConfig::parse_json(
        r#"{"host":{"macos":{"store":true,"workerEngine":false}}}"#,
        "Mail",
    )
    .unwrap();
    let selected = select_for_plan(&plan, &opt, true);
    assert!(selected.hrefs && selected.worker_engine);
    assert!(!selected.router && !selected.multi_window);
    assert!(selected.form_controls);
    assert!(selected.context_menus && selected.dialogs);
    let (_, swift) = emit_links(&selected);
    for kind in [
        "SceneSelectView",
        "SceneCheckboxView",
        "SceneSwitchView",
        "SceneRangeView",
    ] {
        assert!(swift.contains(kind));
    }
    for hook in [
        "exact_worker_create_styled_ctx_inputs",
        "exact_worker_mac_calls_pump",
        "exact_worker_identifiers",
        "exact_worker_native",
        "exact_worker_submit",
        "exact_worker_scrolled",
        "exact_worker_acknowledge",
        "exact_worker_image_sizes",
        "exact_worker_take_window_updates",
        "exact_worker_set_presented_dialogs",
        "resolveMenu(update.request)",
        "WorkerSessionHost.attach",
    ] {
        assert!(swift.contains(hook), "missing {hook}");
    }
    assert!(
        !swift.contains("exact_clock_shown_"),
        "mixed worker and direct session pointers"
    );
    assert!(!swift.contains("exact_session_native_decision"));
    assert!(!swift.contains("install_hover_receiver(session)"));
    for other in [
        select_for_plan(&plan, &opt, false),
        select_for_plan(&plan, &direct, true),
    ] {
        let (_, swift) = emit_links(&other);
        assert!(!swift.contains("exact_worker_"));
        assert!(swift.contains("image_sizes"));
        assert!(swift.contains("acknowledge_host_commands"));
        assert!(swift.contains("install_hover_receiver(session)"));
    }
    let mut script = opt.clone();
    script.store = false;
    let scripted = select_for_plan(&plan, &script, true);
    assert!(scripted.archive_plan.ibex_carrier && scripted.worker_engine);
    let (header, links) = emit_links(&scripted);
    assert!(links.contains("macDeliveryIbc"));
    assert!(links.contains("exact_worker_image_sizes"));
    assert!(!header.contains("exact_clock_shown_image_sizes"));
    assert!(links.contains("exact_worker_mac_calls_pump"));
    assert!(!header.contains("exact_mac_calls_pump("));
    let (_, args) = exact_macos::build::preview_recipe_args(&plan, &script, true).unwrap();
    assert!(args.iter().any(|arg| arg.contains("ibex-carrier")));
    assert!(args.iter().any(|arg| arg.contains("exact_mac_calls")));
    assert!(!args.iter().any(|arg| arg.contains("exact_mac_reader")));
    script.worker_engine = false;
    let fallback = select_for_plan(&plan, &script, true);
    assert!(fallback.archive_plan.ibex_carrier && !fallback.worker_engine);
    let (header, links) = emit_links(&fallback);
    assert!(header.contains("exact_mac_calls_pump(") && !links.contains("exact_worker_"));
    assert!(
        MacosAppConfig::parse_json(r#"{"host":{"macos":{"workerEngine":"yes"}}}"#, "Mail").is_err()
    );
    let hello = contract::compile("component App:\n  view:\n    text \"Hello\"\n").unwrap();
    assert!(!emit_links(&select_for_plan(&hello, &opt, true))
        .1
        .contains("exact_worker_"));
}

#[test]
fn only_virtualized_local_lists_select_the_worker_without_a_store() {
    let source = r#"component App
  state rows = range(80)
  view
    column width="100%" height="100%"
      list virtualized=true width="100%" height=200
        for i in rows key=`r${i}`
          row width="100%" height=40
            text `Row ${i}`
"#;
    let opt = MacosAppConfig::defaults_for("LocalList");
    let plan = contract::compile(source).unwrap();
    let selected = select_for_plan(&plan, &opt, true);
    assert!(selected.worker_engine);
    let (_, links) = emit_links(&selected);
    assert!(links.contains("exact_worker_scrolled"));
    assert!(!links.contains("exact_worker_mac_calls_pump"));
    assert!(!links.contains("exact_worker_take_window_updates"));
    for action in ["reachstart", "reachend", "scroll"] {
        let params = if action == "scroll" {
            "(x: number, y: number)"
        } else {
            ""
        };
        let list = source
            .replace(
                "  view",
                &format!(
                    "  state visits = 0\n  action moved{params}\n    visits = visits + 1\n  view"
                ),
            )
            .replace(
                "list virtualized",
                &format!("list {action}=moved virtualized"),
            );
        let plan = contract::compile(&list).unwrap();
        assert!(select_for_plan(&plan, &opt, true).worker_engine, "{action}");
    }
    let focus = source
        .replace(
            "  view",
            r#"  action edit
    focus("search")
  view"#,
        )
        .replace(
            "      list virtualized",
            r#"      input id="search" aria-label="Search"
      button press=edit
        text "Edit"
      list virtualized"#,
        );
    let plan = contract::compile(&focus).unwrap();
    let edit = select_for_plan(&plan, &opt, true);
    assert!(edit.worker_engine && edit.host_commands && !edit.dialogs);
    let (_, links) = emit_links(&edit);
    assert!(links.contains("exact_worker_take_window_updates"));
    assert!(!links.contains("exact_worker_set_presented_dialogs"));
    assert!(!links.contains("exact_clock_shown_"));
    assert!(!links.contains("exact_worker_image_sizes"));
    let (_, args) = exact_macos::build::preview_recipe_args(&plan, &opt, true).unwrap();
    assert!(!args
        .iter()
        .any(|a| a.contains("exact_mac_calls") || a.contains("ibex-carrier")));
    let illustrated = source.replace(
        "          row width=\"100%\" height=40",
        r#"          row width="100%" height=40
            image "symbol:sf/person.fill" width=24 height=24
            svg width=16 height=16 viewBox="0 0 24 24" fill="none" stroke="blue"
              path d="M12 5v14M5 12h14""#,
    );
    let plan = contract::compile(&illustrated).unwrap();
    let icons = select_for_plan(&plan, &opt, true);
    assert!(icons.worker_engine && icons.vectors && icons.archive_plan.images);
    let (header, swift) = emit_links(&icons);
    assert!(header.contains("exact_worker_image_sizes_try("));
    assert!(!swift.contains("exact_clock_shown_image_sizes"));
    assert!(swift.contains("SceneVectorView"));
    for control in [
        r#"input type="checkbox" aria-label="Pick""#,
        r#"input type="checkbox" switch aria-label="Notify""#,
        r#"input type="range" aria-label="Limit""#,
        "select aria-label=\"Target\"\n              option \"Next\" value=\"next\"",
    ] {
        let source = source.replace("text `Row ${i}`", control);
        let plan = contract::compile(&source).unwrap();
        let selected = select_for_plan(&plan, &opt, true);
        assert!(
            selected.form_controls && selected.worker_engine,
            "{control}"
        );
        let (_, links) = emit_links(&selected);
        assert!(links.contains("exact_worker_native"));
        assert!(!links.contains("exact_session_native_decision"));
    }
    let handler = source
        .replace(
            "  view",
            "  state picked = -1\n  action pick(i: number)\n    picked = i\n  view",
        )
        .replace("row width=", "row contextmenu=pick(i) width=");
    let plan = contract::compile(&handler).unwrap();
    let selected = select_for_plan(&plan, &opt, true);
    assert!(selected.worker_engine && selected.context_menus && !selected.dialogs);
    let (_, links) = emit_links(&selected);
    assert!(links.contains("exact_worker_native"));
    assert!(!links.contains("exact_worker_take_window_updates"));
    assert!(!links.contains("exact_session_native_decision"));
    assert!(!links.contains("NSWorkspace.shared.open("));
    assert!(!links.contains("MacCustomFontRegistry"));
    assert!(!links.contains("MacFontSeed"));
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path();
    std::fs::create_dir(app.join("assets")).unwrap();
    std::fs::write(
        app.join("assets/square.ttf"),
        include_bytes!("../../../layout/corpus/data/flow-square.ttf"),
    )
    .unwrap();
    for (declaration, family) in [
        ("", "ui-rounded"),
        ("", "Menlo"),
        ("", "Missing Face, Georgia, serif"),
        ("font \"Square\" = \"assets/square.ttf\"\n", "Square"),
    ] {
        let window = source.replace(
            "text `Row ${i}`",
            &format!("text `Row ${{i}}` font-family=\"{family}\""),
        );
        std::fs::write(app.join("app.contract"), format!("{declaration}{window}")).unwrap();
        let (plan, _) = compile_app_plan(app).unwrap();
        let selected = select_for_plan(&plan, &opt, true);
        assert!(selected.font_families && selected.worker_engine, "{family}");
        assert_eq!(selected.custom_fonts, family != "ui-rounded");
        let (_, links) = emit_links(&selected);
        assert!(links.contains("resolveWorkerCustomFontHook("));
        assert_eq!(
            links.contains("MacCustomFontRegistry"),
            selected.custom_fonts
        );
        if family == "ui-rounded" {
            for (weight, expected) in [
                ("425", vec![400, 425, 700]),
                ("(i == 0 ? 425 : 500)", vec![]),
            ] {
                let styled = window.replace(
                    "font-family=",
                    &format!("font-weight={weight} font-family="),
                );
                let plan = contract::compile(&styled).unwrap();
                assert_eq!(
                    select_for_plan(&plan, &opt, true).worker_font_weights,
                    expected
                );
            }
        }
        let dev = select_for_plan(&plan, &opt, false);
        assert!(!dev.worker_engine && !emit_links(&dev).1.contains("WorkerCoreTextMeasurer"));
    }
    for href in [
        r#"href="https://example.test/help" target="_blank""#,
        r#"href="mailto:help@example.test""#,
        r#"href=`https://example.test/item/${i}`"#,
    ] {
        let link = source.replace("text `Row ${i}`", &format!("text `Row ${{i}}` {href}"));
        let plan = contract::compile(&link).unwrap();
        let selected = select_for_plan(&plan, &opt, true);
        assert!(
            selected.hrefs && !selected.multi_window && selected.worker_engine,
            "{href}"
        );
        let (_, links) = emit_links(&selected);
        assert!(links.contains("NSWorkspace.shared.open("));
        assert!(!links.contains("exact_clock_shown_"));
    }
    let ordinary = contract::compile(&source.replace("virtualized=true ", "")).unwrap();
    assert!(!select_for_plan(&ordinary, &opt, true).worker_engine);
}

#[test]
fn routed_lists_post_navigation_and_read_only_the_shown_viewport() {
    let plan = contract::compile(include_str!("mail/navigation.contract")).unwrap();
    let mut config = MacosAppConfig::defaults_for("Inbox");
    for worker in [true, false] {
        config.worker_engine = worker;
        let selected = select_for_plan(&plan, &config, true);
        assert!(selected.router && selected.nav_chrome && selected.hrefs && selected.viewport);
        assert_eq!(selected.worker_engine, worker);
        let (header, swift) = emit_links(&selected);
        for entry in [
            "back",
            "native",
            "resize_with_insets",
            "scroll_clearance",
            "viewport_cover",
        ] {
            let symbol = format!("exact_worker_{entry}");
            assert_eq!(header.contains(&format!("{symbol}(")), worker, "{entry}");
            assert_eq!(
                swift.contains(&format!("let exact_session_{entry} = {symbol}")),
                worker,
                "{entry}"
            );
        }
        assert!(!swift.contains("exact_worker_update_owner"));
    }
}

#[test]
fn network_list_uses_the_same_owner_for_requests_replies_and_kept_answers() {
    let plan = contract::compile(include_str!("mail/network.contract")).unwrap();
    let mut config = MacosAppConfig::defaults_for("Inbox");
    for worker in [true, false] {
        config.worker_engine = worker;
        let selected = select_for_plan(&plan, &config, true);
        assert!(selected.transport);
        assert_eq!(selected.worker_engine, worker);
        let (header, swift) = emit_links(&selected);
        for entry in [
            "poll",
            "release",
            "ticket",
            "url",
            "method",
            "request_body",
            "header_count",
            "header_name",
            "header_value",
            "request_debug",
            "deliver",
            "open_kept",
            "take_kept",
        ] {
            let symbol = format!("exact_worker_carrier_{entry}");
            assert_eq!(header.contains(&format!("{symbol}(")), worker, "{entry}");
            assert_eq!(
                swift.contains(&format!("let exact_carrier_{entry} = {symbol}")),
                worker,
                "{entry}"
            );
        }
        assert!(swift.contains("MacTransportHost()"));
        assert!(swift.contains("persistKept: host.isPrimaryWindow"));
        assert_eq!(swift.contains("WorkerSessionHost.attach"), worker);
        assert_eq!(swift.contains("WorkerSessionHost.detach"), worker);
    }
    config.worker_engine = true;
    assert!(!select_for_plan(&plan, &config, false).worker_engine);
}

#[test]
fn multi_window_lists_share_the_app_but_each_window_owns_its_engine() {
    let plan = contract::compile(include_str!("mail/windows.contract")).unwrap();
    let mut config = MacosAppConfig::defaults_for("Inbox");
    for worker in [true, false] {
        config.worker_engine = worker;
        let selected = select_for_plan(&plan, &config, true);
        assert!(selected.multi_window);
        assert_eq!(selected.worker_engine, worker);
        let (header, swift) = emit_links(&selected);
        for entry in [
            "exact_worker_create_mac_window",
            "exact_worker_take_window_intent",
        ] {
            assert_eq!(
                header.contains(entry) && swift.contains(entry),
                worker,
                "{entry}"
            );
        }
        assert_eq!(
            swift.contains("exact_session_create_styled_in_app("),
            !worker
        );
        assert_eq!(swift.contains("exact_session_take_window_intent("), !worker);
    }
}

#[test]
fn video_list_keeps_the_selected_owner_and_uses_snapshot_media() {
    let plan = contract::compile(include_str!("mail/video.contract")).unwrap();
    let mut config = MacosAppConfig::defaults_for("Clips");
    for worker in [true, false] {
        config.worker_engine = worker;
        let selected = select_for_plan(&plan, &config, true);
        assert!(selected.video && selected.scroll);
        assert_eq!(selected.worker_engine, worker);
        let (_, swift) = emit_links(&selected);
        assert!(swift.contains("snapshot.row(id, .videomedia)"));
        assert!(swift.contains("exact_snapshot_side_text(snapshot.raw, SceneTable.videomedia"));
        assert_eq!(
            swift.contains("exact_worker_create_styled_ctx_inputs("),
            worker
        );
    }
}

#[test]
fn fieldbook_workspace_waits_for_engine_and_store_before_discard() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/fieldbook");
    let (plan, _) = compile_app_plan(&app).unwrap();
    let mut config = MacosAppConfig::load(&app).unwrap();
    assert!(config.worker_engine);
    for (release, worker) in [(true, true), (true, false), (false, true)] {
        config.worker_engine = worker;
        let selected = select_for_plan(&plan, &config, release);
        assert!(selected.workspace && selected.scroll && selected.multi_window);
        assert!(!selected.tier2 && !selected.no_std);
        assert_eq!(selected.worker_engine, release && worker);
        let (header, swift) = emit_links(&selected);
        assert_eq!(
            header.contains("exact_worker_field_settled"),
            release && worker
        );
        assert!(header.contains("exact_mac_calls_idle"));
        assert!(swift.contains("exact_mac_calls_idle(worker.raw)"));
        assert_eq!(
            swift.contains("exact_worker_mac_calls_pump"),
            release && worker
        );
        assert_eq!(
            swift.contains("exact_worker_draft_ready"),
            release && worker
        );
        let mut single = selected;
        single.router = false;
        single.multi_window = false;
        single.material = false;
        single.nav_chrome = false;
        let (_, swift) = emit_links(&single);
        assert!(swift.contains("reg.register(win, sessionId:"));
        assert!(swift.contains("MacWorkspace.review(windows:"));
    }
}
