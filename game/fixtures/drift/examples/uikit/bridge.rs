//! Copies the seeded Drift map's first published sprites into its UIKit preview.
use exact_game_2d::{Region, Sprite};
use exact_game_core::{Settings, Transform};
use exact_game_drift::{drawn, Args};
use std::ffi::c_void;

type Draw = extern "C" fn(*mut c_void, f32, f32, u16);

#[no_mangle]
pub extern "C" fn drift_preview(context: *mut c_void, draw: Draw) {
    let mut sim = drawn(Args {
        bodies: 256,
        ..Args::default()
    });
    sim.present(&Settings::default());
    for (entity, pose) in sim.world().query::<&Transform>().iter() {
        if let Some(Sprite {
            region: Region::Cell(cell),
            ..
        }) = sim.looks().get::<Sprite>(entity)
        {
            let at = pose.0.translation;
            draw(context, at.x, at.y, *cell);
        }
    }
}
