//! One bounded frame sample per run. Record wall time even when the simulation discards a stall.

use super::*;
use crate::{picture::Picture, play::clock::Clock, settings::Settings};

#[derive(Default)]
pub struct Samples {
    ms: Vec<f32>,
    peak: usize,
    sent: bool,
    smallest: Option<UVec2>,
    largest: UVec2,
    next_log: f32,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Inventory<'w, 's> {
    meshes: Res<'w, Assets<Mesh>>,
    images: Res<'w, Assets<Image>>,
    skies: Res<'w, Assets<crate::sky::Backdrop>>,
    blasts: Res<'w, Assets<crate::effects::Blast>>,
    entities: Query<'w, 's, Entity>,
    fonts: Res<'w, bevy::text::FontAtlasSet>,
}

#[allow(clippy::too_many_arguments)]
pub fn measure(time: Res<Time<Real>>, dev: Res<Dev>, run: Res<Run>, settings: Res<Settings>, picture: Res<Picture>,
    clock: Res<Clock>, life: Res<Life>, front: Res<Front>, screen: Res<State<Screen>>, ships: Query<&Side>,
    assets: Inventory, mut sample: Local<Samples>) {
    let Some(&end) = dev.shots.last() else { return };
    if sample.sent { return; }
    let now = time.elapsed_secs();
    sample.peak = sample.peak.max(ships.iter().filter(|s| **s == Side::Raider).count());
    if now < 4.0 { return; }
    let size = picture.drawn();
    sample.smallest = Some(sample.smallest.unwrap_or(size).min(size));
    sample.largest = sample.largest.max(size);
    if now >= sample.next_log {
        let Inventory { meshes, images, skies, blasts, entities, fonts } = &assets;
        let cubes = images.iter().filter(|(_, im)| im.texture_descriptor.format == TextureFormat::Rgb9e5Ufloat).count();
        eprintln!("APEX_RESOURCES t={now:.1} jumps={} drawn={} entities={} meshes={} images={} fonts_kib={} cubes={cubes} skies={} blasts={} discarded={}",
            life.0.record.jumps, size, entities.iter().len(), meshes.len(), images.len(), fonts.total_bytes(images) / 1024, skies.len(), blasts.len(), clock.discarded);
        sample.next_log = now + 5.0;
    }
    if sample.ms.len() < 65536 { sample.ms.push(time.delta_secs() * 1000.0); }
    if now < end { return; }
    sample.sent = true;
    sample.ms.sort_by(f32::total_cmp);
    let len = sample.ms.len();
    let at = |percent: usize| sample.ms[(len * percent).div_ceil(100) - 1];
    eprintln!("APEX_SAMPLE {}", serde_json::json!({
        "seed": run.seed(time.elapsed()), "view": dev.view, "seconds": end, "elapsed_s": now,
        "min_drawn": sample.smallest.map(|s| s.to_array()), "max_drawn": sample.largest.to_array(), "warmup_s": 4,
        "settings": &*settings, "actual": picture.describe(), "frames": len,
        "p50_ms": at(50), "p95_ms": at(95), "p99_ms": at(99), "max_ms": at(100),
        "late_fraction": sample.ms.iter().filter(|ms| **ms > 18.6).count() as f64 / len as f64,
        "ticks": clock.ticks, "discarded_ticks": clock.discarded, "peak_raiders": sample.peak,
        "jumps": life.0.record.jumps, "berths": life.0.record.berths,
        "screen": format!("{:?}", screen.get()), "chart": front.sheet == Sheet::Chart,
    }));
}
