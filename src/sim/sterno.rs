//! Lo sterno: una bestia bassa che cammina dietro il proprio petto. Le costole gli sono cresciute in avanti e si sono
//! saldate allo sterno in uno scudo d'osso; il bordo di sotto raschia la terra, e dietro quel bordo c'è la bocca che
//! mangia ciò che lo scudo solleva. Dietro è carne viva. Per ora è solo la forma, ferma: si vede nel campione
//! (`--prova campione --sterno`).
use super::carnal::{flesh, over};
use super::flayed::strands;
use super::model::{add, both, cap, ell, horn};
use super::skinned::{Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::sync::OnceLock;

/// Mezza larghezza dello scudo, senza le punte, e quanto è alto.
const WIDE: f32 = 1.18;
const TALL: f32 = 1.46;
/// Costole per lato. Lo scudo si rompe a placche: la chiglia in mezzo, e tre per lato, di due costole l'una.
const RIBS: usize = 6;
const PLATES: usize = 7;

// ---------------------------------------------------------------------- scudo

/// Dov'è la faccia dello scudo: pancia in avanti, i lati piegati indietro, e il bordo di sotto che sporge come una lama.
fn front(x: f32, y: f32) -> f32 {
    let u = x / WIDE;
    let lip = ((0.26 - y) / 0.26).max(0.0);
    -0.92 + 0.10 * (y - 0.35) + 0.30 * (y - 0.75).max(0.0).powi(2) + 0.40 * u * u + 0.10 * u.powi(4) - 0.13 * lip * lip
}
/// Le costole si aprono a ventaglio: più partono in alto, più salgono uscendo, poi la punta ricade.
const OPEN: f32 = 0.52;
const DROOP: f32 = 0.20;
const LOW: f32 = 0.24;
/// A quale altezza, sulla chiglia, parte la costola che passa di lì; e di quanto lì sono più larghe che alla chiglia.
fn fan(x: f32, y: f32) -> (f32, f32) {
    let u = x / WIDE;
    let k = 1.0 + OPEN * x - DROOP * u * u;
    ((y + LOW * OPEN * x) / k, k)
}
/// Quanto è lunga ogni costola, dal basso, e quanto è grossa.
const LONG: [f32; RIBS] = [0.92, 1.10, 1.22, 1.30, 1.20, 1.02];
const FAT: [f32; RIBS] = [0.085, 0.100, 0.108, 0.112, 0.104, 0.090];
/// Tutto lo scudo, a destra e a sinistra insieme. Restituisce anche a quale placca appartiene il punto.
/// Vicino alla chiglia le costole sono saldate in un pezzo solo; fuori si liberano, e fra l'una e l'altra resta carne.
fn shield(p: Vec3) -> (Shape, usize) {
    let q = vec3(p.x.abs(), p.y, p.z);
    let u = q.x / WIDE;
    let (start, wide) = fan(q.x, q.y);
    let step = (TALL - 0.12) / RIBS as f32;
    let v = (start - 0.06) / step - 0.5;
    let n = v.round().clamp(0.0, RIBS as f32 - 1.0);
    let (off, k) = ((v - n) * step * wide, n as usize);
    let side = p.x > 0.0;
    let seed = n as i32 + if side { 0 } else { 20 };
    // lo sterno: largo in alto, stretto in basso, a segmenti
    let keel = 0.105 + 0.075 * (q.y / TALL).clamp(0.0, 1.0).powi(2);
    let plate = if q.x < keel { 0 } else { 1 + (k / 2).min(2) + if side { 0 } else { 3 } };
    let lean = (0.80 * u + 0.40 * u.powi(3)) / WIDE;
    let far = (p.z - front(q.x, q.y) - 0.34 * (u - 0.75).max(0.0).powi(2)) / (1.0 + lean * lean).sqrt();
    if far.abs() > 0.45 || u > 1.45 || !(-0.2..2.1).contains(&q.y) {
        return ((mat::AIR, 0.1), plate);
    }
    // la costola: un osso piatto e largo, ricurvo, che si assottiglia fino alla punta
    let end = LONG[k] * (1.0 + 0.16 * h(seed, 95));
    let t = (q.x / end).clamp(0.0, 1.0);
    let r = FAT[k] * (1.0 - 0.10 * t) * (1.0 - 0.45 * t * t) * (1.0 - t.powi(4)).max(0.0).sqrt() * (1.0 + 0.10 * rough(vec3(q.x * 5.0, seed as f32, 0.0), 91));
    let bow = (0.035 * (q.x * 3.1 + 2.0 * h(seed, 96)).sin() + 0.10 * t * t) * t;
    let line = off - bow;
    let bone = vec2(line, far * 1.55 + 0.02).length() - r;
    let bone = both(bone, q.x - end) + worn(p);
    // graffi vecchi in diagonale, e un solco lungo il dorso
    let cut = (0.5 - (rough(vec3(p.x * 2.2 + p.y * 1.7, p.y * 11.0 - p.x * 6.0, 1.0), 93)).abs() * 9.0).max(0.0);
    let bone = bone + 0.022 * cut + 0.010 * (1.0 - (line - 0.35 * r).abs() / 0.022).max(0.0);
    let mut o = (if bone < 0.0 { mat::PLATE } else { mat::AIR }, bone);
    // il saldato: arriva più o meno a metà, coll'orlo mangiato, e una sutura a zig zag fra costola e costola
    let edge = WIDE * (0.62 + 0.13 * h(seed / 2, 97)) + 0.10 * rough(vec3(q.x, p.y * 5.0, p.x.signum()), 97);
    let edge = edge - 0.22 * (off.abs() / (step * wide * 0.5)).min(1.0).powi(2);
    let zig = off.abs() - step * wide * 0.5 + 0.012 * ((q.x * 46.0).sin() + 0.6 * (q.x * 23.0 + seed as f32).sin());
    let seam = (1.0 - zig.abs() / 0.018).max(0.0);
    let sheet = both(both(-far - 0.030 + 0.022 * seam, far - 0.050), q.x - edge);
    let sheet = both(sheet, both(start - TALL + 0.07, 0.05 + 0.03 * rough(vec3(p.x * 9.0, 0.0, 0.0), 99) - q.y));
    o = add(o, mat::PLATE, sheet + worn(p));
    // più in fuori, dietro, le tiene insieme il muscolo
    let web = both(both(-far + 0.012 + 0.006 * strands(p.x * 20.0, p.y * 6.0, 2.0), far - 0.060), q.x - end * 0.80 + 0.22 * (off.abs() / (step * wide * 0.5)).min(1.0).powi(2) * 0.6);
    let web = both(web, both(start - TALL + 0.16, 0.16 - start));
    o = add(o, mat::MUSCLE, web);
    // e davanti la cresta, un segmento sopra l'altro, ognuno con la sua punta consumata
    let part = (q.y / 0.225).fract() - 0.5;
    let knob = 0.030 * (part * std::f32::consts::PI).cos().max(0.0).sqrt();
    let jut = 0.050 + 0.055 * (1.0 - (q.y - 0.62).abs() / 0.9).max(0.0) + 0.045 * (0.5 - part);
    let crest = both(vec2(q.x / (keel + knob), (far + jut * (1.0 - q.x / keel).max(0.0)) / 0.075).length() - 1.0, -1.0) * 0.07;
    let crest = both(crest, (q.y - TALL - 0.10 + 1.6 * q.x).max(-0.01 - q.y)) + worn(p) * 1.5;
    o = add(o, mat::PLATE, crest);
    if q.y < 0.0 { ((mat::AIR, 0.05), plate) } else { (o, plate) }
}

// ---------------------------------------------------------------------- corpo

/// La carne dietro: garrese alto contro lo scudo, groppa bassa, e i muscoli che lo spingono.
fn trunk(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    const Z: Vec3 = Vec3::Z;
    let core = ell(p, vec3(0.0, 0.68, -0.10), vec3(0.32, 0.28, 0.40));
    let core = core.min(ell(p, vec3(0.0, 0.62, 0.42), vec3(0.27, 0.25, 0.46)));
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let list = [
        // dal garrese alle costole: quattro ventagli per lato, reggono e muovono lo scudo
        muscle(vec3(0.10, 0.93, 0.10), vec3(0.30, 1.14, -0.70), Y, 0.140, 1.3, 6.0),
        muscle(vec3(0.20, 0.86, 0.12), vec3(0.72, 0.98, -0.56), Y, 0.130, 1.3, 6.0),
        muscle(vec3(0.26, 0.70, 0.10), vec3(0.88, 0.70, -0.46), X, 0.125, 1.3, 6.0),
        muscle(vec3(0.22, 0.52, 0.05), vec3(0.70, 0.40, -0.62), X, 0.120, 1.3, 6.0),
        // il collo: corre dritto dalla schiena alla chiglia
        muscle(vec3(0.08, 0.62, -0.10), vec3(0.09, 0.72, -0.84), Y, 0.170, 1.1, 6.0),
        // la schiena
        muscle(vec3(0.10, 0.92, -0.20), vec3(0.09, 0.74, 0.86), Y, 0.125, 1.3, 7.0),
        muscle(vec3(0.22, 0.80, -0.05), vec3(0.18, 0.64, 0.86), X, 0.120, 1.3, 6.0),
        // il ventre
        muscle(vec3(0.12, 0.42, -0.30), vec3(0.10, 0.46, 0.72), -Y, 0.110, 1.3, 6.0),
        // spalle e cosce
        muscle(vec3(0.16, 0.86, -0.02), vec3(0.46, 0.60, -0.22), X, 0.150, 1.2, 6.0),
        muscle(vec3(0.12, 0.76, 0.40), vec3(0.42, 0.62, 0.72), X, 0.170, 1.2, 7.0),
        muscle(vec3(0.12, 0.60, 0.80), vec3(0.38, 0.56, 0.62), Z, 0.120, 1.2, 5.0),
    ];
    o = over(o, flesh(q, 1.0, &list));
    // la bocca: sotto, dietro il bordo che raschia. Una fessura larga, coi denti che pescano all'indietro
    let gum = ell(p, vec3(0.0, 0.33, -0.60), vec3(0.40, 0.13, 0.17)) - 0.012 * strands(p.x * 14.0, p.z, 1.0);
    let hole = ell(p, vec3(0.0, 0.25, -0.63), vec3(0.33, 0.10, 0.10));
    o = add(o, mat::MUSCLE, gum);
    if -hole > o.1 {
        o = (if gum < 0.0 && hole > 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole));
    }
    o = add(o, mat::MAW, ell(p, vec3(0.0, 0.33, -0.60), vec3(0.34, 0.09, 0.12)));
    for k in 0..6 {
        let x = 0.035 + 0.056 * k as f32;
        let a = vec3(x, 0.27 + 0.02 * (k as f32 / 5.0).powi(2), -0.51 - 0.012 * k as f32);
        let tip = a + vec3(0.01, -0.12 - 0.03 * h(k, 5), -0.05);
        o = add(o, mat::BONE, horn(q, a, a + vec3(0.0, -0.05, 0.02), tip, 0.022) + worn(p) * 0.5);
    }
    // le vertebre, coi processi più lunghi sul garrese: lì si attaccano i muscoli che alzano lo scudo
    for k in 0..12 {
        let t = k as f32 / 11.0;
        let c = vec3(0.012 * h(k, 3), 0.97 - 0.30 * t * t, -0.42 + 1.42 * t);
        let big = 1.0 - 0.45 * t;
        o = add(o, mat::BONE, ell(p, c, vec3(0.060, 0.050, 0.062) * big) + worn(p));
        let l = (0.30 - 0.23 * t) * (1.0 + 0.3 * h(k, 9));
        let tip = c + vec3(0.06 * h(k, 11), l, 0.55 * l);
        o = add(o, mat::BONE, horn(p, c, c.lerp(tip, 0.5) - Vec3::Z * 0.03, tip, 0.042 * big) + worn(p));
    }
    // un mozzicone di coda
    let tail = horn(p, vec3(0.0, 0.66, 0.90), vec3(0.03, 0.64, 1.12), vec3(-0.03, 0.48, 1.26), 0.085);
    o = add(o, mat::MUSCLE_Z, tail - 0.008 * strands(p.y.atan2(p.x), p.z, 4.0));
    // e i monconi veri delle costole, che escono dalla schiena e finiscono dentro lo scudo
    for (k, (y, x, end)) in [(0.98, 0.66, 1.12), (0.86, 0.90, 0.84), (0.70, 0.80, 0.52)].into_iter().enumerate() {
        let a = vec3(0.10, 0.90 - 0.10 * k as f32, -0.14 + 0.05 * k as f32);
        let to = vec3(x, end, front(x, end) + 0.03);
        o = add(o, mat::BONE, horn(q, to, vec3(x * 0.72, y + 0.12, -0.22), a, 0.048) + worn(p));
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

// ---------------------------------------------------------------------- zampe

/// Anca, ginocchio e punta: davanti corte e aperte, dietro lunghe, per spingere.
const LEGS: [[Vec3; 3]; 2] = [
    [Vec3::new(0.42, 0.62, -0.20), Vec3::new(0.74, 0.60, -0.02), Vec3::new(0.80, 0.0, -0.16)],
    [Vec3::new(0.38, 0.62, 0.68), Vec3::new(0.70, 0.66, 0.50), Vec3::new(0.66, 0.0, 0.92)],
];
fn leg(p: Vec3, back: bool) -> Shape {
    let [hip, knee, toe] = LEGS[back as usize];
    let out = (knee - hip).normalize();
    let heel = toe + vec3(0.0, 0.17, 0.0);
    let mut o = (mat::AIR, 0.1);
    o = over(o, {
        let d = cap(p, hip, knee, 0.105, 0.080);
        (if d < 0.0 { mat::FLESH } else { mat::AIR }, d)
    });
    // lo stinco è osso scoperto, coi muscoli solo in alto
    o = add(o, mat::BONE, horn(p, heel, knee.lerp(heel, 0.45) + out * 0.05, knee + Vec3::Y * 0.03, 0.062) + worn(p));
    o = add(o, mat::BONE, ell(p, knee + out * 0.03, vec3(0.092, 0.085, 0.092)) + worn(p));
    let low = knee.lerp(heel, 0.72);
    let fore = if back { Vec3::Z } else { Vec3::NEG_Z };
    let list = [
        muscle(hip - out * 0.10 + Vec3::Y * 0.05, knee + Vec3::Y * 0.02, Vec3::Y, 0.120, 1.2, 6.0),
        muscle(hip - out * 0.08 - Vec3::Y * 0.06, knee - Vec3::Y * 0.05, Vec3::NEG_Y, 0.110, 1.2, 6.0),
        muscle(knee + Vec3::Y * 0.02 - fore * 0.05, low - fore * 0.02, -fore, 0.078, 1.2, 5.0),
        muscle(knee + fore * 0.05, low + fore * 0.01, fore, 0.062, 1.2, 5.0),
    ];
    o = over(o, flesh(p, 1.0, &list));
    // tre punte che si aprono sotto il peso, e un tendine che le tiene
    for (k, (x, z)) in [(-0.13, -0.10), (0.02, -0.20), (0.15, -0.07), (0.02, 0.13)].into_iter().enumerate() {
        let to = toe + vec3(x, 0.0, z);
        o = add(o, mat::BONE, horn(p, heel, heel.lerp(to, 0.55) + Vec3::Y * 0.04, to, 0.050 - 0.004 * k as f32) + worn(p));
    }
    let tie = cap(p, heel + Vec3::Y * 0.05, heel - Vec3::Y * 0.01, 0.070, 0.066) - 0.008 * (p.y * 150.0).sin();
    o = add(o, mat::SINEW, tie);
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// Tronco, le sette placche, e le quattro zampe: davanti a destra e a sinistra, dietro a destra e a sinistra.
const PARTS: usize = 1 + PLATES + 4;
pub(super) fn shapes() -> &'static [Grid; PARTS] {
    static MODEL: OnceLock<[Grid; PARTS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        std::array::from_fn(|i| {
            let carve = |lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
                let mut g = Grid::sculpt_fine(lo, hi, 0.05, 4, f);
                g.tidy();
                g
            };
            if i == 0 {
                carve(vec3(-1.05, 0.12, -1.0), vec3(1.05, 1.45, 1.35), &trunk)
            } else if i <= PLATES {
                let mine = i - 1;
                let x = if mine == 0 { (-0.35, 0.35) } else if mine < 4 { (0.0, 1.75) } else { (-1.75, 0.0) };
                carve(vec3(x.0, -0.05, -1.30), vec3(x.1, 2.05, 0.25), &move |p| {
                    let (o, k) = shield(p);
                    if k == mine { o } else { (mat::AIR, o.1.abs().max(0.004)) }
                })
            } else {
                let k = i - 1 - PLATES;
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let [a, _, c] = LEGS[k / 2];
                let (lo, hi) = (vec3(0.15, -0.05, a.z.min(c.z) - 0.40), vec3(1.10, 0.90, a.z.max(c.z) + 0.40));
                let (lo, hi) = if side > 0.0 { (lo, hi) } else { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z)) };
                carve(lo, hi, &move |p| leg(p * vec3(side, 1.0, 1.0), k > 1))
            }
        })
    })
}

pub struct Sterno {
    pub parts: Vec<Body>,
}
impl World {
    /// Uno fermo, per guardarlo; `lost` = le placche che gli mancano.
    pub fn show_sterno(&mut self, at: Vec3, yaw: f32, lost: &[usize]) {
        let pose = Pose::from_parts(self.soil.on(at), Quat::from_rotation_y(yaw));
        let mut parts = vec![];
        for (_, g) in shapes().iter().enumerate().filter(|(k, _)| !lost.iter().any(|l| l + 1 == *k)) {
            self.ids += 1;
            parts.push(Body::new(self.ids, g.clone(), pose));
        }
        self.sterni.push(Sterno { parts });
    }
}
