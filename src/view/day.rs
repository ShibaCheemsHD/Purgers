//! Il cielo di ogni zona: ora del giorno, tempo che fa, e da lì sole, ombre, foschia, nuvole e luce di tutto.
//! Ogni zona ha il suo, tirato dal suo numero. Le nuvole sono vere, col loro spessore, e costano troppo per rifarle a
//! ogni fotogramma: la scheda video le dipinge una volta sola in `clouds.wesl`, un riquadro alla volta mentre si sta
//! nel deposito. Le vene sulla volta crescono come rami su un processore. `sky.wesl` mette insieme tutto.
use super::flow::{Flow, Stage};
use super::skin::{Beam, Sky};
use super::style::{Finish, Halo, Style};
use super::{Cam, Look, View, prova};
use crate::sim::voxel::hash3;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::light::NotShadowCaster;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{texture_storage_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::{RenderApp, RenderStartup};
use std::borrow::Cow;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hour {
    Dawn,
    Morning,
    Noon,
    Sunset,
    Night,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weather {
    Clear,
    Cloudy,
    Haze,
    Storm,
}
use Hour::*;
use Weather::*;
/// Quanto spesso capita ognuno: d'estate vince il sereno, notte e temporale restano speciali.
const HOURS: [(Hour, f32); 5] = [(Dawn, 1.0), (Morning, 2.0), (Noon, 3.0), (Sunset, 2.0), (Night, 1.0)];
const WEATHERS: [(Weather, f32); 4] = [(Clear, 4.0), (Cloudy, 3.0), (Haze, 1.0), (Storm, 1.5)];

/// Il cielo di una zona.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day {
    pub hour: Hour,
    pub weather: Weather,
    seed: u32,
}
/// Luci e colori che ne escono; tutti lineari.
pub struct Cast {
    /// Verso il sole, o verso la luna.
    pub to: Vec3,
    pub lux: f32,
    pub sun: Vec3,
    pub zenith: Vec3,
    pub middle: Vec3,
    pub haze: Vec3,
    /// Luce del cielo sulle cose in ombra.
    pub air: Vec3,
    pub lift: f32,
    pub density: f32,
    pub cover: f32,
}

fn pick<T: Copy>(list: &[(T, f32)], roll: f32) -> T {
    let mut left = roll * list.iter().map(|x| x.1).sum::<f32>();
    list.iter().find(|x| (left -= x.1, left < 0.0).1).unwrap_or(&list[0]).0
}
impl Day {
    pub fn roll(seed: u32) -> Day {
        let h = |s| hash3(IVec3::new(seed as i32, 5, 1), s);
        Day { hour: pick(&HOURS, h(11)), weather: pick(&WEATHERS, h(12)), seed }
    }
    /// Il campo prova ha sempre la stessa luce: serve a confrontare.
    pub fn plain() -> Day {
        Day { hour: Noon, weather: Clear, seed: 7 }
    }
    /// Come si dice a chi gioca.
    pub fn name(&self) -> String {
        let hour = match self.hour {
            Dawn => "alba",
            Morning => "mattina",
            Noon => "pomeriggio",
            Sunset => "tramonto",
            Night => "notte",
        };
        let weather = match self.weather {
            Clear => "cielo sereno",
            Cloudy => "nuvole",
            Haze => "foschia",
            Storm => "temporale",
        };
        format!("{hour} con {weather}")
    }
    /// Serve una lampada per vederci.
    pub fn dark(&self) -> bool {
        self.hour == Night
    }
    fn turn(&self, s: u32) -> f32 {
        hash3(IVec3::new(self.seed as i32, 9, 2), s) * TAU
    }
    pub fn cast(&self) -> Cast {
        // altezza, forza, colore del sole; zenit, mezzo cielo, orizzonte; luce d'ombra e quanta
        let (high, lux, sun, zenith, middle, haze, air, lift) = match self.hour {
            Dawn => (14.0f32, 9_500.0, [1.0, 0.60, 0.38], [0.055, 0.15, 0.40], [0.30, 0.38, 0.62], [0.95, 0.62, 0.46], [0.42, 0.44, 0.62], 1500.0),
            Morning => (29.0, 10_000.0, [1.0, 0.88, 0.70], [0.032, 0.14, 0.47], [0.10, 0.33, 0.74], [0.62, 0.71, 0.80], [0.40, 0.52, 0.74], 1450.0),
            Noon => (44.0, 11_500.0, [1.0, 0.94, 0.82], [0.028, 0.13, 0.47], [0.085, 0.31, 0.76], [0.47, 0.64, 0.83], [0.40, 0.54, 0.76], 1500.0),
            Sunset => (13.0, 10_500.0, [1.0, 0.44, 0.18], [0.045, 0.065, 0.24], [0.42, 0.18, 0.30], [0.88, 0.37, 0.26], [0.42, 0.34, 0.66], 1600.0),
            Night => (40.0, 3_400.0, [0.52, 0.70, 1.0], [0.0035, 0.0075, 0.028], [0.010, 0.022, 0.065], [0.040, 0.066, 0.125], [0.28, 0.40, 0.68], 1500.0),
        };
        let v = Vec3::from_array;
        let (a, h) = (self.turn(1), high.to_radians());
        let mut c = Cast {
            to: vec3(a.cos() * h.cos(), h.sin(), a.sin() * h.cos()),
            lux,
            sun: v(sun),
            zenith: v(zenith),
            middle: v(middle),
            haze: v(haze),
            air: v(air),
            lift,
            density: 0.0080,
            cover: 0.27,
        };
        let grey = |c: Vec3, k: f32| c.lerp(Vec3::splat(c.dot(vec3(0.2126, 0.7152, 0.0722))), k);
        match self.weather {
            Clear => {}
            Cloudy => {
                (c.cover, c.lux, c.lift) = (0.58, c.lux * 0.88, c.lift * 1.1);
            }
            Haze => {
                (c.cover, c.lux, c.lift, c.density) = (0.22, c.lux * 0.62, c.lift * 1.35, 0.021);
                c.middle = c.middle.lerp(c.haze, 0.55);
                c.zenith = c.zenith.lerp(c.haze, 0.22);
            }
            Storm => {
                // di notte le nuvole trattengono un po' di chiarore, o non si vedrebbe chi arriva
                let (dim, sun, lift) = if self.hour == Night { (2.1, 0.55, 1.6) } else { (0.46, 0.20, 1.15) };
                (c.cover, c.lux, c.lift, c.density) = (0.80, c.lux * sun, c.lift * lift, 0.0135);
                c.sun = grey(c.sun, 0.35);
                c.haze = grey(c.haze, 0.45) * dim * vec3(0.92, 1.0, 1.02);
                c.middle = grey(c.middle, 0.5) * dim;
                c.zenith = grey(c.zenith, 0.5) * dim;
                c.air = grey(c.air, 0.45);
            }
        }
        c
    }
    /// Colore della foschia guardando verso il sole.
    pub fn glare(&self) -> Vec3 {
        let c = self.cast();
        // Bevy la moltiplica per la forza del sole: basta pochissimo
        c.haze.lerp(c.sun, 0.45) * if self.weather == Storm { 0.0 } else { 0.035 }
    }
    /// La nuvola madre: da che parte sta. Mai proprio davanti al sole, né dalla parte opposta.
    pub fn mother(&self) -> f32 {
        let side = if hash3(IVec3::new(self.seed as i32, 9, 2), 3) < 0.5 { 1.0 } else { -1.0 };
        self.turn(1) + side * (1.15 + 0.12 * self.turn(4))
    }
    /// I numeri per gli shader; `style` è lo stile del cielo.
    fn dome(&self) -> Dome {
        let c = self.cast();
        let m = self.mother();
        let night = (self.hour == Night) as u32 as f32;
        Dome {
            haze: c.haze.extend(DAY as f32),
            sun: c.to.extend(night),
            beam: (c.sun * (c.lux / 11_500.0).powf(0.8)).extend(if self.weather == Storm { 0.0 } else { 1.0 }),
            zenith: c.zenith.extend(night * if self.weather == Clear { 1.0 } else { 0.6 }),
            middle: c.middle.extend((self.weather == Storm) as u32 as f32),
            shade: (c.middle.lerp(c.zenith, 0.3).lerp(c.haze, 0.35) * 0.95).extend(c.cover),
            mother: vec4(m.cos(), 0.0, m.sin(), 9_500.0),
            live: vec4(1.0, 0.0, 0.0, (self.seed % 997) as f32),
        }
    }
}

/// Numero di stile che `sky.wesl` riconosce come cielo di giornata.
pub const DAY: usize = 8;
#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct Dome {
    pub haze: Vec4,
    /// w 1 = luna.
    pub sun: Vec4,
    /// Luce sulle nuvole; w quanto si vede il disco.
    pub beam: Vec4,
    /// w stelle.
    pub zenith: Vec4,
    /// w temporale.
    pub middle: Vec4,
    /// Luce delle nuvole in ombra; w quante sono.
    pub shade: Vec4,
    /// Verso la nuvola madre; w quanto è lontana.
    pub mother: Vec4,
    /// x vene, y giro della volta, z lampo, w numero.
    pub live: Vec4,
}

// ------------------------------------------------------------------ chi lo tiene

const WIDE: u32 = 4096;
const TALL: u32 = WIDE / 4;
const TILE: u32 = 64;
/// Riquadri in tutto.
const ALL: u32 = (WIDE / TILE) * (TALL / TILE);

#[derive(Resource)]
pub struct Skies {
    pub day: Day,
    /// Siamo all'aperto: il cielo si vede e comanda la luce.
    pub out: bool,
    veins: Option<Mutex<Receiver<Vec<u8>>>>,
    /// Chiesto da riga di comando con `--cielo`, per le prove: decine l'ora, unità il tempo.
    asked: Option<(Hour, Weather)>,
    clock: f32,
    /// Quanto si è al coperto, da 0 a 1, e da dove si guardava.
    roof: f32,
    was: Vec3,
}
/// Ciò che passa alla scheda video per dipingere le nuvole.
#[derive(Resource, ExtractResource, Clone)]
#[extract_app(RenderApp)]
pub struct Easel {
    dome: Dome,
    image: Handle<Image>,
    /// Cambia a ogni cielo nuovo.
    round: u32,
    /// Riquadri per fotogramma.
    pace: u32,
}

fn sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    })
}
fn veil(data: Vec<u8>) -> Image {
    let size = Extent3d { width: WIDE, height: TALL, depth_or_array_layers: 1 };
    let mut i =
        Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    i.sampler = sampler();
    i
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "clouds.wesl");
    app.add_plugins(ExtractResourcePlugin::<Easel>::default());
    let render = app.sub_app_mut(RenderApp);
    render.add_systems(RenderStartup, brush).add_systems(RenderGraph, paint.before(camera_driver));
}

/// Un velo di pioggia attorno a chi guarda.
#[derive(Component)]
pub struct Rain(f32);

pub fn setup(
    mut cmd: Commands,
    mut images: ResMut<Assets<Image>>,
    mut skies: ResMut<Assets<Sky>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut beams: ResMut<Assets<Beam>>,
) {
    // tre veli a distanze diverse: i vicini hanno righe larghe e rade
    for (r, cols, glow) in [(1.6, 46.0, 0.07), (4.0, 120.0, 0.065), (9.0, 250.0, 0.06)] {
        cmd.spawn((
            Rain(r),
            Mesh3d(meshes.add(Cylinder::new(r, r * 5.0).mesh().without_caps().resolution(48))),
            MeshMaterial3d(beams.add(Beam { color: vec4(0.75 * glow, 0.88 * glow, glow, cols) })),
            NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
            Visibility::Hidden,
            Transform::default(),
        ));
    }
    let mut image = Image::new_target_texture(WIDE, TALL, TextureFormat::Rgba16Float, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.texture_descriptor.usage |= TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    image.sampler = sampler();
    let clouds = images.add(image);
    for (_, s) in skies.iter_mut() {
        s.clouds = clouds.clone();
    }
    let a: Vec<String> = std::env::args().collect();
    let n: Option<usize> = a.iter().position(|x| x == "--cielo").and_then(|i| a.get(i + 1)?.parse().ok());
    let asked = n.map(|n| (HOURS[(n / 10).min(4)].0, WEATHERS[(n % 10).min(3)].0));
    // un numero impossibile: il primo giro lo cambia di sicuro
    let day = Day { seed: u32::MAX, ..Day::plain() };
    cmd.insert_resource(Skies { day, out: false, veins: None, asked, clock: 0.0, roof: 0.0, was: Vec3::ZERO });
    cmd.insert_resource(Easel { dome: default(), image: clouds, round: 0, pace: 1 });
}

/// Sceglie il cielo del prossimo mondo appena si sa quale sarà, e lo prepara.
pub fn run(
    flow: Res<Flow>,
    view: Res<View>,
    time: Res<Time>,
    mut now: ResMut<Skies>,
    mut easel: ResMut<Easel>,
    mut skies: ResMut<Assets<Sky>>,
    mut images: ResMut<Assets<Image>>,
    mut style: ResMut<Style>,
) {
    let plain = flow.range || prova::old();
    let mut want = if plain { Day::plain() } else { Day::roll(flow.zone.seed) };
    if let Some((hour, weather)) = now.asked {
        want = Day { hour, weather, ..want };
    }
    // su una scheda lenta un riquadro per volta, così il deposito resta fluido; mentre si cade si può correre
    easel.pace = match (prova::running(), flow.stage, time.delta_secs() < 0.0175) {
        (true, ..) => ALL,
        (_, Stage::Drop, _) => 12,
        (.., fast) => 1 + 3 * fast as u32,
    };
    if want != now.day {
        now.day = want;
        now.clock = 0.0;
        easel.dome = want.dome();
        easel.round += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || _ = tx.send(Net::sprout(&want)));
        now.veins = Some(Mutex::new(rx));
        // il cielo finto delle prove deve esserci dal primo fotogramma
        style.set_changed();
    }
    let got = now.veins.as_ref().and_then(|rx| {
        let rx = rx.lock().unwrap();
        if prova::running() { rx.recv().ok() } else { rx.try_recv().ok() }
    });
    if let Some(data) = got {
        now.veins = None;
        let h = images.add(veil(data));
        for (_, s) in skies.iter_mut() {
            s.veins = h.clone();
        }
    }
    let out = view.sim.fence.is_none();
    if out != now.out {
        now.out = out;
        style.set_changed();
    }
    if out {
        now.clock += time.delta_secs();
        let flash = now.flash();
        for (_, s) in skies.iter_mut() {
            if s.dome.haze.w as usize == DAY {
                (s.dome.live.y, s.dome.live.z) = (now.clock * 0.00035, flash);
            }
        }
    }
}
/// Sotto una volta la luce del cielo non arriva e la foschia non è azzurra: si guarda in su e si cambia aria.
pub fn shelter(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut now: ResMut<Skies>,
    cam: Single<(&mut DistanceFog, &mut EnvironmentMapLight), With<Cam>>,
    mut halo: Single<&mut PointLight, With<Halo>>,
    mut rain: Query<(&Rain, &mut Transform, &mut Visibility)>,
) {
    let eye = look.eye();
    for (r, mut t, mut v) in &mut rain {
        t.translation = eye;
        // sotto una volta piove solo fuori: resta il velo più lontano
        let on = now.out && now.day.weather == Storm && (now.roof < 0.5 || r.0 > 8.0 && now.roof < 0.95);
        v.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    }
    if !now.out {
        return;
    }
    let jump = eye.distance(now.was) > 6.0;
    now.was = eye;
    // un raggio per fotogramma, ogni volta in un verso diverso; dopo un salto tutti insieme
    let n = if jump { 16 } else { 1 };
    let hit = (0..n)
        .filter(|k| {
            let a = (now.clock * 60.0 + *k as f32) * 2.4;
            let d = vec3(a.cos() * 0.45, 1.0, a.sin() * 0.45).normalize();
            view.sim.raycast(eye, d, 26.0).0 < 25.9
        })
        .count() as f32
        / n as f32;
    let k = if jump { 1.0 } else { 1.0 - (-time.delta_secs() * 2.2).exp() };
    now.roof += (hit - now.roof) * k;
    let (c, k) = (now.day.cast(), now.roof);
    let rgb = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
    let (mut fog, mut air) = cam.into_inner();
    fog.color = rgb(c.haze.lerp(c.haze * 0.06 + vec3(0.050, 0.018, 0.017), k * 0.92));
    fog.directional_light_color = rgb(now.day.glare() * (1.0 - k));
    fog.falloff = FogFalloff::ExponentialSquared { density: c.density + (0.017 - c.density).max(0.0) * k };
    air.intensity = c.lift * (1.0 - 0.45 * k) + 5000.0 * now.flash() * (1.0 - 0.8 * k);
    // al sole la lampada di chi gioca non si nota: serve di notte e sotto le volte
    halo.intensity = if now.day.dark() { 420_000.0 } else { 60_000.0 + 300_000.0 * k };
}
impl Skies {
    /// Il lampo di adesso: due colpi vicini ogni tanto, solo col temporale.
    pub fn flash(&self) -> f32 {
        if self.day.weather != Storm {
            return 0.0;
        }
        const EVERY: f32 = 9.0;
        let k = (self.clock / EVERY).floor();
        let h = |s| hash3(IVec3::new(k as i32, self.day.seed as i32, 3), s);
        let t = self.clock - k * EVERY - 6.0 * h(1);
        let hit = |t: f32| if t < 0.0 { 0.0 } else { (-t * 11.0).exp() };
        hit(t) * 0.7 + hit(t - 0.16 - 0.1 * h(2))
    }
    pub fn dome(&self) -> Dome {
        self.day.dome()
    }
}

/// Come la passata finale tratta la luce del giorno.
pub fn finish(day: &Day, ink: Vec4) -> Finish {
    let night = day.hour == Night;
    Finish {
        ink,
        low: if night { vec4(0.90, 0.98, 1.12, 1.06) } else { vec4(0.94, 0.99, 1.08, 1.06) },
        high: vec4(1.03, 1.0, 0.95, if day.weather == Storm { 0.92 } else { 1.0 }),
        dial: vec4(0.0, if night { 0.32 } else { 0.20 }, 0.05, 7.0),
        ..default()
    }
}

// ------------------------------------------------------------------ le nuvole, sulla scheda video

#[derive(Resource)]
struct Brush {
    layout: BindGroupLayoutDescriptor,
    pipe: CachedComputePipelineId,
}
fn brush(mut cmd: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "nuvole",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
                uniform_buffer::<Dome>(false),
                uniform_buffer::<UVec4>(false),
            ),
        ),
    );
    let pipe = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("nuvole".into()),
        layout: vec![layout.clone()],
        shader: assets.load("embedded://purgers/view/clouds.wesl"),
        entry_point: Some(Cow::from("paint")),
        ..default()
    });
    cmd.insert_resource(Brush { layout, pipe });
}
#[allow(clippy::too_many_arguments)]
fn paint(
    mut ctx: RenderContext,
    easel: Option<Res<Easel>>,
    brush: Option<Res<Brush>>,
    cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut at: Local<(u32, u32)>,
) {
    let (Some(easel), Some(brush)) = (easel, brush) else { return };
    if easel.round != at.0 {
        *at = (easel.round, 0);
    }
    if easel.round == 0 || at.1 >= ALL {
        return;
    }
    let (Some(pipe), Some(image)) = (cache.get_compute_pipeline(brush.pipe), images.get(&easel.image)) else {
        return;
    };
    let mut dome = UniformBuffer::from(easel.dome);
    dome.write_buffer(&device, &queue);
    for _ in 0..easel.pace.min(ALL - at.1) {
        let n = WIDE / TILE;
        let mut spot = UniformBuffer::from(uvec4(at.1 % n * TILE, at.1 / n * TILE, WIDE, TALL));
        spot.write_buffer(&device, &queue);
        let group = device.create_bind_group(
            None,
            &cache.get_bind_group_layout(&brush.layout),
            &BindGroupEntries::sequential((&image.texture_view, &dome, &spot)),
        );
        let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor::default());
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(pipe);
        pass.dispatch_workgroups(TILE / 8, TILE / 8, 1);
        drop(pass);
        at.1 += 1;
    }
}

// ------------------------------------------------------------------ le vene, sul processore

fn way(a: f32, h: f32) -> Vec3 {
    vec3(a.cos() * h.cos(), h.sin(), a.sin() * h.cos())
}
fn noise(p: Vec2, s: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (3.0 - 2.0 * f);
    let e = |x: i32, y: i32| hash3(IVec3::new(i.x as i32 + x, i.y as i32 + y, 0), s);
    let a = e(0, 0) + (e(1, 0) - e(0, 0)) * f.x;
    let b = e(0, 1) + (e(1, 1) - e(0, 1)) * f.x;
    a + (b - a) * f.y
}
/// La rete sulla volta, stesa come un foglio: gradi in orizzontale, altezza in verticale.
struct Net {
    /// Quanto sporge la vena, in radianti, e l'alone largo attorno.
    rise: Vec<f32>,
    halo: Vec<f32>,
    seed: u32,
}
impl Net {
    fn sprout(day: &Day) -> Vec<u8> {
        let n = (WIDE * TALL) as usize;
        let mut net = Net { rise: vec![0.0; n], halo: vec![0.0; n], seed: day.seed.wrapping_mul(7919) };
        // il grosso esce dalla nuvola madre; altrove spuntano nodi più piccoli, che nessun lato sia pulito
        let m = day.mother();
        let mut roots = vec![(way(m, 0.50), 0.20, 24, 0.0125)];
        for k in 0..5 {
            let h = |s| hash3(IVec3::new(k, day.seed as i32, 77), s);
            let a = m + TAU * (k as f32 + 0.75 + 0.5 * h(1)) / 6.0;
            roots.push((way(a, 0.42 + 0.55 * h(2)), 0.012, 6 + (h(3) * 4.0) as i32, 0.0060 + 0.004 * h(4)));
        }
        for (k, (at, ring, n, thick)) in roots.into_iter().enumerate() {
            let x = Vec3::Y.cross(at).normalize();
            let y = at.cross(x);
            for i in 0..n {
                let h = |s| hash3(IVec3::new(i, k as i32, day.seed as i32), s);
                let a = TAU * (i as f32 + 0.7 * h(5)) / n as f32;
                let out = x * a.cos() + y * a.sin();
                let p = (at + out * ring).normalize();
                net.grow(p, (out - p * out.dot(p)).normalize(), thick * (0.35 + 0.65 * h(6)), k as i32 * 1000 + i * 17, 0);
            }
        }
        net.pack()
    }
    fn stamp(&mut self, d: Vec3, r: f32) {
        let px = WIDE as f32 / TAU;
        let h = d.y.clamp(-1.0, 1.0).asin();
        let far = r * 4.0;
        let slim = h.cos().max(0.02);
        let (cx, cy) = ((d.z.atan2(d.x) / TAU + 0.5) * WIDE as f32, (1.0 - h / FRAC_PI_2) * TALL as f32);
        let (rx, ry) = (((far / slim * px).ceil() as i32).min(WIDE as i32 / 2), (far * px).ceil() as i32);
        for y in (cy as i32 - ry).max(0)..(cy as i32 + ry + 1).min(TALL as i32) {
            let dy = (y as f32 + 0.5 - cy) / px;
            for x in cx as i32 - rx..=cx as i32 + rx {
                let dx = (x as f32 + 0.5 - cx) / px * slim;
                let q = dx.hypot(dy);
                if q > far {
                    continue;
                }
                let i = (y * WIDE as i32 + x.rem_euclid(WIDE as i32)) as usize;
                let e = q / r;
                if e < 1.0 {
                    self.rise[i] = self.rise[i].max(r * (1.0 - e * e).sqrt());
                }
                self.halo[i] = self.halo[i].max((1.0 - q / far).powi(2) * (r / 0.010).min(1.0));
            }
        }
    }
    /// Un ramo che serpeggia, si assottiglia e si divide.
    fn grow(&mut self, mut p: Vec3, mut t: Vec3, mut r: f32, id: i32, depth: i32) {
        let (mut k, mut since) = (0, 0.0);
        while r > 0.0009 && p.y > -0.02 {
            self.stamp(p, r);
            let go = (r * 0.55).clamp(0.0009, 0.004);
            let s = self.seed;
            let bend = noise(vec2(k as f32 * go * 26.0, id as f32 * 3.7), s) - 0.5;
            let kink = noise(vec2(k as f32 * go * 95.0, id as f32 * 3.7), s + 1) - 0.5;
            t = (t + p.cross(t) * ((bend * 20.0 + kink * 26.0) * go)).normalize();
            p = (p + t * go).normalize();
            t = (t - p * t.dot(p)).normalize();
            since += go;
            r *= 1.0 - go * (1.5 + 0.9 * depth as f32);
            let h = |n| hash3(IVec3::new(id, k, 3), s + n);
            if depth < 5 && since > 0.05 + 0.10 * hash3(IVec3::new(id, k / 7, 9), s) {
                since = 0.0;
                let turn = if h(5) < 0.5 { 1.0 } else { -1.0 } * (0.45 + 0.6 * h(6));
                let out = (t * f32::cos(turn) + p.cross(t) * f32::sin(turn)).normalize();
                self.grow(p, out, r * (0.50 + 0.28 * h(7)), id.wrapping_mul(31).wrapping_add(k), depth + 1);
                r *= 0.90;
            }
            k += 1;
        }
    }
    /// Sporgenza, alone e pendenza della vena, un byte l'uno.
    fn pack(&self) -> Vec<u8> {
        let (w, h) = (WIDE as i32, TALL as i32);
        let at = |x: i32, y: i32| self.rise[(y.clamp(0, h - 1) * w + x.rem_euclid(w)) as usize];
        let px = TAU / WIDE as f32;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let slim = ((1.0 - (y as f32 + 0.5) / h as f32) * FRAC_PI_2).cos().max(0.05);
            for x in 0..w {
                let i = (y * w + x) as usize;
                if self.halo[i] == 0.0 {
                    out.extend([0, 0, 127, 127]);
                    continue;
                }
                let gx = (at(x + 1, y) - at(x - 1, y)) / (2.0 * px * slim);
                let gy = (at(x, y - 1) - at(x, y + 1)) / (2.0 * px);
                // la radice tiene leggibili anche i capillari
                out.extend([
                    byte((self.rise[i] / 0.016).sqrt()),
                    byte(self.halo[i]),
                    byte(gx * 0.33 + 0.5),
                    byte(gy * 0.33 + 0.5),
                ]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cielo_ogni_zona_il_suo() {
        let days: Vec<Day> = (0..400).map(Day::roll).collect();
        for (h, _) in HOURS {
            for (w, _) in WEATHERS {
                assert!(days.iter().any(|d| d.hour == h && d.weather == w), "{h:?} {w:?} non capita mai");
            }
        }
        let clear = days.iter().filter(|d| d.weather == Clear).count();
        assert!((120..220).contains(&clear), "sereni {clear} su 400");
        for d in &days {
            let c = d.cast();
            assert!(c.to.y > 0.1 && (c.to.length() - 1.0).abs() < 1e-3, "sole sotto terra: {d:?}");
            // la nuvola madre non sta mai davanti al sole
            let m = vec3(d.mother().cos(), 0.0, d.mother().sin());
            assert!(m.dot(c.to.with_y(0.0).normalize()) < 0.45, "la madre copre il sole: {d:?}");
        }
    }

    #[test]
    fn cielo_vene_da_ogni_parte() {
        let t = std::time::Instant::now();
        let net = Net::sprout(&Day::roll(3));
        println!("VENE in {:.2} s", t.elapsed().as_secs_f32());
        let (w, h) = (WIDE as usize, TALL as usize);
        assert_eq!(net.len(), w * h * 4);
        // otto spicchi di cielo: in nessuno manca la corruzione, e nessuno ne è coperto
        for k in 0..8 {
            let on = (0..h * w).filter(|i| i % w / (w / 8) == k && net[i * 4] > 40).count() as f32;
            let part = on / (w * h / 8) as f32;
            assert!((0.002..0.40).contains(&part), "spicchio {k}: {part}");
        }
    }
}
