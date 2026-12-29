//! Il Mantice: due polmoni enormi portati a spalla da una bestia che cammina piano. I polmoni stanno fuori, ai lati di una
//! gabbia di coste che si allarga quando si riempiono. Davanti non ha bocca: è il petto che si apre in due, come due mani
//! con le dita intrecciate, e dietro c'è la gola che si divide nei due bronchi. Per ora è solo la forma, ferma: si vede
//! nel campione (`--prova campione --mantice`).
//!
//! Tutto è pensato nelle misure della bestia: `y` = 0 è terra, `-z` è avanti, `x` > 0 il suo lato destro.
use super::carnal::{flesh_cut, over, veins};
use super::flayed::strands;
use super::macina::Macina;
use super::model::{add, blend, boil, cap, ell, fester, horn};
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

/// Muscoli di una bestia grande: tanti fasci stretti, solchi profondi, se no da vicino sembra gonfiata.
fn flesh(p: Vec3, s: f32, list: &[Muscle]) -> Shape {
    let mut fine = [muscle(Vec3::ZERO, Y, X, 0.0, 1.0, 1.0); 24];
    for (to, m) in fine.iter_mut().zip(list) {
        *to = Muscle { many: m.many * 1.9, ..*m };
    }
    flesh_cut(p + 0.05 * vec3(rough(p * 1.3, 391), 0.0, rough(p * 1.3, 392)), s, &fine[..list.len()], 2.3)
}
fn hollow(o: Shape, hole: f32) -> Shape {
    if -hole > o.1 { (if hole > 0.0 && o.1 < 0.0 { o.0 } else { mat::AIR }, o.1.max(-hole)) } else { o }
}
fn close(o: Shape) -> Shape {
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}
/// Osso di una bestia così grande: solchi lunghi e sbeccature, oltre ai graffi.
fn old(p: Vec3, s: u32) -> f32 {
    0.05 * rough(p * 2.6, s) + 0.05 * (0.5 - rough(p * vec3(5.0, 1.6, 5.0), s + 1).abs() * 8.0).max(0.0) + worn(p) * 1.8
}

/// La spina, dal collo alla coda.
fn ridge(t: f32) -> Vec3 {
    let (a, b, c) = (vec3(0.0, 7.15, -3.2), vec3(0.0, 8.2, 0.2), vec3(0.0, 5.3, 4.3));
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}
/// Il centro della bocca che si apre nel petto.
const MOUTH: Vec3 = Vec3::new(0.0, 4.65, -2.75);
/// Mezza larghezza e mezza altezza della bocca.
const GATE: (f32, f32) = (1.70, 2.25);

/// Il tronco: schiena, ventre, spalle, anche, la camera dietro il petto coi due bronchi, il teschio che la sormonta.
fn trunk(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let core = blend(ell(p, vec3(0.0, 4.95, -0.3), vec3(1.55, 1.90, 3.1)), ell(p, vec3(0.0, 4.5, 2.9), vec3(1.15, 1.15, 1.5)), 0.5);
    let barrel = ell(p, vec3(0.0, 4.65, -1.7), vec3(1.95, 2.55, 1.9)).max(-2.80 - p.z);
    let core = blend(core.max(-2.80 - p.z), barrel, 0.3);
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let mut list = [muscle(Vec3::ZERO, Y, X, 0.0, 1.0, 1.0); 24];
    let fixed = [
        // i lunghi del dorso
        muscle(vec3(0.42, 7.0, -2.9), vec3(0.42, 5.5, 3.8), Y, 0.50, 1.2, 9.0),
        muscle(vec3(0.95, 6.5, -2.6), vec3(0.85, 5.0, 3.7), vec3(0.7, 0.7, 0.0), 0.50, 1.2, 9.0),
        // il ventre
        muscle(vec3(0.34, 2.55, -2.2), vec3(0.34, 3.40, 3.6), -Y, 0.44, 1.3, 9.0),
        muscle(vec3(0.95, 2.85, -2.2), vec3(0.85, 3.60, 3.4), vec3(0.5, -1.0, 0.0), 0.42, 1.3, 9.0),
        // spalla e petto, verso la zampa davanti
        muscle(vec3(0.70, 6.6, -1.9), vec3(2.10, 4.55, -1.35), X, 0.60, 1.2, 10.0),
        muscle(vec3(0.90, 6.2, -0.4), vec3(2.10, 4.50, -1.25), X, 0.55, 1.2, 10.0),
        muscle(vec3(1.00, 2.9, -1.9), vec3(2.10, 4.20, -1.35), vec3(0.6, -0.8, 0.0), 0.50, 1.2, 9.0),
        muscle(vec3(1.00, 3.1, 0.3), vec3(2.05, 4.25, -1.20), vec3(0.8, -0.6, 0.0), 0.46, 1.2, 9.0),
        // anca
        muscle(vec3(0.60, 5.7, 2.2), vec3(1.65, 3.95, 3.15), X, 0.55, 1.2, 10.0),
        muscle(vec3(0.50, 5.2, 4.0), vec3(1.65, 3.95, 3.25), vec3(0.6, 0.0, 1.0), 0.50, 1.2, 9.0),
        muscle(vec3(0.70, 3.4, 1.7), vec3(1.65, 3.75, 3.10), vec3(0.6, -0.8, 0.0), 0.46, 1.2, 9.0),
        // la coda
        muscle(vec3(0.24, 5.0, 3.6), vec3(0.10, 3.75, 5.9), Y, 0.36, 1.1, 7.0),
        muscle(vec3(0.24, 4.3, 3.6), vec3(0.08, 3.60, 5.7), -Y, 0.34, 1.1, 7.0),
        // il collo che regge il teschio
        muscle(vec3(0.36, 7.1, -1.8), vec3(0.26, 7.15, -3.9), Y, 0.34, 1.1, 8.0),
        muscle(vec3(0.80, 6.5, -2.0), vec3(0.36, 6.85, -3.9), X, 0.32, 1.1, 8.0),
    ];
    list[..fixed.len()].copy_from_slice(&fixed);
    // il fianco: fasce oblique fra una costa e l'altra
    for k in 0..8 {
        let z = -2.0 + 0.72 * k as f32;
        let w = 1.0 - 0.05 * k as f32;
        list[fixed.len() + k] = muscle(vec3(1.35 * w, 6.2 - 0.14 * k as f32, z), vec3(1.25 * w, 3.1 + 0.06 * k as f32, z + 0.55), X, 0.44, 1.3, 9.0);
    }
    o = over(o, flesh(q, 2.4, &list));
    o.1 = o.1.max(-3.95 - p.z);

    // la camera dietro il petto: rossa, ad anelli come una trachea, coi due bronchi in fondo
    let v = p - MOUTH;
    let ring = 0.07 * (p.z * 8.5).cos();
    let hole = ell(p, vec3(0.0, 4.65, -3.6), vec3(1.42, 2.0, 2.7)) + ring;
    let pipe = |r: f32| cap(q, vec3(0.42, 4.75, -1.5), vec3(1.6, 5.5, 0.3), r, r * 0.8) + 0.05 * (q.x * 12.0).cos();
    let air = hole.min(pipe(0.52));
    o = hollow(o, air);
    if o.1 < 0.0 && air < 0.22 {
        o.0 = if ring < -0.045 && hole < pipe(0.52) { mat::SINEW } else { mat::MAW };
    }
    // lo sperone d'osso dove la gola si divide
    o = add(o, mat::BONE, horn(p, vec3(0.0, 3.5, -1.1), vec3(0.0, 4.6, -1.75), vec3(0.0, 6.0, -1.0), 0.17) + old(p, 301));
    // denti rivolti in dentro: ciò che entra non torna indietro
    let a = v.x.atan2(v.y);
    for (n, z, l, s) in [(14.0f32, -2.35, 0.62, 0.0f32), (12.0, -1.95, 0.50, 0.5)] {
        let k = (a / TAU * n - s).round() + s;
        for j in [-1.0, 0.0, 1.0] {
            let b = (k + j) * TAU / n;
            let way = vec3(b.sin(), b.cos(), 0.0);
            let c = vec3(0.0, 4.65, z) + way * vec3(1.32, 1.86, 0.0);
            let l = l * (1.0 + 0.5 * h((k + j).rem_euclid(n) as i32, 303));
            o = add(o, mat::BONE, horn(p, c, c - way * l * 0.6, c - way * l * 0.9 + Z * l * 0.7, 0.10) + worn(p));
        }
    }
    // il telaio: un cerchio d'osso attorno alla bocca, a cui sono incernierate le due metà del petto
    let e = vec2(v.x / GATE.0, v.y / GATE.1).length();
    let round = (e - 1.0) * vec2(v.x, v.y).length() / e.max(0.05);
    let knot = 0.05 * (a * 14.0).cos();
    let frame = vec2(round, (p.z + 2.72) * 0.9).length() - 0.24 - knot;
    o = add(o, mat::BONE, frame + old(p, 305));

    // vertebre, con le spine alte sulla gobba
    for k in 0..13 {
        let t = k as f32 / 12.0;
        let c = ridge(t);
        if p.distance(c) > 2.2 {
            continue;
        }
        let along = (ridge((t + 0.02).min(1.0)) - ridge((t - 0.02).max(0.0))).normalize();
        let up = vec3(0.0, along.z, -along.y);
        let body = ell(p, c - up * 0.08, vec3(0.34, 0.30, 0.27));
        o = add(o, mat::BONE, body + 0.03 * rough(p * 5.0, 307) + worn(p) * 1.8);
        let tall = 0.55 + 0.75 * (t * PI).sin() + 0.25 * h(k, 309);
        let tip = c + up * tall + along * tall * 0.55 + X * 0.12 * h(k, 311);
        let flat = vec3((p.x - c.x) * 1.35 + c.x, p.y, p.z);
        o = add(o, mat::PLATE, horn(flat, c + up * 0.05, c + up * tall * 0.65, tip, 0.23) + old(p, 313));
        // il processo di lato, da cui parte la costa
        o = add(o, mat::BONE, horn(q, c + X * 0.15, c + X * 0.45 + up * 0.05, c + X * 0.75 - up * 0.10, 0.17) + worn(p) * 1.8);
    }
    // la coda: vertebre che si assottigliano, una punta
    for k in 0..6 {
        let t = k as f32 / 5.0;
        let c = vec3(0.0, 5.05 - 1.35 * t, 4.35 + 1.75 * t);
        o = add(o, mat::BONE, ell(p, c + Y * 0.20 * (1.0 - t), vec3(0.24, 0.26, 0.20) * (1.0 - 0.45 * t)) + worn(p) * 1.8);
        o = add(o, mat::PLATE, horn(p, c + Y * 0.2, c + vec3(0.0, 0.5, 0.15) * (1.2 - t), c + vec3(0.0, 0.65, 0.50) * (1.2 - t), 0.13) + worn(p));
    }
    o = add(o, mat::BONE, horn(p, vec3(0.0, 3.8, 5.7), vec3(0.0, 3.4, 6.5), vec3(0.0, 3.7, 7.2), 0.20) + old(p, 315));

    close(o)
}

/// Il fermaglio: niente testa. La spina prosegue, si piega davanti al petto e lo tiene chiuso con due ganci; quando la
/// bestia si apre, il collo si alza.
const NAPE: Vec3 = Vec3::new(0.0, 7.05, -2.9);
fn latch(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let (a, b, c) = (vec3(0.0, 7.15, -2.7), vec3(0.0, 8.0, -5.1), vec3(0.0, 5.75, -5.45));
    let at = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
    let mut o = (mat::AIR, 0.5);
    let list = [
        muscle(at(0.0) + vec3(0.30, 0.10, 0.4), at(0.42) + vec3(0.24, 0.12, 0.0), Y, 0.27, 1.1, 8.0),
        muscle(at(0.0) + vec3(0.48, -0.20, 0.3), at(0.55) + vec3(0.28, 0.0, 0.1), X, 0.27, 1.1, 8.0),
        muscle(at(0.30) + vec3(0.26, 0.10, 0.0), at(0.86) + vec3(0.18, 0.05, -0.05), vec3(0.4, 0.5, -0.7), 0.20, 1.1, 7.0),
        muscle(at(0.05) + vec3(0.16, -0.40, 0.2), at(0.70) + vec3(0.12, -0.10, 0.22), -Y, 0.22, 1.1, 8.0),
    ];
    o = over(o, flesh(q, 1.9, &list));
    for k in 0..8 {
        let t = 0.04 + 0.12 * k as f32;
        let v = at(t);
        let along = (at((t + 0.03).min(1.0)) - at(t - 0.03)).normalize();
        let up = vec3(0.0, -along.z, along.y);
        let big = 1.0 - 0.45 * t;
        o = add(o, mat::BONE, ell(p, v + up * 0.12, vec3(0.42, 0.34, 0.27) * big) + 0.03 * rough(p * 5.0, 307) + worn(p) * 1.8);
        let tall = (0.75 + 0.3 * h(k, 393)) * big;
        o = add(o, mat::PLATE, horn(p, v + up * 0.15, v + up * tall * 0.8 - along * 0.05, v + up * tall * 1.1 - along * tall * 0.6, 0.18 * big) + old(p, 313));
        o = add(o, mat::BONE, horn(q, v + X * 0.12, v + X * 0.45 * big + up * 0.1, v + X * 0.62 * big - along * 0.3 + up * 0.05, 0.13 * big) + worn(p) * 1.8);
    }
    // l'ultima vertebra: un'àncora con due ganci che stringono le dita delle due metà
    let e = at(1.0);
    o = add(o, mat::BONE, ell(p, e, vec3(0.40, 0.36, 0.26)) + old(p, 395));
    o = add(o, mat::PLATE, horn(q, e + vec3(0.18, 0.0, 0.0), e + vec3(1.25, -0.10, -0.25), e + vec3(0.72, -1.25, 0.12), 0.22) + old(p, 397));
    o = add(o, mat::PLATE, horn(p, e, e + vec3(0.0, -0.75, -0.30), e + vec3(0.0, -1.45, 0.20), 0.17) + old(p, 399));
    close(o)
}

/// Dov'è incernierata una metà del petto.
const HINGE: Vec3 = Vec3::new(1.72, 4.65, -2.72);
/// Una metà del petto, chiusa: sette coste che girano davanti e finiscono in dita, oltre la metà; fra l'una e l'altra i
/// muscoli che la chiudono. `side` 1 = destra, 0 = sinistra: le dita dell'una stanno fra quelle dell'altra.
fn door(p: Vec3, side: usize) -> Shape {
    let v = p - MOUTH;
    let r = vec3(1.92, 2.40, 2.35);
    let e = (v / r).length().max(0.05);
    let out = (e - 1.0) * v.length() / e;
    // 0 sulla linea di mezzo, 1 al cardine
    let f = v.x.atan2(-v.z * r.x / r.z);
    let u = f / (PI * 0.5);
    let mut o = (mat::AIR, 0.4);
    let tall = (1.0 - (v.y / r.y).powi(2)).max(0.0).sqrt();
    // le coste
    let step = 0.66;
    let lift = 0.33 * side as f32 - 0.18;
    let row = |k: f32| k * step + lift - 0.95 * (1.0 - u.clamp(-0.4, 1.0)).powf(1.4) + 0.30;
    let k = ((v.y - row(0.0)) / step).round().clamp(-3.0, 3.0);
    for j in [-1.0, 0.0, 1.0] {
        let k = k + j;
        if k.abs() > 3.0 {
            continue;
        }
        let i = k as i32 + 10 * side as i32;
        let end = -0.30 - 0.14 * h(i, 321);
        let t = ((1.05 - u) / (1.05 - end)).clamp(0.0, 1.0);
        let thick = 0.165 * (1.0 - t.powi(3)).max(0.0).powf(0.6) + 0.05 * (1.0 - t).powi(4) + 0.03 + 0.03 * h(i, 329);
        // la punta si stacca dal guscio e si piega in dentro
        let bow = out - 0.06 + 0.30 * (0.35 - u).max(0.0).powi(2);
        let over = (end - u).max(0.0) * 2.4 + (u - 1.10).max(0.0) * 1.7;
        let d = vec2(vec2((v.y - row(k)) * 0.86, bow).length(), over).length() - thick;
        let notch = 0.04 * (0.5 - rough(vec3(u * 7.0, k * 3.0, 0.5), 323).abs() * 7.0).max(0.0);
        o = add(o, mat::BONE, d * 0.85 + notch + worn(p) * 1.8);
    }
    // fra le coste: fuori muscolo a fibre oblique, dentro la gola
    let hem = 0.30 + 0.16 * rough(vec3(v.y * 2.2, side as f32 * 5.0, 0.0), 325) + 0.05 * rough(p * 6.0, 327);
    let skin = out + 0.09 + 0.045 * strands(v.y * 1.4 + u * 2.6, u, 16.0) + 0.05 * rough(p * 1.8, 330) + 0.06 * (0.6 - tall);
    let inner = -(out + 0.34) + 0.05 * (v.y * 11.0).cos();
    let web = skin.max(inner).max((hem - u) * 1.6).max((u - 1.06) * 1.6);
    let stuff = if out < -0.24 { mat::MAW } else if u < hem + 0.12 { mat::SINEW } else { mat::MUSCLE };
    if web < o.1 {
        o = (if web < 0.0 { stuff } else { o.0 }, web);
    }
    // corde tese dal margine alle dita
    for j in -4..=4 {
        let y = (j as f32 + 0.5) * step + lift - 0.25;
        let cord = vec2((v.y - y - 0.5 * (u - 0.3)) * 0.9, out + 0.08).length() - 0.055 - 0.05 * (u - 0.2).abs();
        o = add(o, mat::SINEW, cord.max((0.02 - u) * 1.6).max((u - 0.55) * 1.6));
    }
    // il cardine: nocche d'osso fasciate di tendine
    let post = vec2(v.x - r.x + 0.10, v.z - 0.02).length() - 0.24 - 0.07 * (v.y * 9.5).cos();
    let post = post.max(v.y.abs() - 1.75);
    o = add(o, if (v.y * 9.5).cos() > 0.0 { mat::BONE } else { mat::SINEW }, post + worn(p) * 1.6);
    close(o)
}

/// Dove il polmone è appeso al bronco.
const HILUM: Vec3 = Vec3::new(1.45, 5.7, 0.4);
/// Un polmone, il destro. `full` 0 = svuotato: floscio, a pieghe come un soffietto. 1 = pieno: teso, lucido, i lobi che
/// escono fra le coste.
fn lung(p: Vec3, full: f32) -> Shape {
    let puff = 0.74 + 0.42 * full;
    let sag = -0.45 * (1.0 - full);
    let lobes = [
        (vec3(2.15, 6.35, -0.95), vec3(1.10, 1.45, 1.25), 0.0f32),
        (vec3(2.35, 6.30, 0.85), vec3(1.25, 1.70, 1.35), 2.0),
        (vec3(2.05, 5.35, 2.65), vec3(1.05, 1.40, 1.35), 4.0),
    ];
    let mut d = 9.0;
    let mut who = 0.0;
    for (c, r, s) in lobes {
        let c = c + vec3(0.28 * full, sag + 0.10 * full, 0.0);
        let r = r * vec3(puff, 0.90 + 0.20 * full, 0.90 + 0.18 * full);
        // più largo in basso, come un sacco appeso
        let low = ((c.y - p.y) / r.y).clamp(-1.0, 1.0);
        let r = r * vec3(1.0 + 0.16 * low * (1.0 - full), 1.0, 1.0 + 0.10 * low);
        // la distanza vera, all'incirca: gli ellissoidi del modello la danno troppo corta
        let v = (p - c) / r;
        let e = v.length().max(0.05);
        let l = (e - 1.0) * (p - c).length() / e;
        // le pieghe: giri orizzontali che si accavallano, larghi da vuoto, appena segnati da pieno
        let wave = p.y * 1.75 + s + 1.5 * rough(p * vec3(0.7, 0.35, 0.7) + s, 331) + 0.22 * (v.z * 2.6 + s).cos() + 0.25 * rough(p * 2.2, 332);
        let fold = (wave.rem_euclid(1.0) * 2.0 - 1.0).abs();
        let l = l + (0.40 * (1.0 - full) + 0.05 * full) * (1.0 - fold).powf(1.4);
        // gli alveoli: bolle fitte sotto la membrana
        let l = l - (0.05 + 0.07 * full) * (0.25 - rough(p * 2.9 + s, 333).abs()).max(0.0) * 2.0 - 0.03 * rough(p * 7.0, 335);
        if l < d {
            who = s;
        }
        d = blend(d, l, 0.10);
    }
    // le vene: grosse in alto, dove entra il bronco, poi sempre più fini
    let vein = veins(p * 0.62 + who).max(0.7 * veins(p * 1.5 + who));
    let d = d - 0.050 * vein;
    let raw = rough(p * 0.8 + who, 337) + 0.5 * rough(p * 3.0, 338);
    let skin = if vein > 0.35 {
        mat::MUSCLE
    } else if raw > 0.36 {
        mat::FLESH
    } else {
        mat::SAIL
    };
    let mut o = (if d < 0.0 { skin } else { mat::AIR }, d);
    // il bronco che entra, ad anelli
    let stem = cap(p, vec3(1.15, 5.45, 0.2), vec3(2.0, 6.0, 0.5), 0.55, 0.62) - 0.05 * (p.x * 13.0).cos();
    o = add(o, mat::SINEW, stem);
    // le pustole: in alto fra due coste, e in basso dietro
    let at = [vec3(2.45 + 0.42 * full, 7.35 + 0.42 * full + sag, -0.30), vec3(2.95 + 0.52 * full, 5.45 + 0.05 * full + sag, 2.70)];
    for (k, c) in at.into_iter().enumerate() {
        o = fester(o, mat::HEART, boil(p, c, 0.46, 80 + k as u32 * 10));
    }
    close(o)
}
/// Le coste di fuori, la gerla che tiene il polmone: girano attorno alla spina per lasciarlo gonfiare.
const ROOT: Vec3 = Vec3::new(0.35, 7.1, 0.6);
const STAVES: [(f32, f32); 5] = [(0.10, 0.90), (0.29, 1.02), (0.48, 1.05), (0.67, 0.97), (0.86, 0.80)];
fn basket(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.4);
    let stave = |k: usize| {
        let (t, big) = STAVES[k];
        let c = ridge(t);
        let a = c + vec3(0.35, -0.05, 0.0);
        let b = c + vec3(5.7 * big, 1.05 * big, 0.35);
        let e = c + vec3(3.45 * big, -3.9 * big, 0.75);
        (a, b, e)
    };
    for k in 0..STAVES.len() {
        let (a, b, c) = stave(k);
        // una lama: larga in lungo, sottile di taglio
        let flat = vec3(p.x, p.y, a.z + (p.z - a.z) * 0.78);
        let (b2, c2) = (vec3(b.x, b.y, a.z + (b.z - a.z) * 0.78), vec3(c.x, c.y, a.z + (c.z - a.z) * 0.78));
        o = add(o, mat::BONE, horn(flat, a, b2, c2, 0.27) + old(p, 341 + k as u32));
        // la testa della costa, legata alla vertebra
        o = add(o, mat::BONE, ell(p, a + X * 0.12, vec3(0.34, 0.30, 0.30)) + old(p, 351));
        // corde da una costa all'altra: è una gerla, non dei denti
        if k + 1 < STAVES.len() {
            let (a2, b2, c2) = stave(k + 1);
            // la fune che corre lungo la schiena e le tiene tutte
            o = add(o, mat::SINEW, cap(p, a + X * 0.15, a2 + X * 0.15, 0.17, 0.17) - 0.015 * strands(p.x * 9.0 + p.y * 9.0, p.z, 3.0));
            let on = |a: Vec3, b: Vec3, c: Vec3, t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
            for t in [0.30f32, 0.74] {
                let (m, n) = (on(a, b, c, t), on(a2, b2, c2, t + 0.05));
                let low = (m + n) * 0.5 - Y * 0.16;
                let d = cap(p, m, low, 0.14, 0.085).min(cap(p, low, n, 0.085, 0.14));
                o = add(o, mat::SINEW, d - 0.012 * strands(p.y * 9.0, p.z, 2.0));
                // attorno alla costa la corda fa un nodo
                o = add(o, mat::SINEW, ell(p, m, vec3(0.30, 0.17, 0.30)) - 0.02 * (p.y * 40.0).sin());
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
    let bone = cap(p, Vec3::ZERO, -Y * l, 0.30, 0.30);
    o = add(o, mat::BONE, bone + old(p, 361));
    o = add(o, mat::BONE, ell(p, vec3(0.0, -l, 0.0), vec3(0.52, 0.40, 0.42)) + old(p, 363));
    let list: [Muscle; 9] = [
        muscle(vec3(0.10, 0.45, 0.05), vec3(0.20, -l * 0.62, -0.05), X, 0.49, 1.1, 10.0),
        muscle(vec3(-0.15, 0.40, 0.0), vec3(-0.18, -l * 0.80, 0.0), -X, 0.40, 1.1, 9.0),
        muscle(vec3(0.0, 0.40, 0.35), vec3(0.0, -l * 1.00, 0.36), Z, 0.47, 1.0, 10.0),
        muscle(vec3(0.25, 0.20, 0.30), vec3(0.24, -l * 0.95, 0.25), vec3(0.7, 0.0, 0.7), 0.37, 1.1, 9.0),
        muscle(vec3(0.0, 0.30, -0.35), vec3(0.08, -l * 0.98, -0.28), -Z, 0.45, 1.0, 10.0),
        muscle(vec3(-0.22, 0.20, -0.25), vec3(-0.18, -l * 0.95, -0.22), vec3(-0.7, 0.0, -0.7), 0.35, 1.1, 9.0),
        muscle(vec3(0.30, 0.30, -0.25), vec3(0.28, -l * 0.85, -0.18), vec3(0.7, 0.0, -0.7), 0.35, 1.1, 9.0),
        muscle(vec3(-0.25, 0.15, 0.25), vec3(-0.20, -l * 0.90, 0.22), vec3(-0.7, 0.0, 0.7), 0.35, 1.1, 9.0),
        muscle(vec3(0.0, 0.55, 0.0), vec3(0.0, -l * 0.40, 0.0), X, 0.47, 1.0, 9.0),
    ];
    o = over(o, flesh(p, 2.2, &list));
    // la punta del gomito, uno sperone che esce dalla carne
    let e = vec3(0.0, -l + 0.02, 0.28);
    o = add(o, mat::PLATE, horn(p, e, e + vec3(0.0, 0.10, 0.45), e + vec3(0.0, 0.55, 0.80), 0.28) + old(p, 365));
    // e una piastra saldata sulla spalla
    let v = p - vec3(0.36, 0.05, 0.0);
    let cup = ell(p, vec3(0.30, 0.0, 0.0), vec3(0.62, 0.95, 0.80));
    let scale = 0.05 * (1.0 - (v.y * 2.4 + 0.5 * rough(p * 2.0, 367)).rem_euclid(1.0)).powi(2);
    let hem = v.y * -1.0 - 0.52 - 0.14 * (v.z * 7.0).cos();
    o = add(o, mat::PLATE, (cup.abs() - 0.09 - scale).max(0.10 - v.x).max(hem) + old(p, 369));
    close(o)
}
/// L'avambraccio: due ossa scoperte in basso, coi muscoli raccolti sotto il gomito e i tendini che scendono al piede.
fn shin(p: Vec3) -> Shape {
    let l = SHIN;
    let mut o = (mat::AIR, 0.5);
    for (s, r) in [(1.0, 0.23), (-1.0, 0.19)] {
        let t = (-p.y / l).clamp(0.0, 1.0);
        let end = (2.0 * t - 1.0).abs().powi(4) * 0.10;
        let d = cap(p, vec3(0.20 * s, 0.0, 0.05 * s), vec3(0.24 * s, -l, -0.03 * s), r, r) - end;
        o = add(o, mat::BONE, d + old(p + s, 371));
    }
    o = add(o, mat::BONE, ell(p, vec3(0.0, -l, 0.0), vec3(0.50, 0.28, 0.40)) + old(p, 373));
    let list = [
        muscle(vec3(0.34, 0.15, 0.0), vec3(0.30, -l * 0.50, 0.0), X, 0.36, 1.1, 8.0),
        muscle(vec3(-0.34, 0.15, 0.0), vec3(-0.30, -l * 0.46, 0.0), -X, 0.34, 1.1, 8.0),
        muscle(vec3(0.10, 0.10, -0.24), vec3(0.06, -l * 0.56, -0.20), -Z, 0.36, 1.0, 9.0),
        muscle(vec3(0.0, 0.05, 0.26), vec3(0.0, -l * 0.44, 0.20), Z, 0.36, 1.0, 9.0),
        muscle(vec3(0.24, 0.10, 0.20), vec3(0.18, -l * 0.46, 0.14), vec3(0.7, 0.0, 0.7), 0.34, 1.1, 7.0),
        muscle(vec3(-0.22, 0.10, -0.18), vec3(-0.14, -l * 0.50, -0.14), vec3(-0.7, 0.0, -0.7), 0.34, 1.1, 7.0),
    ];
    o = over(o, flesh(p, 2.0, &list));
    for (x, z) in [(0.08, -0.34), (-0.16, -0.28), (0.0, 0.32)] {
        o = add(o, mat::SINEW, cap(p, vec3(x, -l * 0.42, z * 0.9), vec3(x * 1.4, -l, z), 0.085, 0.065) - 0.012 * strands(p.x * 20.0, p.y, 1.0));
    }
    close(o)
}
/// Il piede: cinque ossa a punta aperte a raggiera, quattro davanti e uno sperone dietro. Quando risucchia le pianta.
fn foot(p: Vec3) -> Shape {
    let mut o = (mat::AIR, 0.5);
    let pad = ell(p, vec3(0.0, -0.30, 0.0), vec3(0.46, 0.44, 0.46)) - 0.035 * strands(p.x.atan2(p.z), p.y, 13.0);
    o = add(o, mat::SINEW, pad + 0.05 * rough(p * 4.0, 381));
    for (k, a) in [-1.15f32, -0.42, 0.30, 1.05, 3.05].into_iter().enumerate() {
        let way = vec3(a.sin(), 0.0, -a.cos());
        let l = [1.05, 1.25, 1.28, 1.08, 0.85][k];
        let from = vec3(0.0, -0.12, 0.0) + way * 0.20;
        let mid = way * l * 0.80 + Y * 0.12;
        let tip = way * l * 1.08 - Y * (HEEL + 0.14);
        o = add(o, mat::PLATE, horn(p, from, mid, tip, 0.31) + 0.025 * (p.distance(tip) * 15.0).sin() + old(p + k as f32, 383));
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
                0 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-2.9, 2.0, -5.8), vec3(2.9, 9.8, 7.4), &trunk),
                1 | 2 => carve(0.12, 2, s, HINGE, vec3(-0.9, 2.0, -5.5), vec3(2.4, 7.4, -2.2), &move |p| door(p, i % 2)),
                3 | 4 => carve(0.14, 2, s, HILUM, vec3(0.4, 3.2, -2.9), vec3(4.6, 8.8, 4.8), &|p| lung(p, 0.0)),
                5 | 6 | 13..17 => {
                    let full = if i < 7 { 1.0 } else { ((i - 13) / 2 + 1) as f32 / 3.0 };
                    carve(0.14, 2, s, HILUM, vec3(0.4, 3.2, -2.9), vec3(4.6, 8.8, 4.8), &move |p| lung(p, full))
                }
                7 | 8 => carve(0.12, 2, s, ROOT, vec3(-0.2, 2.6, -3.0), vec3(5.4, 9.0, 5.6), &basket),
                9 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-0.9, -3.0, -1.1), vec3(1.3, 1.2, 1.5), &arm),
                10 => carve(0.12, 2, 1.0, Vec3::ZERO, vec3(-0.9, -3.2, -0.9), vec3(0.9, 0.6, 0.9), &shin),
                12 => carve(0.10, 2, 1.0, NAPE, vec3(-1.5, 3.9, -6.6), vec3(1.5, 9.2, -1.8), &latch),
                _ => carve(0.10, 2, 1.0, Vec3::ZERO, vec3(-1.5, -1.1, -1.6), vec3(1.5, 0.5, 1.2), &foot),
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
        let nape = 0.55 * how.gape + 0.03 * go * (w * TAU * 2.0 + 0.6).sin();
        let mut all = vec![(0usize, on(Vec3::ZERO), lean, 1.0f32), (12, on(NAPE), lean * Quat::from_rotation_x(nape), 1.0)];
        for (odd, s) in [(0, 1.0f32), (1, -1.0)] {
            let side = |p: Vec3| p * vec3(s, 1.0, 1.0);
            let open = Quat::from_rotation_y(-s * 1.45 * how.gape) * Quat::from_rotation_z(s * 0.16 * how.gape);
            all.push((1 + odd, on(side(HINGE)), lean * open, 1.0));
            let fill = FILLS[(how.full * 3.0).round().clamp(0.0, 3.0) as usize];
            all.push((fill + odd, on(side(HILUM)), lean, 1.0));
            all.push((7 + odd, on(side(ROOT)), lean * Quat::from_rotation_z(s * (0.16 * how.full - 0.03)), 1.0));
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
                let out = turn * vec3(0.35 * s, 0.0, bend);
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
