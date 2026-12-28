//! La quota del terreno e ciò che gli sta vicino, sulla scheda video: così ogni superficie sa quanto dista da terra, e
//! la terra sa chi le sta accanto. Dove si scava si riscrive solo il riquadro toccato.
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
    data: Vec<[u8; 2]>,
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
/// Le quote di tutti i nodi. Due byte su due canali: le schede deboli non hanno tutte i 16 bit su un canale solo.
pub fn image(soil: &Soil) -> Image {
    sheet(NODES, TextureFormat::Rg8Unorm, soil.heights((0, 0), (NODES - 1, NODES - 1)).into_flattened())
}
pub fn feet(foot: &[[u8; 4]]) -> Image {
    sheet(PATCHES, TextureFormat::Rgba8Unorm, foot.as_flattened().to_vec())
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
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * w), rows_per_image: Some(h) },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}
