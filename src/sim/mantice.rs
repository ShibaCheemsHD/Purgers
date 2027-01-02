//! Il Mantice: due polmoni enormi portati a spalla da una bestia che cammina piano. I polmoni stanno fuori, ai lati di una
//! gabbia di coste che si allarga quando si riempiono. Davanti non ha bocca: è il petto che si apre in due, come due mani
//! con le dita intrecciate, e dietro c'è la gola che si divide nei due bronchi. Per ora è solo la forma, ferma: si vede
//! nel campione (`--prova campione --mantice`).
//!
//! Tutto è pensato nelle misure della bestia: `y` = 0 è terra, `-z` è avanti, `x` > 0 il suo lato destro.
use super::carnal::{cover, flesh_cut, over};
use super::flayed::strands;
use super::macina::Macina;
use super::model::{add, blend, boil, cap, fester, tube};
use super::skinned::{Muscle, Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, World};
use bevy::math::{Mat3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

/// Muscoli di una bestia magra: cinghie piatte e tese sull'osso, coi fasci stretti. Niente pance gonfie.
fn flesh(p: Vec3, s: f32, list: &[Muscle]) -> Shape {
    let mut fine = [muscle(Vec3::ZERO, Y, X, 0.0, 1.0, 1.0); 24];
    for (to, m) in fine.iter_mut().zip(list) {
        *to = Muscle { many: m.many * 1.9, flat: m.flat * 1.8, ..*m };
    }
    flesh_cut(p, s, &fine[..list.len()], 2.3)
}
/// Una falce d'osso lungo la curva `at`, larga `w` e spessa `t`: dorso tondo dalla parte di fuori, filo da quella di dentro,
/// una sguscia per il lungo, il nodo alla radice, la punta aguzza. Dalla radice sale la carne che la tiene, fino a `meat`
/// (0..1) della lunghezza, e finisce a lingue di tendine.
fn scythe(o: Shape, p: Vec3, at: [Vec3; 3], w: f32, t: f32, meat: f32, seed: u32) -> Shape {
    let [a, b, c] = at;
    let far = (p - p.clamp(a.min(b).min(c), a.max(b).max(c))).length() - w * 1.5;
    if far > 0.7 {
        return (o.0, o.1.min(far));
    }
    let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
    const N: usize = 14;
    let (mut best, mut u, mut from) = (f32::MAX, 0.0, a);
    for k in 0..N {
        let to = on((k + 1) as f32 / N as f32);
        let e = to - from;
        let f = ((p - from).dot(e) / e.length_squared()).clamp(0.0, 1.0);
        let d = p.distance_squared(from + e * f);
        if d < best {
            (best, u) = (d, (k as f32 + f) / N as f32);
        }
        from = to;
    }
    let run = (b - a).lerp(c - b, u).normalize();
    // il filo sta dove la curva guarda
    let edge = (a.lerp(c, 0.5) - b).normalize();
    let edge = (edge - run * edge.dot(run)).normalize();
    let q = p - on(u);
    let (x, z, l) = (q.dot(edge), q.dot(run.cross(edge)), if u <= 0.0 || u >= 1.0 { q.dot(run).abs() } else { 0.0 });
    let slim = if u < 0.12 { 1.18 - 2.6 * u } else { 0.87 + 0.13 * ((u - 0.12) / 0.25).min(1.0) } * (1.0 - ((u - 0.35).max(0.0) / 0.65).powf(1.9) * 0.93);
    let (w1, t1) = (w * slim, t * slim.max(0.22) * (1.25 - 0.45 * u));
    let bite = 0.10 * w1 * (0.5 - rough(vec3(u * 9.0, 0.3, 0.7), seed).abs() * 7.0).max(0.0);
    let f = (x + w1) / (2.0 * w1);
    let thick = if f < 0.30 { t1 * (1.0 - ((0.30 - f.max(0.0)) / 0.30).powi(2)).max(0.0).sqrt() } else { t1 * (1.0 - (f - 0.30) / 0.70).max(0.0).powf(0.8) };
    let gutter = 0.30 * t1 * (1.0 - ((f - 0.42) / 0.13).powi(2)).max(0.0) * (u * 7.0).min(1.0) * ((0.86 - u) * 8.0).clamp(0.0, 1.0);
    let off = (x.abs() - w1 + bite).max(0.0);
    let d = if off > 0.0 { off.hypot(z.abs()) } else { ((z.abs() - thick + gutter) * 0.80).max(x.abs() - w1) };
    let d = if l > 0.0 { d.max(0.0).hypot(l) - 0.02 } else { d };
    let d = d + 0.016 * rough(p * 3.1, seed + 1) + 0.010 * rough(vec3(x * 9.0 / w1.max(0.1), z * 6.0, u * 5.0), seed + 2);
    let mut o = add(o, mat::BONE, d);
    if meat > 0.0 {
        let round = z.atan2(x);
        // ogni lingua arriva dove vuole
        let far = meat * (0.62 + 0.30 * (round * 4.0 + seed as f32).cos() + 1.1 * rough(vec3(round * 1.3, seed as f32, 0.0), seed + 3));
        if u < far {
            let v = 1.0 - u / far;
            let (rx, rz) = (w1 + 0.22 * w * v.sqrt(), t1 + 0.55 * t * v.sqrt());
            let k = (x / rx).hypot(z / rz);
            let d = (k - 1.0) * rz.min(rx) * 0.9 - 0.035 * strands(round, u * 3.0, 7.0) * v.sqrt();
            let d = if l > 0.0 { d.max(0.0).hypot(l) - 0.1 * w } else { d };
            o = over(o, (if v > 0.42 { mat::MUSCLE } else { mat::SINEW }, d));
        }
    }
    o
}
/// Un osso lungo, appena arcuato: capi grossi, fusto stretto, una cresta per il lungo.
fn shaft(p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32, seed: u32) -> f32 {
    let (d, t) = tube(p, a, b, c, r, r);
    let end = (2.0 * t - 1.0).abs();
    d + r * (0.34 - 0.50 * end.powi(5)) + 0.05 * r * (p.x * 9.0 / r.max(0.1) * 0.3 + p.z * 5.0).sin() + 0.02 * rough(p * 2.7, seed) + worn(p) * 0.8
}
/// Interpola a tratti dritti: `keys` = punto e valori.
fn along<const N: usize>(z: f32, keys: &[(f32, [f32; N])]) -> [f32; N] {
    let k = keys.iter().position(|k| z < k.0).unwrap_or(keys.len()).clamp(1, keys.len() - 1);
    let (a, b) = (&keys[k - 1], &keys[k]);
    let t = ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * t)
}
fn hollow(o: Shape, hole: f32) -> Shape {
    if -hole > o.1 { (if hole > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole)) } else { o }
}
fn close(o: Shape) -> Shape {
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}
/// La spina, dal collo alla coda: alta sulle spalle, poi scende.
fn ridge(t: f32) -> Vec3 {
    let (a, b, c) = (vec3(0.0, 7.25, -3.2), vec3(0.0, 9.1, -0.5), vec3(0.0, 4.6, 4.4));
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}
/// Il punto della spina che sta a `z`.
fn back(z: f32) -> Vec3 {
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..14 {
        let m = (a + b) * 0.5;
        if ridge(m).z < z { a = m } else { b = m }
    }
    ridge(a)
}
/// Dove il petto si apre, e quanto è largo a ogni altezza: uno scudo a punta in giù.
const FRONT: f32 = -2.75;
fn wide(y: f32) -> f32 {
    along(y, &[(1.6, [0.15]), (5.7, [1.90]), (7.2, [0.75])])[0]
}
/// Il corpo, sezione per sezione: mezza larghezza, dorso, ventre, altezza del fianco. Petto fondo, vita scavata.
const HULL: [(f32, [f32; 4]); 5] = [
    (-2.9, [1.80, 7.25, 2.10, 5.6]),
    (-0.9, [1.45, 7.75, 2.80, 5.6]),
    (1.3, [0.66, 6.85, 4.35, 5.6]),
    (3.0, [1.00, 5.70, 3.40, 4.6]),
    (4.4, [0.30, 4.70, 3.90, 4.3]),
];

/// Il tronco, con la pelle strappata che gli è rimasta addosso.
fn trunk(p: Vec3) -> Shape {
    // davanti, dov'è la gola, niente pelle
    let less = 0.35 * ((-1.9 - p.z) / 0.6).clamp(0.0, 1.0);
    close(cover(p, 4.2, 611, less, trunk_raw))
}
/// Schiena, ventre, spalle, anche, coda, e la camera dietro il petto coi due bronchi.
fn trunk_raw(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let [w, top, low, mid] = along(p.z, &HULL);
    let tall = if p.y > mid { top - mid } else { mid - low };
    let core = (q.x / w + (p.y - mid).abs() / tall - 1.0) * w * tall / w.hypot(tall);
    // davanti il petto ha la stessa sagoma dello scudo che lo chiude
    let back_off = ((p.z + 2.85) / 2.8).clamp(0.0, 1.0);
    let fore = ((q.x - wide(p.y) * (1.0 - 0.35 * back_off)) * 0.85).max((p.y - 7.15) * 0.9).max((1.75 + 2.3 * back_off - p.y) * 0.75).max(p.z + 0.1);
    let core = core.min(fore).max(-2.85 - p.z).max(p.z - 4.4);
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let mut list = [muscle(Vec3::ZERO, Y, X, 0.0, 1.0, 1.0); 24];
    let fixed = [
        // i lunghi del dorso
        muscle(vec3(0.42, 7.0, -2.9), vec3(0.30, 6.55, 1.2), vec3(1.0, 1.0, 0.0), 0.46, 1.2, 7.0),
        muscle(vec3(0.30, 6.60, 0.9), vec3(0.26, 4.85, 4.2), vec3(1.0, 1.0, 0.0), 0.42, 1.2, 7.0),
        muscle(vec3(1.00, 6.4, -2.7), vec3(0.45, 5.9, 1.5), vec3(1.0, 0.7, 0.0), 0.42, 1.2, 7.0),
        // il ventre, che sale in dentro
        muscle(vec3(0.35, 2.6, -2.7), vec3(0.22, 4.40, 1.3), vec3(0.8, -0.7, 0.0), 0.36, 1.2, 7.0),
        muscle(vec3(0.85, 3.6, -2.7), vec3(0.42, 4.8, 1.5), vec3(1.0, -0.6, 0.0), 0.38, 1.2, 7.0),
        muscle(vec3(0.24, 4.4, 1.2), vec3(0.45, 3.65, 3.1), vec3(0.8, -0.7, 0.0), 0.32, 1.2, 6.0),
        // spalla e petto, verso la zampa davanti: è qui che sta la forza
        muscle(vec3(0.35, 7.9, -1.7), vec3(2.25, 4.75, -1.35), X, 0.66, 1.2, 8.0),
        muscle(vec3(0.45, 7.4, 0.1), vec3(2.20, 4.70, -1.15), X, 0.58, 1.2, 8.0),
        muscle(vec3(0.70, 2.9, -2.3), vec3(2.20, 4.35, -1.35), vec3(0.6, -0.8, 0.0), 0.46, 1.2, 7.0),
        muscle(vec3(0.70, 3.9, 0.3), vec3(2.15, 4.40, -1.20), vec3(0.8, -0.6, 0.0), 0.40, 1.2, 7.0),
        // anca
        muscle(vec3(0.35, 6.1, 1.6), vec3(1.65, 3.95, 3.15), X, 0.48, 1.2, 8.0),
        muscle(vec3(0.30, 4.7, 4.2), vec3(1.65, 3.95, 3.25), vec3(0.6, 0.0, 1.0), 0.40, 1.2, 7.0),
        muscle(vec3(0.45, 4.1, 1.7), vec3(1.65, 3.75, 3.10), vec3(0.6, -0.8, 0.0), 0.36, 1.2, 7.0),
        // la coda
        muscle(vec3(0.18, 4.60, 3.9), vec3(0.10, 3.85, 6.0), X, 0.27, 1.0, 5.0),
        muscle(vec3(0.16, 4.15, 3.9), vec3(0.08, 3.65, 5.8), X, 0.24, 1.0, 5.0),
        muscle(vec3(0.08, 3.80, 5.7), vec3(0.05, 3.95, 7.5), X, 0.18, 1.0, 4.0),
    ];
    list[..fixed.len()].copy_from_slice(&fixed);
    for k in 0..6 {
        let z = -2.4 + 0.62 * k as f32;
        let [w, _, low, mid] = along(z, &HULL);
        list[fixed.len() + k] = muscle(vec3(w * 0.96, mid + 0.25, z), vec3(w * 0.45, low + 0.75, z + 0.7), X, 0.34, 1.3, 7.0);
    }
    o = over(o, flesh(q, 2.8, &list));
    o.1 = o.1.max(-2.95 - p.z);

    // la camera dietro il petto: rossa, ad anelli come una trachea, coi due bronchi in fondo
    let ring = 0.07 * (p.z * 8.5).cos();
    let deep = 1.0 - 0.62 * ((p.z - FRONT) / 2.1).clamp(0.0, 1.0);
    let hole = ((q.x - wide(4.7 + (p.y - 4.7) / deep) * 0.76 * deep) * 0.8).max(p.z + 0.75).max((p.y - 4.7).abs() - 2.15 * deep) + ring;
    let pipe = cap(q, vec3(0.42, 5.0, -1.5), vec3(1.5, 5.8, 0.3), 0.50, 0.42) + 0.05 * (q.x * 12.0).cos();
    let air = hole.min(pipe);
    o = hollow(o, air);
    if o.1 < 0.0 && air < 0.22 {
        o.0 = if ring < -0.045 && hole < pipe { mat::SINEW } else { mat::MAW };
    }
    // il labbro della gola: carne tirata, a cui sono attaccate le due metà del petto
    let rim = [vec3(0.0, 1.55, FRONT), vec3(0.62, 2.40, FRONT), vec3(1.74, 5.70, FRONT), vec3(0.80, 7.05, FRONT), vec3(0.0, 7.25, FRONT)];
    let lip = (0..4).map(|k| cap(q, rim[k], rim[k + 1], 0.27, 0.27)).fold(f32::MAX, f32::min);
    if lip < 0.5 {
        let lip = lip - 0.05 * strands((p.z - FRONT).atan2(q.x - wide(p.y)), p.y * 0.8 + q.x, 6.0);
        o = (if lip < 0.0 && lip < o.1 { mat::MUSCLE } else { o.0 }, blend(o.1, lip, 0.10));
    }
    // lo sperone d'osso dove la gola si divide
    o = scythe(o, p, [vec3(0.0, 6.6, -0.7), vec3(0.0, 5.6, -2.3), vec3(0.0, 3.3, -2.0)], 0.30, 0.17, 0.30, 301);
    // zanne ricurve verso il fondo: ciò che entra non torna indietro
    let k = ((p.y - 2.75) / 0.80).round();
    for j in [-1.0, 0.0, 1.0] {
        let k = (k + j).clamp(0.0, 4.0);
        let y = 2.75 + 0.80 * k;
        let l = 0.95 + 0.55 * h(k as i32, 303);
        let a = vec3(wide(y) * 0.90, y, -2.62);
        o = scythe(o, q, [a, a + vec3(-0.75 * l, 0.25, -0.35), a + vec3(-1.05 * l, 0.05, 0.75 * l)], 0.16, 0.11, 0.35, 305 + k as u32);
    }
    // sotto, un rostro a uncino
    o = scythe(o, p, [vec3(0.0, 2.3, -2.4), vec3(0.0, 0.9, -3.0), vec3(0.0, 1.15, -4.5)], 0.42, 0.24, 0.35, 306);

    // sulla schiena poche spine grandi, a falce, piegate all'indietro
    for k in 0..15 {
        let t = k as f32 / 14.0;
        let c = ridge(t);
        if p.distance(c) > 4.0 {
            continue;
        }
        let run = (ridge((t + 0.02).min(1.0)) - ridge((t - 0.02).max(0.0))).normalize();
        let up = vec3(0.0, run.z, -run.y);
        o = add(o, mat::BONE, cap(q, c - run * 0.16, c + run * 0.16, 0.36, 0.30).max(-0.02 - 0.05 * rough(p * 3.0, 307)));
        if k % 2 == 1 && k < 12 {
            // alte sulle spalle, poi calano in fretta
            let tall = (2.55 - 0.62 * (k as f32 - 3.0).abs().powf(0.8)).max(0.75) + 0.35 * h(k, 309);
            let lean = X * 0.35 * (h(k, 311) - 0.5);
            o = scythe(o, p, [c - up * 0.1, c + up * tall * 0.95 - run * 0.10 + lean, c + up * tall * 1.05 + run * tall * 1.05 + lean], 0.24 + 0.09 * tall, 0.13 + 0.05 * tall, 0.36, 313 + k as u32);
        } else {
            o = scythe(o, q, [c, c + vec3(0.75, 0.0, 0.0) + up * 0.35, c + vec3(0.95, 0.0, 0.0) - up * 0.25 + run * 0.55], 0.20, 0.13, 0.4, 330 + k as u32);
        }
    }
    // la coda finisce in una falce
    for k in 0..5 {
        let t = k as f32 / 4.0;
        let c = vec3(0.0, 4.75 - 1.0 * t + 0.35 * t * t, 4.5 + 2.7 * t);
        let big = 1.0 - 0.45 * t;
        o = scythe(o, p, [c - Y * 0.1, c + vec3(0.0, 0.85, 0.1) * big, c + vec3(0.0, 0.75, 1.0) * big], 0.20 * big, 0.12 * big, 0.45, 350 + k);
    }
    scythe(o, p, [vec3(0.0, 3.85, 7.1), vec3(0.0, 4.4, 8.9), vec3(0.0, 2.7, 9.6)], 0.34, 0.17, 0.35, 360)
}

/// Il fermaglio: niente testa. La spina prosegue, si piega davanti al petto e lo tiene chiuso con un becco e due ganci;
/// quando la bestia si apre, il collo si alza.
const NAPE: Vec3 = Vec3::new(0.0, 7.05, -2.9);
fn latch(p: Vec3) -> Shape {
    let less = 0.30 * ((-5.0 - p.z) / 0.5).clamp(0.0, 1.0);
    close(cover(p, 3.4, 641, less, latch_raw))
}
fn latch_raw(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let bones = [vec3(0.0, 7.10, -2.3), vec3(0.0, 8.75, -4.2), vec3(0.0, 6.75, -5.55)];
    let at = |t: f32| bones[0].lerp(bones[1], t).lerp(bones[1].lerp(bones[2], t), t);
    let mut o = (mat::AIR, 0.5);
    let list = [
        muscle(at(0.0) + vec3(0.45, -0.05, 0.2), at(0.60) + vec3(0.24, 0.0, 0.0), X, 0.44, 1.1, 7.0),
        muscle(at(0.0) + vec3(0.30, -0.55, 0.1), at(0.72) + vec3(0.16, -0.30, 0.1), vec3(0.8, -0.6, 0.0), 0.42, 1.1, 7.0),
        muscle(at(0.40) + vec3(0.26, -0.05, 0.0), at(1.0) + vec3(0.28, 0.05, 0.05), X, 0.32, 1.1, 6.0),
        muscle(at(0.05) + vec3(0.16, 0.25, 0.0), at(0.95) + vec3(0.14, 0.18, 0.0), vec3(0.6, 0.8, 0.0), 0.28, 1.1, 6.0),
    ];
    o = over(o, flesh(q, 2.2, &list));
    for k in 0..4 {
        let t = 0.10 + 0.24 * k as f32;
        let v = at(t);
        let run = (at(t + 0.02) - at(t - 0.02)).normalize();
        let up = vec3(0.0, -run.z, run.y);
        let tall = 1.25 + 0.45 * h(k, 393) - 0.4 * t;
        o = scythe(o, p, [v, v + up * tall + run * 0.1, v + up * tall * 1.15 - run * tall * 1.0], 0.29, 0.17, 0.42, 370 + k as u32);
    }
    // l'ultima vertebra: un becco in mezzo, due falci di lato che abbracciano le coste, due corna all'indietro
    let e = at(1.0);
    let knot = tube(q, e - Z * 0.30, e + vec3(0.35, 0.1, 0.0), e + vec3(0.60, 0.05, 0.05), 0.38, 0.28).0;
    o = add(o, mat::BONE, knot + 0.04 * rough(p * 2.6, 395) + worn(p) * 0.8);
    o = scythe(o, p, [e + vec3(0.0, 0.35, 0.1), e + vec3(0.0, 0.55, -2.0), e + vec3(0.0, -2.5, -1.3)], 0.42, 0.22, 0.0, 396);
    o = scythe(o, q, [e + vec3(0.35, 0.05, 0.0), e + vec3(2.7, 0.45, -0.3), e + vec3(1.05, -2.9, 0.0)], 0.34, 0.19, 0.22, 397);
    scythe(o, q, [e + vec3(0.30, 0.20, 0.1), e + vec3(1.0, 1.15, -0.2), e + vec3(1.55, 1.45, 1.9)], 0.27, 0.16, 0.30, 399)
}

/// Dov'è incernierata una metà del petto, e il verso del cardine: segue il fianco dello scudo.
const HINGE: Vec3 = Vec3::new(1.50, 4.70, -2.72);
const PIN: Vec3 = Vec3::new(0.12, 0.9928, 0.0);
/// Quanto sporge la prua per ogni metro di mezza larghezza.
const PROW: f32 = 1.15;
/// Una metà del petto, chiusa: sei coste a falce che partono dal cardine, girano davanti alla gola, passano la linea di
/// mezzo e si incrociano con quelle dell'altra metà. Fra una e l'altra carne tirata, che finisce a brandelli prima delle
/// punte. `side` 1 = destra, 0 = sinistra.
fn door(p: Vec3, side: usize) -> Shape {
    let ahead = (FRONT - p.z).max(0.0);
    let w = wide(p.y).max(0.35);
    // la superficie su cui corrono le coste: 0 lì, più di 0 fuori
    let pow = |v: f32| v.max(0.0).powf(1.42);
    let out = ((pow(p.x / w) + pow(ahead / (PROW * w))).powf(1.0 / 1.42) - 1.0) * w * 0.75;
    let u = p.x / w;
    let step = 0.80;
    let lift = 0.40 * side as f32;
    // chiuse le punte stanno a ventaglio, in alto le prime e in basso le ultime: aperte fanno una raggiera
    let run = 0.62 * (1.0 - u.clamp(-0.8, 1.0));
    let at = (p.y - 2.45 - lift + 1.75 * run) / (step + 0.46 * run);
    let k = at.round();
    let mut o = (mat::AIR, 0.5);
    // la carne: fibre oblique fuori, la gola dentro, tesa fra le coste e strappata sull'orlo
    let gap = at.rem_euclid(1.0);
    let sag = 1.0 - (2.0 * (gap - 0.5).abs()).powi(2);
    let hem = 0.24 + 0.36 * sag + 0.50 * rough(p * vec3(1.0, 2.2, 1.0), 327) + 0.20 * rough(p * 6.0, 328);
    let skin = out + 0.12 + 0.13 * sag - 0.035 * strands(p.y * 1.1 + u * 2.4, u, 9.0);
    let inner = -(out + 0.50) + 0.05 * (p.y * 11.0).cos();
    let ends = (p.y - 6.95).max(1.95 - p.y) * 0.8;
    let web = skin.max(inner).max((hem - u) * 1.4).max((u - 1.05 - 0.25 * rough(p * 1.6, 329)) * 1.2).max(ends).max(p.z - FRONT - 0.15);
    let stuff = if out < -0.36 { mat::MAW } else if u < hem + 0.10 { mat::SINEW } else { mat::MUSCLE };
    if web < o.1 {
        o = (if web < 0.0 { stuff } else { mat::AIR }, web);
    }
    // il cardine: un fascio di tendini
    let (a, b) = (HINGE - PIN * 2.15, HINGE + PIN * 1.25);
    let up = ((p.y - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
    let post = tube(p, a - X * 0.12, a.lerp(b, 0.5) + X * 0.10, b - X * 0.12, 0.30, 0.30).0 + 0.22 * (2.0 * up - 1.0).abs().powi(4) - 0.05 * strands((p.z - FRONT).atan2(p.x - w), p.y * 0.7, 5.0);
    o = (if post < 0.0 && post < o.1 { mat::MUSCLE } else { o.0 }, blend(o.1, post, 0.12));
    for j in [-2.0, -1.0, 0.0, 1.0, 2.0] {
        let k = k + j;
        if !(0.0..6.0).contains(&k) {
            continue;
        }
        let i = k as i32 + 10 * side as i32;
        let y = 2.45 + lift + step * k;
        let w = wide(y).max(0.5);
        let reach = 1.60 + 0.65 * h(i, 321);
        let drop = -1.75 + 0.46 * k;
        let at = [vec3(w + 0.02, y + 0.12, FRONT + 0.05), vec3(w * 1.05 + 0.10, y + 0.10 * drop, FRONT - 0.80 * w - 0.12), vec3(-reach, y + 1.05 * drop, FRONT - PROW * w - 0.30)];
        o = scythe(o, p, at, 0.41, 0.22, 0.26, 340 + i as u32 * 5);
    }
    close(o)
}

/// Dove il polmone è appeso al bronco.
const HILUM: Vec3 = Vec3::new(1.45, 5.7, 0.4);
/// Le cinque coste di fuori: dove stanno, e quanto è grande ognuna. Accanto alle due pustole lasciano più posto.
const ROOT: Vec3 = Vec3::new(0.35, 7.1, 0.6);
const STAVES: [(f32, [f32; 1]); 5] = [(-2.05, [0.90]), (-1.00, [1.10]), (0.70, [1.00]), (1.65, [0.80]), (3.25, [0.58])];
/// Quanto si aprono le coste: sgonfio, e in più da pieno.
const OPEN: (f32, f32) = (-0.14, 0.50);
/// Quanto le coste vanno all'indietro scendendo.
const SWEEP: f32 = 0.42;
/// L'asse di una costa.
fn stave(k: usize) -> [Vec3; 3] {
    let (z, [big]) = STAVES[k];
    let c = back(z);
    [c + vec3(0.20, -0.05, 0.0), c + vec3(5.1 * big, 1.35 * big, 0.55 * big), c + vec3(2.25 * big, -4.5 * big, SWEEP * 4.5 * big + 0.5)]
}
/// Il calco delle coste sul polmone pieno: negativo dove passa una costa, e da lì in fuori. La pelle sporge solo fra l'una e
/// l'altra, o da gonfio le attraversava.
fn imprint(p: Vec3) -> f32 {
    static AXES: OnceLock<[[Vec3; 3]; 5]> = OnceLock::new();
    let axes = AXES.get_or_init(|| std::array::from_fn(stave));
    // le coste si aprono col pieno: il calco è di quando sono aperte
    let p = Quat::from_rotation_z(-(OPEN.0 + OPEN.1)) * (p - ROOT) + ROOT;
    let mut least = f32::MAX;
    for (k, [a, b, c]) in axes.iter().enumerate() {
        let (a, b, c, big) = (*a, *b, *c, STAVES[k].1[0]);
        let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
        const N: usize = 14;
        let (mut best, mut u, mut from) = (f32::MAX, 0.0, a);
        for i in 0..N {
            let to = on((i + 1) as f32 / N as f32);
            let e = to - from;
            let f = ((p - from).dot(e) / e.length_squared()).clamp(0.0, 1.0);
            let d = p.distance_squared(from + e * f);
            if d < best {
                (best, u) = (d, (i as f32 + f) / N as f32);
            }
            from = to;
        }
        if best > 9.0 {
            continue;
        }
        let run = (b - a).lerp(c - b, u).normalize();
        let edge = (a.lerp(c, 0.5) - b).normalize();
        let edge = (edge - run * edge.dot(run)).normalize();
        let q = p - on(u);
        let slim = 1.0 - ((u - 0.35).max(0.0) / 0.65).powf(1.9) * 0.6;
        let (w, t) = ((0.20 + 0.20 * big) * slim + 0.12, (0.12 + 0.10 * big) * slim * 1.15 + 0.12);
        let past = if u >= 1.0 { q.dot(run).abs() - 0.15 } else { f32::MIN };
        least = least.min((q.dot(edge) - w).max(q.dot(run.cross(edge)).abs() - t).max(past));
    }
    least
}
/// Un polmone, il destro: carne tesa fra le coste, non un sacco. Fra una costa e l'altra rientra, sotto pende a
/// brandelli. `full` 0 = vuoto: stretto, a pieghe fonde. 1 = pieno: spinge fuori ed è tutto teso.
fn lung(p: Vec3, full: f32) -> Shape {
    // le coste scendono all'indietro, e il polmone con loro
    let roof = back(p.z.clamp(-2.6, 3.9)).y;
    let z = p.z - SWEEP * (roof - p.y).max(0.0);
    let [big] = along(z, &STAVES);
    let top = back(z.clamp(-2.6, 3.9)).y;
    let near = {
        let k = STAVES.iter().position(|s| z < s.0).unwrap_or(5).clamp(1, 4);
        let t = ((z - STAVES[k - 1].0) / (STAVES[k].0 - STAVES[k - 1].0)).clamp(0.0, 1.0);
        (t * PI).sin()
    };
    // pieno si gonfia fra le coste, vuoto si risucchia in dentro
    let puff = 1.0 + (0.24 * full - 0.16 * (1.0 - full)) * near;
    let reach = big * (0.68 + 0.32 * full) * puff * 3.0;
    let edge = vec2(reach, top - 0.75 - 0.95 * (1.0 - full));
    let hem = vec2(1.45 * big + 0.45 * full, top - 3.7 * big - 0.55 * rough(vec3(z * 1.3, 0.0, 0.0), 330) - 0.35 * near * big);
    let peak = vec2(0.35, top - 0.15);
    let side = |a: bevy::math::Vec2, b: bevy::math::Vec2| {
        let u = (b - a).normalize();
        (vec2(p.x, p.y) - a).dot(vec2(-u.y, u.x))
    };
    let soft = |a: f32, b: f32, k: f32| -blend(-a, -b, k);
    let (over_, under) = (side(peak, edge), side(edge, hem));
    let inner = side(hem, vec2(0.45, top - 1.6));
    let ends = (-2.25 - z).max(z - 3.35) * 0.85;
    let clear = 1.50 * ((-0.3 - p.z) / 0.4).clamp(0.0, 1.0) - p.x;
    let d = soft(over_, under * 0.9, 0.55 + 0.5 * full);
    let d = soft(d, inner, 0.30);
    let d = soft(d, ends, 0.35).max(clear);
    // pieghe fonde che scendono seguendo le coste: poche e grandi, si spianano col pieno
    let fan = z * 1.25 + 0.55 * rough(p * vec3(0.5, 0.35, 0.5), 331);
    let fold = (fan.rem_euclid(1.0) * 2.0 - 1.0).abs();
    let crease = (1.0 - fold / 0.30).max(0.0);
    let twig = strands(z * 2.6 + 0.8 * rough(p * 0.9, 332), (top - p.y) * 0.5, 4.0);
    let d = d * 0.88 + (0.30 - 0.17 * full) * crease - 0.055 * twig - 0.09 * rough(p * 1.7, 335) - 0.04 * rough(p * 4.0, 336);
    // squarci: sotto la pelle si vede il muscolo
    let raw = rough(p * vec3(0.9, 0.55, 0.9), 337) + 0.35 * rough(p * 2.6, 338);
    let rip = ((raw - 0.20) / 0.05).clamp(0.0, 1.0);
    let d = d + 0.11 * rip;
    let d = if full > 0.5 && d < 0.4 { soft(d, -imprint(p), 0.10) } else { d };
    // e si scansa dalla coscia e dallo sperone della spalla
    let limbs = (p.distance(vec3(1.95, 3.85, 2.45)) - 1.30).min(cap(p, vec3(2.55, 5.0, -1.4), vec3(2.85, 7.0, -1.45), 0.45, 0.40));
    let d = soft(d, -limbs, 0.15);
    let skin = if crease > 0.35 { mat::FLESH } else if rip > 0.4 { mat::MUSCLE } else { mat::SAIL };
    let mut o = (if d < 0.0 { skin } else { mat::AIR }, d);
    // il bronco che entra, ad anelli
    let stem = cap(p, vec3(0.7, 5.6, 0.1), vec3(1.7, 6.0, 0.4), 0.42, 0.50) - 0.05 * (p.x * 13.0).cos();
    o = add(o, mat::SINEW, stem);
    // le pustole: sul filo, fra due coste, davanti e dietro
    for (k, z) in [-0.10f32, 2.45].into_iter().enumerate() {
        let [big] = along(z, &STAVES);
        let y = back(z).y - 0.80 - 0.95 * (1.0 - full);
        let c = vec3(big * (0.68 + 0.32 * full) * (0.84 + 0.30 * full) * 2.85, y, z + SWEEP * 1.1);
        o = fester(o, mat::HEART, boil(p, c, 0.46, 80 + k as u32 * 10));
    }
    close(o)
}
/// Il respiro di un polmone. Il polmone è uno solo, scolpito pieno: a sgonfiarlo è questa piega, che sposta ogni punto senza
/// scalini. La stessa formula sta in skin.wesl, early.wesl e ink.wesl, dove muove i vertici; qui serve ai colpi e alle pustole.
#[derive(Clone, Copy, Default, Debug)]
pub struct Breath {
    pub full: f32,
    pub beat: f32,
    pub gust: f32,
}
/// Il centro delle due pustole sul polmone pieno.
pub(super) const SORES: [Vec3; 2] = [Vec3::new(3.411, 6.785, 0.312), Vec3::new(2.242, 5.402, 2.912)];
impl Breath {
    /// Quanto è pieno in quel punto: l'aria entra dal davanti e arriva in fondo per ultima. E l'onda delle boccate, che
    /// tira solo in dentro: in fuori ci sono le coste.
    fn here(&self, c: Vec3) -> (f32, f32, f32) {
        let z = c.z - SWEEP * (7.6 - c.y).max(0.0);
        let u = ((z + 2.25) / 5.6).clamp(0.0, 1.0);
        let g = (self.full * 1.35 - 0.35 * u).clamp(0.0, 1.0);
        (z, g, self.gust * ((TAU * (self.beat - 0.8 * u)).sin() - 1.0))
    }
    /// Il grosso del movimento, senza le pieghe: si sa disfare.
    fn bulk(g: f32, wave: f32) -> Vec3 {
        vec3(0.47 + 0.53 * g + 0.06 * wave, 0.82 + 0.18 * g + 0.02 * wave, 0.97 + 0.03 * g)
    }
    fn skin(&self, c: Vec3) -> Vec3 {
        let (z, g, wave) = self.here(c);
        let near = 0.5 - 0.5 * (TAU * (z + 1.95) / 1.25).cos();
        let out = ((c.x - 0.35) / 2.2).clamp(0.0, 1.0);
        let out = out * out * (3.0 - 2.0 * out);
        PIVOT + (c - PIVOT) * Self::bulk(g, wave) + vec3(-0.26 * out * near * (1.0 - g), -0.55 * (1.0 - g) * out, 0.0)
    }
    /// Dove va un punto del polmone destro, nelle coordinate del modello.
    pub fn shift(&self, c: Vec3) -> Vec3 {
        let mut to = self.skin(c);
        // le pustole non si schiacciano: seguono la pelle intere, e si tendono col pieno
        for s in SORES {
            let t = ((c.distance(s) - 0.50) / 0.50).clamp(0.0, 1.0);
            let (_, g, wave) = self.here(s);
            to = (self.skin(s) + (c - s) * (0.85 + 0.20 * g + 0.10 * wave)).lerp(to, t * t * (3.0 - 2.0 * t));
        }
        to
    }
    /// Il contrario di `shift`, per approssimazioni.
    pub fn undo(&self, to: Vec3) -> Vec3 {
        let mut c = to;
        for _ in 0..8 {
            let (_, g, wave) = self.here(c);
            let far = Self::bulk(g, wave);
            c += (to - self.shift(c)) / far * 0.8;
        }
        c
    }
    /// Una pustola: dove sta rispetto allo snodo del polmone, e il suo raggio.
    pub(super) fn sore(&self, odd: usize, k: usize) -> (Vec3, f32) {
        let (_, g, wave) = self.here(SORES[k]);
        ((self.skin(SORES[k]) - HILUM) * side(odd), 0.52 * (0.85 + 0.20 * g + 0.10 * wave))
    }
    /// Un raggio visto dal polmone pieno: il punto, il verso (non più lungo uno) e quanto si è allungato.
    pub(super) fn ray(&self, odd: usize, o: Vec3, d: Vec3) -> (Vec3, Vec3) {
        let (_, g, wave) = self.here(vec3(2.0, 6.0, 1.0));
        let far = Self::bulk(g, wave);
        let into = |p: Vec3| (((p * side(odd) + HILUM) - PIVOT) / far + PIVOT - HILUM) * side(odd);
        (into(o), into(o + d) - into(o))
    }
    /// La gerla destra si apre una costa dopo l'altra (`swell` negli shader): qui si torna indietro.
    #[cfg(test)]
    pub fn unfan(&self, q: Vec3) -> Vec3 {
        let (_, g, wave) = self.here(q + vec3(0.0, 7.1, 0.6));
        Quat::from_rotation_z(-(OPEN.1 * (g - self.full) + 0.02 * wave)) * q
    }
    /// Il respiro chiuso nei bit liberi del `MeshTag`. `kind`: 1 e 2 polmone destro e sinistro, 3 gerla.
    pub fn code(&self, kind: u32) -> u32 {
        let whole = |x: f32, n: u32| (x.clamp(0.0, 1.0) * n as f32).round() as u32;
        kind << 30 | whole(self.gust, 15) << 26 | (whole(self.beat.rem_euclid(1.0), 256) & 255) << 18 | whole(self.full, 1023) << 8
    }
}
/// Il polmone si gonfia da qui: il filo della schiena.
const PIVOT: Vec3 = Vec3::new(0.35, 7.6, 0.5);
fn side(odd: usize) -> Vec3 {
    vec3([1.0, -1.0][odd], 1.0, 1.0)
}
/// La gerla che tiene il polmone: coste a falce che partono dalla schiena, girano larghe e finiscono libere, indietro e in
/// basso. Girano attorno alla spina per lasciarlo gonfiare.
fn basket(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.4);
    for k in 0..STAVES.len() {
        let [a, b, c] = stave(k);
        let big = STAVES[k].1[0];
        o = scythe(o, p, [a, b, c], 0.20 + 0.20 * big, 0.12 + 0.10 * big, 0.36, 420 + 7 * k as u32);
        // dove la costa gira, uno sperone che va su e indietro
        let at = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
        let e = at(0.36);
        o = scythe(o, p, [e - X * 0.1, e + vec3(0.95, 1.0, 0.25) * big, e + vec3(1.15, 1.35, 1.7) * big], 0.25 * big + 0.03, 0.15 * big + 0.02, 0.30, 460 + 7 * k as u32);
        if k + 1 < STAVES.len() {
            // il fascio che corre lungo la schiena e le tiene tutte
            let [a2, ..] = stave(k + 1);
            o = add(o, mat::MUSCLE, cap(p, a + X * 0.15, a2 + X * 0.15, 0.25, 0.25) - 0.04 * strands(p.x * 5.0 + p.y * 5.0, p.z, 3.0));
        }
    }
    close(o)
}

/// Lunghezze della zampa: braccio e avambraccio. Il piede è a parte, e resta piatto.
pub(super) const ARM: f32 = 2.15;
pub(super) const SHIN: f32 = 2.65;
/// Quanto sta alta la caviglia.
const HEEL: f32 = 0.85;
/// Il braccio, dalla spalla in giù lungo `-y`. Il gomito si piega verso `+z`.
fn arm(p: Vec3) -> Shape {
    close(cover(p, 3.4, 661, -0.04, arm_raw))
}
fn arm_raw(p: Vec3) -> Shape {
    let l = ARM;
    let mut o = (mat::AIR, 0.5);
    o = add(o, mat::BONE, shaft(p, -Y * 0.35, vec3(0.0, -l * 0.5, 0.12), -Y * l, 0.33, 361));
    let list: [Muscle; 7] = [
        muscle(vec3(0.12, 0.60, 0.05), vec3(0.24, -l * 0.62, -0.05), X, 0.62, 1.1, 8.0),
        muscle(vec3(-0.15, 0.40, 0.0), vec3(-0.30, -l * 1.06, 0.0), -X, 0.42, 1.1, 7.0),
        muscle(vec3(0.0, 0.45, 0.40), vec3(0.0, -l * 0.98, 0.30), Z, 0.52, 1.0, 8.0),
        muscle(vec3(0.0, 0.30, -0.40), vec3(0.05, -l * 0.95, -0.22), -Z, 0.50, 1.0, 8.0),
        muscle(vec3(0.34, 0.10, 0.34), vec3(0.30, -l * 1.08, 0.10), vec3(0.7, 0.0, 0.7), 0.38, 1.1, 7.0),
        muscle(vec3(0.34, 0.15, -0.32), vec3(0.22, -l * 0.90, -0.16), vec3(0.7, 0.0, -0.7), 0.38, 1.1, 7.0),
        muscle(vec3(-0.10, 0.70, -0.1), vec3(0.30, -0.3, 0.1), Y, 0.50, 1.1, 7.0),
    ];
    o = over(o, flesh(p, 2.6, &list));
    // il gomito, e la falce che gli esce dietro
    let e = vec3(0.0, -l, 0.0);
    o = add(o, mat::BONE, tube(p, e - X * 0.30, e - Z * 0.10, e + X * 0.30, 0.25, 0.25).0 + 0.03 * rough(p * 2.6, 363));
    o = scythe(o, p, [e + vec3(0.0, 0.15, 0.10), e + vec3(0.0, 0.20, 1.20), e + vec3(0.0, 1.45, 1.75)], 0.34, 0.20, 0.36, 365);
    // sulla spalla due falci accavallate, in su e all'indietro
    for (k, y, g) in [(0, 0.45, 1.05f32)] {
        let a = vec3(0.45, y, 0.0);
        o = scythe(o, p, [a, a + vec3(1.15, 0.55, 0.0) * g, a + vec3(1.35, 1.75, 0.85) * g], 0.38 * g, 0.20 * g, 0.36, 369 + 5 * k);
    }
    o
}
/// L'avambraccio: due ossa arcuate che si vedono fra la carne, e i tendini che scendono al piede.
fn shin(p: Vec3) -> Shape {
    close(cover(p, 3.0, 681, 0.04, shin_raw))
}
fn shin_raw(p: Vec3) -> Shape {
    let l = SHIN;
    let mut o = (mat::AIR, 0.5);
    o = add(o, mat::BONE, shaft(p, vec3(0.16, 0.05, 0.02), vec3(0.34, -l * 0.5, -0.12), vec3(0.14, -l, 0.0), 0.29, 371));
    o = add(o, mat::BONE, shaft(p, vec3(-0.18, 0.0, 0.08), vec3(-0.36, -l * 0.5, 0.16), vec3(-0.15, -l, 0.03), 0.25, 372));
    o = add(o, mat::BONE, tube(p, vec3(-0.22, -l, 0.0), vec3(0.0, -l, -0.08), vec3(0.22, -l, 0.0), 0.22, 0.22).0 + 0.03 * rough(p * 2.6, 373));
    let list = [
        muscle(vec3(0.34, 0.30, 0.05), vec3(0.34, -l * 0.62, 0.02), X, 0.34, 1.1, 7.0),
        muscle(vec3(-0.34, 0.20, 0.05), vec3(-0.30, -l * 0.55, 0.02), -X, 0.32, 1.1, 7.0),
        muscle(vec3(0.05, 0.15, -0.26), vec3(0.03, -l * 0.70, -0.24), -Z, 0.34, 1.0, 8.0),
        muscle(vec3(0.0, 0.34, 0.26), vec3(0.0, -l * 0.62, 0.24), Z, 0.40, 1.0, 8.0),
    ];
    o = over(o, flesh(p, 2.3, &list));
    for (x, z) in [(0.08, -0.36), (-0.16, -0.30), (0.0, 0.34)] {
        o = add(o, mat::SINEW, cap(p, vec3(x, -l * 0.45, z * 0.8), vec3(x * 1.4, -l - 0.10, z * 0.9), 0.13, 0.13));
    }
    // lo sperone con cui si ancora quando risucchia
    scythe(o, p, [vec3(0.0, -0.9, 0.25), vec3(0.0, -1.5, 1.05), vec3(0.0, -2.75, 0.95)], 0.27, 0.16, 0.36, 375)
}
/// Il piede: quattro artigli a falce, tre davanti e uno dietro, con le nocche fasciate di carne.
fn foot(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.5);
    let core = cap(p, Y * 0.20, -Y * 0.22, 0.53, 0.40);
    o = add(o, mat::MUSCLE, core - 0.04 * strands(p.z.atan2(p.x), p.y, 6.0));
    for (k, a) in [-0.80f32, 0.0, 0.80, 3.05].into_iter().enumerate() {
        let way = vec3(a.sin(), 0.0, -a.cos());
        let l = [1.45, 1.75, 1.45, 1.10][k];
        o = scythe(o, p, [way * 0.12 - Y * 0.02, way * l * 0.85 + Y * 0.42, way * l - Y * (HEEL + 0.12)], 0.33, 0.25, 0.46, 383 + 5 * k as u32);
    }
    close(o)
}

/// Tronco (0) e fermaglio (12); le due metà del petto; i polmoni sgonfi (della carcassa) e pieni, destro e sinistro; le due
/// gerle; braccio, avambraccio e piede.
pub const KINDS: usize = 13;
/// Il polmone pieno e quello sgonfio, destri: il sinistro viene subito dopo.
pub(super) const FULL: usize = 5;
pub(super) const LIMP: usize = 3;
fn shapes() -> &'static [Grid; KINDS] {
    static MODEL: OnceLock<[Grid; KINDS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        // ogni pezzo ha l'origine nel suo snodo; `s` -1 = lo specchio
        let carve = |size: f32, res: i32, s: f32, at: Vec3, lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
            let (a, b) = (lo - at, hi - at);
            let (a, b) = if s > 0.0 { (a, b) } else { (vec3(-b.x, a.y, a.z), vec3(-a.x, b.y, b.z)) };
            let mut g = Grid::sculpt_fine(a, b, size, res, |p| f(p * vec3(s, 1.0, 1.0) + at));
            g.tidy();
            g
        };
        std::array::from_fn(|i| {
            let s = if i % 2 == 1 { 1.0 } else { -1.0 };
            match i {
                0 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-2.9, 0.6, -4.8), vec3(2.9, 11.2, 9.9), &trunk),
                1 | 2 => carve(0.12, 2, s, HINGE, vec3(-2.6, 0.3, -6.1), vec3(2.8, 7.9, -2.2), &move |p| door(p, i % 2)),
                3 | 4 => carve(0.14, 2, s, HILUM, vec3(0.2, 2.0, -2.9), vec3(4.4, 8.6, 5.6), &|p| lung(Breath::default().undo(p), 1.0)),
                5 | 6 => carve(0.14, 2, s, HILUM, vec3(0.2, 2.0, -2.9), vec3(4.4, 8.6, 5.6), &|p| lung(p, 1.0)),
                7 | 8 => carve(0.12, 2, s, ROOT, vec3(-0.3, 1.8, -2.8), vec3(5.6, 10.0, 6.2), &basket),
                9 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-1.0, -2.8, -1.2), vec3(2.2, 2.7, 2.2), &arm),
                10 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-0.9, -3.2, -0.9), vec3(0.9, 0.8, 1.4), &shin),
                12 => carve(0.10, 2, 1.0, NAPE, vec3(-2.4, 3.5, -7.9), vec3(2.4, 10.8, -1.7), &latch),
                _ => carve(0.10, 2, 1.0, Vec3::ZERO, vec3(-1.7, -1.2, -2.1), vec3(1.7, 0.8, 1.5), &foot),
            }
        })
    })
}

/// Una zampa: dove si attacca, dove posa il piede da ferma, quanto è grande, da che parte piega.
pub(super) const LEGS: [(Vec3, Vec3, f32, f32); 2] =
    [(Vec3::new(2.30, 4.70, -1.30), Vec3::new(3.25, 0.0, -1.85), 1.08, 1.0), (Vec3::new(1.70, 3.90, 3.15), Vec3::new(2.45, 0.0, 3.10), 0.85, -1.0)];

/// Quanto è lungo un passo, e per quanta parte del giro il piede resta a terra.
pub const STRIDE: f32 = 2.8;
pub const REST: f32 = 0.72;
/// Come sta: `walk` = a che punto è del passo (0..1), `plant` = quanto si è puntato sulle zampe, `gape` = quanto è aperto
/// il petto, `full` = quanto sono pieni i polmoni.
#[derive(Clone, Copy, Default)]
pub struct Stance {
    pub walk: f32,
    pub plant: f32,
    pub gape: f32,
    pub full: f32,
    /// Quanto pende di lato, quanto è sceso, e quanto si butta avanti (o tira indietro) soffiando.
    pub roll: f32,
    pub down: f32,
    pub kick: f32,
    /// Il corpo vivo (vedi `bellows::sway`): quanto alza il petto e gira sulle zampe, dove si sposta il peso, la testa che
    /// annuisce e si gira, quanto ogni metà del petto e ogni gerla si scosta dalle altre, quanto è floscio ogni polmone.
    pub pitch: f32,
    pub yaw: f32,
    pub shift: Vec3,
    pub nod: f32,
    pub look: f32,
    pub doors: [f32; 2],
    pub cages: [f32; 2],
    pub flat: [f32; 2],
    /// L'onda che corre lungo i polmoni: a che punto è (giri), e quanto è alta, da 0 a 1.
    pub beat: f32,
    pub gust: f32,
    /// I piedi posati nel mondo; senza, camminano da soli secondo `walk`.
    pub paws: Option<[[Paw; 2]; 2]>,
}
#[derive(Clone, Copy, Default)]
pub struct Paw {
    /// Dove tocca, o sta per toccare; `y` conta quanto è alzato.
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}
impl Stance {
    /// Com'è gonfio un polmone.
    pub(super) fn breath(&self, odd: usize) -> Breath {
        Breath { full: (self.full * (1.0 - self.flat[odd])).clamp(0.0, 1.0), beat: self.beat, gust: self.gust }
    }
}
/// Per puntarsi, di quanto si allarga ogni zampa: davanti in avanti e in fuori, dietro indietro.
pub(super) fn firm(s: f32, n: usize) -> Vec3 {
    vec3(0.45 * s, 0.0, if n == 0 { -0.75 } else { 0.55 })
}
/// Lo stampo di un pezzo.
pub fn mould(kind: usize) -> &'static Grid {
    &shapes()[kind]
}
pub(super) fn sized(g: &Grid, big: f32) -> Grid {
    let mut g = g.clone();
    if big != 1.0 {
        g.origin *= big;
        g.size *= big;
    }
    g
}
/// Dove si attacca al tronco ogni pezzo, nell'ordine di `pose_mantice`.
pub(super) fn joints() -> Vec<(usize, Vec3)> {
    let mut all = vec![(1, NAPE)];
    for (odd, s) in [(0, 1.0f32), (1, -1.0)] {
        let at = [(0, HINGE), (1, HILUM), (2, ROOT), (3, LEGS[0].0), (6, LEGS[1].0)];
        all.extend(at.map(|(k, p)| (2 + 9 * odd + k, p * vec3(s, 1.0, 1.0))));
    }
    all
}
impl World {
    /// Dove sta ogni pezzo: stampo, posto, verso, grandezza.
    pub(super) fn pose_mantice(&self, at: Vec3, yaw: f32, how: Stance) -> Vec<(usize, Vec3, Quat, f32)> {
        let turn = Quat::from_rotation_y(yaw);
        let floor = self.soil.on(at);
        // risucchiando si abbassa sulle zampe e alza il petto; camminando il peso va da un lato all'altro
        let live = how.paws.is_some();
        let (w, go) = (how.walk, if live { 0.0 } else { 1.0 - how.plant });
        let sink = 0.55 + 0.08 * go * (w * TAU * 2.0).cos() - 0.35 * how.plant - how.down;
        let lean = turn * Quat::from_rotation_y(how.yaw) * Quat::from_rotation_z(0.05 * go * (w * TAU).sin() + how.roll) * Quat::from_rotation_x(0.15 + how.pitch - 0.22 * how.kick * (!live) as u32 as f32 + 0.06 * how.gape + 0.02 * go * (w * TAU * 2.0).sin());
        let on = |p: Vec3| floor + how.shift + Y * sink - turn * Z * how.kick + lean * p;
        let nape = 0.42 * how.gape + 0.03 * go * (w * TAU * 2.0 + 0.6).sin();
        let mut all = vec![(0usize, on(Vec3::ZERO), lean, 1.0f32), (12, on(NAPE), lean * Quat::from_rotation_y(how.look) * Quat::from_rotation_x(nape + how.nod), 1.0)];
        for (odd, s) in [(0, 1.0f32), (1, -1.0)] {
            let side = |p: Vec3| p * vec3(s, 1.0, 1.0);
            let open = Quat::from_axis_angle(PIN * vec3(1.0, s, s), -2.10 * (how.gape + how.doors[odd]));
            all.push((1 + odd, on(side(HINGE)), lean * open, 1.0));
            all.push((FULL + odd, on(side(HILUM)), lean, 1.0));
            all.push((7 + odd, on(side(ROOT)), lean * Quat::from_rotation_z(s * (OPEN.0 + OPEN.1 * how.full * (1.0 - how.flat[odd]) + how.cages[odd])), 1.0));
            for (n, (hip, rest, big, bend)) in LEGS.into_iter().enumerate() {
                // passo da elefante: una zampa per volta
                let t = (w + 0.25 * n as f32 + 0.5 * odd as f32).rem_euclid(1.0);
                let (z, y) = if t < REST {
                    (STRIDE * (t / REST - 0.5), 0.0)
                } else {
                    let u = (t - REST) / (1.0 - REST);
                    (STRIDE * (0.5 - u * u * (3.0 - 2.0 * u)), 0.85 * (u * PI).sin())
                };
                // per puntarsi sposta le zampe una dopo l'altra
                let u = (how.plant * 2.2 - 0.4 * (n * 2 + odd) as f32).clamp(0.0, 1.0);
                                let to = side(rest) + vec3(0.0, y, z).lerp(firm(s, n), u) + Y * 0.55 * (u * PI).sin();
                let ground = floor + turn * vec3(to.x, 0.0, to.z);
                let ankle = self.soil.on(ground) + Y * (to.y + HEEL * big);
                let foot = turn * Quat::from_rotation_x(-0.5 * to.y) * Quat::from_rotation_y(-0.25 * s);
                let (ankle, foot) = how.paws.map_or((ankle, foot), |p| {
                    let p = p[odd][n];
                    (p.at + Y * HEEL * big, Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch) * Quat::from_rotation_y(-0.25 * s))
                });
                let hip = on(side(hip));
                let (a, b) = (ARM * big, SHIN * big);
                let way = ankle - hip;
                // gli ultimi centimetri li guadagna sempre più piano: fermato di netto, il ginocchio scattava dritto
                let (far, soft) = ((a + b) * 0.995, (a + b) * 0.07);
                let d = way.length();
                let d = if d > far - soft { far - soft * (-(d - far + soft) / soft).exp() } else { d };
                // tirandosi indietro la zampa non ci arriva più: si alza il piede, dritto in su, e non striscia
                let wide = way.with_y(0.0).length();
                let tall = way.with_y((d * d - wide * wide).max(0.0).sqrt().copysign(way.y)).normalize();
                let way = way.normalize().lerp(tall, ((0.95 - wide / d) / 0.15).clamp(0.0, 1.0)).normalize();
                let ankle = hip + way * d;
                let out = turn * vec3(0.75 * s, 0.0, bend);
                let out = (out - way * out.dot(way)).normalize();
                let c = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
                let knee = hip + way * a * c + out * a * (1.0 - c * c).sqrt();
                // `-y` lungo l'osso, `+z` dalla parte in cui piega
                // l'asse del ginocchio è uno per tutta la zampa: preso osso per osso si ribaltava di colpo ogni volta che il
                // braccio, alzandosi, passava per l'orizzontale
                let x = out.cross(way).normalize();
                let aim = |from: Vec3, to: Vec3| {
                    let up = (from - to).normalize();
                    Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)))
                };
                all.push((9, hip, aim(hip, knee), big));
                all.push((10, knee, aim(knee, ankle), big));
                all.push((11, ankle, foot, big));
            }
        }
        all
    }
    fn cast_mantice(&mut self, kind: usize, pos: Vec3, rot: Quat, big: f32) -> Body {
        self.ids += 1;
        Body::new(self.ids, sized(mould(kind), big), Pose::from_parts(pos, rot))
    }
    /// Fermo, per guardarlo.
    pub fn show_mantice(&mut self, at: Vec3, yaw: f32, how: Stance) {
        let all = self.pose_mantice(at, yaw, how);
        let kinds = all.iter().map(|a| a.0).collect();
        let parts = all.into_iter().map(|(k, pos, rot, big)| self.cast_mantice(k, pos, rot, big)).collect();
        self.macine.push(Macina { parts, kinds });
    }
    /// Lo stesso, un istante dopo: per il filmato della forma.
    pub fn move_mantice(&mut self, i: usize, at: Vec3, yaw: f32, how: Stance) {
        for (k, (kind, pos, rot, big)) in self.pose_mantice(at, yaw, how).into_iter().enumerate() {
            if self.macine[i].kinds[k] != kind {
                let b = self.cast_mantice(kind, pos, rot, big);
                (self.macine[i].kinds[k], self.macine[i].parts[k]) = (kind, b);
            }
            let b = &mut self.macine[i].parts[k];
            b.prev = b.pose;
            b.pose = Pose::from_parts(pos, rot);
        }
    }
}
