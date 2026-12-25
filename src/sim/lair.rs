//! Le forme dei nidi: sacche, ossa, uova, guglia, volta. Ognuna si scolpisce una volta e poi si copia.
use super::flayed::{meat, strands};
use super::model::{add, blend, both, bx, cap, ell, horn};
use super::prop::{self, Prop};
use super::soil::{Pit, lump};
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Mutex;

/// Cubetto delle volte: sono larghe e spesse, non serve più fine.
const COARSE: f32 = 0.16;

type Hit = (u8, f32);

fn kept(name: &'static str, seed: u32, make: impl FnOnce() -> Grid) -> Grid {
    static DONE: Mutex<Option<HashMap<(&'static str, u32), Grid>>> = Mutex::new(None);
    let open = || DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = open().get_or_insert_default().get(&(name, seed)) {
        return g.clone();
    }
    // si scolpisce a porta aperta: intanto un altro processore può farne un'altra
    let g = make();
    open().get_or_insert_default().entry((name, seed)).or_insert(g).clone()
}

/// Scolpisce in parallelo le forme più lente, così il campo prova nasce prima.
pub fn warm(pits: &[(Pit, bool)]) {
    std::thread::scope(|s| {
        s.spawn(spire);
        s.spawn(samples);
        s.spawn(mound);
        s.spawn(|| (0..5).for_each(|k| _ = spine(k)));
        for (p, big) in pits {
            s.spawn(|| vault(p, *big));
        }
    });
}

/// Toglie le punte che non toccano il resto: cadrebbero appena qualcuno guarda.
fn sound(g: Grid) -> Grid {
    let mut p = Prop::new(0, Vec3::ZERO, 0.0, g);
    p.body.grid.tidy();
    for i in p.check().loose {
        p.body.grid.remove(i);
    }
    p.body.grid
}

fn rnd(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 21, 0), s)
}
/// Distanza da una linea sottile che serpeggia sulla superficie: 0 sulla linea.
fn crack(p: Vec2, s: u32) -> f32 {
    (lump(p, s) - 0.5).abs() * 2.0
}

// ---------------------------------------------------------------------- sacche

/// Sacca di carne gonfia, tenuta giù da tendini e chiusa in cima da tre labbra d'osso.
fn bag(p: Vec3) -> Hit {
    let a = p.z.atan2(p.x);
    let c = vec3(0.0, 0.60, 0.0);
    let wave = strands(a + 0.5 * p.y + 0.25 * (p.y * 7.0 + a * 2.0).sin(), p.y * 2.3, 9.0);
    let fold = 0.028 * (a * 5.0 + p.y * 3.0).sin();
    let belly = ell(p, c, vec3(0.50, 0.58, 0.50)) - fold - wave * 0.014;
    let neck = cap(p, vec3(0.0, 1.0, 0.0), vec3(0.05, 1.28, 0.03), 0.22, 0.13);
    let mut d = blend(belly, neck, 0.10);
    // bozzi: qualcosa dentro spinge per uscire
    for k in 0..6 {
        let b = k as f32 * TAU / 6.0 + rnd(k, 1);
        let at = c + vec3(b.cos() * 0.42, (rnd(k, 2) - 0.55) * 0.55, b.sin() * 0.42);
        d = blend(d, p.distance(at) - 0.12 - 0.06 * rnd(k, 3), 0.09);
    }
    // è un guscio: dentro è vuota, foderata di sporco
    // lo sporco le sale addosso dal basso, e le vene lo portano su
    let climb = 0.34 + 0.10 * (a * 3.0).sin() + 0.07 * (a * 7.0 + 1.0).sin();
    let vein = (a * 3.0 + p.y * 2.0 + 0.8 * (p.y * 6.0).sin()).sin().abs() < 0.13 && p.y < 1.05;
    let skin = match meat(d, -wave, 0.035, mat::MUSCLE) {
        _ if d < -0.09 || p.y < climb => mat::FILTH,
        _ if vein => mat::VEIN,
        m => m,
    };
    d = d.max(-0.15 - d);
    let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
    // tendini che la ancorano
    for k in 0..7 {
        let b = k as f32 * TAU / 7.0 + 0.3;
        let w = vec3(b.cos(), 0.0, b.sin());
        let r = cap(p, w * 0.44 + Vec3::Y * 0.52, w * 0.74 - Vec3::Y * 0.06, 0.075, 0.05);
        if r < 0.0 && out.1 > 0.0 {
            out.0 = mat::SINEW;
        }
        out.1 = blend(out.1, r, 0.05);
        if out.1 < 0.0 && out.0 == mat::AIR {
            out.0 = mat::SINEW;
        }
    }
    for k in 0..3 {
        let b = k as f32 * TAU / 3.0 + 0.9;
        let w = vec3(b.cos(), 0.0, b.sin());
        let base = vec3(0.05, 1.18, 0.03) + w * 0.13;
        let d = horn(p, base, base + w * 0.17 + Vec3::Y * 0.14, base + w * 0.02 + Vec3::Y * 0.34, 0.055);
        out = add(out, mat::BONE, d);
    }
    out
}

pub fn sac(size: f32) -> Grid {
    kept("sacca", (size * 100.0) as u32, || {
        let (lo, hi) = (vec3(-0.90, -0.10, -0.90), vec3(0.90, 1.70, 0.90));
        let vox = if size > 1.2 { 0.06 } else { 0.05 };
        let mut g = Grid::sculpt(lo * size, hi * size, vox, |p| {
            let (m, d) = bag(p / size);
            (m, d * size)
        });
        g.tidy();
        g
    })
}

// ------------------------------------------------------------------------ ossa

pub const RIB_FOOT: Vec3 = Vec3::new(0.62, 0.0, 0.40);

/// Una costola gigante piantata a terra, che si curva verso +x.
pub fn rib(tall: f32, seed: u32) -> Grid {
    kept("costola", seed * 1000 + (tall * 100.0) as u32, || {
        let h = |k: i32| hash3(IVec3::new(k, 1, 1), seed);
        let foot = RIB_FOOT;
        let bent = 0.45 + 0.10 * h(1);
        let (a, b, c) = (foot, foot + vec3(-0.30, tall * 0.62, 0.0), foot + vec3(bent, tall, 0.0));
        let r = 0.15 + tall * 0.036;
        // una su quattro è spezzata
        let snap = if seed % 4 == 3 { tall * 0.66 } else { 99.0 };
        let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
        sound(Grid::sculpt(Vec3::ZERO, vec3(1.9, tall + 0.2, foot.z * 2.0), prop::VOX, |p| {
            let mut d = horn(p, a, b, c, r);
            // spezzata: moncone a schegge
            d = d.max(p.y - snap - 0.35 * lump(vec2(p.x, p.z) * 9.0, seed));
            let mut out = add((mat::AIR, 9.0), mat::BONE, d);
            // speroni sul dorso
            for k in 0..3 {
                let t = 0.24 + 0.17 * k as f32;
                let o = on(t);
                let s = r * (1.0 - t);
                let e = horn(
                    p,
                    o - Vec3::X * s * 0.4,
                    o + vec3(-s * 1.6, 0.02, 0.0),
                    o + vec3(-s * 2.0 - 0.07, 0.24, 0.0),
                    s * 0.55,
                );
                out = add(out, mat::BONE, if o.y < snap { e } else { 9.0 });
            }
            // legacci di tendine
            for (t, w) in [(0.17, 0.09), (0.33 + 0.1 * h(3), 0.06)] {
                let o = on(t);
                let lean = (p.z - o.z) * 0.5 + (p.x - o.x) * 0.3 * (h(4) - 0.5);
                let ring = vec2(p.x - o.x, p.z - o.z).length() - r * (1.0 - t).powf(0.8) - 0.035;
                out = add(out, mat::SINEW, both(ring, (p.y - o.y - lean).abs() - w));
            }
            // radice larga di carne: è ciò che la tiene in equilibrio
            let q = p - foot;
            let ang = q.z.atan2(q.x);
            let wave = strands(ang, q.y * 2.0, 6.0);
            let root = ell(p, foot + vec3(0.12, 0.0, 0.0), vec3(0.72, 0.36 + 0.05 * tall, 0.38)) - 0.03 * wave;
            if root < 0.0 && out.1 > 0.0 {
                out.0 = if q.y < 0.10 + 0.06 * (ang * 4.0).sin() {
                    mat::FILTH
                } else {
                    meat(root, -wave, 0.03, mat::MUSCLE)
                };
            }
            out.1 = out.1.min(root);
            out
        }))
    })
}

pub const SPINE_MID: Vec3 = Vec3::new(1.70, 0.0, 0.48);

/// Colonna vertebrale mezza sepolta: vertebre con spina dorsale e apofisi, legate da un tendine.
pub fn spine(seed: u32) -> Grid {
    kept("vertebre", seed, || {
        const N: i32 = 8;
        let at = |k: f32| {
            let u = k / (N - 1) as f32;
            vec3(0.28 + 2.84 * u, 0.13 + 0.16 * (u * 3.1).sin(), 0.48 + 0.13 * (u * 5.0 + seed as f32).sin())
        };
        sound(Grid::sculpt(Vec3::ZERO, vec3(3.4, 1.15, 0.96), prop::VOX * 0.75, |p| {
            let mut out = (mat::AIR, 9.0);
            let k0 = ((p.x - 0.28) / 2.84 * (N - 1) as f32).round() as i32;
            for k in (k0 - 1).max(0)..=(k0 + 1).min(N - 1) {
                let c = at(k as f32);
                // grandi in mezzo, piccole in coda
                let s = 0.62 + 0.42 * (k as f32 / (N - 1) as f32 * 3.0 + 0.2).sin().max(0.0);
                let q = p - c;
                // corpo a rocchetto: più stretto in mezzo
                let round = vec2(q.y, q.z).length() - s * (0.135 + 0.9 * q.x * q.x);
                out = add(out, mat::BONE, both(round, q.x.abs() - 0.125 * s));
                let lean = 0.10 * (hash3(IVec3::new(k, 3, 0), seed) - 0.3);
                let tip = c + vec3(0.14 + lean, 0.62 * s, 0.0);
                out = add(out, mat::BONE, horn(p, c, c + vec3(0.02, 0.34 * s, 0.0), tip, 0.085 * s));
                for e in [-1.0, 1.0] {
                    let end = c + vec3(0.08, 0.02, e * 0.36 * s);
                    out = add(out, mat::BONE, horn(p, c, c + vec3(0.0, 0.14, e * 0.2) * s, end, 0.065 * s));
                }
            }
            let mut cord = 9.0f32;
            for k in 0..N - 1 {
                cord = cord.min(cap(p, at(k as f32), at(k as f32 + 1.0), 0.07, 0.07));
            }
            if out.1 > 0.0 {
                out = add(out, mat::SINEW, cord);
            }
            // terra e sporco che la trattengono
            let bed = both(p.y - 0.10 - 0.05 * (p.x * 5.0).sin(), (p.z - 0.48).abs() - 0.22 - 0.06 * (p.x * 7.0).cos());
            let bed = both(bed, (p.x - 1.7).abs() - 1.5);
            if out.1 > 0.0 {
                out = add(out, mat::FILTH, bed);
            }
            out
        }))
    })
}

pub const EGGS_MID: Vec3 = Vec3::new(0.85, 0.0, 0.85);

/// Covata: uova di carne strette in un nido di tendini. Qualcuna è già aperta.
pub fn eggs(seed: u32) -> Grid {
    kept("uova", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 5, 2), seed * 10 + s);
        let n = 6 + (seed % 3) as i32;
        let egg: Vec<(Vec3, f32, bool)> = (0..n)
            .map(|k| {
                let a = k as f32 * 2.4 + h(k, 1) * 0.5;
                let r = if k == 0 { 0.0 } else { 0.30 + 0.20 * h(k, 2) };
                let s = if k == 0 { 0.30 } else { 0.14 + 0.11 * h(k, 3) };
                (EGGS_MID + vec3(a.cos() * r, s * 0.85, a.sin() * r), s, k % 3 == 2)
            })
            .collect();
        sound(Grid::sculpt(Vec3::ZERO, vec3(1.7, 0.95, 1.7), prop::VOX * 0.625, |p| {
            let mut out = (mat::AIR, 9.0);
            for (c, s, open) in &egg {
                let q = (p - c) / s;
                let a = q.z.atan2(q.x);
                let wave = strands(a, q.y * 0.6, 5.0);
                let mut d = ell(p, *c, vec3(0.82, 1.25, 0.82) * *s) - wave * 0.008;
                let slit = (a * 1.5).sin().abs();
                let mut m = if q.y > 0.25 && slit < 0.16 + 0.1 * q.y { mat::VEIN } else { mat::FLESH };
                if *open {
                    // guscio vuoto con l'orlo strappato
                    d = d.max(-(d + 0.05)).max((q.y - 0.55 - 0.3 * (a * 3.0).sin()) * s);
                    m = if d > -0.02 { mat::SINEW } else { mat::MAW };
                }
                out = add(out, m, d);
            }
            let q = p - EGGS_MID;
            let (r, a) = (vec2(q.x, q.z).length(), q.z.atan2(q.x));
            let bed = both(q.y - 0.10 - 0.05 * (a * 5.0).sin(), r - 0.62 - 0.10 * (a * 4.0 + 1.0).sin());
            if out.1 > 0.0 {
                out = add(out, mat::FILTH, bed);
            }
            // tendini tesi da un uovo al bordo
            for k in 0..6 {
                let b = k as f32 * TAU / 6.0 + 0.4;
                let w = vec3(b.cos(), 0.0, b.sin());
                let hi = 0.30 + 0.10 * h(k, 7);
                let t = cap(p, EGGS_MID + w * 0.20 + Vec3::Y * hi, EGGS_MID + w * 0.74, 0.035, 0.05);
                if out.1 > 0.0 {
                    out = add(out, mat::SINEW, t);
                }
            }
            out
        }))
    })
}

pub const WRECK_MID: Vec3 = Vec3::new(1.2, 0.0, 0.7);

/// Un pilastro di cemento armato inghiottito: spigoli netti e ferri fuori, carne che gli sale addosso.
pub fn wreck() -> Grid {
    kept("relitto", 0, || {
        let turn = Quat::from_rotation_z(0.42) * Quat::from_rotation_x(0.12);
        let mid = vec3(1.15, 0.55, 0.70);
        sound(Grid::sculpt(Vec3::ZERO, vec3(2.9, 2.0, 1.4), prop::VOX * 0.75, |p| {
            let q = turn.inverse() * (p - mid);
            // la testa è rotta di sbieco
            let end = 0.75 + 0.22 * q.y + 0.10 * lump(vec2(q.y, q.z) * 7.0, 3);
            let slab = both(bx(q, Vec3::ZERO, vec3(1.3, 0.26, 0.26), 0.02), q.x - end);
            let mut out = add((mat::AIR, 9.0), mat::CONCRETE, slab);
            for (k, (y, z)) in [(-0.17, -0.17), (-0.17, 0.17), (0.17, -0.17), (0.17, 0.17)].into_iter().enumerate() {
                let far = 0.98 + 0.12 * k as f32;
                let bend = vec3(far, y + 0.05 * k as f32 - 0.14, z * 1.2);
                let rod = cap(q, vec3(-0.6, y, z), vec3(0.72, y, z), 0.042, 0.042);
                out = add(out, mat::IRON, rod.min(cap(q, vec3(0.72, y, z), bend, 0.042, 0.042)));
            }
            // carne che lo avvolge
            for k in 0..4 {
                let x = -0.55 + 0.36 * k as f32;
                let ring = bx(q, vec3(x + q.y * 0.35, 0.0, 0.0), vec3(0.05 + 0.02 * k as f32, 0.31, 0.31), 0.09);
                if out.1 > 0.0 {
                    out = add(out, if k % 2 == 0 { mat::SINEW } else { mat::MUSCLE }, ring);
                }
            }
            let a = (p.z - 0.7).atan2(p.x - 1.0);
            let wave = strands(a, p.y * 2.0, 6.0);
            let heap = ell(p, vec3(0.85, 0.0, 0.70), vec3(0.80, 0.52, 0.60)) - 0.03 * wave;
            if heap < 0.0 && out.1 > 0.0 {
                out.0 =
                    if p.y < 0.16 + 0.07 * (a * 4.0).sin() { mat::FILTH } else { meat(heap, -wave, 0.03, mat::MUSCLE) };
            }
            out.1 = out.1.min(heap);
            out
        }))
    })
}

pub const MOUND_MID: Vec3 = Vec3::new(1.6, 0.0, 1.6);

/// Il cumulo al centro: due corone di denti attorno a una bocca vuota, con radici che si allungano fuori.
pub fn mound() -> Grid {
    kept("cumulo", 0, || {
        sound(Grid::sculpt(Vec3::ZERO, vec3(3.2, 1.15, 3.2), prop::VOX, |p| {
            let q = p - MOUND_MID;
            let (r, a) = (vec2(q.x, q.z).length(), q.z.atan2(q.x));
            let c = vec3(a.cos() * 0.86, 0.12, a.sin() * 0.86);
            let wave = strands(a * 2.0 + 0.3 * (r * 9.0).sin(), r * 4.0, 5.0);
            let mut d = ((q - c) / vec3(1.0, 1.25, 1.0)).length() - 0.40 - 0.05 * (a * 5.0).sin() - wave * 0.02;
            for k in 0..7 {
                let b = k as f32 * TAU / 7.0 + 0.3 * rnd(k, 8);
                let (w, s) = (vec3(b.cos(), 0.0, b.sin()), vec3(-b.sin(), 0.0, b.cos()));
                let knee = w * 1.22 + s * 0.12 * (rnd(k, 9) - 0.5) + Vec3::Y * 0.10;
                let arm = cap(q, w * 0.9 + Vec3::Y * 0.30, knee, 0.17, 0.10);
                d = blend(d, arm.min(cap(q, knee, w * 1.52 + s * 0.2 * (rnd(k, 9) - 0.5), 0.10, 0.05)), 0.10);
            }
            let vein = crack(vec2(a * 2.0, q.y * 3.0 + r * 2.0), 6) < 0.10;
            let skin = match meat(d, -wave, 0.03, mat::MUSCLE) {
                _ if q.y < 0.20 + 0.08 * (a * 4.0).sin() || r < 0.62 => mat::FILTH,
                _ if vein => mat::VEIN,
                m => m,
            };
            let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
            for (n, r0, long, s, up) in [(13.0, 0.72, 0.30, 0.070, 0.46), (9.0, 0.98, 0.42, 0.085, 0.50)] {
                // la corona di dentro chiude, quella di fuori si apre
                let open = if n < 10.0 { 0.18 } else { -0.34 };
                let b = (a / TAU * n).round() * TAU / n;
                let w = vec3(b.cos(), 0.0, b.sin());
                let base = w * r0 + Vec3::Y * up;
                let mut e = horn(q, base, base + Vec3::Y * long * 0.7 - w * 0.05, base + Vec3::Y * long + w * open, s);
                if n < 10.0 && (b / TAU * n).round() as i32 % 3 == 0 {
                    e = 9.0;
                }
                out = add(out, mat::BONE, e);
            }
            out
        }))
    })
}

// ---------------------------------------------------------------------- guglia

pub const SPIRE_MID: Vec3 = Vec3::new(1.9, 0.0, 1.9);

/// Raggio della guglia a una certa altezza.
pub fn spire_r(y: f32) -> f32 {
    0.40 + 0.75 * (-y * 1.05).exp() + 0.16 * (y * 2.3 + 0.6).sin().max(0.0) + 0.10 * (y - 4.0).max(0.0)
}

/// Torre di carne attorcigliata attorno a un'anima d'osso, con anelli di spine e una corona in cima.
pub fn spire() -> Grid {
    kept("guglia", 0, || {
        const TOP: f32 = 5.0;
        sound(Grid::sculpt(Vec3::ZERO, vec3(3.8, 6.4, 3.8), prop::VOX, |p| {
            let q = p - SPIRE_MID;
            let y = q.y;
            // il fusto ondeggia appena
            let sway = vec2((y * 1.3).sin(), (y * 0.9).cos() - 1.0) * 0.07;
            let f = vec2(q.x, q.z) - sway;
            let (r, a) = (f.length(), f.y.atan2(f.x));
            let twist = a + y * 0.95;
            let wave = strands(twist + 0.2 * (y * 3.0).sin(), y * 0.8, 9.0);
            let lobes = 0.075 * (twist * 5.0).cos();
            let mut d = (r - spire_r(y) - lobes - wave * 0.025) * 0.8;
            for k in 0..5 {
                // contrafforti alla base
                let b = k as f32 * TAU / 5.0 + 0.5;
                let w = vec3(b.cos(), 0.0, b.sin());
                d = blend(d, cap(q, w * 1.62 - Vec3::Y * 0.05, w * 0.42 + Vec3::Y * 1.35, 0.16, 0.12), 0.16);
            }
            d = both(d, y - TOP);
            let skin = match meat(d, -wave, 0.035, mat::MUSCLE) {
                _ if y < 0.45 + 0.22 * (a * 3.0).sin() + 0.1 * (a * 8.0).sin() => mat::FILTH,
                _ if (twist * 2.5 + 0.7).sin().abs() < 0.09 => mat::VEIN,
                m => m,
            };
            let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
            if d < 0.0 && r < 0.27 {
                out.0 = mat::BONE;
            }
            // anelli di spine rivolte in su
            for (k, h) in [1.15f32, 2.15, 3.05, 3.85].into_iter().enumerate() {
                let n = 7.0 - k as f32 * 0.5;
                let n = n.floor();
                let b = ((a - k as f32 * 0.4) / TAU * n).round() * TAU / n + k as f32 * 0.4;
                let w = vec3(b.cos(), 0.0, b.sin());
                let o = vec3((h * 1.3).sin(), 0.0, (h * 0.9).cos() - 1.0) * 0.07;
                let base = o + w * (spire_r(h) - 0.08) + Vec3::Y * h;
                let e = horn(q, base, base + w * 0.26 + Vec3::Y * 0.05, base + w * 0.34 + Vec3::Y * 0.42, 0.085);
                out = add(out, mat::BONE, e);
            }
            // corona
            let b = (a / TAU * 6.0).round() * TAU / 6.0;
            let w = vec3(b.cos(), 0.0, b.sin());
            let base = w * 0.36 + Vec3::Y * (TOP - 0.15);
            let long = 0.85 + 0.25 * (b * 2.0).sin();
            let e = horn(q, base, base + w * 0.36 + Vec3::Y * 0.4, base + w * 0.10 + Vec3::Y * long, 0.13);
            add(out, mat::BONE, e)
        }))
    })
}

// ----------------------------------------------------------------------- volta

/// Volta sopra una buca: una crosta gonfia con qualche sfiatatoio, foderata di carne, retta da colonne.
/// Restituisce anche dov'è, nella griglia, il centro della buca a quota zero.
pub fn vault(pit: &Pit, big: bool) -> (Grid, Vec3) {
    let edge = pit.r + 1.0;
    let half = ((edge + 0.2) / COARSE).ceil() * COARSE;
    let mid = vec3(half, pit.deep + 0.12, half);
    let across = pit.dir.cross(Vec3::Y);
    let face = pit.dir.z.atan2(pit.dir.x);
    let polar = |a: f32, r: f32| vec2((face + a).cos(), (face + a).sin()) * r;
    let posts: Vec<Vec2> = if big {
        vec![polar(0.85, 3.3), polar(2.25, 3.9), polar(3.9, 3.5), polar(-0.9, 3.4), polar(0.46, 6.9), polar(-0.46, 6.9)]
    } else {
        vec![]
    };
    let holes: Vec<(Vec2, f32)> = if big {
        vec![(polar(3.0, 1.9), 0.85), (polar(1.5, 5.2), 0.55), (polar(-1.7, 4.9), 0.65)]
    } else {
        vec![(polar(2.6, 1.0), 0.55)]
    };
    let swell = if big { 1.25 } else { 0.75 };
    let make = || {
        let top = |q: Vec2| {
            let r = q.length() / edge;
            let bulge = swell * (1.0 - r * r).max(0.0).powf(0.8);
            let near = holes.iter().map(|(c, w)| q.distance(*c) - w).fold(9.0, f32::min);
            // orli rialzati attorno agli sfiatatoi
            bulge + 0.10 + 0.26 * (lump(q * 0.8, 40) - 0.5) + 0.34 * (-(near / 0.42).powi(2)).exp()
        };
        let thick = |q: Vec2| 0.40 + 0.18 * lump(q * 0.7, 41) + 0.10 * (q.length() / edge);
        Grid::sculpt(Vec3::ZERO, vec3(half * 2.0, mid.y + swell + 0.6, half * 2.0), COARSE, |p| {
            let v = p - mid;
            let q = vec2(v.x, v.z);
            let r = q.length();
            let (hi, th) = (top(q), thick(q));
            let up = v.y - hi;
            let hole = holes.iter().map(|(c, w)| w - q.distance(*c)).fold(-9.0, f32::max);
            let shell = up.max(hi - th - v.y).max(r - edge + 0.12 * (q.y.atan2(q.x) * 9.0).sin()).max(hole);
            let vein = crack(q * 0.55, 43) < 0.055 && crack(q * 0.3, 44) > 0.25;
            let m = if up > -0.24 {
                if vein && r < edge - 0.8 { mat::VEIN } else { mat::CRUST }
            } else if up < 0.20 - th {
                // il soffitto da sotto: carne e vene
                if crack(q * 0.8, 45) < 0.10 { mat::VEIN } else { mat::FLESH }
            } else {
                mat::CRUST
            };
            let mut out = (if shell < 0.0 { m } else { mat::AIR }, shell);
            if up > 0.4 {
                return out;
            }
            for (k, c) in posts.iter().enumerate() {
                let far = q.distance(*c);
                if far > 1.7 {
                    continue;
                }
                let (lo, up) = (-mid.y, top(*c) - 0.3);
                let u = ((v.y - lo) / (up - lo) * 2.0 - 1.0).clamp(-1.0, 1.0);
                let a = (q.y - c.y).atan2(q.x - c.x) + v.y * 0.7;
                let wave = strands(a, v.y * 0.8, 6.0);
                let d = far - 0.34 - 0.62 * u.abs().powi(4) - 0.06 * (a * 4.0 + k as f32).cos() - 0.03 * wave;
                let d = d.max(v.y - up - 0.1);
                let core = far < 0.24;
                let skin = if core {
                    mat::BONE
                } else if (a * 2.0).sin().abs() < 0.14 {
                    mat::VEIN
                } else if (a * 3.0 + 1.0 + 0.4 * (v.y * 2.0).sin()).sin() > 0.90 {
                    // corde di tendine che salgono intere da terra al soffitto
                    mat::SINEW
                } else {
                    mat::MUSCLE
                };
                if d < 0.0 && (out.1 > 0.0 || core) {
                    out.0 = skin;
                }
                out.1 = blend(out.1, d, 0.25);
                if out.1 < 0.0 && out.0 == mat::AIR {
                    out.0 = mat::MUSCLE;
                }
            }
            // la bocca: denti che pendono dall'arco sopra la rampa
            let (u, w) = (q.dot(vec2(pit.dir.x, pit.dir.z)), q.dot(vec2(across.x, across.z)));
            if u > 0.0 && w.abs() < pit.wide * 0.5 + 1.0 {
                let gap = 0.62;
                for n in [(w / gap).floor(), (w / gap).ceil()] {
                    let side = n * gap;
                    if side.abs() > pit.wide * 0.5 + 0.5 {
                        continue;
                    }
                    let long = if big { 1.15 } else { 0.55 } * (0.65 + 0.35 * hash3(IVec3::new(n as i32, 2, 9), 5));
                    let deep = (edge * edge - side * side).sqrt() - 0.45;
                    let at = vec3(deep, -0.10, side);
                    let e = horn(
                        vec3(u, v.y, w),
                        at,
                        at + vec3(0.10, -long * 0.6, 0.0),
                        at + vec3(-0.12, -long, 0.0),
                        0.23,
                    );
                    out = add(out, mat::BONE, e);
                }
            }
            // gocce di carne dal soffitto
            let c = (q / 1.3).round();
            let n = IVec3::new(c.x as i32, c.y as i32, 4);
            if hash3(n, 8) < 0.45 {
                let o = c * 1.3 + (vec2(hash3(n, 9), hash3(n, 10)) - 0.5) * 0.5;
                if o.length() < pit.r - 1.0 && holes.iter().all(|(h, w)| h.distance(o) > w + 0.5) {
                    let y = top(o) - 0.45;
                    let long = 0.25 + 0.45 * hash3(n, 11);
                    let d = cap(v, vec3(o.x, y, o.y), vec3(o.x, y - long, o.y), 0.24, 0.07);
                    if out.1 > 0.0 {
                        out = add(out, mat::MUSCLE, d);
                    }
                }
            }
            out
        })
    };
    let name = if big { "volta grande" } else { "volta piccola" };
    let g = kept(name, ((face + 9.0) * 100.0) as u32, || {
        let mut g = make();
        g.tidy();
        g
    });
    (g, mid)
}

/// Un esemplare di ogni forma ripetuta, per la grafica, che ne prepara la superficie all'avvio.
pub fn samples() -> Vec<Grid> {
    [0.65, 1.0, 1.45].map(sac).into()
}
