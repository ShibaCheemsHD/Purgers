//! Le forme dei nidi: ossa, uova, guglia, volta. Ognuna si scolpisce una volta e poi si copia.
use super::flayed::{meat, strands};
use super::model::{add, blend, both, bx, cap, ell, horn, tube};
use super::prop::{self, Prop};
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Mutex;

static DONE: Mutex<Option<HashMap<(&'static str, u32), Grid>>> = Mutex::new(None);
/// Tutto ciò che è già stato scolpito qui e nei posti: vale per ogni zona.
pub fn common() -> Vec<Grid> {
    let mut all: Vec<Grid> = DONE.lock().unwrap_or_else(|e| e.into_inner()).iter().flat_map(|d| d.values().cloned()).collect();
    all.extend(super::outpost::all());
    all
}
fn kept(name: &'static str, seed: u32, make: impl FnOnce() -> Grid) -> Grid {
    let open = || DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = open().get_or_insert_default().get(&(name, seed)) {
        return g.clone();
    }
    // si scolpisce a porta aperta: intanto un altro processore può farne un'altra
    let g = make();
    open().get_or_insert_default().entry((name, seed)).or_insert(g).clone()
}

/// Scolpisce in parallelo le forme, così il campo prova nasce prima.
pub fn warm(lids: Vec<Lid>) {
    warm_on(std::thread::available_parallelism().map_or(2, |n| n.get()), lids);
}
/// Le forme uguali per ogni zona, mentre si guarda il menu: solo qualche processore, gli altri disegnano.
pub fn early(work: usize) {
    warm_on(work, vec![]);
}
fn warm_on(work: usize, lids: Vec<Lid>) {
    let jobs: Vec<Box<dyn Fn() + Send + Sync>> = vec![
        Box::new(super::supply::warm),
        Box::new(|| _ = great_skull()),
        Box::new(|| _ = super::throat::samples()),
        Box::new(|| (0..3).for_each(|k| _ = great_bay(k))),
        Box::new(|| _ = thing(Thing::Spire, 0, 2.0)),
        Box::new(|| (0..3).for_each(|k| _ = husk(k))),
        Box::new(|| (0..5).for_each(|k| _ = spur(k))),
        Box::new(|| (0..5).for_each(|k| _ = boulder(k))),
        Box::new(|| _ = mound()),
        Box::new(|| _ = maw()),
        Box::new(|| _ = wreck()),
        Box::new(|| (0..5).for_each(|k| _ = spine(k))),
        Box::new(|| (0..5).for_each(|k| _ = eggs(k))),
        Box::new(|| (0..3).for_each(|k| _ = heap(k))),
        Box::new(|| (0..4).for_each(|k| _ = pods(k))),
        Box::new(|| (0..4).for_each(|k| _ = stalks(k))),
        Box::new(|| (0..3).for_each(|k| _ = veil(k))),
    ];
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..work {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    // prima le forme più lente
                    if let Some(j) = jobs.get(k) {
                        j();
                    } else if let Some(l) = lids.get(k - jobs.len()) {
                        roof(l);
                    } else {
                        break;
                    }
                }
            });
        }
    });
}

/// Toglie le punte che non toccano il resto: cadrebbero appena qualcuno guarda.
pub(super) fn sound(g: Grid) -> Grid {
    let mut p = Prop::new(0, Vec3::ZERO, 0.0, g);
    p.body.grid.tidy();
    for i in p.check().loose {
        p.body.grid.remove(i);
    }
    p.body.grid
}

/// Come `sound`, per una forma fatta di pezzi posati ognuno per conto suo: cade solo ciò che non tocca terra.
pub(super) fn scattered(g: Grid) -> Grid {
    let mut p = Prop::new(0, Vec3::ZERO, 0.0, g);
    for i in p.check().loose {
        p.body.grid.remove(i);
    }
    p.body.grid
}

/// Una forma `s` volte più grande, tenuta da parte come le altre: le copie condividono la superficie.
fn grown(name: &'static str, seed: u32, s: f32, make: impl FnOnce() -> Grid) -> Grid {
    kept(name, seed * 100 + (s * 10.0).round() as u32, || {
        let mut g = make().scaled(s);
        // cresciute pesano di più: le punte che cedono si levano subito, invece di cadere in testa a qualcuno
        for _ in 0..4 {
            g = sound(g);
            let weak = Prop::new(0, Vec3::ZERO, 0.0, g.clone()).check().crushed;
            if weak.is_empty() || weak.len() > 20 {
                break;
            }
            weak.into_iter().for_each(|i| _ = g.remove(i));
        }
        g
    })
}
/// Zanna o costola di qualunque altezza: oltre i quattro metri cresce anche in spessore.
pub fn tusk(tall: f32, seed: u32) -> (Grid, Vec3) {
    let s = (tall / 4.0).max(1.0);
    let s = (s * 2.0).round() / 2.0;
    let short = (tall / s * 2.0).round() / 2.0;
    let key = seed * 1000 + (short * 100.0) as u32;
    if s <= 1.0 { (rib(short, seed), RIB_FOOT) } else { (grown("zanna", key, s, || rib(short, seed)), RIB_FOOT * s) }
}
/// Le cose che riempiono un nido.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Eggs,
    Pods,
    Stalks,
    Heap,
    Spine,
    Wreck,
    Mound,
    Spire,
    Husk,
    Spur,
    Boulder,
}
/// Una cosa a una certa taglia, e dove poggia nella sua griglia.
pub fn thing(t: Thing, seed: u32, s: f32) -> (Grid, Vec3) {
    use Thing::*;
    let (name, foot, k): (_, _, u32) = match t {
        Eggs => ("uova+", EGGS_MID, 5),
        Pods => ("grappolo+", PODS_MID, 4),
        Stalks => ("dita+", STALKS_MID, 4),
        Heap => ("mucchio+", HEAP_MID, 3),
        Spine => ("vertebre+", SPINE_MID, 5),
        Wreck => ("relitto+", WRECK_MID, 1),
        Mound => ("cumulo+", MOUND_MID, 1),
        Spire => ("guglia+", SPIRE_MID, 1),
        Husk => ("carogna+", HUSK_MID, 3),
        Spur => ("spuntone+", SPUR_MID, 5),
        Boulder => ("masso+", BOULDER_MID, 5),
    };
    let seed = seed % k;
    let make = || match t {
        Eggs => eggs(seed),
        Pods => pods(seed),
        Stalks => stalks(seed),
        Heap => heap(seed),
        Spine => spine(seed),
        Wreck => wreck(),
        Mound => mound(),
        Spire => spire(),
        Husk => husk(seed),
        Spur => spur(seed),
        Boulder => boulder(seed),
    };
    if s == 1.0 { (make(), foot) } else { (grown(name, seed, s, make), foot * s) }
}
/// Bocca e velo di una galleria larga `wide`.
pub fn gate(wide: f32) -> (Grid, Vec3) {
    let s = (wide / 5.0 * 5.0).round() / 5.0;
    (grown("fauci+", 0, s, maw), MAW_MID * s)
}
pub fn drape(wide: f32, seed: u32) -> (Grid, Vec3) {
    let s = (wide / 4.2 * 5.0).round() / 5.0;
    (grown("velo+", seed % 3, s, || veil(seed % 3)), VEIL_MID * s)
}
/// Campata e cranio della bestia, alla scala dell'ossario.
pub const BEAST: f32 = 2.2;
pub fn great_bay(seed: u32) -> (Grid, Vec3) {
    (grown("campata+", seed, BEAST, || bay(seed)), BAY_MID * BEAST)
}
pub fn great_skull() -> (Grid, Vec3) {
    (grown("cranio+", 0, BEAST, skull), SKULL_MID * BEAST)
}

fn rnd(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 21, 0), s)
}
/// Distanza da una linea sottile che serpeggia sulla superficie: 0 sulla linea.
fn crack(p: Vec2, s: u32) -> f32 {
    (lump(p, s) - 0.5).abs() * 2.0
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

/// Una volta: copre una stanza rotonda o un tratto di galleria.
#[derive(Clone, Debug)]
pub struct Lid {
    /// Mezza lunghezza del tratto dritto, lungo x: zero se copre una stanza.
    pub long: f32,
    /// Dal centro al bordo, compreso ciò che poggia sul terreno attorno.
    pub wide: f32,
    /// Quanto è profondo sotto: le colonne arrivano fin lì. Senza colonne non conta.
    pub deep: f32,
    pub posts: Vec<Vec2>,
    /// Sfiatatoi: centro e raggio.
    pub holes: Vec<(Vec2, f32)>,
    pub seed: u32,
}

/// Una crosta gonfia con qualche sfiatatoio, foderata di carne, retta dai bordi e dalle colonne.
/// Restituisce anche dov'è, nella griglia, il centro a quota zero.
pub fn roof(l: &Lid) -> (Grid, Vec3) {
    // più è larga, più è spesso tutto ciò che la regge, e più è grosso il cubetto
    let vox = (0.11 + 0.0102 * l.wide).clamp(0.16, 0.40);
    let fat = (l.wide / 12.0).max(1.0);
    // sotto la fodera serve spazio per ciò che pende
    let low = if l.posts.is_empty() { 2.4 } else { l.deep + 0.6 };
    let round = |v: f32| (v / vox).ceil() * vox;
    let mid = vec3(round(l.long + l.wide + 0.2), round(low), round(l.wide + 0.2));
    let swell = 0.35 + 0.10 * l.wide;
    let seed = l.seed;
    let inside = |q: Vec2| l.wide - vec2((q.x.abs() - l.long).max(0.0), q.y).length();
    let make = || {
        let top = |q: Vec2| {
            let r = (1.0 - inside(q) / l.wide).max(0.0);
            let bulge = swell * (1.0 - r * r).max(0.0).powf(0.8);
            let near = l.holes.iter().map(|(c, w)| q.distance(*c) - w).fold(9.0, f32::min);
            // orli rialzati attorno agli sfiatatoi
            bulge + 0.10 + 0.26 * (lump(q * 0.8, 40 + seed) - 0.5) + 0.34 * (-(near / 0.42).powi(2)).exp()
        };
        let thick = |q: Vec2| {
            (0.44 + 0.20 * lump(q * 0.7, 41 + seed) + 0.12 * (1.0 - inside(q) / l.wide)) * (0.55 + 0.45 * fat)
        };
        Grid::sculpt(Vec3::ZERO, vec3(mid.x * 2.0, mid.y + swell + 0.7, mid.z * 2.0), vox, |p| {
            let v = p - mid;
            let q = vec2(v.x, v.z);
            let ins = inside(q);
            let (hi, th) = (top(q), thick(q));
            let up = v.y - hi;
            let hole = l.holes.iter().map(|(c, w)| w - q.distance(*c)).fold(-9.0, f32::max);
            let ragged = 0.14 * (q.x * 2.3).sin() + 0.12 * (q.y * 2.9).sin();
            let shell = up.max(hi - th - v.y).max(ragged - ins).max(hole);
            let vein = crack(q * 0.55, 43 + seed) < 0.055 && crack(q * 0.3, 44) > 0.25;
            let m = if up > -0.24 {
                if vein && ins > 0.8 { mat::VEIN } else { mat::CRUST }
            } else if up < 0.20 - th {
                // il soffitto da sotto: carne e vene
                if crack(q * 0.8, 45 + seed) < 0.10 { mat::VEIN } else { mat::FLESH }
            } else {
                mat::CRUST
            };
            let mut out = (if shell < 0.0 { m } else { mat::AIR }, shell);
            if up > 0.4 + 0.2 * fat {
                return out;
            }
            // nervature d'osso sotto la volta, una ogni due metri e mezzo
            let near = (q.x / 2.5).round() * 2.5;
            if l.long > 0.0 && ins > 0.0 && hole < -0.2 {
                let d = vec2(q.x - near, (v.y - (hi - th)) * 0.8).length() - 0.17;
                out = add(out, mat::BONE, d);
            }
            // sotto le sale grandi le nervature partono dal centro come in una cupola, e si biforcano
            if !l.posts.is_empty() && ins > 0.0 && hole < -0.15 {
                let (far, a) = (q.length(), q.to_angle());
                let n = if far > l.wide * 0.52 { 22.0 } else { 11.0 };
                let off = (a * n / TAU - (a * n / TAU).round()) * TAU / n + 0.05 * (far * 0.7).sin();
                let rib = vec2(off * far, (v.y - (hi - th)) * 0.8).length() - (0.20 + 0.10 * fat);
                let hoop = [0.30, 0.62].map(|k| vec2(far - k * l.wide, (v.y - (hi - th)) * 0.8).length());
                out = add(out, mat::BONE, rib.min(hoop[0].min(hoop[1]) - 0.16 * fat));
            }
            for (k, c) in l.posts.iter().enumerate() {
                let far = q.distance(*c);
                if far > 2.1 * fat {
                    continue;
                }
                let (lo, up) = (-mid.y, top(*c) - 0.3);
                let u = ((v.y - lo) / (up - lo) * 2.0 - 1.0).clamp(-1.0, 1.0);
                let a = (q.y - c.y).atan2(q.x - c.x) + v.y * 0.7;
                let wave = strands(a, v.y * 0.8, 6.0);
                let waist = 0.42 + 0.80 * u.abs().powi(4) + 0.09 * (a * 4.0 + k as f32).cos() + 0.07 * wave;
                let d = far - fat * waist;
                let d = d.max(v.y - up - 0.1);
                let core = far < 0.28 * fat;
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
            // gocce di carne dal soffitto, qualcuna lunga
            let step = 1.3 * fat;
            let c = (q / step).round();
            let n = IVec3::new(c.x as i32, c.y as i32, 4 + seed as i32);
            if hash3(n, 8) < 0.45 {
                let o = c * step + (vec2(hash3(n, 9), hash3(n, 10)) - 0.5) * 0.5 * fat;
                if inside(o) > 2.0 && l.holes.iter().all(|(h, w)| h.distance(o) > w + 0.5) {
                    let y = top(o) - 0.45;
                    let long = (0.25 + 0.95 * hash3(n, 11).powi(2)) * fat;
                    let w = 0.5 + 0.5 * fat;
                    let d = cap(v, vec3(o.x, y, o.y), vec3(o.x, y - long, o.y), 0.26 * w, 0.08 * w);
                    if out.1 > 0.0 {
                        out = add(out, mat::MUSCLE, d);
                    }
                }
            }
            out
        })
    };
    let n = |v: f32| (v * 20.0) as u32;
    let key = l.seed + 97 * (n(l.long) + 211 * (n(l.wide) + 401 * n(l.deep)));
    let g = kept("volta", key, || {
        let mut g = make();
        g.tidy();
        g
    });
    (g, mid)
}

// ------------------------------------------------------------------ la carcassa

/// Una campata della cassa toracica: due costole altissime e la vertebra che le tiene insieme. La navata corre lungo z.
pub const BAY_MID: Vec3 = Vec3::new(4.9, 0.0, 1.1);
pub const BAY: f32 = 2.5;

pub fn bay(seed: u32) -> Grid {
    kept("campata", seed, || {
        let h = |k: i32| hash3(IVec3::new(k, 9, 3), seed);
        let tall = 6.1;
        sound(Grid::sculpt(Vec3::ZERO, vec3(9.8, 7.6, 2.2), 0.1, |p| {
            let q = p - BAY_MID;
            let mut out = (mat::AIR, 9.0);
            for e in [-1.0f32, 1.0] {
                let lean = 0.35 * (h(1 + e as i32) - 0.5);
                let foot = vec3(e * 3.35, -0.1, lean);
                let (d, t) =
                    tube(q, foot, vec3(e * 5.3, tall * 0.70, lean * 0.5), vec3(e * 0.2, tall, 0.0), 0.27, 0.19);
                // piatta come una costola vera, con una nervatura
                let flat = 0.05 * (q.z * 9.0).cos() + 0.02 * (t * 60.0).sin();
                out = add(out, mat::BONE, d + flat);
                // brandelli di muscolo rimasti attaccati
                let wave = strands(q.z * 5.0 + t * 3.0, t * 9.0, 4.0);
                let rag = d - 0.09 - 0.03 * wave;
                let on = ((t * 7.0 + h(4) * 6.0 + e).sin() - 0.15) * 0.4;
                let rag = rag.max(-on);
                if rag < 0.0 && out.1 > 0.0 {
                    out.0 = meat(rag, -wave, 0.25, mat::MUSCLE);
                }
                out.1 = out.1.min(rag);
                // e pelle che pende
                for k in 0..3 {
                    let t = 0.42 + 0.14 * k as f32 + 0.05 * h(k + 7);
                    let b = vec3(e * 5.3, tall * 0.70, lean * 0.5);
                    let top = foot.lerp(b, t).lerp(b.lerp(vec3(e * 0.2, tall, 0.0), t), t);
                    let long = 0.5 + 0.9 * h(k + 11 + e as i32);
                    let s = cap(q, top, top - Vec3::Y * long + vec3(0.0, 0.0, 0.2 * (h(k) - 0.5)), 0.10, 0.03);
                    if out.1 > 0.0 {
                        out = add(out, mat::SINEW, s);
                    }
                }
                let r = q - foot.with_y(0.0);
                let a = r.z.atan2(r.x);
                let wave = strands(a, r.y * 2.0, 7.0);
                let root = ell(r, Vec3::ZERO, vec3(0.95, 0.75, 0.80)) - 0.05 * wave;
                if root < 0.0 && out.1 > 0.0 {
                    out.0 = if r.y < 0.22 + 0.09 * (a * 4.0).sin() {
                        mat::FILTH
                    } else {
                        meat(root, -wave, 0.04, mat::MUSCLE)
                    };
                }
                out.1 = out.1.min(root);
            }
            // vertebra: corpo, spina in alto, apofisi
            let v = q - vec3(0.0, tall + 0.05, 0.0);
            let drum = vec2(v.x, v.y).length() - 0.34 - 0.22 * v.z * v.z;
            out = add(out, mat::BONE, both(drum, v.z.abs() - 0.78));
            let tip = vec3(0.12 * (h(20) - 0.5), 1.25 + 0.2 * h(21), 0.45);
            out = add(out, mat::BONE, horn(v, Vec3::Y * 0.1, vec3(0.0, 0.7, 0.05), tip, 0.24));
            for e in [-1.0, 1.0] {
                out =
                    add(out, mat::BONE, horn(v, Vec3::ZERO, vec3(e * 0.5, 0.3, 0.0), vec3(e * 0.95, 0.35, 0.2), 0.18));
            }
            let cord = vec2(v.x, v.y + 0.12).length() - 0.17 - 0.02 * (v.z * 14.0).sin();
            if out.1 > 0.0 {
                out = add(out, mat::SINEW, both(cord, v.z.abs() - 1.08));
            }
            out
        }))
    })
}

pub const SKULL_MID: Vec3 = Vec3::new(4.2, 0.0, 3.5);

/// Il cranio della bestia: si entra dalla bocca, che guarda verso +z, e si esce nella navata.
pub fn skull() -> Grid {
    kept("cranio", 0, || {
        sound(Grid::sculpt(Vec3::ZERO, vec3(8.4, 6.0, 7.0), 0.13, |p| {
            let q = p - SKULL_MID;
            let m = vec3(q.x.abs(), q.y, q.z);
            let dome = ell(m, vec3(0.0, 2.7, -1.1), vec3(2.65, 2.35, 2.25));
            let muzzle = ell(m, vec3(0.0, 2.35, 1.2), vec3(1.95, 1.55, 2.10));
            let cheek = tube(m, vec3(2.35, 2.2, -1.4), vec3(2.95, 1.6, 0.2), vec3(1.75, 1.75, 1.7), 0.42, 0.30).0;
            let brow = tube(m, vec3(0.35, 3.75, 1.3), vec3(1.5, 4.25, 0.9), vec3(2.45, 3.3, -0.3), 0.30, 0.34).0;
            let leg = tube(m, vec3(2.35, 2.4, -1.5), vec3(2.75, 0.9, -1.2), vec3(2.05, -0.1, 0.9), 0.55, 0.42).0;
            let mut d = blend(blend(dome, muzzle, 0.5), cheek.min(brow), 0.22);
            d = blend(d, leg, 0.20);
            // si passa in mezzo: la gola attraversa tutto
            let arch = vec2(m.x / 1.45, ((q.y - 0.9).max(0.0)) / 1.55).length() - 1.0;
            d = d.max(-arch * 1.3);
            // orbite, narici e tempie
            let eye = ell(m, vec3(1.72, 3.15, 0.75), vec3(0.72, 0.62, 0.95));
            d = -blend(-d, eye, 0.10);
            d = d.max(-ell(m, vec3(0.34, 3.05, 3.05), vec3(0.22, 0.42, 0.7)));
            d = d.max(-ell(m, vec3(2.55, 3.4, -1.3), vec3(0.65, 0.8, 0.9)));
            // suture e crepe
            let seam = (q.x * 1.3 + 0.20 * (q.z * 9.0).sin()).abs();
            if q.y > 3.6 {
                d = d.max(0.05 - seam);
            }
            d = d.max(0.05 - crack(vec2(q.z + q.x * 0.6, q.y * 0.9) * 0.8, 71) * 0.8);
            d += 0.03 * (lump(vec2(q.x + q.y, q.z) * 2.2, 72) - 0.5);
            let mut out = (if d < 0.0 { mat::BONE } else { mat::AIR }, d);
            // denti attorno alla bocca: di sopra lunghi, ai lati corti
            for k in -4i32..=4 {
                let r = |s| hash3(IVec3::new(k, 4, 4), s) - 0.5;
                let a = k as f32 * 0.36 + 0.06 * r(1);
                let o = vec3(a.sin() * 1.62, 0.95 + a.cos() * 1.62, 2.55 - 0.5 * (a * 0.8).sin().abs());
                let long = if k.abs() == 2 { 1.15 } else { 0.62 + 0.3 * r(2) };
                let c = o + vec3(-a.sin() * long * 0.25, -long, 0.22);
                out = add(out, mat::BONE, horn(q, o + Vec3::Y * 0.12, o.lerp(c, 0.5) + Vec3::Z * 0.2, c, 0.21));
            }
            // corna che partono dalle tempie
            let o = vec3(2.1, 3.9, -1.3);
            out = add(out, mat::BONE, horn(m, o, vec3(3.6, 4.5, -1.0), vec3(3.75, 5.6, 0.7), 0.48));
            // carne che ancora lo tiene a terra e gli riempie le orbite
            let a = q.z.atan2(q.x);
            let wave = strands(a * 2.0, q.y * 1.5, 7.0);
            let foot = ell(m, vec3(2.35, 0.0, -0.4), vec3(1.15, 0.85, 1.9)) - 0.05 * wave;
            let foot = foot.max(-arch * 1.3);
            if foot < 0.0 && out.1 > 0.0 {
                out.0 =
                    if q.y < 0.25 + 0.1 * (a * 7.0).sin() { mat::FILTH } else { meat(foot, -wave, 0.05, mat::MUSCLE) };
            }
            out.1 = out.1.min(foot);
            let gum = ell(m, vec3(1.60, 3.05, 0.45), vec3(0.62, 0.52, 0.55));
            if out.1 > 0.0 {
                out = add(out, if crack(vec2(q.y, q.z) * 2.0, 73) < 0.14 { mat::VEIN } else { mat::FLESH }, gum);
            }
            out
        }))
    })
}

pub const MAW_MID: Vec3 = Vec3::new(3.1, 0.0, 0.9);

/// La bocca di una galleria: un anello di labbra coi denti da ogni lato. Ci si passa lungo z.
pub fn maw() -> Grid {
    kept("fauci", 0, || {
        sound(Grid::sculpt(Vec3::ZERO, vec3(6.2, 4.3, 1.8), 0.1, |p| {
            let q = p - MAW_MID;
            let c = vec2(q.x, q.y - 1.35);
            let a = c.y.atan2(c.x);
            // più largo che alto
            let r = vec2(c.x * 0.86, c.y).length();
            let wave = strands(a * 2.0, q.z * 1.6 + r, 9.0);
            let lip = 1.98 + 0.10 * (a * 5.0).sin();
            let fat = 0.40 + 0.07 * (a * 3.0 + 1.0).sin();
            let mut d = vec2(r - lip, q.z * 0.85).length() - fat - 0.035 * wave;
            // un secondo giro di labbra, più dietro e più stretto
            d = blend(d, vec2(r - lip + 0.14, q.z + 0.45).length() - 0.24, 0.12);
            let skin = match meat(d, -wave, 0.05, mat::MUSCLE) {
                // un anello d'osso dentro le labbra
                _ if vec2(r - lip, q.z).length() < 0.20 => mat::BONE,
                _ if q.y < 0.25 + 0.12 * (q.x * 5.0).sin() => mat::FILTH,
                // la gola si scurisce solo in fondo: da vicino le labbra sono carne
                _ if r < lip - 0.22 && q.z < -0.55 => mat::MAW,
                _ if crack(vec2(a * 2.5, q.z * 2.0), 76) < 0.10 => mat::VEIN,
                m => m,
            };
            let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
            const N: f32 = 17.0;
            let b = (a / TAU * N).round();
            let h = |s| hash3(IVec3::new(b as i32, 6, 1), s);
            let b = b / N * TAU;
            // in basso niente denti: ci si deve camminare
            if b.sin() > -0.42 {
                let w = vec3(b.cos() / 0.86, b.sin(), 0.0);
                let o = vec3(0.0, 1.35, 0.0) + w * (lip - 0.20);
                let long = 0.42 + 0.38 * h(2) + if b.sin() > 0.75 { 0.25 } else { 0.0 };
                let tip = o - w * long + Vec3::Z * (0.18 - 0.36 * h(3));
                out = add(out, mat::BONE, horn(q, o + w * 0.1, o.lerp(tip, 0.5) + Vec3::Z * 0.10, tip, 0.13));
            }
            out
        }))
    })
}

pub const VEIL_MID: Vec3 = Vec3::new(2.3, 0.0, 0.35);

/// Brandelli di carne che pendono da un arco di tendini: ci si passa in mezzo.
pub fn veil(seed: u32) -> Grid {
    kept("velo", seed, || {
        sound(Grid::sculpt(Vec3::ZERO, vec3(4.6, 3.2, 0.7), prop::VOX, |p| {
            let q = p - VEIL_MID;
            let e = q.x.signum();
            let (d, t) = tube(q, vec3(e * 2.05, -0.1, 0.0), vec3(e * 1.95, 2.9, 0.0), vec3(0.0, 2.75, 0.0), 0.19, 0.12);
            // l'arco è d'osso, nodoso: la carne da sola non reggerebbe niente
            let d = d - 0.02 * (t * 34.0).sin();
            let mut out = add((mat::AIR, 9.0), mat::BONE, d);
            const N: f32 = 0.30;
            for n in [(q.x / N).floor(), (q.x / N).ceil()] {
                let h = |s| hash3(IVec3::new(n as i32, 8, 2), seed * 10 + s);
                let x = n * N;
                if x.abs() > 1.85 || h(1) < 0.12 {
                    continue;
                }
                let hi = 2.78 - 0.30 * (x / 1.9).abs().powi(3) * 2.0;
                // in mezzo più corti
                let low = 0.35 + 1.3 * h(2) + 0.5 * (1.0 - (x / 1.9).powi(2));
                let u = ((hi - q.y) / (hi - low)).clamp(0.0, 1.0);
                let c = vec2(x + 0.09 * (q.y * 3.0 + n).sin(), 0.10 * (q.y * 2.0 + n * 2.0).sin());
                let w = vec2(0.15 * (1.0 - 0.75 * u) + 0.03 * (q.y * 11.0 + n).sin(), 0.055);
                let s = ((vec2(q.x, q.z) - c) / w).length();
                let d = ((s - 1.0) * w.y).max(low - q.y).max(q.y - hi);
                // un tendine in mezzo tiene su la carne attorno
                let m = if s < 0.55 {
                    mat::SINEW
                } else if h(5) < 0.3 {
                    mat::VEIN
                } else if h(6) < 0.4 {
                    mat::SINEW
                } else {
                    mat::FLESH
                };
                if out.1 > 0.0 {
                    out = add(out, m, d);
                }
            }
            out
        }))
    })
}

pub const HEAP_MID: Vec3 = Vec3::new(1.4, 0.0, 1.4);

/// Mucchio d'ossa: ciò che resta di chi è passato di qui.
pub fn heap(seed: u32) -> Grid {
    kept("mucchio", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 12, 5), seed * 20 + s);
        let bones: Vec<(Vec3, Vec3, f32)> = (0..22)
            .map(|k| {
                let a = h(k, 1) * TAU;
                let r = h(k, 2).sqrt() * 0.95;
                let y = 0.10 + (1.0 - r) * 0.60 * h(k, 3);
                let w = h(k, 4) * TAU;
                let d = vec3(w.cos(), 0.5 * (h(k, 5) - 0.5), w.sin()) * (0.25 + 0.30 * h(k, 6));
                let c = HEAP_MID + vec3(a.cos() * r, y, a.sin() * r);
                (c - d, c + d, 0.045 + 0.035 * h(k, 7))
            })
            .collect();
        sound(Grid::sculpt(Vec3::ZERO, vec3(2.8, 1.25, 2.8), prop::VOX * 0.75, |p| {
            let q = p - HEAP_MID;
            let a = q.z.atan2(q.x);
            let bed = ell(q, Vec3::ZERO, vec3(1.15 + 0.12 * (a * 4.0).sin(), 0.42, 1.15))
                - 0.05 * lump(vec2(q.x, q.z) * 4.0, 75);
            let mut out = add((mat::AIR, 9.0), mat::FILTH, bed);
            for (a, b, w) in &bones {
                // teste nodose ai due capi
                let d = cap(p, *a, *b, *w, *w);
                let e = p.distance(*a).min(p.distance(*b)) - w * 1.75;
                out = add(out, mat::BONE, blend(d, e, 0.04));
            }
            // due teschi col muso lungo, uno per parte
            for e in [-1.0f32, 1.0] {
                let c = q - vec3(e * 0.42, 0.52, 0.30 * e);
                let c = Quat::from_rotation_y(e * 1.1 + seed as f32) * c;
                let mut d = blend(
                    ell(c, Vec3::ZERO, vec3(0.20, 0.19, 0.22)),
                    ell(c, vec3(0.0, -0.06, 0.24), vec3(0.11, 0.10, 0.20)),
                    0.06,
                );
                let s = vec3(c.x.abs(), c.y, c.z);
                d = d.max(-ell(s, vec3(0.115, 0.02, 0.16), vec3(0.065, 0.06, 0.09)));
                out = add(out, mat::BONE, d);
            }
            out
        }))
    })
}

pub const PODS_MID: Vec3 = Vec3::new(1.2, 0.0, 0.9);

/// Grappolo di uova che si arrampica su una parete. La parete sta dietro, verso -z.
pub fn pods(seed: u32) -> Grid {
    kept("grappolo", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 15, 6), seed * 20 + s);
        let tall = 1.7 + 0.35 * (seed % 3) as f32;
        let egg: Vec<(Vec3, f32)> = (0..11)
            .map(|k| {
                let u = (k as f32 + 0.6 * h(k, 1)) / 11.0;
                let r = 0.17 + 0.13 * h(k, 2) * (1.15 - u * 0.6);
                let x = (h(k, 3) - 0.5) * 1.5 * (1.05 - 0.55 * u);
                (PODS_MID + vec3(x, 0.18 + u * tall, -0.25 - 0.35 * u + 0.10 * h(k, 4)), r)
            })
            .collect();
        sound(Grid::sculpt(Vec3::ZERO, vec3(2.4, 2.9, 1.7), prop::VOX * 0.85, |p| {
            let q = p - PODS_MID;
            let u = (q.y / tall).clamp(0.0, 1.2);
            let wave = strands(q.x * 3.0, q.y * 0.9, 5.0);
            // il tappeto di carne che le regge, appoggiato all'indietro
            let back = -0.42 - 0.42 * u;
            let wide = 0.98 - 0.45 * u + 0.10 * (q.y * 5.0).sin();
            let slab = (q.z - back).abs() - 0.17 - 0.03 * wave;
            let d = both(both(slab, q.x.abs() - wide), q.y - tall - 0.35 + 0.8 * q.x * q.x);
            let skin = if q.y < 0.2 + 0.1 * (q.x * 6.0).sin() { mat::FILTH } else { meat(d, -wave, 0.10, mat::MUSCLE) };
            let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
            for (k, (c, r)) in egg.iter().enumerate() {
                let e = (p - c) / *r;
                let a = e.y.atan2(e.x);
                let d = ell(p, *c, vec3(0.92, 1.12, 0.95) * *r);
                let slit = (a * 1.5 + k as f32).sin().abs() < 0.14 && e.z > 0.1;
                out = add(out, if slit { mat::VEIN } else { mat::FLESH }, d);
                // la membrana che la tiene
                let ring = both(d - 0.03, (e.z + 0.25).abs() * r - 0.05);
                if out.1 > 0.0 || ring < 0.0 && d > 0.0 {
                    out = add(out, mat::SINEW, ring);
                }
            }
            out
        }))
    })
}

pub const STALKS_MID: Vec3 = Vec3::new(0.95, 0.0, 0.95);

/// Dita di carne che spuntano da terra, con un'unghia d'osso in cima.
pub fn stalks(seed: u32) -> Grid {
    kept("dita", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 17, 7), seed * 20 + s);
        let n = 5 + seed as i32 % 3;
        sound(Grid::sculpt(Vec3::ZERO, vec3(1.9, 2.5, 1.9), prop::VOX * 0.75, |p| {
            let q = p - STALKS_MID;
            let mut out = (mat::AIR, 9.0);
            for k in 0..n {
                let a = k as f32 * 2.4 + h(k, 1);
                let r = 0.12 + 0.42 * h(k, 2) * (k > 0) as i32 as f32;
                let tall = if k == 0 { 1.75 } else { 0.55 + 0.95 * h(k, 3) };
                let w = vec3(a.cos(), 0.0, a.sin());
                let foot = w * r - Vec3::Y * 0.05;
                let tip = foot + w * 0.28 * tall * h(k, 4) + Vec3::Y * tall;
                let knee = foot.lerp(tip, 0.55) + w * 0.22 * tall;
                let (d, t) = tube(q, foot, knee, tip, 0.135, 0.075);
                // nocche
                let d = d - 0.022 * (t * 17.0).sin().max(0.0);
                let wave = (t * 40.0).sin();
                let m = if t > 0.86 { mat::SINEW } else { meat(d, wave, 0.08, mat::MUSCLE) };
                out = add(out, m, d);
                let nail = horn(
                    q,
                    tip - Vec3::Y * 0.06,
                    tip + vec3(0.0, 0.14, 0.0) - w * 0.02,
                    tip + Vec3::Y * 0.32 - w * 0.12,
                    0.075,
                );
                out = add(out, mat::BONE, nail);
            }
            let (r, a) = (vec2(q.x, q.z).length(), q.z.atan2(q.x));
            let bed = both(q.y - 0.12 - 0.05 * (a * 5.0).sin(), r - 0.68 - 0.12 * (a * 4.0 + 1.0).sin());
            if out.1 > 0.0 {
                out = add(out, mat::FILTH, bed);
            }
            out
        }))
    })
}

// ---------------------------------------------------------------------- pietra

/// Un sasso sfaccettato: piani tagliati a caso attorno a un centro, con gli strati che si vedono di taglio.
fn cut(q: Vec3, r: Vec3, n: i32, seed: u32) -> f32 {
    let mut d = -9.0f32;
    for k in 0..n {
        let h = |s| hash3(IVec3::new(k, 41, 2), seed * 7 + s);
        // sparsi su tutta la sfera
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
        let a = k as f32 * 2.4 + 0.9 * h(1);
        let c = (1.0 - y * y).sqrt();
        let w = vec3(c * a.cos(), y, c * a.sin());
        d = d.max((q / r).dot(w) - 0.80 - 0.20 * h(2));
    }
    d * r.min_element()
}
/// Strati di roccia: gradini sottili e una crepa ogni tanto.
fn strata(q: Vec3, seed: u32) -> f32 {
    let y = q.y + 0.18 * q.x + 0.12 * lump(vec2(q.x, q.z) * 0.9, 90 + seed);
    let step = (y * 2.6).rem_euclid(1.0);
    0.055 * (step - 0.5).abs()
        + 0.05 * (0.09 - crack(vec2(q.x + q.z, q.y * 0.6) * 0.8, 91 + seed)).max(0.0) * 9.0
        + 0.03 * lump(vec2(q.x + q.y, q.z - q.y) * 3.0, 92 + seed)
}

pub const BOULDER_MID: Vec3 = Vec3::new(1.5, 0.0, 1.5);

/// Masso piantato a terra, con i detriti che gli si sono staccati attorno.
pub fn boulder(seed: u32) -> Grid {
    kept("masso", seed, || {
        let h = |k: i32| hash3(IVec3::new(k, 42, 2), seed);
        let r = vec3(1.05 + 0.25 * h(1), 0.85 + 0.45 * h(2), 0.90 + 0.25 * h(3));
        sound(Grid::sculpt(Vec3::ZERO, vec3(3.0, 1.9, 3.0), 0.10, |p| {
            let q = p - BOULDER_MID;
            let mut d = cut(q - Vec3::Y * r.y * 0.45, r, 13, seed) + strata(q, seed);
            for k in 0..6 {
                let a = k as f32 * 1.1 + h(k + 4);
                let c = vec3(a.cos(), 0.04, a.sin()) * vec3(1.18, 1.0, 1.15);
                d = d.min(cut(q - c, Vec3::splat(0.16 + 0.12 * h(k + 10)), 9, seed + k as u32 + 1));
            }
            (if d < 0.0 { mat::ROCK } else { mat::AIR }, d)
        }))
    })
}

pub const SPUR_MID: Vec3 = Vec3::new(1.7, 0.0, 1.7);

/// Spuntone di roccia: lastre inclinate che salgono insieme, più basse verso fuori.
pub fn spur(seed: u32) -> Grid {
    kept("spuntone", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 43, 2), seed * 9 + s);
        let lean = vec2(h(0, 1) - 0.5, h(0, 2) - 0.5) * 0.5;
        let tall = 3.4 + 1.2 * h(0, 3);
        sound(Grid::sculpt(Vec3::ZERO, vec3(3.4, 5.0, 3.4), 0.12, |p| {
            let q = p - SPUR_MID;
            let mut d = 9.0f32;
            for k in 0..5 {
                let a = k as f32 * 2.4 + h(k, 4);
                let far = if k == 0 { 0.0 } else { 0.42 + 0.30 * h(k, 5) };
                let high = tall * if k == 0 { 1.0 } else { 0.30 + 0.45 * h(k, 6) };
                let o = vec2(a.cos(), a.sin()) * far;
                // si stringe salendo e finisce di sbieco
                let u = (q.y / high).clamp(-0.1, 1.2);
                let r = (0.78 - 0.10 * k as f32) * (1.0 - 0.62 * u);
                let c = vec2(q.x, q.z) - o - (lean + o * 0.25) * q.y * 0.5;
                let mut s = -9.0f32;
                for j in 0..6 {
                    let b = j as f32 * TAU / 6.0 + 0.7 * h(k * 8 + j, 7);
                    s = s.max(c.dot(Vec2::from_angle(b)) - r * (0.78 + 0.3 * h(k * 8 + j, 8)));
                }
                let top = q.y - high + c.dot(Vec2::from_angle(a + 1.0)) * 1.3;
                d = d.min(both(s, top * 0.6));
            }
            let d = d + strata(q, seed + 5);
            (if d < 0.0 { mat::ROCK } else { mat::AIR }, d)
        }))
    })
}

pub const HUSK_MID: Vec3 = Vec3::new(3.3, 0.0, 1.8);

/// Carogna di una bestia da soma: cassa toracica aperta, pelle rimasta sul dorso, la testa buttata da un lato.
pub fn husk(seed: u32) -> Grid {
    kept("carogna", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 44, 2), seed * 9 + s);
        let back = |t: f32| vec3(-2.3 + 4.0 * t, 1.62 - 1.1 * (t - 0.42).powi(2) * 3.0, 0.12 * (t * 5.0).sin());
        sound(Grid::sculpt(Vec3::ZERO, vec3(6.6, 2.4, 3.6), 0.085, |p| {
            let q = p - HUSK_MID;
            let m = vec3(q.x, q.y, q.z.abs());
            let mut out = (mat::AIR, 9.0);
            let t = ((q.x + 2.3) / 4.0).clamp(0.0, 1.0);
            let c = back(t);
            // vertebre
            let k = (t * 13.0).round() / 13.0;
            let v = q - back(k);
            out = add(out, mat::BONE, both(vec2(v.y, v.z).length() - 0.13, v.x.abs() - 0.115));
            out = add(out, mat::BONE, horn(v, Vec3::ZERO, vec3(-0.04, 0.2, 0.0), vec3(-0.16, 0.42, 0.0), 0.075));
            out = add(out, mat::SINEW, vec2(q.y - c.y, q.z - c.z).length() - 0.085 + (q.x.abs() - 2.2).max(0.0));
            // costole, qualcuna spezzata
            for k in 0..8 {
                let o = back(0.10 + 0.095 * k as f32);
                let e = if q.z < 0.0 { 0 } else { 20 };
                let far = 0.95 + 0.30 * (k as f32 * 0.42).sin();
                let end = vec3(o.x + 0.15, -0.05, far * 0.72);
                let rib = horn(m, vec3(o.x, o.y, 0.05), vec3(o.x - 0.1, o.y + 0.02, far * 1.55), end, 0.105);
                let rib = rib.max(if h(k + e, 1) < 0.35 { 0.55 + 0.6 * h(k + e, 2) - m.y } else { -9.0 });
                // la punta di un corno è sottile: qui serve che regga
                let shin = cap(m, end + Vec3::Y * 0.6 + Vec3::Z * 0.14, end, 0.085, 0.10);
                out = add(out, mat::BONE, rib);
                if h(k + e, 1) >= 0.35 {
                    out = add(out, mat::BONE, shin);
                }
            }
            // pelle secca stesa sul dorso, a brandelli
            let hide = ell(q, vec3(-0.75, 0.55, 0.0), vec3(1.75, 1.30, 1.28));
            let torn = 0.5 * lump(vec2(q.x * 1.4, q.y * 1.2 + q.z), 93 + seed) + 0.28 * (q.y - 0.4);
            let hide = both(both(hide.abs() - 0.055, 0.42 - torn), 0.55 - q.y);
            if out.1 > 0.0 {
                out = add(out, if crack(vec2(q.x, q.y + q.z) * 1.6, 94) < 0.12 { mat::SINEW } else { mat::TAR }, hide);
            }
            // bacino e zampe piegate sotto
            out = add(out, mat::BONE, ell(m, vec3(-2.05, 0.95, 0.42), vec3(0.42, 0.52, 0.16)));
            for (x, z, far) in [(-1.95, 0.75, 1.2), (1.25, 0.70, 1.35)] {
                let knee = vec3(x + 0.55, 0.52, far);
                out = add(out, mat::BONE, cap(m, vec3(x, 1.05, z * 0.7), knee, 0.13, 0.11));
                out = add(out, mat::BONE, cap(m, knee, vec3(x - 0.45, 0.06, far + 0.12), 0.11, 0.11));
            }
            // collo e testa a terra, con la mandibola aperta
            let neck = tube(q, back(1.0), vec3(2.15, 1.0, 0.25), vec3(2.3, 0.45, 0.55), 0.13, 0.12).0;
            out = add(out, mat::BONE, neck);
            let s = Quat::from_rotation_y(0.5) * (q - vec3(2.45, 0.34, 0.62));
            let e = vec3(s.x, s.y, s.z.abs());
            let mut skull = blend(
                ell(s, Vec3::ZERO, vec3(0.36, 0.27, 0.27)),
                ell(s, vec3(0.50, -0.05, 0.0), vec3(0.42, 0.15, 0.16)),
                0.12,
            );
            skull = skull.max(-ell(e, vec3(0.10, 0.07, 0.24), vec3(0.12, 0.10, 0.12)));
            out = add(out, mat::BONE, skull);
            out = add(
                out,
                mat::BONE,
                horn(e, vec3(-0.15, 0.15, 0.2), vec3(-0.35, 0.55, 0.45), vec3(0.0, 0.85, 0.6), 0.10),
            );
            out = add(out, mat::BONE, cap(e, vec3(0.05, -0.22, 0.17), vec3(0.75, -0.26, 0.06), 0.06, 0.05));
            // ciò che ne è colato
            let a = q.z.atan2(q.x);
            let bed =
                ell(q, vec3(-0.3, 0.0, 0.0), vec3(2.5 + 0.2 * (a * 5.0).sin(), 0.30, 1.35 + 0.15 * (a * 4.0).cos()));
            let bed = bed - 0.05 * lump(vec2(q.x, q.z) * 3.0, 95);
            let under = cap(q, vec3(2.2, -0.05, 0.5), vec3(3.0, -0.05, 0.9), 0.24, 0.14);
            if out.1 > 0.0 {
                out = add(out, mat::FILTH, bed.min(under));
            }
            out
        }))
    })
}
