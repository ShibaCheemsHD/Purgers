//! Lazzaro: nel lancio si passa il mirino sui resti dei nemici e si raccolgono, sospesi a mezz'aria; il clic li fa volare insieme, e la
//! materia si rimonta in un golem gobbo dalle braccia enormi. Più ce n'è, più è alto. Combatte da solo, si tira addosso i nemici che ha vicino
//! e quando ha finito ridà a terra gli stessi resti.
use super::flayed::flat;
use super::gloom;
use super::model::{add, both, cap, ell};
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
    /// Trasformato: ogni uccisione lo fa crescere e durare.
    plus: bool,
    /// Quanto sta diventando alto.
    grow: f32,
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

pub const HIP: f32 = 0.090;
pub const THIGH: f32 = 0.185;
pub const SHIN: f32 = 0.165;
const ANKLE: f32 = 0.045;
/// Le spalle stanno avanti: è gobbo.
pub const SHOULDER: Vec3 = vec3(0.225, 0.385, -0.075);
pub const NECK: Vec3 = vec3(0.0, 0.390, -0.185);
/// Dove si apre la mandibola, dal collo.
pub const HINGE: Vec3 = vec3(0.0, -0.006, -0.040);
pub const ARM: f32 = 0.225;
pub const FORE: f32 = 0.235;
/// Piedi e stinchi, cosce, busto, braccia, avambracci con la mano, testa, mandibola: è anche l'ordine in cui si monta.
const PARTS: usize = 11;
const SHINS: usize = 0;
const THIGHS: usize = 2;
const TRUNK: usize = 4;
const ARMS: usize = 5;
const HANDS: usize = 7;
const HEAD: usize = 9;
const JAW: usize = 10;

// Qui c'è solo la massa di ogni pezzo: com'è fatta la carne si vede in `view/golem.rs`.
fn part(lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    let shape = |p: Vec3| {
        let (m, d) = f(p / MODEL);
        (m, d * MODEL)
    };
    Grid::sculpt(lo * MODEL, hi * MODEL, 0.040, shape).stamp()
}
fn shin() -> Grid {
    part(vec3(-0.10, -0.24, -0.17), vec3(0.10, 0.07, 0.10), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -SHIN, 0.0), 0.050, 0.036));
        o = add(o, mat::BONE, ell(p, vec3(0.0, 0.0, -0.040), vec3(0.036, 0.038, 0.026)));
        o = add(o, mat::MUSCLE, ell(p, vec3(0.0, -SHIN - 0.018, -0.030), vec3(0.055, 0.028, 0.075)));
        for x in [-0.038f32, 0.0, 0.038] {
            o = add(o, mat::BONE, cap(p, vec3(x, -SHIN - 0.020, -0.085), vec3(x * 1.4, -SHIN - 0.040, -0.140), 0.018, 0.006));
        }
        o
    })
}
fn thigh() -> Grid {
    part(vec3(-0.11, -0.24, -0.11), vec3(0.11, 0.08, 0.11), |p| add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -THIGH, 0.0), 0.078, 0.052)))
}
/// Il busto: una gobba di corpi, le costole aperte sul davanti e la luce in mezzo.
fn trunk() -> Grid {
    part(vec3(-0.36, -0.14, -0.26), vec3(0.36, 0.72, 0.36), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, ell(p, vec3(0.0, 0.330, -0.010), vec3(0.200, 0.170, 0.140)));
        o = add(o, mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, 0.20, 0.0), 0.110, 0.130));
        o = add(o, mat::MUSCLE, ell(p, vec3(0.03, 0.450, 0.050), vec3(0.200, 0.110, 0.140)));
        for x in [-1.0f32, 1.0] {
            o = add(o, mat::MUSCLE, ell(p, SHOULDER * vec3(x, 1.0, 1.0), vec3(0.080, 0.090, 0.085)));
        }
        o = add(o, mat::FIRE, ell(p, vec3(0.0, 0.250, -0.120), vec3(0.060, 0.080, 0.045)));
        for (a, b) in [
            (vec3(0.16, 0.46, 0.10), vec3(0.27, 0.68, 0.24)),
            (vec3(-0.10, 0.46, 0.12), vec3(-0.18, 0.70, 0.28)),
            (vec3(0.05, 0.36, 0.14), vec3(0.08, 0.52, 0.34)),
        ] {
            o = add(o, mat::BONE, cap(p, a, b, 0.028, 0.008));
        }
        o
    })
}
fn arm() -> Grid {
    part(vec3(-0.13, -0.30, -0.13), vec3(0.13, 0.13, 0.13), |p| {
        let o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -ARM, 0.0), 0.088, 0.052));
        add(o, mat::BONE, cap(p, vec3(0.0, -ARM, 0.02), vec3(0.0, -ARM + 0.02, 0.095), 0.024, 0.006))
    })
}
/// L'avambraccio destro finisce in quattro lame, il sinistro in una mazza d'ossa.
fn claw() -> Grid {
    part(vec3(-0.14, -0.52, -0.16), vec3(0.14, 0.08, 0.16), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -FORE, 0.0), 0.058, 0.056));
        o = add(o, mat::MUSCLE, ell(p, vec3(0.0, -FORE - 0.02, 0.0), vec3(0.046, 0.052, 0.082)));
        for k in 0..3 {
            let z = -0.062 + 0.062 * k as f32;
            let (a, b, c) = (vec3(0.0, -FORE - 0.03, z), vec3(0.040, -FORE - 0.13, z * 1.4), vec3(-0.010, -FORE - 0.25, z * 1.6));
            o = add(o, mat::BONE, cap(p, a, b, 0.024, 0.022).min(cap(p, b, c, 0.022, 0.005)));
        }
        add(o, mat::BONE, cap(p, vec3(-0.03, -FORE, -0.03), vec3(-0.09, -FORE - 0.13, -0.05), 0.022, 0.006))
    })
}
fn maul() -> Grid {
    part(vec3(-0.15, -0.44, -0.16), vec3(0.15, 0.08, 0.16), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, Vec3::ZERO, vec3(0.0, -FORE, 0.0), 0.060, 0.074));
        o = add(o, mat::BONE, ell(p, vec3(0.0, -FORE - 0.060, 0.0), vec3(0.090, 0.095, 0.105)));
        for (x, z) in [(0.06f32, -0.07f32), (0.07, 0.05), (-0.06, -0.06), (-0.05, 0.07)] {
            let c = vec3(x, -FORE - 0.09, z);
            o = add(o, mat::BONE, cap(p, c, c + vec3(x, -0.06, z) * 0.8, 0.022, 0.006));
        }
        o
    })
}
fn head() -> Grid {
    part(vec3(-0.15, -0.08, -0.20), vec3(0.15, 0.27, 0.08), |p| {
        let mut o = add((0, 9.0), mat::MUSCLE, cap(p, vec3(0.0, 0.0, 0.03), vec3(0.0, 0.03, -0.03), 0.062, 0.050));
        o = add(o, mat::BONE, ell(p, vec3(0.0, 0.045, -0.050), vec3(0.064, 0.054, 0.078)));
        o = add(o, mat::BONE, ell(p, vec3(0.0, 0.015, -0.115), vec3(0.046, 0.036, 0.052)));
        for x in [-0.030f32, 0.030] {
            o = add(o, mat::FIRE, ell(p, vec3(x, 0.044, -0.112), Vec3::splat(0.016)));
        }
        let q = p - vec3(0.0, 0.110, 0.030);
        let r = vec2(q.x, q.y).length();
        add(o, mat::HALO, both((r - 0.125).abs() - 0.012, q.z.abs() - 0.010))
    })
}
fn jaw() -> Grid {
    part(vec3(-0.09, -0.07, -0.15), vec3(0.09, 0.05, 0.04), |p| {
        let q = vec3(p.x.abs(), p.y, p.z);
        let o = add((0, 9.0), mat::BONE, cap(q, vec3(0.060, 0.0, 0.0), vec3(0.044, -0.020, -0.090), 0.012, 0.012));
        add(o, mat::BONE, cap(q, vec3(0.044, -0.020, -0.090), vec3(0.0, -0.022, -0.120), 0.012, 0.012))
    })
}
/// I pezzi nell'ordine di `PARTS`.
pub fn grids() -> &'static [Grid; PARTS] {
    static ALL: OnceLock<[Grid; PARTS]> = OnceLock::new();
    ALL.get_or_init(|| {
        let [a, b, c, d, e, f, g, h] = std::thread::scope(|s| {
            [shin, thigh, trunk, arm, claw, maul, head, jaw].map(|f| s.spawn(f)).map(|j| j.join().unwrap())
        });
        // le braccia sono diverse, le gambe no
        let left = arm();
        [a.clone(), a, b.clone(), b, c, d, left, e, f, g, h]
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
/// Quanto il colpo è entrato in posa (0..1), e a che angolo sono le braccia: di lato 0 è davanti e cresce verso
/// destra, dall'alto 0 è sopra la testa e cresce in avanti.
fn guard(kind: Kind, u: f32) -> (f32, f32) {
    // si carica piano, parte di scatto, finisce oltre e torna
    let go = ((u - 0.38) / 0.20).clamp(0.0, 1.0);
    let go = go * go * (3.0 - 2.0 * go) + 0.08 * ease((u - 0.55) / 0.2);
    let hold = ease(u / 0.30) * (1.0 - ease((u - 0.78) / 0.22));
    match kind {
        Kind::Left => (hold, 1.95 - 3.6 * go),
        Kind::Right => (hold, 3.6 * go - 1.95),
        Kind::Down => (hold, -0.60 + 3.0 * go),
    }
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
    let (hold, swing) = s.blow.map_or((0.0, 0.0), |(k, u)| guard(k, u));
    let kind = s.blow.map(|b| b.0);
    // di quanto il busto si gira e si china nel colpo
    let (twist, lean) = match kind {
        Some(Kind::Down) => (0.0, (-0.30 + 0.34 * (swing + 0.60)) * hold),
        Some(_) => (-0.42 * swing * hold, 0.16 * hold),
        None => (0.0, 0.0),
    };
    let sunk = s.ground[0].min(s.ground[1]);
    let bob = 0.018 * (beat * 2.0).cos() * s.pace - 0.012 * s.pace;
    let hips = vec3(0.026 * sway, 0.340 + bob + sunk - 0.17 * s.low - 0.11 * lean.max(0.0), 0.04 * lean.max(0.0));
    let turn = Quat::from_rotation_y(twist * 0.35 + 0.14 * sway);
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let x = (beat / TAU + if k == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
        // sei decimi del passo il piede sta fermo a terra, poi va avanti sollevato
        let (z, up) = if x < 0.6 {
            (-1.0 + 2.0 * x / 0.6, 0.0)
        } else {
            let u = (x - 0.6) / 0.4;
            (1.0 - 2.0 * ease(u), (u * PI).sin())
        };
        let plant = if s.blow.is_some() { 0.10 * side } else { 0.03 * side };
        let ball = vec3(
            side * (HIP + 0.045 + 0.02 * s.low),
            ANKLE + s.ground[k] + up * 0.080 * s.pace,
            z * 0.17 * s.pace + plant * (1.0 - s.pace) - 0.01 + 0.08 * side * s.low,
        );
        let hip = hips + turn * vec3(side * HIP, 0.0, 0.0);
        let (knee, ankle) = bend(hip, ball, (THIGH, SHIN), vec3(side * 0.45, 0.0, -1.0));
        all[THIGHS + k] = (hip, along(knee - hip, Vec3::NEG_Z));
        all[SHINS + k] = (knee, along(ankle - knee, vec3(side * 0.25, 0.0, -1.0)));
    }
    let tilt = 0.06 + 0.12 * s.pace + 0.55 * s.low + lean;
    // dondola pesante, da una gamba all'altra
    let chest = Quat::from_rotation_y(twist - 0.14 * sway) * Quat::from_rotation_x(-tilt) * Quat::from_rotation_z(0.075 * sway);
    all[TRUNK] = (hips, chest);
    let face = Quat::from_rotation_y(twist * 0.3) * Quat::from_rotation_x(-tilt * 0.30) * Quat::from_rotation_z(-0.04 * sway);
    let neck = hips + chest * NECK;
    all[HEAD] = (neck, face);
    // spalanca la bocca mentre mena, e quando si alza
    let open = 0.16 + 0.05 * (beat * 2.0).sin() * s.pace + 0.42 * hold + 0.35 * (s.low * PI).sin().max(0.0);
    all[JAW] = (neck + face * HINGE, face * Quat::from_rotation_x(-open));
    let down = hips - Vec3::Y * 0.340;
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let from = hips + chest * (SHOULDER * vec3(side, 1.0, 1.0));
        // a riposo le braccia pendono fin quasi a terra, e nel passo vanno al contrario delle gambe
        let rest = vec3(side * 0.330, 0.275 + 0.015 * sway * side, -0.120 + 0.130 * sway * side) + down;
        let (to, front, much) = match kind {
            Some(Kind::Down) => {
                let d = vec3(0.0, swing.cos(), -swing.sin());
                (vec3(side * 0.110, 0.640, -0.080) + down + d * 0.46, Vec3::X * -side, hold)
            }
            Some(q) if (q == Kind::Left) == (k == 0) => {
                let low = -0.42 + 0.30 * (swing / 1.8).abs().min(1.0);
                let d = vec3(swing.sin(), low, -swing.cos()).normalize();
                (vec3(0.0, 0.640, -0.060) + down + d * 0.50, Vec3::Y, hold)
            }
            // l'altro braccio si allarga dietro a fare da contrappeso
            Some(_) => (vec3(side * 0.40, 0.42, 0.14) + down, Vec3::NEG_Z, hold),
            None => (rest, Vec3::NEG_Z, 0.0),
        };
        let to = rest.lerp(to, much);
        let pole = vec3(side * 0.9, -0.1 + 0.5 * much, 0.65);
        let (elbow, wrist) = bend(from, to, (ARM, FORE), pole);
        all[ARMS + k] = (from, along(elbow - from, Vec3::NEG_Z));
        all[HANDS + k] = (elbow, along(wrist - elbow, Vec3::NEG_Z.lerp(front, much)));
    }
    all
}

/// I pezzi in una posa scelta: `beat` è il passo, `blow` che colpo (0 da destra, 1 da sinistra, 2 dall'alto) e a che punto.
pub fn still(beat: f32, pace: f32, blow: Option<(usize, f32)>) -> Vec<(Vec3, Quat)> {
    let blow = blow.map(|(k, u)| ([Kind::Left, Kind::Right, Kind::Down][k], u));
    pose(&Stance { stride: beat, pace, blow, low: 0.0, ground: [0.0; 2] }).to_vec()
}

// ------------------------------------------------------------------ nel mondo

/// Un resto di nemico, non una maceria.
fn flesh(c: &Chunk) -> bool {
    use mat::*;
    let of = |m| matches!(m, PLATE | TAR | FLESH | BONE | EYE | MAW | SCORCH | MUSCLE | MUSCLE_Z | SINEW | HEART | GLUE | BLISTER | SAIL);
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
            let up = self.soil.at(at) + HOVER + 0.15 * (self.time * 2.0 + super::own(c.body.id)).sin() - at.y;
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
            plus: self.players[who].halo.blest(super::deck::Wonder::Lazarus),
            grow: h,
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
                    s.h += (s.grow - s.h).max(0.0).min(1.5 * DT);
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
        let r = 0.20 * s.h;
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
                if s.plus {
                    let now = self.tick;
                    let fell = b.seen.iter().filter(|(id, t)| **t == now && self.foe(**id).is_none()).count() as f32;
                    s.grow = (s.grow + 0.16 * fell).min(TALL.1 * 1.4);
                    s.life = (s.life + 1.3 * fell).min(45.0);
                }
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
