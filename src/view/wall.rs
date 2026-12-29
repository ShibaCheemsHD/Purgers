//! Le trame di tutto ciò che non è terreno: muri, legno, tetti, corteccia, carne e osso. Nascono come quelle del terreno
//! (vedi `ground.rs`): prima la forma, in metri, poi la luce la ricava dal rilievo. Tolto il muro di sassi, che ha colori
//! suoi, sono neutre: `skin.wesl` le moltiplica per la tinta della materia, e un quarto di bianco la lascia com'è.
use super::ground::{Bed, Dice, Rgb, band, cloud, dim, hash, hex, mix, step};

pub const LAYERS: usize = 8;
/// Metri di un riquadro e altezza del rilievo. I primi sono ripetuti in `skin.wesl` (`coat_wide`).
pub const WIDE: [f32; LAYERS] = [2.5, 2.5, 1.6, 1.0, 1.0, 1.2, 0.5, 0.5];
pub const TALL: [f32; LAYERS] = [0.010, 0.050, 0.012, 0.008, 0.007, 0.035, 0.006, 0.003];

/// Rumore stirato: `pu` caselle in largo e `pv` in lungo.
fn drawn(u: f32, v: f32, pu: i32, pv: i32, s: u32) -> f32 {
    let (x, y) = (u * pu as f32, v * pv as f32);
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (f, g) = (ease(x - i), ease(y - j));
    let at = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(pu), (j as i32 + b).rem_euclid(pv), s);
    let (a, b) = (at(0, 0) * (1.0 - f) + at(1, 0) * f, at(0, 1) * (1.0 - f) + at(1, 1) * f);
    a * (1.0 - g) + b * g
}

/// Pezzi incastrati, ognuno a riempire il posto che ha: distanza dal bordo in metri, quale pezzo, scarto dal suo centro.
/// `soft` quanto sono tondi gli angoli.
pub(super) fn fitted(u: f32, v: f32, wide: f32, side: [i32; 2], loose: f32, soft: f32, s: u32) -> (f32, (i32, i32), (f32, f32)) {
    let cell = [wide / side[0] as f32, wide / side[1] as f32];
    let (x, y) = (u * wide, v * wide);
    let (i, j) = ((x / cell[0]).floor() as i32, (y / cell[1]).floor() as i32);
    let mut all = [(0.0f32, 0.0f32, 0, 0); 25];
    for k in 0..25 {
        let (p, q) = (i + k as i32 % 5 - 2, j + k as i32 / 5 - 2);
        let (a, b) = (p.rem_euclid(side[0]), q.rem_euclid(side[1]));
        let slip = if b % 2 == 0 { 0.0 } else { 0.5 };
        let sx = (p as f32 + slip + 0.5 + (hash(a, b, s) - 0.5) * loose) * cell[0];
        let sy = (q as f32 + 0.5 + (hash(a, b, s + 1) - 0.5) * loose) * cell[1];
        all[k] = (x - sx, y - sy, a, b);
    }
    // le distanze si misurano come se le caselle fossero quadrate, o i pezzi larghi verrebbero a punta
    let flat = cell[1] / cell[0];
    let far = |c: &(f32, f32, i32, i32)| (c.0 * flat).powi(2) + c.1 * c.1;
    let one = *all.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    let mut sum = 0.0f32;
    for c in &all {
        if (c.2, c.3) != (one.2, one.3) {
            let (nx, ny) = ((one.0 - c.0) * flat, one.1 - c.1);
            let l = (nx * nx + ny * ny).sqrt();
            sum += (-(l * 0.5 - (one.0 * flat * nx + one.1 * ny) / l) / soft).exp();
        }
    }
    (-soft * sum.ln(), (one.2, one.3), (one.0, one.1))
}
/// Una riga sottile dove il rumore passa per la metà: crepe e vene che vagano.
fn thread(x: f32, wide: f32) -> f32 {
    1.0 - step(0.0, wide, (x - 0.5).abs())
}
fn neutral(c: Rgb, k: f32) -> Rgb {
    dim(c, k * 0.25)
}

pub fn lay(which: usize, n: usize) -> Bed {
    let wide = WIDE[which];
    match which {
        // intonaco a calce: passate larghe di tre tinte, qualche crepa, scaglie saltate
        0 => Bed::new(n, wide, |u, v| {
            let (wu, wv) = (cloud(u, v, 9, 2, 207) - 0.5, cloud(u, v, 9, 2, 208) - 0.5);
            let (a, b) = ((u + wu * 0.10).rem_euclid(1.0), (v + wv * 0.10).rem_euclid(1.0));
            let (edge, ..) = fitted(a, b, wide, [5, 6], 0.9, 0.002, 209);
            // le crepe si vedono solo a tratti
            let crack = (1.0 - step(0.003, 0.007, edge)) * step(0.60, 0.62, cloud(u, v, 4, 2, 211));
            let flake = step(0.70, 0.71, cloud(a, b, 6, 2, 213));
            let blot = band(step(0.25, 0.75, cloud(a, b, 3, 2, 215)), 3);
            let stroke = step(0.66, 0.68, drawn(a, b, 5, 19, 203));
            let h = 0.0052 + 0.0014 * (blot - 0.5) + 0.0006 * stroke - 0.0040 * crack - 0.0022 * flake;
            let c = mix([1.03, 1.0, 0.95], [1.14, 1.10, 1.02], flake * 0.8);
            (h, neutral(c, (0.90 + 0.15 * blot + 0.05 * stroke) * (1.0 - 0.55 * crack)), 0.94)
        }),
        // muro di sassi spaccati e calce
        1 => {
            let hues = [0x9c8d76, 0x877a68, 0xa89a82, 0x7c756b, 0x927e62, 0x8d8578, 0xa08a6a].map(hex);
            Bed::new(n, wide, |u, v| {
                let warp = |s| (cloud(u, v, 12, 2, s) - 0.5) * 0.030;
                let (a, b) = ((u + warp(231)).rem_euclid(1.0), (v + warp(232)).rem_euclid(1.0));
                let (edge, id, off) = fitted(a, b, wide, [8, 16], 0.62, 0.006, 233);
                let k = |s| hash(id.0, id.1, s);
                let joint = 0.001 + 0.013 * cloud(u, v, 10, 2, 239);
                let up = step(0.0, 0.016, edge - joint);
                // la faccia è spaccata in due piani, uno più chiaro dell'altro, e l'orlo è in ombra
                let split = step(-0.004, 0.004, off.0 * (k(2) - 0.5) + off.1 * (k(3) - 0.5) + 0.02 * (k(4) - 0.5));
                let face = 0.018 + 0.012 * k(1) + 0.006 * split + (off.0 * (k(2) - 0.5) + off.1 * (k(3) - 0.5)) * 0.16;
                let body = 0.66 + 0.34 * step(0.016, 0.021, edge - joint) + 0.13 * split;
                let c = dim(hues[(k(5) * 6.99) as usize], (0.86 + 0.24 * k(6)) * body);
                let mortar = mix(hex(0xa2957e), hex(0x8a7d68), band(step(0.3, 0.7, cloud(u, v, 6, 2, 245)), 2));
                (0.012 + face * up, mix(mortar, c, step(0.45, 0.55, up)), 0.92)
            })
        }
        // pietra squadrata: piani larghi, colpi di scalpello radi, licheni
        2 => Bed::new(n, wide, |u, v| {
            let warp = |s| (cloud(u, v, 8, 2, s) - 0.5) * 0.08;
            let (a, b) = ((u + warp(251)).rem_euclid(1.0), (v + warp(252)).rem_euclid(1.0));
            let big = band(step(0.25, 0.75, cloud(a, b, 4, 2, 253)), 3);
            let hit = step(0.74, 0.76, drawn((u + v).rem_euclid(1.0), v, 26, 11, 255));
            let lichen = step(0.70, 0.71, cloud(a, b, 5, 2, 259));
            let h = 0.0065 + 0.0026 * (big - 0.5) - 0.0016 * hit + 0.0006 * lichen;
            let c = mix([1.03, 1.0, 0.95], [0.80, 0.82, 0.70], lichen * 0.55);
            (h, neutral(c, (0.90 + 0.18 * big) * (1.0 - 0.17 * hit)), 0.90)
        }),
        // legno vecchio: poche vene larghe, spacchi lunghi, nodi
        3 => {
            let mut d = Dice(0x51F1_5EED);
            let knots: Vec<[f32; 3]> = (0..5).map(|_| [d.roll(), d.roll(), d.span(0.018, 0.034)]).collect();
            Bed::new(n, wide, move |u, v| {
                let (mut bend, mut knot, mut ring) = (0.0f32, 0.0f32, 0.0f32);
                for [x, y, r] in &knots {
                    let wrap = |a: f32| a - a.round();
                    let (dx, dy) = (wrap(u - x), wrap(v - y));
                    let e = ((dx / r).powi(2) + (dy / (r * 1.5)).powi(2)).sqrt();
                    // la vena gira attorno al nodo
                    bend += dx.signum() * r * 0.8 * (-((dx / (r * 2.2)).powi(2) + (dy / (r * 4.5)).powi(2))).exp();
                    if e < 1.0 {
                        (knot, ring) = (step(1.0, 0.92, e), 1.0 - step(0.42, 0.50, e));
                    }
                }
                let a = (u - bend + 0.030 * (drawn(u, v, 4, 2, 271) - 0.5)).rem_euclid(1.0);
                let vein = band(step(0.15, 0.85, drawn(a, v, 26, 2, 273) * 0.6 + drawn(a, v, 11, 2, 275) * 0.4), 4);
                let long = thread(drawn(a, v, 13, 1, 277), 0.050) * step(0.62, 0.66, drawn(a, v, 9, 3, 278));
                let h = 0.0050 + 0.0026 * (vein - 0.5) - 0.0040 * long + 0.0010 * knot;
                let k = (0.84 + 0.30 * vein) * (1.0 - 0.60 * long) * (1.0 - knot * (0.28 + 0.24 * ring));
                (h, neutral([1.02, 0.98, 0.91], k), 0.84)
            })
        }
        // terracotta: due impasti, sali chiari, licheni scuri
        4 => Bed::new(n, wide, |u, v| {
            let warp = |s| (cloud(u, v, 7, 2, s) - 0.5) * 0.08;
            let (a, b) = ((u + warp(283)).rem_euclid(1.0), (v + warp(285)).rem_euclid(1.0));
            let big = band(step(0.25, 0.75, cloud(a, b, 4, 2, 281)), 3);
            let salt = step(0.68, 0.69, cloud(a, b, 5, 2, 287));
            let moss = step(0.70, 0.71, cloud(a, b, 6, 2, 289));
            let h = 0.0040 + 0.0018 * (big - 0.5) + 0.0008 * moss;
            let c = mix([1.08, 0.96, 0.90], [1.18, 1.45, 1.62], salt * 0.36);
            let c = mix(c, [0.46, 0.74, 0.80], moss * 0.65);
            (h, neutral(c, 0.86 + 0.26 * big), 0.88)
        }),
        // corteccia: placche lunghe a tinta piatta, spacchi profondi
        5 => Bed::new(n, wide, |u, v| {
            let warp = |s| (cloud(u, v, 6, 2, s) - 0.5) * 0.10;
            let (edge, id, off) = fitted((u + warp(301)).rem_euclid(1.0), (v + warp(302)).rem_euclid(1.0), wide, [15, 4], 0.95, 0.003, 303);
            let k = |s| hash(id.0, id.1, s);
            let up = step(-0.001, 0.014, edge);
            let ply = step(0.60, 0.62, drawn(u, v, 17, 5, 309 + (k(1) * 3.0) as u32));
            let h = 0.004 + up * (0.014 + 0.008 * k(2) + off.0 * (k(3) - 0.5) * 0.12 + 0.004 * ply);
            let c = mix([0.98, 0.86, 0.74], [1.04, 1.04, 1.02], up * (0.4 + 0.6 * k(4)));
            let c = mix(c, [0.86, 0.98, 0.66], step(0.66, 0.67, cloud(u, v, 4, 2, 311)) * up * 0.6);
            let body = 0.50 + 0.28 * step(0.003, 0.006, edge) + 0.22 * step(0.014, 0.018, edge);
            (h, neutral(c, body * (0.92 + 0.12 * k(6) + 0.14 * ply)), 0.95)
        }),
        // muscolo: fasci lungo v, fibre dentro ai fasci, pellicole chiare tra l'uno e l'altro
        6 => Bed::new(n, wide, |u, v| {
            let a = (u + 0.05 * (cloud(u, v, 3, 3, 321) - 0.5)).rem_euclid(1.0);
            // i fasci sono affusolati: si stringono e si allargano, e non hanno mai un taglio di traverso
            let x = a * 15.0 + 1.5 * (drawn(a, v, 5, 2, 323) - 0.5) + 0.8 * (drawn(a, v, 11, 3, 324) - 0.5);
            let edge = (0.5 - (x - x.floor() - 0.5).abs()) * wide / 15.0;
            let id = ((x.floor() as i32).rem_euclid(15), 0);
            let up = step(0.0, 0.0075, edge);
            let fine = drawn(a, v, 150, 5, 325) * 0.6 + drawn(a, v, 320, 9, 326) * 0.4;
            let film = step(0.60, 0.74, cloud(u, v, 7, 4, 327));
            let fat = thread(drawn(a, v, 22, 2, 329), 0.05) * step(0.50, 0.64, cloud(u, v, 5, 3, 331));
            let clot = step(0.58, 0.74, cloud(u, v, 5, 4, 333));
            let h = 0.0010 + 0.0030 * up + 0.0011 * (fine - 0.5) + 0.0008 * fat + 0.0003 * film;
            let c = mix([1.0, 0.94, 0.92], [1.10, 0.86, 0.80], hash(id.0, id.1, 335));
            let c = mix(c, [1.35, 1.75, 1.75], (film * 0.22 + (1.0 - up) * 0.10).min(1.0));
            let c = mix(c, [1.9, 2.6, 2.5], fat * 0.55);
            (h, neutral(c, (0.72 + 0.34 * up + 0.42 * (fine - 0.5)) * (1.0 - 0.38 * clot)), (0.50 - 0.18 * film - 0.12 * clot).max(0.2))
        }),
        // osso: linee lungo v, pori, crepe sottili piene di sporco
        _ => Bed::new(n, wide, |u, v| {
            let a = (u + 0.03 * (cloud(u, v, 3, 3, 341) - 0.5)).rem_euclid(1.0);
            let (line, big) = (drawn(a, v, 100, 4, 343) * 0.6 + drawn(a, v, 220, 8, 344) * 0.4, cloud(u, v, 4, 4, 345));
            let pore = step(0.74, 0.90, cloud(u, v, 120, 2, 347)) * step(0.48, 0.66, cloud(u, v, 5, 3, 349));
            let crack = thread(drawn(a, v, 24, 1, 351), 0.030) * step(0.56, 0.68, drawn(a, v, 11, 4, 353));
            let stain = step(0.46, 0.72, cloud(u, v, 5, 5, 355));
            let h = 0.0019 + 0.0007 * (big - 0.5) + 0.0006 * (line - 0.5) - 0.0011 * pore - 0.0013 * crack;
            let c = mix([1.04, 1.02, 0.98], [0.84, 0.72, 0.56], stain * 0.75);
            (h, neutral(c, (1.02 + 0.22 * (line - 0.5)) * (1.0 - 0.45 * pore) * (1.0 - 0.60 * crack)), 0.55 + 0.25 * stain)
        }),
    }
}
