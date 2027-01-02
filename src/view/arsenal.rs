//! Le nove armi decise da Marco il 29/12, a pezzi esatti come in `gunsmith.rs`. Una lingua sola: ferro scuro che lavora, smalto
//! d'avorio consumato che lo veste, ottone da sacrestia dove passa la Grazia, e una sola cosa accesa che dice quanto è carica.
//! Origine alla mano destra, -z avanti. Ogni arma è una lista di pezzi: il primo sta fermo, gli altri si muovono.
use super::gunsmith::{ahead, along, bend, coil, dome, grip, hoop, lathe, nut, studs, trigger};
use super::smith::{Smith, cut};
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Made {
    Organ,
    Mixer,
    Ballista,
    Seraph,
    Storm,
    Grasp,
    Eclipse,
    Jack,
    Founder,
}
impl Made {
    pub const ALL: [Made; 9] =
        [Made::Organ, Made::Mixer, Made::Ballista, Made::Seraph, Made::Storm, Made::Grasp, Made::Eclipse, Made::Jack, Made::Founder];
}

const SIDE: (Vec3, Vec3) = (Vec3::X, Vec3::Y);

fn at(c: Vec3) -> Transform {
    Transform::from_translation(c)
}
/// Anello chiuso di filo attorno all'avanti di `t`.
fn ring(s: &mut Smith, t: Transform, r: f32, y: f32, w: f32, n: usize, m: u8) {
    let p: Vec<Vec3> = (0..n).map(|k| Vec2::from_angle(k as f32 / n as f32 * TAU) * r).map(|d| t * vec3(d.x, y, d.y)).collect();
    s.wire(&p.iter().chain([&p[0]]).copied().collect::<Vec<_>>(), w, 7, m);
}
/// Penna di lamiera da `a` verso `d`, lunga `l`: larga a tre quarti, tagliata in punta. `n` è il piatto.
fn feather(s: &mut Smith, a: Vec3, d: Vec3, l: f32, w: f32, n: Vec3, m: u8) {
    let sag = n.normalize() * l * 0.10;
    let p: Vec<(Vec3, f32)> = [(0.0, 0.45), (0.18, 0.72), (0.45, 0.94), (0.72, 1.0), (0.88, 0.78), (1.0, 0.08)]
        .map(|(u, k): (f32, f32)| (a + d.normalize() * l * u - sag * u * u, w * k))
        .to_vec();
    s.blade(&p, n, w * 0.42, m);
    // la costa
    let q: Vec<Vec3> = p[..5].iter().map(|p| p.0 + n.normalize() * w * 0.17).collect();
    s.wire(&q, w * 0.10, 5, mat::BRASS);
}
/// Arco a sesto acuto, di filo: piede sinistro, piede destro, e quanto sale verso `up`.
fn ogive(s: &mut Smith, a: Vec3, b: Vec3, up: Vec3, w: f32, m: u8) {
    let top = (a + b) * 0.5 + up;
    let mut p = bend(a, a + up * 0.72, top, 7);
    p.extend(bend(top, b + up * 0.72, b, 7).into_iter().skip(1));
    s.wire(&p, w, 6, m);
}

// ---------------------------------------------------------------- Canne d'organo

/// Le otto canne: due colonne, le più lunghe in alto. Dove sta ognuna e quanto è lunga.
pub fn pipes() -> [(Vec3, f32); 8] {
    std::array::from_fn(|k| {
        let (row, x) = (k / 2, if k % 2 == 0 { -1.0 } else { 1.0 });
        (vec3(x * (0.040 + 0.004 * row as f32), 0.155 - 0.074 * row as f32, -0.10), 0.80 - 0.135 * row as f32)
    })
}
fn organ(s: &mut Smith) {
    // il somiere: la cassa da cui le canne prendono fiato
    s.pull(vec3(0.0, 0.045, 0.0), SIDE, &cut(vec2(0.092, 0.160), 0.022), (-0.135, 0.030), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, 0.045, 0.0), SIDE, &cut(vec2(0.100, 0.168), 0.026), (-0.022, 0.006), Vec2::ZERO, mat::BRASS);
    s.pull(vec3(0.0, 0.045, 0.0), SIDE, &cut(vec2(0.084, 0.150), 0.022), (0.030, 0.085), Vec2::ZERO, mat::ARMOR);
    // le canne, ognuna col suo labbro
    for (c, long) in pipes() {
        let (t, x) = (ahead(c), c.x.signum());
        let r = 0.0335;
        lathe(s, t, &[(0.012, 0.010), (0.020, 0.040), (r, 0.085)], 20, mat::BRASS);
        lathe(s, t, &[(r, 0.085), (r, long - 0.020)], 24, mat::BRASS);
        lathe(s, t, &[(r, long - 0.020), (r + 0.007, long - 0.016), (r + 0.009, long - 0.006), (r + 0.005, long), (r - 0.004, long), (r - 0.005, long - 0.10)], 24, mat::BRASS);
        lathe(s, t, &[(r - 0.0045, long - 0.09), (0.0, long - 0.09)], 20, mat::DARK);
        hoop(s, t, (r - 0.002, r + 0.0045), (0.080, 0.094), 24, mat::STEEL);
        // la bocca della canna: una fessura nera sotto un labbro d'avorio a punta
        let o = c + Vec3::X * x * (r - 0.0015);
        s.bx(o + Vec3::NEG_Z * 0.128, vec3(0.0030, 0.019, 0.011), 0.001, mat::DARK);
        let lip = [vec2(0.140, -0.021), vec2(0.140, 0.021), vec2(0.225, 0.0)];
        s.pull(o, (Vec3::NEG_Z, Vec3::Y), &lip, if x > 0.0 { (-0.0045, 0.0030) } else { (-0.0030, 0.0045) }, Vec2::ZERO, mat::ARMOR);
    }
    // la cassa: due fasce a gradini che tengono le canne, e gli archi sul fianco
    for (z, rows) in [(-0.335, 4), (-0.53, 3), (-0.66, 2)] {
        let lo = 0.155 - 0.074 * (rows as f32 - 1.0) - 0.040;
        let (c, h) = ((0.196 + lo) * 0.5, (0.196 - lo) * 0.5);
        for x in [-1.0f32, 1.0] {
            s.bx(vec3(x * 0.084, c, z), vec3(0.006, h, 0.011), 0.002, mat::CAST);
            for k in 0..rows {
                nut(s, vec3(x * 0.089, 0.155 - 0.074 * k as f32, z), Vec3::X * x, 0.0070, 0.004, mat::BRASS);
            }
        }
        for y in [0.196, lo] {
            s.bx(vec3(0.0, y, z), vec3(0.088, 0.006, 0.011), 0.002, mat::CAST);
        }
    }
    // il fastigio: cresta di punte d'avorio lungo la cima, più alta al centro
    s.pull(vec3(0.0, 0.203, 0.0), SIDE, &cut(vec2(0.013, 0.008), 0.003), (-0.69, 0.05), Vec2::ZERO, mat::ARMOR);
    for k in 0..7 {
        let z = -0.655 + 0.100 * k as f32;
        ogive(s, vec3(0.0, 0.209, z - 0.038), vec3(0.0, 0.209, z + 0.038), Vec3::Y * 0.036, 0.0042, mat::BRASS);
        s.within(at(vec3(0.0, 0.245, z)), |s| dome(s, 0.0075, mat::ARMOR));
    }
    // il mantice sotto: due assi e le pieghe di cuoio
    let (a, b) = (vec3(0.0, -0.118, -0.110), vec3(0.0, -0.118, -0.420));
    s.bx_from(a, b, vec2(0.066, 0.008), mat::WOOD_Z);
    for k in 0..5 {
        let y = -0.134 - 0.016 * k as f32;
        let w = if k % 2 == 0 { 0.058 } else { 0.070 };
        s.pull(vec3(0.0, y, 0.0), SIDE, &cut(vec2(w, 0.0085), 0.004), (-0.405 - if k % 2 == 0 { 0.0 } else { 0.010 }, -0.140), Vec2::ZERO, mat::LEATHER);
    }
    for x in [-1.0f32, 1.0] {
        s.pull(vec3(x * 0.064, 0.0, 0.0), SIDE, &cut(vec2(0.006, 0.014), 0.003), (-0.44, -0.10), vec2(0.0, 0.0), mat::CAST);
        s.rod(vec3(x * 0.062, -0.118, -0.150), vec3(x * 0.062, 0.000, -0.150), 0.007, 8, mat::STEEL);
        s.rod(vec3(x * 0.062, -0.118, -0.390), vec3(x * 0.062, 0.000, -0.390), 0.007, 8, mat::STEEL);
    }
    // impugnatura, calcio
    grip(s, vec3(0.0, -0.112, 0.030), vec3(0.0, -0.215, 0.060), 0.029);
    trigger(s, vec3(0.0, -0.130, -0.030));
    s.bx(vec3(0.0, 0.00, 0.150), vec3(0.026, 0.020, 0.070), 0.006, mat::CAST);
    s.pull(vec3(0.0, -0.01, 0.0), SIDE, &cut(vec2(0.034, 0.085), 0.016), (0.215, 0.250), vec2(0.0, 0.0), mat::LEATHER);
}
/// Gli otto registri d'avorio davanti agli occhi di chi spara: uno per canna, rientrano quando la canna è scarica.
fn stops(s: &mut Smith) {
    for k in 0..8 {
        let (x, y) = ((k % 4) as f32 - 1.5, (k / 4) as f32);
        let c = vec3(x * 0.036, 0.165 - y * 0.044, 0.085);
        s.rod(c, c + Vec3::Z * 0.022, 0.0060, 8, mat::BRASS);
        lathe(s, along(c, Vec3::Z), &[(0.0, 0.020), (0.012, 0.020), (0.0165, 0.026), (0.0165, 0.034), (0.0120, 0.039), (0.0, 0.041)], 16, mat::ARMOR);
        lathe(s, along(c, Vec3::Z), &[(0.0070, 0.0405), (0.0, 0.0425)], 12, mat::HALO);
    }
}
/// L'asse di sotto del mantice, col manico: la mano sinistra la tira giù e la ricarica.
fn bellows(s: &mut Smith) {
    s.bx_from(vec3(0.0, -0.216, -0.130), vec3(0.0, -0.216, -0.415), vec2(0.070, 0.008), mat::WOOD_Z);
    s.bx(vec3(0.0, -0.216, -0.415), vec3(0.073, 0.011, 0.008), 0.003, mat::BRASS);
    for z in [-0.215, -0.335] {
        s.rod(vec3(0.0, -0.222, z), vec3(0.0, -0.262, z), 0.008, 8, mat::BRASS);
    }
    s.rod(vec3(0.0, -0.262, -0.195), vec3(0.0, -0.262, -0.355), 0.0165, 12, mat::WOOD_Z);
}

// ---------------------------------------------------------------- Betoniera

const TUB: Vec3 = vec3(0.0, 0.085, -0.37);
/// Il tamburo punta un po' in su.
pub fn tub() -> Transform {
    at(TUB).with_rotation(Quat::from_rotation_x(0.13 - FRAC_PI_2))
}
fn mixer(s: &mut Smith) {
    // la forcella: due fianchi di ghisa che abbracciano il tamburo
    for x in [-1.0f32, 1.0] {
        let p = [vec3(x * 0.070, -0.070, 0.05), vec3(x * 0.120, -0.060, -0.10), vec3(x * 0.176, 0.020, -0.25), vec3(x * 0.186, 0.085, -0.37)];
        for w in p.windows(2) {
            s.bx_from(w[0], w[1], vec2(0.011, 0.030), mat::CAST);
        }
        s.rod(vec3(x * 0.160, 0.085, -0.37), vec3(x * 0.206, 0.085, -0.37), 0.040, 20, mat::CAST);
        lathe(s, along(vec3(x * 0.204, 0.085, -0.37), Vec3::X * x), &[(0.046, 0.0), (0.046, 0.010), (0.030, 0.018), (0.0, 0.020)], 20, mat::BRASS);
        // tre penne d'avorio lungo la forcella
        for k in 0..4 {
            let a = vec3(x * 0.196, 0.075 - 0.022 * k as f32, -0.335 + 0.040 * k as f32);
            feather(s, a, vec3(x * 0.04, 0.16 - 0.10 * k as f32, 1.0), 0.30 - 0.035 * k as f32, 0.028, Vec3::X * x, mat::ARMOR);
        }
    }
    // il motore dietro: una cassa col pignone che morde la corona
    s.pull(vec3(0.0, -0.010, 0.0), SIDE, &cut(vec2(0.082, 0.072), 0.020), (-0.080, 0.110), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, -0.010, 0.0), SIDE, &cut(vec2(0.088, 0.078), 0.022), (-0.012, 0.020), Vec2::ZERO, mat::BRASS);
    for x in [-1.0f32, 1.0] {
        for k in 0..5 {
            s.bx(vec3(x * 0.083, -0.010, 0.034 + 0.014 * k as f32), vec3(0.005, 0.045, 0.0032), 0.001, mat::STEEL);
        }
    }
    s.rod(vec3(0.0, -0.045, -0.07), vec3(0.0, -0.045, -0.22), 0.013, 10, mat::STEEL);
    lathe(s, ahead(vec3(0.0, -0.045, 0.0)), &[(0.012, 0.185), (0.026, 0.185), (0.026, 0.225), (0.012, 0.225)], 9, mat::STEEL);
    // la tramoggia, piena di calcina
    let t = along(vec3(0.0, 0.050, 0.045), vec3(0.0, 1.0, 0.25));
    lathe(s, t, &[(0.030, 0.0), (0.034, 0.030), (0.088, 0.125), (0.094, 0.126), (0.094, 0.138), (0.086, 0.138), (0.066, 0.104)], 8, mat::ARMOR);
    lathe(s, t, &[(0.074, 0.112), (0.050, 0.128), (0.022, 0.140), (0.0, 0.143)], 10, mat::CONCRETE);
    studs(s, t, 0.093, 0.132, 8, 0.0050, mat::BRASS);
    // l'ampolla dell'acqua santa che impasta
    let c = vec3(-0.112, 0.000, 0.035);
    s.rod(c - Vec3::Z * 0.070, c + Vec3::Z * 0.060, 0.026, 16, mat::VISOR);
    for z in [-0.075, 0.062] {
        hoop(s, ahead(c - Vec3::Z * z), (0.0, 0.030), (-0.010, 0.010), 16, mat::BRASS);
    }
    s.wire(&bend(c - Vec3::Z * 0.080, c + vec3(-0.01, 0.06, -0.13), vec3(-0.075, 0.03, -0.20), 8), 0.0080, 8, mat::BRASS);
    // maniglia davanti, sotto, e impugnatura
    s.bx_from(vec3(0.0, -0.088, 0.06), vec3(0.0, -0.118, -0.40), vec2(0.022, 0.014), mat::CAST);
    for x in [-1.0f32, 1.0] {
        s.rod(vec3(0.0, -0.110, -0.395), vec3(x * 0.168, 0.030, -0.300), 0.0085, 8, mat::STEEL);
    }
    s.rod(vec3(0.0, -0.125, -0.33), vec3(0.0, -0.225, -0.345), 0.020, 12, mat::LEATHER);
    hoop(s, along(vec3(0.0, -0.225, -0.345), Vec3::NEG_Y), (0.0, 0.025), (-0.004, 0.010), 14, mat::BRASS);
    grip(s, vec3(0.0, -0.088, 0.066), vec3(0.0, -0.198, 0.092), 0.029);
    trigger(s, vec3(0.0, -0.108, 0.008));
    s.pull(vec3(0.0, -0.01, 0.0), SIDE, &cut(vec2(0.060, 0.064), 0.018), (0.110, 0.140), Vec2::ZERO, mat::LEATHER);
}
/// Il tamburo, attorno al proprio asse (y = avanti): gira.
fn drum(s: &mut Smith) {
    let t = Transform::IDENTITY;
    lathe(s, t, &[(0.0, -0.245), (0.050, -0.240), (0.085, -0.222)], 28, mat::CAST);
    lathe(s, t, &[(0.085, -0.222), (0.140, -0.120), (0.158, -0.030)], 28, mat::ARMOR);
    lathe(s, t, &[(0.158, 0.030), (0.150, 0.080), (0.118, 0.215), (0.100, 0.265)], 28, mat::ARMOR);
    // la corona dentata in mezzo
    hoop(s, t, (0.140, 0.164), (-0.032, 0.032), 32, mat::CAST);
    for k in 0..28 {
        let d = Vec2::from_angle(k as f32 / 28.0 * TAU);
        s.within(along(vec3(d.x, 0.0, d.y) * 0.168, vec3(d.x, 0.0, d.y)), |s| s.bx(Vec3::ZERO, vec3(0.0095, 0.008, 0.018), 0.003, mat::STEEL));
    }
    // la fascia rossa, e la spirale d'ottone che si avvita fino alla bocca
    hoop(s, t, (0.128, 0.1465), (0.108, 0.138), 28, mat::SUIT);
    for turn in [0.0, PI] {
        let p: Vec<Vec3> = (0..=30)
            .map(|k| k as f32 / 30.0)
            .map(|u| {
                let y = 0.045 + 0.215 * u;
                let r = if y < 0.08 { 0.158 - (y - 0.03) * 0.16 } else { 0.150 - (y - 0.08) * 0.237 } + 0.004;
                let d = Vec2::from_angle(turn + u * 3.4);
                vec3(d.x * r, y, d.y * r)
            })
            .collect();
        s.wire(&p, 0.0075, 6, mat::BRASS);
    }
    // la bocca: un labbro di ferro, dentro la calcina e una luce
    lathe(s, t, &[(0.100, 0.262), (0.114, 0.268), (0.120, 0.284), (0.116, 0.302), (0.100, 0.306), (0.090, 0.300), (0.096, 0.18)], 28, mat::STEEL);
    lathe(s, t, &[(0.100, 0.165), (0.060, 0.195), (0.0, 0.175)], 20, mat::CONCRETE);
    ring(s, t, 0.093, 0.262, 0.0060, 28, mat::HALO);
    for k in 0..4 {
        let d = Vec2::from_angle(k as f32 / 4.0 * TAU + 0.4);
        s.within(along(vec3(d.x * 0.080, 0.235, d.y * 0.080), vec3(d.x, 0.0, d.y)), |s| s.bx(Vec3::ZERO, vec3(0.005, 0.016, 0.050), 0.002, mat::STEEL));
    }
}

// ---------------------------------------------------------------- Lanciatravi

fn ballista(s: &mut Smith) {
    // il fusto: legno, con le rotaie di ferro ai lati
    s.pull(vec3(0.0, -0.045, 0.0), SIDE, &cut(vec2(0.044, 0.036), 0.012), (-0.62, 0.20), Vec2::ZERO, mat::WOOD_Z);
    for x in [-1.0f32, 1.0] {
        s.pull(vec3(x * 0.056, -0.012, 0.0), SIDE, &cut(vec2(0.0075, 0.021), 0.003), (-0.66, 0.16), Vec2::ZERO, mat::STEEL);
        for z in [-0.52, -0.36, -0.20, -0.04, 0.12] {
            nut(s, vec3(x * 0.063, -0.016, z), Vec3::X * x, 0.0080, 0.005, mat::BRASS);
        }
    }
    for z in [-0.58, -0.40, -0.10] {
        s.pull(vec3(0.0, -0.048, 0.0), SIDE, &cut(vec2(0.050, 0.042), 0.014), (z - 0.016, z + 0.016), Vec2::ZERO, mat::CAST);
    }
    // la testa: un blocco di ghisa con l'occhio acceso, da cui partono le ali
    s.pull(vec3(0.0, -0.058, 0.0), SIDE, &cut(vec2(0.100, 0.034), 0.014), (-0.70, -0.58), Vec2::ZERO, mat::CAST);
    for x in [-1.0f32, 1.0] {
        s.bx(vec3(x * 0.088, -0.005, -0.640), vec3(0.017, 0.055, 0.058), 0.007, mat::CAST);
        lathe(s, along(vec3(x * 0.092, -0.062, -0.64), Vec3::Y), &[(0.0, 0.110), (0.026, 0.110), (0.030, 0.116), (0.030, 0.128), (0.014, 0.136), (0.0, 0.136)], 16, mat::BRASS);
    }
    let eye = along(vec3(0.0, -0.062, -0.700), Vec3::NEG_Z);
    lathe(s, eye, &[(0.030, 0.0), (0.030, 0.008), (0.022, 0.012), (0.019, 0.004)], 20, mat::BRASS);
    lathe(s, eye, &[(0.019, 0.003), (0.010, 0.011), (0.0, 0.013)], 16, mat::HALO);
    // l'argano dietro: due rocchetti e la ruota dentata
    s.bx(vec3(0.0, -0.040, 0.215), vec3(0.060, 0.050, 0.036), 0.008, mat::CAST);
    s.rod(vec3(-0.105, -0.020, 0.215), vec3(0.105, -0.020, 0.215), 0.012, 10, mat::STEEL);
    for x in [-1.0f32, 1.0] {
        hoop(s, along(vec3(x * 0.078, -0.020, 0.215), Vec3::X * x), (0.0, 0.040), (-0.006, 0.006), 20, mat::BRASS);
        coil(s, along(vec3(x * 0.066, -0.020, 0.215), Vec3::X * x), 0.026, (-0.006, 0.006), 2.0, 0.006, mat::LEATHER);
        // le staffe che tengono la trave
        for z in [-0.50, -0.06] {
            s.wire(&[vec3(x * 0.058, 0.0, z), vec3(x * 0.064, 0.050, z), vec3(x * 0.052, 0.090, z)], 0.0075, 7, mat::STEEL);
        }
    }
    // spalla e impugnature
    s.pull(vec3(0.0, -0.050, 0.0), SIDE, &cut(vec2(0.040, 0.078), 0.016), (0.285, 0.325), Vec2::ZERO, mat::LEATHER);
    s.bx(vec3(0.0, -0.050, 0.268), vec3(0.022, 0.030, 0.030), 0.006, mat::CAST);
    grip(s, vec3(0.0, -0.080, 0.100), vec3(0.0, -0.192, 0.130), 0.029);
    trigger(s, vec3(0.0, -0.102, 0.040));
    s.rod(vec3(0.0, -0.085, -0.330), vec3(0.0, -0.200, -0.345), 0.021, 12, mat::LEATHER);
    hoop(s, along(vec3(0.0, -0.200, -0.345), Vec3::NEG_Y), (0.0, 0.026), (-0.004, 0.010), 14, mat::BRASS);
}
/// Un'ala dell'arco: il braccio d'acciaio e sei penne. Origine al perno; `x` è il lato.
fn limb(s: &mut Smith, x: f32) {
    let arm = bend(Vec3::ZERO, vec3(x * 0.26, 0.05, -0.16), vec3(x * 0.60, 0.14, 0.02), 9);
    for w in arm.windows(2) {
        s.bx_from(w[0], w[1] + (w[1] - w[0]) * 0.12, vec2(0.019, 0.021), mat::STEEL);
    }
    hoop(s, along(Vec3::ZERO, Vec3::Y), (0.0, 0.036), (-0.034, 0.034), 18, mat::BRASS);
    // due ordini di penne: le remiganti, e sopra le corte che ne coprono l'attacco
    let flat = vec3(x * -0.25, 1.0, 0.15);
    for k in 0..8 {
        let u = k as f32 / 7.0;
        let a = arm[2 + k * 7 / 7].lerp(arm[(3 + k).min(9)], 0.3);
        let d = vec3(x * (0.10 + 0.95 * u * u), 0.02 + 0.22 * u, 1.0 - 0.45 * u);
        feather(s, a + flat * 0.004 * k as f32, d, 0.24 + 0.17 * u, 0.044, flat, mat::ARMOR);
        if k < 7 {
            feather(s, a + flat * (0.016 + 0.004 * k as f32), d + vec3(x * 0.06, 0.0, 0.0), 0.12 + 0.06 * u, 0.036, flat, if k % 2 == 0 { mat::SUIT } else { mat::ARMOR });
        }
    }
    let tip = *arm.last().unwrap();
    hoop(s, along(tip, Vec3::Y), (0.0, 0.024), (-0.026, 0.026), 14, mat::BRASS);
    // il cavo, fin dietro la trave
    s.rod(tip, vec3(x * -0.030, 0.022, 0.785), 0.0070, 7, mat::DARK);
}
/// La trave caricata: una trave di cantiere vera, ferrata in punta.
fn beam(s: &mut Smith) {
    let c = vec3(0.0, 0.052, 0.0);
    s.pull(c, SIDE, &cut(vec2(0.046, 0.046), 0.007), (-0.96, 0.14), Vec2::ZERO, mat::WOOD_Z);
    for (a, b) in [(-0.96, -0.90), (-0.72, -0.695), (0.10, 0.145)] {
        s.pull(c, SIDE, &cut(vec2(0.051, 0.051), 0.008), (a, b), Vec2::ZERO, mat::CAST);
    }
    let t = ahead(c) * Transform::from_rotation(Quat::from_rotation_y(PI / 4.0));
    lathe(s, t, &[(0.070, 0.955), (0.064, 0.985), (0.030, 1.090), (0.0, 1.150)], 4, mat::STEEL);
    for (x, y, z) in [(1.0, 0.012, -0.84), (-1.0, -0.016, -0.80), (1.0, -0.010, -0.44), (-1.0, 0.014, -0.28)] {
        s.rod(c + vec3(x * 0.044, y, z), c + vec3(x * 0.052, y, z), 0.0075, 6, mat::IRON);
    }
    // corda da tiro attorno al legno
    for k in 0..5 {
        s.pull(c, SIDE, &cut(vec2(0.0515, 0.0515), 0.012), (-0.255 + 0.013 * k as f32, -0.245 + 0.013 * k as f32), Vec2::ZERO, mat::HAY);
    }
}

// ---------------------------------------------------------------- Serafino (lanciafiamme)

fn seraph(s: &mut Smith) {
    // il corpo: un bruciatore di ghisa, l'ampolla d'olio che arde, il collo
    let t = ahead(vec3(0.0, 0.030, 0.0));
    lathe(s, t, &[(0.0, -0.050), (0.034, -0.048), (0.040, -0.040), (0.040, 0.030), (0.034, 0.040)], 24, mat::CAST);
    lathe(s, t, &[(0.034, 0.040), (0.026, 0.070), (0.026, 0.240), (0.036, 0.250), (0.036, 0.275), (0.028, 0.285)], 24, mat::CAST);
    for (a, b) in [(-0.040, -0.024), (0.014, 0.030)] {
        hoop(s, t, (0.030, 0.045), (a, b), 24, mat::BRASS);
    }
    for k in 0..7 {
        hoop(s, t, (0.020, 0.0335), (0.082 + 0.020 * k as f32, 0.090 + 0.020 * k as f32), 20, mat::STEEL);
    }
    // l'ampolla sopra, in piedi, dentro una gabbietta d'ottone
    let v = along(vec3(0.0, 0.062, 0.006), vec3(0.0, 1.0, 0.18));
    lathe(s, v, &[(0.020, 0.0), (0.030, 0.006), (0.030, 0.014)], 18, mat::BRASS);
    lathe(s, v, &[(0.026, 0.014), (0.045, 0.045), (0.047, 0.068), (0.036, 0.100), (0.016, 0.122), (0.015, 0.136)], 24, mat::FIRE);
    lathe(s, v, &[(0.019, 0.130), (0.021, 0.136), (0.021, 0.150), (0.010, 0.158), (0.010, 0.168), (0.0, 0.172)], 16, mat::BRASS);
    for k in 0..4 {
        let d = Vec2::from_angle(k as f32 / 4.0 * TAU + 0.78);
        let d = vec3(d.x, 0.0, d.y);
        let p: Vec<Vec3> = bend(d * 0.030 + Vec3::Y * 0.010, d * 0.072 + Vec3::Y * 0.075, d * 0.020 + Vec3::Y * 0.140, 8).into_iter().map(|p| v * p).collect();
        s.wire(&p, 0.0038, 6, mat::BRASS);
    }
    s.wire(&bend(vec3(0.026, 0.055, -0.020), vec3(0.062, 0.050, -0.090), vec3(0.030, 0.030, -0.160), 10), 0.0065, 8, mat::BRASS);
    // la fiammella che non si spegne mai, davanti sotto
    s.wire(&bend(vec3(0.0, 0.002, -0.150), vec3(0.0, -0.040, -0.220), vec3(0.0, -0.020, -0.310), 9), 0.0060, 8, mat::BRASS);
    lathe(s, along(vec3(0.0, -0.022, -0.310), vec3(0.0, 0.5, -1.0)), &[(0.007, 0.0), (0.011, 0.006), (0.010, 0.016), (0.0, 0.034)], 12, mat::FIRE);
    // la bocca
    lathe(s, t, &[(0.026, 0.285), (0.020, 0.300), (0.020, 0.335), (0.026, 0.345), (0.018, 0.345), (0.014, 0.300)], 20, mat::STEEL);
    lathe(s, t, &[(0.015, 0.322), (0.0, 0.326)], 12, mat::FIRE);
    grip(s, vec3(0.0, -0.020, 0.030), vec3(0.0, -0.140, 0.056), 0.030);
    trigger(s, vec3(0.0, -0.030, -0.036));
}
/// Le sei ali del serafino attorno alla bocca; `open` 0 chiuse, 1 spalancate.
fn plumes(s: &mut Smith, open: f32) {
    let c = vec3(0.0, 0.030, -0.262);
    for k in 0..6 {
        let d = Vec2::from_angle(k as f32 / 6.0 * TAU + PI / 6.0).extend(0.0);
        let out = 0.16 + 0.75 * open;
        feather(s, c + d * 0.036, d * out + Vec3::NEG_Z, 0.185, 0.026, d, mat::ARMOR);
        s.within(along(c + d * 0.034, d), |s| dome(s, 0.013, mat::BRASS));
    }
}

// ---------------------------------------------------------------- Lanciasaette

fn storm(s: &mut Smith) {
    // cassa: il blocco della pila, con le fasce rosse
    s.pull(vec3(0.0, 0.030, 0.0), SIDE, &cut(vec2(0.040, 0.050), 0.014), (-0.110, 0.060), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, 0.030, 0.0), SIDE, &cut(vec2(0.045, 0.055), 0.016), (-0.120, -0.098), Vec2::ZERO, mat::BRASS);
    s.pull(vec3(0.0, 0.030, 0.0), SIDE, &cut(vec2(0.045, 0.055), 0.016), (0.030, 0.052), Vec2::ZERO, mat::BRASS);
    for x in [-1.0f32, 1.0] {
        // la finestra con la saetta incisa
        let z = |p: [(f32, f32); 4]| p.map(|(a, b)| vec2(a, b));
        s.bx(vec3(x * 0.040, 0.032, -0.034), vec3(0.003, 0.033, 0.046), 0.001, mat::ARMOR);
        for q in [z([(-0.016, 0.026), (0.004, 0.026), (-0.006, 0.000), (-0.020, 0.000)]), z([(-0.010, 0.006), (0.014, 0.006), (-0.012, -0.030), (-0.006, -0.006)])] {
            s.pull(vec3(x * 0.0425, 0.032, -0.034), (Vec3::Z, Vec3::Y), &q, (-0.0016, 0.0016), Vec2::ZERO, mat::HALO);
        }
    }
    // la forca sta in piedi: di fianco si vedono le due saette
    let up = at(vec3(0.0, 0.030, 0.0)) * Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)) * at(vec3(0.0, -0.030, 0.0));
    s.within(up, |s| {
    // gli isolatori di porcellana: dischi d'avorio uno sull'altro, due colonne che si aprono
    for x in [-1.0f32, 1.0] {
        let (a, d) = (vec3(x * 0.024, 0.030, -0.115), vec3(x * 0.20, 0.0, -1.0).normalize());
        let t = along(a, d);
        lathe(s, t, &[(0.011, 0.0), (0.011, 0.250)], 14, mat::STEEL);
        for k in 0..6 {
            let (y, r) = (0.016 + 0.027 * k as f32, 0.034 - 0.0022 * k as f32);
            lathe(s, t, &[(0.012, y), (r * 0.8, y + 0.002), (r, y + 0.009), (r * 0.9, y + 0.014), (0.016, y + 0.020)], 22, mat::ARMOR);
        }
        // i rebbi: due saette di ferro, spezzate due volte, che tornano verso il centro
        let line = [(0.17, 0.060), (0.27, 0.104), (0.285, 0.066), (0.385, 0.096), (0.40, 0.056), (0.52, 0.030)];
        let q = |k: usize| vec3(x * line[k].1, 0.030, -0.115 - line[k].0);
        for k in 0..5 {
            let w = 0.0175 - 0.0028 * k as f32;
            s.bx_from(q(k), q(k + 1), vec2(w * 0.55, w), mat::BRASS);
            s.rod(q(k) - Vec3::Y * w * 1.15, q(k) + Vec3::Y * w * 1.15, w * 0.62, 10, mat::STEEL);
        }
        s.rod(q(5), q(5) + vec3(-x * 0.012, 0.0, -0.05), 0.0045, 6, mat::STEEL);
    }
    });
    // in mezzo la sfera, con la punta del parafulmine
    let t = ahead(vec3(0.0, 0.030, 0.0));
    lathe(s, t, &[(0.008, 0.110), (0.008, 0.300)], 12, mat::STEEL);
    let ball: Vec<(f32, f32)> = (0..=10).map(|k| k as f32 / 10.0 * PI).map(|a| (a.sin() * 0.034, 0.322 - a.cos() * 0.034)).collect();
    lathe(s, t, &ball, 24, mat::BRASS);
    lathe(s, t, &[(0.007, 0.350), (0.0055, 0.44), (0.0, 0.50)], 10, mat::STEEL);
    coil(s, t, 0.0150, (0.150, 0.285), 9.0, 0.0042, mat::BRASS);
    // i due cavi
    for x in [-1.0f32, 1.0] {
        s.wire(&bend(vec3(x * 0.020, 0.084, 0.040), vec3(x * 0.050, 0.150, -0.04), vec3(x * 0.036, 0.058, -0.135), 12), 0.0065, 8, mat::DARK);
    }
    grip(s, vec3(0.0, -0.022, 0.030), vec3(0.0, -0.142, 0.056), 0.030);
    trigger(s, vec3(0.0, -0.034, -0.036));
}
/// L'aureola di rame dietro la sfera: gira sempre più svelta mentre si carica.
fn crown(s: &mut Smith) {
    let t = ahead(vec3(0.0, 0.030, 0.0));
    ring(s, t, 0.072, 0.305, 0.0055, 30, mat::HALO);
    for k in 0..6 {
        let d = Vec2::from_angle(k as f32 / 6.0 * TAU).extend(0.0) * 0.072 + vec3(0.0, 0.030, -0.305);
        s.within(along(d, Vec3::NEG_Z), |s| s.bx(Vec3::ZERO, vec3(0.008, 0.011, 0.008), 0.002, mat::BRASS));
    }
}

// ---------------------------------------------------------------- mani di metallo

/// Come sono fatte le dita di un guanto d'arma: quanto si piegano, quanto si aprono, quanto sono grosse.
struct Paw {
    curl: [f32; 3],
    open: f32,
    fat: f32,
    long: f32,
    plate: u8,
    joint: u8,
    claw: bool,
}
/// Un guanto che punta avanti, palmo in giù (-y), pollice verso `-side`. Origine al polso.
fn paw(s: &mut Smith, side: f32, p: &Paw) {
    let f = p.fat;
    // dorso: tre lastre una sull'altra, e il palmo di cuoio
    s.bx(vec3(0.0, -0.006, -0.070), vec3(0.056 * f, 0.022 * f, 0.062), 0.010, mat::LEATHER);
    for (k, (z, w)) in [(-0.030, 0.056), (-0.066, 0.061), (-0.102, 0.063)].into_iter().enumerate() {
        let t = at(vec3(0.0, 0.020 * f + 0.004 * (2 - k) as f32, z)).with_rotation(Quat::from_rotation_x(-0.10));
        s.within(t, |s| {
            let v = [vec2(-w * f, -0.016), vec2(-w * f * 0.72, 0.012), vec2(w * f * 0.72, 0.012), vec2(w * f, -0.016)];
            s.pull(Vec3::ZERO, SIDE, &v, (-0.022, 0.022), Vec2::ZERO, p.plate);
            s.pull(Vec3::ZERO, SIDE, &v.map(|q| q * vec2(1.03, 1.0) + vec2(0.0, 0.002)), (-0.024, -0.018), Vec2::ZERO, mat::BRASS);
        });
    }
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.030 * f;
        let long = p.long * [0.90, 1.0, 0.96, 0.78][if side > 0.0 { k } else { 3 - k }];
        let root = at(vec3(x, 0.006, -0.128)).with_rotation(Quat::from_rotation_y(-(k as f32 - 1.5) * p.open) * Quat::from_rotation_x(-p.curl[0]));
        finger(s, root, long, f * 0.0155, p);
    }
    let thumb = at(vec3(-side * 0.052 * f, -0.008, -0.052)).with_rotation(Quat::from_rotation_y(side * (0.55 + p.open)) * Quat::from_rotation_x(-p.curl[0] * 0.55) * Quat::from_rotation_z(-side * 0.7));
    finger(s, thumb, p.long * 0.86, f * 0.0175, p);
}
fn finger(s: &mut Smith, root: Transform, long: f32, r: f32, p: &Paw) {
    let mut t = root;
    for (k, l) in [0.044, 0.034, 0.030].map(|l| l * long).into_iter().enumerate() {
        if k > 0 {
            t = t * Transform::from_rotation(Quat::from_rotation_x(-p.curl[k]));
        }
        let w = r * (1.0 - 0.10 * k as f32);
        s.within(t, |s| {
            s.rod(Vec3::X * -w * 1.10, Vec3::X * w * 1.10, w * 0.92, 12, p.joint);
            s.rod(Vec3::ZERO, Vec3::NEG_Z * l, w * 0.80, 10, mat::LEATHER);
            if k == 2 && p.claw {
                s.blade(&[(vec3(0.0, w * 0.3, 0.004), w * 1.05), (vec3(0.0, w * 0.55, -l * 0.7), w * 0.95), (vec3(0.0, -w * 0.6, -l * 1.75), w * 0.10)], Vec3::Y, w * 1.5, p.plate);
            } else {
                let v = [vec2(-w * 1.12, -w * 0.35), vec2(-w * 0.72, w * 1.05), vec2(w * 0.72, w * 1.05), vec2(w * 1.12, -w * 0.35)];
                s.pull(Vec3::ZERO, SIDE, &v, (-l * 0.92, -l * 0.14), Vec2::ZERO, p.plate);
                if k == 2 {
                    s.within(along(Vec3::NEG_Z * l, Vec3::NEG_Z), |s| dome(s, w * 0.95, p.plate));
                }
            }
        });
        t = t * at(Vec3::NEG_Z * l);
    }
}
/// Il polsino a svaso, da `z0` al gomito.
fn cuff(s: &mut Smith, (a, b): (f32, f32), (r, q): (f32, f32), m: u8) {
    let t = ahead(Vec3::ZERO);
    lathe(s, t, &[(q, -b), (r + (q - r) * 0.35, -(a + b) * 0.5), (r, -a)], 24, m);
    lathe(s, t, &[(r - 0.008, -a), (q - 0.010, -b)], 24, mat::LEATHER);
    for (z, w) in [(b, q), (a, r)] {
        hoop(s, t, (w - 0.008, w + 0.006), (-z - 0.008, -z + 0.008), 24, mat::BRASS);
    }
    studs(s, t, q + 0.004, -b + 0.0, 12, 0.0055, mat::STEEL);
}

// ---------------------------------------------------------------- La Presa (telecinesi)

fn grasp(s: &mut Smith) {
    paw(s, 1.0, &Paw { curl: [-0.22, 0.34, 0.42], open: 0.26, fat: 1.35, long: 1.75, plate: mat::ARMOR, joint: mat::BRASS, claw: true });
    cuff(s, (0.030, 0.290), (0.056, 0.092), mat::ARMOR);
    // l'occhio sul dorso: guarda ciò che hai preso
    let t = along(vec3(0.0, 0.050, -0.064), vec3(0.0, 1.0, -0.15));
    lathe(s, t, &[(0.040, 0.0), (0.040, 0.008), (0.033, 0.015), (0.027, 0.010)], 24, mat::BRASS);
    lathe(s, t, &[(0.028, 0.008), (0.020, 0.018), (0.012, 0.0215)], 20, mat::ARMOR);
    lathe(s, t, &[(0.013, 0.021), (0.006, 0.0235), (0.0, 0.024)], 16, mat::HALO);
    // ciglia d'ottone
    for k in 0..12 {
        let d = Vec2::from_angle(k as f32 / 12.0 * TAU);
        let (a, b) = (t * vec3(d.x * 0.037, 0.008, d.y * 0.037), t * vec3(d.x * 0.056, 0.014, d.y * 0.056));
        s.rod(a, b, 0.0028, 5, mat::BRASS);
    }
    // gli sfiati del calore lungo l'avambraccio: tre feritoie accese per parte
    for x in [-1.0f32, 1.0] {
        for k in 0..3 {
            let z = 0.095 + 0.060 * k as f32;
            let r = 0.060 + 0.036 * (z - 0.03) / 0.26;
            let d = vec3(x * 0.78, 0.62, 0.0).normalize();
            let c = d * (r + 0.001) + Vec3::Z * z;
            s.within(at(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), |s| {
                s.bx(Vec3::ZERO, vec3(0.019, 0.005, 0.022), 0.003, mat::CAST);
                for j in -1i32..=1 {
                    s.bx(vec3(0.0, 0.0045, 0.012 * j as f32), vec3(0.014, 0.0022, 0.0032), 0.001, mat::FIRE);
                }
            });
        }
    }
}
/// Le tre ruote sottili che girano attorno al polso mentre tiene qualcosa.
fn orbits(s: &mut Smith) {
    for (k, (r, z)) in [(0.108, 0.020), (0.124, 0.055), (0.112, 0.090)].into_iter().enumerate() {
        let t = ahead(Vec3::Z * z) * Transform::from_rotation(Quat::from_rotation_x(0.10 * (k as f32 - 1.0)));
        ring(s, t, r, 0.0, 0.0042, 40, if k == 1 { mat::HALO } else { mat::BRASS });
        for j in 0..8 {
            let d = Vec2::from_angle(j as f32 / 8.0 * TAU) * r;
            s.within(along(t * vec3(d.x, 0.0, d.y), t.rotation * vec3(d.x, 0.0, d.y)), |s| dome(s, 0.0075, mat::BRASS));
        }
    }
}

// ---------------------------------------------------------------- Eclissi (buchi neri)

const SUN: Vec3 = vec3(0.0, 0.050, -0.270);
fn eclipse(s: &mut Smith) {
    // la cassa, e il collo che regge l'ostensorio
    s.pull(vec3(0.0, 0.040, 0.0), SIDE, &cut(vec2(0.034, 0.042), 0.012), (-0.120, 0.075), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, 0.066, 0.0), SIDE, &cut(vec2(0.039, 0.022), 0.009), (-0.110, 0.066), Vec2::ZERO, mat::ARMOR);
    let t = ahead(vec3(0.0, 0.050, 0.0));
    lathe(s, t, &[(0.034, 0.110), (0.040, 0.118), (0.040, 0.136), (0.024, 0.146), (0.020, 0.170), (0.030, 0.182), (0.034, 0.192), (0.022, 0.204)], 24, mat::BRASS);
    // le due ampolle dei colpi: un punto nero sotto vetro, una per lato
    for x in [-1.0f32, 1.0] {
        let c = vec3(x * 0.056, 0.030, -0.030);
        for k in 0..6 {
            let d = Vec2::from_angle(k as f32 / 6.0 * TAU).extend(0.0) * 0.0195;
            s.rod(c + d - Vec3::Z * 0.036, c + d + Vec3::Z * 0.036, 0.0026, 5, mat::BRASS);
        }
        ring(s, ahead(c), 0.0165, 0.0, 0.0022, 20, mat::HALO);
        for z in [-0.040, 0.040] {
            hoop(s, ahead(c - Vec3::Z * z), (0.0, 0.0240), (-0.008, 0.008), 16, mat::BRASS);
        }
        let ball: Vec<(f32, f32)> = (0..=8).map(|k| k as f32 / 8.0 * PI).map(|a| (a.sin() * 0.0140, -a.cos() * 0.0140)).collect();
        lathe(s, at(c), &ball, 16, mat::TAR);
    }
    // l'anello e i quattro artigli che tengono il buio senza toccarlo
    let o = ahead(SUN);
    hoop(s, o, (0.082, 0.104), (-0.014, 0.014), 36, mat::BRASS);
    hoop(s, o, (0.098, 0.110), (-0.007, 0.007), 36, mat::ARMOR);
    studs(s, o, 0.109, 0.0, 16, 0.0050, mat::BRASS);
    for k in 0..4 {
        let d = Vec2::from_angle(k as f32 / 4.0 * TAU + PI / 4.0).extend(0.0);
        s.wire(&bend(vec3(0.0, 0.050, -0.196) + d * 0.014, SUN + d * 0.082 + Vec3::Z * 0.060, SUN + d * 0.090, 9), 0.0078, 8, mat::CAST);
        let p = [(SUN + d * 0.086, 0.010), (SUN + d * 0.066 + Vec3::NEG_Z * 0.012, 0.008), (SUN + d * 0.050 + Vec3::NEG_Z * 0.004, 0.001)];
        s.blade(&p, Vec3::NEG_Z, 0.010, mat::STEEL);
    }
    grip(s, vec3(0.0, 0.000, 0.040), vec3(0.0, -0.122, 0.066), 0.030);
    trigger(s, vec3(0.0, -0.012, -0.028));
}
/// La raggiera attorno all'anello, dritti e ondati uno sì e uno no: gira quando si carica.
fn rays(s: &mut Smith) {
    for k in 0..24 {
        let a = k as f32 / 24.0 * TAU;
        let (d, e) = (Vec2::from_angle(a).extend(0.0), Vec2::from_angle(a + FRAC_PI_2).extend(0.0));
        let long = [0.120, 0.064, 0.090, 0.064][k % 4];
        if k % 2 == 0 {
            s.blade(&[(d * 0.106, 0.0095), (d * (0.106 + long * 0.5), 0.0065), (d * (0.106 + long), 0.0005)], Vec3::NEG_Z, 0.0085, mat::BRASS);
        } else {
            let p: Vec<(Vec3, f32)> = (0..=8).map(|j| j as f32 / 8.0).map(|u| (d * (0.106 + long * u) + e * (u * TAU).sin() * 0.0060, 0.0068 * (1.0 - u) + 0.0004)).collect();
            s.blade(&p, Vec3::NEG_Z, 0.0070, mat::ARMOR);
        }
    }
}
/// Il buio in mezzo, col bordo che brucia.
fn dark(s: &mut Smith) {
    let ball: Vec<(f32, f32)> = (0..=14).map(|k| k as f32 / 14.0 * PI).map(|a| (a.sin() * 0.044, -a.cos() * 0.044)).collect();
    lathe(s, Transform::IDENTITY, &ball, 28, mat::TAR);
    ring(s, ahead(Vec3::ZERO), 0.0565, 0.0, 0.0040, 40, mat::HALO);
}

// ---------------------------------------------------------------- Martello pneumatico

fn jack(s: &mut Smith) {
    let t = ahead(Vec3::ZERO);
    // le corna: il manubrio a T, con le molle che mangiano il rinculo
    s.bx(vec3(0.0, 0.0, 0.150), vec3(0.060, 0.040, 0.030), 0.010, mat::CAST);
    for x in [-1.0f32, 1.0] {
        s.wire(&bend(vec3(x * 0.050, 0.0, 0.150), vec3(x * 0.120, 0.0, 0.150), vec3(x * 0.140, 0.0, 0.180), 6), 0.016, 10, mat::STEEL);
        s.rod(vec3(x * 0.128, 0.0, 0.172), vec3(x * 0.250, 0.0, 0.212), 0.0190, 14, mat::LEATHER);
        hoop(s, along(vec3(x * 0.250, 0.0, 0.212), vec3(x, 0.0, 0.33)), (0.0, 0.0240), (-0.006, 0.010), 14, mat::BRASS);
        s.rod(vec3(x * 0.040, 0.0, 0.125), vec3(x * 0.040, 0.0, 0.040), 0.0090, 8, mat::STEEL);
        coil(s, ahead(vec3(x * 0.040, 0.0, 0.0)), 0.0150, (-0.122, -0.045), 5.0, 0.0045, mat::BRASS);
    }
    // il cilindro: tre ordini di alette
    lathe(s, t, &[(0.0, -0.045), (0.060, -0.042), (0.068, -0.030), (0.068, 0.180), (0.060, 0.190)], 28, mat::CAST);
    for k in 0..7 {
        hoop(s, t, (0.060, 0.080), (-0.018 + 0.027 * k as f32, -0.008 + 0.027 * k as f32), 28, mat::ARMOR);
    }
    s.pull(vec3(0.0, 0.082, 0.0), SIDE, &cut(vec2(0.020, 0.012), 0.005), (-0.185, 0.030), Vec2::ZERO, mat::BRASS);
    // due scarichi a tromba, verso l'alto e indietro
    for x in [-1.0f32, 1.0] {
        let a = vec3(x * 0.066, 0.030, -0.140);
        let p = bend(a, a + vec3(x * 0.070, 0.050, 0.0), a + vec3(x * 0.055, 0.095, 0.130), 9);
        s.wire(&p, 0.0120, 10, mat::BRASS);
        lathe(s, along(p[9], p[9] - p[8]), &[(0.012, -0.004), (0.015, 0.020), (0.028, 0.046), (0.030, 0.052), (0.026, 0.050), (0.010, 0.010)], 18, mat::BRASS);
    }
    // la campana: è lei la massa battente, e a ogni colpo suona
    lathe(s, t, &[(0.040, 0.180), (0.052, 0.190), (0.078, 0.206), (0.094, 0.232), (0.101, 0.280), (0.108, 0.340), (0.124, 0.392), (0.150, 0.428), (0.158, 0.444), (0.154, 0.456), (0.140, 0.452), (0.112, 0.400), (0.094, 0.330)], 40, mat::BRASS);
    for y in [0.256, 0.268, 0.372, 0.420] {
        let r = [0.0985, 0.1005, 0.118, 0.146][[0.256, 0.268, 0.372, 0.420].iter().position(|v| *v == y).unwrap()];
        ring(s, t, r, y, 0.0042, 40, mat::BRASS);
    }
    // l'iscrizione: lettere d'avorio incastonate attorno
    for k in 0..18 {
        let d = Vec2::from_angle(k as f32 / 18.0 * TAU);
        let d = vec3(d.x, d.y, 0.0);
        let c = d * 0.106 + Vec3::NEG_Z * 0.318;
        let h = if k % 3 == 0 { 0.018 } else { 0.012 };
        s.within(at(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), |s| s.bx(Vec3::ZERO, vec3(0.0055, 0.004, h), 0.001, mat::ARMOR));
    }
    lathe(s, t, &[(0.088, 0.345), (0.0, 0.340)], 24, mat::DARK);
    ring(s, t, 0.098, 0.378, 0.0060, 36, mat::HALO);
}
/// Lo scalpello: va e viene.
fn chisel(s: &mut Smith) {
    let t = ahead(Vec3::ZERO);
    lathe(s, t, &[(0.030, 0.300), (0.030, 0.480), (0.044, 0.490), (0.044, 0.520), (0.030, 0.530)], 20, mat::STEEL);
    lathe(s, t, &[(0.026, 0.528), (0.026, 0.640)], 6, mat::STEEL);
    let side = [(vec3(0.0, 0.0, -0.620), 0.026), (vec3(0.0, 0.0, -0.680), 0.040), (vec3(0.0, 0.0, -0.800), 0.050), (vec3(0.0, 0.0, -0.870), 0.046), (vec3(0.0, 0.0, -0.900), 0.030)];
    s.blade(&side, Vec3::Y, 0.040, mat::STEEL);
    s.pull(vec3(0.0, 0.0, 0.0), SIDE, &cut(vec2(0.030, 0.021), 0.006), (-0.700, -0.600), Vec2::ZERO, mat::CAST);
}

// ---------------------------------------------------------------- Guanti da fonditore

/// Un pugno: `side` 1 destro. Crogiolo sul dorso, blocco di ghisa sulle nocche.
fn founder(s: &mut Smith, side: f32) {
    paw(s, -side, &Paw { curl: [1.15, 1.35, 1.0], open: 0.0, fat: 1.45, long: 1.30, plate: mat::CAST, joint: mat::STEEL, claw: false });
    cuff(s, (0.020, 0.330), (0.074, 0.104), mat::CAST);
    // le nocche: quattro magli d'acciaio, e tra l'uno e l'altro si vede la colata
    s.bx(vec3(0.0, 0.006, -0.178), vec3(0.078, 0.026, 0.022), 0.006, mat::FIRE);
    for k in 0..4 {
        let (x, rise) = ((k as f32 - 1.5) * 0.045, [0.0, 0.006, 0.006, 0.0][k]);
        let c = vec3(x, 0.006 + rise, -0.150);
        lathe(s, ahead(c) * Transform::from_rotation(Quat::from_rotation_y(PI / 6.0)), &[(0.0, 0.0), (0.019, 0.0), (0.019, 0.028), (0.025, 0.034), (0.025, 0.070), (0.020, 0.078), (0.010, 0.084), (0.0, 0.085)], 6, mat::BRASS);
        hoop(s, ahead(c), (0.018, 0.0275), (0.044, 0.054), 12, mat::ARMOR);
    }
    // il crogiolo sul polso: metallo fuso che sciaborda, col becco verso le nocche
    let t = at(vec3(0.0, 0.078, 0.058));
    lathe(s, t, &[(0.0, -0.030), (0.040, -0.026), (0.056, 0.000), (0.062, 0.040), (0.066, 0.046), (0.062, 0.052), (0.054, 0.046), (0.050, 0.024)], 24, mat::CAST);
    lathe(s, t, &[(0.053, 0.034), (0.020, 0.037), (0.0, 0.037)], 20, mat::FIRE);
    hoop(s, t, (0.050, 0.064), (0.006, 0.018), 24, mat::BRASS);
    s.bx_from(vec3(0.0, 0.112, 0.000), vec3(0.0, 0.050, -0.135), vec2(0.020, 0.007), mat::CAST);
    s.bx_from(vec3(0.0, 0.119, 0.002), vec3(0.0, 0.059, -0.148), vec2(0.009, 0.004), mat::FIRE);
    for x in [-1.0f32, 1.0] {
        // i pistoni che spingono il pugno
        s.rod(vec3(x * 0.100, 0.006, 0.210), vec3(x * 0.092, 0.006, 0.060), 0.0165, 14, mat::BRASS);
        s.rod(vec3(x * 0.092, 0.006, 0.065), vec3(x * 0.080, 0.006, -0.180), 0.0085, 10, mat::STEEL);
        nut(s, vec3(x * 0.100, 0.006, 0.214), Vec3::Z, 0.0190, 0.010, mat::STEEL);
        // smalto sul polsino
        for k in 0..3 {
            let (a, z) = (x * (0.35 + 0.48 * k as f32), 0.215);
            let d = vec3(a.sin(), a.cos(), 0.0);
            s.blade(&[(d * 0.094 + Vec3::Z * (z - 0.085), 0.006), (d * 0.099 + Vec3::Z * (z - 0.04), 0.021), (d * 0.108 + Vec3::Z * (z + 0.100), 0.024)], d, 0.016, mat::ARMOR);
        }
    }
}

// ---------------------------------------------------------------- ricariche in mano

/// Un blocco di calce legato con la cinghia, da calcare nella tramoggia. Origine al centro.
fn lime(s: &mut Smith) {
    s.bx(Vec3::ZERO, vec3(0.046, 0.042, 0.040), 0.010, mat::CONCRETE);
    s.bx(Vec3::ZERO, vec3(0.048, 0.044, 0.010), 0.004, mat::LEATHER);
    s.bx(Vec3::ZERO, vec3(0.010, 0.0445, 0.042), 0.004, mat::LEATHER);
    s.within(at(vec3(0.0, 0.044, 0.0)), |s| dome(s, 0.010, mat::BRASS));
}
/// Un'ampolla d'olio col tappo d'ottone, da avvitare in cima al Serafino a testa in giù. Origine al centro.
fn flask(s: &mut Smith) {
    let t = at(Vec3::ZERO);
    lathe(s, t, &[(0.012, -0.062), (0.014, -0.040), (0.030, -0.018), (0.034, 0.010), (0.026, 0.034), (0.0, 0.038)], 20, mat::FIRE);
    lathe(s, t, &[(0.0, -0.070), (0.016, -0.070), (0.017, -0.050), (0.013, -0.046)], 16, mat::BRASS);
    lathe(s, t, &[(0.028, 0.030), (0.024, 0.042), (0.0, 0.046)], 18, mat::BRASS);
}

/// Il buio di un buco nero aperto: una palla di raggio 1.
pub fn pupil() -> Mesh {
    let mut s = Smith::default();
    let ball: Vec<(f32, f32)> = (0..=24).map(|k| k as f32 / 24.0 * PI).map(|a| (a.sin(), -a.cos())).collect();
    lathe(&mut s, Transform::IDENTITY, &ball, 48, mat::TAR);
    s.done()
}

/// Quanti pezzi ha un'arma, al più.
pub const PARTS: usize = 4;
/// Un pezzo a riposo nelle coordinate dell'arma.
pub fn rest(arm: Made, part: usize) -> Transform {
    match (arm, part) {
        (Made::Mixer, 1) => tub(),
        (Made::Ballista, 1 | 2) => at(vec3(if part == 1 { -0.092 } else { 0.092 }, 0.030, -0.64)),
        (Made::Eclipse, 1 | 2) => at(SUN),
        (Made::Founder, 1) => at(vec3(-0.42, 0.0, 0.0)),
        _ => Transform::IDENTITY,
    }
}
pub fn made(arm: Made, part: usize) -> Option<Mesh> {
    let mut s = Smith::default();
    match (arm, part) {
        (Made::Organ, 0) => organ(&mut s),
        (Made::Organ, 1) => stops(&mut s),
        (Made::Organ, 2) => bellows(&mut s),
        (Made::Mixer, 0) => mixer(&mut s),
        (Made::Mixer, 1) => drum(&mut s),
        (Made::Mixer, 2) => lime(&mut s),
        (Made::Ballista, 0) => ballista(&mut s),
        (Made::Ballista, 1) => limb(&mut s, -1.0),
        (Made::Ballista, 2) => limb(&mut s, 1.0),
        (Made::Ballista, 3) => beam(&mut s),
        (Made::Seraph, 0) => seraph(&mut s),
        (Made::Seraph, 1) => plumes(&mut s, 0.45),
        (Made::Seraph, 2) => flask(&mut s),
        (Made::Storm, 0) => storm(&mut s),
        (Made::Storm, 1) => crown(&mut s),
        (Made::Grasp, 0) => grasp(&mut s),
        (Made::Grasp, 1) => orbits(&mut s),
        (Made::Eclipse, 0) => eclipse(&mut s),
        (Made::Eclipse, 1) => rays(&mut s),
        (Made::Eclipse, 2) => dark(&mut s),
        (Made::Jack, 0) => jack(&mut s),
        (Made::Jack, 1) => chisel(&mut s),
        (Made::Founder, 0) => founder(&mut s, 1.0),
        (Made::Founder, 1) => founder(&mut s, -1.0),
        _ => return None,
    }
    Some(s.done())
}
