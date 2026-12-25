//! Schermo a pixel grossi: il mondo si disegna in un'immagine piccola, ingrandita senza filtro.
//! L'interfaccia resta a risoluzione piena.
use bevy::camera::RenderTarget;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};

/// Altezza voluta dell'immagine piccola; quella vera dipende dalla finestra, perché ogni pixel resti intero.
const LINES: f32 = 236.0;

#[derive(Resource)]
pub struct Screen {
    image: Handle<Image>,
}
impl Screen {
    pub fn camera(&self) -> impl Bundle + use<> {
        (Camera { order: -1, ..default() }, RenderTarget::Image(self.image.clone().into()))
    }
}
#[derive(Component)]
pub struct Canvas;

/// Dimensioni dell'immagine piccola e lato di un suo pixel, in pixel veri.
fn fit(w: UVec2) -> (UVec2, u32) {
    let px = (w.y as f32 / LINES).round().max(1.0) as u32;
    (w.max(UVec2::ONE).map(|v| v.div_ceil(px)), px)
}

pub fn setup(mut cmd: Commands, mut images: ResMut<Assets<Image>>, win: Single<&Window>) {
    let (size, _) = fit(win.physical_size());
    let mut img = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    img.sampler = ImageSampler::nearest();
    let image = images.add(img);
    cmd.spawn((Camera2d, Msaa::Off));
    cmd.spawn((Canvas, Sprite { image: image.clone(), ..default() }, Transform::default()));
    cmd.insert_resource(Screen { image });
}

pub fn resize(
    screen: Res<Screen>,
    mut images: ResMut<Assets<Image>>,
    win: Single<&Window>,
    mut canvas: Single<(&mut Sprite, &mut Transform), With<Canvas>>,
) {
    let full = win.physical_size();
    if full.x == 0 || full.y == 0 {
        return; // finestra ridotta a icona
    }
    let (size, px) = fit(full);
    if images.get(&screen.image).is_some_and(|i| i.size() != size)
        && let Some(mut i) = images.get_mut(&screen.image)
    {
        i.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
    let scale = win.scale_factor();
    canvas.0.custom_size = Some((size * px).as_vec2() / scale);
    // se avanza un numero dispari di pixel, il centro cade a metà: lo sposto di mezzo pixel
    let odd = (size * px - full) % 2;
    canvas.1.translation = (odd.as_vec2() * 0.5 / scale).extend(0.0);
}
