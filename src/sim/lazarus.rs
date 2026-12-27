//! Lazzaro: nel lancio si passa il mirino sui resti dei nemici e si raccolgono, sospesi a mezz'aria; il clic li fa volare insieme, e la
//! materia si rimonta in un soldato. Più ce n'è, più è alto. Combatte da solo, si tira addosso i nemici che ha vicino
//! e quando ha finito ridà a terra gli stessi resti.
use super::flayed::flat;
use super::gloom;
use super::model::{add, both, bx, cap, ell, groove, hoop};
use super::voxel::{Grid, mat};
use super::{ARENA, Body, Chunk, DT, Ev, Group, Out, Shot, Snd, Way, World};
use bevy::math::{Mat3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Quanto lontano arriva il mirino che raccoglie, e quanto è largo da vicino.
const FAR: f32 = 30.0;
const NEAR: f32 = 0.55;
/// Litri di uno scorticato intero; quanti ne servono almeno e oltre quanti non cresce più.
const ONE: f32 = 240.0;
const LEAST: f32 = 0.4;
const MOST: f32 = 13.0;
/// A che altezza restano sospesi i resti raccolti.
const HOVER: f32 = 1.5;
/// Alto quanto, al minimo e al massimo.
pub const TALL: (f32, f32) = (1.7, 4.5);
/// Secondi per montarsi, e per disfarsi. Quelli per cui combatte crescono con la taglia.
pub const RISE: f32 = 1.7;
const FALL: f32 = 0.7;
/// Il modello è scolpito a questa altezza, e ogni soldato lo vede ingrandito o rimpicciolito.
pub const MODEL: f32 = 3.0;
const FIST: Shot = Shot { way: Way::Burst, radius: 0.6, wide: 1.1, power: 10.0, force: 10.0, pierce: 4.0, crack: 0.6, heat: 0.0 };

pub enum Sign {
    Call { at: Vec3, h: f32 },
    /// Un pezzo è arrivato al suo posto.
    Join { at: Vec3 },
    Up { at: Vec3, h: f32 },
    Step { at: Vec3, h: f32 },
    Swing { at: Vec3, h: f32 },
    /// La botta dall'alto è arrivata a terra.
    Slam { at: Vec3, r: f32 },
    Fall { at: Vec3, h: f32 },
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Di taglio, da destra a sinistra e ritorno.
    Left,
    Right,
    Down,
}
struct Blow {
    kind: Kind,
    /// Da 0 a 1.
    u: f32,
    dir: Vec3,
    cut: bool,
    seen: BTreeMap<u32, u32>,
}
/// Un resto in volo verso il punto del corpo che diventerà.
struct Morsel {
    body: Body,
    from: Pose,
    part: usize,
    wait: f32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Rise,
    Live,
    Fall,
}
pub struct Soldier {
    pub who: usize,
    /// Quanto è alto, in metri.
    pub h: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub phase: Phase,
    pub t: f32,
    /// Secondi che gli restano; ogni botta presa li fa correre fino al doppio.
    pub life: f32,
    hurt: f32,
    vel: Vec3,
    /// A che punto è il passo, e quanto è deciso.
    stride: f32,
    pace: f32,
    blow: Option<Blow>,
    combo: u8,
    prey: Option<Vec3>,
    /// Da quanto un muro lo ferma.
    stuck: f32,
    feed: Vec<Morsel>,
    /// La materia di cui è fatto: torna a terra quando ha finito.
    stuff: Vec<Grid>,
    /// Il corpo comincia dai piedi; finché si monta se ne vedono i primi.
    parts: Vec<Body>,
    shown: usize,
}
impl Soldier {
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.parts[..self.shown].iter().chain(self.feed.iter().map(|m| &m.body))
    }
    pub fn reach(&self) -> f32 {
        self.h * 1.02
    }
    pub fn standing(&self) -> bool {
        self.phase == Phase::Live
    }
    /// Il petto: è lì che lo prendono.
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.h * 0.55
    }
    fn front(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }
    /// Una ferita gli toglie tempo.
    pub(super) fn wound(&mut self, dmg: f32) {
        self.hurt = (self.hurt + dmg * 0.09 / self.h).min(1.0);
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Quanto cresce con la materia raccolta, in scorticati interi.
pub fn height(bulk: f32) -> f32 {
    (1.88 * bulk.max(0.0).cbrt()).clamp(TALL.0, TALL.1)
}

// ------------------------------------------------------------------ il modello, alto 1

const HIP: f32 = 0.075;
const THIGH: f32 = 0.225;
const SHIN: f32 = 0.205;
const ANKLE: f32 = 0.04;
const SHOULDER: Vec3 = vec3(0.172, 0.285, 0.0);
const NECK: Vec3 = vec3(0.0, 0.345, -0.01);
pub const ARM: f32 = 0.155;
/// Piedi e stinchi, cosce, busto, braccia, testa, spada: è anche l'ordine in cui si monta.
const PARTS: usize = 11;
const SHINS: usize = 0;
const THIGHS: usize = 2;
const TRUNK: usize = 4;
const ARMS: usize = 5;
const HANDS: usize = 7;
const HEAD: usize = 9;
const SWORD: usize = 10;

fn part(lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    let shape = |p: Vec3| {
        let (m, d) = f(p / MODEL);
        (m, d * MODEL)
    };
    Grid::sculpt(lo * MODEL, hi * MODEL, 0.040, shape).stamp()
}
/// Lo stinco: uno schinchiere d'osso con la cresta, e il piede che è un artiglio.
fn shin() -> Grid {
    part(vec3(-0.08, -0.26, -0.15), vec3(0.08, 0.07, 0.09), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, vec3(0.0, 0.0, 0.004), vec3(0.0, -SHIN, 0.0), 0.040, 0.026));
        o = add(o, mat::MUSCLE, ell(p, vec3(0.0, -0.065, 0.022), vec3(0.036, 0.065, 0.034)));
        let plate = (cap(p, vec3(0.0, 0.0, -0.014), vec3(0.0, -0.17, -0.012), 0.046, 0.034)).max(p.z + 0.004);
        o = add(o, mat::PLATE, plate - 0.010 * (1.0 - p.x.abs() / 0.02).max(0.0));
        o = add(o, mat::BONE, cap(p, vec3(0.0, 0.020, -0.035), vec3(0.0, 0.058, -0.052), 0.026, 0.006));
        o = add(o, mat::BONE, cap(p, vec3(0.0, -0.215, 0.03), vec3(0.0, -0.222, -0.03), 0.032, 0.026));
        for x in [-0.030f32, 0.0, 0.030] {
            o = add(o, mat::PLATE, cap(p, vec3(x * 0.7, -0.222, -0.03), vec3(x * 1.4, -0.236, -0.115), 0.021, 0.007));
        }
        o
    })
}
fn thigh() -> Grid {
    part(vec3(-0.09, -0.26, -0.10), vec3(0.09, 0.06, 0.09), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -THIGH, 0.0), 0.060, 0.042));
        o = add(o, mat::SINEW, hoop(p, vec3(0.0, -0.19, 0.0), Vec3::Y, 0.044, 0.008));
        let plate = ell(p, vec3(0.0, -0.10, -0.028), vec3(0.058, 0.100, 0.050)).max(p.z + 0.012);
        add(o, mat::PLATE, plate + groove(p.y + 0.10 + p.x.abs() * 0.5, 0.007, 0.006))
    })
}
/// Il busto: carne viva dentro una gabbia di costole che fa da corazza, e la luce che si vede in mezzo.
fn trunk() -> Grid {
    part(vec3(-0.22, -0.18, -0.16), vec3(0.22, 0.40, 0.19), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, ell(p, vec3(0.0, 0.215, 0.0), vec3(0.150, 0.150, 0.095)));
        o = add(o, mat::MUSCLE, cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, 0.16, 0.0), 0.070, 0.082));
        o = add(o, mat::MUSCLE, ell(p, vec3(0.0, 0.0, 0.0), vec3(0.108, 0.060, 0.074)));
        o = add(o, mat::MUSCLE, cap(p, vec3(-0.15, 0.295, 0.01), vec3(0.15, 0.295, 0.01), 0.052, 0.052));
        o = add(o, mat::SINEW, cap(p, vec3(0.0, 0.28, 0.0), vec3(0.0, 0.36, -0.01), 0.055, 0.042));
        // le costole girano attorno e si aprono sul petto
        let l = vec3(p.x / 0.168, (p.y - 0.215) / 0.172, p.z / 0.116).length();
        for k in 0..5 {
            let y = 0.105 + 0.046 * k as f32 + p.x.abs() * 0.22;
            let rib = both((l - 1.0).abs() * 0.11 - 0.016, (p.y - y).abs() - 0.015);
            o = add(o, mat::PLATE, rib.max(0.020 - p.x.abs().max(p.z * 9.0)));
        }
        // lo sterno a croce, col fuoco dietro
        o = add(o, mat::FIRE, ell(p, vec3(0.0, 0.215, -0.085), vec3(0.030, 0.090, 0.028)));
        o = add(o, mat::BRASS, bx(p, vec3(0.0, 0.215, -0.116), vec3(0.011, 0.105, 0.010), 0.003));
        o = add(o, mat::BRASS, bx(p, vec3(0.0, 0.258, -0.116), vec3(0.055, 0.011, 0.010), 0.003));
        // la schiena: vertebre con la punta
        for k in 0..6 {
            let y = 0.02 + 0.055 * k as f32;
            let z = 0.066 + 0.036 * (k as f32 / 5.0 * PI).sin();
            o = add(o, mat::BONE, cap(p, vec3(0.0, y, z), vec3(0.0, y - 0.018, z + 0.055), 0.022, 0.005));
        }
        // la cinta, e tre lame d'osso davanti e dietro al posto della tunica
        o = add(o, mat::BRASS, both((vec2(p.x / 0.112, p.z / 0.084).length() - 1.0).abs() * 0.09 - 0.012, (p.y - 0.045).abs() - 0.017));
        for (x, z, long) in [(0.0f32, -0.080f32, 0.165f32), (-0.072, -0.058, 0.115), (0.072, -0.058, 0.115), (0.0, 0.080, 0.15)] {
            let q = p - vec3(x, 0.03, z);
            let wide = 0.036 * (1.0 + q.y / long).max(0.0).sqrt();
            let blade = both(both(q.x.abs() - wide, (q.z - q.y * 0.18 * z.signum()).abs() - 0.010), (q.y + long * 0.5).abs() - long * 0.5);
            o = add(o, mat::PLATE, blade + groove(q.x, 0.006, 0.005));
        }
        o
    })
}
/// Il braccio, con lo spallaccio: un guscio d'osso orlato d'ottone.
fn arm() -> Grid {
    part(vec3(-0.12, -0.19, -0.12), vec3(0.12, 0.13, 0.12), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -ARM, 0.0), 0.046, 0.034));
        let q = p - vec3(0.0, 0.004, 0.0);
        // tre lamine, ognuna un po' più larga di quella sopra
        let step = 0.010 * ((0.070 - q.y) / 0.030).floor().clamp(0.0, 3.0);
        let wide = 0.072 + step;
        let shell = (vec3(q.x / wide, q.y / 0.074, q.z / wide).length() - 1.0) * 0.072;
        o = add(o, mat::PLATE, both(shell, -q.y - 0.022));
        o = add(o, mat::BRASS, both(shell.abs() - 0.009, (q.y + 0.020).abs() - 0.010));
        for z in [-0.045f32, 0.045] {
            o = add(o, mat::BONE, cap(p, vec3(0.0, 0.055, z), vec3(0.0, 0.112, z * 1.7), 0.020, 0.004));
        }
        o
    })
}
fn hand() -> Grid {
    part(vec3(-0.07, -0.22, -0.08), vec3(0.07, 0.06, 0.07), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -ARM, 0.0), 0.034, 0.026));
        let guard = cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, -0.125, 0.0), 0.047, 0.036);
        o = add(o, mat::PLATE, guard.max(p.z - 0.012) + groove(p.y + 0.07, 0.007, 0.006));
        o = add(o, mat::BONE, cap(p, vec3(0.0, 0.0, 0.02), vec3(0.0, 0.035, 0.052), 0.020, 0.005));
        // il pugno, chiuso su un'impugnatura che va da dietro in avanti
        o = add(o, mat::BONE, bx(p, vec3(0.0, -ARM - 0.012, 0.0), vec3(0.034, 0.034, 0.036), 0.014));
        for z in [-0.024f32, -0.008, 0.008, 0.024] {
            o = add(o, mat::PLATE, cap(p, vec3(-0.030, -ARM - 0.036, z), vec3(0.024, -ARM - 0.044, z), 0.010, 0.009));
        }
        o
    })
}
/// L'elmo d'osso con la feritoia a croce, e l'aureola dietro con i suoi raggi.
fn head() -> Grid {
    part(vec3(-0.18, -0.03, -0.13), vec3(0.18, 0.30, 0.12), |p| {
        let mut o = add((0, 9.0), mat::SINEW, cap(p, vec3(0.0, -0.01, 0.0), vec3(0.0, 0.05, 0.0), 0.040, 0.044));
        let c = p - vec3(0.0, 0.085, -0.008);
        let bone = ell(c, Vec3::ZERO, vec3(0.068, 0.086, 0.080)) - 0.010 * (1.0 - c.x.abs() / 0.014).max(0.0);
        // il mento a punta
        let jaw = cap(c, vec3(0.0, -0.03, -0.035), vec3(0.0, -0.085, -0.062), 0.044, 0.012);
        let slit = both(c.x.abs() - 0.044, (c.y - 0.006).abs() - 0.010).min(both(c.x.abs() - 0.008, (c.y + 0.020).abs() - 0.050)).max(c.z + 0.03);
        o = add(o, mat::FIRE, ell(c, vec3(0.0, -0.01, -0.012), vec3(0.052, 0.060, 0.064)));
        o = add(o, mat::PLATE, bone.min(jaw).max(-slit));
        o = add(o, mat::BRASS, both((bone).abs() - 0.008, (c.y - 0.040).abs() - 0.008));
        // l'aureola
        let q = p - vec3(0.0, 0.135, 0.075);
        let r = vec2(q.x, q.y).length();
        o = add(o, mat::HALO, both((r - 0.108).abs() - 0.012, q.z.abs() - 0.010));
        let a = ((q.y.atan2(q.x) / TAU * 12.0).fract() + 1.0).fract() - 0.5;
        let ray = both((a * r * TAU / 12.0).abs() - 0.011 * (1.0 - (r - 0.118) / 0.045).clamp(0.0, 1.0), q.z.abs() - 0.007);
        o = add(o, mat::BRASS, both(ray, both(r - 0.160, 0.112 - r)));
        add(o, mat::BRASS, cap(p, vec3(0.0, 0.10, 0.05), vec3(0.0, 0.135, 0.075), 0.014, 0.012).max(-0.09 + r))
    })
}
/// Uno spadone d'osso, la punta verso +y: una spina dorsale affilata con un filo di luce dentro.
fn sword() -> Grid {
    part(vec3(-0.12, -0.11, -0.03), vec3(0.12, 0.80, 0.03), |p| {
        let mut o = add((0, 9.0), mat::HIDE, cap(p, vec3(0.0, -0.075, 0.0), vec3(0.0, 0.055, 0.0), 0.013, 0.013));
        o = add(o, mat::BRASS, ell(p, vec3(0.0, -0.088, 0.0), vec3(0.021, 0.018, 0.021)));
        o = add(o, mat::BRASS, cap(p, vec3(-0.095, 0.082, 0.0), vec3(0.0, 0.062, 0.0), 0.010, 0.017));
        o = add(o, mat::BRASS, cap(p, vec3(0.095, 0.082, 0.0), vec3(0.0, 0.062, 0.0), 0.010, 0.017));
        let y = p.y - 0.07;
        // denti radi lungo il filo, più fitti verso la guardia
        let tooth = ((y / 0.085).fract() - 0.35).abs() * 0.016;
        let tip = ((0.72 - y) / 0.16).clamp(0.0, 1.0).sqrt();
        let wide = (0.056 - tooth) * tip;
        let thick = 0.018 * (1.0 - (p.x.abs() / wide.max(0.001)).min(1.0) * 0.85);
        let blade = both(both(p.x.abs() - wide, p.z.abs() - thick), (y - 0.36).abs() - 0.36);
        o = add(o, mat::PLATE, blade);
        add(o, mat::FIRE, both(both(p.x.abs() - 0.008, p.z.abs() - 0.021), (y - 0.29).abs() - 0.25))
    })
}
/// I pezzi nell'ordine di `PARTS`.
pub fn grids() -> &'static [Grid; PARTS] {
    static ALL: OnceLock<[Grid; PARTS]> = OnceLock::new();
    ALL.get_or_init(|| {
        let [a, b, c, d, e, f, g] = std::thread::scope(|s| {
            [shin, thigh, trunk, arm, hand, head, sword].map(|f| s.spawn(f)).map(|j| j.join().unwrap())
        });
        [a.clone(), a, b.clone(), b, c, d.clone(), d, e.clone(), e, f, g]
    })
}

// ------------------------------------------------------------------ la posa

/// Il verso di un osso che va lungo -y, con la faccia verso `front`.
fn along(d: Vec3, front: Vec3) -> Quat {
    let y = -d.normalize_or(Vec3::NEG_Y);
    let x = y.cross(-front).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}
/// Due ossa da `a` a `b`: dove sta la giuntura in mezzo, piegata verso `pole`, e dove si arriva davvero.
fn bend(a: Vec3, b: Vec3, (l, m): (f32, f32), pole: Vec3) -> (Vec3, Vec3) {
    let d = (b - a).normalize_or(Vec3::NEG_Y);
    let far = a.distance(b).clamp((l - m).abs() + 0.01, (l + m) * 0.998);
    let x = (far * far + l * l - m * m) / (2.0 * far);
    let out = (pole - d * pole.dot(d)).normalize_or(Vec3::X);
    (a + d * x + out * (l * l - x * x).max(0.0).sqrt(), a + d * far)
}
/// Dove sta la mano della spada, e dove punta la lama, a `u` del colpo.
fn guard(blow: Option<(Kind, f32)>, sway: f32) -> (Vec3, Vec3, f32, f32) {
    // a riposo lo spadone sta in spalla
    let rest = (vec3(0.200, 0.600 + 0.010 * sway, -0.130), vec3(0.10, 0.62, 0.62).normalize());
    let Some((kind, u)) = blow else { return (rest.0, rest.1, 0.0, 0.0) };
    // si carica piano, parte di scatto, finisce oltre e torna
    let go = ((u - 0.38) / 0.20).clamp(0.0, 1.0);
    let go = go * go * (3.0 - 2.0 * go) + 0.10 * ease((u - 0.55) / 0.2);
    let hold = ease(u / 0.30) * (1.0 - ease((u - 0.78) / 0.22));
    let (hand, dir, twist, lean) = match kind {
        Kind::Left | Kind::Right => {
            let s = if kind == Kind::Left { 1.0 } else { -1.0 };
            let a = s * (1.95 - 3.6 * go);
            let low = -0.42 + 0.35 * (go * 2.0 - 1.0).abs();
            let d = vec3(a.sin(), low, -a.cos()).normalize();
            (vec3(0.06, 0.60, -0.08) + d * 0.22, d, -a * 0.42, 0.16)
        }
        Kind::Down => {
            let a = -0.75 + 2.85 * go;
            let d = vec3(0.10 - 0.10 * go, a.cos(), -a.sin()).normalize();
            (vec3(0.06, 0.66, -0.10) + d * 0.20, d, 0.0, -0.18 + 0.75 * go)
        }
    };
    (rest.0.lerp(hand, hold), (rest.1.lerp(dir, hold)).normalize_or(dir), twist * hold, lean * hold)
}

struct Stance {
    stride: f32,
    pace: f32,
    blow: Option<(Kind, f32)>,
    /// 0 in piedi, 1 in ginocchio.
    low: f32,
    /// Quanto è più alta la terra sotto i due piedi, in altezze.
    ground: [f32; 2],
}
/// Tutti i pezzi, coi piedi nell'origine e il petto verso -z, alti 1.
fn pose(s: &Stance) -> [(Vec3, Quat); PARTS] {
    let mut all = [(Vec3::ZERO, Quat::IDENTITY); PARTS];
    let beat = s.stride;
    let sway = beat.sin() * s.pace;
    let (hand, blade, twist, lean) = guard(s.blow, (beat * 2.0).sin() * s.pace);
    let sunk = s.ground[0].min(s.ground[1]);
    let bob = 0.014 * (beat * 2.0).cos() * s.pace - 0.03 * s.pace;
    let hips = vec3(0.012 * sway, 0.455 + bob + sunk - 0.20 * s.low - 0.10 * lean.max(0.0), 0.03 * lean.max(0.0));
    let turn = Quat::from_rotation_y(twist * 0.35 + 0.10 * sway);
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let x = (beat / TAU + if k == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        // sei decimi del passo il piede sta fermo a terra, poi va avanti sollevato
        let (z, up) = if x < 0.6 {
            (-1.0 + 2.0 * x / 0.6, 0.0)
        } else {
            let u = (x - 0.6) / 0.4;
            (1.0 - 2.0 * ease(u), (u * PI).sin())
        };
        let plant = if s.blow.is_some() { 0.10 * side } else { 0.0 };
        let ball = vec3(
            side * (HIP + 0.025 + 0.02 * s.low),
            ANKLE + s.ground[k] + up * 0.085 * s.pace,
            z * 0.17 * s.pace + plant * (1.0 - s.pace) - 0.02 + if side < 0.0 { -0.10 * s.low } else { 0.10 * s.low },
        );
        let hip = hips + turn * vec3(side * HIP, 0.0, 0.0);
        let (knee, ankle) = bend(hip, ball, (THIGH, SHIN), vec3(side * 0.25, 0.0, -1.0));
        all[THIGHS + k] = (hip, along(knee - hip, Vec3::NEG_Z));
        all[SHINS + k] = (knee, along(ankle - knee, Vec3::NEG_Z));
    }
    let tilt = 0.10 * s.pace + 0.45 * s.low + lean;
    let chest = Quat::from_rotation_y(twist - 0.12 * sway) * Quat::from_rotation_x(-tilt) * Quat::from_rotation_z(0.03 * sway);
    all[TRUNK] = (hips, chest);
    let level = Quat::from_rotation_y(twist * 0.3);
    all[HEAD] = (hips + chest * NECK, level * Quat::from_rotation_x(-tilt * 0.35));
    // la mano segue il busto quando si china
    let down = hips - Vec3::Y * 0.455;
    let grip = hand + down;
    let left = {
        let swing = vec3(-0.235, 0.43, -0.05 - 0.10 * sway);
        let open = vec3(-0.27, 0.60, 0.10);
        swing.lerp(open, if s.blow.is_some() { 1.0 } else { 0.0 }) + down
    };
    for (k, (side, to)) in [(1.0f32, grip), (-1.0, left)].into_iter().enumerate() {
        let from = hips + chest * (SHOULDER * vec3(side, 1.0, 1.0));
        let pole = vec3(side * 0.8, -0.7, 0.55);
        let (elbow, fist) = bend(from, to, (ARM, ARM + 0.012), pole);
        all[ARMS + k] = (from, along(elbow - from, Vec3::NEG_Z));
        // il dorso della mano guarda da dove viene la lama
        let face = if k == 0 { blade } else { Vec3::NEG_Z };
        all[HANDS + k] = (elbow, along(fist - elbow, face));
        if k == 0 {
            let y = blade;
            let x = y.cross(Vec3::Y).cross(y).normalize_or(Vec3::X);
            // il filo della lama va nel verso del colpo
            let edge = if matches!(s.blow, Some((Kind::Down, _)) | None) { x } else { x.cross(y) };
            all[SWORD] = (fist, Quat::from_mat3(&Mat3::from_cols(edge, y, edge.cross(y))));
        }
    }
    all
}

// ------------------------------------------------------------------ nel mondo

/// Un resto di nemico, non una maceria.
fn flesh(c: &Chunk) -> bool {
    use mat::*;
    let of = |m| matches!(m, PLATE | TAR | FLESH | BONE | EYE | MAW | SCORCH | MUSCLE | MUSCLE_Z | SINEW | HEART | GLUE | BLISTER);
    of(c.main) && !c.body.grid.lair
}
/// Quanta materia c'è in un resto, in scorticati interi.
fn bulk(g: &Grid) -> f32 {
    g.count as f32 * g.size.powi(3) * 1000.0 / ONE
}

impl World {
    /// Il mirino passa sui resti: quelli che tocca restano raccolti finché si sta nel lancio.
    pub(super) fn glean(&mut self, i: usize, ray_o: Vec3, ray_d: Vec3) {
        let me = self.players[i].pos;
        let far = self.sight(i, ray_o, ray_d).map_or(FAR, |s| s.0.distance(ray_o) + 2.0);
        let mut heap = std::mem::take(&mut self.players[i].halo.heap);
        heap.retain(|id| self.chunks.iter().any(|c| c.body.id == *id));
        let mut sum: f32 = self.chunks.iter().filter(|c| heap.contains(&c.body.id)).map(|c| bulk(&c.body.grid)).sum();
        let mut new = vec![];
        for c in self.chunks.iter().filter(|c| flesh(c)) {
            let at = c.body.pose.translation;
            let l = (at - ray_o).dot(ray_d);
            let g = &c.body.grid;
            let r = g.dims.as_vec3().max_element() * g.size * 0.35 + NEAR + 0.02 * l;
            if l > 0.0 && l < far && at.distance(me) < FAR && (ray_o + ray_d * l).distance(at) < r && !heap.contains(&c.body.id) {
                new.push(c.body.id);
            }
        }
        // toccato un pezzo, viene tutto ciò a cui è ancora attaccato
        let mut k = 0;
        while k < new.len() {
            for l in &self.links {
                let [a, b] = l.ends.map(|e| e.0);
                for (a, b) in [(a, b), (b, a)] {
                    if a == new[k] && !new.contains(&b) && !heap.contains(&b) {
                        new.push(b);
                    }
                }
            }
            k += 1;
        }
        for id in new {
            if sum >= MOST {
                break;
            }
            let Some(c) = self.chunk(id) else { continue };
            sum += bulk(&self.chunks[c].body.grid);
            heap.push(id);
        }
        // ciò che è raccolto si stacca da terra e resta sospeso: nel grano alto non si vedrebbe
        for c in self.chunks.iter().filter(|c| heap.contains(&c.body.id)) {
            let at = c.body.pose.translation;
            let up = self.soil.at(at) + HOVER + 0.15 * (self.time * 2.0 + c.body.id as f32).sin() - at.y;
            let b = &mut self.phys.bodies[c.rb];
            b.set_linvel(vec3(0.0, (up * 5.0).clamp(-2.0, 3.5), 0.0), true);
            b.set_angvel(b.angvel() * 0.9, true);
        }
        self.players[i].halo.heap = heap;
    }
    /// Dove si alzerebbe il soldato con ciò che si è raccolto, e quanto alto. Niente se la materia non basta.
    pub fn muster(&self, i: usize) -> Option<(Vec3, f32)> {
        let heap = &self.players[i].halo.heap;
        let (mut mid, mut sum) = (Vec3::ZERO, 0.0);
        for c in self.chunks.iter().filter(|c| heap.contains(&c.body.id)) {
            let b = bulk(&c.body.grid);
            mid += c.body.pose.translation * b;
            sum += b;
        }
        (sum >= LEAST).then(|| (self.stand(mid / sum), height(sum)))
    }
    /// Monta il soldato coi resti raccolti. Uno alla volta per ciascuno.
    pub fn call_lazarus(&mut self, who: usize) -> bool {
        if self.soldiers.iter().any(|s| s.who == who) {
            return false;
        }
        let Some((pos, h)) = self.muster(who) else { return false };
        let heap = std::mem::take(&mut self.players[who].halo.heap);
        let mut feed: Vec<Morsel> = vec![];
        for id in heap {
            let Some(k) = self.chunk(id) else { continue };
            let body = self.remove_chunk(k);
            feed.push(Morsel { from: body.pose, body, part: 0, wait: 0.0 });
        }
        // arrivano per primi i più vicini, e fanno le gambe
        feed.sort_by(|a, b| a.from.translation.distance(pos).total_cmp(&b.from.translation.distance(pos)));
        let n = feed.len();
        for (k, m) in feed.iter_mut().enumerate() {
            let u = k as f32 / n as f32;
            (m.part, m.wait) = ((u * PARTS as f32) as usize, u * (RISE - 1.0));
        }
        let me = self.players[who].pos;
        let out = flat(pos - me).normalize_or(Vec3::NEG_Z);
        let parts = grids()
            .iter()
            .map(|g| {
                self.ids += 1;
                let mut b = Body::new(self.ids, g.clone(), Pose::IDENTITY);
                b.lens = Some((h / MODEL, pos));
                b
            })
            .collect();
        self.ev.push(Ev::Lazarus(Sign::Call { at: pos, h }));
        self.soldiers.push(Soldier {
            who,
            h,
            pos,
            yaw: (-out.x).atan2(-out.z),
            phase: Phase::Rise,
            t: 0.0,
            life: 15.0 + 5.0 * h,
            hurt: 0.0,
            vel: Vec3::ZERO,
            stride: 0.0,
            pace: 0.0,
            blow: None,
            combo: 0,
            prey: None,
            stuck: 0.0,
            feed,
            stuff: vec![],
            parts,
            shown: 0,
        });
        true
    }

    pub(super) fn run_soldiers(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.soldiers) {
            s.t += DT;
            match s.phase {
                Phase::Rise => {
                    if s.t >= RISE {
                        (s.phase, s.t) = (Phase::Live, 0.0);
                        out.ev.push(Ev::Lazarus(Sign::Up { at: s.pos, h: s.h }));
                        out.ev.push(Ev::Sound(Snd::Roar, s.center(), 1.4));
                    }
                }
                Phase::Live => {
                    s.life -= DT * (1.0 + s.hurt);
                    s.hurt = (s.hurt - 0.8 * DT).max(0.0);
                    self.march(&mut s, out);
                    if s.life <= 0.0 && s.blow.is_none() {
                        (s.phase, s.t) = (Phase::Fall, 0.0);
                    }
                }
                Phase::Fall => {
                    s.pace *= 1.0 - 4.0 * DT;
                    if s.t >= FALL {
                        self.undo(s, out);
                        continue;
                    }
                }
            }
            self.dress(&mut s, out);
            self.soldiers.push(s);
        }
    }
    /// Ridà alla terra i resti di cui era fatto.
    fn undo(&mut self, mut s: Soldier, out: &mut Out) {
        out.ev.push(Ev::Lazarus(Sign::Fall { at: s.pos, h: s.h }));
        let n = s.stuff.len().max(1) as f32;
        let all = std::mem::take(&mut s.stuff);
        for (k, g) in all.into_iter().enumerate() {
            let a = k as f32 * 2.4;
            let dir = vec3(a.cos(), 0.0, a.sin());
            let at = s.pos + Vec3::Y * s.h * (0.1 + 0.7 * k as f32 / n) + dir * s.h * 0.14;
            let vel = dir * (1.5 + 2.0 * self.rng.f()) + Vec3::Y * (1.0 + 2.5 * self.rng.f());
            let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 4.0;
            out.groups.push(Group { items: vec![(g, Pose::from_translation(at))], links: vec![], vel, ang });
        }
    }
    /// Mette ogni pezzo al suo posto, e porta quelli che stanno ancora arrivando.
    fn dress(&mut self, s: &mut Soldier, out: &mut Out) {
        let (h, rot) = (s.h, Quat::from_rotation_y(s.yaw));
        let ground = [1.0, -1.0].map(|k| {
            let p = s.pos + rot * vec3(k * HIP * h, 0.0, 0.0);
            ((self.soil.on(p).y - s.pos.y) / h).clamp(-0.10, 0.10)
        });
        let low = match s.phase {
            Phase::Rise => 1.0 - ease((s.t - RISE + 0.45) / 0.45),
            Phase::Live => 0.0,
            Phase::Fall => ease(s.t / FALL),
        };
        let blow = s.blow.as_ref().map(|b| (b.kind, b.u));
        let all = pose(&Stance { stride: s.stride, pace: s.pace, blow, low, ground });
        // ogni pezzo spunta quando la sua carne è arrivata
        let ready = |k: usize| RISE - 0.95 + 0.055 * k as f32;
        s.shown = if s.phase == Phase::Rise { (0..PARTS).filter(|k| s.t > ready(*k)).count() } else { PARTS };
        for (k, (b, (at, q))) in s.parts.iter_mut().zip(all).enumerate() {
            let grow = if s.phase == Phase::Rise {
                let u = ((s.t - ready(k)) / 0.22).clamp(0.0, 1.0);
                (0.25 + 0.75 * u + 0.35 * (u * PI).sin() * (1.0 - u)).max(0.05)
            } else {
                1.0
            };
            let (was, base) = b.lens.unwrap();
            let k = h / MODEL * grow;
            let world = s.pos + rot * at * h;
            let pose = Pose::from_parts((world - base) / k, rot * q);
            // la misura è cambiata: anche il passo di prima va riletto in quella nuova
            b.prev = Pose::from_parts(b.pose.translation * (was / k), b.pose.rotation);
            (b.pose, b.lens) = (pose, Some((k, base)));
            if b.prev.translation.distance(pose.translation) * k > 3.0 {
                b.prev = pose;
            }
        }
        let t = s.t;
        let mut k = 0;
        while k < s.feed.len() {
            let m = &mut s.feed[k];
            m.body.prev = m.body.pose;
            let u = if s.phase == Phase::Rise { ((t - m.wait) / 0.55).max(0.0) } else { 1.0 };
            let to = s.pos + rot * all[m.part].0 * h;
            if u >= 1.0 {
                let m = s.feed.swap_remove(k);
                s.stuff.push(m.body.grid);
                out.ev.push(Ev::Lazarus(Sign::Join { at: to }));
                continue;
            }
            // si staccano da terra, girano attorno e si chiudono sul posto
            let from = m.from.translation;
            let v = u * u * (3.0 - 2.0 * u);
            let side = flat(to - from).cross(Vec3::Y) * 0.35 * (u * PI).sin();
            let at = from.lerp(to, v) + side + Vec3::Y * (u * PI).sin() * (0.5 + 0.30 * h);
            let spin = Quat::from_scaled_axis(vec3(2.0, 3.0, 1.0) * v * 2.4);
            m.body.pose = Pose::from_parts(at, spin * m.from.rotation);
            k += 1;
        }
    }

    /// Cammina verso il nemico più vicino e mena; senza nemici segue chi l'ha chiamato.
    fn march(&mut self, s: &mut Soldier, out: &mut Out) {
        let reach = s.reach();
        if self.tick % 6 == s.who as u32 % 6 || s.prey.is_none() && self.tick % 3 == 0 {
            // non corre dietro a chi vola fuori portata
            let near = self.foes().into_iter().filter(|f| f.at.y < s.pos.y + s.h * 1.25);
            let near = near.map(|f| f.at).filter(|p| p.distance(s.pos) < 30.0);
            s.prey = near.min_by(|a, b| a.distance(s.pos).total_cmp(&b.distance(s.pos)));
        }
        let me = self.players[s.who].pos;
        let (goal, stop) = match s.prey {
            Some(p) => (p, reach * 0.62),
            None => (me, 3.0 + s.h * 0.5),
        };
        let to = flat(goal - s.pos);
        let far = to.length();
        let turn = |yaw: &mut f32, d: Vec3, rate: f32| {
            let want = (-d.x).atan2(-d.z);
            let gap = (want - *yaw + PI).rem_euclid(TAU) - PI;
            *yaw += gap.clamp(-rate * DT, rate * DT);
        };
        let quick = 3.3 + 0.55 * s.h;
        let want = match (&s.blow, far > stop) {
            // il colpo se lo porta avanti
            (Some(b), _) if (0.30..0.58).contains(&b.u) => s.front() * quick * 0.55,
            (None, true) => to / far * quick,
            _ => Vec3::ZERO,
        };
        s.vel += (want - s.vel).clamp_length_max(16.0 * DT);
        if to != Vec3::ZERO && s.blow.as_ref().is_none_or(|b| b.u < 0.35) {
            turn(&mut s.yaw, to, 5.5);
        }
        s.pos += s.vel * DT;
        // i muri lo fermano, e lui li butta giù
        let r = 0.17 * s.h;
        match self.props.probe(s.pos, r, 0.22 * s.h, 0.9 * s.h) {
            Some((push, _)) => {
                s.stuck += DT;
                if s.stuck < 2.5 {
                    s.pos += push.with_y(0.0);
                }
                if s.blow.is_none() && s.stuck < 2.5 && want != Vec3::ZERO {
                    let dir = (-flat(push)).normalize_or(s.front());
                    s.yaw = (-dir.x).atan2(-dir.z);
                    s.blow = Some(Blow { kind: Kind::Down, u: 0.0, dir, cut: false, seen: BTreeMap::new() });
                }
            }
            None => s.stuck = (s.stuck - DT).max(0.0),
        }
        s.pos = gloom::hold(s.pos, 0.0).clamp(vec3(2.0 - ARENA, -99.0, 2.0 - ARENA), vec3(ARENA - 2.0, 99.0, ARENA - 2.0));
        let floor = self.soil.on(s.pos).y;
        s.pos.y += (floor - s.pos.y).clamp(-9.0 * DT, 6.0 * DT);
        // il passo è lungo quanto le gambe: i piedi non scivolano
        let speed = s.vel.length();
        s.pace += ((speed / quick).min(1.0) - s.pace) * (8.0 * DT);
        let was = (s.stride / PI).floor();
        s.stride += speed * DT * TAU * 0.6 / (0.34 * s.h);
        if (s.stride / PI).floor() != was && s.pace > 0.3 {
            out.ev.push(Ev::Lazarus(Sign::Step { at: s.pos, h: s.h }));
        }
        if s.blow.is_none() && s.prey.is_some() && far < reach * 0.85 {
            let kind = [Kind::Left, Kind::Right, Kind::Down][s.combo as usize % 3];
            s.combo += 1;
            s.blow = Some(Blow { kind, u: 0.0, dir: s.front(), cut: false, seen: BTreeMap::new() });
        }
        if let Some(mut b) = s.blow.take() {
            let was = b.u;
            b.u += DT / (0.80 + 0.12 * s.h);
            if was < 0.36 && b.u >= 0.36 {
                b.dir = s.front();
                out.ev.push(Ev::Lazarus(Sign::Swing { at: s.center(), h: s.h }));
            }
            if (0.38..0.64).contains(&b.u) {
                self.cleave(s, &mut b, out);
            }
            if b.u < 1.0 {
                s.blow = Some(b);
            }
        }
    }
    fn cleave(&mut self, s: &Soldier, b: &mut Blow, out: &mut Out) {
        let (pos, h, reach, dir) = (s.pos, s.h, s.reach(), b.dir);
        let right = dir.cross(Vec3::Y);
        // 1 è uno scorticato intero: il più piccolo lo ammazza, il più grande apre anche un Rigattiere
        let dmg = 1.1 + 0.5 * (h - TALL.0);
        if b.kind == Kind::Down {
            let at = self.soil.on(pos + dir * reach * 0.72);
            let r = 0.42 * h;
            if b.u < 0.55 {
                return;
            }
            let hit = |f: &super::miracle::Foe| {
                let d = flat(f.at - at);
                (d.length() < r + f.r && f.at.y < pos.y + h).then(|| (dmg * 1.6, d.normalize_or(dir) * 5.0 + Vec3::Y * 7.0))
            };
            self.reap(&mut b.seen, 6, hit, out);
            if !std::mem::replace(&mut b.cut, true) {
                out.ev.push(Ev::Lazarus(Sign::Slam { at, r }));
                // apre un varco grande abbastanza da passarci
                let inside = move |p: Vec3| {
                    let q = p - pos;
                    q.dot(right).abs() < 0.30 * h && (0.0..reach * 0.9).contains(&q.dot(dir)) && q.y > 0.08 * h && q.y < 1.08 * h
                };
                self.gouge(pos + dir * reach * 0.45, reach * 0.6, inside, move |_| dir * 8.0 + Vec3::Y * 2.0, out);
                self.scour(at, r, dir, 4.0, |_| 1.5, out);
                self.maul_throats(at + Vec3::Y * 0.5, r, &FIST, 3, out);
                self.blast_portals(at + Vec3::Y, r + 0.6, &FIST, out);
            }
            return;
        }
        // la lama gira: prende chi ha già passato
        let s = if b.kind == Kind::Left { 1.0 } else { -1.0 };
        let go = ((b.u - 0.38) / 0.20).clamp(0.0, 1.0);
        let edge = 1.95 - 3.6 * go * go * (3.0 - 2.0 * go);
        let hit = |f: &super::miracle::Foe| {
            let d = flat(f.at - pos);
            let a = s * d.dot(right).atan2(d.dot(dir));
            let on = d.length() < reach + f.r && f.at.y < pos.y + h * 1.15 && a >= edge && a < 2.0;
            let side = -right * s;
            on.then(|| (dmg, side * 7.0 + d.normalize_or(dir) * 4.0 + Vec3::Y * 5.0))
        };
        self.reap(&mut b.seen, 6, hit, out);
        if b.u > 0.48 && !std::mem::replace(&mut b.cut, true) {
            // il taglio che resta sui muri
            let inside = move |p: Vec3| {
                let q = p - pos;
                let l = flat(q).length();
                l < reach && q.dot(dir) > 0.0 && (q.y - h * (0.62 - 0.38 * l / reach)).abs() < 0.07 * h
            };
            self.gouge(pos + dir * reach * 0.5 + Vec3::Y * 0.4 * h, reach * 0.8, inside, move |_| -right * s * 8.0 + dir * 3.0, out);
            let tip = pos + dir * reach * 0.8 + Vec3::Y * 0.3 * h;
            self.maul_throats(tip, 0.3 * h, &FIST, 2, out);
            self.blast_portals(tip, 0.35 * h, &FIST, out);
        }
    }
}
