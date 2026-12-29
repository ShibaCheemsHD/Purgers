//! Il Mantice: due polmoni enormi portati a spalla da una bestia che cammina piano. I polmoni stanno fuori, ai lati di una
//! gabbia di coste che si allarga quando si riempiono. Davanti non ha bocca: è il petto che si apre in due, come due mani
//! con le dita intrecciate, e dietro c'è la gola che si divide nei due bronchi. Per ora è solo la forma, ferma: si vede
//! nel campione (`--prova campione --mantice`).
//!
//! Tutto è pensato nelle misure della bestia: `y` = 0 è terra, `-z` è avanti, `x` > 0 il suo lato destro.
use super::carnal::{flesh_cut, over, veins};
use super::flayed::strands;
use super::macina::Macina;
use super::model::{add, boil, cap, fester};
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
/// Una scheggia: sezione a rombo, coi due tagli vivi, larga `w` e spessa `t` ai capi; `n` è il verso dello spessore.
fn seg(p: Vec3, a: Vec3, b: Vec3, n: Vec3, w: (f32, f32), t: (f32, f32)) -> f32 {
    let l = (b - a).length();
    let u = (b - a) / l;
    let n = (n - u * n.dot(u)).normalize();
    let q = p - a;
    let k = q.dot(u) / l;
    let c = k.clamp(0.0, 1.0);
    let (w, t) = (w.0 + (w.1 - w.0) * c, t.0 + (t.1 - t.0) * c);
    let d = (q.dot(u.cross(n)).abs() / w + q.dot(n).abs() / t - 1.0) * w * t / w.hypot(t);
    let e = (k - c).abs() * l;
    if e > 0.0 { d.max(0.0).hypot(e) } else { d }
}
/// Un osso a gomito: due schegge e lo sperone che sporge dove piega.
fn bent(p: Vec3, a: Vec3, b: Vec3, c: Vec3, n: Vec3, w: f32, t: f32) -> f32 {
    let spur = b + ((b - a).normalize() * 0.6 - (c - b).normalize() * 0.4).normalize() * w * 1.8;
    seg(p, a, b, n, (w * 0.8, w), (t, t)).min(seg(p, b, c, n, (w, 0.05), (t, 0.04))).min(seg(p, b, spur, n, (w, 0.05), (t, 0.04)))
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
/// Osso di una bestia così grande: solchi lunghi e sbeccature, oltre ai graffi.
fn old(p: Vec3, s: u32) -> f32 {
    0.025 * rough(p * 2.6, s) + 0.05 * (0.5 - rough(p * vec3(5.0, 1.6, 5.0), s + 1).abs() * 8.0).max(0.0) + worn(p) * 1.8
}

/// La spina, dal collo alla coda.
fn ridge(t: f32) -> Vec3 {
    let (a, b, c) = (vec3(0.0, 7.15, -3.2), vec3(0.0, 8.2, 0.2), vec3(0.0, 5.3, 4.3));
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
    (-2.9, [1.80, 7.20, 2.10, 5.6]),
    (-0.9, [1.40, 7.45, 2.80, 5.5]),
    (1.3, [0.62, 7.10, 4.55, 5.8]),
    (3.0, [1.05, 6.05, 3.55, 4.9]),
    (4.4, [0.30, 5.40, 4.50, 5.0]),
];

/// Il tronco: schiena, ventre, spalle, anche, coda, e la camera dietro il petto coi due bronchi.
fn trunk(p: Vec3) -> Shape {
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
        muscle(vec3(0.42, 6.9, -2.9), vec3(0.30, 6.65, 1.2), vec3(1.0, 1.0, 0.0), 0.42, 1.2, 9.0),
        muscle(vec3(0.30, 6.65, 1.0), vec3(0.30, 5.5, 4.2), vec3(1.0, 1.0, 0.0), 0.40, 1.2, 9.0),
        muscle(vec3(1.00, 6.4, -2.7), vec3(0.45, 6.1, 1.5), vec3(1.0, 0.7, 0.0), 0.40, 1.2, 9.0),
        // il ventre, che sale in dentro
        muscle(vec3(0.35, 2.6, -2.7), vec3(0.22, 4.55, 1.3), vec3(0.8, -0.7, 0.0), 0.36, 1.2, 9.0),
        muscle(vec3(0.85, 3.6, -2.7), vec3(0.42, 5.0, 1.5), vec3(1.0, -0.6, 0.0), 0.38, 1.2, 9.0),
        muscle(vec3(0.24, 4.6, 1.2), vec3(0.45, 3.75, 3.1), vec3(0.8, -0.7, 0.0), 0.32, 1.2, 8.0),
        // spalla e petto, verso la zampa davanti
        muscle(vec3(0.60, 7.0, -1.9), vec3(2.10, 4.55, -1.35), X, 0.50, 1.2, 10.0),
        muscle(vec3(0.60, 6.7, 0.0), vec3(2.10, 4.50, -1.25), X, 0.46, 1.2, 10.0),
        muscle(vec3(0.70, 2.9, -2.3), vec3(2.10, 4.25, -1.35), vec3(0.6, -0.8, 0.0), 0.42, 1.2, 9.0),
        muscle(vec3(0.70, 3.9, 0.3), vec3(2.05, 4.30, -1.20), vec3(0.8, -0.6, 0.0), 0.36, 1.2, 9.0),
        // anca
        muscle(vec3(0.35, 6.4, 1.6), vec3(1.65, 3.95, 3.15), X, 0.46, 1.2, 10.0),
        muscle(vec3(0.35, 5.3, 4.2), vec3(1.65, 3.95, 3.25), vec3(0.6, 0.0, 1.0), 0.40, 1.2, 9.0),
        muscle(vec3(0.45, 4.2, 1.7), vec3(1.65, 3.75, 3.10), vec3(0.6, -0.8, 0.0), 0.36, 1.2, 9.0),
        // la coda
        muscle(vec3(0.18, 5.2, 3.9), vec3(0.06, 4.55, 6.3), X, 0.24, 1.0, 6.0),
        muscle(vec3(0.16, 4.7, 3.9), vec3(0.05, 4.40, 6.0), X, 0.22, 1.0, 6.0),
    ];
    list[..fixed.len()].copy_from_slice(&fixed);
    for k in 0..6 {
        let z = -2.4 + 0.62 * k as f32;
        let [w, _, low, mid] = along(z, &HULL);
        list[fixed.len() + k] = muscle(vec3(w * 0.96, mid + 0.25, z), vec3(w * 0.45, low + 0.75, z + 0.7), X, 0.34, 1.3, 9.0);
    }
    o = over(o, flesh(q, 2.4, &list));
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
    // lo sperone d'osso dove la gola si divide
    o = add(o, mat::BONE, seg(p, vec3(0.0, 3.4, -0.9), vec3(0.0, 5.0, -1.75), X, (0.35, 0.30), (0.14, 0.12)).min(seg(p, vec3(0.0, 5.0, -1.75), vec3(0.0, 6.4, -0.9), X, (0.30, 0.35), (0.12, 0.14))) + old(p, 301));
    // zanne rivolte in dentro, in fila sui due lati: ciò che entra non torna indietro
    for (z, l, s) in [(-2.50, 0.85, 0.0f32), (-2.00, 0.65, 0.3)] {
        let k = ((p.y - 2.7 - s) / 0.62).round();
        for j in [-1.0, 0.0, 1.0] {
            let k = (k + j).clamp(0.0, 6.0);
            let y = 2.7 + s + 0.62 * k;
            let l = l * (1.0 + 0.5 * h(k as i32, 303));
            let a = vec3(wide(y) * 0.82, y, z);
            o = add(o, mat::BONE, seg(q, a, a + vec3(-l * 0.75, 0.12, l * 0.60), Y, (0.15, 0.03), (0.10, 0.03)) + worn(p));
        }
    }
    // il telaio: uno scudo d'osso a spigoli, a cui sono incernierate le due metà del petto
    let rim = [vec3(0.0, 1.45, FRONT), vec3(0.62, 2.40, FRONT), vec3(1.78, 5.70, FRONT), vec3(0.80, 7.10, FRONT), vec3(0.0, 7.25, FRONT)];
    for k in 0..4 {
        let way = (rim[k + 1] - rim[k]).normalize() * 0.08;
        o = add(o, mat::BONE, seg(q, rim[k] - way, rim[k + 1] + way, Z, (0.27, 0.27), (0.24, 0.24)) + old(p, 305));
    }
    // dal telaio in giù, un rostro
    o = add(o, mat::PLATE, seg(p, vec3(0.0, 1.9, -2.7), vec3(0.0, 0.95, -3.35), X, (0.42, 0.05), (0.20, 0.04)) + old(p, 306));

    // vertebre a spigoli, con le spine alte e sottili come una vela rotta
    for k in 0..15 {
        let t = k as f32 / 14.0;
        let c = ridge(t);
        if p.distance(c) > 3.0 {
            continue;
        }
        let run = (ridge((t + 0.02).min(1.0)) - ridge((t - 0.02).max(0.0))).normalize();
        let up = vec3(0.0, run.z, -run.y);
        o = add(o, mat::BONE, seg(p, c - run * 0.22, c + run * 0.22, up, (0.42, 0.34), (0.34, 0.28)) + worn(p) * 1.8);
        let tall = 0.70 + 1.05 * (t * PI).sin() + 0.55 * h(k, 309);
        let tip = c + up * tall + run * tall * 0.75 + X * 0.10 * h(k, 311);
        o = add(o, mat::PLATE, seg(p, c + up * 0.05, tip, X, (0.32, 0.05), (0.17, 0.05)) + old(p, 313));
        o = add(o, mat::BONE, seg(q, c, c + X * 0.95 - up * 0.10 + run * 0.15, up, (0.20, 0.05), (0.14, 0.04)) + worn(p) * 1.8);
    }
    // la coda: magra, a schegge, con una lama in fondo
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let c = vec3(0.0, 5.15 - 0.65 * t, 4.35 + 2.0 * t);
        let big = 1.0 - 0.55 * t;
        o = add(o, mat::BONE, seg(p, c, c + vec3(0.0, -0.10, 0.30), Y, (0.26 * big, 0.20 * big), (0.26 * big, 0.20 * big)) + worn(p) * 1.8);
        o = add(o, mat::PLATE, seg(p, c, c + vec3(0.0, 0.75, 0.60) * big, X, (0.17 * big + 0.03, 0.04), (0.09, 0.04)) + worn(p));
    }
    let end = vec3(0.0, 4.45, 6.3);
    o = add(o, mat::PLATE, bent(p, end, end + vec3(0.0, 0.10, 0.8), end + vec3(0.0, -0.85, 1.9), X, 0.26, 0.11) + old(p, 315));
    close(o)
}

/// Il fermaglio: niente testa. La spina prosegue, si piega davanti al petto e lo tiene chiuso con due ganci; quando la
/// bestia si apre, il collo si alza.
const NAPE: Vec3 = Vec3::new(0.0, 7.05, -2.9);
fn latch(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    // un gomito vivo, non un arco
    let bones = [vec3(0.0, 7.15, -2.7), vec3(0.0, 7.85, -4.30), vec3(0.0, 6.35, -5.75)];
    let at = |t: f32| if t < 0.5 { bones[0].lerp(bones[1], t * 2.0) } else { bones[1].lerp(bones[2], t * 2.0 - 1.0) };
    let mut o = (mat::AIR, 0.5);
    let list = [
        muscle(at(0.0) + vec3(0.34, -0.05, 0.5), at(0.5) + vec3(0.20, -0.10, 0.0), X, 0.30, 1.0, 8.0),
        muscle(at(0.0) + vec3(0.22, -0.45, 0.2), at(0.62) + vec3(0.12, -0.25, 0.1), X, 0.28, 1.0, 8.0),
        muscle(at(0.45) + vec3(0.20, -0.10, 0.0), at(0.95) + vec3(0.12, 0.0, 0.10), X, 0.22, 1.0, 7.0),
    ];
    o = over(o, flesh(q, 1.9, &list));
    for k in 0..8 {
        let t = 0.03 + 0.13 * k as f32;
        let v = at(t);
        let run = if t < 0.5 { bones[1] - bones[0] } else { bones[2] - bones[1] }.normalize();
        let up = vec3(0.0, -run.z, run.y);
        let big = 1.0 - 0.40 * t;
        o = add(o, mat::BONE, seg(p, v - run * 0.17, v + run * 0.17, up, (0.44 * big, 0.36 * big), (0.36 * big, 0.30 * big)) + worn(p) * 1.8);
        let tall = (1.15 + 0.5 * h(k, 393)) * big;
        o = add(o, mat::PLATE, seg(p, v, v + up * tall - run * tall * 0.75, X, (0.27 * big, 0.05), (0.17, 0.05)) + old(p, 313));
        o = add(o, mat::BONE, seg(q, v, v + X * 0.80 * big - run * 0.40, up, (0.16 * big, 0.04), (0.12, 0.04)) + worn(p) * 1.8);
    }
    // l'ultima vertebra: un'àncora, due falci di lato e un becco in mezzo, che stringono le dita delle due metà
    let e = at(1.0);
    o = add(o, mat::BONE, seg(p, e - Y * 0.30, e + Y * 0.35, Z, (0.50, 0.30), (0.34, 0.26)) + old(p, 395));
    o = add(o, mat::PLATE, bent(q, e, e + vec3(1.05, -0.15, -0.10), e + vec3(0.62, -2.05, 0.15), Z, 0.25, 0.15) + old(p, 397));
    o = add(o, mat::PLATE, seg(p, e, e + vec3(0.0, -1.95, -0.25), X, (0.32, 0.04), (0.14, 0.04)) + old(p, 399));
    close(o)
}

/// Dov'è incernierata una metà del petto, e il verso del cardine: segue il fianco dello scudo.
const HINGE: Vec3 = Vec3::new(1.50, 4.70, -2.72);
const PIN: Vec3 = Vec3::new(0.12, 0.9928, 0.0);
/// Quanto sporge la prua per ogni metro di mezza larghezza.
const PROW: f32 = 1.38;
/// Una metà del petto, chiusa: una fiancata piana, e le due insieme fanno una prua. Sette lame scendono dal cardine alla
/// linea di mezzo, la passano e si incrociano con quelle dell'altra. `side` 1 = destra, 0 = sinistra.
fn door(p: Vec3, side: usize) -> Shape {
    let ahead = FRONT - p.z;
    let w = wide(p.y);
    // distanza dalla fiancata, e quanto si è lontani dalla prua: 0 in mezzo, 1 al cardine
    let out = (p.x + ahead / PROW - w) / 1.36;
    let u = p.x / w.max(0.4);
    let mut o = (mat::AIR, 0.4);
    let step = 0.68;
    let lift = 0.34 * side as f32;
    let row = |k: f32| 2.55 + k * step + lift - 0.50 * (1.0 - u.clamp(-0.6, 1.1));
    let k = ((p.y - row(0.0)) / step).round();
    for j in [-1.0, 0.0, 1.0] {
        let k = k + j;
        if !(0.0..7.0).contains(&k) {
            continue;
        }
        let i = k as i32 + 10 * side as i32;
        let end = -0.55 - 0.30 * h(i, 321);
        let t = ((1.05 - u) / (1.05 - end)).clamp(0.0, 1.0);
        // larga e tagliente: il filo sta fuori
        let (b, c) = (0.235 * (1.0 - t.powi(3)) + 0.03, 0.23 * (1.0 - 0.8 * t) + 0.03);
        let d = ((p.y - row(k)).abs() * 0.80 / b + (out - 0.02).abs() / c - 1.0) * b * c / b.hypot(c);
        let over = ((end - u).max(0.0) + (u - 1.08).max(0.0)) * 1.8;
        let d = if over > 0.0 { d.max(0.0).hypot(over) } else { d };
        o = add(o, mat::BONE, d * 0.9 + old(p, 329) * 0.8 + worn(p) * 1.8);
    }
    // fra le lame: fuori muscolo a fibre oblique, dentro la gola
    let hem = 0.26 + 0.30 * (((p.y - lift) / step).rem_euclid(1.0) - 0.5).abs() + 0.08 * rough(p * 4.0, 327);
    let skin = out + 0.10 + 0.04 * strands(p.y * 1.4 + u * 2.6, u, 16.0);
    let inner = -(out + 0.34) + 0.05 * (p.y * 11.0).cos();
    let ends = (p.y - 7.05).max(1.75 - p.y) * 0.8;
    let web = skin.max(inner).max((hem - u) * 1.6).max((u - 1.04) * 1.6).max(ends);
    let stuff = if out < -0.24 { mat::MAW } else if u < hem + 0.12 { mat::SINEW } else { mat::MUSCLE };
    if web < o.1 {
        o = (if web < 0.0 { stuff } else { o.0 }, web);
    }
    // il cardine: una fila di nocche a spigoli fasciate di tendine
    let (a, b) = (HINGE - PIN * 2.15, HINGE + PIN * 1.25);
    let knob = ((p.y * 1.5).rem_euclid(1.0) - 0.5).abs() * 0.30;
    o = add(o, if knob > 0.07 { mat::BONE } else { mat::SINEW }, seg(p, a, b, Z, (0.22, 0.22), (0.24, 0.24)) - knob + 0.05 + worn(p) * 1.6);
    close(o)
}

/// Dove il polmone è appeso al bronco.
const HILUM: Vec3 = Vec3::new(1.45, 5.7, 0.4);
/// Le cinque coste di fuori: dove stano, e quanto è grande ognuna.
const ROOT: Vec3 = Vec3::new(0.35, 7.1, 0.6);
const STAVES: [(f32, [f32; 1]); 5] = [(-2.05, [0.86]), (-0.70, [1.06]), (0.70, [1.02]), (2.10, [0.86]), (3.35, [0.62])];
/// Un polmone, il destro: una vela tesa sulle coste, non un sacco. Fra una costa e l'altra la membrana rientra, sotto
/// finisce a punte. `full` 0 = vuoto: pende stretto, a pieghe vive. 1 = pieno: spinge contro le coste ed è tutto teso.
fn lung(p: Vec3, full: f32) -> Shape {
    let [big] = along(p.z, &STAVES);
    let top = back(p.z.clamp(-2.6, 3.9));
    // 0 sulla costa, 1 a metà fra due
    let near = {
        let k = STAVES.iter().position(|s| p.z < s.0).unwrap_or(5).clamp(1, 4);
        let t = ((p.z - STAVES[k - 1].0) / (STAVES[k].0 - STAVES[k - 1].0)).clamp(0.0, 1.0);
        1.0 - (2.0 * t - 1.0).abs()
    };
    let pinch = 1.0 - (0.16 - 0.10 * full) * near;
    let reach = big * (0.62 + 0.38 * full) * pinch * 3.25;
    let edge = vec2(reach, top.y - 0.55 - 0.95 * (1.0 - full));
    let hem = vec2(1.55 * big + 0.25 * full, top.y - 3.5 * big - (0.75 - 0.25 * full) * near * big);
    let peak = vec2(0.35, top.y - 0.10);
    let side = |a: bevy::math::Vec2, b: bevy::math::Vec2| {
        let u = (b - a).normalize();
        (vec2(p.x, p.y) - a).dot(vec2(-u.y, u.x))
    };
    // tre facce: sopra, sotto, e quella verso il corpo
    let (over, under) = (side(peak, edge), side(edge, hem));
    let inner = side(hem, vec2(0.45, top.y - 1.6));
    let ends = (-2.45 - p.z).max(p.z - 3.75);
    // davanti sta fuori dalla camera del petto
    let clear = 1.50 * ((-0.3 - p.z) / 0.4).clamp(0.0, 1.0) - p.x;
    let d = over.max(under * 0.9).max(inner).max(ends).max(clear);
    // le pieghe: spigoli che scendono a ventaglio dalla radice della costa, profondi da vuoto, tesi da pieno
    let fan = (p.z * 1.1 + 0.35 * (top.y - p.y) + 0.5 * rough(p * vec3(0.5, 0.3, 0.5), 331)) * 1.6;
    let fold = (fan.rem_euclid(1.0) * 2.0 - 1.0).abs();
    let d = d * 0.9 + (0.34 - 0.24 * full) * fold - (0.10 - 0.04 * full) - 0.02 * rough(p * 7.0, 335);
    let vein = veins(p * 0.62).max(0.7 * veins(p * 1.5));
    let d = d - 0.045 * vein;
    let raw = rough(p * 0.8, 337) + 0.5 * rough(p * 3.0, 338);
    let skin = if vein > 0.35 || fold < 0.10 {
        mat::MUSCLE
    } else if raw > 0.36 {
        mat::FLESH
    } else {
        mat::SAIL
    };
    let mut o = (if d < 0.0 { skin } else { mat::AIR }, d);
    // il bronco che entra, ad anelli
    let stem = cap(p, vec3(0.7, 5.6, 0.1), vec3(1.7, 6.0, 0.4), 0.42, 0.50) - 0.05 * (p.x * 13.0).cos();
    o = add(o, mat::SINEW, stem);
    // le pustole: sul filo, fra due coste, davanti e dietro
    for (k, z) in [0.0f32, 2.72].into_iter().enumerate() {
        let [big] = along(z, &STAVES);
        let c = vec3(big * (0.62 + 0.38 * full) * (0.84 + 0.10 * full) * 3.12, back(z).y - 0.60 - 0.95 * (1.0 - full), z);
        o = fester(o, mat::HEART, boil(p, c, 0.42, 80 + k as u32 * 10));
    }
    close(o)
}
/// La gerla che tiene il polmone: coste a gomito, piatte e affilate. Girano attorno alla spina per lasciarlo gonfiare.
fn basket(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.4);
    let stave = |k: usize| {
        let (z, [big]) = STAVES[k];
        let c = back(z);
        (c + vec3(0.25, 0.0, 0.0), c + vec3(3.45 * big, 0.20 * big - 0.25, 0.25), c + vec3(2.45 * big, -4.4 * big, 0.95))
    };
    for k in 0..STAVES.len() {
        let (a, b, c) = stave(k);
        let w = 0.32 - 0.02 * k as f32;
        let n = vec3(0.6, 0.8, 0.0);
        let m = b.lerp(c, 0.45) + vec3(0.42, 0.0, -0.10);
        let up = b + vec3(0.30, 0.55, 0.35);
        let d = seg(p, a, b, n, (w * 0.8, w), (0.19, 0.17)).min(seg(p, b, m, n, (w, w * 0.8), (0.18, 0.16))).min(seg(p, m, c, n, (w * 0.8, 0.05), (0.16, 0.05))).min(seg(p, b, up, n, (w, 0.05), (0.17, 0.05)));
        o = add(o, mat::BONE, d + old(p, 341 + k as u32));
        o = add(o, mat::BONE, seg(p, a, a + X * 0.55, Y, (0.42, 0.30), (0.32, 0.20)) + old(p, 351));
        if k + 1 < STAVES.len() {
            let (a2, b2, c2) = stave(k + 1);
            // la fune che corre lungo la schiena e le tiene tutte
            o = add(o, mat::SINEW, cap(p, a + X * 0.15, a2 + X * 0.15, 0.16, 0.16) - 0.015 * strands(p.x * 9.0 + p.y * 9.0, p.z, 3.0));
            // tendini molli da una costa all'altra, legati dove piegano
            let m2 = b2.lerp(c2, 0.45) + vec3(0.42, 0.0, -0.10);
            for (f, t, drop) in [(b, b2, 0.45), (m, m2, 0.60)] {
                let low = f.lerp(t, 0.45) - Y * drop - X * 0.15;
                o = add(o, mat::SINEW, cap(p, f, low, 0.11, 0.055).min(cap(p, low, t, 0.055, 0.11)));
            }
        }
    }
    close(o)
}

/// Lunghezze della zampa: braccio e avambraccio. Il piede è a parte, e resta piatto.
const ARM: f32 = 2.15;
const SHIN: f32 = 2.65;
/// Quanto sta alta la caviglia.
const HEEL: f32 = 0.85;
/// Il braccio, dalla spalla in giù lungo `-y`. Il gomito si piega verso `+z`.
fn arm(p: Vec3) -> Shape {
    let l = ARM;
    let mut o = (mat::AIR, 0.5);
    o = add(o, mat::BONE, seg(p, Y * 0.2, -Y * l, X, (0.42, 0.34), (0.32, 0.28)) + old(p, 361));
    let list: [Muscle; 6] = [
        muscle(vec3(0.10, 0.45, 0.05), vec3(0.22, -l * 0.80, 0.0), X, 0.46, 1.1, 10.0),
        muscle(vec3(-0.15, 0.40, 0.0), vec3(-0.20, -l * 0.85, 0.0), -X, 0.40, 1.1, 9.0),
        muscle(vec3(0.0, 0.40, 0.35), vec3(0.0, -l * 0.98, 0.32), Z, 0.42, 1.0, 10.0),
        muscle(vec3(0.0, 0.30, -0.35), vec3(0.05, -l * 0.95, -0.25), -Z, 0.42, 1.0, 10.0),
        muscle(vec3(0.28, 0.20, 0.28), vec3(0.20, -l * 0.92, 0.22), vec3(0.7, 0.0, 0.7), 0.32, 1.1, 9.0),
        muscle(vec3(0.28, 0.30, -0.25), vec3(0.22, -l * 0.85, -0.18), vec3(0.7, 0.0, -0.7), 0.32, 1.1, 9.0),
    ];
    o = over(o, flesh(p, 2.2, &list));
    // il gomito: due condili a spigoli e uno sperone lungo
    let e = vec3(0.0, -l, 0.0);
    o = add(o, mat::BONE, seg(p, e - X * 0.36, e + X * 0.36, Y, (0.30, 0.30), (0.30, 0.30)) + old(p, 363));
    o = add(o, mat::PLATE, seg(p, e + Z * 0.05, e + vec3(0.0, 0.75, 1.30), X, (0.36, 0.04), (0.20, 0.04)) + old(p, 365));
    // sulla spalla tre schegge accavallate che puntano in su e in fuori
    for (y, x, k) in [(0.55, 1.15, 0), (0.05, 1.05, 1), (-0.45, 0.85, 2)] {
        let a = vec3(0.30, y - 0.75, -0.15 + 0.12 * k as f32);
        o = add(o, mat::PLATE, seg(p, a, vec3(x, y + 0.55, 0.40 + 0.10 * k as f32), vec3(1.0, -0.6, 0.0), (0.62, 0.05), (0.15, 0.04)) + old(p, 369 + k));
    }
    close(o)
}
/// L'avambraccio: due lame d'osso scoperte, poca carne sotto il gomito e i tendini che scendono al piede.
fn shin(p: Vec3) -> Shape {
    let l = SHIN;
    let mut o = (mat::AIR, 0.5);
    let saw = 0.05 * (0.4 - ((p.y * 2.3).rem_euclid(1.0) - 0.5).abs()).max(0.0) * 2.0;
    o = add(o, mat::BONE, seg(p, vec3(0.20, 0.1, 0.05), vec3(0.16, -l, -0.02), X, (0.38, 0.24), (0.17, 0.15)) + saw + old(p, 371));
    o = add(o, mat::BONE, seg(p, vec3(-0.22, 0.0, 0.10), vec3(-0.16, -l, 0.05), X, (0.28, 0.20), (0.14, 0.13)) + old(p, 372));
    o = add(o, mat::BONE, seg(p, vec3(-0.42, -l, 0.0), vec3(0.42, -l, 0.0), Y, (0.30, 0.30), (0.24, 0.24)) + old(p, 373));
    let list = [
        muscle(vec3(0.34, 0.15, 0.0), vec3(0.28, -l * 0.52, 0.0), X, 0.28, 1.1, 8.0),
        muscle(vec3(-0.34, 0.15, 0.0), vec3(-0.28, -l * 0.46, 0.0), -X, 0.27, 1.1, 8.0),
        muscle(vec3(0.05, 0.10, -0.24), vec3(0.03, -l * 0.56, -0.22), -Z, 0.28, 1.0, 9.0),
        muscle(vec3(0.0, 0.05, 0.26), vec3(0.0, -l * 0.44, 0.22), Z, 0.28, 1.0, 9.0),
    ];
    o = over(o, flesh(p, 2.0, &list));
    for (x, z) in [(0.08, -0.36), (-0.16, -0.30), (0.0, 0.34)] {
        o = add(o, mat::SINEW, cap(p, vec3(x, -l * 0.42, z * 0.8), vec3(x * 1.4, -l, z), 0.075, 0.060) - 0.012 * strands(p.x * 20.0, p.y, 1.0));
    }
    close(o)
}
/// Il piede: quattro ossa a gomito, tre davanti e uno sperone dietro, che finiscono in punta. Quando risucchia le pianta.
fn foot(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.5);
    o = add(o, mat::BONE, seg(p, Y * 0.12, -Y * 0.42, X, (0.42, 0.30), (0.42, 0.30)) + old(p, 381));
    for (k, a) in [-0.85f32, 0.0, 0.85, 3.05].into_iter().enumerate() {
        let way = vec3(a.sin(), 0.0, -a.cos());
        let l = [1.10, 1.38, 1.10, 0.85][k];
        let d = bent(p, -Y * 0.10, way * l * 0.62 - Y * 0.22, way * l * 1.35 - Y * (HEEL + 0.14), vec3(way.z, 0.0, -way.x), 0.27, 0.19);
        o = add(o, mat::PLATE, d + old(p + k as f32, 383));
        o = add(o, mat::SINEW, cap(p, Y * 0.05, way * l * 0.56 - Y * 0.12, 0.11, 0.06));
    }
    close(o)
}

/// Tronco (0) e fermaglio (12); le due metà del petto; i polmoni vuoti e pieni, destro e sinistro; le due gerle; braccio, avambraccio e piede.
const KINDS: usize = 17;
/// Quanti gradi di pieno ha un polmone, e dove stanno fra i pezzi: a due a due, destro e sinistro.
const FILLS: [usize; 4] = [3, 13, 15, 5];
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
                0 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-2.6, 0.7, -3.8), vec3(2.6, 10.2, 8.6), &trunk),
                1 | 2 => carve(0.12, 2, s, HINGE, vec3(-1.2, 1.2, -6.4), vec3(2.6, 7.6, -2.2), &move |p| door(p, i % 2)),
                3 | 4 => carve(0.14, 2, s, HILUM, vec3(0.2, 2.4, -2.9), vec3(4.7, 8.4, 4.2), &|p| lung(p, 0.0)),
                5 | 6 | 13..17 => {
                    let full = if i < 7 { 1.0 } else { ((i - 13) / 2 + 1) as f32 / 3.0 };
                    carve(0.14, 2, s, HILUM, vec3(0.2, 2.4, -2.9), vec3(4.7, 8.4, 4.2), &move |p| lung(p, full))
                }
                7 | 8 => carve(0.12, 2, s, ROOT, vec3(-0.2, 2.2, -2.8), vec3(5.4, 8.6, 5.0), &basket),
                9 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-0.9, -2.9, -1.0), vec3(1.5, 1.5, 1.7), &arm),
                10 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-0.9, -3.2, -0.9), vec3(0.9, 0.6, 0.9), &shin),
                12 => carve(0.10, 2, 1.0, NAPE, vec3(-1.9, 4.6, -7.3), vec3(1.9, 10.2, -1.8), &latch),
                _ => carve(0.10, 2, 1.0, Vec3::ZERO, vec3(-1.5, -1.2, -1.9), vec3(1.5, 0.8, 1.4), &foot),
            }
        })
    })
}

/// Una zampa: dove si attacca, dove posa il piede da ferma, quanto è grande, da che parte piega.
const LEGS: [(Vec3, Vec3, f32, f32); 2] =
    [(Vec3::new(2.15, 4.45, -1.30), Vec3::new(3.05, 0.0, -1.75), 1.0, 1.0), (Vec3::new(1.70, 3.90, 3.15), Vec3::new(2.45, 0.0, 3.10), 0.72, -1.0)];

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
}
impl World {
    /// Dove sta ogni pezzo: stampo, posto, verso, grandezza.
    fn pose_mantice(&self, at: Vec3, yaw: f32, how: Stance) -> Vec<(usize, Vec3, Quat, f32)> {
        let turn = Quat::from_rotation_y(yaw);
        let floor = self.soil.on(at);
        // risucchiando si abbassa sulle zampe e alza il petto; camminando il peso va da un lato all'altro
        let (w, go) = (how.walk, 1.0 - how.plant);
        let sink = 0.15 + 0.08 * go * (w * TAU * 2.0).cos() - 0.35 * how.plant;
        let lean = turn * Quat::from_rotation_z(0.05 * go * (w * TAU).sin()) * Quat::from_rotation_x(0.15 + 0.06 * how.gape + 0.02 * go * (w * TAU * 2.0).sin());
        let on = |p: Vec3| floor + Y * sink + lean * p;
        let nape = 0.20 * how.gape + 0.03 * go * (w * TAU * 2.0 + 0.6).sin();
        let mut all = vec![(0usize, on(Vec3::ZERO), lean, 1.0f32), (12, on(NAPE), lean * Quat::from_rotation_x(nape), 1.0)];
        for (odd, s) in [(0, 1.0f32), (1, -1.0)] {
            let side = |p: Vec3| p * vec3(s, 1.0, 1.0);
            let open = Quat::from_axis_angle(PIN * vec3(1.0, s, s), -1.95 * how.gape);
            all.push((1 + odd, on(side(HINGE)), lean * open, 1.0));
            let fill = FILLS[(how.full * 3.0).round().clamp(0.0, 3.0) as usize];
            all.push((fill + odd, on(side(HILUM)), lean, 1.0));
            all.push((7 + odd, on(side(ROOT)), lean * Quat::from_rotation_z(s * (0.30 * how.full - 0.22)), 1.0));
            for (n, (hip, rest, big, bend)) in LEGS.into_iter().enumerate() {
                // passo da elefante: una zampa per volta
                let t = (w + 0.25 * n as f32 + 0.5 * odd as f32).rem_euclid(1.0);
                let (z, y) = if t < REST {
                    (STRIDE * (t / REST - 0.5), 0.0)
                } else {
                    let u = (t - REST) / (1.0 - REST);
                    (STRIDE * (0.5 - u * u * (3.0 - 2.0 * u)), 0.85 * (u * PI).sin())
                };
                // per puntarsi sposta le zampe una dopo l'altra: davanti in avanti e in fuori, dietro indietro
                let u = (how.plant * 2.2 - 0.4 * (n * 2 + odd) as f32).clamp(0.0, 1.0);
                let firm = vec3(0.45 * s, 0.0, if n == 0 { -0.75 } else { 0.55 });
                let to = side(rest) + vec3(0.0, y, z).lerp(firm, u) + Y * 0.55 * (u * PI).sin();
                let ground = floor + turn * vec3(to.x, 0.0, to.z);
                let ankle = self.soil.on(ground) + Y * (to.y + HEEL * big);
                let hip = on(side(hip));
                let (a, b) = (ARM * big, SHIN * big);
                let way = ankle - hip;
                let d = way.length().min((a + b) * 0.995);
                let way = way.normalize();
                let out = turn * vec3(0.75 * s, 0.0, bend);
                let out = (out - way * out.dot(way)).normalize();
                let c = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
                let knee = hip + way * a * c + out * a * (1.0 - c * c).sqrt();
                // `-y` lungo l'osso, `+z` dalla parte in cui piega
                let aim = |from: Vec3, to: Vec3| {
                    let up = (from - to).normalize();
                    let z = (out - up * out.dot(up)).normalize();
                    Quat::from_mat3(&Mat3::from_cols(up.cross(z), up, z))
                };
                all.push((9, hip, aim(hip, knee), big));
                all.push((10, knee, aim(knee, ankle), big));
                all.push((11, ankle, turn * Quat::from_rotation_x(-0.5 * to.y) * Quat::from_rotation_y(-0.25 * s), big));
            }
        }
        all
    }
    fn cast_mantice(&mut self, kind: usize, pos: Vec3, rot: Quat, big: f32) -> Body {
        self.ids += 1;
        let mut g = shapes()[kind].clone();
        if big != 1.0 {
            g.origin *= big;
            g.size *= big;
        }
        Body::new(self.ids, g, Pose::from_parts(pos, rot))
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
