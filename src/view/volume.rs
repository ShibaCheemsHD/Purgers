//! Fumo, fuoco e polvere che hanno un volume: si illuminano dal lato del sole, bruciano da dentro, si posano a terra senza
//! tagliarsi, fanno ombra. `Air` li fa vivere, `volume.wesl` li disegna a metà dei punti fra le cose piene e quelle
//! trasparenti, così scintille e foglietti di `burst.rs` stanno al loro posto. Se non ce n'è nessuno non costa niente.
use super::burst::{Cloud, Paper, Sheet};
use super::day::Skies;
use super::opts::Opts;
use super::style::Finish;
use super::{Cam, Look};
use crate::sim::soil::Soil;
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_3d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

/// Quanti se ne disegnano insieme; gli stessi numeri sono in `volume.wesl`.
const SHOWN: usize = 24;
const LAMPS: usize = 6;
const WAVES: usize = 8;
/// Quanti ne vivono: oltre, il più consumato lascia il posto.
const ALIVE: usize = 40;

#[derive(ShaderType, Clone, Copy, Default)]
struct Body {
    at: Vec4,
    half: Vec4,
    root: Vec4,
    tone: Vec4,
    fire: Vec4,
    way: Vec4,
}
#[derive(ShaderType, Clone, Copy, Default)]
struct Lamp {
    at: Vec4,
    color: Vec4,
}
#[derive(ShaderType, Clone, Copy, Default)]
struct Wave {
    at: Vec4,
    how: Vec4,
}
/// Ciò che la scheda video sa del fumo; i campi sono spiegati in `volume.wesl`.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Default)]
#[extract_app(RenderApp)]
pub struct Smog {
    eye: Vec4,
    clip_from_world: Mat4,
    world_from_clip: Mat4,
    sun: Vec4,
    gold: Vec4,
    air: Vec4,
    haze: Vec4,
    many: Vec4,
    clock: Vec4,
    bodies: [Body; SHOWN],
    lamps: [Lamp; LAMPS],
    waves: [Wave; WAVES],
}

// ------------------------------------------------------------------ chi vive nell'aria

/// Le quattro forme che sa fare.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    /// Una palla di gobbe che rotola su sé stessa salendo; schiacciata è una nuvola di polvere.
    Ball { squash: Vec3 },
    /// Un'onda che corre raso terra: larga e alta quanto.
    Surge { wide: f32, high: f32 },
    /// Una colonna che sale da un punto: alta quanto, e quanto si piega in cima.
    Column { tall: f32, lean: Vec3, rise: f32 },
    /// Terra scagliata in su a punte che poi ricadono: velocità più alta, e quanto è stretto il ventaglio (0 = mezzo cielo).
    Jet { speed: f32, tight: f32 },
}
/// Una nuvola con un volume.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub form: Form,
    pub at: Vec3,
    pub vel: Vec3,
    /// Raggio alla nascita e alla fine, e quanto in fretta ci arriva (al secondo).
    pub size: (f32, f32),
    pub quick: f32,
    /// Di quanto si allarga ancora, piano, da lì alla fine.
    pub swell: f32,
    pub life: f32,
    /// Colore, e quanto è fitta: con 1 dal centro al bordo non si vede più attraverso.
    pub tone: Vec4,
    /// Quanto brucia, da 0 a 1, e in quanti secondi si spegne.
    pub heat: f32,
    pub cool: f32,
    /// Quanto ombra a terra il sole.
    pub shade: f32,
    /// Quanto aspetta prima di comparire.
    pub wait: f32,
    pub age: f32,
    pub seed: f32,
}
impl Puff {
    pub fn new(form: Form, at: Vec3, size: (f32, f32), life: f32, tone: Vec4) -> Puff {
        Puff {
            form,
            at,
            vel: Vec3::ZERO,
            size,
            quick: 5.0,
            swell: 0.0,
            life,
            tone,
            heat: 0.0,
            cool: 0.4,
            shade: 0.7,
            wait: 0.0,
            age: 0.0,
            seed: 0.0,
        }
    }
    fn radius(&self) -> f32 {
        let open = self.size.0 + (self.size.1 - self.size.0) * (1.0 - (-self.quick * self.age).exp());
        // aperta, si allarga ancora piano
        open * (1.0 + self.swell * self.age / self.life)
    }
    fn hot(&self) -> f32 {
        let h = self.heat * (-(self.age / self.cool).powf(1.4)).exp();
        if h < 0.03 { 0.0 } else { h }
    }
    /// Quanto è già svanito.
    fn worn(&self) -> f32 {
        // ha sagome piene e non può sbiadire: la polvere comincia subito a consumarsi
        let late = if self.heat == 0.0 { 1.0 } else { 1.6 };
        (self.age / self.life).clamp(0.0, 1.0).powf(late)
    }
    fn body(&self) -> Body {
        let (r, worn, hot) = (self.radius(), self.worn(), self.hot());
        // la stessa materia si dirada mentre si allarga
        let thin = 1.0 - 0.55 * worn;
        let shade = self.shade * (1.0 - worn);
        let made = |mid: Vec3, half: Vec3, kind: f32, roll: f32, dens: f32, way: Vec3| Body {
            at: mid.extend(r),
            half: half.extend(kind),
            root: self.at.extend(shade),
            tone: self.tone.truncate().extend(self.tone.w * dens * thin),
            fire: vec4(hot, worn, roll, self.seed),
            way: way.extend(self.age),
        };
        match self.form {
            Form::Ball { squash } => {
                // rotola finché sale, poi si ferma
                let roll = self.heat.max(0.25) * 3.2 * (1.0 - (-self.age * 1.1).exp());
                made(self.at, squash * r, 0.0, roll, 9.0 / r, squash)
            }
            Form::Surge { wide, high } => {
                let grow = 0.45 + 0.55 * (r / self.size.1);
                let (w, h) = (wide * grow, high * grow);
                let out = r + w;
                made(
                    self.at + Vec3::Y * h * 0.45,
                    vec3(out, h * 0.75, out),
                    1.0,
                    0.0,
                    5.0 / w.min(h * 2.0),
                    vec3(w, h, 0.0),
                )
            }
            Form::Column { tall, lean, rise } => {
                let h = tall * (1.0 - (-self.quick * self.age * 0.5).exp()).max(0.05);
                let bend = lean * (h / tall);
                let wide = self.size.1 * 1.25;
                let half = vec3(wide + bend.x.abs() * 0.5, h * 0.5, wide + bend.z.abs() * 0.5);
                made(
                    (self.at + bend.with_y(0.0) * 0.5).with_y(self.at.y + h * 0.5),
                    half,
                    2.0,
                    rise,
                    4.5 / self.size.1,
                    vec3(bend.x, self.size.1, bend.z),
                )
            }
            Form::Jet { speed, tight } => {
                let run = (1.0 - (-1.1 * self.age).exp()) / 1.1;
                let far = (speed * run).max(0.3);
                let wide = far * (1.0 - tight * tight).max(0.05).sqrt() + 0.1;
                // sotto terra non serve
                let top = far - 4.4 * self.age * self.age * 0.6;
                let half = vec3(wide, top.max(0.4) * 0.5 + 0.2, wide);
                let mut b = made(
                    self.at + Vec3::Y * (half.y - 0.2),
                    half,
                    3.0,
                    0.0,
                    3.2 / (0.5 + wide * 0.5),
                    vec3(speed, tight, 0.0),
                );
                b.at.w = wide * 0.6;
                b
            }
        }
    }
}
/// L'aria che si piega: un'onda d'urto, o il tremolio sopra il fuoco.
#[derive(Clone, Copy)]
struct Shock {
    at: Vec3,
    size: f32,
    life: f32,
    age: f32,
    force: f32,
    warm: bool,
}
#[derive(Default)]
pub struct Air {
    puffs: Vec<Puff>,
    shocks: Vec<Shock>,
    /// Da che parte tira, al secondo.
    pub wind: Vec3,
}
impl Air {
    pub fn clear(&mut self) {
        self.puffs.clear();
        self.shocks.clear();
    }
    /// Quanto è piena l'aria, da 0 in su: con tante esplosioni insieme ognuna ne aggiunge meno. Il fumo vecchio conta poco.
    pub fn full(&self) -> f32 {
        self.puffs.iter().map(|p| 1.0 - p.worn()).sum::<f32>() / SHOWN as f32
    }
    fn add(&mut self, p: Puff) {
        if !p.at.is_finite() || !p.vel.is_finite() {
            return;
        }
        if self.puffs.len() >= ALIVE
            && let Some(k) =
                (0..self.puffs.len()).max_by(|a, b| self.puffs[*a].worn().total_cmp(&self.puffs[*b].worn()))
        {
            self.puffs.swap_remove(k);
        }
        self.puffs.push(p);
    }
    /// L'ultima nuvola aggiunta aspetta un poco prima di aprirsi: la seconda vampa di uno scoppio grande.
    pub fn delay(&mut self, wait: f32) {
        if let Some(p) = self.puffs.last_mut() {
            p.wait = wait;
        }
    }
    /// Nella polvere che c'è già ne arriva altra: si allarga quella, o un muro che viene giù riempirebbe l'aria di nuvole.
    fn join(&mut self, at: Vec3, r: f32, tone: Vec4) -> bool {
        let near = self.puffs.iter_mut().find(|p| {
            let same = matches!(p.form, Form::Ball { squash } if squash.y < 0.8) && p.heat == 0.0;
            same && p.age < 0.9 && p.at.distance(at) < 0.75 * (p.size.1 + r)
        });
        let Some(p) = near else { return false };
        let much = (r / p.size.1).powi(3).min(1.0);
        p.size.1 = (p.size.1.powi(3) + r.powi(3)).cbrt().min(7.0);
        p.at = p.at.lerp(at, 0.5 * much);
        p.tone = p.tone.lerp(tone, 0.5 * much);
        p.life += 0.6 * much;
        true
    }
    /// C'è già un'onda di polvere partita da qui.
    fn swept(&self, at: Vec3, r: f32) -> bool {
        self.puffs.iter().any(|p| matches!(p.form, Form::Surge { .. }) && p.age < 0.7 && p.at.distance(at) < r * 0.6)
    }
    pub fn step(&mut self, soil: &Soil, dt: f32) {
        let wind = self.wind;
        // quando è affollata il fumo vecchio se ne va prima, e lascia il posto agli scoppi nuovi
        let rush = 1.0 + (self.puffs.len() as f32 - 12.0).max(0.0) * 0.16;
        self.puffs.retain_mut(|p| {
            if p.wait > 0.0 {
                p.wait -= dt;
                return true;
            }
            p.age += if p.age > 0.3 * p.life && p.age > 0.9 { dt * rush } else { dt };
            p.vel *= (-1.5 * dt).exp();
            if let Form::Ball { squash } = p.form {
                // il caldo sale finché è caldo, poi lo porta il vento
                p.vel.y += p.hot() * 3.6 * dt;
                p.at += (p.vel + wind * p.age.min(2.0) * 0.5) * dt;
                p.at.y = p.at.y.max(soil.at(p.at) + p.radius() * squash.y * 0.25);
            }
            p.age < p.life
        });
        self.shocks.retain_mut(|s| {
            s.age += dt;
            s.age < s.life
        });
    }
    /// Quanto di ciò che sta in un punto arriva agli occhi attraverso il fumo.
    pub fn clear_to(&self, eye: Vec3, p: Vec3) -> f32 {
        let d = p - eye;
        let long = d.length().max(0.01);
        let d = d / long;
        let mut sum = 0.0;
        for b in self.puffs.iter().filter(|b| b.wait <= 0.0) {
            let Form::Ball { squash } = b.form else { continue };
            let r = b.radius() * 0.72;
            let l = (b.at - eye) / squash;
            let e = (d / squash).normalize();
            let along = l.dot(e);
            let off = l.distance_squared(e * along) / (r * r);
            if off >= 1.0 || along < 0.0 {
                continue;
            }
            // il tratto di palla che sta davanti al punto
            let half = r * (1.0 - off).sqrt();
            let near = along - half;
            let there = long * (d / squash).length();
            sum += ((there - near) / (2.0 * half)).clamp(0.0, 1.0) * (half / r) * b.tone.w * 3.0 * (1.0 - b.worn());
        }
        (-sum).exp()
    }
    pub fn busy(&self) -> bool {
        self.puffs.iter().any(|b| b.wait <= 0.0)
    }
}

/// Le nuvole pronte da usare: le chiamano `fx.rs` e i miracoli.
impl Cloud {
    /// Mette nell'aria una nuvola con un volume. Il seme lo sceglie lei.
    pub fn puff(&mut self, mut p: Puff) {
        if p.heat == 0.0 {
            // piena copre tutto: più scura del terreno chiaro, più piccola, e se ne va prima
            let ball = matches!(p.form, Form::Ball { .. });
            p.life *= if ball { 0.55 } else { 0.75 };
            p.size.1 *= if ball { 0.85 } else { 1.0 };
            let much = p.tone.truncate().dot(Vec3::splat(0.33));
            p.tone = (p.tone.truncate() * (0.13 / much.max(0.13)).sqrt()).extend(p.tone.w);
        }
        // l'oro viaggia nel seme: vedi `Body` in `volume.wesl`
        p.seed = self.r() + if self.gold { 10.0 } else { 0.0 };
        self.air.add(p);
    }
    /// Una palla di fuoco che si fa fumo e sale. `r` è il raggio da aperta.
    pub fn fireball(&mut self, at: Vec3, vel: Vec3, r: f32, life: f32, tone: Vec4) {
        let squash = vec3(1.0, 0.92, 1.0);
        let p = Puff::new(Form::Ball { squash }, at, (r * 0.30, r), life, tone);
        self.puff(Puff {
            vel,
            quick: 9.0 / r.sqrt(),
            swell: 0.55,
            heat: 1.0,
            cool: 0.46 * r.sqrt(),
            ..p
        });
    }
    /// Una nuvola di polvere che si gonfia e resta.
    pub fn dustball(&mut self, at: Vec3, vel: Vec3, r: f32, life: f32, tone: Vec4) {
        let p = Puff::new(Form::Ball { squash: vec3(1.0, 0.66, 1.0) }, at, (r * 0.35, r), life, tone);
        self.puff(Puff { vel, quick: 3.2, swell: 0.4, shade: 0.5, ..p });
    }
    /// Polvere a mezz'aria, da una rottura: quelle vicine si sommano in una nuvola sola.
    pub fn haze(&mut self, at: Vec3, r: f32, tone: Vec4) {
        if !self.air.join(at, r, tone) {
            self.dustball(at, Vec3::Y * 0.8, r, 1.8 + 0.8 * r, tone);
        }
    }
    /// La polvere di qualcosa che è caduto a terra: la nuvola, e se è grosso l'onda che corre via.
    pub fn fallout(&mut self, foot: Vec3, r: f32, tone: Vec4) {
        self.haze(foot + Vec3::Y * r * 0.35, r, tone);
        if r > 1.7 && !self.air.swept(foot, r * 2.2) {
            self.surge(foot, r * 2.2, 0.38 * r, 1.5 + 0.3 * r, tone.with_w(tone.w * 0.75));
        }
    }
    /// L'onda di polvere che corre raso terra fino a `r`.
    pub fn surge(&mut self, foot: Vec3, r: f32, high: f32, life: f32, tone: Vec4) {
        let form = Form::Surge { wide: (r * 0.34).max(high), high };
        let p = Puff::new(form, foot, (r * 0.12, r), life, tone);
        self.puff(Puff { quick: 3.6, shade: 0.0, ..p });
    }
    /// Terra scagliata in su a punte, che ricadono da sole.
    pub fn eject(&mut self, foot: Vec3, speed: f32, tight: f32, life: f32, tone: Vec4) {
        let p = Puff::new(Form::Jet { speed, tight }, foot, (1.0, 1.0), life, tone);
        self.puff(Puff { shade: 0.5, ..p });
    }
    /// Una colonna di fumo che sale da un punto e si piega nel vento.
    pub fn plume(&mut self, foot: Vec3, r: (f32, f32), tall: f32, life: f32, tone: Vec4, heat: f32) {
        let lean = self.air.wind.normalize_or(Vec3::X) * tall * 0.28;
        let p = Puff::new(Form::Column { tall, lean, rise: tall * 0.32 }, foot, r, life, tone);
        self.puff(Puff { quick: 1.8, heat, cool: life * 0.30, shade: 0.5, ..p });
    }
    /// L'onda d'urto: l'aria si piega fino a `r`.
    pub fn shock(&mut self, at: Vec3, r: f32, life: f32, force: f32) {
        self.air.shocks.push(Shock { at, size: r, life, age: 0.0, force, warm: false });
    }
    /// Aria che trema sopra il caldo.
    pub fn shimmer(&mut self, at: Vec3, r: f32, life: f32) {
        self.air.shocks.push(Shock { at, size: r, life, age: 0.0, force: 1.0, warm: true });
    }
}

/// Porta alla scheda video l'aria di questo fotogramma. Va dopo `burst::weave`, che la fa vivere.
pub fn show(
    cam: Single<(&mut Smog, &Finish), With<Cam>>,
    cloud: Res<Cloud>,
    sky: Res<Skies>,
    look: Res<Look>,
    opts: Res<Opts>,
    time: Res<Time>,
    mut last: Local<Option<std::time::Instant>>,
    lights: Query<(&PointLight, &Transform), With<super::fx::Flash>>,
    paper: Single<&MeshMaterial3d<Sheet>, With<Paper>>,
    mut sheets: ResMut<Assets<Sheet>>,
) {
    let (mut s, f) = cam.into_inner();
    let eye = look.view().translation;
    let ahead = *look.view().forward();
    let grade = opts.detail();
    s.many = Vec4::ZERO;
    s.sun.w = [0.0, 1.0, 2.0][grade];
    let c = sky.now.cast();
    let open = if sky.out { 1.0 - 0.85 * sky.under() } else { 0.0 };
    // la stessa esposizione delle superfici: lux * 1/998 / pi
    let gold = c.sun * c.lux * 0.00032 * open;
    let air = if sky.out { c.air * c.lift * 0.00095 } else { Vec3::splat(0.9) };
    // i foglietti hanno colori scelti a occhio, più chiari di quelli veri: a loro ne va meno
    let (flat_gold, flat_air) = ((gold * 0.46).extend(0.0), (air * 0.42).extend(0.0));
    if sheets
        .get(&paper.0)
        .is_some_and(|m| m.sun.truncate() != c.to || m.gold.distance(flat_gold) > 0.02 || m.air.distance(flat_air) > 0.002)
        && let Some(mut m) = sheets.get_mut(&paper.0)
    {
        (m.sun, m.gold, m.air) = (c.to.extend(0.0), flat_gold, flat_air);
    }
    if super::prova::tally() {
        // quanto è durato davvero il fotogramma, per misurare quanto pesano
        let took = last.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32() * 1e3);
        eprintln!("volumi {} in {took:.0} ms", cloud.air.puffs.len());
    }
    if !cloud.air.busy() && cloud.air.shocks.is_empty() {
        return;
    }
    (s.eye, s.clip_from_world, s.world_from_clip) = (f.eye, f.clip_from_world, f.world_from_clip);
    s.sun = c.to.extend([0.0, 1.0, 2.0][grade]);
    s.gold = gold.extend(0.62 * open * (c.lux / 9000.0).min(1.0));
    s.air = air.extend(0.0);
    s.haze = c.haze.extend(0.0);
    s.clock = vec4(time.elapsed_secs_wrapped(), 0.0, 0.0, 0.0);

    let mut seen: Vec<(f32, Body)> = (cloud.air.puffs.iter())
        .filter(|p| p.wait <= 0.0)
        .map(|p| p.body())
        .filter(|b| {
            let r = b.half.truncate().length();
            let to = b.at.truncate() - eye;
            to.dot(ahead) > -r && to.length() < 260.0 + r
        })
        .map(|b| {
            let far = (b.at.truncate().distance(eye) - b.at.w).max(0.5) / b.half.truncate().length();
            // il fuoco passa sempre davanti, il fumo quasi svanito aspetta
            (far * (1.0 + 3.0 * b.fire.y) * if b.fire.x > 0.0 { 0.25 } else { 1.0 }, b)
        })
        .collect();
    // se sono troppe restano quelle che contano di più
    seen.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    seen.truncate([10, 18, SHOWN][grade]);
    let n = seen.len();
    for (to, (_, b)) in s.bodies.iter_mut().zip(seen) {
        *to = b;
    }
    let mut lit: Vec<(f32, Lamp)> = lights
        .iter()
        .map(|(l, t)| {
            let c = l.color.to_linear();
            let k = l.intensity * 3.2e-6;
            let lamp = Lamp {
                at: t.translation.extend(l.range),
                color: (vec3(c.red, c.green, c.blue) * k).min(Vec3::splat(60.0)).extend(0.0),
            };
            (l.intensity / (20.0 + t.translation.distance_squared(eye)), lamp)
        })
        .collect();
    lit.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let many = lit.len().min(LAMPS);
    for (to, (_, l)) in s.lamps.iter_mut().zip(lit) {
        *to = l;
    }
    let shocks = &cloud.air.shocks;
    let from = shocks.len().saturating_sub(WAVES);
    for (to, w) in s.waves.iter_mut().zip(&shocks[from..]) {
        let k = w.age / w.life;
        let far = (w.at.distance(eye) / 9.0).max(1.0);
        *to = if w.warm {
            Wave { at: w.at.extend(w.size), how: vec4(0.0, 0.030 * (1.0 - k) * (k * 8.0).min(1.0), 1.0, 0.0) }
        } else {
            let r = w.size * (1.0 - (1.0 - k).powi(2)).max(0.02);
            Wave {
                at: w.at.extend(r),
                how: vec4(
                    0.10 * w.size * (0.4 + k),
                    0.030 * w.force * (1.0 - k).powf(1.3) / far,
                    0.0,
                    0.30 * w.force.min(1.0) * (1.0 - k).powi(2),
                ),
            }
        };
    }
    s.many = vec4(n as f32, many as f32, (shocks.len() - from) as f32, [12.0, 20.0, 28.0][grade]);
}

// ------------------------------------------------------------------ la trama

/// Le gobbe del fumo: un cubo che si ripete. Rosso gobbe grosse, verde gobbe fini, blu e alfa onde morbide.
#[derive(Resource, ExtractResource, Clone)]
#[extract_app(RenderApp)]
pub struct Billow(pub Handle<Image>);

const SIDE: usize = 64;
fn chance(x: i32, y: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393)
        ^ (y as u32).wrapping_mul(668265263)
        ^ (z as u32).wrapping_mul(2147483647)
        ^ s.wrapping_mul(974634777);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h = (h ^ (h >> 16)).wrapping_mul(2654435769);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}
/// Distanza dal seme più vicino, con `n` semi per lato: capovolta è una gobba tonda.
fn cells(p: Vec3, n: i32, s: u32) -> f32 {
    let q = p * n as f32;
    let i = q.floor();
    let mut best = 9.0f32;
    for k in 0..27 {
        let o = vec3((k % 3 - 1) as f32, (k / 3 % 3 - 1) as f32, (k / 9 - 1) as f32);
        let c = i + o;
        let w = (c.x as i32).rem_euclid(n);
        let (y, z) = ((c.y as i32).rem_euclid(n), (c.z as i32).rem_euclid(n));
        let at = c + vec3(chance(w, y, z, s), chance(w, y, z, s + 1), chance(w, y, z, s + 2));
        best = best.min(at.distance_squared(q));
    }
    best.sqrt()
}
fn swell(p: Vec3, n: i32, s: u32) -> f32 {
    let q = p * n as f32;
    let (i, f) = (q.floor(), q.fract());
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let at = |x: i32, y: i32, z: i32| {
        chance((i.x as i32 + x).rem_euclid(n), (i.y as i32 + y).rem_euclid(n), (i.z as i32 + z).rem_euclid(n), s)
    };
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let side = |z| mix(mix(at(0, 0, z), at(1, 0, z), u.x), mix(at(0, 1, z), at(1, 1, z), u.x), u.y);
    mix(side(0), side(1), u.z)
}
fn weave_billow() -> Image {
    let slabs: Vec<Vec<[f32; 4]>> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..4)
            .map(|k| {
                s.spawn(move || {
                    let mut out = Vec::with_capacity(SIDE * SIDE * SIDE / 4);
                    for z in k * SIDE / 4..(k + 1) * SIDE / 4 {
                        for i in 0..SIDE * SIDE {
                            let p = (vec3((i % SIDE) as f32, (i / SIDE) as f32, z as f32) + 0.5) / SIDE as f32;
                            let round = |n, s| 1.0 - cells(p, n, s);
                            out.push([
                                round(3, 11) * 0.62 + round(6, 21) * 0.26 + round(12, 31) * 0.12,
                                round(5, 41) * 0.52 + round(10, 51) * 0.30 + round(20, 61) * 0.18,
                                swell(p, 4, 71) * 0.6 + swell(p, 8, 72) * 0.3 + swell(p, 16, 73) * 0.1,
                                swell(p, 4, 81) * 0.6 + swell(p, 8, 82) * 0.3 + swell(p, 16, 83) * 0.1,
                            ]);
                        }
                    }
                    out
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
    });
    let all: Vec<[f32; 4]> = slabs.into_iter().flatten().collect();
    // ogni canale usa tutto il campo, tolte le code
    let span: [(f32, f32); 4] = std::array::from_fn(|c| {
        let mut v: Vec<f32> = all.iter().step_by(17).map(|x| x[c]).collect();
        v.sort_unstable_by(f32::total_cmp);
        (v[v.len() / 100], v[v.len() - 1 - v.len() / 100])
    });
    let data = all
        .iter()
        .flat_map(|x| {
            std::array::from_fn::<u8, 4, _>(|c| {
                ((x[c] - span[c].0) / (span[c].1 - span[c].0) * 255.0).clamp(0.0, 255.0) as u8
            })
        })
        .collect();
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: SIDE as u32 };
    let mut image =
        Image::new(size, TextureDimension::D3, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    let turn = ImageAddressMode::Repeat;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: turn,
        address_mode_v: turn,
        address_mode_w: turn,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

// ------------------------------------------------------------------ le passate

const SOFT: TextureFormat = TextureFormat::Rgba16Float;
const DEEP: TextureFormat = TextureFormat::Rgba32Float;
const SEEN: TextureFormat = TextureFormat::Rg16Float;

#[derive(Resource)]
struct Pass {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
    full: FullscreenShader,
    march: CachedRenderPipelineId,
    join: CachedRenderPipelineId,
}
/// I fogli su cui lavora una camera.
#[derive(Component)]
struct Fresh {
    size: UVec2,
    cut: u32,
    format: TextureFormat,
    samples: u32,
    small: [TextureView; 2],
    whole: [TextureView; 2],
    lay: CachedRenderPipelineId,
    mark: CachedRenderPipelineId,
    bend: CachedRenderPipelineId,
}

pub fn plugin(app: &mut App) {
    let billow = app.world_mut().resource_mut::<Assets<Image>>().add(weave_billow());
    app.insert_resource(Billow(billow));
    app.add_plugins((
        ExtractResourcePlugin::<Billow>::default(),
        ExtractComponentPlugin::<Smog>::default(),
        UniformComponentPlugin::<Smog>::default(),
    ));
    let Some(app) = app.get_sub_app_mut(RenderApp) else { return };
    app.add_systems(RenderStartup, setup)
        .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
        .add_systems(
            Core3d,
            draw.in_set(Core3dSystems::MainPass).after(main_opaque_pass_3d).before(main_transparent_pass_3d),
        )
        .add_systems(Core3d, bend.in_set(Core3dSystems::EarlyPostProcess));
}

fn pipe(
    pass: (&BindGroupLayoutDescriptor, &FullscreenShader, &Handle<Shader>),
    entry: &'static str,
    targets: Vec<ColorTargetState>,
    samples: u32,
) -> RenderPipelineDescriptor {
    RenderPipelineDescriptor {
        label: Some(entry.into()),
        layout: vec![pass.0.clone()],
        vertex: pass.1.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: pass.2.clone(),
            entry_point: Some(entry.into()),
            targets: targets.into_iter().map(Some).collect(),
            ..default()
        }),
        multisample: MultisampleState { count: samples, ..default() },
        ..default()
    }
}
fn plain(format: TextureFormat) -> ColorTargetState {
    ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL }
}

fn setup(
    mut cmd: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    full: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
) {
    let sharp = || texture_2d(TextureSampleType::Float { filterable: false });
    let layout = BindGroupLayoutDescriptor::new(
        "volume",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<Smog>(true),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                sharp(),
                sharp(),
            ),
        ),
    );
    let shader = assets.load("embedded://purgers/view/volume.wesl");
    let kit = (&layout, &*full, &shader);
    let march = cache.queue_render_pipeline(pipe(kit, "march", vec![plain(SOFT), plain(DEEP)], 1));
    let join = cache.queue_render_pipeline(pipe(kit, "join", vec![plain(SOFT), plain(SEEN)], 1));
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    cmd.insert_resource(Pass { march, join, sampler, full: full.clone(), layout, shader });
}

/// Rifà i fogli quando cambia la finestra o il dettaglio.
fn prepare(
    mut cmd: Commands,
    device: Res<RenderDevice>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    views: Query<(Entity, &Smog, &ViewTarget, &Msaa, Option<&Fresh>)>,
) {
    for (e, smog, target, msaa, old) in &views {
        // pronti da subito anche senza fumo: il primo scoppio non deve aspettare che la scheda si prepari
        let full = target.main_texture().size();
        let (size, format, samples) = (uvec2(full.width, full.height), target.main_texture_format(), msaa.samples());
        // il dettaglio più basso guarda un punto su nove invece che uno su quattro
        let cut = if smog.sun.w < 0.5 { 3 } else { 2 };
        if old.is_some_and(|o| o.size == size && o.format == format && o.samples == samples && o.cut == cut) {
            continue;
        }
        let sheet = |format, cut: u32| {
            let t = device.create_texture(&TextureDescriptor {
                label: Some("volume"),
                size: Extent3d { width: size.x.div_ceil(cut), height: size.y.div_ceil(cut), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            t.create_view(&default())
        };
        let kit = (&pass.layout, &pass.full, &pass.shader);
        let over = ColorTargetState {
            format,
            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: ColorWrites::COLOR,
        };
        let deep = ColorTargetState { format, blend: None, write_mask: ColorWrites::ALPHA };
        cmd.entity(e).insert(Fresh {
            size,
            cut,
            format,
            samples,
            small: [sheet(SOFT, cut), sheet(DEEP, cut)],
            whole: [sheet(SOFT, 1), sheet(SEEN, 1)],
            lay: cache.queue_render_pipeline(pipe(kit, "lay", vec![over], samples)),
            mark: cache.queue_render_pipeline(pipe(kit, "mark", vec![deep], samples)),
            bend: cache.queue_render_pipeline(pipe(kit, "bend", vec![plain(format)], 1)),
        });
    }
}

/// Ciò che serve a legare le cose di una passata.
type Kit<'a> = (&'a RenderDevice, &'a PipelineCache, &'a Pass, BindingResource<'a>, &'a TextureView, &'a Sampler);
fn tie(kit: &Kit, img: &TextureView, sheets: &[TextureView; 2]) -> BindGroup {
    let (device, cache, pass, data, billow, tile) = kit;
    device.create_bind_group(
        "volume",
        &cache.get_bind_group_layout(&pass.layout),
        &BindGroupEntries::sequential((img, &pass.sampler, data.clone(), *billow, *tile, &sheets[0], &sheets[1])),
    )
}
fn paint(
    ctx: &mut RenderContext,
    onto: &[Option<RenderPassColorAttachment>],
    jobs: &[(&RenderPipeline, &BindGroup)],
    at: u32,
) {
    let gauge = ctx.diagnostic_recorder();
    let gauge = gauge.as_deref();
    let mut p = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("volume"),
        color_attachments: onto,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let span = gauge.pass_span(&mut p, "volume");
    for (pipe, group) in jobs {
        p.set_pipeline(pipe);
        p.set_bind_group(0, *group, &[at]);
        p.draw(0..3, 0..1);
    }
    span.end(&mut p);
}
fn onto(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: default() })
}

/// Il fumo, dopo le cose piene e prima di quelle trasparenti.
fn draw(
    view: ViewQuery<(&ViewTarget, &Smog, &DynamicUniformIndex<Smog>, &Fresh)>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    data: Res<ComponentUniforms<Smog>>,
    device: Res<RenderDevice>,
    billow: Res<Billow>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (target, smog, index, fresh) = view.into_inner();
    if smog.many.x < 0.5 {
        return;
    }
    let get = |id| cache.get_render_pipeline(id);
    let (Some(march), Some(join), Some(lay), Some(mark)) =
        (get(pass.march), get(pass.join), get(fresh.lay), get(fresh.mark))
    else {
        return;
    };
    let (Some(data), Some(tile)) = (data.uniforms().binding(), images.get(&billow.0)) else { return };
    let kit = (&*device, &*cache, &*pass, data, &tile.texture_view, &tile.sampler);
    let img = target.main_texture_view();
    let (first, then) = (tie(&kit, img, &fresh.whole), tie(&kit, img, &fresh.small));
    let last = tie(&kit, &fresh.small[0], &fresh.whole);
    let at = index.index();
    paint(&mut ctx, &fresh.small.each_ref().map(onto), &[(march, &first)], at);
    paint(&mut ctx, &fresh.whole.each_ref().map(onto), &[(join, &then)], at);
    paint(&mut ctx, &[Some(target.get_color_attachment())], &[(lay, &last), (mark, &last)], at);
}

/// L'aria piegata, quando tutto il resto è disegnato.
fn bend(
    view: ViewQuery<(&ViewTarget, &Smog, &DynamicUniformIndex<Smog>, &Fresh)>,
    pass: Res<Pass>,
    cache: Res<PipelineCache>,
    data: Res<ComponentUniforms<Smog>>,
    device: Res<RenderDevice>,
    billow: Res<Billow>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (target, smog, index, fresh) = view.into_inner();
    if smog.many.z < 0.5 {
        return;
    }
    let (Some(pipe), Some(data)) = (cache.get_render_pipeline(fresh.bend), data.uniforms().binding()) else { return };
    let Some(tile) = images.get(&billow.0) else { return };
    let post = target.post_process_write();
    let kit = (&*device, &*cache, &*pass, data, &tile.texture_view, &tile.sampler);
    let group = tie(&kit, post.source, &fresh.small);
    paint(&mut ctx, &[onto(post.destination)], &[(pipe, &group)], index.index());
}

#[test]
fn la_trama_del_fumo_si_ripete_senza_salti() {
    let image = weave_billow();
    let data = image.data.unwrap();
    let at = |x: usize, y: usize, z: usize| data[(z * SIDE * SIDE + y * SIDE + x) * 4] as i32;
    // fra l'ultima fetta e la prima lo scarto è quello di due fette vicine qualunque
    let gap = |a: usize, b: usize| {
        (0..SIDE * SIDE).map(|i| (at(a, i % SIDE, i / SIDE) - at(b, i % SIDE, i / SIDE)).abs()).sum::<i32>()
    };
    assert!(gap(SIDE - 1, 0) < gap(30, 31) * 2, "{} {}", gap(SIDE - 1, 0), gap(30, 31));
}
#[test]
fn l_aria_si_svuota_e_non_trabocca() {
    let (mut c, soil) = (Cloud::default(), Soil::default());
    for k in 0..90 {
        c.fireball(Vec3::new(k as f32, 1.0, 0.0), Vec3::Y, 2.0, 2.0, Vec4::ONE);
        c.surge(Vec3::ZERO, 6.0, 1.0, 1.5, Vec4::ONE);
    }
    assert!(c.air.puffs.len() <= ALIVE);
    assert!(c.air.busy());
    for _ in 0..180 {
        c.air.step(&soil, 1.0 / 60.0);
        for p in &c.air.puffs {
            let b = p.body();
            assert!(b.at.is_finite() && b.half.is_finite() && b.half.min_element() >= 0.0, "{p:?}");
        }
    }
    assert!(!c.air.busy());
}
