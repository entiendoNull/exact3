use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "9935b0e6637981ff1058c5bd805fd0cbe9b7a4ea98558bc5247657be12cfdd09",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "c3e2c408f074aa29e927ff7ad52137a3dd2bfc786fd0e36bde5172ce7aa65755",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "201e0ecaf230dbb8fc48c0dd326fa10ffc7008d7f4b65ff82d14e40d32131d77",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "e43f88f27651edb6d927fb0695c9085354d763ae839f4d0ed87c146a5ead2759",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "f98349f7fa4d493bf47a46cfaad15c437f26c68b053178412f6d389d87614943",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "3764dcdfeecaeb1ac8ec84f6b2977f051384fc6c66b2934130aeb65af9fef351",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "e13b9d57a9eb4890aadd2ce12154c14408734fbbf24e41bef0f5b2778918d199",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "0b90486bcd8a5b727dcdc2e4bae0eba497ac5045cc268710e5cbf0497a562225",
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
            "31bb26424d49bc054d7ca863b12bba9e3dac111b54f061f7e6934c24dcc8ce4f",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "6b10ec928d4ba0e619400e40d379389a8fe913648cbac7ca410a902ee49366d4",
        ),
        (
            "feOrder",
            "8453ab6d15108b06ed9f65c425cc0c36323b114113d6a81d425628028cbe44f1",
        ),
        (
            "textX",
            "213d9b5df56c101985b26f7d908a733f3214560ece12cb28ac354d84dd0c8822",
        ),
        (
            "textY",
            "29ee4c12334ae3ee5ff9f1fd027179d1808892aaa3304dd0d4cb631e85b6162e",
        ),
        (
            "textDx",
            "75f695435e80f4ec08250760c053a4500a93ce745836f83d97798678f1badbd5",
        ),
        (
            "textDy",
            "37fc39fea7357061ebc2c308da73dd685da1b64e5cc761e6f42fbd94aa50b7cc",
        ),
    ];
    let lights = [
        (
            "lightX",
            "6601c7f5479c37bc89aff3654e5500b78d0b802581c77884d87e8a4d65b8cfd9",
        ),
        (
            "lightY",
            "4216b5a9ad5e569fe0975cb43ca010945e1825342ee2bde37061ece820b0d8c7",
        ),
        (
            "lightZ",
            "db168346c19041b17fa70d0443dcb9bdd61cdf12e76e4d6c4ba523058bb54235",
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
