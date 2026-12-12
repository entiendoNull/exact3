use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "d93aef7651b9f7ba000ae1c305e54dd6cf04fa563e0e7c32a5c6ab56c5b8b236",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "6de209d33fd203ffc2b6ad9a12b0e2582595f749ef9d35e226b172a309cef66f",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "73416c7b092130ad2df5dcea0014d97adff9357abc85c501a144d5e27214f6ac",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "8c9a8fca0922a685118d4d57ac397239af81b603d7d8908160656f93938c3bc4",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "a84000b20066562535d30ec6717c4bcdad5efcdd048418ab2dea9526eaeb701d",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "b026a4f2b7f315da43deafbc77f9696eb26bb07df01eacadafcd04e14027604a",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "d91d1b1981a9d39adf07fd7256d7ec7f9b809d0e662ff64556f26d49c8877887",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "0c31fb0b43af907a6546add120ab3dfc83962fb642035e03b768ccb195ed260b",
        ),
    ];
    for mapped in [false, true] {
        let outcomes: Vec<_> = legacy
            .iter()
            .filter_map(|(view, expected)| match lower(view, mapped) {
                Ok(plan) if sha(&plan) == *expected => None,
                Ok(plan) => Some(format!("{view}: {} != {expected}", sha(&plan))),
                Err(errors) => Some(format!("{view}: {errors:?}")),
            })
            .collect();
        assert!(outcomes.is_empty(), "{}", outcomes.join("\n"));
        refused(
            "button \"OK\" -exact-press-opacity-to=0.5",
            "`:active`",
            mapped,
        );
    }
}

#[test]
fn grouped_list_requires_list_style_directly() {
    for style in ["inset-grouped", "grouped", "plain"] {
        let view = format!("list listStyle=\"{style}\"");
        for mapped in [false, true] {
            let plan = lower(&view, mapped).unwrap();
            let row = plan
                .nodes
                .iter()
                .flat_map(|node| node.bindings.iter())
                .map(|id| plan.binding(id))
                .find(|row| row.kind == BindingKind::Prop && row.id == PropId::ListStyle as u16)
                .unwrap();
            assert!(row.written, "{view}");
        }
    }
}

#[test]
fn proposed_replacements_select_different_bindings() {
    for (old, new) in [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "image \"/icon.png\" accent-color=\"red\"",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "image \"symbol:add\" color=\"red\"",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "button \"OK\" accent-color=\"red\"",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "svg width=32 height=32 color=\"red\"",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "button \"OK\" appearance=\"none\"\n      :active\n        opacity=0.5",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "video \"/clip.mp4\" wakelock=\"screen\"",
        ),
    ] {
        for mapped in [false, true] {
            assert_ne!(digest(old, mapped), digest(new, mapped), "{old}\n{new}");
        }
    }
}

#[test]
fn tint_keeps_motion_and_the_shared_and_disabled_values() {
    let source = r#"keyframes Tint
  from -exact-tint-color="red"
  to -exact-tint-color="blue"

style Ink
  -exact-tint-color="red"

component App
  state muted = true
  view
    image "/icon.png" class=Ink disabled=muted transition="-exact-tint-color 1s" animation="Tint 1s"
      :disabled
        -exact-tint-color="gray"
"#;
    for mapped in [false, true] {
        assert_eq!(
            sha(&compile(source, mapped).unwrap()),
            "4ac0166b817323b730cc6c552c073c6178f81846fc1aba56e97bc4d1be3d9f57",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "e17c5146587a826aee73d78041408a5bf498fb0e9848758a0899b7fe9f9d652d",
        ),
        (
            "feOrder",
            "46932ea89014d951656a28442eff895810dde8ccaf5c03330678641619b19f03",
        ),
        (
            "textX",
            "3faa7bf46653054149e6a3816931d93445f09ae566d9a1d5264377d7f37a264e",
        ),
        (
            "textY",
            "6627c3f57d4dfdbf714fae6c37a20586a92bd2ea96fd34d6de77081fefe30e92",
        ),
        (
            "textDx",
            "8789913cca8b20728ce3c0d4a95aad7a5d4a75c63f5073d057594ea41b0a7a31",
        ),
        (
            "textDy",
            "85a02d90e90ba16a81d0899806fcf23a10ecaddd6b46ee56c5b695161437677a",
        ),
    ];
    let lights = [
        (
            "lightX",
            "a09fd10f8772b7e93c442375cd848baa54689d3739d867678ecb4514ca81038a",
        ),
        (
            "lightY",
            "0e3bbd2da3ce8a940e7926f7119e9c6be0b6d4ca66dde2eaf1f44202d4987a76",
        ),
        (
            "lightZ",
            "5b92a5495d92a3c42d406427b07135f081db1697f39dbd4b12837dc68ed39d80",
        ),
    ];
    for mapped in [false, true] {
        for (old, prior) in text {
            assert_eq!(
                digest(&format!("text \"Words\" {old}=\"2\""), mapped),
                prior,
                "{old}"
            );
        }
        for (old, prior) in lights {
            assert_eq!(digest(&svg("feOffset", old, "2"), mapped), prior, "{old}");
        }
    }
}
