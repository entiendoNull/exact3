use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "c32cfd677eab0e6f03d2a75d9836832fbde78f783249e9ba5cefd1079d09ae55",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "2aa68ffdeac19a8853dc8087e426c74b29d2c4bcc528e5aed0ca1c7b2e563665",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "b86ff500f20ec2d36db344f2932332b9ccd34b74b290106c979d9dd07cd1fb8b",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "20ae75b6e1cb2ed4b987097ad6d036938097aa8947c7b7bdc74627e04db6d07b",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "90c784ef3b8c569259d707d3dcadbfa41dd957c469d021d9805dd24c88a07f0f",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "c4e6b1c015d9729d23451dd5c4f4bef687416bf189e96e1d2e907243e9c0abea",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "7c53553d965302b1c684a53bca5ab756823317e2ed3391f62f57f896ca56b217",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "a216af4137836303ed683b06bf7c84cac4e7c779cde3be3f65ea0b12f3c668fb",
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
            "cb9d0751599e83d9167186fca913ad4f945666c858a6ece6af6252fa9e134c2e",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "4dbcd696cabe4c85c3421927e0cc761a3324c8e7c459815ec1ea6f4ae18919d3",
        ),
        (
            "feOrder",
            "38a9bcdd7951bf05e6b824c2037ddc1b96e11ba1f23341d281516a87c1146078",
        ),
        (
            "textX",
            "1d61c59e05c7231d1a7a295facc2f5153af1cdcf32c20a77c8f0a9a781c71586",
        ),
        (
            "textY",
            "731c921033806bccb393abcfb4ffc5b9f1bed63fb1d28927c7dec9468f54583f",
        ),
        (
            "textDx",
            "91a67c22c5c479541814ac3a6c540e40f541034d8e31e76d07ebdff2efe6010c",
        ),
        (
            "textDy",
            "f7ea396a810a2faa002dd3a84e90d5c6d03cfdefd0b1790dabb90e79e6c40af0",
        ),
    ];
    let lights = [
        (
            "lightX",
            "f387bb153cd4f87e7432c57b0d032a284889391f67864e4fd41c6256995622cf",
        ),
        (
            "lightY",
            "ebbebfe7acae44331382ba2f6236dc7d8f5c20c2044e8104a5d00085e23bfa1b",
        ),
        (
            "lightZ",
            "93687f712fc958a92c994c19ad99d7c136f732950418cac623698756fef6a196",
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
