//! Il deposito: la stanza da cui si parte. Qui non si spara e non c'è nessun nemico.
//! Gli arredi a cubetti servono agli urti: ciò che si vede è `view::furnish`, da cambiare insieme.
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use super::{World, model, prop};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

/// Metà misura della piattaforma.
pub const HALF: Vec3 = Vec3::new(11.0, 0.0, 8.0);
/// La botola: ci si butta dentro, e il turno comincia. Il bordo è abbastanza alto da doverlo saltare.
pub const HATCH: Vec3 = Vec3::new(0.0, 0.0, -3.4);
pub const HATCH_R: f32 = 1.75;
pub const CURB: f32 = 0.62;

/// Ciò che si può usare o guardare da vicino.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// Il tavolo con la zona in miniatura.
    Map,
    /// Le armi.
    Rack,
    /// Il banco dei miracoli.
    Altar,
    /// La porta del campo prova.
    Range,
}
pub const STOPS: [(Stop, Vec3); 4] = [
    (Stop::Map, Vec3::new(-4.6, 0.0, 1.6)),
    (Stop::Rack, Vec3::new(-10.0, 0.0, -2.6)),
    (Stop::Altar, Vec3::new(9.4, 0.0, -2.8)),
    (Stop::Range, Vec3::new(9.8, 0.0, 3.8)),
];
/// Altezza e raggio del piano del tavolo.
pub const TABLE: (f32, f32) = (0.92, 1.25);
/// Dove si compare.
pub const START: Vec3 = Vec3::new(0.6, 0.0, 5.0);

pub fn stop(k: Stop) -> Vec3 {
    STOPS.iter().find(|s| s.0 == k).unwrap().1
}

/// Teste di bullone in cerchio attorno a `c`, asse y: `n` a distanza `r`.
fn studs(p: Vec3, c: Vec3, r: f32, n: f32, size: f32) -> f32 {
    let q = p - c;
    let step = TAU / n;
    let a = q.z.atan2(q.x);
    let a = a - (a / step).round() * step;
    let l = vec2(q.x, q.z).length();
    vec3(l * a.cos() - r, q.y, l * a.sin()).length() - size
}

/// Bordo della botola: anello d'acciaio a strisce in dodici settori, coi bulloni e un gradino attorno.
fn curb() -> Grid {
    let r = HATCH_R + 0.45;
    Grid::sculpt(vec3(-r, 0.0, -r), vec3(r, CURB + 0.05, r), 0.08, |p| {
        let l = vec2(p.x, p.z).length();
        let a = p.z.atan2(p.x);
        let step = TAU / 12.0;
        let off = (a - (a / step).round() * step) * l;
        let at = vec3(l, p.y, 0.0);
        let ring = model::bx(at, vec3(HATCH_R + 0.18, CURB * 0.5, 0.0), vec3(0.13, CURB * 0.5, 1.0), 0.03);
        // strisce di pericolo inclinate
        let band = ((a / TAU * 36.0 + p.y * 1.4).rem_euclid(2.0)) < 1.0;
        let out = model::add((0, 9.0), if band { mat::STRIPE } else { mat::DARK }, ring);
        // orlo d'acciaio diviso in settori, piede e costole tra un settore e l'altro
        let lip = model::bx(at, vec3(HATCH_R + 0.18, CURB - 0.045, 0.0), vec3(0.15, 0.045, 1.0), 0.02);
        let out = model::add(out, mat::STEEL, lip + model::groove(off, 0.03, 0.03));
        let foot = model::bx(at, vec3(HATCH_R + 0.24, 0.035, 0.0), vec3(0.11, 0.035, 1.0), 0.015);
        let rib =
            model::bx(vec3(l, p.y, off), vec3(HATCH_R + 0.29, CURB * 0.42, 0.0), vec3(0.05, CURB * 0.42, 0.035), 0.01);
        let out = model::add(out, mat::STEEL, foot.min(rib));
        let bolt = studs(p, vec3(0.0, CURB - 0.012, 0.0), HATCH_R + 0.18, 24.0, 0.032);
        model::add(out, mat::DARK, bolt.min(studs(p, vec3(0.0, 0.22, 0.0), HATCH_R + 0.31, 24.0, 0.035)))
    })
}
/// Tavolo rotondo su un basamento di lamiera, con un orlo che tiene la miniatura e una pulsantiera.
fn table() -> Grid {
    let (high, r) = TABLE;
    Grid::sculpt(vec3(-r - 0.15, 0.0, -r - 0.15), vec3(r + 0.15, high + 0.15, r + 0.15), 0.05, |p| {
        let l = vec2(p.x, p.z).length();
        let a = p.z.atan2(p.x);
        let flat = vec3(l, p.y, 0.0);
        let near = |n: f32| (a - (a / TAU * n).round() * TAU / n) * l;
        let top = model::bx(flat, vec3(0.0, high - 0.05, 0.0), vec3(r, 0.05, 1.0), 0.01);
        let rim =
            model::bx(flat, vec3(r, high, 0.0), vec3(0.055, 0.10, 1.0), 0.025) + model::groove(near(8.0), 0.03, 0.02);
        // colonna a coste, con un collare in alto e uno in basso
        let leg = l - 0.34 - 0.22 * (0.4 - p.y).max(0.0) - 0.018 * (a * 12.0).cos();
        let leg = leg.max(p.y - high).max(-p.y) * 0.9;
        let collar = model::disc(p, vec3(0.0, high - 0.16, 0.0), Vec3::Y, 0.42, 0.05, 0.02);
        let foot = model::disc(p, vec3(0.0, 0.05, 0.0), Vec3::Y, 0.75, 0.05, 0.02);
        // mensole che reggono il piano
        let drop = ((l - 0.34) / (r - 0.40)).clamp(0.0, 1.0);
        let arm =
            model::both((p.y - high + 0.30 - 0.18 * drop).abs() - 0.10 * (1.0 - drop) - 0.03, near(6.0).abs() - 0.03);
        let arm = model::both(arm, l - r + 0.06);
        let out = model::add((0, 9.0), mat::IRON, top);
        let out = model::add(out, mat::STEEL, leg.min(foot).min(arm.max(0.30 - l)));
        let out = model::add(out, mat::DARK, collar.min(studs(p, vec3(0.0, 0.10, 0.0), 0.62, 10.0, 0.036)));
        let out = model::add(out, mat::STRIPE, rim);
        // pulsantiera sul bordo verso chi arriva
        let q = vec3(p.x.abs(), p.y, p.z);
        let desk = model::bx(p, vec3(0.0, high - 0.02, r + 0.06), vec3(0.34, 0.09, 0.08), 0.02);
        let out = model::add(out, mat::DARK, desk);
        let keys = model::disc(q, vec3(0.08, high + 0.07, r + 0.06), Vec3::Y, 0.032, 0.025, 0.008);
        model::add(
            out,
            mat::VISOR,
            keys.min(model::disc(q, vec3(0.22, high + 0.07, r + 0.06), Vec3::Y, 0.032, 0.025, 0.008)),
        )
    })
}
/// Rastrelliera: pannello forato in un telaio, ganci, una lampada in alto e una cassettiera sotto.
fn rack() -> Grid {
    Grid::sculpt(vec3(-2.1, 0.0, -0.4), vec3(2.1, 2.7, 0.45), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z);
        let back = model::bx(p, vec3(0.0, 1.45, -0.26), vec3(1.86, 1.05, 0.045), 0.015);
        let cell = |v: f32| v.rem_euclid(0.2) - 0.1;
        let back = back.max(0.032 - vec2(cell(p.x), cell(p.y)).length());
        let post = model::bx(q, vec3(1.92, 1.25, -0.16), vec3(0.075, 1.25, 0.13), 0.02);
        let post = post + model::groove(p.z + 0.16, 0.03, 0.02) + model::groove(p.x.abs() - 1.92, 0.03, 0.02);
        let foot = model::bx(q, vec3(1.92, 0.05, 0.0), vec3(0.12, 0.05, 0.36), 0.02);
        let brace = model::cap(q, vec3(1.92, 0.10, 0.30), vec3(1.92, 0.75, -0.08), 0.032, 0.032);
        // cassettiera: quattro cassetti con la maniglia
        let chest = model::bx(p, vec3(0.0, 0.24, 0.02), vec3(1.76, 0.17, 0.27), 0.02);
        let k = (p.x / 0.88 - 0.5).round() + 0.5;
        let u = p.x - k * 0.88;
        let face = model::bx(vec3(u, p.y, p.z), vec3(0.0, 0.24, 0.29), vec3(0.40, 0.135, 0.03), 0.015);
        let pull = model::bx(vec3(u, p.y, p.z), vec3(0.0, 0.27, 0.34), vec3(0.11, 0.022, 0.028), 0.01);
        let bench = model::bx(p, vec3(0.0, 0.45, 0.02), vec3(1.86, 0.045, 0.34), 0.015);
        let bench = bench + model::groove(cell(p.z * 1.0 + 0.06), 0.02, 0.018);
        let hood = model::bx(p, vec3(0.0, 2.56, -0.10), vec3(1.98, 0.06, 0.22), 0.02);
        let light = model::bx(p, vec3(0.0, 2.485, 0.0), vec3(1.70, 0.022, 0.05), 0.01);
        let hook = model::cap(
            vec3(cell(p.x * 0.25) * 4.0, p.y, p.z),
            vec3(0.0, 1.32, -0.22),
            vec3(0.0, 1.36, -0.06),
            0.024,
            0.024,
        );
        let out = model::add((0, 9.0), mat::IRON, back);
        let out = model::add(out, mat::STEEL, hook.max(p.x.abs() - 1.5));
        let out = model::add(out, mat::DARK, chest.min(hood));
        let out = model::add(out, mat::SUIT, face);
        let out = model::add(out, mat::STEEL, pull.min(brace));
        let out = model::add(out, mat::WOOD_X, bench);
        let out = model::add(out, mat::HALO, light);
        model::add(out, mat::STRIPE, post.min(foot))
    })
}
/// Il banco dei miracoli: un altare di pietra scolpito, con una culla di ferro e le quattro cartucce in piedi.
fn altar() -> Grid {
    Grid::sculpt(vec3(-0.9, 0.0, -1.5), vec3(0.9, 1.80, 1.5), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z.abs());
        let low = model::bx(p, vec3(0.0, 0.08, 0.0), vec3(0.78, 0.08, 1.38), 0.02);
        let base = model::bx(p, vec3(0.0, 0.22, 0.0), vec3(0.66, 0.08, 1.24), 0.03);
        let block = model::bx(p, vec3(0.0, 0.5, 0.0), vec3(0.46, 0.42, 1.02), 0.02);
        // tre archi scavati su ogni fianco
        let u = (p.z / 0.62).round().clamp(-1.0, 1.0) * 0.62;
        let e = vec2(p.z - u, (p.y - 0.62).max(0.0));
        let niche = model::both(model::both(e.length() - 0.21, 0.36 - p.y), 0.41 - p.x.abs());
        let block = model::both(block, -niche);
        // colonnine agli angoli, col piede e il capitello
        let c = vec2(q.x - 0.50, q.z - 1.06).length();
        let shaft = model::both(c - 0.075 - 0.010 * (p.y * 40.0).sin(), (p.y - 0.55).abs() - 0.34);
        let ends = model::bx(vec3(c, (p.y - 0.56).abs(), 0.0), vec3(0.0, 0.27, 0.0), vec3(0.105, 0.035, 1.0), 0.015);
        // mensa con la modanatura
        let top = model::bx(p, vec3(0.0, 0.955, 0.0), vec3(0.64, 0.045, 1.22), 0.015);
        let neck = model::bx(p, vec3(0.0, 0.885, 0.0), vec3(0.57, 0.035, 1.14), 0.03);
        let stone = low.min(base).min(block).min(shaft).min(ends).min(top).min(neck);
        let chip = 0.02 * (lump(vec2(p.x + p.z, p.y) * 4.0, 5) - 0.6).max(0.0);
        let mut out = model::add((0, 9.0), mat::CONCRETE, stone + chip);
        // nell'arco un'aureola
        let ring = model::hoop(q.with_z(p.z - u), vec3(0.42, 0.60, 0.0), Vec3::X, 0.115, 0.028);
        out = model::add(out, mat::STRIPE, ring);
        let plate = model::bx(p, vec3(-0.18, 1.015, 0.0), vec3(0.32, 0.025, 0.95), 0.01);
        let plate = plate + model::groove(p.x + 0.18, 0.02, 0.012) + model::groove(q.z - 0.48, 0.02, 0.012);
        out = model::add(out, mat::IRON, plate);
        // culla: due guance e una spalliera, non un blocco
        let cradle = model::bx(p, vec3(0.30, 1.07, 0.0), vec3(0.15, 0.07, 1.00), 0.02);
        let cheek = model::bx(q.with_x(p.x), vec3(0.30, 1.16, 1.00), vec3(0.15, 0.16, 0.035), 0.02);
        let rail = model::cap(p, vec3(0.44, 1.30, -1.0), vec3(0.44, 1.30, 1.0), 0.026, 0.026);
        out = model::add(out, mat::STEEL, cradle.min(cheek).min(rail));
        for k in 0..4 {
            let z = -0.72 + 0.48 * k as f32;
            let at = |y: f32| vec3(0.30, y, z);
            let l = vec2(p.x - 0.30, p.z - z).length();
            // sede, fondello, bossolo con le scanalature, colletto, chiodo
            out = model::add(out, mat::DARK, model::disc(p, at(1.15), Vec3::Y, 0.125, 0.03, 0.01));
            let rings = model::groove(p.y - 1.27, 0.022, 0.014).max(model::groove(p.y - 1.42, 0.022, 0.014));
            out = model::add(out, mat::STRIPE, model::disc(p, at(1.34), Vec3::Y, 0.088, 0.16, 0.015) + rings);
            out = model::add(out, mat::VISOR, model::disc(p, at(1.345), Vec3::Y, 0.091, 0.022, 0.005));
            out = model::add(out, mat::STEEL, model::disc(p, at(1.51), Vec3::Y, 0.100, 0.022, 0.008));
            out = model::add(out, mat::STEEL, model::both((l - (1.76 - p.y) * 0.24) * 0.95, 1.50 - p.y));
        }
        out
    })
}
/// Porta del campo prova: due montanti di ferro imbullonati, una trave con la lampada, le piastre a terra.
fn gate() -> Grid {
    Grid::sculpt(vec3(-0.4, 0.0, -1.4), vec3(0.4, 3.0, 1.4), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z.abs());
        // montante ad H: due ali e un'anima
        let web = model::bx(q, vec3(0.0, 1.3, 1.02), vec3(0.17, 1.3, 0.05), 0.01);
        let wing = model::bx(vec3(p.x, p.y, (q.z - 1.02).abs()), vec3(0.0, 1.3, 0.145), vec3(0.17, 1.3, 0.03), 0.01);
        let band = (p.y * 2.2 + p.z * 1.5).rem_euclid(1.0) < 0.5;
        let out = model::add((0, 9.0), if band { mat::STRIPE } else { mat::DARK }, web.min(wing));
        let foot = model::bx(q, vec3(0.0, 0.035, 1.02), vec3(0.30, 0.035, 0.30), 0.012);
        let mut rib = model::bx(q, vec3(0.0, 0.16, 1.02), vec3(0.27 - p.y * 0.4, 0.14, 0.025), 0.008);
        for y in [0.85, 1.65] {
            rib = rib.min(model::bx(q, vec3(0.0, y, 1.02), vec3(0.155, 0.025, 0.13), 0.008));
        }
        // trave a cassone, con le squadre negli angoli
        let beam = model::bx(p, vec3(0.0, 2.66, 0.0), vec3(0.20, 0.15, 1.30), 0.02);
        let beam = beam + model::groove((p.z + 0.325).rem_euclid(0.65) - 0.325, 0.03, 0.025);
        let gusset = model::both((q.z - 0.52).min(0.0).abs().max(q.x - 0.03), 2.08 - p.y + (0.89 - q.z).max(0.0));
        let gusset = model::both(gusset, (q.z - 0.90).max(p.y - 2.52));
        let out = model::add(out, mat::STEEL, foot.min(rib).min(beam).min(gusset));
        let bolt = vec3(q.x - 0.235, p.y - 0.075, (q.z - 1.02).abs() - 0.235).length() - 0.04;
        let nut = vec3(q.x - 0.20, p.y - 2.66, (p.z + 0.325).rem_euclid(0.65) - 0.10).length() - 0.035;
        let out = model::add(out, mat::DARK, bolt.min(nut));
        // lampada sotto la trave
        let shade = model::bx(p, vec3(0.0, 2.47, 0.0), vec3(0.09, 0.05, 0.50), 0.02);
        let out = model::add(out, mat::DARK, shade);
        model::add(out, mat::HALO, model::bx(p, vec3(0.0, 2.415, 0.0), vec3(0.055, 0.025, 0.45), 0.01))
    })
}
/// Armadietti in fila: ante coi cardini, feritoie, targhetta, lucchetto.
fn lockers(n: usize) -> Grid {
    let wide = 0.62;
    let long = wide * n as f32;
    Grid::sculpt(vec3(0.0, 0.0, 0.0), vec3(long, 2.2, 0.70), 0.05, |p| {
        let k = (p.x / wide).floor();
        let q = vec3(p.x - (k + 0.5) * wide, p.y, p.z);
        let body = model::bx(q, vec3(0.0, 1.08, 0.30), vec3(0.30, 0.98, 0.24), 0.02);
        let plinth = model::bx(q, vec3(0.0, 0.05, 0.28), vec3(0.32, 0.05, 0.20), 0.01);
        // il tetto è inclinato, così non ci si appoggia la roba
        let roof = model::bx(q, vec3(0.0, 2.08, 0.30), vec3(0.32, 0.035 + 0.05 * (0.55 - p.z), 0.28), 0.01);
        let door = model::bx(q, vec3(0.0, 1.08, 0.545), vec3(0.265, 0.92, 0.045), 0.015);
        // riquadro stampato e feritoie in alto e in basso
        let frame = model::bx(q, vec3(0.0, 1.05, 0.0), vec3(0.20, 0.42, 9.0), 0.04).abs();
        let mut slit: f32 = 9.0;
        for y in [0.36, 0.45, 1.62, 1.71, 1.80] {
            slit = slit.min(model::bx(q, vec3(0.0, y, 0.6), vec3(0.15, 0.022, 0.05), 0.01));
        }
        let door = model::both(door + model::groove(frame, 0.022, 0.016), -slit);
        let grip = model::bx(q, vec3(0.232, 1.05, 0.607), vec3(0.022, 0.11, 0.030), 0.01);
        let lock = model::bx(q, vec3(0.225, 0.86, 0.605), vec3(0.034, 0.040, 0.025), 0.01);
        let hinge = [0.40, 1.08, 1.76]
            .iter()
            .map(|y| model::cap(q, vec3(-0.245, y - 0.05, 0.582), vec3(-0.245, y + 0.05, 0.582), 0.024, 0.024))
            .fold(9.0, f32::min);
        let tag = model::bx(q, vec3(0.0, 1.36, 0.585), vec3(0.075, 0.035, 0.014), 0.006);
        let paint = if (k as usize) % 3 == 1 { mat::SUIT } else { mat::IRON };
        let out = model::add((0, 9.0), mat::DARK, body.min(plinth));
        let out = model::add(out, paint, door.min(roof));
        let out = model::add(out, mat::STEEL, grip.min(hinge));
        model::add(out, mat::STRIPE, tag.min(lock))
    })
}
/// Cassa di assi: ogni asse ha la sua quota, un traverso in diagonale, squadre d'acciaio coi bulloni.
fn crate_(s: f32) -> Grid {
    Grid::sculpt(Vec3::splat(-s * 0.5).with_y(0.0), vec3(s * 0.5, s, s * 0.5), 0.04, |p| {
        let h = s * 0.5;
        let q = p - Vec3::Y * h;
        let edge = q.abs();
        let plank = s / (s / 0.19).round();
        let row = (p.y / plank).floor();
        let seam = model::groove(p.y - (p.y / plank).round() * plank, 0.02, 0.022);
        let face = if edge.x > edge.z { 1 + (q.x > 0.0) as i32 } else { 3 + (q.z > 0.0) as i32 };
        let sunk = 0.050 + 0.014 * hash3(IVec3::new(row as i32, face, (s * 100.0) as i32), 9);
        let boards = model::bx(q, Vec3::ZERO, Vec3::splat(h - sunk), 0.006) + seam;
        let mut out = model::add((0, 9.0), mat::WOOD_X, boards);
        // cornice e diagonale su ogni faccia
        let side = [vec3(edge.x, q.y, q.z), vec3(edge.z, q.y, q.x), vec3(edge.y, q.x, q.z)];
        for (k, f) in side.into_iter().enumerate() {
            let slab = (f.x - h + 0.030).abs() - 0.026;
            let rim = f.y.abs().max(f.z.abs());
            let cross = ((f.y - f.z).abs() * FRAC_1_SQRT_2 - 0.05).max(rim - h + 0.03);
            let trim = model::both(slab, h - 0.09 - rim).max(rim - h + 0.004);
            out = model::add(out, if k == 2 { mat::WOOD_Z } else { mat::WOOD }, trim);
            if k < 2 {
                out = model::add(out, mat::WOOD, model::both(slab, cross));
            }
        }
        // squadre negli otto angoli
        let far = Vec3::splat(h) - edge;
        let bracket = model::both(model::bx(edge, Vec3::ZERO, Vec3::splat(h), 0.012), far.x + far.y + far.z - 0.24);
        out = model::add(out, mat::STEEL, bracket);
        let bolt = [vec3(0.0, 0.07, 0.07), vec3(0.07, 0.0, 0.07), vec3(0.07, 0.07, 0.0)];
        out = model::add(out, mat::DARK, bolt.iter().map(|b| (far - *b).length() - 0.022).fold(9.0, f32::min));
        out
    })
}

/// Le casse sparse: dove, giro, lato.
pub fn crates() -> [(Vec3, f32, f32); 6] {
    [
        (vec3(-9.6, 0.0, 4.9), 0.2, 1.1),
        (vec3(-9.5, 0.0, 6.3), -0.1, 0.9),
        (vec3(-8.3, 0.0, 6.4), 0.5, 0.7),
        (vec3(9.4, 0.0, -6.6), 0.3, 1.1),
        (vec3(8.0, 0.0, -6.9), -0.2, 0.75),
        (vec3(9.6, 0.0, 6.7), 0.1, 0.9),
    ]
}

impl World {
    pub fn depot(players: usize) -> World {
        let mut w = World::new(players);
        w.clear();
        w.fence = Some(HALF - vec3(0.5, 0.0, 0.5));
        w.add(HATCH, 0.0, curb());
        w.add(stop(Stop::Map), 0.0, table());
        w.add(stop(Stop::Rack), FRAC_PI_2, rack());
        w.add(stop(Stop::Altar), 0.0, altar());
        w.add(stop(Stop::Range), 0.0, gate());
        w.add(vec3(-8.6, 0.0, -7.7), 0.0, lockers(6));
        w.add(vec3(4.4, 0.0, -7.7), 0.0, lockers(4));
        for (at, yaw, s) in crates() {
            w.add(at, yaw, crate_(s));
        }
        w.add(vec3(-9.7, 0.0, 2.6), FRAC_PI_2 + 0.1, prop::container());
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = START + Vec3::X * 1.4 * i as f32;
            p.prev = p.pos;
        }
        w
    }
    /// Ciò che chi gioca ha davanti nel deposito.
    pub fn stop(&self) -> Option<Stop> {
        self.fence?;
        let p = self.players[0].pos;
        let far = |s: &(Stop, Vec3)| vec2(s.1.x - p.x, s.1.z - p.z).length();
        STOPS.iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|s| far(s) < 2.9).map(|s| s.0)
    }
    /// Si è buttato nella botola?
    pub fn leapt(&self) -> bool {
        let p = self.players[0].pos;
        self.fence.is_some() && Vec2::new(p.x - HATCH.x, p.z - HATCH.z).length() < HATCH_R - 0.35
    }
}
