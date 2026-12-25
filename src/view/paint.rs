//! Il mondo che si dipinge: una mappa dall'alto dice dove il colore è arrivato. Cresce con ciò che succede in partita.
use super::style::{DRAWN, Style};
use super::skin::{Skin, Sky};
use super::{Mats, View};
use crate::sim::Ev;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Punti per lato della mappa e lato in metri; gli stessi numeri stanno in skin.wesl.
const N: usize = 512;
const WIDE: f32 = 128.0;
/// Sfumatura del bordo: il disegno del pennello ci lavora dentro.
const EDGE: f32 = 1.6;
/// Quanto terreno dipinto, in metri quadri, completa anche il cielo.
const WHOLE: f32 = 2600.0;

struct Drop {
    at: Vec2,
    now: f32,
    goal: f32,
}
#[derive(Resource)]
pub struct Paint {
    map: Vec<u8>,
    drops: Vec<Drop>,
    image: Handle<Image>,
    wait: f32,
    /// 0..1, quanto del mondo è finito.
    pub done: f32,
    shown: f32,
}

fn blank(map: &[u8]) -> Image {
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut img =
        Image::new(size, TextureDimension::D2, map.to_vec(), TextureFormat::R8Unorm, RenderAssetUsages::default());
    img.sampler = ImageSampler::linear();
    img
}
/// Mappa vuota, da dare al materiale quando nasce.
pub fn canvas(images: &mut Assets<Image>) -> Paint {
    let map = vec![0; N * N];
    let image = images.add(blank(&map));
    Paint { map, drops: vec![], image, wait: 0.0, done: 0.0, shown: 0.0 }
}

impl Paint {
    pub fn image(&self) -> Handle<Image> {
        self.image.clone()
    }
    pub fn clear(&mut self) {
        self.map.fill(0);
        self.drops.clear();
        (self.done, self.shown, self.wait) = (0.0, 1.0, 1.0);
    }
    /// Colore che si allarga da un punto fino a `goal` metri.
    pub fn drop(&mut self, p: Vec3, goal: f32) {
        let at = p.xz();
        // dove si continua a colpire la stessa goccia cresce, invece di riempire l'elenco
        if let Some(d) = self.drops.iter_mut().find(|d| d.at.distance(at) < 0.5 && d.goal >= goal * 0.8) {
            d.goal = (d.goal + goal * 0.06).min(goal * 1.6);
        } else if self.drops.len() < 160 {
            self.drops.push(Drop { at, now: 0.0, goal });
        }
    }
    fn grow(&mut self, dt: f32) -> bool {
        let before = self.drops.len();
        let cell = WIDE / N as f32;
        for d in &mut self.drops {
            // parte svelto e rallenta, come una macchia che si beve l'intonaco
            d.now += (d.goal - d.now) * (1.0 - (-2.2 * dt).exp()) + 0.05 * dt;
            let r = d.now + EDGE;
            let to = |v: f32| ((v + WIDE * 0.5) / cell).clamp(0.0, N as f32 - 1.0) as usize;
            for y in to(d.at.y - r)..=to(d.at.y + r) {
                for x in to(d.at.x - r)..=to(d.at.x + r) {
                    let q = (vec2(x as f32, y as f32) + 0.5) * cell - WIDE * 0.5;
                    let v = ((d.now - q.distance(d.at)) / EDGE + 0.5).clamp(0.0, 1.0) * 255.0;
                    let m = &mut self.map[y * N + x];
                    *m = (*m).max(v as u8);
                }
            }
        }
        self.drops.retain(|d| d.now < d.goal);
        before > 0
    }
}

pub fn update(
    time: Res<Time>,
    view: Res<View>,
    style: Res<Style>,
    mats: Res<Mats>,
    mut paint: ResMut<Paint>,
    mut images: ResMut<Assets<Image>>,
    mut skins: ResMut<Assets<Skin>>,
    mut skies: ResMut<Assets<Sky>>,
    mut last: Local<f32>,
) {
    // partita ricominciata: si torna al disegno
    if view.sim.time < *last {
        paint.clear();
    }
    if *last == 0.0 || view.sim.time < *last {
        let p = view.sim.players[0].pos;
        paint.drop(p, 2.6);
    }
    *last = view.sim.time.max(0.001);
    for e in &view.pending {
        match e {
            // finire un nemico è ciò che dipinge davvero
            Ev::Died(p, _) => paint.drop(*p, 6.5),
            Ev::Severed(p) => paint.drop(*p, 2.2),
            Ev::Blast(p) => paint.drop(*p, 3.4),
            Ev::Tracer { to, hit, heavy, .. } => paint.drop(*to, if *hit || *heavy { 0.9 } else { 0.45 }),
            Ev::Jet { to, .. } => paint.drop(*to, 1.1),
            _ => {}
        }
    }
    paint.wait += time.delta_secs();
    if style.0 != DRAWN || paint.wait < 0.045 {
        return;
    }
    let dt = std::mem::take(&mut paint.wait);
    let fresh = paint.grow(dt) || paint.shown > paint.done;
    if fresh {
        let full = paint.map.iter().filter(|v| **v > 127).count() as f32;
        paint.done = (full * (WIDE / N as f32).powi(2) / WHOLE).min(1.0);
        _ = images.insert(&paint.image, blank(&paint.map));
        // il materiale va toccato, o continua a leggere la mappa vecchia
        _ = skins.get_mut(&mats.0).map(|mut m| m.extension.mood.shade.w = 0.0);
    }
    if (paint.done - paint.shown).abs() > 0.0005 {
        paint.shown = if paint.shown > paint.done { paint.done } else { paint.shown + (paint.done - paint.shown) * 0.2 };
        for (_, sky) in skies.iter_mut() {
            sky.grown = Vec4::splat(paint.shown);
        }
    }
}
