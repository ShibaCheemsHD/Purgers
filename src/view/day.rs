//! Il cielo di ogni zona: ora del giorno, tempo che fa, e da lì sole, ombre, foschia, nuvole e luce di tutto.
//! Ogni zona ha il suo, tirato dal suo numero, ma nessuno è pulito: sono giornate d'estate andate a male, afose e piene
//! di nebbia, mai azzurre. Le nuvole sono vere, col loro spessore, e costano troppo per rifarle a
//! ogni fotogramma: la scheda video le dipinge una volta sola in `clouds.wesl`, un riquadro alla volta mentre si sta
//! nel deposito. Il marcio viene dai nidi: ognuno fuma, e il suo fumo si vede da lontano finché non è purificato.
//! `sky.wesl` mette insieme tutto.
use super::flow::{Flow, Stage};
use super::skin::{Beam, Sky};
use super::style::{Finish, Halo, Style};
use super::{Cam, Look, View, prova};
use crate::sim::shift::Zone;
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
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub use crate::sim::clime::{Hour, Weather};
use crate::sim::clime::{self, Air, Clime};
use Hour::*;
use Weather::*;

/// Il cielo di una zona.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day {
    pub hour: Hour,
    pub weather: Weather,
    /// Da che parte sta il sole, in radianti.
    pub(super) way: f32,
    pub(super) seed: u32,
    /// A che punto della giornata: ogni tappa ha nuvole sue.
    pub(super) page: u32,
}
/// Luci e colori che ne escono; tutti lineari.
#[derive(Clone, Copy, Debug)]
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

impl Day {
    pub fn roll(seed: u32) -> Day {
        let (hour, weather) = clime::first(seed);
        Day { hour, weather, way: hash3(IVec3::new(seed as i32, 9, 2), 1) * TAU, seed, page: 0 }
    }
    /// Il cielo di una zona: chi atterra guarda verso il montacarichi, e il sole marcio lo vede subito, un po' di lato.
    pub fn over(zone: &Zone) -> Day {
        let day = Day::roll(zone.seed);
        let side = if day.turn(1) < TAU * 0.5 { 1.0 } else { -1.0 };
        Day { way: (zone.lift - zone.land).to_angle() + 0.5 * side, ..day }
    }
    /// Il campo prova ha sempre la stessa luce: serve a confrontare.
    pub fn plain() -> Day {
        Day { hour: Noon, weather: Clear, way: 0.6, seed: 7, page: 0 }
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
    fn turn(&self, s: u32) -> f32 {
        hash3(IVec3::new(self.seed as i32, 9, 2), s) * TAU
    }
    pub fn cast(&self) -> Cast {
        // il sole marcio è il protagonista: sta basso, dove lo si vede. Altezza, forza, colore del sole; zenit, mezzo cielo, orizzonte; luce d'ombra e quanta
        let (high, lux, sun, zenith, middle, haze, air, lift) = match self.hour {
            Dawn => (18.0f32, 10_500.0, [1.0, 0.64, 0.42], [0.34, 0.22, 0.20], [0.76, 0.44, 0.33], [0.98, 0.64, 0.46], [0.62, 0.49, 0.50], 1600.0),
            Morning => (27.0, 12_500.0, [1.0, 0.92, 0.70], [0.33, 0.42, 0.24], [0.66, 0.72, 0.44], [0.90, 0.90, 0.64], [0.56, 0.60, 0.50], 1650.0),
            Noon => (29.0, 14_500.0, [1.0, 0.89, 0.60], [0.48, 0.39, 0.13], [0.94, 0.73, 0.30], [1.06, 0.89, 0.53], [0.62, 0.58, 0.46], 1700.0),
            Sunset => (18.0, 12_000.0, [1.0, 0.46, 0.17], [0.20, 0.060, 0.055], [0.66, 0.20, 0.075], [0.98, 0.40, 0.14], [0.56, 0.36, 0.42], 1700.0),
            Night => (27.0, 3_400.0, [0.74, 0.84, 0.58], [0.007, 0.011, 0.008], [0.026, 0.033, 0.016], [0.076, 0.088, 0.040], [0.38, 0.46, 0.40], 1500.0),
        };
        let v = Vec3::from_array;
        let (a, h) = (self.way, high.to_radians());
        let mut c = Cast {
            to: vec3(a.cos() * h.cos(), h.sin(), a.sin() * h.cos()),
            lux,
            sun: v(sun),
            zenith: v(zenith),
            middle: v(middle),
            haze: v(haze),
            air: v(air),
            lift,
            density: 0.0200,
            cover: 0.27,
        };
        let grey = |c: Vec3, k: f32| c.lerp(Vec3::splat(c.dot(vec3(0.2126, 0.7152, 0.0722))), k);
        match self.weather {
            Clear => {}
            Cloudy => {
                (c.cover, c.lux, c.lift, c.density) = (0.58, c.lux * 0.88, c.lift * 1.1, 0.0225);
            }
            Haze => {
                (c.cover, c.lux, c.lift, c.density) = (0.22, c.lux * 0.62, c.lift * 1.35, 0.034);
                c.middle = c.middle.lerp(c.haze, 0.55);
                c.zenith = c.zenith.lerp(c.haze, 0.22);
            }
            Storm => {
                // di notte le nuvole trattengono un po' di chiarore, o non si vedrebbe chi arriva
                let (dim, sun, lift) = if self.hour == Night { (2.1, 0.55, 1.6) } else { (0.46, 0.20, 1.15) };
                (c.cover, c.lux, c.lift, c.density) = (0.80, c.lux * sun, c.lift * lift, 0.0260);
                c.sun = grey(c.sun, 0.35);
                c.haze = grey(c.haze, 0.45) * dim * vec3(1.02, 1.0, 0.86);
                c.middle = grey(c.middle, 0.5) * dim;
                c.zenith = grey(c.zenith, 0.5) * dim;
                c.air = grey(c.air, 0.45);
            }
        }
        super::studio::sun(&mut c, self.hour, self.weather);
        if crate::sim::model::real() >= 2 && self.hour != Night {
            // coi colori naturali il cielo e la foschia danno la tinta a tutto: smorti loro, smorto il resto. Di notte no: il
            // verde della luna diventerebbe acido
            for v in [&mut c.haze, &mut c.middle, &mut c.zenith] {
                *v = grey(*v, -0.35).max(Vec3::ZERO);
            }
        }
        c
    }
    /// I numeri per gli shader; `style` è lo stile del cielo.
    fn dome(&self) -> Dome {
        let c = self.cast();
        let night = (self.hour == Night) as u32 as f32;
        Dome {
            haze: c.haze.extend(DAY as f32),
            sun: c.to.extend(night),
            beam: (c.sun * (c.lux / 11_500.0).powf(0.8)).extend(if self.weather == Storm { 0.0 } else { 1.0 }),
            zenith: c.zenith.extend(night * if self.weather == Clear { 1.0 } else { 0.6 }),
            middle: c.middle.extend((self.weather == Storm) as u32 as f32),
            shade: (c.middle.lerp(c.zenith, 0.3).lerp(c.haze, 0.35) * 0.95).extend(c.cover),
            nests: [Vec4::ZERO; 8],
            live: vec4((crate::sim::model::real() >= 2) as u32 as f32, 0.0, 0.0, ((self.seed + 131 * self.page) % 997) as f32),
            turn: vec4(0.0, thick(self.weather), 0.0, 0.0),
            // gli stessi numeri che `studio::feed` dà alla passata finale
            low: (c.sun * if self.hour == Night { 0.25 } else { 1.0 }).extend(super::studio::on('l') as u8 as f32),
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
    /// Dove sono i nidi e, dal quinto in poi, i posti che bruciano; w quanto fumano.
    pub nests: [Vec4; 8],
    /// x 1 = bordi sfumati (campione realista), y giro della volta, z lampo, w numero.
    pub live: Vec4,
    /// x quanto si vede il secondo foglio di nuvole, y quanto è densa l'aria davanti alle montagne.
    pub turn: Vec4,
    /// Foschia bassa all'orizzonte: colore verso il sole, w quanta.
    pub low: Vec4,
}
fn thick(w: Weather) -> f32 {
    match w {
        Clear => 0.0,
        Cloudy => 0.3,
        Haze => 1.0,
        Storm => 0.7,
    }
}
/// Il cielo di adesso: due tappe e quanto si è già passati dall'una all'altra.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mix {
    pub from: Day,
    pub to: Day,
    pub k: f32,
}
impl Mix {
    /// Il sole marcio va sotto e la luna si alza al suo posto: mai tutti e due, e in mezzo c'è solo il chiarore del cielo.
    fn swap(&self) -> bool {
        (self.from.hour == Night) != (self.to.hour == Night)
    }
    fn blend(&self, f: impl Fn(Day) -> f32) -> f32 {
        let (a, b) = (f(self.from), f(self.to));
        a + (b - a) * self.k
    }
    /// 0 di giorno, 1 di notte.
    pub fn night(&self) -> f32 {
        self.blend(|d| (d.hour == Night) as u8 as f32)
    }
    /// Chi c'è in cielo adesso, il sole o la luna.
    pub fn moon(&self) -> bool {
        (if self.k < 0.5 { self.from } else { self.to }).hour == Night
    }
    pub fn storm(&self) -> f32 {
        self.blend(|d| (d.weather == Storm) as u8 as f32)
    }
    pub fn over(&self, f: impl Fn(Weather) -> f32) -> f32 {
        self.blend(|d| f(d.weather))
    }
    pub fn cast(&self) -> Cast {
        let (a, b, k) = (self.from.cast(), self.to.cast(), self.k);
        if k == 0.0 {
            return a;
        }
        let v = |f: fn(&Cast) -> Vec3| f(&a).lerp(f(&b), k);
        let x = |f: fn(&Cast) -> f32| f(&a) + (f(&b) - f(&a)) * k;
        let mut c = Cast {
            to: v(|c| c.to).normalize(),
            lux: x(|c| c.lux),
            sun: v(|c| c.sun),
            zenith: v(|c| c.zenith),
            middle: v(|c| c.middle),
            haze: v(|c| c.haze),
            air: v(|c| c.air),
            lift: x(|c| c.lift),
            density: x(|c| c.density),
            cover: x(|c| c.cover),
        };
        if self.swap() {
            let (own, t) = if k < 0.5 { (&a, k * 2.0) } else { (&b, 2.0 - k * 2.0) };
            // scende piano e finisce sei gradi sotto l'orizzonte; la luce se ne va prima di lui
            let high = own.to.y.asin() * (1.0 - t) - 0.105 * t;
            let flat = own.to.with_y(0.0).normalize();
            c.to = flat * high.cos() + Vec3::Y * high.sin();
            c.sun = own.sun;
            c.lux = own.lux * ((high + 0.02) / 0.16).clamp(0.0, 1.0);
            // crepuscolo: senza sole né luna resta il chiarore del cielo, e la terra non diventa nera
            c.lift *= 1.0 + 5.2 * k * (1.0 - k);
        }
        c
    }
    /// Colore della foschia guardando verso il sole.
    pub fn glare(&self) -> Vec3 {
        let c = self.cast();
        // Bevy la moltiplica per la forza del sole: basta pochissimo
        c.haze.lerp(c.sun, 0.45) * 0.035 * (1.0 - self.storm())
    }
    fn dome(&self) -> Dome {
        let (a, b, k) = (self.from.dome(), self.to.dome(), self.k);
        let l = |f: fn(&Dome) -> Vec4| f(&a).lerp(f(&b), k);
        let c = self.cast();
        // il disco sbiadisce mentre tocca l'orizzonte, e la luna nasce dallo stesso punto
        let edge = if self.swap() { ((c.to.y + 0.09) / 0.14).clamp(0.0, 1.0) } else { 1.0 };
        Dome {
            haze: c.haze.extend(DAY as f32),
            sun: c.to.extend(self.moon() as u8 as f32),
            beam: (c.sun * (c.lux / 11_500.0).powf(0.8)).extend(l(|d| d.beam).w * edge),
            zenith: l(|d| d.zenith),
            middle: l(|d| d.middle),
            shade: l(|d| d.shade),
            nests: a.nests,
            live: a.live,
            turn: l(|d| d.turn),
            low: l(|d| d.low),
        }
    }
}

// ------------------------------------------------------------------ chi lo tiene

const WIDE: u32 = 4096;
const TALL: u32 = WIDE / 4;
const TILE: u32 = 64;
/// L'ultimo cielo finito di dipingere: lo scrive chi disegna.
static DONE: AtomicU32 = AtomicU32::new(0);
/// Riquadri in tutto.
const ALL: u32 = (WIDE / TILE) * (TALL / TILE);

#[derive(Resource)]
pub struct Skies {
    pub now: Mix,
    /// Quanto piove adesso, il lampo, e il cielo com'era l'ultima volta che si è rivestito il mondo.
    pub air: Air,
    shine: f32,
    /// Quanto è bagnata la terra: si inzuppa e si asciuga più piano della pioggia.
    wet: f32,
    worn: (Mix, f32, f32),
    rest: f32,
    /// Di che tappa sono i due fogli di nuvole, e su quale si sta dipingendo.
    sheets: [Option<Day>; 2],
    nests: [Vec4; 8],
    /// Siamo all'aperto: il cielo si vede e comanda la luce.
    pub out: bool,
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
    spare: Handle<Image>,
    /// Su quale dei due fogli.
    page: usize,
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

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "clouds.wesl");
    app.add_plugins(ExtractResourcePlugin::<Easel>::default());
    let render = app.sub_app_mut(RenderApp);
    render.add_systems(RenderStartup, brush).add_systems(RenderGraph, paint.before(camera_driver));
}

/// Un velo di pioggia attorno a chi guarda.
#[derive(Component)]
pub struct Rain(f32, bool, f32);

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
            Rain(r, true, glow),
            Mesh3d(meshes.add(Cylinder::new(r, r * 5.0).mesh().without_caps().resolution(48))),
            MeshMaterial3d(beams.add(Beam { color: vec4(0.75 * glow, 0.88 * glow, glow, cols) })),
            NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
            Visibility::Hidden,
            Transform::default(),
        ));
    }
    // e tre di moscerini e cenere, che ci sono quando non piove
    for (r, cols, big) in [(2.2, 26.0, 0.010), (5.0, 60.0, 0.016), (11.0, 110.0, 0.026)] {
        cmd.spawn((
            Rain(r, false, 0.0),
            Mesh3d(meshes.add(Cylinder::new(r, r * 4.0).mesh().without_caps().resolution(48))),
            MeshMaterial3d(beams.add(Beam { color: vec4(r, big, 0.0, -cols) })),
            NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
            Visibility::Hidden,
            Transform::default(),
        ));
    }
    let mut paper = || {
    let mut image = Image::new_target_texture(WIDE, TALL, TextureFormat::Rgba16Float, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.texture_descriptor.usage |= TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    image.sampler = sampler();
    images.add(image)
    };
    let (clouds, spare) = (paper(), paper());
    for (_, s) in skies.iter_mut() {
        (s.clouds, s.spare) = (clouds.clone(), spare.clone());
    }
    let now = Mix { from: Day::plain(), to: Day::plain(), k: 0.0 };
    cmd.insert_resource(Skies {
        now,
        air: Air::default(),
        shine: 0.0,
        wet: 0.0,
        worn: (now, -1.0, 0.0),
        rest: 0.0,
        sheets: [None; 2],
        nests: [Vec4::ZERO; 8],
        out: false,
        clock: 0.0,
        roof: 0.0,
        was: Vec3::ZERO,
    });
    cmd.insert_resource(Easel { dome: default(), image: clouds, spare, page: 0, round: 0, pace: 1 });
}

/// Sceglie il cielo del prossimo mondo appena si sa quale sarà, e lo prepara.
pub fn run(
    flow: Res<Flow>,
    view: Res<View>,
    time: Res<Time>,
    mut now: ResMut<Skies>,
    mut easel: ResMut<Easel>,
    mut skies: ResMut<Assets<Sky>>,
    mut style: ResMut<Style>,
) {
    let plain = flow.range || prova::old();
    let base = if plain { Day::plain() } else { Day::over(&flow.zone) };
    let air = match &view.sim.shift {
        _ if plain => Air { wind: view.sim.air.wind, ..Clime::still(0, Noon, Clear).at(0.0) },
        Some(s) if s.zone.seed == flow.zone.seed => view.sim.air,
        _ => Clime::over(flow.zone.seed).at(0.0),
    };
    // al primo passo della zona l'aria non è ancora stata calcolata
    let air = if view.sim.shift.is_some() && view.sim.tick == 0 { Clime::over(flow.zone.seed).at(0.0) } else { air };
    let page = |k: &clime::Key| {
        let n = view.sim.shift.as_ref().and_then(|s| s.clime.keys.iter().position(|x| std::ptr::eq(x, k) || x == k)).unwrap_or(0);
        Day { hour: k.hour, weather: k.weather, page: n as u32, ..base }
    };
    let want = Mix { from: page(&air.from), to: page(&air.to), k: air.k };
    now.air = air;
    // su una scheda lenta un riquadro per volta, così il deposito resta fluido; mentre si cade si può correre
    easel.pace = match (prova::running(), flow.stage, time.delta_secs() < 0.0175) {
        (true, ..) => ALL,
        (_, Stage::Drop, _) => 12,
        (.., fast) => 1 + 3 * fast as u32,
    };
    if want.from.seed != now.now.from.seed {
        now.clock = 0.0;
    }
    // il foglio di adesso, e poi con calma quello della tappa che viene: quando comincia a cambiare è già pronto
    let done = DONE.load(Relaxed) == easel.round;
    let have = |d: Day, now: &Skies| now.sheets.iter().position(|s| *s == Some(d));
    let need = if have(want.from, &now).is_none() { Some((want.from, 0)) } else { (done && have(want.to, &now).is_none()).then(|| (want.to, 1 - have(want.from, &now).unwrap())) };
    if let Some((d, on)) = need {
        now.sheets[on] = Some(d);
        if now.sheets[1 - on] == Some(d) {
            now.sheets[1 - on] = None;
        }
        (easel.dome, easel.page) = (d.dome(), on);
        easel.round += 1;
        if on == 0 && d == want.from {
            // il cielo finto delle prove deve esserci dal primo fotogramma
            style.set_changed();
        }
    }
    now.now = want;
    let soak = if air.rain > now.wet { 18.0 } else { 70.0 };
    now.wet = if prova::running() { air.rain } else { now.wet + (air.rain - now.wet).clamp(-1.0, 1.0) * (time.delta_secs() / soak).min(1.0) };
    // la luce segue il cielo a piccoli passi: due al secondo mentre cambia, e nessuno quando è fermo
    now.rest += time.delta_secs();
    let (was, blow, wet) = now.worn;
    let moved = was != want || (blow - air.wind.length()).abs() > 0.03 || (wet - now.wet).abs() > 0.02;
    if moved && (now.rest > 0.5 || prova::running() || was.from.seed != want.from.seed) {
        now.worn = (want, air.wind.length(), now.wet);
        now.rest = 0.0;
        style.set_changed();
    }
    let out = view.sim.fence.is_none();
    if out != now.out {
        now.out = out;
        style.set_changed();
    }
    if out {
        now.clock += time.delta_secs();
        let t = view.sim.shift.as_ref().map_or(0.0, |s| s.time);
        // il lampo di un fulmine vero illumina di più quanto più è vicino
        let eye = view.sim.players[0].pos;
        let near = view.sim.bolts.iter().map(|b| strobe(t - b.t) * (1.0 - b.at.distance(eye) / 420.0).max(0.35)).fold(0.0, f32::max);
        let flash = (now.sheet() * 0.6).max(near * 1.25);
        now.shine = flash;
        let veil = now.now.dome();
        // quanto è pronto il foglio nuovo
        let next = now.sheets.iter().position(|s| *s == Some(want.to));
        let k = if done && next.is_some() { want.k } else { 0.0 };
        let second = if now.sheets[1] == Some(want.from) { 1.0 - k } else { k };
        for (to, n) in now.nests.iter_mut().zip(&view.sim.nests) {
            // purificato, il fumo si dirada in mezzo minuto
            *to = n.at.extend(n.pure.map_or(1.0, |t| (1.0 - t / 30.0).max(0.0)));
        }
        // dal quinto in poi i posti che bruciano: oltre 2 è il segno che il fumo è di legna, non di nido
        for (to, s) in now.nests[5..].iter_mut().zip(view.sim.shift.iter().flat_map(|s| &s.smokes)) {
            *to = s.1.extend(if s.2 > 0.0 { 2.0 + s.2 } else { 0.0 });
        }
        for (_, s) in skies.iter_mut() {
            if s.dome.haze.w as usize == DAY {
                s.dome = Dome { nests: now.nests, ..veil };
                (s.dome.live.y, s.dome.live.z) = (now.clock * 0.00035, flash);
                s.dome.turn.x = second;
                (s.dome.turn.z, s.dome.turn.w) = (air.wind.x, air.wind.y);
            }
        }
    }
}
/// Sotto una volta la luce del cielo non arriva e la foschia non è chiara: si guarda in su e si cambia aria.
pub fn shelter(
    view: Res<View>,
    look: Res<Look>,
    time: Res<Time>,
    mut now: ResMut<Skies>,
    cam: Single<(&mut DistanceFog, &mut EnvironmentMapLight), With<Cam>>,
    mut halo: Single<&mut PointLight, With<Halo>>,
    mut rain: Query<(&Rain, &MeshMaterial3d<Beam>, &mut Transform, &mut Visibility)>,
    mut beams: ResMut<Assets<Beam>>,
    mut fell: Local<f32>,
) {
    let eye = look.eye();
    // la pioggia si infittisce a poco a poco
    let soak = (*fell - now.air.rain).abs() > 0.015;
    if soak {
        *fell = now.air.rain;
    }
    for (r, m, mut t, mut v) in &mut rain {
        if soak && r.1 && let Some(mut b) = beams.get_mut(&m.0) {
            let glow = r.2 * now.air.rain;
            b.color = vec4(0.75 * glow, 0.88 * glow, glow, b.color.w);
        }
        t.translation = eye;
        // sotto una volta piove solo fuori: resta il velo più lontano
        let much = if r.1 { now.air.rain } else { 1.0 - 2.0 * now.air.rain };
        let on = now.out && much > 0.02 && (now.roof < 0.5 || r.0 > 8.0 && now.roof < 0.95);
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
    let (c, k) = (now.now.cast(), now.roof);
    let rgb = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
    let (mut fog, mut air) = cam.into_inner();
    fog.color = rgb(c.haze.lerp(c.haze * 0.06 + vec3(0.050, 0.018, 0.017), k * 0.92));
    fog.directional_light_color = rgb(now.now.glare() * 0.6 * (1.0 - k));
    fog.falloff = FogFalloff::ExponentialSquared { density: c.density + (0.017 - c.density) * k };
    air.intensity = c.lift * (1.0 - 0.45 * k) + 5000.0 * now.shine * (1.0 - 0.8 * k);
    // al sole la lampada di chi gioca non si nota: serve di notte e sotto le volte
    let day = 60_000.0 + 300_000.0 * k;
    halo.intensity = day + (420_000.0 - day) * now.now.night();
}
impl Skies {
    /// Quanto si è al coperto, da 0 a 1.
    pub fn under(&self) -> f32 {
        self.roof
    }
    /// Vento e bagnato come li vuole `skin.wesl`.
    pub fn weather(&self) -> Vec4 {
        let w = self.air.wind;
        let d = w.normalize_or(Vec2::X);
        vec4(w.length(), self.wet, d.x, d.y)
    }
    /// Di quanto è buio, 0..1.
    pub fn night(&self) -> f32 {
        self.now.night()
    }
    /// I lampi lontani dentro le nuvole: due colpi vicini ogni tanto, solo col temporale.
    fn sheet(&self) -> f32 {
        if self.air.rain < 0.05 {
            return 0.0;
        }
        const EVERY: f32 = 9.0;
        let k = (self.clock / EVERY).floor();
        let h = |s| hash3(IVec3::new(k as i32, self.now.from.seed as i32, 3), s);
        let t = self.clock - k * EVERY - 6.0 * h(1);
        (flick(t) * 0.7 + flick(t - 0.16 - 0.1 * h(2))) * self.air.rain
    }
    pub fn dome(&self) -> Dome {
        Dome { nests: self.nests, ..self.now.dome() }
    }
}
fn flick(t: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-t * 11.0).exp() }
}
/// Il lampo di un fulmine caduto da `t` secondi: tre colpi, l'ultimo più lungo.
pub fn strobe(t: f32) -> f32 {
    (flick(t) + 0.7 * flick(t - 0.09) + 0.9 * flick(t - 0.21)).min(1.0)
}

/// Come la passata finale tratta la luce del giorno.
pub fn finish(now: &Mix, ink: Vec4) -> Finish {
    let (n, s) = (now.night(), now.storm());
    Finish {
        ink,
        low: vec4(0.94, 0.99, 1.08, 1.06).lerp(vec4(0.90, 0.98, 1.12, 1.06), n),
        high: vec4(1.03, 1.0, 0.95, 1.0 - 0.08 * s),
        dial: vec4(0.0, 0.20 + 0.12 * n, 0.05, 7.0),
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
    let (Some(pipe), Some(image)) = (cache.get_compute_pipeline(brush.pipe), images.get([&easel.image, &easel.spare][easel.page])) else {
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
    if at.1 >= ALL {
        DONE.store(easel.round, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cielo_ogni_zona_il_suo() {
        let days: Vec<Day> = (0..1200).map(Day::roll).collect();
        for (h, _) in clime::HOURS {
            for (w, _) in clime::WEATHERS {
                assert!(days.iter().any(|d| d.hour == h && d.weather == w), "{h:?} {w:?} non capita mai");
            }
        }
        let clear = days.iter().filter(|d| d.weather == Clear).count();
        assert!((360..660).contains(&clear), "sereni {clear} su 1200");
        for d in &days {
            let c = d.cast();
            assert!(c.to.y > 0.1 && (c.to.length() - 1.0).abs() < 1e-3, "sole sotto terra: {d:?}");
        }
    }

    /// Marco non vuole cieli azzurri: in nessuna ora e con nessun tempo il blu può vincere.
    #[test]
    fn cielo_mai_azzurro() {
        for (d, (h, w)) in clime::HOURS.iter().flat_map(|h| clime::WEATHERS.map(|w| (h.0, w.0))).enumerate() {
            let c = Day { hour: h, weather: w, way: 0.0, seed: d as u32, page: 0 }.cast();
            for v in [c.zenith, c.middle, c.haze] {
                assert!(v.z <= v.x.max(v.y), "{h:?} {w:?}: {v}");
            }
        }
    }
}
