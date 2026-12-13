use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "c17d842f241a12b6adf459a31802b76b30ff543378087f52f3900580ae4713ea",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "63a6c4e44064a3ae015675a8c17b27d7d4e42bd5af61726e1facac69ef157715",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "efa19a64c3d36c1e12b051e0be272fa3aaa8aa516425ad3f917ed5584c54aa82",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "732bd3866c6a95d80d8cbeac695ab792d8c8a3af27d9c86ca98c1f0a59b51025",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "706b92086f8f4a6902395e5c7baa20cf447d20aed3d35ba1177ab062660a6d99",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "50e1e49bd49327733b128a70e84f2608976e2e631548008e03d3d0924e020be2",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "385b2cf328a146f68e087e8de296ca11275df7e596831df3ba9046f37663de17",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "a5e9484a30e4ca7003d2ac4902c6ad7e61272584149a77c47d53a56b617127a6",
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
            "b6e554b29baaad1a2c846cb382307fe60d2e5418bc25a09b564dee11574d657c",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "291ff933b018e918f3ee327181dc57c0d21d9f7396b4c45cb6f20afb5b86e767",
        ),
        (
            "feOrder",
            "783079aed6c11777ca3c08e6fbdec8015801778e840fdb0a679e9bc2db76c111",
        ),
        (
            "textX",
            "406f45e1cd7196f2daf3aed11f82995b49e80ed5587e4a498997b9ee7dd9d59e",
        ),
        (
            "textY",
            "f616e6b99a9ee2ac36b6579d08b8b72640f43c4db018d15a350b387af108babe",
        ),
        (
            "textDx",
            "07774fd851c154a0ddcef266233ff43274d591226dbe2bcc760be8c773163eaa",
        ),
        (
            "textDy",
            "a1570f59a9973bc295216428e5941a8582026f6b08462c2459bc8e3f7b5d5916",
        ),
    ];
    let lights = [
        (
            "lightX",
            "bd265d73df929f0deba0431e5bc3ebb466bcae6a5663be291fa55ab619a658aa",
        ),
        (
            "lightY",
            "fea6ba4a69e553a5f1fdacb266854ffd760dff69f1b31f64ca1d991999d930cc",
        ),
        (
            "lightZ",
            "e25c1d61b319fe32e393dfa8fff10fa25dc60a5a6d83c9218efcbf90f015ed24",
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
