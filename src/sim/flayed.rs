//! Lo scorticato a spuntoni: il nemico comune della Carne.
//!
//! Un corpo basso di muscolo vivo che cammina sulle proprie ossa, uscite dalla carne come stampelle.
//! La regola della specie: non smette mai di avanzare. Si ferma solo quando il corpo è consumato (`pool`).
//! Non ha punti deboli: quelli sono solo del corazzato e dei portali. Tutto il resto lo rallenta, lo storce, lo fa cadere.
//!
//! Le zampe si piantano dove toccano e il corpo ci passa sopra: un osso spezzato diventa una zampa più corta,
//! e l'andatura zoppa nasce da lì, non da un'animazione.
use super::climb::{self, Grip, Hold};
use super::gait::{self, Ache, Step, dice, drift};
use super::mind::{Mind, Mood, Order};
use super::model::{self, add, blend, both, bx, cap, disc, ell, groove, horn};
use super::skinned;
use super::tumor::{Gun, Way as Shoot};
use super::voxel::{Grid, hash3, mat};
use super::{Body, Ev, Group, Out, Rng, Shot, Snd, WallProbe, Way};
use super::{Mode, wrap};
use bevy::math::{IVec3, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

/// Grandezza: 1 = come è disegnato qui sotto (circa 2,5 metri da lama a lama). Vale per forma, zampe, passo e ferite.
pub const SIZE: f32 = 0.8;
/// Lato di un cubetto: si riduce con il corpo, così il disegno resta altrettanto fine.
const VOX: f32 = model::VOX * SIZE;
/// Altezza del corpo da terra quando sta bene.
const TALL: f32 = 0.74 * SIZE;
/// Passo di corsa, m/s. Sta tra il passo e la corsa di chi gioca (`WALK` e `RUN`).
const PACE: f32 = 3.9;
/// Metri coperti in un ciclo completo di zampe.
const STRIDE: f32 = 1.70 * SIZE;
/// Secondi: caricare un colpo a due lame o a una, quando la lama arriva, quando la strappa via, quanto si acquatta prima
/// di un balzo.
const RAISE: (f32, f32) = (0.52, 0.38);
const BITE: f32 = 0.10;
const WRENCH: f32 = 0.62;
const COIL: f32 = 0.30;
/// Quanto dura in più la carica di un colpo che chi gioca non può vedere.
const BEHIND: f32 = 1.5;
/// Quanto le punte entrano nel terreno.
const SINK: f32 = 0.05 * SIZE;
/// In parete va più piano che in piano.
const UPHILL: f32 = 0.72;
/// Con meno zampe di così non si tiene.
const CLIMB: f32 = 0.60;
/// Quanto più in alto di lui può stare chi raggiunge con un balzo da terra.
const HIGH: f32 = 2.4;
/// Velocità d'impatto oltre cui una caduta gli costa.
const FALL: f32 = 9.0;
const JAW: Vec3 = Vec3::new(0.0, -0.09 * SIZE, -0.20 * SIZE);

/// Una zampa: dove si attacca, dove appoggia a riposo, quanto sono lunghi i due pezzi.
#[derive(Clone, Copy)]
pub(super) struct Limb {
    pub hip: Vec3,
    pub rest: Vec3,
    pub up: f32,
    pub low: f32,
    /// Quale metà del ciclo passa in aria.
    pub beat: f32,
    /// Verso cui piega il ginocchio.
    pub pole: Vec3,
    /// C'è: qualche razza ne ha solo quattro.
    pub on: bool,
}
impl Limb {
    pub const NONE: Limb = Limb { hip: Vec3::ZERO, rest: Vec3::ZERO, up: 0.4, low: 0.9, beat: 0.0, pole: Vec3::Y, on: false };
}
/// Com'è fatto un corpo: ciò che cambia da una razza all'altra. Tutto il resto è uguale per tutti.
pub struct Kind {
    pub(super) limbs: [Limb; 6],
    /// Altezza del corpo da terra quando sta bene.
    pub(super) tall: f32,
    /// A che altezza sta quando poggia sulla pancia.
    pub(super) low_at: f32,
    pub(super) body: Grid,
    /// La mascella, o la parte che si muove dell'organo che spara.
    pub(super) jaw: Option<Grid>,
    pub gun: Option<Gun>,
    /// Quanto costa ogni cubetto perso, e quanto cedono le ossa delle zampe: i corpi più grossi muoiono e zoppicano con gli
    /// stessi colpi degli altri.
    pub(super) wear: f32,
    pub(super) brittle: f32,
    pub(super) up: [Option<Grid>; 6],
    pub(super) low: [Option<Grid>; 6],
}
impl Kind {
    /// Tutti i suoi stampi.
    pub fn grids(&self) -> impl Iterator<Item = &Grid> {
        std::iter::once(&self.body).chain(&self.jaw).chain(self.up.iter().chain(&self.low).flatten())
    }
    /// Lo scorticato di prima, uguale per tutti: resta per le prove e finché non c'è un nido da cui nascere.
    pub fn first() -> Arc<Kind> {
        static ONE: OnceLock<Arc<Kind>> = OnceLock::new();
        ONE.get_or_init(|| {
            let g = |b: Bit| Some(shape(b).clone());
            Arc::new(Kind {
                limbs: std::array::from_fn(limb),
                tall: TALL,
                low_at: 0.30 * SIZE,
                body: shape(Bit::Body).clone(),
                jaw: g(Bit::Jaw),
                gun: None,
                wear: 1.0,
                brittle: 1.0,
                up: std::array::from_fn(|k| g(Bit::Up(k))),
                low: std::array::from_fn(|k| g(Bit::Low(k))),
            })
        })
        .clone()
    }
    fn shape(&self, b: Bit) -> Option<&Grid> {
        match b {
            Bit::Body => Some(&self.body),
            Bit::Jaw => self.jaw.as_ref(),
            Bit::Up(k) => self.up[k].as_ref(),
            Bit::Low(k) => self.low[k].as_ref(),
        }
    }
}
/// Zampe in ordine: lame davanti, poi in mezzo, poi dietro; pari = sinistra, dispari = destra.
fn limb(k: usize) -> Limb {
    let s = side(k);
    let (hip, rest, up, low) = match k / 2 {
        0 => (vec3(0.34, 0.08, -0.30), vec3(0.62, 0.0, -1.02), 0.56, 1.22),
        1 => (vec3(0.38, -0.02, 0.08), vec3(1.00, 0.0, 0.16), 0.40, 0.90),
        _ => (vec3(0.28, 0.0, 0.42), vec3(0.78, 0.0, 0.86), 0.40, 0.90),
    };
    let flip = vec3(s, 1.0, 1.0) * SIZE;
    let pole = vec3(s * 0.75, 1.0, if k / 2 == 2 { 0.35 } else { 0.0 });
    Limb { hip: hip * flip, rest: rest * flip, up: up * SIZE, low: low * SIZE, beat: ((k / 2 + k % 2) % 2) as f32 * 0.5, pole, on: true }
}
fn side(k: usize) -> f32 {
    if k % 2 == 0 { -1.0 } else { 1.0 }
}
fn is_blade(k: usize) -> bool {
    k < 2
}

/// Pezzo del corpo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bit {
    Body,
    Jaw,
    /// Parte alta di una zampa: muscolo attorno all'osso.
    Up(usize),
    /// Osso nudo su cui cammina.
    Low(usize),
}
const BITS: [Bit; 14] = [
    Bit::Body,
    Bit::Jaw,
    Bit::Up(0),
    Bit::Up(1),
    Bit::Up(2),
    Bit::Up(3),
    Bit::Up(4),
    Bit::Up(5),
    Bit::Low(0),
    Bit::Low(1),
    Bit::Low(2),
    Bit::Low(3),
    Bit::Low(4),
    Bit::Low(5),
];
impl Bit {
    fn id(self) -> usize {
        match self {
            Bit::Body => 0,
            Bit::Jaw => 1,
            Bit::Up(k) => 2 + k,
            Bit::Low(k) => 8 + k,
        }
    }
}

// ---------------------------------------------------------------------- forma

/// Fasci di muscolo: tondi, divisi da solchi stretti lungo la fibra, da -1 a 1. `a` gira attorno all'asse, `l` è la distanza lungo la fibra.
pub(super) fn strands(a: f32, l: f32, n: f32) -> f32 {
    2.0 * ((a * n + (l * 5.0).sin() * 0.9) * 0.5 - PI * 0.25).cos().abs() - 1.0
}
/// Materia della carne scoperta: muscolo, che diventa tendine chiaro dove `pull` si avvicina a 1.
pub(super) fn meat(d: f32, wave: f32, pull: f32, muscle: u8) -> u8 {
    if d < -0.07 {
        mat::FLESH
    } else if wave * 0.5 + 0.5 < pull * 0.72 {
        mat::SINEW
    } else {
        muscle
    }
}

pub(super) fn body(p: Vec3) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    // massa bassa e larga: spalle gonfie, vita stretta, anche
    let trunk = ell(p, vec3(0.0, 0.03, -0.10), vec3(0.37, 0.235, 0.50));
    let shoulder = ell(q, vec3(0.27, 0.10, -0.28), vec3(0.20, 0.19, 0.27));
    let hip = ell(q, vec3(0.20, 0.03, 0.36), vec3(0.17, 0.15, 0.25));
    let neck = ell(p, vec3(0.0, 0.10, -0.46), vec3(0.28, 0.15, 0.24));
    let mut d = blend(blend(trunk, shoulder, 0.05), hip, 0.07);
    d = blend(d, neck, 0.05);
    let wave = strands((p.y - 0.02).atan2(p.x), p.z, 13.0);
    d -= wave * 0.021;
    // fianchi scavati tra una costola e l'altra
    let flank = ell(q, vec3(0.40, -0.06, 0.08), vec3(0.16, 0.13, 0.24));
    d = -blend(-d, flank, 0.04);
    // i fasci finiscono in tendini verso le anche; davanti niente, se no sembrano lineamenti
    let pull = ((p.z - 0.20) * 1.7).clamp(0.0, 0.62) * (0.6 + 0.4 * (p.x * 9.0 + 1.0).sin());
    let mut out = (if d < 0.0 { meat(d, -wave, pull, mat::MUSCLE_Z) } else { mat::AIR }, d);
    // costole che escono dai fianchi
    for k in 0..5 {
        let z = -0.10 + 0.085 * k as f32;
        let lean = z + (0.10 - p.y) * 0.25;
        let (rx, ry) = (0.375 - 0.022 * k as f32, 0.225 - 0.012 * k as f32);
        let ring = (vec2(p.x / rx, (p.y - 0.0) / ry).length() - 1.0) * ry;
        let rib = vec2(ring, p.z - lean).length() - 0.021 + (p.y - 0.10).max(0.0) * 0.5;
        out = add(out, mat::BONE, rib);
    }
    // squarcio: una spaccatura larga sul davanti, senza muso
    let gash = ell(p, vec3(0.0, -0.075, -0.56), vec3(0.265, 0.125, 0.36));
    if gash < 0.035 && out.1 < 0.0 {
        out.0 = mat::MAW;
    }
    out.1 = both(out.1, -gash);
    if out.1 >= 0.0 {
        out.0 = mat::AIR;
    }
    // denti di sopra: storti, di lunghezza diversa
    for k in -4i32..=4 {
        let h = |s| hash3(IVec3::new(k, 1, 0), s) - 0.5;
        let x = k as f32 * 0.052;
        let z = -0.665 + x * x * 1.9;
        let y = 0.045 - x * x * 1.2;
        let long = 0.12 + 0.07 * h(3) + if k.abs() == 2 { 0.05 } else { 0.0 };
        let tip = vec3(x + h(4) * 0.04, y - long, z - 0.02 + h(5) * 0.04);
        out = add(out, mat::BONE, horn(p, vec3(x, y + 0.03, z + 0.03), vec3(x, y - long * 0.4, z - 0.035), tip, 0.027));
    }
    // spuntoni lungo la schiena: vertebre che hanno bucato la pelle
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let z = -0.42 + 0.92 * t;
        let long = 0.30 - 0.22 * (t - 0.30).abs() - 0.10 * t;
        let y = 0.235 - 1.0 * (t - 0.28).powi(2) * 0.36;
        let x = if k % 2 == 0 { 0.03 } else { -0.03 };
        let (a, b) = (vec3(x * 0.5, y - 0.05, z), vec3(x, y + long * 0.55, z + 0.02));
        out = add(out, mat::BONE, horn(p, a, b, vec3(x * 2.0, y + long, z + 0.16), 0.052));
        // la vertebra da cui esce: collare e due processi laterali
        let c = vec3(x * 0.6, y - 0.005, z + 0.01);
        out = add(out, mat::BONE, ell(p, c, vec3(0.062, 0.034, 0.040)));
        out = add(out, mat::BONE, cap(q, c.with_x(0.02), c + vec3(0.105, -0.022, 0.030), 0.020, 0.012));
    }
    // due punte minori per spalla
    for (a, c, r) in [(vec3(0.33, 0.20, -0.34), vec3(0.52, 0.40, -0.24), 0.038), (vec3(0.38, 0.15, -0.16), vec3(0.58, 0.27, -0.02), 0.032)]
    {
        out = add(out, mat::BONE, horn(q, a, a.lerp(c, 0.5) + Vec3::Y * 0.05, c, r));
    }
    out
}

/// Mandibola: ferro di cavallo di muscolo con i denti in su. Cerniera nell'origine.
fn jaw(p: Vec3) -> (u8, f32) {
    let q = vec3(p.x.abs(), p.y, p.z);
    let arm = cap(q, vec3(0.235, -0.01, 0.0), vec3(0.195, -0.055, -0.30), 0.062, 0.052);
    let front = cap(q, vec3(0.195, -0.055, -0.30), vec3(0.0, -0.075, -0.455), 0.052, 0.058);
    let floor = bx(p, vec3(0.0, -0.085, -0.20), vec3(0.19, 0.028, 0.22), 0.02);
    let wave = strands(p.x * 6.0, p.z, 5.0);
    let d = blend(blend(arm, front, 0.03), floor, 0.05) - wave * 0.008;
    let mut out = (if d < 0.0 { meat(d, -wave, 0.12, mat::MUSCLE_Z) } else { mat::AIR }, d);
    for k in -4i32..=4 {
        let h = |s| hash3(IVec3::new(k, 2, 0), s) - 0.5;
        let x = k as f32 * 0.054 + 0.012;
        let z = -0.475 + x * x * 2.6;
        let long = 0.13 + 0.06 * h(6) + if k.abs() == 3 { 0.05 } else { 0.0 };
        let tip = vec3(x + h(7) * 0.04, long - 0.05, z - 0.03 + h(8) * 0.03);
        out = add(out, mat::BONE, horn(p, vec3(x, -0.06, z + 0.02), vec3(x, 0.0, z - 0.045), tip, 0.027));
    }
    out
}

/// Parte alta: muscolo attorno all'osso, che spunta al gomito. Va da 0 a -l lungo y; x = verso l'esterno.
fn upper(p: Vec3, l: f32, r: f32) -> (u8, f32) {
    let t = (-p.y / l).clamp(0.0, 1.0);
    let bulge = r * (0.62 + 0.55 * (t * PI).sin().powf(0.8) - 0.30 * t);
    let d = cap(p, Vec3::ZERO, vec3(0.0, -l * 0.94, 0.0), bulge, bulge);
    let wave = strands(p.z.atan2(p.x), p.y * 1.4, 6.0);
    let d = d - wave * 0.017;
    let bone = cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, -l, 0.0), 0.030, 0.034);
    // il muscolo si raccoglie in tendine verso il gomito
    let pull = ((t - 0.52) * 2.4).clamp(0.0, 0.9).max((0.10 - t) * 5.0);
    let m = if bone < 0.0 { mat::BONE } else { meat(d, -wave, pull, mat::MUSCLE) };
    let mut out = (if d < 0.0 { m } else { mat::AIR }, d);
    // gomito nudo e sperone
    let joint = vec3(p.x, p.y + l, p.z.abs());
    // due condili con la gola in mezzo, dove gira l'osso di sotto
    out = add(out, mat::BONE, joint.distance(vec3(0.0, 0.0, r * 0.30)) - r * 0.50);
    out = add(out, mat::BONE, disc(joint, Vec3::ZERO, Vec3::Z, r * 0.36, r * 0.74, r * 0.12));
    let (a, c) = (vec3(0.01, -l + 0.03, 0.0), vec3(r * 1.5, -l - r * 2.1, 0.0));
    out = add(out, mat::BONE, horn(p, a, vec3(r * 1.0, -l - r * 0.5, 0.0), c, r * 0.48));
    out
}

/// Lama: osso piatto a falce, tagliente dentro, con spuntoni sul dorso. Punta in (0, -l, 0).
fn blade(p: Vec3, l: f32) -> (u8, f32) {
    let t = (-p.y / l).clamp(0.0, 1.0);
    // dorso curvo verso l'esterno
    let mid = 0.115 * (t * PI).sin() * (1.0 - 0.25 * t);
    let wide = (0.050 + 0.055 * (t * PI * 0.9).sin()) * (1.0 - t.powi(6)) + 0.010;
    let thick = 0.040 * (1.0 - 0.55 * t) + 0.006;
    let e = vec2(p.x - mid, p.z);
    // losanga: due facce piane che si incontrano sul filo
    let k = 1.0 / (1.0 / (wide * wide) + 1.0 / (thick * thick)).sqrt();
    // sguscio lungo la lama e filo scheggiato
    let nick = 0.10 * (p.y * 46.0 + 1.0).sin().max(0.35) * (0.5 - e.x / wide).clamp(0.0, 1.0);
    let edge = ((e.x / wide).abs() + (e.y / thick).abs() - 1.0 + nick) * k;
    let edge = edge + groove(e.x - 0.012, 0.022, 0.012) * (1.0 - t);
    let d = edge.max(p.y).max(-p.y - l);
    let mut out = (if d < 0.0 { mat::BONE } else { mat::AIR }, d);
    out = add(out, mat::BONE, p.length() - 0.066);
    // la carne risale ancora un po' lungo l'osso
    let wave = strands(p.z.atan2(p.x), p.y, 5.0);
    let cuff = cap(p, vec3(0.0, -0.02, 0.0), vec3(0.055, -0.24, 0.0), 0.060, 0.030) - wave * 0.008;
    if out.1 > -0.012 && cuff < 0.0 {
        out.0 = meat(cuff.max(-0.05), -wave, (-p.y * 4.5).clamp(0.2, 0.9), mat::MUSCLE);
    }
    out.1 = out.1.min(cuff);
    for (t, s) in [(0.24, 0.15), (0.38, 0.13), (0.52, 0.10)] {
        let x = 0.115 * (t * PI).sin() * (1.0 - 0.25 * t) + 0.05;
        let a = vec3(x, -l * t, 0.0);
        out = add(out, mat::BONE, horn(p, a, a + vec3(s * 0.6, 0.02, 0.0), a + vec3(s, s * 0.75, 0.0), 0.030));
    }
    out
}

/// Stampella: una punta d'osso appena curva. Punta in (0, -l, 0).
fn spike(p: Vec3, l: f32) -> (u8, f32) {
    let d = horn(p, Vec3::ZERO, vec3(0.10, -l * 0.5, 0.0), vec3(0.0, -l, 0.0), 0.058);
    let d = d + 0.006 * ((p.z.atan2(p.x - 0.05) * 3.0).cos() * 0.5 + 0.5) * (1.0 + p.y / l).max(0.0);
    let mut out = (if d < 0.0 { mat::BONE } else { mat::AIR }, d);
    out = add(out, mat::BONE, p.length() - 0.056);
    let wave = strands(p.z.atan2(p.x), p.y, 5.0);
    let cuff = cap(p, vec3(0.0, -0.02, 0.0), vec3(0.03, -0.17, 0.0), 0.052, 0.034) - wave * 0.007;
    if out.1 > -0.012 && cuff < 0.0 {
        out.0 = meat(cuff.max(-0.05), -wave, (-p.y * 6.0).clamp(0.2, 0.9), mat::MUSCLE);
    }
    out.1 = out.1.min(cuff);
    let a = vec3(0.045, -l * 0.34, 0.0);
    add(out, mat::BONE, horn(p, a, a + vec3(0.05, 0.01, 0.0), a + vec3(0.10, 0.07, 0.0), 0.024))
}

/// Le sei forme diverse; destra e sinistra sono la stessa, girata.
fn shapes() -> &'static [Grid; 6] {
    static MODEL: OnceLock<[Grid; 6]> = OnceLock::new();
    MODEL.get_or_init(|| molds(model::real() > 0))
}
fn molds(real_look: bool) -> [Grid; 6] {
    let jobs: [(Vec3, Vec3, fn(Vec3) -> (u8, f32)); 6] = [
        (vec3(-0.64, -0.32, -0.80), vec3(0.64, 0.64, 0.76), body),
        (vec3(-0.36, -0.20, -0.60), vec3(0.36, 0.20, 0.12), jaw),
        (vec3(-0.16, -0.84, -0.16), vec3(0.24, 0.16, 0.16), |p| upper(p, limb(0).up / SIZE, 0.105)),
        (vec3(-0.16, -0.64, -0.16), vec3(0.20, 0.12, 0.16), |p| upper(p, limb(2).up / SIZE, 0.082)),
        (vec3(-0.12, -1.28, -0.12), vec3(0.36, 0.12, 0.12), |p| blade(p, limb(0).low / SIZE)),
        (vec3(-0.12, -0.96, -0.12), vec3(0.20, 0.12, 0.12), |p| spike(p, limb(2).low / SIZE)),
    ];
    let real: [fn(Vec3) -> (u8, f32); 6] = [
        skinned::body,
        skinned::jaw,
        |p| skinned::upper(p, limb(0).up / SIZE, 0.105),
        |p| skinned::upper(p, limb(2).up / SIZE, 0.082),
        |p| skinned::blade(p, limb(0).low / SIZE),
        |p| skinned::spike(p, limb(2).low / SIZE),
    ];
    // le forme anatomiche hanno solchi e denti sottili: stessi cubetti, il doppio dei punti
    std::thread::scope(|s| {
        std::array::from_fn::<_, 6, _>(|k| {
            let ((lo, hi, plain), fine) = (jobs[k], real[k]);
            s.spawn(move || {
                let make = |f: fn(Vec3) -> (u8, f32), res| {
                    Grid::sculpt_fine(lo * SIZE, hi * SIZE, VOX, res, |p| {
                        let (m, d) = f(p / SIZE);
                        (m, d * SIZE)
                    })
                };
                let old = make(plain, super::voxel::RES);
                if real_look { make(fine, 4).weighing(&old) } else { old }
            })
        })
        .map(|j| {
            let mut g = j.join().unwrap();
            g.tidy();
            g
        })
    })
}
fn shape(b: Bit) -> &'static Grid {
    let k = match b {
        Bit::Body => 0,
        Bit::Jaw => 1,
        Bit::Up(k) => 2 + !is_blade(k) as usize,
        Bit::Low(k) => 4 + !is_blade(k) as usize,
    };
    &shapes()[k]
}

// ---------------------------------------------------------------------- stato

struct Piece {
    body: Body,
    /// Cubetti per fetta lungo la zampa, da intera.
    rows0: Vec<usize>,
    /// Com'era la griglia l'ultima volta che ho guardato cosa si stacca.
    seen: u32,
    /// Quanti cubetti aveva l'ultima volta: finché sono gli stessi niente può essersi staccato.
    held: usize,
}
/// Cubetti per fetta lungo y.
pub(super) fn rows(g: &Grid) -> Vec<usize> {
    let mut v = vec![0; g.dims.y as usize];
    g.solid().for_each(|i| v[g.cell_of(i).y as usize] += 1);
    v
}

#[derive(Clone, Copy, Default)]
struct Foot {
    at: Vec3,
    from: Vec3,
    up: bool,
    /// Quanto osso resta sotto il ginocchio, in metri. 0 = zampa persa.
    left: f32,
    step: Step,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Fermo, solo in modalità bersaglio.
    Idle,
    Run,
    /// Si alza sulle zampe dietro e chiama gli altri.
    Alarm,
    /// Alza le lame (0 = tutte e due) prima di piantarle.
    Raise(f32),
    Stab {
        blade: f32,
        hit: bool,
    },
    /// Si acquatta e punta, prima del balzo.
    Coil,
    Leap {
        hit: bool,
    },
    Fall(f32),
    Rise,
    /// Per aria, gira su sé stesso.
    Toss(f32),
    /// Sulla schiena: le zampe annaspano finché non si rigira.
    Flipped,
    /// Carica l'organo e spara; vero quando il colpo è partito.
    /// Quanti colpi sono già partiti.
    Spit(u8),
}

pub struct Flayed {
    pub id: u32,
    pub kind: Arc<Kind>,
    bits: [Option<Piece>; 14],
    feet: [Foot; 6],
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    kb: Vec3,
    /// Dove qualcuno gli sta tirando ogni zampa, per questo passo.
    tugs: [Option<Vec3>; 6],
    /// Il corpo scartato dal colpo mentre le zampe restano piantate.
    sway: super::Give,
    /// Torsione attorno alla verticale, con la sua velocità.
    twist: Vec2,
    /// Quanto i colpi gli tolgono il passo, 0..1.
    pub numb: f32,
    /// Botte incassate da poco: oltre `POISE` si piega sulle zampe.
    poise: f32,
    since_reel: f32,
    pub y: f32,
    y_v: f32,
    pub grip: Grip,
    /// Dove attaccarsi per salire da chi sta in alto.
    pub rung: Option<Vec3>,
    /// x rollio (positivo = alza il fianco destro), y beccheggio (positivo = alza il davanti).
    tilt: Vec2,
    tilt_v: Vec2,
    /// Giro completo attorno all'asse lungo, quando vola o è sulla schiena.
    roll: f32,
    gape: f32,
    gape_v: f32,
    /// Secondi prima del prossimo colpo, il colpo che parte in questo passo, e la sacca che si è appena rotta.
    reload: f32,
    pub(super) shot: Option<(Vec3, Gun, u8)>,
    pub(super) leak: bool,
    /// Botte prese sull'organo, anche dove è fuso nel corpo: oltre `TORN` la sacca scoppia.
    strain: f32,
    pub act: Act,
    pub t: f32,
    /// Quante cose ha già fatto: cambia i dadi, così nessun gesto è uguale al precedente.
    nth: u32,
    /// Dove gli fa male.
    ache: Ache<6>,
    phase: f32,
    cool: f32,
    /// Altri stanno già saltando: aspetta il suo turno, corre sotto e basta.
    pub(super) queue: bool,
    /// Un altro ha appena colpito, o chi gioca deve respirare: sta sotto, minaccia, ma il colpo aspetta.
    pub(super) wait: bool,
    /// Chi gioca non lo sta guardando: il suo colpo si carica più a lungo, e si sente.
    pub(super) unseen: bool,
    /// Aggiramento di un ostacolo: verso e secondi.
    detour: (f32, f32),
    /// Secondi passati contro un ostacolo; scende quando è libero.
    stuck: f32,
    /// Salta contro un soffitto: dove lo colpisce.
    butt: Option<Vec3>,
    pub mode: Mode,
    /// Quanto corpo resta da consumare, 1..0.
    pub pool: f32,
    pub alive: bool,
    pub burning: bool,
    seed: f32,
    pub last: String,
    /// Ostacolo basso sotto le zampe: un compagno caduto.
    pub over: f32,
    since_trip: f32,
    /// Secondi che gli restano da statua di sale.
    pub still: f32,
    pub mind: Mind,
    /// Cosa gli ha detto la testa in questo passo; senza ordini va all'attacco.
    pub order: Option<Order>,
    /// Passo in più quando carica in mezzo a una folla.
    pub haste: f32,
    /// Quanto sporco ha sotto, 0..1: lo nutre, e finché ci sta sopra corre di più e si fa ferire di meno.
    pub fed: f32,
    /// Come si muove la preda: chi arretra camminando non basta più a far mancare il colpo.
    pub prey: Vec3,
}

pub(super) fn damp(k: f32, dt: f32) -> f32 {
    1.0 - (-k * dt).exp()
}
pub(super) fn flat(v: Vec3) -> Vec3 {
    vec3(v.x, 0.0, v.z)
}
/// Rotazione di un pezzo di zampa: -y lungo `down`, x verso `out`.
pub(super) fn along(down: Vec3, out: Vec3) -> Quat {
    let y = -down;
    let x = (out - y * out.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}
/// Ginocchio e punta di una zampa di due pezzi che vuole arrivare a `foot`.
pub(super) fn bend(hip: Vec3, foot: Vec3, a: f32, b: f32, pole: Vec3) -> (Vec3, Vec3) {
    let d = foot - hip;
    let dir = d.normalize_or(Vec3::NEG_Y);
    let l = d.length().clamp((a - b).abs() + 0.03 * SIZE, a + b - 0.01 * SIZE);
    let x = (a * a - b * b + l * l) / (2.0 * l);
    let h = (a * a - x * x).max(0.0).sqrt();
    let up = (pole - dir * pole.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    (hip + dir * x + up * h, hip + dir * l)
}

impl Flayed {
    /// Ciò che ha sotto i piedi si è spostato: si sposta anche lui, zampe comprese.
    pub fn ferry(&mut self, d: &Pose, yaw: f32) {
        self.pos = d.transform_point(self.pos);
        if self.grip.on {
            self.grip.ferry(d.rotation);
        } else {
            self.yaw += yaw;
        }
        for f in &mut self.feet {
            (f.at, f.from) = (d.transform_point(f.at), d.transform_point(f.from));
        }
        self.bits.iter_mut().flatten().for_each(|b| b.body.pose = *d * b.body.pose);
        self.mind.ferry(d);
    }
    pub fn new(kind: Arc<Kind>, pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32, rng: &mut Rng) -> Flayed {
        let bits = BITS.map(|b| {
            *ids += 1;
            let grid = kind.shape(b)?.clone();
            Some(Piece { rows0: rows(&grid), seen: 1, held: grid.count, body: Body::new(*ids, grid, Pose::identity()) })
        });
        let mut f = Flayed {
            id: bits[0].as_ref().unwrap().body.id,
            bits,
            feet: Default::default(),
            pos,
            yaw,
            vel: Vec3::ZERO,
            kb: Vec3::ZERO,
            tugs: [None; 6],
            sway: super::Give::default(),
            twist: Vec2::ZERO,
            numb: 0.0,
            poise: 0.0,
            since_reel: 9.0,
            y: kind.tall,
            kind,
            y_v: 0.0,
            grip: Grip::default(),
            rung: None,
            tilt: Vec2::ZERO,
            tilt_v: Vec2::ZERO,
            roll: 0.0,
            gape: 0.2,
            gape_v: 0.0,
            reload: 0.8 + 2.0 * rng.f(),
            shot: None,
            leak: false,
            strain: 0.0,
            act: Act::Idle,
            t: 0.0,
            nth: 0,
            ache: Ache::default(),
            phase: rng.f(),
            cool: 0.6 + rng.f(),
            queue: false,
            wait: false,
            unseen: false,
            detour: (1.0, 0.0),
            stuck: 0.0,
            butt: None,
            mode,
            pool: 1.0,
            alive: true,
            burning: false,
            seed: rng.f() * 50.0,
            last: String::new(),
            over: 0.0,
            since_trip: 9.0,
            still: 0.0,
            mind: Mind::default(),
            order: None,
            haste: 0.0,
            fed: 0.0,
            prey: Vec3::ZERO,
        };
        for k in 0..6 {
            f.feet[k].left = f.kind.limbs[k].low * f.kind.limbs[k].on as i32 as f32;
            let at = f.rest(k);
            (f.feet[k].at, f.feet[k].from) = (at, at);
        }
        f.place();
        for b in f.bits.iter_mut().flatten() {
            b.body.prev = b.body.pose;
        }
        f
    }

    /// Scagliato fuori da un portale, con le zampe raccolte.
    pub fn burst_out(&mut self, y: f32, vel: Vec3) {
        (self.y, self.y_v, self.vel) = (y, vel.y, flat(vel));
        self.mind = Mind::awake();
        self.set(Act::Leap { hit: true });
        self.place();
        self.bodies_mut().for_each(|b| b.prev = b.pose);
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.bits.iter().flatten().map(|b| &b.body)
    }
    pub fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        self.bits.iter_mut().flatten().map(|b| &mut b.body)
    }
    pub fn part(&self, b: Bit) -> Option<&Body> {
        self.bits[b.id()].as_ref().map(|p| &p.body)
    }
    pub fn center(&self) -> Vec3 {
        let high = self.y.min(self.kind.tall);
        self.pos + self.grip.n * (self.y - high) + self.grip.show * Vec3::Y * high
    }
    pub fn forward(&self) -> Vec3 {
        vec3(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }
    /// Quanto è buona una zampa: 1 intera, 0 persa.
    pub fn leg(&self, k: usize) -> f32 {
        let q = self.feet[k].left / self.kind.limbs[k].low;
        if q < 0.25 { 0.0 } else { q }
    }
    pub fn legs(&self) -> f32 {
        self.mean(|_| true)
    }
    /// Ha, o aveva, questa zampa?
    fn has(&self, k: usize) -> bool {
        self.kind.limbs[k].on
    }
    /// Quanto sono buone in media le zampe con cui è nato, fra quelle che `of` sceglie.
    fn mean(&self, of: impl Fn(usize) -> bool) -> f32 {
        let (sum, n) = (0..6).filter(|k| self.has(*k) && of(*k)).fold((0.0, 0), |a, k| (a.0 + self.leg(k), a.1 + 1));
        if n == 0 { 0.0 } else { sum / n as f32 }
    }
    pub fn down(&self) -> bool {
        matches!(self.act, Act::Fall(_) | Act::Flipped)
    }
    /// Sta prendendo lo slancio, o è già in volo.
    pub(super) fn leaping(&self) -> bool {
        matches!(self.act, Act::Coil | Act::Leap { .. })
    }
    /// Ha appena cominciato a caricare un colpo o un balzo.
    pub(super) fn poised(&self) -> bool {
        matches!(self.act, Act::Raise(_) | Act::Coil)
    }
    /// Un attacco già partito, che a questa distanza arriverebbe adesso. Con `far` zero basta che sia cominciato.
    pub(super) fn striking(&self, far: f32) -> bool {
        match self.act {
            Act::Raise(_) => far == 0.0 || self.t > 0.25 && far < 2.6,
            Act::Stab { hit, .. } => !hit && far < 2.6,
            Act::Coil => far == 0.0,
            Act::Leap { hit } => !hit && far < 4.0,
            _ => false,
        }
    }
    pub fn airborne(&self) -> bool {
        matches!(self.act, Act::Leap { .. } | Act::Toss(_))
    }
    fn set(&mut self, a: Act) {
        self.act = a;
        self.t = 0.0;
        self.nth += 1;
    }
    pub fn alarm(&mut self) {
        self.set(Act::Alarm);
    }
    /// Quanto è in forze per correre e saltare: zampe e corpo.
    pub fn fit(&self) -> f32 {
        self.legs() * (self.pool * 2.0).clamp(0.3, 1.0)
    }
    /// Quanto sono buone le zampe di sinistra e di destra.
    pub fn sides(&self) -> [f32; 2] {
        [0, 1].map(|s| self.mean(|k| k % 2 == s))
    }
    /// Non ragiona più: brucia, si trascina, o è un impulsivo ridotto male.
    pub fn mad(&self) -> bool {
        let hot = super::mind::temper(self.id) > 0.45;
        self.burning || self.legs() < 0.35 || hot && (self.pool < 0.45 || self.legs() < 0.7)
    }
    pub fn ready(&self) -> bool {
        self.cool <= 0.0 && matches!(self.act, Act::Run)
    }
    /// Da quanti secondi si struscia contro qualcosa.
    pub fn blocked(&self) -> f32 {
        self.stuck
    }
    fn say(&mut self, out: &mut Out, s: &str) {
        self.last = s.to_string();
        out.ev.push(Ev::Note(s.to_string()));
    }
    /// Un dado per un gesto: diverso per individuo, zampa, volta.
    fn die_of(&self, k: usize, what: u32) -> f32 {
        dice(self.id, k, self.nth, what)
    }
    /// Un tratto fisso di questo individuo, da -1 a 1.
    fn trait_of(&self, what: u32) -> f32 {
        dice(self.id, 0, 0, 40 + what)
    }
    /// Fermo e tranquillo.
    fn calm(&self) -> bool {
        matches!(self.act, Act::Idle | Act::Run) && matches!(self.mind.mood, Mood::Calm | Mood::Alert) && flat(self.vel).length() < 0.4
    }
    /// Ogni tanto, tranquillo, si affila le lame una contro l'altra: 0..1 mentre lo fa.
    fn whet(&self) -> f32 {
        let every = 8.0 + 3.0 * self.trait_of(3);
        let u = (self.t + self.seed).rem_euclid(every);
        let on = self.calm() && self.leg(0) > 0.6 && self.leg(1) > 0.6;
        if on && u < 1.7 { (u / 0.3).min((1.7 - u) / 0.4).clamp(0.0, 1.0) } else { 0.0 }
    }
    /// Dove vorrebbe appoggiare la zampa `k`.
    fn rest(&self, k: usize) -> Vec3 {
        let l = self.kind.limbs[k];
        // ognuno sta un po' più largo o più stretto; una zampa che duole si tiene sotto il corpo
        let near = (0.45 + 0.55 * self.leg(k)) * (1.0 - 0.24 * self.ache.limb[k]) * (1.0 + 0.07 * self.trait_of(0));
        let hip = vec3(l.hip.x, 0.0, l.hip.z);
        self.pos + self.grip.lay * Quat::from_rotation_y(self.yaw) * (hip + (l.rest - hip) * near)
    }

    // ------------------------------------------------------------------ danni

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Bit, Vec3, u8)> {
        // lontano dal corpo non c'è niente da guardare
        let c = self.center() - o;
        if (c - d * c.dot(d).max(0.0)).length() > 2.2 {
            return None;
        }
        let mut best: Option<(f32, Bit, Vec3, u8)> = None;
        for b in BITS {
            let Some(p) = &self.bits[b.id()] else { continue };
            let lim = best.map_or(max, |b| b.0);
            if let Some(h) = super::voxel::raycast_world(&p.body.grid, &p.body.pose, o, d, lim) {
                best = Some((h.t, b, p.body.pose.rotation * h.normal, p.body.grid.get(h.cell)));
            }
        }
        best
    }

    pub fn damage(&mut self, bit: Bit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.mind.stung = true;
        let shot = &super::nest::dulled(shot, self.fed);
        if self.still > 0.0 && shot.force > 0.5 {
            return self.smash(dir, rng, out);
        }
        if let Some(p) = self.bits[bit.id()].as_ref().filter(|_| shot.heat == 0.0) {
            out.ev.push(Ev::Dent { body: p.body.id, at, dir, deep: super::dent(shot.force) });
        }
        // il cratere segue la grandezza del corpo: più piccolo non vuol dire più fragile
        let radius = shot.radius * SIZE;
        let c = at + dir * radius * 0.45;
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            let pose = p.body.pose;
            let local = pose.inverse_transform_point(c);
            let d = pose.rotation.inverse() * dir;
            if shot.heat > 0.0 {
                p.body.grid.warm(local, radius * 3.0, shot.heat);
            }
            // le ossa su cui cammina sono dense: servono più colpi di quanti ne farebbe pensare lo spessore
            let power = shot.power * if matches!(b, Bit::Low(_)) { 0.6 * self.kind.brittle } else { 1.0 };
            // le corazze sono rette da nodi di tendine: ogni botta sulla placca li strappa un po'
            let torn = if b == bit && shot.heat == 0.0 {
                p.body.grid.unpeg(pose.inverse_transform_point(at), 0.09, shot.force * SHAKE)
            } else {
                vec![]
            };
            let mut gone = p.body.grid.strike(local, d, radius, power, shot.pierce);
            gone.extend(torn);
            if gone.is_empty() {
                continue;
            }
            self.pool -= gone.len() as f32 * self.kind.wear * if b == Bit::Body { WEAR_BODY } else { WEAR_LIMB };
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: VOX,
                dir,
                force: shot.force,
            });
        }
        self.pool -= shot.force * 0.020;

        self.recoil(at, dir, shot.force, out);
        let f = shot.force.powf(0.6);
        // si ricorda dove l'hanno colpito: la zampa zoppica, il corpo si ritrae da quella parte
        let local = Quat::from_rotation_y(-self.yaw) * (at - self.center());
        self.ache.body(vec2(local.x, -local.z), 0.16 * f);
        let near = (0..6).min_by(|a, b| {
            let d = |k: usize| self.kind.limbs[k].hip.distance(local);
            d(*a).total_cmp(&d(*b))
        });
        if let (Bit::Body | Bit::Jaw, Some(k)) = (bit, near) {
            self.ache.hurt(k, 0.09 * f);
        }
        if let Bit::Up(k) | Bit::Low(k) = bit {
            self.ache.hurt(k, 0.30 * f);
            // la zampa scarta
            self.feet[k].at += flat(dir) * 0.10 * SIZE * f;
        }
        if let Some(g) = self.kind.gun.filter(|_| self.bits[1].is_some()) {
            let hit = Pose::from_parts(self.center(), self.spin()).inverse_transform_point(at);
            if bit == Bit::Jaw || bit == Bit::Body && cap(hit, g.at, g.muzzle, 0.0, 0.0) < 0.34 {
                self.strain += shot.force;
            }
        }
        if bit == Bit::Jaw {
            self.gape_v += 6.0 * f;
        }
        self.shed(dir, shot.force, shot.way, rng, out);
        if self.alive && shot.force > 3.0 && self.act != Act::Idle && matches!(self.act, Act::Leap { .. }) {
            self.say(out, "Caught in mid-air: it flips over");
            self.toss(dir * 3.0 + Vec3::Y * 1.5, rng, out);
        }
    }

    /// Contraccolpo: il corpo scarta e si torce attorno al punto colpito, le zampe restano piantate e perde passo.
    /// Rallenta ma non si ferma: solo tante botte di fila lo piegano, e non più spesso di ogni `REEL` secondi.
    fn recoil(&mut self, at: Vec3, dir: Vec3, force: f32, out: &mut Out) {
        let f = force.powf(0.6);
        let arm = (at - self.center()).cross(dir * f);
        let t = Quat::from_rotation_y(-self.yaw) * arm;
        self.tilt_v += vec2(t.z, t.x) * 3.6;
        self.twist.y += arm.y * 13.0;
        self.sway.vel += dir * f * 2.6;
        // una raffica continua lo respinge solo fino a un certo punto
        let push = flat(dir) * force * 0.42;
        let had = self.kb.dot(flat(dir).normalize_or_zero());
        self.kb += push * (1.0 - had / 2.2).clamp(if force > 5.0 { 0.6 } else { 0.0 }, 1.0);
        self.numb = (self.numb + 0.12 * f).min(0.5);
        self.poise += force;
        if self.poise > POISE && self.since_reel > REEL {
            self.reel(0.16, "Too many hits at once: its legs buckle", out);
        }
    }

    /// Perde l'attacco che stava preparando e si piega per un attimo.
    fn reel(&mut self, secs: f32, why: &str, out: &mut Out) {
        if !matches!(self.act, Act::Run | Act::Spit(_) | Act::Alarm | Act::Coil | Act::Raise(_) | Act::Stab { .. } | Act::Rise | Act::Idle) {
            return;
        }
        (self.poise, self.since_reel) = (0.0, 0.0);
        self.cool = self.cool.max(0.45);
        self.say(out, why);
        out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.6));
        self.set(Act::Fall(secs));
    }

    /// Una lama larga lo prende in pieno: il corpo intero va dalla parte della sventolata, e gira con lei.
    pub fn swat(&mut self, at: Vec3, v: Vec3, out: &mut Out) {
        let n = flat(v).normalize_or_zero();
        self.kb = flat(self.kb) * 0.3 + flat(v);
        self.vel *= 0.2;
        self.sway.vel += n * 3.4 + Vec3::Y * 1.2;
        self.twist.y += (at - self.center()).cross(n).y.clamp(-0.5, 0.5) * 16.0;
        // si inclina dalla parte in cui vola
        let t = Quat::from_rotation_y(-self.yaw) * Vec3::Y.cross(n);
        self.tilt_v += vec2(t.z, t.x) * 6.5;
        self.numb = 0.5;
        if let Act::Leap { .. } = self.act {
            self.vel = flat(v) * 0.5;
        }
        self.reel(0.24, "The blade shoves it aside: attack broken", out);
    }

    /// Chi vola addosso a un compagno gli passa parte della spinta. `n` va da `a` a `b`.
    pub fn knock_on(a: &mut Flayed, b: &mut Flayed, n: Vec3) {
        let hit = (a.kb - b.kb).dot(n);
        if hit < 2.8 {
            return;
        }
        for (f, v) in [(a, n * hit * -0.45), (b, n * hit * 0.55)] {
            f.kb += v;
            f.sway.vel += v * 0.5;
            f.tilt_v.x += (Quat::from_rotation_y(-f.yaw) * v).x * -0.9;
            f.numb = f.numb.max(0.35);
        }
    }

    /// Cosa si è staccato, e come reagisce.
    fn shed(&mut self, dir: Vec3, force: f32, way: Way, rng: &mut Rng, out: &mut Out) {
        let vel = self.vel * 0.7 + self.kb + dir * (1.0 + force * 0.6) + Vec3::Y * (1.4 + force * 0.3);
        let (mut lost, mut hurt): (Vec<Bit>, bool) = (vec![], false);
        let mut worn = [false; BITS.len()];
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            let torn = b == Bit::Jaw && self.strain > TORN;
            if p.body.grid.rev == p.seen && !torn {
                continue;
            }
            p.seen = p.body.grid.rev;
            if p.body.grid.count == p.held && !torn {
                continue;
            }
            worn[b.id()] = true;
            // l'organo che spara è una sacca sotto pressione: bucata per bene, scoppia e cede tutta
            let burst = b == Bit::Jaw && self.kind.gun.is_some() && self.kind.jaw.as_ref().is_some_and(|j| p.body.grid.count * 100 < j.count * 72 || self.strain > TORN);
            let g = &mut p.body.grid;
            // una fetta assottigliata cede, e porta via tutto ciò che sta sotto
            if matches!(b, Bit::Low(_) | Bit::Up(_)) {
                let now = rows(g);
                for y in 1..now.len() - 1 {
                    if now[y] > 0 && now[y] * 100 < p.rows0[y] * 45 {
                        let cells: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y == y as i32).collect();
                        let pose = p.body.pose;
                        let gone = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
                        out.ev.push(Ev::Voxels { cells: gone.collect(), size: VOX, dir, force });
                        cells.into_iter().for_each(|i| _ = g.remove(i));
                    }
                }
            }
            let near = |cs: &[usize]| cs.iter().filter(|&&i| g.center(g.cell_of(i)).length() < 0.15 * SIZE).count();
            let comps = g.components();
            let main = match b {
                _ if burst => None,
                Bit::Body => (!comps.is_empty()).then_some(0),
                _ => (0..comps.len()).map(|i| (near(&comps[i]), i)).max().filter(|(n, _)| *n >= 8).map(|(_, i)| i),
            };
            let pose = p.body.pose;
            for (i, cells) in comps.iter().enumerate() {
                if Some(i) == main {
                    continue;
                }
                if cells.len() < 14 {
                    let gone = cells.iter().map(|&k| (pose.transform_point(g.center(g.cell_of(k))), g.cells[k]));
                    out.ev.push(Ev::Voxels { cells: gone.collect(), size: VOX, dir, force });
                    cells.iter().for_each(|&k| _ = g.remove(k));
                } else {
                    let ang = vec3(rng.s(), rng.s(), rng.s()) * (5.0 + force);
                    out.groups.push(Group { items: vec![(g.extract(cells), pose)], links: vec![], vel, ang });
                }
            }
            (p.seen, p.held) = (p.body.grid.rev, p.body.grid.count);
            hurt |= b == Bit::Body;
            if main.is_none() {
                self.bits[b.id()] = None;
                lost.push(b);
            }
        }
        // chi resta senza attacco segue
        for k in 0..6 {
            let hip = self.kind.limbs[k].hip;
            let hold = |g: &Grid| g.around(hip, 0.15 * SIZE).filter(|&i| g.center(g.cell_of(i)).distance(hip) < 0.15 * SIZE).count();
            let held = |s: &Self| s.bits[0].as_ref().map_or(0, |b| hold(&b.body.grid));
            let torn = hurt && held(self) * 100 < hold(&self.kind.body) * 35;
            if self.bits[Bit::Up(k).id()].is_none() || torn {
                let mut g = Group { items: vec![], links: vec![], vel, ang: vec3(rng.s(), rng.s(), rng.s()) * 6.0 };
                self.take_leg(k, None, &mut g);
                if !g.items.is_empty() {
                    lost.push(Bit::Up(k));
                    out.groups.push(g);
                }
            }
        }
        // quanto osso resta sotto ogni ginocchio
        let mut broken = vec![];
        for k in 0..6 {
            if self.bits[Bit::Low(k).id()].is_some() && !worn[Bit::Low(k).id()] {
                continue;
            }
            let now = self.bits[Bit::Low(k).id()].as_ref().map_or(0.0, |p| {
                let g = &p.body.grid;
                let y = g.solid().map(|i| g.cell_of(i).y).min().unwrap_or(0);
                -(g.origin.y + y as f32 * VOX)
            });
            let now = now.clamp(0.0, self.kind.limbs[k].low);
            if now < self.feet[k].left - 0.10 * SIZE {
                broken.push((k, now));
            }
            self.feet[k].left = self.feet[k].left.min(now);
        }
        for (k, _) in &broken {
            self.pool -= if is_blade(*k) { 0.09 } else { 0.06 };
        }
        if self.pool <= 0.0 || self.bits[0].is_none() {
            // il modo di morire dipende dall'arma che lo finisce
            // il corpo prende tutta la spinta che da vivo reggeva sulle zampe
            self.kb += flat(dir) * force.min(9.0) * 0.8;
            let how = match way {
                Way::Pierce => "all its legs give way at once",
                Way::Cut => "the blade cuts it in half",
                Way::Burst => "the blast tears it open",
            };
            self.say(out, &format!("Body spent: {how}"));
            self.die(way, rng, out);
            return;
        }
        if lost.contains(&Bit::Jaw) {
            out.ev.push(Ev::Severed(self.center()));
            if self.kind.gun.is_some() {
                self.leak = true;
                self.say(out, "Organ torn off: it cannot shoot, so it charges");
                if matches!(self.act, Act::Spit(_)) {
                    self.set(Act::Run);
                }
            } else {
                self.say(out, "Jaw torn off: no more biting");
            }
        }
        for (k, now) in broken {
            self.on_break(k, now, dir, rng, out);
        }
    }

    fn on_break(&mut self, k: usize, now: f32, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        let s = side(k);
        out.ev.push(Ev::Severed(self.center()));
        out.ev.push(Ev::Sound(Snd::Crack, self.feet[k].at, 1.0));
        let stump = now > self.kind.limbs[k].low * 0.25;
        let legs = (0..6).filter(|k| self.leg(*k) > 0.0).count();
        let same = (0..6).filter(|j| side(*j) == s && self.leg(*j) > 0.0).count();
        let blades = (0..2).filter(|k| self.leg(*k) > 0.0).count();
        let msg = match (is_blade(k), stump) {
            _ if legs == 0 => "No bones left: it drags itself on its belly",
            _ if same == 0 => "No legs on one side: it crawls in circles",
            (true, true) => "Blade snapped: now it stabs with the stump",
            (true, false) if blades == 0 => "Both blades gone: it goes for the bite",
            (true, false) => "Blade lost: it attacks with the other",
            (false, true) => "Bone snapped: it falls, gets up on the stump and limps",
            (false, false) => "Leg lost: it falls and carries on with the rest",
        };
        self.say(out, msg);
        // la corsa finisce per terra dal lato che non regge più
        let speed = flat(self.vel).length();
        self.tilt_v += vec2(-s * 5.0, if k / 2 == 2 { 1.5 } else { -4.0 }) * (0.5 + speed * 0.15);
        self.yaw += -s * 0.15 * (0.5 + rng.f());
        self.kb += flat(dir) * 0.6;
        match self.act {
            Act::Toss(_) | Act::Flipped | Act::Leap { .. } => {}
            Act::Fall(d) => self.act = Act::Fall((d + 0.15).min(1.1)),
            _ => self.set(Act::Fall(0.42 + 0.05 * speed)),
        }
    }

    /// Inciampa in qualcosa davanti a sé.
    pub fn trip(&mut self, rng: &mut Rng, out: &mut Out) {
        if self.since_trip < 2.0 || !matches!(self.act, Act::Run | Act::Raise(_)) {
            return;
        }
        self.since_trip = 0.0;
        if rng.f() < 0.35 {
            self.say(out, "It trips over its mate and goes flying");
            let f = self.vel * 0.8;
            self.toss(f + Vec3::Y * 3.4, rng, out);
        } else {
            self.say(out, "It trips over a fallen mate");
            self.tilt_v += vec2(rng.s() * 5.0, -7.0);
            self.set(Act::Fall(0.45 + 0.3 * rng.f()));
        }
    }

    /// Spinto indietro senza perdere l'equilibrio.
    pub fn shove(&mut self, v: Vec3) {
        self.kb += flat(v);
    }

    /// La punta di una zampa che ha ancora.
    pub fn tip(&self, k: usize) -> Option<Vec3> {
        self.part(Bit::Up(k)).map(|_| self.feet[k].at)
    }
    /// Quanto lontano dall'anca può arrivare la punta tirando verso `dir`, a zampa tesa.
    pub fn taut(&self, k: usize, dir: Vec3) -> Vec3 {
        let l = limb(k);
        let hip = self.part(Bit::Up(k)).map_or(self.center(), |b| b.pose.translation);
        hip + dir * (l.up + self.feet[k].left.max(0.12 * SIZE)) * 0.985
    }
    /// Qualcuno tiene la punta di una zampa in `p` e tira con forza `f`: il corpo gli va dietro e s'inclina.
    pub fn tug(&mut self, k: Option<usize>, p: Vec3, f: f32) {
        if let Some(k) = k {
            self.tugs[k] = Some(p);
        }
        let dir = (p - self.center()).normalize_or(Vec3::Y);
        self.sway.vel += dir * f * 34.0 * super::DT;
        let t = Quat::from_rotation_y(-self.yaw) * Vec3::Y.cross(dir);
        self.tilt_v -= vec2(t.z, t.x) * f * 16.0 * super::DT;
        self.numb = self.numb.max(0.6);
    }
    /// Gli insetti gli mangiano la carne che trovano in superficie, una parte `share` alla volta: resta l'osso.
    /// Non toglie vita: quando muore lo decide chi lo mangia.
    pub fn devour(&mut self, share: f32, rng: &mut Rng, out: &mut Out) {
        let mut cells = vec![];
        for p in self.bits.iter_mut().flatten() {
            let (g, pose) = (&mut p.body.grid, p.body.pose);
            let soft = |m: u8| matches!(m, mat::FLESH | mat::MUSCLE | mat::MUSCLE_Z | mat::SINEW | mat::TAR);
            let bare = |g: &Grid, i: usize| {
                let c = g.cell_of(i);
                [IVec3::X, IVec3::Y, IVec3::Z].iter().any(|d| g.get(c + *d) == 0 || g.get(c - *d) == 0)
            };
            let meal: Vec<usize> = g.solid().filter(|&i| soft(g.cells[i]) && bare(g, i)).collect();
            for i in meal {
                if rng.f() < share {
                    if rng.f() < 0.05 {
                        cells.push((pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
                    }
                    g.remove(i);
                }
            }
            (p.seen, p.held) = (g.rev, g.count);
        }
        if !cells.is_empty() {
            out.ev.push(Ev::Voxels { cells, size: VOX, dir: Vec3::Y, force: 1.6 });
        }
    }

    /// Un morso: la carne del pezzo `id` attorno a `at` (sue coordinate) viene via. Dice quanta ce n'era.
    pub fn nibble(&mut self, id: u32, at: Vec3, r: f32, rng: &mut Rng, out: &mut Out) -> usize {
        let Some(p) = self.bits.iter_mut().flatten().find(|p| p.body.id == id) else { return 0 };
        let (g, pose) = (&mut p.body.grid, p.body.pose);
        let near: Vec<usize> = g.around(at, r).filter(|&i| g.center(g.cell_of(i)).distance(at) < r).collect();
        let soft = |m: u8| matches!(m, mat::FLESH | mat::MUSCLE | mat::MUSCLE_Z | mat::SINEW | mat::TAR);
        let meal: Vec<usize> = near.into_iter().filter(|&i| soft(g.cells[i])).collect();
        let mut cells = vec![];
        for &i in &meal {
            if cells.len() < 3 && rng.f() < 0.10 {
                cells.push((pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
            }
            g.remove(i);
        }
        (p.seen, p.held) = (g.rev, g.count);
        if !cells.is_empty() {
            out.ev.push(Ev::Voxels { cells, size: VOX, dir: Vec3::Y, force: 2.2 });
        }
        meal.len()
    }

    /// Una zampa scardinata dall'anca: quella presa, o la più vicina a `at`. Senza più zampe si strappa la carne.
    pub fn wrench(&mut self, bit: Bit, at: Vec3, pull: Vec3, rng: &mut Rng, out: &mut Out) {
        let hip = |f: &Flayed, k: usize| f.bits[Bit::Up(k).id()].as_ref().map(|p| p.body.pose.translation);
        let leg = match bit {
            Bit::Up(k) | Bit::Low(k) if hip(self, k).is_some() => Some(k),
            _ => (0..6).filter_map(|k| hip(self, k).map(|h| (h.distance(at), k))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1),
        };
        self.pool -= 0.16;
        let Some(p) = leg.and_then(|k| self.bits[Bit::Up(k).id()].as_mut()) else {
            let rip = Shot { radius: 0.34, wide: 0.42, power: 6.0, force: 6.0, pierce: 2.8, crack: 0.8, ..super::arms::BLADE };
            return self.damage(bit, at, pull, &rip, rng, out);
        };
        let (g, pose) = (&mut p.body.grid, p.body.pose);
        let root: Vec<usize> = g.solid().filter(|&i| g.center(g.cell_of(i)).length() < 0.16 * SIZE).collect();
        let cells = root.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
        out.ev.push(Ev::Voxels { cells, size: VOX, dir: pull, force: 4.0 });
        root.into_iter().for_each(|i| _ = g.remove(i));
        self.kb += flat(pull) * 1.5;
        self.shed(pull, 2.8, Way::Pierce, rng, out);
    }

    /// Lanciato in aria da un'esplosione o da un inciampo.
    pub fn toss(&mut self, v: Vec3, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.vel = flat(v);
        self.kb = Vec3::ZERO;
        self.y_v = v.y.max(1.5);
        let spin = (3.5 + 3.0 * rng.f()) * if rng.f() < 0.5 { -1.0 } else { 1.0 };
        self.set(Act::Toss(spin));
        out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.6));
    }

    /// Sparisce e basta: non resta niente da far cadere.
    pub fn vanish(&mut self) {
        self.alive = false;
        self.bits.iter_mut().for_each(|b| *b = None);
    }

    /// Qualcosa lo tiene per aria e lo porta a questa velocità: lui può solo annaspare.
    pub fn lift(&mut self, v: Vec3) {
        if !matches!(self.act, Act::Toss(_)) {
            self.set(Act::Toss(2.2));
        }
        (self.vel, self.kb) = (flat(v), Vec3::ZERO);
        // la gravità di questo passo si paga in anticipo
        self.y_v = v.y + 13.0 * super::DT;
        self.numb = 1.0;
    }
    /// Una scarica: perde il colpo che preparava e le zampe si piegano.
    pub fn jolt(&mut self, rng: &mut Rng, out: &mut Out) {
        self.numb = 1.0;
        self.tilt_v += vec2(rng.s(), rng.s()) * 5.0;
        self.reel(0.45, "Lightning runs through it: every muscle locks", out);
    }

    /// Fuoco sul corpo. Restituisce dove far vedere le fiamme.
    pub fn blaze(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) -> Vec<Vec3> {
        let (mut flames, mut eaten, mut hot) = (vec![], false, 0);
        for b in BITS {
            let Some(p) = &mut self.bits[b.id()] else { continue };
            if !p.body.grid.burning() {
                continue;
            }
            hot += p.body.grid.embers();
            let was = p.body.grid.count;
            let (at, gone) = p.body.grid.burn(dt, 0.30);
            self.pool -= (was - p.body.grid.count) as f32 * WEAR_BODY * self.kind.wear;
            let pose = p.body.pose;
            flames.extend(at.iter().take(2).map(|p| pose.transform_point(*p)));
            eaten |= gone;
        }
        if hot > 60 && !self.burning {
            self.burning = true;
            self.say(out, "On fire: it does not stop, it runs faster");
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.7));
        }
        self.burning &= hot > 0;
        if self.burning {
            self.pool -= dt * 0.12;
        }
        if eaten || self.pool <= 0.0 {
            self.shed(Vec3::NEG_Y, 0.5, Way::Pierce, rng, out);
        }
        flames
    }

    fn take_leg(&mut self, k: usize, root: Option<usize>, g: &mut Group) {
        let l = self.kind.limbs[k];
        let up = self.bits[Bit::Up(k).id()].take().map(|p| {
            g.items.push((p.body.grid, p.body.pose));
            let me = g.items.len() - 1;
            if let Some(r) = root {
                g.links.push((r, me, l.hip, Vec3::ZERO));
            }
            me
        });
        if let Some(p) = self.bits[Bit::Low(k).id()].take() {
            g.items.push((p.body.grid, p.body.pose));
            if let Some(u) = up {
                g.links.push((u, g.items.len() - 1, vec3(0.0, -l.up, 0.0), Vec3::ZERO));
            }
        }
    }

    /// Il corpo passa alla fisica con lo slancio che aveva: intero, in due metà, o a pezzi.
    fn die(&mut self, way: Way, rng: &mut Rng, out: &mut Out) {
        self.alive = false;
        let burst = way == Way::Burst;
        let c = self.center();
        out.ev.push(Ev::Died(c, burst));
        out.ev.push(Ev::Sound(if burst { Snd::Splat } else { Snd::Groan }, c, 1.0));
        let v = self.vel + self.kb;
        let side = Quat::from_rotation_y(self.yaw) * Vec3::X;
        // il davanti si pianta e il resto gli rotola sopra
        let ang = side * -flat(v).length() * 0.9 + Vec3::Y * rng.s() * 2.0;
        let mut g = Group { items: vec![], links: vec![], vel: v + Vec3::Y * 1.2, ang };
        let Some(mut b) = self.bits[0].take() else { return };
        if burst {
            let pose = b.body.pose;
            let gone = b.body.grid.carve(vec3(0.0, 0.0, -0.36) * SIZE, 0.36 * SIZE, 3.0);
            out.ev.push(Ev::Burst(c));
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: VOX,
                dir: Vec3::Y,
                force: 7.0,
            });
            // il corpo può essersi aperto in più pezzi
            for cells in b.body.grid.components() {
                if cells.len() > 40 {
                    let d = vec3(rng.s(), 0.8 + rng.f(), rng.s()) * 2.4;
                    let ang = vec3(rng.s(), rng.s(), rng.s()) * 7.0;
                    let items = vec![(b.body.grid.extract(&cells), pose)];
                    out.groups.push(Group { items, links: vec![], vel: v + d, ang });
                }
            }
            for k in 0..6 {
                let mut g = Group { items: vec![], links: vec![], vel: Vec3::ZERO, ang: Vec3::ZERO };
                self.take_leg(k, None, &mut g);
                let l = self.kind.limbs[k];
                let away = Quat::from_rotation_y(self.yaw) * vec3(l.hip.x, 0.0, l.hip.z).normalize_or(Vec3::X);
                g.vel = v + away * (2.5 + 2.5 * rng.f()) + Vec3::Y * (2.0 + 2.5 * rng.f());
                g.ang = vec3(rng.s(), rng.s(), rng.s()) * 9.0;
                if !g.items.is_empty() {
                    out.groups.push(g);
                }
            }
            if let Some(j) = self.bits[1].take() {
                let vel = v + self.forward() * 3.0 + Vec3::Y * 3.0;
                let ang = side * 9.0;
                out.groups.push(Group { items: vec![(j.body.grid, j.body.pose)], links: vec![], vel, ang });
            }
            return;
        }
        if way == Way::Cut && self.halve(&mut b.body, v, rng, out) {
            return;
        }
        g.items.push((b.body.grid, b.body.pose));
        if let Some(j) = self.bits[1].take() {
            g.items.push((j.body.grid, j.body.pose));
            g.links.push((0, 1, self.hinge(), Vec3::ZERO));
        }
        for k in 0..6 {
            self.take_leg(k, Some(0), &mut g);
        }
        out.groups.push(g);
    }

    /// Tagliato in due: ogni metà cade dalla sua parte con le zampe che le restano attaccate.
    fn halve(&mut self, body: &mut Body, v: Vec3, rng: &mut Rng, out: &mut Out) -> bool {
        let pose = body.pose;
        let (g, along) = (&mut body.grid, vec3(rng.s() * 0.35, 0.0, 1.0).normalize());
        let mid = g.centroid();
        let cut: Vec<usize> = g.solid().filter(|&i| (g.center(g.cell_of(i)) - mid).dot(along).abs() < VOX * 0.95).collect();
        let cells = cut.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
        cut.into_iter().for_each(|i| _ = g.remove(i));
        let parts: Vec<Vec<usize>> = g.components().into_iter().filter(|c| c.len() > 60).collect();
        out.ev.push(Ev::Voxels { cells, size: VOX, dir: Vec3::Y, force: 2.0 });
        if parts.len() < 2 {
            return false;
        }
        let mut halves: Vec<(Vec3, Group)> = parts
            .iter()
            .map(|cells| {
                let half = g.extract(cells);
                let c = half.centroid();
                let away = pose.rotation * (along * (c - mid).dot(along).signum());
                let vel = v * 0.7 + away * (1.3 + 0.6 * rng.f()) + Vec3::Y * 1.4;
                // si apre come un libro: ogni metà si rovescia verso il taglio
                let ang = away.cross(Vec3::Y) * 2.2 + Vec3::Y * rng.s();
                (c, Group { items: vec![(half, pose)], links: vec![], vel, ang })
            })
            .collect();
        let near = |at: Vec3, halves: &[(Vec3, Group)]| {
            let far = |k: &usize| halves[*k].0.distance(at);
            (0..halves.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
        };
        if let Some(j) = self.bits[1].take() {
            let k = near(self.hinge(), &halves);
            halves[k].1.items.push((j.body.grid, j.body.pose));
            halves[k].1.links.push((0, 1, self.hinge(), Vec3::ZERO));
        }
        for leg in 0..6 {
            let k = near(self.kind.limbs[leg].hip, &halves);
            self.take_leg(leg, Some(0), &mut halves[k].1);
        }
        out.groups.extend(halves.into_iter().map(|h| h.1));
        true
    }

    // --------------------------------------------------------------- miracoli

    /// Un miracolo lo prende: `by` è la parte di vita che se ne va, oltre al cratere.
    pub fn smite(&mut self, by: f32, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        if self.still > 0.0 {
            return self.smash(dir, rng, out);
        }
        self.mind.stung = true;
        self.pool -= by;
        let c = self.center();
        let way = super::miracle::way(force);
        let shot = Shot { way, radius: 0.24, wide: 0.24, power: 3.0, force, pierce: 2.4, crack: 0.0, heat: 0.0 };
        match self.raycast(c - dir * 1.6 * SIZE, dir, 3.2 * SIZE).filter(|_| by > 0.2) {
            Some((t, b, ..)) => self.damage(b, c + dir * (t - 1.6 * SIZE), dir, &shot, rng, out),
            None => {
                self.recoil(c, dir, force.min(2.0), out);
                self.shed(dir, force, way, rng, out);
            }
        }
    }

    /// Statua di sale per qualche secondo. Se era in aria, cade così com'è.
    pub fn petrify(&mut self, secs: f32) {
        self.still = self.still.max(secs);
        self.burning = false;
        self.bodies_mut().for_each(|b| b.salt = true);
    }
    fn stand_still(&mut self, dt: f32, walls: &dyn WallProbe) {
        self.still -= dt;
        let soil = walls.ground(self.pos);
        super::follow(&mut self.pos.y, &mut self.y, soil, dt);
        if self.airborne() || self.y > self.kind.tall {
            self.y_v -= 13.0 * dt;
            self.y = (self.y + self.y_v * dt).max(1.13 * self.kind.low_at);
            let (at, down) = (self.center(), self.y_v * dt);
            self.feet.iter_mut().for_each(|f| f.at.y = (f.at.y + down).max(at.y - self.y));
            self.place();
        }
        if self.still <= 0.0 {
            self.bodies_mut().for_each(|b| b.salt = false);
        }
    }
    /// Una statua di sale colpita va in pezzi.
    fn smash(&mut self, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        self.alive = false;
        self.say(out, "Pillar of salt: it shatters");
        out.ev.push(Ev::Died(self.center(), false));
        let parts = self.bits.iter_mut().filter_map(|b| b.take()).map(|p| p.body).collect();
        super::miracle::shatter(parts, self.vel * 0.4 + self.kb + dir * 3.0, rng, out);
    }

    // ------------------------------------------------------------- chi spara

    /// Dove è attaccata la mascella, o l'organo.
    fn hinge(&self) -> Vec3 {
        self.kind.gun.map_or(JAW, |g| g.at)
    }
    /// Ha l'organo intero, sa dov'è chi gioca e può caricare un colpo.
    pub(super) fn primed(&self) -> bool {
        self.armed() && self.reload <= 0.0 && self.act == Act::Run && !self.grip.on && self.still <= 0.0 && self.mind.aware()
    }
    fn armed(&self) -> bool {
        self.kind.gun.is_some() && self.bits[1].is_some() && self.mode == Mode::Fight
    }
    pub(super) fn load(&mut self, out: &mut Out) {
        self.set(Act::Spit(0));
        out.ev.push(Ev::Sound(Snd::Groan, self.center(), 0.8));
    }

    /// Prende fuoco sul corpo.
    pub fn light(&mut self) {
        if let Some(p) = &mut self.bits[0] {
            p.body.grid.warm(vec3(0.0, 0.10, -0.1) * SIZE, 0.40 * SIZE, 4.0);
        }
    }

    // ------------------------------------------------------ mente e movimento

    /// `player`: posizione di chi insegue. Le ferite che gli fa finiscono in `out.hurt`.
    pub fn update(&mut self, dt: f32, player: Vec3, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.bodies_mut().for_each(|b| b.prev = b.pose);
        let wall = self.grip.wall();
        if self.grip.on && (self.still > 0.0 || self.airborne() || wall && self.down()) {
            self.let_go(walls);
        } else if wall && (self.legs() < CLIMB || self.kb.length() > 2.0 || self.numb > 0.72) {
            // colpito in parete non può barcollare: gli spuntoni si sfilano e viene giù
            self.say(out, "It loses its grip and falls");
            out.ev.push(Ev::Sound(Snd::Crack, self.center(), 0.8));
            let v = self.kb + self.grip.n * 2.2;
            self.let_go(walls);
            self.toss(v + Vec3::Y * 1.5, rng, out);
        }
        self.grip.settle(dt);
        if self.still > 0.0 {
            return self.stand_still(dt, walls);
        }
        self.t += dt;
        self.cool -= dt;
        self.since_trip += dt;
        self.since_reel += dt;
        self.poise = (self.poise - 7.0 * dt).max(0.0);
        self.numb = (self.numb - 1.1 * dt).max(0.0);
        self.sway.run(150.0, 13.0, 0.34 * SIZE, dt);
        self.twist.y += (-self.twist.x * 120.0 - self.twist.y * 12.0) * dt;
        self.twist.x = (self.twist.x + self.twist.y * dt).clamp(-0.7, 0.7);
        self.detour.1 -= dt;
        let time = self.t + self.seed;

        // con un ordine la meta non è chi gioca, e non attacca
        // in parete non si gira attorno a nessuno: si sale
        let order = self.order.filter(|_| !self.grip.on);
        let rung = self.rung.filter(|_| order.is_none() && !self.grip.on);
        let goal = order.map_or(rung.unwrap_or(player), |o| o.go);
        let climbing = self.grip.wall();
        let to = if self.grip.on { self.grip.steer(self.pos, goal) } else { flat(goal - self.pos) };
        let dist = to.length().max(if rung.is_some() { 1.5 } else { 0.0 });
        // quanto sta più in alto di lui chi gioca: da sotto un tetto non si morde nessuno
        let rise = player.y - self.pos.y;
        let level = !climbing && rung.is_none() && (-1.6..1.5).contains(&rise);
        let legs = self.legs();
        let fwd = self.forward();
        let blades = [self.leg(0), self.leg(1)];
        let reach = 0.35 + (1.05 + 0.55 * blades[0].max(blades[1])) * SIZE;
        // ogni osso in meno costa, e il primo spezzato lo fa già zoppicare; ma non arriva mai a zero
        let lame = (0..6).filter(|k| self.has(*k) && self.leg(*k) < 0.8).count().min(2) as i32;
        let top = order.map_or(PACE + self.haste, |o| o.pace);
        let mut pace = (0.55 * (top / PACE).min(1.0) + top * legs.powf(1.4) * 0.76f32.powi(lame)) * if self.burning { 1.25 } else { 1.0 };
        let mut turn = 3.2 + 3.0 * legs;
        let mut grip = 7.0;
        let mut gape = 0.28 + 0.10 * (time * 9.0).sin() * (self.mode == Mode::Fight) as i32 as f32;

        match self.act {
            Act::Idle => {
                pace = 0.0;
                gape = 0.16 + 0.10 * (time * 1.7).sin().max(0.0);
                if self.mode == Mode::Fight {
                    self.set(Act::Run);
                    out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.5));
                }
            }
            Act::Run => {
                let trapped = if self.grip.on { self.grip.trapped(self.pos, goal) } else { 0.0 };
                if self.mode == Mode::Dummy {
                    self.set(Act::Idle);
                } else if trapped > if climbing { 3.0 } else { 1.2 } {
                    self.force(player, walls, out);
                } else if self.grip.over(self.pos, goal) > 1.2 {
                    self.drop_on(player, walls, out);
                } else if order.is_some() {
                    gape = if top > 3.2 { 0.45 } else { 0.18 + 0.12 * (time * 2.3).sin().max(0.0) };
                } else if climbing {
                    gape = 0.35 + 0.15 * (time * 2.9).sin();
                    if self.grip.done(self.pos, goal, walls) {
                        self.spring(player, walls, out);
                    }
                } else if self.wait && dist < reach + 0.6 && level {
                    // non è il suo momento: gli resta davanti a fauci aperte
                    pace *= 0.12;
                    gape = 0.6 + 0.25 * (time * 7.0).sin();
                } else if dist < reach && level && self.cool <= 0.0 {
                    let one = blades[0] > 0.0 && blades[1] > 0.0 && rng.f() < 0.55;
                    let s = match (blades[0] > 0.0, blades[1] > 0.0) {
                        (true, true) if one => rng.s().signum(),
                        (true, false) => -1.0,
                        (false, true) => 1.0,
                        _ => 0.0,
                    };
                    self.set(Act::Raise(s));
                    if self.unseen {
                        out.ev.push(Ev::Sound(Snd::Roar, self.center(), 0.8));
                    }
                } else if (3.2..5.6).contains(&dist)
                    && rise < HIGH
                    && (rung.is_none() || rise < 1.5)
                    && !self.queue
                    && !self.wait
                    && legs > 0.8
                    && self.cool <= 0.0
                    && fwd.dot(to / dist) > 0.92
                    && rng.f() < 1.6 * dt
                {
                    self.set(Act::Coil);
                    out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.6));
                }
            }
            Act::Coil => {
                pace *= 0.06;
                gape = 0.15 + 0.6 * (self.t / COIL);
                if self.t > COIL {
                    self.set(Act::Leap { hit: false });
                    // chi sta più in alto lo si raggiunge con un balzo più lungo
                    self.y_v = if rise > 0.8 { (26.0 * (rise + 0.3)).sqrt() } else { 4.4 };
                    let air = if rise > 0.8 { self.y_v / 13.0 + 0.15 } else { 0.62 };
                    // punta dove la preda sta andando, chi più chi meno: con una corazza pesante si schiva camminando di lato
                    // solo se il salto non indovina sempre
                    let to = to + self.prey.clamp_length_max(3.6) * 0.62 * (0.50 + 0.45 * (self.seed * 5.1).sin());
                    self.vel = (to / air).clamp_length_max(8.0);
                    if self.grip.on {
                        self.let_go(walls);
                    }
                    out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.6));
                }
            }
            Act::Spit(gone) => {
                // non si ferma: rallenta, si pianta sulle zampe e guarda chi gioca
                pace *= 0.22;
                let salvo = self.kind.gun.map_or(1, |g| g.fire.salvo());
                if gone < salvo && self.t > WIND + SNAP + BEAT * gone as f32 {
                    self.act = Act::Spit(gone + 1);
                    if let Some(g) = self.kind.gun.filter(|_| self.bits[1].is_some()) {
                        let root = Pose::from_parts(self.center(), self.spin());
                        self.shot = Some((root.transform_point(g.tip()), g, gone));
                        // il contraccolpo
                        match g.way {
                            Shoot::Gullet => self.tilt_v.y += 3.0 / (salvo as f32).sqrt(),
                            Shoot::Mortar => self.y_kick(),
                            Shoot::Sling => self.tilt_v.y -= 4.0,
                        }
                    }
                }
                if self.t > WIND + 0.55 + BEAT * (salvo - 1) as f32 {
                    self.reload = 2.4 + 1.8 * rng.f();
                    self.set(Act::Run);
                }
            }
            Act::Alarm => {
                pace = 0.0;
                gape = 0.95 + 0.12 * (time * 38.0).sin();
                if self.t > 0.95 {
                    self.set(Act::Run);
                }
            }
            Act::Raise(b) => {
                // continua a venire avanti anche mentre carica il colpo
                // e se la preda arretra le resta sotto; per scappare bisogna correre, scattare o girargli attorno
                let flee = self.prey.dot(to / dist.max(0.01)).clamp(0.0, 3.0);
                pace = pace * 0.35 + flee * 0.85 * legs;
                gape = 0.85;
                self.tilt_v.y += 9.0 * dt;
                let long = if b == 0.0 { RAISE.0 } else { RAISE.1 };
                if self.t > long * if self.unseen { BEHIND } else { 1.0 } {
                    self.set(Act::Stab { blade: b, hit: false });
                    out.ev.push(Ev::Sound(Snd::Whoosh, self.center(), 0.7));
                }
            }
            Act::Stab { blade, hit } => {
                pace *= if self.t < BITE + 0.04 { 1.2 } else { 0.15 };
                turn *= 0.4;
                gape = if self.t < 0.10 { 0.9 } else { 0.05 };
                if !hit && self.t > BITE {
                    self.act = Act::Stab { blade, hit: true };
                    self.tilt_v.y -= 3.5;
                    let at = self.center() + fwd * 1.2 * SIZE;
                    out.ev.push(Ev::Thud(vec3(at.x, 0.0, at.z), 2.5));
                    if dist < reach + 0.25 && fwd.dot(to / dist.max(0.01)) > 0.4 && player.y - self.pos.y < 1.2 {
                        let k = blades[0].max(blades[1]);
                        let both = if blade == 0.0 && blades[0] > 0.0 && blades[1] > 0.0 { 1.4 } else { 1.0 };
                        out.hurt.push((fwd * 3.0 + Vec3::Y * 1.5, (5.0 + 8.0 * k) * both));
                        out.ev.push(Ev::Sound(Snd::Flesh, player + Vec3::Y, 1.0));
                    }
                }
                if self.t > WRENCH {
                    self.cool = 0.35 + 0.5 * rng.f();
                    self.mind.blows += 1;
                    self.set(Act::Run);
                }
            }
            Act::Leap { hit } => {
                gape = 0.9;
                turn = 0.5;
                grip = 0.0;
                if let Some(at) = self.butt.filter(|_| self.y_v < 1.5) {
                    self.butt = None;
                    out.smash.push((at, Vec3::Y, 5.0));
                    out.ev.push(Ev::Sound(Snd::Crack, at, 0.8));
                }
                // la distanza vera: `dist` tiene lontano chi deve ancora salire, e in volo non colpirebbe mai
                if !hit && self.t > 0.25 && flat(player - self.pos).length() < 1.15 && (player.y - self.pos.y - self.y).abs() < 1.6 {
                    self.act = Act::Leap { hit: true };
                    out.hurt.push((flat(self.vel).normalize_or(fwd) * 5.0 + Vec3::Y * 2.0, 14.0));
                    self.vel *= 0.3;
                }
            }
            Act::Fall(d) => {
                // scivola per inerzia raspando con ciò che gli resta
                pace *= 0.12;
                grip = 2.6;
                turn = 0.6;
                gape = 0.7;
                if self.t > d {
                    self.set(Act::Rise);
                }
            }
            Act::Rise => {
                pace *= 0.45;
                if self.t > 0.28 {
                    self.set(if self.mode == Mode::Fight { Act::Run } else { Act::Idle });
                }
            }
            Act::Toss(spin) => {
                grip = 0.0;
                turn = 0.0;
                gape = 0.8;
                self.roll += spin * dt;
            }
            Act::Flipped => {
                pace = 0.0;
                grip = 3.0;
                turn = 0.0;
                gape = 0.4 + 0.4 * (time * 14.0).sin();
                self.roll += (wrap(PI - self.roll) + 0.25 * (time * 11.0).sin()) * damp(9.0, dt);
                if self.t > 0.95 {
                    // colpo di reni
                    self.y_v = 3.2;
                    self.set(Act::Rise);
                }
            }
        }
        if self.mode == Mode::Dummy {
            pace = 0.0;
        }
        self.reload -= dt;
        if let Some(g) = self.kind.gun {
            gape = self.charge(g.way);
            // finché può sparare viene avanti più piano degli altri; da vicino attacca come loro
            if self.armed() && self.legs() > 0.85 && self.act == Act::Run && (5.5..19.0).contains(&dist) {
                pace *= 0.6;
            }
        }

        pace *= (1.0 - self.numb) * (1.0 + super::nest::FED.0 * self.fed);
        if climbing {
            pace *= UPHILL;
        }

        // verso la preda, ognuno da un lato un po' diverso; chi trova un ostacolo lo costeggia
        let mut dir = to.normalize_or(fwd);
        if dist > 2.5 && !climbing && order.is_none_or(|o| o.pace > 3.2) {
            let a = ((self.seed * 7.3).sin() * 0.5 + (time * 0.9).sin() * 0.25) * (dist / 9.0).min(1.0);
            dir = Quat::from_rotation_y(a) * dir;
        }
        if self.detour.1 > 0.0 {
            dir = Quat::from_rotation_y(self.detour.0 * 1.25) * dir;
        }
        let mut lean = 0.0;
        if self.mode == Mode::Fight {
            // senza zampe da un lato, le altre lo fanno girare
            let (l, r) = [0, 1].map(|s| self.mean(|k| k % 2 == s)).into();
            if legs > 0.0 && !self.airborne() {
                lean = (r - l) * (time * 5.0).sin().max(0.0) * 2.2;
            }
            let face = order.map_or(dir, |o| flat(o.look - self.pos).normalize_or(fwd));
            let err = wrap((-face.x).atan2(-face.z) - self.yaw);
            self.yaw = wrap(self.yaw + (err.clamp(-1.0, 1.0) * turn + lean) * dt);
        }
        let fwd = self.forward();
        // spinta a scatti: un colpo per ogni appoggio
        let beat = if legs > 0.0 { 0.70 + 0.60 * (self.phase * TAU * 2.0).sin().abs() } else { crawl(time) };
        // sull'appoggio che duole si trattiene, su quello buono recupera: è lo zoppicare
        let limp: f32 = (0..6).filter(|k| !self.feet[*k].up).map(|k| self.ache.limb[k]).sum();
        let mean: f32 = self.ache.limb.iter().sum::<f32>() * 0.5;
        let beat = beat * (1.0 + 0.55 * (mean - limp)).clamp(0.35, 1.35) * (1.0 - 0.22 * self.weak());
        let straight = fwd.dot(dir).clamp(0.25, 1.0);
        let near = if dist < 0.25 + 0.75 * SIZE { 0.0 } else { 1.0 };
        let want = match order {
            // di fianco e all'indietro va, ma più piano
            Some(_) if !self.airborne() => dir * pace * beat * (0.72 + 0.28 * fwd.dot(dir)) * (dist / 0.5).min(1.0),
            _ => fwd * pace * beat * straight * near,
        };
        self.vel += (want - self.vel) * damp(grip, dt);
        self.kb *= 1.0 - damp(6.0, dt);
        if self.grip.on {
            self.crawl(dt, walls);
        } else {
            self.pos += (self.vel + self.kb) * dt;
        }

        // muri: ci scivola lungo; se è fermo contro, gira al largo
        self.stuck = (self.stuck - 0.5 * dt).max(0.0);
        let foot = self.pos + Vec3::Y * if self.airborne() { (self.y - self.kind.tall).max(0.0) } else { 0.0 };
        let hit = if self.grip.on { None } else { walls.probe(foot, 0.55 * SIZE, 0.12, 1.1 * SIZE) };
        if let Some((push, solid)) = hit
            && !self.climbs(goal, foot, dir, flat(push), solid, walls)
        {
            self.pos += push;
            self.stuck = (self.stuck + 1.5 * dt).min(3.0);
            let n = flat(push).normalize_or_zero();
            // scaraventato contro qualcosa: la botta la paga lui
            let slam = -self.kb.dot(n);
            if slam > 0.0 && solid > 0 {
                self.kb += n * slam;
                if slam > 3.0 {
                    let at = self.center() - n * 0.5 * SIZE;
                    self.pool -= 0.03 * slam;
                    self.sway.vel -= n * slam * 0.5;
                    out.ev.push(Ev::Sound(Snd::Thud, at, 0.9));
                    out.ev.push(Ev::Thud(at, slam * 0.6));
                    self.shed(n, 1.0, Way::Pierce, rng, out);
                    if !self.alive {
                        return;
                    }
                }
            }
            let into = -self.vel.dot(n);
            if into > 0.0 {
                if self.airborne() && into > 3.0 {
                    out.ev.push(Ev::Sound(Snd::Thud, self.pos, 0.8));
                }
                self.vel += n * into;
                // un pendio lo fa solo scivolare: ci si struscia senza cambiare strada
                if self.detour.1 <= 0.0 && into > 0.5 && solid > 0 {
                    // dal lato verso cui già tendeva
                    let s = (Quat::from_rotation_y(PI * 0.5) * n).dot(dir);
                    self.detour = (if s > 0.0 { -1.0 } else { 1.0 }, 0.7 + 0.5 * rng.f());
                    if n.cross(dir).y.abs() < 0.2 {
                        self.detour.0 = (self.seed * 3.1).sin().signum();
                    }
                }
            }
        }

        if !self.grip.on {
            self.perch(walls);
            let soil = walls.ground(self.pos);
            super::follow(&mut self.pos.y, &mut self.y, soil, dt);
        }
        let whole: [f32; 6] = std::array::from_fn(|k| if self.has(k) { self.leg(k) } else { 1.0 });
        self.ache.heal(|k| whole[k], dt);
        self.settle(dt, rng, out);
        self.walk(dt, walls, out);
        // mandibola a molla: sobbalza coi passi e coi colpi
        self.gape_v += ((gape - self.gape) * 160.0 - self.gape_v * 11.0) * dt;
        self.gape = (self.gape + self.gape_v * dt).clamp(-0.05, 1.1);
        self.place();
    }

    /// Quanto è aperto, strizzato o frustato in avanti l'organo.
    fn charge(&self, way: Shoot) -> f32 {
        let breath = 0.05 + 0.05 * (self.t * 2.1 + self.seed).sin();
        let Act::Spit(_) = self.act else { return breath };
        let k = self.t / WIND;
        match way {
            _ if (1.0..1.0 + (0.28 + BEAT * (self.kind.gun.map_or(1, |g| g.fire.salvo()) - 1) as f32) / WIND).contains(&k) => 1.05,
            _ if k > 1.0 => breath,
            Shoot::Gullet => 0.18 + 0.16 * (self.t * 17.0).sin(),
            Shoot::Mortar => 0.55 * k * (self.t * 13.0).sin().abs(),
            Shoot::Sling => -0.05,
        }
    }
    fn y_kick(&mut self) {
        self.sway.vel.y -= 2.2;
    }

    /// Un passo aggrappato alla superficie.
    fn crawl(&mut self, dt: f32, walls: &dyn WallProbe) {
        let step = (self.grip.lay * self.vel + self.kb) * dt;
        match self.grip.crawl(&mut self.pos, step, 0.62 * SIZE, dt, walls) {
            Hold::Kept => {}
            Hold::Ground => {
                self.vel = flat(self.grip.lay * self.vel);
                self.grip.free(&mut self.yaw);
            }
            Hold::Lost => {
                self.let_go(walls);
                self.set(Act::Leap { hit: true });
            }
        }
    }
    /// Lascia la superficie: da qui in poi decide la gravità.
    fn let_go(&mut self, walls: &dyn WallProbe) {
        if !self.grip.on {
            return;
        }
        let high = self.y.min(self.kind.tall);
        let foot = self.pos + self.grip.n * (self.y - high);
        if !self.airborne() {
            self.vel = flat(self.grip.lay * self.vel);
            self.y_v = self.y_v.min(0.0);
        }
        self.grip.free(&mut self.yaw);
        self.pos = foot.with_y(walls.ground(foot));
        self.y = foot.y - self.pos.y + high;
    }
    /// Sepolto nella carne: molla la presa e riemerge verso `to`, un tratto per passo.
    pub(super) fn surface(&mut self, to: Vec3) {
        if self.grip.on {
            self.grip.free(&mut self.yaw);
        }
        self.pos = self.pos.move_towards(to, 18.0 * super::DT);
        (self.vel, self.y_v) = (Vec3::ZERO, 0.0);
    }
    /// Contro una parete: ci pianta gli spuntoni, se è da quella parte che deve andare.
    fn climbs(&mut self, goal: Vec3, foot: Vec3, dir: Vec3, push: Vec3, solid: usize, walls: &dyn WallProbe) -> bool {
        let into = -push.normalize_or_zero();
        let fly = matches!(self.act, Act::Leap { .. }) && self.y_v < 2.0;
        if !(fly || self.act == Act::Run) || self.legs() < CLIMB || dir.dot(into) < 0.25 || !self.mind.aware() {
            return false;
        }
        let rise = goal.y - foot.y;
        let want = solid == 0 || rise > 1.2 || !fly && self.stuck > 1.1 && climb::worth(foot, into, rise, walls);
        if !want {
            return false;
        }
        if fly {
            // al volo: si pianta dove ha sbattuto
            if !self.grip.grab(foot + Vec3::Y * 0.5 * SIZE, 0.62 * SIZE, &mut self.yaw, walls) {
                return false;
            }
            (self.pos, self.y, self.y_v, self.vel) = (foot + Vec3::Y * 0.5 * SIZE, self.kind.tall * 0.8, 0.0, Vec3::ZERO);
            self.set(Act::Run);
        } else if solid == 0 {
            self.grip.start();
        } else {
            self.grip.lean(into);
        }
        (self.stuck, self.detour.1) = (0.0, 0.0);
        true
    }
    /// Cadendo trova sotto qualcosa che non è il terreno: ci atterra.
    fn perch(&mut self, walls: &dyn WallProbe) {
        if !self.airborne() || self.y_v >= 0.0 || self.y < 1.2 * self.kind.tall {
            return;
        }
        let foot = self.pos + Vec3::Y * (self.y - 0.8 * self.kind.tall);
        if walls.what(foot) == 0 {
            return;
        }
        if let Some(p) = (0..10).map(|k| foot + Vec3::Y * 0.08 * k as f32).find(|p| walls.what(*p) == 0) {
            self.y -= p.y - self.pos.y;
            self.pos = p;
            self.grip.start();
        }
    }
    /// Da qui non si sale più: se sopra c'è aria ci salta, se c'è un soffitto lo apre a colpi di lama.
    fn force(&mut self, player: Vec3, walls: &dyn WallProbe, out: &mut Out) {
        let n = self.grip.n;
        let d = player - self.pos;
        let high = d.y.min(3.6) + 0.4;
        let from = self.pos + n * 0.4;
        // dal colmo del salto deve anche poterlo raggiungere: sotto una falda il vuoto sopra la testa non basta
        let peak = from + Vec3::Y * (high - 0.3);
        let clear = || (0..8).all(|k| walls.what(peak.lerp(player + Vec3::Y * 0.6, k as f32 / 8.0)) == 0);
        if n.y > 0.3 && climb::sky(from, high, walls) > high - 0.3 && clear() {
            self.let_go(walls);
            self.y_v = (26.0 * high).sqrt();
            self.vel = flat(d) / (self.y_v / 13.0 + 0.15);
            self.set(Act::Leap { hit: false });
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.5));
            return;
        }
        let dir = if n.y < -0.4 { -n } else { Vec3::Y };
        let up = climb::sky(from, 4.0, walls);
        if n.y > 0.3 && up > 2.0 {
            // il soffitto è alto: ci salta contro, e lo sfonda quando ci arriva
            self.let_go(walls);
            self.y_v = (26.0 * (up - 1.0)).sqrt();
            self.vel = Vec3::ZERO;
            self.butt = Some(from + Vec3::Y * (up + 0.3));
            self.set(Act::Leap { hit: true });
            out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.6));
            return;
        }
        out.smash.push((from + dir * (up + 0.3), dir, 5.0));
        out.ev.push(Ev::Sound(Snd::Crack, self.pos, 0.8));
        self.sway.vel += self.grip.lay.inverse() * dir * 3.0;
        self.grip.retry(if self.grip.wall() { 1.5 } else { 0.5 });
    }
    /// Chi cerca è proprio lì sotto: si lascia cadere dall'orlo, o se non ce n'è uno apre il tetto a colpi di lama.
    fn drop_on(&mut self, player: Vec3, walls: &dyn WallProbe, out: &mut Out) {
        if self.grip.n.y < -0.4 {
            // appeso a testa in giù: basta lasciare la presa
            return self.spring(player, walls, out);
        }
        if let Some(d) = self.grip.brink(self.pos, player, walls) {
            self.let_go(walls);
            self.vel = d * 2.6;
            self.yaw = (-d.x).atan2(-d.z);
            self.set(Act::Leap { hit: false });
            self.y_v = 2.0;
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.5));
            return;
        }
        out.smash.push((self.pos - self.grip.n * 0.3, -Vec3::Y, 5.0));
        out.ev.push(Ev::Sound(Snd::Crack, self.pos, 0.8));
        self.sway.vel -= self.grip.lay.inverse() * Vec3::Y * 3.0;
        self.grip.retry(0.4);
    }
    /// Si stacca dalla parete e si butta su chi sta sotto.
    fn spring(&mut self, player: Vec3, walls: &dyn WallProbe, out: &mut Out) {
        let d = flat(player - self.pos);
        let away = flat(self.grip.n).normalize_or(Vec3::X);
        self.let_go(walls);
        let fall = (2.0 * self.y.max(0.3) / 13.0).sqrt() + 0.25;
        self.vel = (d / fall).clamp_length_max(6.5) + away * 1.2;
        self.yaw = (-d.x).atan2(-d.z);
        self.set(Act::Leap { hit: false });
        self.y_v = 2.4;
        out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.5));
    }

    /// Quanto è allo stremo: 0 fino a poco più di metà riserva, 1 quando sta per cedere.
    fn weak(&self) -> f32 {
        ((0.6 - self.pool) / 0.6).clamp(0.0, 1.0)
    }

    /// Altezza e inclinazione: le decide l'osso che resta sotto ogni angolo.
    fn settle(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) {
        let [l, r] = self.sides();
        let (front, back) = (self.mean(is_blade), self.mean(|k| !is_blade(k)));
        // chi ha il corpo più spesso si appoggia più in alto
        let thick = self.kind.low_at / 0.30;
        let mut tilt = vec2((r - l) * 0.55, (front - back) * 0.38);
        let mean = (l + r) * 0.5;
        let mut high = self.kind.low_at + (self.kind.tall - self.kind.low_at) * mean.powf(1.3);
        let speed = flat(self.vel).length();
        let step = self.phase * TAU;
        tilt += vec2(step.sin() * 0.06, (step * 2.0).sin() * 0.045) * (speed / 3.0).min(1.3);
        high += (step * 2.0).cos().abs() * 0.05 * SIZE * (speed / 3.0).min(1.0);
        // il corpo scarica le zampe che fanno male mentre toccano terra, e si piega via dalla ferita
        for (k, _) in self.feet.iter().enumerate().filter(|(_, f)| !f.up) {
            let pain = self.ache.limb[k];
            tilt += vec2(side(k) * 0.17, if k < 2 { 0.12 } else { -0.08 }) * pain;
            high -= 0.060 * SIZE * pain;
        }
        tilt += self.ache.side * vec2(0.12, 0.08);
        high *= 1.0 + 0.05 * self.trait_of(1);
        // quasi finito, trema
        let weak = self.weak();
        let time = self.t + self.seed;
        tilt += vec2(drift(time * 31.0, 1.0), drift(time * 27.0, 5.0)) * 0.05 * weak;
        // e barcolla: il corpo pende, si affloscia e si riprende, mai a tempo coi passi
        tilt += vec2(drift(time * 2.3, 11.0) * 0.30, drift(time * 1.7, 12.0) * 0.12 - 0.10) * weak;
        high -= (0.13 + 0.10 * drift(time * 1.9, 13.0).max(0.0)) * SIZE * weak;
        if self.calm() {
            // sposta il peso, annusa: il muso scende e gira piano
            let nose = drift(time * 0.9, 7.0).max(0.0);
            tilt += vec2(drift(time * 0.7, 2.0) * 0.06, drift(time * 0.55, 3.0) * 0.04 - 0.16 * nose * nose);
            tilt.y += 0.16 * self.whet();
        }
        let mut k = 130.0;
        match self.act {
            Act::Coil => {
                // si raccoglie dietro, il davanti basso, e vibra
                let u = (self.t / COIL).min(1.0);
                high -= 0.20 * SIZE * u;
                tilt += vec2(0.05 * self.die_of(0, 0) + 0.02 * (self.t * 60.0).sin(), -0.20 * u);
                k = 170.0;
            }
            Act::Stab { .. } if (0.24..WRENCH).contains(&self.t) => {
                // la lama è piantata: strattona all'indietro finché non esce
                let u = (self.t - 0.24) / (WRENCH - 0.24);
                tilt.y += 0.20 * u + 0.10 * (u * PI * 4.0).sin();
                tilt.x += 0.10 * (u * PI * 3.0).sin() * self.die_of(0, 1).signum();
                high -= 0.05 * SIZE;
            }
            Act::Fall(_) => {
                high = 0.87 * self.kind.low_at;
                tilt = vec2(tilt.x * 1.2, -0.10);
                k = 70.0;
            }
            Act::Rise => k = 90.0,
            Act::Alarm => {
                tilt += vec2(0.05 * (self.t * 30.0).sin(), if back > 0.4 { 0.50 } else { 0.2 });
                high += 0.10 * SIZE;
            }
            Act::Raise(b) => {
                tilt += vec2(-b * 0.12 + 0.07 * self.die_of(0, 2), if front > 0.0 { 0.42 } else { 0.25 });
                high += 0.08 * SIZE;
            }
            Act::Stab { .. } if self.t < 0.2 => {
                tilt.y -= 0.24;
                high -= 0.10 * SIZE;
            }
            Act::Leap { .. } => tilt = vec2(0.0, (self.y_v * 0.09).clamp(-0.3, 0.35)),
            Act::Idle => high += 0.012 * SIZE * ((self.t + self.seed) * 2.1).sin(),
            _ => {}
        }
        self.tilt_v += ((tilt - self.tilt) * k - self.tilt_v * 13.0) * dt;
        self.tilt += self.tilt_v * dt;
        self.tilt = self.tilt.clamp(Vec2::splat(-0.75), Vec2::splat(0.75));
        // la pancia non entra nel terreno
        high = high.max((0.24 + self.tilt.x.abs() * 0.22 + self.tilt.y.abs() * 0.28) * thick) + self.over;

        if self.airborne() || self.y_v > 0.0 {
            self.y_v -= 13.0 * dt;
            self.y += self.y_v * dt;
            let floor = if matches!(self.act, Act::Toss(_)) { 1.13 * self.kind.low_at } else { high * 0.8 };
            if self.y <= floor && self.y_v < 0.0 {
                let hard = -self.y_v;
                self.y = floor;
                self.y_v = 0.0;
                out.ev.push(Ev::Thud(self.pos, hard));
                if hard > FALL {
                    // da una parete alta la caduta la paga
                    self.pool -= 0.055 * (hard - FALL);
                    self.sway.vel.y -= hard * 0.2;
                    self.shed(Vec3::Y, 1.0, Way::Pierce, rng, out);
                    if !self.alive {
                        return;
                    }
                }
                out.ev.push(Ev::Sound(Snd::Thud, self.pos, (hard / 6.0).min(1.0)));
                match self.act {
                    Act::Toss(_) if wrap(self.roll).abs() > 1.4 => {
                        self.say(out, "It lands on its back, flails and rolls over");
                        self.set(Act::Flipped);
                    }
                    Act::Toss(_) => self.set(Act::Fall(0.35 + 0.2 * rng.f())),
                    Act::Leap { .. } => {
                        self.cool = 0.8 + rng.f();
                        self.mind.blows += 1;
                        self.set(Act::Run);
                    }
                    _ => {}
                }
            }
        } else if self.act == Act::Flipped {
            self.y += (self.kind.low_at - self.y) * damp(14.0, dt);
        } else {
            let k = if high < self.y { 15.0 } else { 11.0 };
            self.y += (high - self.y) * damp(k, dt);
        }
        if !matches!(self.act, Act::Toss(_) | Act::Flipped) {
            self.roll = wrap(self.roll) * (1.0 - damp(11.0, dt));
        }
    }

    /// Le zampe: ognuna sta piantata mentre il corpo ci passa sopra, poi scatta avanti.
    fn walk(&mut self, dt: f32, walls: &dyn WallProbe, out: &mut Out) {
        let speed = flat(self.vel).length();
        let off = (0..6).any(|k| self.leg(k) > 0.0 && self.feet[k].at.distance(self.rest(k)) > 0.20 * SIZE);
        let rate = if speed > 0.4 { (speed / STRIDE).max(1.3) } else { 2.2 * off as i32 as f32 };
        self.phase = (self.phase + rate * dt).fract();
        let rate = if speed > 0.4 { rate } else { 0.0 };
        let time = self.t + self.seed * 3.0;
        let climbing = self.grip.wall();
        let root = Pose::from_parts(self.center(), self.spin());
        let (id, nth, whet) = (self.id, self.nth, self.whet());
        let lifted = (0..6).filter(|k| self.has(*k) && self.feet[*k].up).count();
        let most = (0..6).filter(|k| self.has(*k)).count() * 2 / 3;
        let lead = self.grip.lay * self.vel * (0.25 / rate.max(1.3));
        for k in (0..6).filter(|k| self.kind.limbs[*k].on).collect::<Vec<_>>() {
            let l = self.kind.limbs[k];
            let rest = self.rest(k);
            let s = side(k);
            let f = k as f32;
            // i dadi di questo gesto per questa zampa, e quanto le fa male
            let d = |what: u32| dice(id, k, nth, 10 + what);
            let pain = self.ache.limb[k];
            let loose = vec3(d(0) * 0.14, d(1) * 0.11, d(2) * 0.14) * SIZE;
            // zampe che non camminano: colpo, volo, sulla schiena
            let free = match self.act {
                Act::Alarm if is_blade(k) => {
                    let w = (self.t * (21.0 + 4.0 * d(3)) + f * 1.7).sin();
                    Some((root.transform_point(vec3(s * 0.78, 0.40 + 0.10 * w, -0.70) * SIZE + loose), 14.0))
                }
                Act::Raise(b) if is_blade(k) && (b == 0.0 || b == s) => {
                    // una lama arriva in alto prima dell'altra
                    Some((root.transform_point(vec3(s * 0.50, 0.66, -0.88) * SIZE + loose), 13.0 + 4.0 * d(3)))
                }
                Act::Stab { blade: b, .. } if is_blade(k) && (b == 0.0 || b == s) && self.t < BITE + 0.06 => {
                    let far = self.pos
                        + (self.forward() * (1.62 + 0.08 * d(0)) + Quat::from_rotation_y(self.yaw) * Vec3::X * (s * 0.16 + 0.10 * d(1)))
                            * SIZE;
                    let at = if self.grip.on { self.grip.land(far, 0.8 * SIZE, walls) } else { far.with_y(walls.ground(far)) };
                    Some((at + Vec3::Y * 0.02, 42.0))
                }
                // resta piantata dov'è entrata, finché non la strappa
                Act::Stab { blade: b, .. } if is_blade(k) && (b == 0.0 || b == s) && self.t < WRENCH - 0.08 => {
                    let at = self.feet[k].at;
                    let at = if self.grip.on { self.grip.land(at, 0.8 * SIZE, walls) } else { at.with_y(walls.ground(at)) };
                    Some((at - Vec3::Y * 0.10 * SIZE, 20.0))
                }
                // a ogni salto le zampe si raccolgono in un altro modo
                Act::Leap { .. } => {
                    let p =
                        loose + if is_blade(k) { vec3(s * 0.42, 0.18, -1.45) * SIZE } else { l.rest + vec3(-s * 0.25, -0.38, 0.45) * SIZE };
                    Some((root.transform_point(p), 14.0))
                }
                Act::Toss(_) | Act::Flipped => {
                    // ognuna annaspa col suo ritmo; quella ferita si muove poco
                    let w = time * (16.0 + 5.0 * d(3)) + f * 1.9;
                    let p = l.rest
                        + (1.0 - 0.6 * pain) * vec3(w.sin() * 0.16, (w * (1.3 + 0.3 * d(1))).cos() * 0.22 - 0.55, w.cos() * 0.22) * SIZE;
                    Some((root.transform_point(p), 18.0))
                }
                Act::Fall(_) => {
                    // raspa il terreno per rimettersi su
                    let w = time * (12.0 + 4.0 * d(3)) * (1.0 - 0.4 * pain) + f * 2.1;
                    let p = rest + Quat::from_rotation_y(self.yaw) * vec3(s * 0.12, 0.0, w.sin() * 0.22) * SIZE;
                    Some((p + Vec3::Y * w.cos().max(0.0) * 0.22 * SIZE, 14.0))
                }
                _ if whet > 0.0 && is_blade(k) => {
                    // le lame si incrociano davanti e si affilano, avanti e indietro
                    let rub = (time * 9.0).sin() * s;
                    let p = vec3(s * -0.10, 0.10 + 0.05 * rub, -1.08 + 0.14 * rub) * SIZE;
                    Some((self.feet[k].at.lerp(root.transform_point(p), whet), 14.0))
                }
                _ => None,
            };
            let free = self.tugs[k].take().map(|p| (p, 60.0)).or(free);
            let turn = (self.phase - l.beat).rem_euclid(1.0) < 0.5;
            let gap = self.grip.lay.inverse() * (self.feet[k].at - rest);
            let away = flat(gap).length() / (0.62 * SIZE);
            let foot = &mut self.feet[k];
            if let Some((p, pull)) = free {
                foot.at += (p - foot.at) * damp(pull, dt);
                foot.up = true;
                foot.from = foot.at;
                foot.step.busy();
                continue;
            }
            // fuori turno si alza solo se ne restano abbastanza a terra
            let off = if lifted < most { away } else { away.min(0.9) };
            let air = foot.step.run(&gait::Cue { id, limb: k, turn, rate, off, pain }, dt);
            let stray = self.grip.lay
                * Quat::from_rotation_y(self.yaw)
                * vec3(foot.step.stray.x, 0.0, foot.step.stray.y) * 0.085 * SIZE;
            if let Some(u) = air {
                if !foot.up {
                    foot.up = true;
                    foot.from = foot.at;
                }
                // scatto: quasi tutto il movimento nella prima metà
                let e = 1.0 - (1.0 - u).powi(3);
                let lift = if is_blade(k) { 0.34 } else { 0.24 } * SIZE * foot.step.lift;
                let up = (u * PI).sin() * lift;
                if self.grip.on {
                    // la zampa cerca la parete dove si poserà, e ci arriva dall'alto
                    let to = self.grip.land(rest + lead + stray, 0.8 * SIZE, walls);
                    foot.at = foot.from.lerp(to, e) + self.grip.n * up;
                } else {
                    foot.at = foot.from.lerp(rest + lead + stray, e);
                    foot.at.y = foot.from.y + (walls.ground(foot.at) - foot.from.y) * e + up;
                }
            } else {
                if foot.up {
                    foot.up = false;
                    if speed > 1.0 && is_blade(k) && foot.left > 0.3 * SIZE {
                        out.ev.push(Ev::Step(foot.at, 0.35));
                    }
                    if climbing && foot.left > 0.3 * SIZE {
                        // lo spuntone entra: saltano schegge di ciò che scala
                        let m = walls.what(foot.at - self.grip.n * 0.12);
                        if m != 0 {
                            let chip = |j: u32| foot.at + self.grip.lay * vec3(dice(id, k, nth, 40 + j), 0.6, dice(id, k, nth, 50 + j)) * 0.09;
                            let cells = (0..3).map(|j| (chip(j), m)).collect();
                            out.ev.push(Ev::Voxels { cells, size: VOX, dir: self.grip.n, force: 1.4 });
                        }
                    }
                }
                // una zampa che fa male, da fermo, sta appena sollevata
                let tuck = if speed < 0.4 { (pain - 0.35).max(0.0) * 0.30 * SIZE } else { 0.0 };
                if self.grip.on {
                    let to = self.grip.land(foot.at, 0.8 * SIZE, walls) + self.grip.n * (tuck - SINK * 1.6);
                    foot.at += (to - foot.at) * damp(30.0, dt);
                } else {
                    foot.at.y += (walls.ground(foot.at) - SINK + tuck - foot.at.y) * damp(30.0, dt);
                }
            }
        }
    }

    fn spin(&self) -> Quat {
        // tranquillo gira il muso di qua e di là; ferito si torce via dal colpo
        let look = if self.calm() { 0.22 * drift((self.t + self.seed) * 0.8, 11.0) } else { 0.0 };
        self.grip.show
            * Quat::from_rotation_y(self.yaw + self.twist.x + look + 0.16 * self.ache.side.x)
            * Quat::from_rotation_z(self.tilt.x + self.roll)
            * Quat::from_rotation_x(self.tilt.y)
    }

    /// Mette ogni pezzo al suo posto.
    fn place(&mut self) {
        let sway = self.sway.at.with_y(self.sway.at.y.max(-0.10));
        let root = Pose::from_parts(self.center() + sway, self.spin());
        let mut set = |b: Bit, p: Pose| {
            if let Some(q) = &mut self.bits[b.id()] {
                q.body.pose = p;
            }
        };
        set(Bit::Body, root);
        match self.kind.gun {
            Some(g) => {
                let (at, turn) = g.pose(self.gape);
                set(Bit::Jaw, Pose::from_parts(root.transform_point(at), root.rotation * turn));
            }
            None => set(Bit::Jaw, Pose::from_parts(root.transform_point(JAW), root.rotation * Quat::from_rotation_x(-self.gape))),
        }
        for k in 0..6 {
            let l = self.kind.limbs[k];
            let hip = root.transform_point(l.hip);
            let low = self.feet[k].left.max(0.12 * SIZE);
            let pole = root.rotation * l.pole;
            let (knee, tip) = bend(hip, self.feet[k].at, l.up, low, pole);
            let out = root.rotation * vec3(side(k), 0.6, 0.0);
            set(Bit::Up(k), Pose::from_parts(hip, along((knee - hip).normalize_or(Vec3::NEG_Y), out)));
            set(Bit::Low(k), Pose::from_parts(knee, along((tip - knee).normalize_or(Vec3::NEG_Y), out)));
        }
        // la sacca si gonfia mentre carica, e si svuota di colpo
        if let (Some(g), Some(p)) = (self.kind.gun, &mut self.bits[1]) {
            let full = if self.act == Act::Spit(0) && g.way != Shoot::Sling { (self.t / WIND).min(1.0) } else { 0.0 };
            let k = 1.0 + 0.32 * full * full;
            p.body.lens = (full > 0.0).then(|| (k, p.body.pose.translation * (1.0 - k)));
        }
    }
}

/// Strisciata di pancia: si raccoglie, poi scatta.
fn crawl(t: f32) -> f32 {
    let u = (t * 1.6).fract();
    if u < 0.55 { 0.15 } else { 2.0 * ((u - 0.55) / 0.45 * PI).sin() }
}

/// Spinta che un organo regge prima di scoppiare: una dozzina di colpi di raffica.
const TORN: f32 = 12.0;
/// Quanto carica prima di sparare, e quanto ci mette l'organo a scattare.
const WIND: f32 = 0.95;
const SNAP: f32 = 0.10;
/// Fra un colpo e l'altro della raffica.
const BEAT: f32 = 0.12;
/// Spinta sommata in poco tempo che lo piega, e ogni quanto può succedere: la Carne non si ferma.
const POISE: f32 = 8.5;
const REEL: f32 = 1.6;
/// Quanto una botta logora i nodi che reggono una corazza: una decina di colpi di raffica, due pieni.
const SHAKE: f32 = 0.14;
/// Quanta vita costa ogni cubetto perso, dal corpo e dalle zampe.
const WEAR_BODY: f32 = 0.0011;
const WEAR_LIMB: f32 = 0.0004;

/// Il disegno nuovo non tocca il gioco: ogni cubetto di prima c'è ancora, della stessa materia.
#[cfg(test)]
#[test]
fn il_disegno_nuovo_pesa_come_il_vecchio() {
    for (old, new) in molds(false).iter().zip(&molds(true)) {
        assert!((0..old.cells.len()).all(|i| old.cells[i] == 0 || old.cells[i] == new.cells[i]));
        assert!(new.count < old.count * 13 / 10, "{} contro {}", new.count, old.count);
    }
}
