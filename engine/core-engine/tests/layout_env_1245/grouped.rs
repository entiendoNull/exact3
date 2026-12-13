use super::*;
use exact_kernel_style::style::metrics::Column;

fn list(style: &str, attrs: &str) -> (CoreEngine, Snapshot, ContentOwnerId) {
    list_in(style, attrs, Column::Web)
}

fn list_in(style: &str, attrs: &str, column: Column) -> (CoreEngine, Snapshot, ContentOwnerId) {
    let projection = if style.is_empty() {
        String::new()
    } else {
        format!(r#"listStyle="{style}""#)
    };
    let plan = compile(&format!(
        r#"
routes nav:
  home "/"
style Sum = Tint with:
  padding=(6 + 6)
style Edges:
  padding=12
style Flush:
  padding-right=0
style Tint:
  background-color="white"
style Cards:
  listStyle="inset-grouped"
style FlushCards:
  listStyle="inset-grouped"
  padding-right=0
component App:
  state custom = false
  action toggle:
    custom = !custom
  view:
    main viewport-fit="cover" width="100%" height="100%":
      for e in stack(nav) key=e.id:
        column navigationKey=`${{e.id}}` position="absolute" inset=0 testId="owner":
          list {projection} height=300 testId="list" {attrs}:
            section:
              row min-height=52 testId="row":
                text "Mount Fuji"
          list listStyle="none" class=(custom ? FlushCards : Cards) display="flex" height=120 overflow-x="scroll" overflow-y="hidden" testId="favorites":
            for i in range(3) key=i:
              view width=200 height=100 flex-shrink=0
          button "Toggle" testId="toggle" press=toggle
"#
    ));
    let mut inputs = host(sample_at(466., 678.).viewport());
    inputs.column = column;
    let mut engine = CoreEngine::new(&plan, 1, inputs).unwrap();
    engine.open("/").unwrap();
    let mut scene = Snapshot::default();
    sync_snapshot(&mut engine, &mut scene);
    let owner = mounted(&mut engine, &scene, "owner");
    (engine, scene, owner)
}

#[test]
fn grouped_list_pays_the_remaining_sides_once_inside_its_width() {
    for style in ["inset-grouped", "grouped", "plain", ""] {
        let attrs = if style.is_empty() {
            r#"width="100%" class=Cards"#
        } else {
            r#"width="100%""#
        };
        let (mut engine, mut scene, owner) = list(style, attrs);
        let port = node_id(&mut engine, "list");
        let initial = node_frame(&mut engine, &scene, "row").2;
        for (cover, left, right) in [
            (1, 0., 84.),
            (1, 84., 0.),
            (1, 12., 42.),
            (0, 0., 84.),
            (1, 0., 0.),
        ] {
            let report = OwnerSample {
                width: 466.,
                height: 678.,
                cover,
                safe_area: SafeAreaInsets {
                    left,
                    right,
                    top: 106.,
                    bottom: 34.,
                },
            };
            assert!(matches!(
                engine.update_owner(owner, Some(report)),
                Verdict::Accepted | Verdict::Idle
            ));
            sync_snapshot(&mut engine, &mut scene);
            let clearance = engine
                .scroll_clearance(scene.header.revision, port)
                .unwrap();
            let expected = if cover == 1 { [left, right] } else { [0., 0.] };
            assert_eq!(
                [clearance.credit.left, clearance.credit.right],
                expected,
                "{style}"
            );
            assert_eq!([clearance.padding.left, clearance.padding.right], expected);
            assert_eq!([clearance.padding.top, clearance.padding.bottom], [0., 0.]);
            assert_eq!(
                node_frame(&mut engine, &scene, "list").2,
                if cover == 1 {
                    466.
                } else {
                    466. - left - right
                }
            );
            assert_eq!(
                node_frame(&mut engine, &scene, "row").2,
                initial - left - right
            );
            if cover == 1 {
                let mut moved = report;
                moved.safe_area.top = 54.;
                assert_eq!(engine.update_owner(owner, Some(moved)), Verdict::Idle);
                assert_eq!(
                    engine
                        .scroll_terms(scene.header.revision, port)
                        .unwrap()
                        .overlap
                        .top,
                    54.
                );
                assert!(engine.take_revision().unwrap().is_none());
            }
            let favorites = node_id(&mut engine, "favorites");
            let edges = engine
                .scroll_clearance(scene.header.revision, favorites)
                .unwrap();
            assert_eq!([edges.padding.left, edges.padding.right], [0., 0.]);
            assert_eq!(
                scene
                    .row::<exact_scene::ScrollExtent>(favorites)
                    .unwrap()
                    .0
                    .width,
                600.
            );
            let port_width = scene.item(port).unwrap().node.width;
            if let Some((extent, _)) = scene.row::<exact_scene::ScrollExtent>(port) {
                assert!(extent.width <= port_width);
            }
        }
    }
}

#[test]
fn grouped_authored_class_and_side_take_precedence() {
    for (attrs, padding, credit) in [
        ("class=Edges width=300", [12., 12.], [0., 0.]),
        (r#"min-width="100%""#, [30., 84.], [30., 84.]),
        (
            r#"width=300 box-sizing="content-box""#,
            [30., 0.],
            [30., 0.],
        ),
        ("padding-inline=9", [9., 9.], [0., 0.]),
        ("padding-left=5", [5., 84.], [0., 84.]),
        ("padding-right=0", [30., 0.], [30., 0.]),
        (
            "margin-left=11 margin-right=17 width=438",
            [19., 67.],
            [19., 67.],
        ),
    ] {
        let (mut engine, mut scene, owner) = list("inset-grouped", attrs);
        let report = OwnerSample {
            width: 466.,
            height: 678.,
            cover: 1,
            safe_area: SafeAreaInsets {
                left: 30.,
                right: 84.,
                ..Default::default()
            },
        };
        assert!(matches!(
            engine.update_owner(owner, Some(report)),
            Verdict::Idle | Verdict::Accepted
        ));
        sync_snapshot(&mut engine, &mut scene);
        let port = node_id(&mut engine, "list");
        let edges = engine
            .scroll_clearance(scene.header.revision, port)
            .unwrap();
        assert_eq!(
            [edges.padding.left, edges.padding.right],
            padding,
            "{attrs}"
        );
        assert_eq!([edges.credit.left, edges.credit.right], credit, "{attrs}");
        let (_, _, width, height) = node_frame(&mut engine, &scene, "list");
        match attrs {
            "class=Edges width=300" => assert_eq!((width, height), (324., 324.)),
            r#"min-width="100%""# => assert_eq!(width, 466.),
            r#"width=300 box-sizing="content-box""# => assert_eq!(width, 330.),
            _ => {}
        }
    }
}

#[test]
fn grouped_list_reinstates_defaults_when_a_class_drops_its_padding() {
    for (style, attrs, custom_padding, custom_width) in [
        (
            "inset-grouped",
            r#"width="100%" class=(custom ? Sum : Tint)"#,
            [12., 12.],
            490.,
        ),
        (
            "inset-grouped",
            r#"width="100%" class=(!custom ? Tint : Sum)"#,
            [12., 12.],
            490.,
        ),
        (
            "",
            r#"width="100%" class=(custom ? FlushCards : Cards)"#,
            [0., 0.],
            466.,
        ),
        (
            "inset-grouped",
            r#"width="100%" class=(!custom ? Tint : Flush)"#,
            [0., 0.],
            466.,
        ),
        (
            "inset-grouped",
            r#"width="100%" class=(custom ? Flush : Tint)"#,
            [0., 0.],
            466.,
        ),
        (
            "inset-grouped",
            r#"width="100%" class=(custom ? Edges : Tint)"#,
            [12., 12.],
            490.,
        ),
    ] {
        let (mut engine, mut scene, owner) = list(style, attrs);
        let port = node_id(&mut engine, "list");
        let report = OwnerSample {
            width: 466.,
            height: 678.,
            cover: 1,
            safe_area: SafeAreaInsets {
                right: 84.,
                ..Default::default()
            },
        };
        assert!(matches!(
            engine.update_owner(owner, Some(report)),
            Verdict::Accepted | Verdict::Idle
        ));
        for step in 0..3 {
            let custom = step == 1;
            if step > 0 {
                let node = node_id(&mut engine, "toggle");
                engine.post(exact_engine_api::Event::Press { node });
                assert_eq!(engine.run(), Verdict::Accepted);
            }
            sync_snapshot(&mut engine, &mut scene);
            let edge = engine
                .scroll_clearance(scene.header.revision, port)
                .unwrap();
            let padding = if custom { custom_padding } else { [0., 84.] };
            assert_eq!(
                [edge.padding.left, edge.padding.right],
                padding,
                "{attrs} custom={custom}"
            );
            assert_eq!(edge.credit.right, if custom { 0. } else { 84. });
            let width = scene.item(port).unwrap().node.width;
            assert_eq!(width, if custom { custom_width } else { 466. });
            if let Some((extent, _)) = scene.row::<exact_scene::ScrollExtent>(port) {
                assert!(extent.width <= width);
            }
        }
    }
}

#[test]
fn grouped_class_padding_keeps_one_class_origin_and_refuses_computed_lists() {
    for (choice, origin) in [
        ("custom ? Sum : Tint", "class:Sum/Tint"),
        ("!custom ? Tint : Sum", "class:Tint/Sum"),
    ] {
        let src = format!(
            r#"
style Tint:
  background-color="white"
style Sum = Tint with:
  padding=(6 + 6)
component App:
  state custom = false
  view:
    main viewport-fit="cover":
      list listStyle="inset-grouped" class=({choice}) width="100%":
        section:
          row:
            text "Mount Fuji"
"#
        );
        let (plan, map) =
            contract::compile_path_source_mapped(std::path::Path::new("app.contract"), &src)
                .unwrap();
        let json: serde_json::Value = serde_json::from_str(&map.json(&plan.encode())).unwrap();
        let nodes = json["nodes"].as_array().unwrap();
        for side in ["padding_left", "padding_right"] {
            let origins = nodes
                .iter()
                .filter_map(|node| node["bindings"].as_array())
                .flatten()
                .filter(|row| row["row"] == side)
                .filter_map(|row| row["origin"].as_str())
                .filter(|s| s.starts_with("class:"))
                .collect::<Vec<_>>();
            assert_eq!(origins, [origin]);
        }
        let refused = src.replace("(6 + 6)", r#"("6px " + "8px")"#);
        assert_eq!(
            contract::compile(&refused).err().unwrap().id,
            "lower-css-shorthand"
        );
        for overridden in [src, refused] {
            let explicit = overridden.replace("list listStyle", "list padding=9 listStyle");
            let (plan, map) = contract::compile_path_source_mapped(
                std::path::Path::new("app.contract"),
                &explicit,
            )
            .unwrap();
            let json: serde_json::Value = serde_json::from_str(&map.json(&plan.encode())).unwrap();
            assert!(!json["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|node| node["bindings"].as_array())
                .flatten()
                .any(|row| row["origin"] == origin
                    && row["row"]
                        .as_str()
                        .is_some_and(|name| name.starts_with("padding_"))));
        }
    }
}

#[test]
fn inset_cards_follow_the_current_controllers_physical_minimum_margins() {
    // UIKit's release product uses the web metric column.
    for column in [Column::Web, Column::Ios] {
        check_controller_margins(column);
    }
}

fn check_controller_margins(column: Column) {
    let (mut engine, mut scene, owner) = list_in("inset-grouped", r#"width="100%""#, column);
    let port = node_id(&mut engine, "list");
    let mut report = OwnerSample {
        width: 466.,
        height: 678.,
        cover: 1,
        safe_area: SafeAreaInsets {
            left: 0.,
            right: 84.,
            top: 106.,
            bottom: 34.,
        },
    };
    let default_width = node_frame(&mut engine, &scene, "row").2;
    assert_eq!(default_width, 434.);
    for (width, margins, expected) in [
        (466., [20., 0.], 362.),
        (951., [20., 0.], 847.),
        (466., [20., 0.], 362.),
        (466., [0., 20.], 362.),
        (466., [0., 0.], 382.),
    ] {
        report.width = width;
        let result = engine.update_controller(owner, report, None, margins);
        assert_eq!(result, Verdict::Accepted, "{width} {margins:?}");
        sync_snapshot(&mut engine, &mut scene);
        let row = node_frame(&mut engine, &scene, "row");
        assert_eq!(row.2, expected, "{width} {margins:?}, {result:?}");
        assert_eq!(
            scene.window_frame(node_id(&mut engine, "row")).unwrap().0,
            margins[0],
            "{width} {margins:?}, {result:?}"
        );
        let clearance = engine
            .scroll_clearance(scene.header.revision, port)
            .unwrap();
        assert_eq!([clearance.credit.left, clearance.credit.right], [0., 84.]);
        assert_eq!(
            engine.update_controller(owner, report, None, margins),
            Verdict::Idle
        );
    }
    for sides in [[-1., 0.], [0., f32::NAN], [f32::INFINITY, 0.]] {
        assert_eq!(
            engine.update_controller(owner, report, None, sides),
            Verdict::AppRefused
        );
    }
    report.safe_area.top = 47.;
    assert_eq!(
        engine.update_controller(owner, report, None, [0., 0.]),
        Verdict::Idle
    );
    assert_eq!(engine.update_owner(owner, None), Verdict::Accepted);
    sync_snapshot(&mut engine, &mut scene);
    assert_eq!(node_frame(&mut engine, &scene, "row").2, default_width);
}

#[test]
fn ordinary_lists_ignore_reported_controller_minimums() {
    for (column, style) in [
        (Column::Web, "grouped"),
        (Column::Ios, "grouped"),
        (Column::Ios, "plain"),
    ] {
        let (mut engine, mut scene, owner) = list_in(style, r#"width="100%""#, column);
        let initial = node_frame(&mut engine, &scene, "row");
        let report = OwnerSample {
            width: 466.,
            height: 678.,
            cover: 1,
            ..Default::default()
        };
        assert!(matches!(
            engine.update_controller(owner, report, None, [20., 0.]),
            Verdict::Accepted | Verdict::Idle
        ));
        sync_snapshot(&mut engine, &mut scene);
        assert_eq!(
            node_frame(&mut engine, &scene, "row"),
            initial,
            "{column:?} {style}"
        );
    }
}

#[test]
fn controller_starts_a_headerless_first_section_at_the_list_origin() {
    for style in ["inset-grouped", "grouped"] {
        for (attrs, start) in [("", 0.), ("margin-top=12", 12.), ("class=Space", 7.)] {
            let plan = compile(&format!(
                r#"
routes nav:
  home "/"
style Space:
  margin-top=7
component App:
  view:
    main viewport-fit="cover" width="100%" height="100%":
      for e in stack(nav) key=e.id:
        column navigationKey=`${{e.id}}` position="absolute" inset=0 testId="owner":
          list listStyle="{style}" height=400 testId="list":
            section testId="first" {attrs}:
              row min-height=52:
                text "Mount Fuji"
            section testId="second":
              row min-height=52:
                text "Mount Everest"
"#
            ));
            let mut engine =
                CoreEngine::new(&plan, 1, host(sample_at(466., 678.).viewport())).unwrap();
            engine.open("/").unwrap();
            let mut scene = Snapshot::default();
            sync_snapshot(&mut engine, &mut scene);
            let owner = mounted(&mut engine, &scene, "owner");
            let port = node_id(&mut engine, "list");
            let first = node_id(&mut engine, "first");
            let second = node_id(&mut engine, "second");
            let positions = |s: &Snapshot| {
                let a = s.window_frame(first).unwrap();
                let b = s.window_frame(second).unwrap();
                (a.1 - s.window_frame(port).unwrap().1, b.1 - a.1 - a.3)
            };
            let original = positions(&scene);
            assert_eq!(
                original,
                (if attrs.is_empty() { 35.328125 } else { start }, 35.)
            );
            let report = OwnerSample {
                width: 466.,
                height: 678.,
                cover: 1,
                safe_area: SafeAreaInsets {
                    top: 82.,
                    ..Default::default()
                },
            };
            let result = engine.update_controller(owner, report, None, [20., 0.]);
            assert!(matches!(result, Verdict::Accepted | Verdict::Idle));
            sync_snapshot(&mut engine, &mut scene);
            assert_eq!(
                positions(&scene),
                (start, original.1),
                "{style} {attrs}, initial {original:?}"
            );
            assert!(matches!(
                engine.update_owner(owner, Some(report)),
                Verdict::Accepted | Verdict::Idle
            ));
            sync_snapshot(&mut engine, &mut scene);
            assert_eq!(positions(&scene), original);
        }
    }
}
