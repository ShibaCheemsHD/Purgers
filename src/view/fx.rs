//! Schegge, scie dei colpi, lampi, scossoni.
use super::miracle::hue;
use super::skin::{self, Plain, Skin, veil};
use super::{Look, Mats, View, mesh};
use crate::sim::miracle::{Element, Sign};
use crate::sim::voxel::{is_stone, mat};
use crate::sim::{Arm, Ev, World as Sim};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

const MAX_BITS: usize = 1400;
/// Le fiamme sono trasparenti e si coprono a vicenda: troppe insieme pesano sulla scheda video.
const MAX_FLAMES: usize = 110;
/// Luci accese insieme dal fuoco.
const MAX_GLOWS: usize = 3;

#[derive(Component)]
pub struct Bit {
    vel: Vec3,
    spin: Vec3,
    size: f32,
    life: f32,
    age: f32,
    /// La polvere sale e si allarga, le schegge cadono e rimbalzano.
    dust: bool,
    flame: bool,
    steam: bool,
}
/// Luce del fuoco.
#[derive(Component)]
pub struct Glow;
/// Scintilla che vola dritta finché dura.
#[derive(Component)]
pub struct Drift(Vec3);
#[derive(Component)]
pub struct Flash {
    life: f32,
    max: f32,
    /// Candele del lampo.
    power: f32,
}

/// Qualche scheggia diversa per ogni materiale, e lo sbuffo della polvere.
#[derive(Resource)]
pub struct BitAssets {
    /// Una terna per ogni riga della tabella dei materiali, così una materia nuova non resta mai senza.
    shards: Vec<[Handle<Mesh>; 3]>,
    card: Handle<Mesh>,
    /// Sempre più trasparente: lo sbuffo passa da uno all'altro.
    puffs: [Handle<Plain>; 6],
    steams: [Handle<Plain>; 6],
    /// Fiamma, dal giallo al rosso scuro.
    flames: [Handle<Plain>; 6],
    spark: Handle<Plain>,
    streak: Handle<Mesh>,
    skin: Handle<Skin>,
}

pub fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<Plain>>,
    mut images: ResMut<Assets<Image>>,
    mats: Res<Mats>,
) {
    let shards = (0..skin::ROWS as u8).map(|m| {
        // la malta e i mattoni si sbriciolano in sasso qualunque
        let look = if is_stone(m) { skin::ROCK } else { m };
        [0, 1, 2].map(|k| meshes.add(mesh::shard(look, k + m as u32 * 3)))
    });
    let shards = shards.collect();
    let puff = images.add(skin::puff());
    cmd.insert_resource(BitAssets {
        shards,
        card: meshes.add(Rectangle::new(1.0, 1.0)),
        puffs: std::array::from_fn(|k| {
            plain.add(veil(StandardMaterial {
                base_color: Color::srgba(0.60, 0.52, 0.44, 0.45 * (1.0 - k as f32 / 6.0)),
                base_color_texture: Some(puff.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                double_sided: true,
                cull_mode: None,
                ..default()
            }))
        }),
        steams: std::array::from_fn(|k| {
            plain.add(veil(StandardMaterial {
                base_color: Color::srgba(0.92, 0.94, 0.92, 0.85 * (1.0 - k as f32 / 6.0)),
                base_color_texture: Some(puff.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                double_sided: true,
                cull_mode: None,
                ..default()
            }))
        }),
        flames: std::array::from_fn(|k| {
            let t = k as f32 / 6.0;
            plain.add(veil(StandardMaterial {
                base_color: Color::linear_rgba(
                    7.0 * (1.0 - t * 0.75),
                    3.0 * (1.0 - t).powi(2) + 0.12,
                    0.5 * (1.0 - t).powi(4),
                    0.75 * (1.0 - t * 0.8),
                ),
                base_color_texture: Some(puff.clone()),
                alpha_mode: AlphaMode::Add,
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }))
        }),
        spark: plain.add(veil(StandardMaterial {
            base_color: Color::linear_rgb(14.0, 8.0, 2.6),
            unlit: true,
            ..default()
        })),
        streak: meshes.add(Cuboid::from_length(1.0)),
        skin: mats.0.clone(),
    });
}

struct Spray<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    a: &'a BitAssets,
    seed: &'a mut u32,
}
impl Spray<'_, '_, '_> {
    fn r(&mut self) -> f32 {
        *self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*self.seed >> 8) as f32 / (1 << 24) as f32
    }
    fn s(&mut self) -> Vec3 {
        vec3(self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0)
    }
    fn bit(&mut self, at: Vec3, m: u8, vel: Vec3, size: f32, life: f32) {
        let spin = self.s() * 14.0;
        let mesh = self.a.shards[m as usize][(self.r() * 2.99) as usize].clone();
        self.cmd.spawn((
            Bit { vel, spin, size, life, age: 0.0, dust: false, flame: false, steam: false },
            Mesh3d(mesh),
            MeshMaterial3d(self.a.skin.clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
        ));
    }
    fn dust(&mut self, at: Vec3, n: usize, speed: f32, up: f32) {
        // pochi sbuffi grandi e trasparenti invece di tanti granelli
        for _ in 0..n.div_ceil(3) {
            let mut vel = self.s() * speed;
            vel.y = vel.y.abs() * up;
            let (size, life) = (0.35 + self.r() * 0.55, 0.7 + self.r() * 1.3);
            let p = (at + self.s() * 0.25).max(vec3(-999.0, at.y.min(0.12), -999.0));
            let turn = self.r() * 6.28;
            self.cmd.spawn((
                Bit { vel, spin: Vec3::Z * turn, size, life, age: 0.0, dust: true, flame: false, steam: false },
                Mesh3d(self.a.card.clone()),
                MeshMaterial3d(self.a.puffs[0].clone()),
                NotShadowCaster,
                Transform::from_translation(p).with_scale(Vec3::ZERO),
            ));
        }
    }
    fn steam(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32) {
        let turn = self.r() * 6.28;
        self.cmd.spawn((
            Bit { vel, spin: Vec3::Z * turn, size, life, age: 0.0, dust: true, flame: false, steam: true },
            Mesh3d(self.a.card.clone()),
            MeshMaterial3d(self.a.steams[0].clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::ZERO),
        ));
    }
    fn flame(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32) {
        let turn = self.r() * 6.28;
        self.cmd.spawn((
            Bit { vel, spin: Vec3::Z * turn, size, life, age: 0.0, dust: true, flame: true, steam: false },
            Mesh3d(self.a.card.clone()),
            MeshMaterial3d(self.a.flames[0].clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::ZERO),
        ));
    }
    /// Scintille: strisce sottili nel verso in cui volano.
    fn sparks(&mut self, from: Vec3, dir: Vec3, n: usize, speed: f32, wild: f32) {
        for _ in 0..n {
            let vel = dir * (speed * 0.4 + self.r() * speed * 0.7) + self.s() * wild;
            let size = 0.006 + self.r() * 0.006;
            let life = 0.08 + self.r() * 0.10;
            self.cmd.spawn((
                Flash { life: 0.0, max: life, power: 0.0 },
                Drift(vel),
                Mesh3d(self.a.streak.clone()),
                MeshMaterial3d(self.a.spark.clone()),
                NotShadowCaster,
                Transform::from_translation(from).looking_to(vel, Vec3::Y).with_scale(vec3(size, size, size * 14.0)),
            ));
        }
    }
    /// Luce del fuoco: corta e senza ombre, tremola perché ne nasce sempre un'altra.
    fn glow(&mut self, at: Vec3, power: f32) {
        self.cmd.spawn((
            Glow,
            Flash { life: 0.0, max: 0.35, power },
            PointLight { color: Color::srgb(1.0, 0.5, 0.18), intensity: power, range: 7.0, ..default() },
            Transform::from_translation(at),
        ));
    }
    fn flash(&mut self, at: Vec3, color: Color, power: f32, max: f32) {
        self.cmd.spawn((
            Flash { life: 0.0, max, power },
            PointLight { color, intensity: power, range: 14.0, ..default() },
            Transform::from_translation(at),
        ));
    }
}

/// Punto della bocca dell'arma disegnata, che può differire di poco da quella simulata.
fn muzzle(look: &Look, sim: &Sim, player: usize) -> Vec3 {
    if look.aim_t > 0.72 {
        look.cam.translation + look.cam.rotation * vec3(0.19, -0.19, -1.1)
    } else {
        look.muzzle.filter(|_| player == 0).unwrap_or_else(|| Sim::muzzle(&sim.players[player]))
    }
}

pub fn spawn(
    mut cmd: Commands,
    view: Res<View>,
    assets: Res<BitAssets>,
    mut look: ResMut<Look>,
    bits: Query<&Bit>,
    glows: Query<(), With<Glow>>,
    mut seed: Local<u32>,
) {
    let mut count = bits.iter().len();
    let mut flames = bits.iter().filter(|b| b.flame).count();
    let mut lit = glows.iter().len();
    let mut spray = Spray { cmd: &mut cmd, a: &assets, seed: &mut seed };
    for e in &view.pending {
        match e {
            // la superficie la muove `dent.rs`
            Ev::Dent { .. } => {}
            Ev::Voxels { cells, size, dir, force } => {
                let cap = if *force > 3.0 { 90 } else { 26 };
                let step = (cells.len() / cap).max(1);
                for (p, m) in cells.iter().step_by(step) {
                    if count > MAX_BITS {
                        break;
                    }
                    count += 1;
                    let sp = 1.6 + force.min(9.0) * 0.45;
                    // una parte schizza indietro verso chi spara, il resto esce dietro
                    let back = if spray.r() < 0.35 { -0.6 } else { 1.0 };
                    let v = (*dir * back + spray.s() * 0.75 + Vec3::Y * 0.55) * sp * (0.4 + spray.r());
                    let life = 2.0 + spray.r() * 5.0;
                    let sz = size * (0.7 + 0.5 * spray.r()) * (step as f32).cbrt().min(1.6);
                    spray.bit(*p, *m, v, sz * 1.5, life);
                }
            }
            Ev::Tracer { player, to, heavy, hit } => {
                let from = muzzle(&look, &view.sim, *player);
                let d = *to - from;
                let len = d.length().max(0.1);
                // la Caldaia cresce con la pressione, il Punzone è una botta sola
                let p = &view.sim.players[*player];
                let q = if p.arm == Arm::Boiler { p.kit.press } else { 0.0 };
                let w = if *heavy { 0.045 } else { 0.014 + 0.016 * q };
                spray.cmd.spawn((
                    Flash { life: 0.0, max: if *heavy { 0.11 } else { 0.05 }, power: 0.0 },
                    Mesh3d(spray.a.streak.clone()),
                    MeshMaterial3d(spray.a.spark.clone()),
                    NotShadowCaster,
                    Transform::from_translation(from + d * 0.5)
                        .looking_to(d / len, Vec3::Y)
                        .with_scale(vec3(w, w, len)),
                ));
                spray.flash(
                    from,
                    Color::srgb(1.0, 0.72, 0.38),
                    if *heavy { 700_000.0 } else { 160_000.0 + 220_000.0 * q },
                    0.07,
                );
                // la vampa alla bocca
                for k in 0..if *heavy { 5 } else { 2 } {
                    let v = d / len * (2.0 + 3.0 * k as f32) + spray.s() * 0.8;
                    let size = if *heavy { 0.34 } else { 0.13 + 0.12 * q } * (0.7 + 0.6 * spray.r());
                    let life = 0.06 + 0.05 * spray.r();
                    spray.flame(from + d / len * 0.10, v, size, life);
                }
                if q > 0.55 && spray.r() < 0.5 {
                    // scotta: sbuffa dalla canna
                    let v = Vec3::Y * 0.9 + spray.s() * 0.3;
                    spray.steam(from - d / len * 0.25, v, 0.22, 0.5);
                }
                spray.sparks(from, d / len, if *heavy { 14 } else { 4 }, 12.0, 2.2);
                if *heavy && *hit {
                    spray.flash(*to - d / len * 0.3, Color::srgb(1.0, 0.55, 0.35), 160_000.0, 0.10);
                }
                look.kick(if *heavy { 0.085 } else { 0.011 + 0.009 * q }, if *heavy { 0.70 } else { 0.13 + 0.14 * q });
            }
            Ev::Severed(p) => look.shake_at(*p, 0.35),
            Ev::Burst(p) => {
                spray.flash(*p, Color::srgb(1.0, 0.80, 0.20), 700_000.0, 0.3);
                look.shake_at(*p, 0.6);
            }
            Ev::Died(p, burst) => {
                if *burst {
                    spray.flash(*p, Color::srgb(1.0, 0.80, 0.20), 1_800_000.0, 0.45);
                    for _ in 0..70 {
                        let v = spray.s().normalize_or(Vec3::Y) * (3.0 + spray.r() * 7.0) + Vec3::Y * 2.0;
                        let life = 1.5 + spray.r() * 2.0;
                        spray.bit(*p, mat::HEART, v, 0.07, life);
                    }
                }
                look.shake_at(*p, if *burst { 0.9 } else { 0.3 });
            }
            Ev::Dust(p, v) => {
                if count < MAX_BITS {
                    count += 8;
                    spray.dust(*p, (*v as usize).clamp(2, 14), 1.2 + v * 0.12, 0.7);
                }
            }
            Ev::Thud(p, v) => {
                spray.dust(*p, 16, 2.4, 0.35);
                look.shake_at(*p, v * 0.09);
            }
            Ev::Step(p, v) => {
                spray.dust(*p, if *v > 5.0 { 5 } else { 1 }, 1.0, 0.4);
                look.shake_at(*p, v * 0.022);
            }
            Ev::Hurt => look.shake(0.9),
            Ev::Fire(at) => {
                for p in at {
                    if flames < MAX_FLAMES {
                        flames += 1;
                        let v = spray.s() * 0.25 + Vec3::Y * (0.9 + spray.r());
                        let (size, life) = (0.22 + spray.r() * 0.22, 0.45 + spray.r() * 0.4);
                        let at = *p + spray.s() * 0.05;
                        spray.flame(at, v, size, life);
                    }
                }
                if let Some(p) = at.first().filter(|_| lit < MAX_GLOWS) {
                    lit += 1;
                    spray.glow(*p + Vec3::Y * 0.4, 30_000.0 + 3_000.0 * at.len() as f32);
                    spray.dust(*p + Vec3::Y * 0.8, 1, 0.4, 2.5);
                }
            }
            Ev::Sparks(p, away) => spray.sparks(*p, *away, 9, 8.0, 3.0),
            Ev::Jet { player, to } => {
                let from = muzzle(&look, &view.sim, *player);
                let d = *to - from;
                let life = 0.35;
                // tanti sbuffi piccoli alla bocca che si allargano: un getto, non delle palle
                for k in 0..5 {
                    let v = d / life * (0.75 + 0.35 * spray.r()) + spray.s() * 0.45;
                    let size = 0.26 + 0.26 * spray.r();
                    let ahead = (k as f32 + spray.r()) * 0.010;
                    spray.flame(from + v * ahead, v * 1.7, size, life);
                }
                if lit < MAX_GLOWS {
                    lit += 1;
                    spray.glow(from + d * 0.6, 60_000.0);
                }
            }
            Ev::Blast(p) => {
                spray.flash(*p + Vec3::Y * 0.3, Color::srgb(1.0, 0.62, 0.28), 2_600_000.0, 0.28);
                for _ in 0..16 {
                    let v = spray.s().normalize_or(Vec3::Y) * (2.0 + 4.0 * spray.r()) + Vec3::Y * 1.2;
                    let (size, life) = (0.8 + 0.8 * spray.r(), 0.3 + 0.35 * spray.r());
                    spray.flame(*p, v, size, life);
                }
                spray.sparks(*p, Vec3::Y, 24, 6.0, 9.0);
                spray.dust(*p, 30, 3.4, 0.8);
                look.shake_at(*p, 1.1);
            }
            Ev::Steam { player, power } => {
                let p = &view.sim.players[*player];
                let from = p.pos + Vec3::Y * 1.0;
                let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
                let far = crate::sim::arms::reach(*power);
                for _ in 0..(14.0 + 40.0 * power) as usize {
                    // il freno dell'aria ferma lo sbuffo a un terzo della velocità iniziale
                    let v =
                        ahead * far * 3.0 * (0.25 + 0.75 * spray.r()) + spray.s() * vec3(1.0, 0.45, 1.0) * far * 1.1;
                    let (size, life) = (0.8 + 1.3 * spray.r() * (0.4 + power), 0.7 + 0.9 * spray.r());
                    spray.steam(from + ahead * 0.7, v, size, life);
                }
                spray.flash(from + ahead, Color::srgb(1.0, 0.9, 0.75), 120_000.0 + 400_000.0 * power, 0.16);
                look.kick(0.02 + 0.05 * power, 0.3 + 0.5 * power);
            }
            Ev::Cut(p) => {
                spray.sparks(*p, Vec3::Y, 6, 5.0, 4.0);
                look.shake_at(*p, 0.16);
            }
            Ev::Slam(p) => {
                spray.dust(*p + Vec3::Y * 0.1, 18, 3.6, 0.4);
                spray.sparks(*p + Vec3::Y * 0.1, Vec3::Y, 16, 7.0, 5.0);
                look.shake_at(*p, 0.42);
            }
            Ev::Bore { from, to } => {
                let d = *to - *from;
                for k in 0..6 {
                    let v = spray.s() * 2.6;
                    spray.steam(*from + d * (k as f32 / 6.0) + v * 0.12, v, 0.6, 0.5);
                }
                spray.dust(from.lerp(*to, 0.5), 3, 2.0, 0.3);
            }
            Ev::Pop(p) => {
                for _ in 0..5 {
                    let v = spray.s() * 3.0 + Vec3::Y;
                    spray.steam(*p, v, 0.7, 0.5);
                }
                spray.flash(*p, Color::srgb(1.0, 0.8, 0.6), 90_000.0, 0.10);
                look.shake_at(*p, 0.10);
            }
            Ev::Wing(p) => {
                spray.dust(*p + Vec3::Y * 0.2, 14, 3.0, 0.3);
                look.shake(0.12);
            }
            Ev::Purified(p) => {
                spray.flash(*p + Vec3::Y * 2.0, Color::srgb(1.0, 0.86, 0.55), 5_000_000.0, 1.2);
                spray.sparks(*p + Vec3::Y * 0.5, Vec3::Y, 60, 9.0, 7.0);
                spray.dust(*p, 40, 6.0, 0.25);
                look.shake_at(*p, 0.8);
            }
            Ev::Landed(p) => {
                spray.flash(*p + Vec3::Y, Color::srgb(1.0, 0.86, 0.55), 2_000_000.0, 0.4);
                for k in 0..26 {
                    // un anello di polvere che corre via raso terra
                    let a = k as f32 / 26.0 * std::f32::consts::TAU;
                    let v = vec3(a.cos(), 0.12, a.sin()) * (9.0 + 5.0 * spray.r());
                    let (size, life) = (1.0 + 0.9 * spray.r(), 1.2 + 0.8 * spray.r());
                    spray.steam(*p + v * 0.08 + Vec3::Y * 0.2, v, size, life);
                }
                spray.sparks(*p, Vec3::Y, 30, 8.0, 8.0);
                look.shake(1.0);
            }
            Ev::Miracle(s) => wonder(&mut spray, &mut look, &view, s, &mut count),
            Ev::Peel { at, dir, load } => {
                spray.dust(*at + Vec3::Y * 0.1, 2, 1.2 + load, 0.22);
                spray.sparks(*at, (Vec3::Y - *dir * 0.5).normalize(), 2, 3.0, 5.0);
                look.shake(0.03 + 0.04 * load);
            }
            Ev::Hurl { at, load, .. } => {
                spray.dust(*at + Vec3::Y * 0.2, 10, 3.0, 0.3 + 0.2 * load);
                look.shake(0.14 + 0.2 * load);
            }
            Ev::Splat { at, load } => {
                let r = *load;
                let cells = (0..30).map(|k| {
                    (*at + Vec3::Y * 0.3 + spray.s() * 0.4 * r, if k % 4 == 0 { mat::VEIN } else { mat::FILTH })
                });
                let cells: Vec<_> = cells.collect();
                for (p, m) in cells {
                    let v = (p - *at) * 4.0 + spray.s() * (2.0 + 3.0 * r) + Vec3::Y * 3.0;
                    let size = 0.06 + 0.08 * r * spray.r();
                    spray.bit(p, m, v, size, 3.0);
                }
                look.shake_at(*at, 0.25 + 0.4 * r);
            }
            Ev::Patch { at, streak } => {
                // il pavimento liberato manda un lampo, più forte se di fila
                let k = (*streak).min(6) as f32 / 6.0;
                spray.flash(*at + Vec3::Y * 0.7, Color::srgb(1.0, 0.88, 0.62), 260_000.0 + 700_000.0 * k, 0.35);
                spray.sparks(*at + Vec3::Y * 0.1, Vec3::Y, 8 + 3 * (*streak).min(6), 4.0, 6.0);
            }
            Ev::Supplied(p) => spray.sparks(*p + Vec3::Y * 0.6, Vec3::Y, 14, 3.0, 4.0),
            Ev::Sound(..) | Ev::Label(_) | Ev::Note(_) | Ev::Dry => {}
        }
    }
}

/// Schegge, fiamme e lampi dei miracoli; le forme le disegna `miracle.rs`.
fn wonder(spray: &mut Spray, look: &mut Look, view: &View, s: &Sign, count: &mut usize) {
    match *s {
        Sign::Cast { player, full } => {
            let p = &view.sim.players[player];
            let from = p.pos + Vec3::Y * 1.95;
            spray.sparks(from, Vec3::Y, if full { 22 } else { 6 }, 7.0, 5.0);
            if full {
                spray.flash(from, Color::srgb(1.0, 0.80, 0.45), 900_000.0, 0.16);
            }
            look.kick(0.0, if full { 0.45 } else { 0.15 });
        }
        Sign::Parry { a, b, el } => {
            let at = a.lerp(b, (1.0 / a.distance(b).max(1.0)).min(1.0));
            spray.sparks(at, (b - a).normalize_or(Vec3::Y), 18, 10.0, 4.0);
            spray.flash(at, hue(el), 900_000.0, 0.14);
            look.shake_at(at, 0.35);
        }
        Sign::Hit { at, r, el, first } => {
            let tone = hue(el);
            if first {
                spray.flash(at + Vec3::Y * 1.2, tone, 1_800_000.0, 0.30);
                look.shake_at(at, 0.25 + 0.2 * r);
            }
            if *count > MAX_BITS {
                return;
            }
            let n = if first { 14 } else { 4 };
            *count += n;
            for _ in 0..n {
                let out = spray.s().with_y(0.0);
                let p = at + out * r * 0.7 + Vec3::Y * 0.15;
                let up = Vec3::Y * (1.5 + 3.5 * spray.r());
                let (a, b) = (spray.r(), spray.r());
                match el {
                    Element::Fire => spray.flame(p, out * 1.5 + up * 0.5, 0.45 + 0.6 * a, 0.35 + 0.4 * b),
                    Element::Water | Element::Wind => {
                        spray.steam(p, out * 4.0 + up * 0.5, 0.4 + 0.5 * a, 0.5 + 0.4 * b)
                    }
                    Element::Rock => spray.bit(p, mat::CONCRETE, out * 3.0 + up * 1.3, 0.05 + 0.09 * a, 1.2 + b),
                    Element::Salt => spray.bit(p, mat::SALT, out * 2.5 + up * 1.2, 0.04 + 0.07 * a, 1.2 + b),
                    Element::Acid => spray.steam(p, out + up * 0.3, 0.3 + 0.3 * a, 0.5 + 0.5 * b),
                    Element::Bolt | Element::Light => spray.sparks(p, Vec3::Y, 1, 7.0, 4.0),
                }
            }
            if first && matches!(el, Element::Rock | Element::Bolt) {
                spray.dust(at, 12, 2.5, 0.5);
            }
        }
        Sign::React { at, .. } => {
            spray.flash(at + Vec3::Y, Color::srgb(1.0, 0.86, 0.55), 2_400_000.0, 0.35);
            spray.sparks(at, Vec3::Y, 24, 8.0, 7.0);
            look.shake_at(at, 0.6);
        }
        Sign::Gulp(at) => {
            spray.dust(at, 34, 4.0, 0.6);
            look.shake_at(at, 1.1);
        }
        Sign::Crush(at) => {
            spray.dust(at, 40, 6.0, 0.4);
            look.shake_at(at, 1.6);
        }
        Sign::Found { at } => {
            spray.sparks(at + Vec3::Y, Vec3::Y, 20, 5.0, 3.0);
            spray.flash(at + Vec3::Y, Color::srgb(1.0, 0.72, 0.38), 400_000.0, 0.3);
        }
        Sign::Link { .. } | Sign::Plague { .. } | Sign::Empty(_) => {}
    }
}

/// Un mondo nuovo non eredita le schegge di quello vecchio.
pub fn sweep(
    mut cmd: Commands,
    view: Res<View>,
    old: Query<Entity, Or<(With<Bit>, With<Flash>)>>,
    mut epoch: Local<u32>,
) {
    if std::mem::replace(&mut *epoch, view.epoch) != view.epoch {
        old.iter().for_each(|e| cmd.entity(e).despawn());
    }
}

pub fn update(
    mut cmd: Commands,
    time: Res<Time>,
    look: Res<Look>,
    view: Res<View>,
    assets: Res<BitAssets>,
    mut bits: Query<(Entity, &mut Bit, &mut Transform)>,
    mut puffs: Query<&mut MeshMaterial3d<Plain>, With<Bit>>,
    mut flashes: Query<(Entity, &mut Flash, Option<&mut PointLight>)>,
    mut sparks: Query<(&Drift, &mut Transform), Without<Bit>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut b, mut t) in &mut bits {
        b.age += dt;
        if b.age > b.life {
            cmd.entity(e).despawn();
            continue;
        }
        let k = b.age / b.life;
        if b.dust {
            b.vel *= 1.0 - (3.0 * dt).min(1.0);
            t.translation += b.vel * dt;
            t.scale = Vec3::splat(b.size * (0.5 + 1.3 * k.sqrt()));
            t.rotation = look.cam.rotation * Quat::from_rotation_z(b.spin.z + k * 0.6);
            if let Ok(mut m) = puffs.get_mut(e) {
                let set = match (b.flame, b.steam) {
                    (true, _) => &assets.flames,
                    (_, true) => &assets.steams,
                    _ => &assets.puffs,
                };
                let want = &set[(k * 6.0) as usize % 6];
                if m.0 != *want {
                    m.0 = want.clone();
                }
            }
        } else {
            b.vel.y -= 13.0 * dt;
            t.translation += b.vel * dt;
            let floor = view.sim.soil.at(t.translation) + b.size * 0.3;
            if t.translation.y < floor {
                t.translation.y = floor;
                b.vel = vec3(b.vel.x * 0.55, -b.vel.y * 0.32, b.vel.z * 0.55);
                b.spin *= 0.4;
                if b.vel.length() < 0.5 {
                    b.vel = Vec3::ZERO;
                    b.spin = Vec3::ZERO;
                }
            }
            if b.spin != Vec3::ZERO {
                t.rotate(Quat::from_scaled_axis(b.spin * dt));
            }
            t.scale = Vec3::splat(b.size * ((1.0 - k) * 4.0).min(1.0));
        }
    }
    for (d, mut t) in &mut sparks {
        t.translation += d.0 * dt;
    }
    for (e, mut f, l) in &mut flashes {
        f.life += dt;
        if f.life >= f.max {
            cmd.entity(e).despawn();
        } else if let Some(mut l) = l {
            l.intensity = f.power * (1.0 - f.life / f.max);
        }
    }
}
