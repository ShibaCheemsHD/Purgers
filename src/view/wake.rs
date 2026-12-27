//! Il campo sente chi ci passa: una mappa attorno a chi guarda dice, ogni mezzo metro, quanto le piante sono piegate, da
//! che parte e quanto tremano. La legge lo shader delle piante, quindi nessuna superficie si rifà. È così che si vede
//! dov'è una pulce più bassa del grano. Tornano su da sole; a terra restano solo quelle sotto il corazzato.
use super::skin::Skin;
use super::{Look, Mats, View};
use crate::sim::meadow::Crop;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDimension, TextureFormat};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::Arc;

/// Caselle per lato e metri di una casella: gli stessi numeri stanno in skin.wesl.
const N: usize = 192;
const CELL: f32 = 0.5;
/// Metri attorno a chi guarda entro cui la mappa vale.
const REACH: f32 = N as f32 * CELL * 0.5 - 2.0;
/// Secondi in cui una pianta piegata torna quasi su, e in cui smette di tremare.
const RISE: f32 = 1.6;
const CALM: f32 = 0.45;
/// Volte al secondo che la mappa si aggiorna: il tremito lo fa lo shader, qui basta seguire i passi.
const RATE: f32 = 1.0 / 30.0;

#[derive(Clone, Copy, Default)]
struct Spot {
    /// Quale casella del mondo sta qui adesso: la mappa gira su se stessa mentre chi guarda si sposta.
    at: IVec2,
    way: Vec2,
    bend: f32,
    shake: f32,
}
pub struct Wake {
    spots: Vec<Spot>,
    live: Vec<u32>,
    epoch: u32,
    wait: f32,
    tick: u32,
}
impl Default for Wake {
    fn default() -> Wake {
        Wake { spots: vec![default(); N * N], live: vec![], epoch: u32::MAX, wait: 0.0, tick: 0 }
    }
}
impl Wake {
    fn slot(c: IVec2) -> usize {
        let n = N as i32;
        (c.x.rem_euclid(n) + c.y.rem_euclid(n) * n) as usize
    }
    /// Qualcuno è in `p`: schiaccia entro `r`, e fa tremare ciò che c'è appena più in là.
    fn press(&mut self, p: Vec2, vel: Vec2, r: f32, dt: f32) {
        let pace = (vel.length() / 3.0).min(1.0);
        let far = r + 0.9;
        let (lo, hi) = (((p - far) / CELL).floor().as_ivec2(), ((p + far) / CELL).floor().as_ivec2());
        let ahead = vel.normalize_or_zero();
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let at = ivec2(x, z);
                let off = (at.as_vec2() + 0.5) * CELL - p;
                let d = off.length();
                if d > far {
                    continue;
                }
                let k = Wake::slot(at);
                let s = &mut self.spots[k];
                if s.at != at || s.bend + s.shake == 0.0 {
                    if s.bend + s.shake == 0.0 {
                        self.live.push(k as u32);
                    }
                    *s = Spot { at, ..default() };
                }
                // si aprono di lato e in avanti, come davanti a una prua
                let bend = 1.0 - ((d - r * 0.6) / (r * 0.9)).clamp(0.0, 1.0);
                if bend > 0.0 {
                    let way = (off.normalize_or_zero() + ahead * 0.9).normalize_or_zero();
                    s.way = s.way.lerp(way, (dt * 12.0).min(1.0));
                    s.bend = s.bend.max(bend * (0.45 + 0.55 * pace)).min(1.0);
                }
                s.shake = s.shake.max((1.0 - d / far).sqrt() * pace);
            }
        }
    }
    fn fade(&mut self, dt: f32) {
        let (rise, calm) = ((-dt / RISE).exp(), (-dt / CALM).exp());
        let spots = &mut self.spots;
        self.live.retain(|&k| {
            let s = &mut spots[k as usize];
            // tornando su la pianta oscilla ancora un poco
            s.shake = (s.shake * calm).max(s.bend * 0.22);
            s.bend *= rise;
            if s.bend < 0.02 && s.shake < 0.02 {
                (s.bend, s.shake) = (0.0, 0.0);
            }
            s.bend + s.shake > 0.0
        });
    }
}

/// Ciò che passa alla scheda video.
#[derive(Resource, ExtractResource, Clone, Default)]
#[extract_app(RenderApp)]
pub struct Sheet {
    image: Handle<Image>,
    data: Arc<Vec<u8>>,
    round: u32,
}

/// La mappa vuota: verso in x e z, quanto piega, quanto trema.
pub fn blank() -> Image {
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut img = Image::new_fill(size, TextureDimension::D2, &[128, 128, 0, 0], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Sheet>().add_plugins(ExtractResourcePlugin::<Sheet>::default());
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.add_systems(Render, send.in_set(RenderSystems::PrepareResources));
}

fn send(sheet: Option<Res<Sheet>>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>, mut done: Local<u32>) {
    let Some(sheet) = sheet.filter(|s| s.round != *done) else { return };
    let Some(image) = images.get(&sheet.image) else { return };
    *done = sheet.round;
    let n = N as u32;
    queue.write_texture(
        TexelCopyTextureInfo { texture: &image.texture, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
        &sheet.data,
        TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * n), rows_per_image: Some(n) },
        Extent3d { width: n, height: n, depth_or_array_layers: 1 },
    );
}

pub fn update(
    time: Res<Time>,
    view: Res<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    skins: Res<Assets<Skin>>,
    mut sheet: ResMut<Sheet>,
    mut wake: Local<Wake>,
) {
    if sheet.image == Handle::default() {
        let Some(s) = skins.get(&mats.0) else { return };
        sheet.image = s.extension.wake.clone();
    }
    let sim = &view.sim;
    if wake.epoch != view.epoch {
        *wake = Wake { epoch: view.epoch, tick: wake.tick + 1, ..default() };
        sheet.data = Arc::new([128, 128, 0, 0].repeat(N * N));
        sheet.round = wake.tick;
    }
    wake.wait += time.delta_secs();
    if sim.meadow.cells.is_empty() || wake.wait < RATE {
        return;
    }
    let dt = std::mem::take(&mut wake.wait).min(0.1);
    let was = !wake.live.is_empty();
    wake.fade(dt);
    let eye = look.eye().xz();
    let feet = sim.players.iter().map(|p| (p.pos, p.vel, 0.55));
    let feet = feet.chain(sim.fleas.iter().filter(|f| f.alive).map(|f| (f.pos, f.vel, 0.5)));
    let feet = feet.chain(sim.pack.iter().filter(|f| f.alive).map(|f| (f.pos, f.vel, 0.8)));
    let feet = feet.chain(sim.hoard.iter().filter(|f| f.alive).map(|f| (f.pos, f.vel, 1.5)));
    for (p, v, r) in feet {
        let near = (p.xz() - eye).abs().max_element() < REACH - r;
        // chi salta sopra le spighe non le tocca
        if near && !matches!(Crop::of(sim.meadow.at(p)), Crop::None) && p.y - sim.soil.at(p) < 0.9 {
            wake.press(p.xz(), v.xz(), r, dt);
        }
    }
    if !was && wake.live.is_empty() {
        return;
    }
    let mut data = [128, 128, 0, 0].repeat(N * N);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    for &k in &wake.live {
        let s = wake.spots[k as usize];
        if (((s.at.as_vec2() + 0.5) * CELL) - eye).abs().max_element() < REACH {
            let i = k as usize * 4;
            data[i..i + 4].copy_from_slice(&[byte(s.way.x * 0.5 + 0.5), byte(s.way.y * 0.5 + 0.5), byte(s.bend), byte(s.shake)]);
        }
    }
    wake.tick += 1;
    (sheet.data, sheet.round) = (Arc::new(data), wake.tick);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dove passa una pulce il campo si piega, e dopo un po' è di nuovo su.
    #[test]
    fn il_campo_si_piega_e_torna_su() {
        let mut w = Wake::default();
        for k in 0..30 {
            w.fade(RATE);
            w.press(vec2(-300.0 + k as f32 * 0.15, 40.0), vec2(4.5, 0.0), 0.5, RATE);
        }
        let at = |w: &Wake, p: Vec2| w.spots[Wake::slot((p / CELL).floor().as_ivec2())];
        let (here, back, far) = (vec2(-295.6, 40.1), vec2(-299.0, 40.1), vec2(-295.6, 44.0));
        assert!(at(&w, here).bend > 0.8 && at(&w, here).shake > 0.5);
        assert!(at(&w, back).bend > 0.3, "la scia si vede ancora");
        assert_eq!(at(&w, far).shake, 0.0);
        (0..300).for_each(|_| w.fade(RATE));
        assert!(w.live.is_empty() && w.spots.iter().all(|s| s.bend + s.shake == 0.0));
    }

    /// Un'orda nel grano costa poco: conta anche sui PC deboli.
    #[test]
    #[ignore]
    fn misura_scia() {
        let mut w = Wake::default();
        let t = std::time::Instant::now();
        for k in 0..300 {
            w.fade(RATE);
            for i in 0..300 {
                let p = vec2((i % 20) as f32 * 3.0 - 30.0 + k as f32 * 0.1, (i / 20) as f32 * 3.0);
                w.press(p, vec2(3.0, 0.0), 0.5, RATE);
            }
        }
        println!("SCIA: 300 nemici, {:.3} ms a giro, {} caselle vive", t.elapsed().as_secs_f32() * 1e3 / 300.0, w.live.len());
    }
}
