//! La quota del terreno e ciò che gli sta vicino, sulla scheda video: così ogni superficie sa quanto dista da terra, e
//! la terra sa chi le sta accanto. Dove si scava si riscrive solo il riquadro toccato.
use crate::sim::flora::Kind;
use crate::sim::prop::Prop;
use crate::sim::soil::{GRAIN, HALF, NODES, PATCHES, Soil};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDimension, TextureFormat};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::Arc;

/// Un riquadro cambiato: da quale nodo, quanti per lato, e le quote.
struct Plot {
    from: (usize, usize),
    size: (usize, usize),
    data: Vec<[u8; 4]>,
}
/// I riquadri di questo fotogramma, da mandare alla scheda video.
#[derive(Resource, ExtractResource, Clone, Default)]
#[extract_app(RenderApp)]
pub struct Land {
    image: Option<Handle<Image>>,
    plots: Arc<Vec<Plot>>,
    pub round: u32,
}
impl Land {
    pub fn new(image: Option<Handle<Image>>, round: u32) -> Land {
        Land { image, plots: default(), round: round + 1 }
    }
    /// Gli scavi dal `read`-esimo in poi.
    pub fn dig(&mut self, soil: &Soil, read: usize) {
        let cuts = &soil.cuts[read.min(soil.cuts.len())..];
        if cuts.is_empty() || soil.flat() {
            return;
        }
        let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(NODES - 1);
        // chi scava a passate ripete lo stesso riquadro: basta l'ultimo stato
        let mut plots: Vec<((usize, usize), (usize, usize))> = vec![];
        for (lo, hi) in cuts {
            let p = ((cell(lo.x), cell(lo.y)), (cell(hi.x), cell(hi.y)));
            if !plots.contains(&p) {
                plots.push(p);
            }
        }
        let plots = plots.into_iter().map(|(a, b)| Plot { from: a, size: (b.0 - a.0 + 1, b.1 - a.1 + 1), data: soil.heights(a, b) });
        self.plots = Arc::new(plots.collect());
        self.round += 1;
    }
}

fn sheet(n: usize, format: TextureFormat, data: Vec<u8>) -> Image {
    let size = Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(size, TextureDimension::D2, format, super::mesh::usage());
    img.data = Some(data);
    img
}
/// Le quote di tutti i nodi. Due byte su due canali: le schede deboli non hanno tutte i 16 bit su un canale solo. Negli
/// altri due quanto si è scavato e quanto la terra è smossa.
pub fn image(soil: &Soil) -> Image {
    sheet(NODES, TextureFormat::Rgba8Unorm, soil.heights((0, 0), (NODES - 1, NODES - 1)).into_flattened())
}
/// Quanto è alto un metro di struttura nel quarto canale di `feet`: 255 = 25,5 m.
const TALL: f32 = 10.0;
/// Che cosa c'è vicino a ogni punto (`sim/foot.rs`), e nel quarto canale quanto è alto ciò che ci sta sopra: da lontano le
/// ombre lunghe si cercano lì (`long_shade` in skin.wesl).
pub fn feet(foot: &[[u8; 4]], props: &[Prop]) -> Image {
    let mut all = foot.to_vec();
    for p in props.iter().filter(|p| !p.soft) {
        let g = &p.body.grid;
        let size = g.dims.as_vec3() * g.size;
        if size.y < 1.2 {
            continue;
        }
        let kind = Kind::of(g).map(|k| k.0);
        let round = kind.is_some_and(super::trees::has);
        let mid = p.body.pose.transform_point(g.origin + size * vec3(0.5, 0.0, 0.5));
        let back = p.body.pose.rotation.inverse();
        // una casa ha la gronda più bassa del colmo, e una chioma si stringe
        let (half, high) = match kind.and_then(Kind::home) {
            Some((wide, deep, ..)) => (vec3(wide, 0.0, deep) * 0.5, size.y - 1.0),
            None => (size * if round { 0.42 } else { 0.5 }, size.y),
        };
        let reach = half.xz().length();
        let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(PATCHES - 1);
        for z in cell(mid.z - reach)..=cell(mid.z + reach) {
            for x in cell(mid.x - reach)..=cell(mid.x + reach) {
                let at = vec3((x as f32 + 0.5) * GRAIN - HALF, mid.y, (z as f32 + 0.5) * GRAIN - HALF);
                let q = (back * (at - mid)).xz() / half.xz().max(Vec2::splat(0.1));
                let h = if round { high * (1.0 - q.length_squared()).max(0.0).sqrt() } else if q.abs().max_element() <= 1.0 { high } else { 0.0 };
                let to = &mut all[x + z * PATCHES][3];
                *to = (*to).max((h * TALL).min(255.0) as u8);
            }
        }
    }
    sheet(PATCHES, TextureFormat::Rgba8Unorm, all.into_flattened())
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Land>().add_plugins(ExtractResourcePlugin::<Land>::default());
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.add_systems(Render, send.in_set(RenderSystems::PrepareResources));
}

/// L'immagine può non essere ancora arrivata sulla scheda: i riquadri aspettano.
#[derive(Default)]
struct Queue {
    image: Option<Handle<Image>>,
    round: u32,
    wait: Vec<Arc<Vec<Plot>>>,
}
fn send(land: Option<Res<Land>>, images: Res<RenderAssets<GpuImage>>, queue: Res<RenderQueue>, mut q: Local<Queue>) {
    let Some(land) = land else { return };
    if q.image != land.image {
        *q = Queue { image: land.image.clone(), ..default() };
    }
    if q.round != land.round {
        q.round = land.round;
        q.wait.push(land.plots.clone());
    }
    let Some(image) = q.image.as_ref().and_then(|h| images.get(h)) else { return };
    for p in q.wait.drain(..).collect::<Vec<_>>().iter().flat_map(|p| p.iter()) {
        let (w, h) = (p.size.0 as u32, p.size.1 as u32);
        let origin = Origin3d { x: p.from.0 as u32, y: p.from.1 as u32, z: 0 };
        queue.write_texture(
            TexelCopyTextureInfo { texture: &image.texture, mip_level: 0, origin, aspect: TextureAspect::All },
            p.data.as_flattened(),
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}
