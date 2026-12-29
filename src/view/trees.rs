//! Gli alberi con rami, foglie e aghi veri. Le masse sono quelle dei cubetti di `flora.rs`, che restano a rompersi;
//! questa è la veste (vedi `dress.rs`). Allontanandosi: meno foglie e più grandi, poi via i rametti e i rami secondi, e
//! la massa resta la stessa.
use super::real::{Dice, LEAFY, Work};
use crate::sim::flora::{Canopy, Kind};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// L'angolo che non si ripete mai: mette le cose tutt'attorno senza file.
const TURN: f32 = 2.39996;

pub fn has(k: Kind) -> bool {
    use Kind::*;
    matches!(k, Oak | Olive | Beech | Rust | Elder | Fir | Cypress | Poplar | Bush | Hedge)
}
pub fn tree(k: Kind, s: u32, less: usize) -> Mesh {
    let mut w = Work::at(less);
    match k {
        Kind::Fir => fir(&mut w, k.tall(s), s, less),
        Kind::Cypress | Kind::Poplar => spindle(&mut w, k, k.tall(s), s, less),
        Kind::Bush => bush(&mut w, vec3(1.15, 1.0, 1.05), s, less),
        Kind::Hedge => bush(&mut w, vec3(1.45, 1.25, 0.62), s + 5, less),
        _ => broad(&mut w, k, s, less),
    }
    w.done()
}
/// Le foglie di una specie: quanto lunghe, quanto larghe, il contorno, quanti rametti per metro quadro, di che verdi.
struct Leaf {
    long: f32,
    wide: f32,
    /// Vedi `Work::blade`.
    cut: [(f32, f32); 2],
    many: f32,
    /// Foglie per rametto, e quanto è lungo il rametto.
    tuft: usize,
    twig: f32,
    tones: (u8, u8),
    /// Sotto questa soglia nella chioma c'è un buco.
    hole: f32,
}
const OVAL: [(f32, f32); 2] = [(0.28, 0.85), (0.66, 0.78)];
fn leaf(k: Kind) -> Leaf {
    // la quercia si allarga verso la punta
    let plain = Leaf { long: 0.135, wide: 0.34, cut: [(0.34, 0.62), (0.74, 1.0)], many: 140.0, tuft: 14, twig: 0.42, tones: (mat::LEAF, mat::LEAF_B), hole: 0.13 };
    match k {
        Kind::Olive => Leaf { long: 0.105, wide: 0.17, cut: OVAL, many: 520.0, tuft: 14, twig: 0.34, tones: (mat::LEAF_B, mat::LEAF), hole: 0.15 },
        Kind::Beech => Leaf { long: 0.125, wide: 0.36, cut: OVAL, many: 145.0, tuft: 14, twig: 0.48, ..plain },
        Kind::Rust => Leaf { long: 0.135, wide: 0.36, cut: OVAL, many: 135.0, tuft: 13, twig: 0.46, tones: (mat::LEAF_C, mat::LEAF_C), hole: 0.20 },
        Kind::Elder => Leaf { long: 0.21, many: 54.0, tuft: 15, twig: 0.66, ..plain },
        _ => plain,
    }
}

/// Alberi a chioma tonda: tronco, rami grossi, rami secondi, rametti, ciuffi di foglie.
fn broad(w: &mut Work, kind: Kind, s: u32, less: usize) {
    let Canopy { fork, balls, bend, thick, arm } = kind.canopy(s).unwrap();
    let f = leaf(kind);
    let keep = [f.tuft, f.tuft * 4 / 10, f.tuft * 2 / 10, 2, 1, 1][less];
    // meno foglie, tanto più grandi: la massa resta la stessa
    let grow = (f.tuft as f32 / keep as f32 * [1.0, 1.0, 1.0, 1.0, 1.0, 2.0][less]).sqrt() * [1.0, 1.05, 1.0, 1.02, 1.02, 1.02][less];
    let round = |n: usize| [n, n * 3 / 4, n / 2, n / 3, n / 4, 3][less].max(3);
    let mut d = Dice(s + 900, 0);
    // tronco: si allarga a terra, si torce salendo
    let r0 = thick * 0.83;
    let path = |r0: f32, twist: f32| -> Vec<(Vec3, f32)> {
        (0..=14)
            .map(|k| {
                let t = k as f32 / 14.0;
                let y = -0.4 + (fork.y + 0.4) * t;
                let lean = bend * 0.64 * (t * PI).sin() + vec3(0.04 * (t * 9.0).sin(), 0.0, 0.03 * (t * 7.0).sin());
                let a = y * 2.2;
                let round = vec3(a.cos(), 0.0, a.sin()) * twist;
                let foot = r0 * 0.85 * (1.0 - (y + 0.4) / (r0 * 4.4)).max(0.0).powi(2);
                (fork.with_y(0.0) * t + lean + round + Vec3::Y * y, r0 * (1.0 - 0.21 * t) + foot)
            })
            .collect()
    };
    let main = path(r0, 0.0);
    match kind {
        // il tronco del patriarca è quello dei cubetti
        Kind::Elder => {}
        // l'ulivo vecchio è spaccato in due, e le metà si avvolgono
        Kind::Olive => {
            w.limb(&path(0.23, 0.11), round(18), mat::WOOD, 0.60, 0.48);
            w.limb(&path(0.20, -0.11), round(16), mat::WOOD, 0.60, 0.46);
        }
        // la corteccia del faggio è quasi liscia
        Kind::Beech => w.limb(&main, round(24), mat::WOOD, 0.12, 0.50),
        _ => w.limb(&main, round(24), mat::WOOD, 0.34, 0.50),
    }
    // le radici, che seguono il pendio vero, stanno in `foot.rs`
    for (i, (c, r)) in balls.iter().enumerate() {
        let from = main[if i == 0 { 14 } else { 11 + i % 4 }].0;
        let span = *c - from;
        let sag = Vec3::NEG_Y * 0.10 * span.length();
        let kink = d.way() * 0.16;
        let main: Vec<(Vec3, f32)> = (0..=7)
            .map(|k| {
                let t = k as f32 / 7.0;
                let p = from + span * 0.98 * t + sag * (t * PI).sin() + kink * (t * 7.0).sin() + d.way() * 0.045 * t;
                (p, arm * (if i == 0 { 0.74 } else { 0.57 }) * (1.0 - 0.90 * t))
            })
            .collect();
        w.limb(&main, round(9), mat::WOOD, 0.20, 0.50);
        // rami secondi: partono dalla metà in fuori, vanno verso il guscio della chioma
        let mut ends: Vec<Vec3> = main[4..].iter().map(|m| m.0).collect();
        for _ in 0..8 {
            let k = 2 + (d.f() * 5.0) as usize;
            let way = (d.way() + span.normalize() * 0.35 + Vec3::Y * 0.50).normalize();
            // sotto la chioma non ci sono foglie: un ramo che scende resterebbe nudo
            let way = way.with_y(way.y.max(0.0));
            let to = *c + way * r * 0.66;
            let a = main[k].0;
            let bow = d.way() * 0.14;
            let path: Vec<(Vec3, f32)> = (0..=4)
                .map(|j| {
                    let t = j as f32 / 4.0;
                    (a.lerp(to, t) + bow * (t * PI).sin(), main[k].1 * 0.50 * (1.0 - 0.90 * t) + 0.004)
                })
                .collect();
            ends.extend(path[1..].iter().map(|p| p.0));
            if less < 3 {
                w.limb(&path, [5, 4, 3][less], mat::WOOD, 0.0, 0.54);
            }
        }
        // rametti: fitti sul guscio, radi dentro, e buchi dove passa il cielo
        let many = (r * r * f.many) as i32;
        for k in 0..many {
            let y = 1.0 - 2.0 * (k as f32 + 0.5) / many as f32;
            let a = k as f32 * TURN;
            let flat = (1.0 - y * y).sqrt();
            let way = vec3(a.cos() * flat, y * 0.82, a.sin() * flat);
            let hole = lump(vec2(way.x * 2.3 + way.y * 1.7, way.z * 2.3) + i as f32 * 3.0, s + 5);
            // la chioma è fatta di mazzi che sporgono e di solchi in ombra, non di una palla
            let bough = lump(vec2(way.x * 3.6 - way.y * 2.1, way.z * 3.6 + way.y * 2.9) + i as f32 * 5.0, s + 8) - 0.5;
            let inner = k % 3 == 0;
            let deep = if inner { 0.60 + 0.12 * d.s() } else { 0.90 + 0.62 * bough } + 0.10 * d.s();
            let at = *c + way * r * deep;
            let inside = balls.iter().enumerate().any(|(j, b)| j != i && at.distance(b.0) < b.1 * 0.66);
            // da lontano ciò che sta dentro non si vede
            if inside || hole < f.hole || y < -0.74 || less > 2 && inner {
                continue;
            }
            // il rametto va in fuori e un po' in su; ai fianchi ricade
            let dir = (way * 0.75 + d.way() * 0.55 + Vec3::Y * (0.25 - 0.55 * flat * d.f())).normalize_or(way);
            let long = f.twig * (0.75 + 0.5 * d.f());
            let foot = at - dir * long * 0.65;
            if less == 0 || less == 1 && !inner && k % 2 == 0 {
                let tip = foot + dir * long * 0.92;
                let bow = (foot + tip) * 0.5 + d.way() * 0.02;
                w.limb(&[(foot - way * 0.10, 0.011), (bow, 0.008), (tip, 0.003)], 3, mat::WOOD, 0.0, 0.58);
            }
            // la luce segue la massa intera della chioma, con un po' della palla
            let whole = (at - fork - Vec3::Y * 1.6).normalize_or(Vec3::Y);
            let soft = (way * 0.6 + whole * 0.6 + Vec3::Y * 0.25).normalize();
            let tone = (0.5 + 0.9 * bough + 0.35 * d.s()).clamp(0.0, 1.0) * 0.60;
            let shade = 0.55 - 0.10 * way.y - 0.42 * bough.clamp(-0.3, 0.3) + if inner { 0.10 } else { 0.0 };
            let across = dir.any_orthonormal_vector();
            let over = dir.cross(across);
            for j in 0..f.tuft {
                let t = (j as f32 + 0.6) / f.tuft as f32;
                // girano attorno al rametto; quelle del faggio stanno in piano, una di qua e una di là
                let a = j as f32 * TURN;
                let round = if kind == Kind::Beech { dir.cross(Vec3::Y).normalize_or(across) * (1.0 - 2.0 * (j % 2) as f32) } else { across * a.cos() + over * a.sin() };
                let turn = d.way();
                let out = (dir * (0.35 + 0.55 * t) + round * 0.80 + turn * 0.30 - Vec3::Y * 0.22).normalize();
                let base = foot + dir * long * (0.18 + 0.82 * t);
                let l = f.long * (0.80 + 0.45 * d.f()) * (1.10 - 0.30 * t);
                // qualche foglia è già secca
                let dry = j == 0 && k % 9 == 0;
                let m = [f.tones.0, if dry { mat::LEAF_C } else { f.tones.1 }, LEAFY];
                // la pagina guarda il cielo, o in fuori
                let up = (Vec3::Y * 0.7 + way * 0.6 + d.way() * 0.55).normalize_or(Vec3::Y);
                let (tint, k1) = (if dry { 0.8 } else { (tone + 0.10 * d.s()).clamp(0.0, 0.7) }, shade + 0.05 * d.s());
                if j >= keep || less == 5 && k % 2 == 0 {
                    continue;
                }
                // chi resta da lontano sta sparso su tutto il rametto
                let base = if less > 2 { at + turn * 0.12 } else { base };
                let l = l * grow;
                if less == 0 && !inner {
                    w.blade(base, out, up, l, l * f.wide, f.cut, soft, m, tint, k1);
                } else {
                    w.leaf(base, out, up, l, l * f.wide * 1.15, soft, m, tint, k1);
                }
            }
        }
    }
}

/// Abete: palchi di rami che pendono, e su ogni ramo i rametti coperti d'aghi, a spina di pesce.
fn fir(w: &mut Work, tall: f32, s: u32, less: usize) {
    let mut d = Dice(s + 1700, 0);
    let round = [16, 12, 8, 5, 4, 3][less];
    let trunk: Vec<(Vec3, f32)> = (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0;
            let y = -0.4 + (tall + 0.2) * t;
            (vec3(0.03 * (y * 0.9).sin(), y, 0.03 * (y * 0.7).cos()), 0.27 * (1.0 - t).powf(0.85) + 0.012 + 0.20 * (1.0 - (y + 0.4) / 1.3).max(0.0).powi(2))
        })
        .collect();
    w.limb(&trunk, round, mat::WOOD, 0.30, 0.48);
    // quanto è largo a ogni altezza: gli stessi palchi dei cubetti
    let wide = |y: f32| {
        (0..6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let (base, high) = (2.6 + (tall - 3.4) * t, (tall - 2.6) / 6.0 * 1.75);
                let u = (y - base) / high;
                if (-0.1..1.0).contains(&u) { 2.5 * (1.0 - t * 0.80) * (1.0 - u.max(0.0)).powf(0.9) } else { 0.0 }
            })
            .fold(0.0, f32::max)
    };
    let gap = [0.18, 0.18, 0.23, 0.34, 0.55, 0.85][less];
    // distanza fra un rametto e l'altro sullo stesso ramo, e quanto è largo un rametto
    let (step, fat) = [(0.075, 0.042), (0.11, 0.050), (0.17, 0.085), (0.30, 0.16), (0.55, 0.32), (0.9, 0.50)][less];
    let mut y = 2.45;
    let mut turn = d.f() * TAU;
    while y < tall - 0.15 {
        let r = wide(y).max(0.22);
        let n = (3.0 + r * 1.2) as i32;
        for k in 0..n {
            let a = turn + k as f32 * TAU / n as f32 + 0.3 * d.s();
            let o = vec3(a.cos(), 0.0, a.sin());
            let side = o.cross(Vec3::Y);
            let long = r * (1.02 + 0.16 * d.s());
            let root = vec3(0.0, y + 0.10 * long + 0.08 * d.s(), 0.0);
            // il ramo esce, si abbassa col suo peso e rialza la punta
            let at = |t: f32| root + o * long * t + side * 0.05 * (t * 5.0 + a).sin() + Vec3::Y * long * (-0.42 * t + 0.20 * t * t * t);
            if less < 3 {
                let path: Vec<(Vec3, f32)> = (0..=4).map(|j| (at(j as f32 / 4.0), 0.030 * (0.5 + 0.25 * r) * (1.0 - 0.85 * j as f32 / 4.0))).collect();
                w.limb(&path, [5, 4, 3][less], mat::WOOD, 0.0, 0.44);
            }
            let tone = 0.12 + 0.45 * d.f();
            let count = (long / step).ceil() as i32;
            for i in 0..count {
                let t = ((i as f32 + 0.5 + 0.3 * d.s()) / count as f32).max(0.10);
                let p = at(t);
                let ahead = (at(t + 0.05) - p).normalize();
                // i rametti si accorciano verso la punta, e in cima l'ultimo continua il ramo
                let l = (0.16 + 0.42 * (r / 2.5)) * (1.0 - 0.62 * t) * (1.0 + 0.25 * d.s()) + 0.06;
                for hand in [-1.0f32, 1.0] {
                    let dir = (ahead * 0.75 + side * hand * (0.95 - 0.35 * t) - Vec3::Y * (0.30 + 0.22 * d.f())).normalize();
                    let up = (Vec3::Y + d.way() * 0.35).normalize();
                    let soft = (o * 0.8 + Vec3::Y * 0.75).normalize();
                    // verso il tronco non arriva luce; le punte sono germogli chiari
                    let shade = 0.40 + 0.20 * t + 0.03 * d.s();
                    let dry = t < 0.35 && d.f() < 0.12;
                    let m = [mat::LEAF_B, if dry { mat::LEAF_C } else { mat::LEAF }, LEAFY];
                    w.leaf(p, dir, up, l, fat * (0.8 + 0.5 * (r / 2.5)), soft, m, tone * (0.3 + 0.7 * t), shade);
                }
            }
            if less < 4 {
                w.leaf(at(0.93), (at(1.0) - at(0.93)).normalize(), Vec3::Y, 0.22 + 0.10 * r, fat, o, [mat::LEAF_B, mat::LEAF, LEAFY], tone, 0.60);
            }
        }
        y += gap * (0.85 + 0.3 * d.f());
        turn += 1.1;
    }
    let up = [mat::LEAF_B, mat::LEAF, LEAFY];
    w.leaf(Vec3::Y * (tall - 0.55), Vec3::Y, Vec3::X, 0.65, 0.05 + fat * 0.4, Vec3::Y, up, 0.3, 0.55);
}

/// Cipresso e pioppo: un fuso di rametti che salgono tutti stretti, attorno a un cuore scuro.
fn spindle(w: &mut Work, kind: Kind, tall: f32, s: u32, less: usize) {
    let mut d = Dice(s + 2300, 0);
    let slim = kind == Kind::Cypress;
    let low = if slim { 0.8 } else { 1.8 };
    let seed = s as f32;
    let wide = |y: f32| {
        let t = ((y - low) / (tall - low)).clamp(0.0, 1.0);
        if slim { 0.98 * (1.0 - t).powf(0.62) * (0.62 + 0.38 * (t * 6.0).min(1.0)) } else { 1.45 * (t * PI * 0.92 + 0.22).sin().max(0.0).powf(0.75) }
    };
    let mid = |y: f32| if slim { vec3(0.12 * (y * 0.8 + seed).sin(), y, 0.10 * (y * 0.6).cos()) } else { vec3(0.22 * (y * 0.5 + seed).sin(), y, 0.2 * (y * 0.43).cos()) };
    let round = [18, 14, 10, 7, 5, 4][less];
    let (r0, top) = if slim { (0.17, 4.0) } else { (0.23, tall - 1.5) };
    let trunk: Vec<(Vec3, f32)> = (0..=8)
        .map(|k| {
            let t = k as f32 / 8.0;
            let y = -0.4 + (top + 0.4) * t;
            (mid(y).lerp(Vec3::Y * y, (1.0 - y / low).clamp(0.0, 1.0)), r0 * (1.0 - 0.72 * t) + r0 * 0.7 * (1.0 - (y + 0.4) / 1.0).max(0.0).powi(2))
        })
        .collect();
    w.limb(&trunk, round, mat::WOOD, 0.32, 0.50);
    // il cuore: dove i rametti si diradano non si passa da parte a parte
    let deep = if slim { 0.78 } else { 0.62 };
    let rows = [14, 12, 10, 8, 6, 5][less];
    let core: Vec<(Vec3, f32)> = (0..=rows)
        .map(|k| {
            let y = low + 0.12 + (tall - low - 0.5) * k as f32 / rows as f32;
            (mid(y), wide(y) * deep * (0.88 + 0.12 * (k as f32 * 2.3).sin()) * if k == 0 { 0.3 } else { 1.0 })
        })
        .collect();
    w.heart(&core, round.min(12), mat::LEAF_B, 0.33);
    if !slim && less < 3 {
        // i rami del pioppo partono in basso e salgono quasi dritti
        for k in 0..16 {
            let (a, y) = (k as f32 * TURN, low - 0.3 + (tall - low) * 0.6 * k as f32 / 16.0);
            let path: Vec<(Vec3, f32)> = (0..=4)
                .map(|j| {
                    let t = j as f32 / 4.0;
                    let y = y + 2.4 * t;
                    (mid(y) + vec3(a.cos(), 0.0, a.sin()) * wide(y) * 0.80 * t.powf(0.7), 0.055 * (1.0 - 0.85 * t))
                })
                .collect();
            w.limb(&path, [6, 5, 3][less], mat::WOOD, 0.0, 0.46);
        }
    }
    // foglie o squame, su tutto il fuso e un po' dentro
    let (many, long, fat) = if slim { (9200.0, 0.24, 0.15) } else { (13500.0, 0.15, 0.50) };
    let share = [1.0, 0.55, 0.28, 0.13, 0.055, 0.028][less];
    let grow = 1.0 / f32::sqrt(share) * [1.0, 1.0, 0.98, 0.96, 0.95, 0.95][less];
    let n = (many * share) as i32;
    for k in 0..n {
        // più larghi in basso, più foglie in basso
        let t = 1.0 - (1.0 - (k as f32 + 0.5) / n as f32).powf(0.72);
        let y = low + (tall - low) * t;
        let a = k as f32 * TURN + seed;
        let o = vec3(a.cos(), 0.0, a.sin());
        // fiamme: colonne che sporgono e solchi in ombra
        let flame = (a * 6.0 + y * 1.4).sin() * 0.5 + lump(vec2(a.cos() * 2.4 + y * 1.1, a.sin() * 2.4 - y * 0.4), s + 3) - 0.5;
        let out = 0.93 + if slim { 0.24 } else { 0.42 } * flame + 0.05 * d.s() - if k % 5 == 0 { 0.16 } else { 0.0 };
        let p = mid(y) + o * (wide(y) * out).max(0.03);
        let dir = if slim { (Vec3::Y + o * (0.25 + 0.25 * d.f()) + d.way() * 0.30).normalize() } else { (o * 0.7 + d.way() * 0.9 - Vec3::Y * 0.1).normalize() };
        let l = long * grow * (0.75 + 0.5 * d.f());
        let up = if slim { o } else { d.way() };
        let soft = (o + Vec3::Y * 0.30 + d.way() * 0.15).normalize();
        let shade = 0.47 - if slim { 0.26 } else { 0.22 } * flame + 0.04 * d.s();
        let m = if slim { [mat::LEAF_B, mat::LEAF, LEAFY] } else { [mat::LEAF, mat::LEAF_B, LEAFY] };
        if !slim && less == 0 {
            // la foglia del pioppo è un triangolo, larga al gambo
            let up = (o * 0.8 + Vec3::Y * 0.4 + up * 0.5).normalize_or(o);
            w.blade(p - dir * l * 0.35, dir, up, l, l * fat, [(0.20, 0.95), (0.58, 0.62)], soft, m, (0.22 + 0.25 * flame + 0.15 * d.s()).clamp(0.0, 0.7), shade);
            continue;
        }
        w.leaf(p - dir * l * 0.35, dir, up, l, l * fat, soft, m, (0.22 + 0.25 * flame + 0.15 * d.s()).clamp(0.0, 0.7), shade);
    }
}

/// Cespuglio, o siepe tosata male se è stretto.
fn bush(w: &mut Work, r: Vec3, s: u32, less: usize) {
    let mut d = Dice(s + 3100, 0);
    let box_like = r.z < 0.8;
    let c = Vec3::Y * r.y * 0.45;
    let tones = if s.is_multiple_of(3) { (mat::LEAF_B, mat::LEAF) } else { (mat::LEAF, mat::LEAF_B) };
    // fusti che si aprono da terra
    for k in 0..if less < 2 { 7 } else { 0 } {
        let a = k as f32 * TURN;
        let to = c + vec3(a.cos() * r.x, 0.5 * r.y, a.sin() * r.z) * 0.6;
        w.limb(&[(Vec3::NEG_Y * 0.1 + to.with_y(0.0) * 0.12, 0.035), (to * 0.5, 0.025), (to, 0.010)], 4, mat::WOOD, 0.0, 0.40);
    }
    // da un verso qualsiasi alla superficie della massa
    let skin = |o: Vec3| {
        if box_like {
            let h = r - vec3(0.0, r.y * 0.35, 0.0);
            // un cubo gonfio: fra la palla e la scatola
            let q = o / h;
            c + o / (q.x.abs().powi(5) + q.y.abs().powi(5) + q.z.abs().powi(5)).powf(0.2)
        } else {
            c + o * r * vec3(1.0, 0.8, 1.0)
        }
    };
    let rows = [7, 6, 5, 4, 3, 3][less];
    let core: Vec<(Vec3, f32)> = (0..=rows)
        .map(|k| {
            let y = -0.92 + 1.84 * k as f32 / rows as f32;
            (c + Vec3::Y * y * r.y * if box_like { 0.55 } else { 0.62 }, (1.0 - y * y).sqrt() * r.z * 0.74)
        })
        .collect();
    w.heart(&core, [12, 10, 8, 6, 5, 4][less], mat::LEAF_B, 0.30);
    let share = [1.0, 0.55, 0.28, 0.13, 0.055, 0.030][less];
    let grow = 0.95 / f32::sqrt(share);
    let n = (2600.0 * share * if box_like { 1.3 } else { 1.0 }) as i32;
    for k in 0..n {
        let y = 1.0 - 1.78 * (k as f32 + 0.5) / n as f32;
        let a = k as f32 * TURN;
        let flat = (1.0 - y * y).sqrt();
        let o = vec3(a.cos() * flat, y, a.sin() * flat);
        let hill = lump(vec2(o.x * 2.6 + o.y * 1.9, o.z * 2.6 - o.y), s + 150);
        let p = c + (skin(o) - c) * (0.78 + 0.38 * hill + 0.05 * d.s() - if k % 4 == 0 { 0.18 } else { 0.0 });
        let dir = (o * 0.6 + d.way() * 0.9 + Vec3::Y * 0.15).normalize();
        let l = 0.115 * grow * (0.75 + 0.55 * d.f());
        let dry = k % 41 == 0;
        let m = [tones.0, if dry { mat::LEAF_C } else { tones.1 }, LEAFY];
        let soft = (o + Vec3::Y * 0.35).normalize();
        let (p, up) = (p.with_y(p.y.max(0.02)), (o * 0.6 + Vec3::Y * 0.5 + d.way() * 0.6).normalize_or(o));
        let (tint, shade) = (if dry { 0.8 } else { 0.5 * d.f() }, 0.66 - 0.26 * hill - 0.08 * o.y);
        if less == 0 {
            w.blade(p, dir, up, l, l * 0.38, OVAL, soft, m, tint, shade);
        } else {
            w.leaf(p, dir, up, l, l * 0.38, soft, m, tint, shade);
        }
    }
}
