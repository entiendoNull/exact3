use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "8dfebf42edcc432955951c7ebfe5483af81c1d7da1ef5d409970834ca0d5f31e",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "59962afe12fe92e13cae3baf68fc2304d568e0db23a1699a1830dced88b7e456",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "3fa4bc3c5abbf309eaf290e56b98661432a57949d65952a664606f9fa4ba237b",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "49a5c47f800cbedbf7eece5dfa981d39415e3464ceed8fd8b08cad5a99a95169",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "43f5857d73a03baf8b44ebfa012798d8ea95dcf916f6dedf46e84b9848e451a5",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "39418c38d0c095a44cc58bf592cad4351a98abb9044735991525a372bcdbd9ca",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "685fc2a1caa8eb1c8ce09466b5b4c72e8e3030f6ab6ee45042652128f3d09ea2",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "9d32180896119c8338f9de13a00eeea4b7764096917d016089d6d85570ce8d59",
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
            "62b70e5a3281f6123e1fabf32768d20ab09c87fde099650576d0a95b7bebab7c",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "fe00f16aee3e9666e5ea2ee95cf5c4e79b50dada0002ed11bd296770945812f6",
        ),
        (
            "feOrder",
            "fbc904c5cf8900065c2066caa582b708d3392436464637f1f9e6fe19af723154",
        ),
        (
            "textX",
            "d81fe9025acd39b0c542e3735409180853a4cd62d65d06bdbde8e6434ae83168",
        ),
        (
            "textY",
            "05dac398f37b750a871f27aa6a963016fda881e9e1209f3b0e78f14066ee6885",
        ),
        (
            "textDx",
            "2c3be4f05a15a99789e73ea4690302818ad574e212206b316709983cb78231d9",
        ),
        (
            "textDy",
            "6144b3df13128192e086f62ff46b72fa5ff32de58ec8c329de30338db44a871d",
        ),
    ];
    let lights = [
        (
            "lightX",
            "dc42617744f5c1c7ea186301615c6c25a4b4e92014c67b84b68e66168a2aa1b0",
        ),
        (
            "lightY",
            "bb6d27c0ae9407b841eac909237a33c075138f6f26879ec6d2ff60d94f82d681",
        ),
        (
            "lightZ",
            "8c7ee12869a66fbb14904525ddf67a2803c759d238360fa9135064372f8505a9",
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
