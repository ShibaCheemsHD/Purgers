//! Le armi del grado 2, a pezzi esatti: tornio, piegatrice, viti. Stessi pezzi, stesse prese, stessi assi e ingombri di
//! `tools.rs`, che resta il disegno di prima e dice dove stanno mani, cardini e bocca.
use super::smith::{Smith, cut};
use super::tools::{DIAL, DRUMS, HINGE, LEVER, SPOKE, VALVE};
use crate::sim::Arm;
use crate::sim::arms::DRUM;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Verso di un pezzo tornito: l'asse del tornio guarda avanti (-z).
pub(super) fn ahead(c: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}
pub(super) fn along(c: Vec3, d: Vec3) -> Transform {
    Transform::from_translation(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()))
}
/// Tornito attorno a `t`: profilo (raggio, avanti), dal fondo alla punta.
pub(super) fn lathe(s: &mut Smith, t: Transform, p: &[(f32, f32)], n: usize, m: u8) {
    let p: Vec<Vec2> = p.iter().map(|(r, y)| vec2(*r, *y)).collect();
    s.within(t, |s| s.turn(Vec3::ZERO, &p, (0.0, TAU), n, n > 6, 0.0, m));
}
/// Fascia con gli spigoli smussati: raggio dentro e fuori, da `a` a `b`.
pub(super) fn hoop(s: &mut Smith, t: Transform, (r, q): (f32, f32), (a, b): (f32, f32), n: usize, m: u8) {
    let e = ((q - r) * 0.35).min((b - a) * 0.3);
    lathe(s, t, &[(r, a), (q - e, a), (q, a + e), (q, b - e), (q - e, b), (r, b), (r, a)], n, m);
}
/// Teste di ribattino in cerchio sul fianco di un cilindro.
pub(super) fn studs(s: &mut Smith, t: Transform, r: f32, y: f32, n: usize, size: f32, m: u8) {
    for k in 0..n {
        let d = Vec2::from_angle((k as f32 + 0.5) / n as f32 * TAU);
        let d = vec3(d.x, 0.0, d.y);
        s.within(t * along(d * r + Vec3::Y * y, d), |s| dome(s, size, m));
    }
}
pub(super) fn dome(s: &mut Smith, r: f32, m: u8) {
    let p = [vec2(r, 0.0), vec2(r * 0.8, r * 0.5), vec2(r * 0.35, r * 0.72), vec2(0.0, r * 0.75)];
    s.turn(Vec3::ZERO, &p, (0.0, TAU), 8, true, 0.0, m);
}
/// Dado esagonale o vite, con la testa verso `d`.
pub(super) fn nut(s: &mut Smith, c: Vec3, d: Vec3, r: f32, h: f32, m: u8) {
    let d = d.normalize();
    s.rod(c, c + d * h, r, 6, m);
    s.rod(c, c + d * h * 1.5, r * 0.5, 8, m);
}
/// Curva dolce per tre punti.
pub(super) fn bend(a: Vec3, b: Vec3, c: Vec3, n: usize) -> Vec<Vec3> {
    (0..=n).map(|k| k as f32 / n as f32).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)).collect()
}
/// Molla o spirale attorno all'avanti di `t`.
pub(super) fn coil(s: &mut Smith, t: Transform, r: f32, (a, b): (f32, f32), turns: f32, w: f32, m: u8) {
    let n = (turns * 12.0) as usize;
    let p: Vec<Vec3> = (0..=n)
        .map(|k| k as f32 / n as f32)
        .map(|u| {
            let d = Vec2::from_angle(u * turns * TAU);
            t * vec3(d.x * r, a + (b - a) * u, d.y * r)
        })
        .collect();
    s.wire(&p, w, 5, m);
}
/// Calcio di pistola: guance di legno zigrinate su un telaio d'acciaio, fondello, viti.
pub(super) fn grip(s: &mut Smith, a: Vec3, b: Vec3, r: f32) {
    let d = (b - a).normalize();
    let len = a.distance(b);
    let t = Transform::from_translation(a).with_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::X, d, Vec3::X.cross(d))));
    s.within(t, |s| {
        // sezione ovale: più lunga che larga
        let oval = |w: f32, h: f32| -> Vec<Vec2> { (0..12).map(|k| Vec2::from_angle(k as f32 / 12.0 * TAU) * vec2(w, h)).collect() };
        let up = (Vec3::Z, Vec3::X);
        s.pull(Vec3::ZERO, up, &oval(r * 1.16, r * 0.50), (-0.012, len + 0.004), Vec2::ZERO, mat::STEEL);
        s.pull(Vec3::ZERO, up, &oval(r * 1.04, r * 0.94), (0.004, len - 0.004), Vec2::ZERO, mat::WOOD);
        let rows = (len / 0.0085) as usize;
        for k in 2..rows - 1 {
            let y = 0.0085 * k as f32;
            s.pull(Vec3::Y * y, up, &oval(r * 0.98, r * 1.0), (0.0, 0.0042), Vec2::ZERO, mat::WOOD);
        }
        s.pull(Vec3::ZERO, up, &oval(r * 1.26, r * 1.02), (len, len + 0.012), Vec2::ZERO, mat::STEEL);
        s.pull(Vec3::ZERO, up, &oval(r * 1.08, r * 0.84), (len + 0.012, len + 0.018), Vec2::ZERO, mat::STEEL);
        for x in [-1.0, 1.0] {
            s.within(along(vec3(x * r * 0.96, len * 0.5, 0.0), Vec3::X * x), |s| dome(s, 0.0065, mat::BRASS));
        }
    });
}
/// Ponticello e grilletto, attorno a `c`.
pub(super) fn trigger(s: &mut Smith, c: Vec3) {
    let p: Vec<Vec3> = (0..=10).map(|k| k as f32 / 10.0 * std::f32::consts::PI).map(|a| c + vec3(0.0, 0.020 - a.sin() * 0.056, -a.cos() * 0.040)).collect();
    s.wire(&p, 0.0050, 6, mat::STEEL);
    s.wire(&bend(c + vec3(0.0, 0.026, 0.006), c + vec3(0.0, 0.002, 0.004), c + vec3(0.0, -0.016, -0.010), 5), 0.0055, 6, mat::STEEL);
}

fn boiler(s: &mut Smith) {
    let mid = vec3(0.0, 0.03, 0.0);
    let t = ahead(mid);
    // il serbatoio: due fondi bombati e tre virole di lamiera verniciata, chiodate
    let r = 0.111;
    let mut p = vec![(0.0, -0.236), (0.040, -0.232), (0.072, -0.220), (0.096, -0.200), (r, -0.172)];
    lathe(s, t, &p, 32, mat::CAST);
    lathe(s, t, &[(r, -0.172), (r, 0.160)], 32, mat::PAINT);
    p = vec![(r, 0.160), (0.098, 0.186), (0.078, 0.202), (0.060, 0.208)];
    lathe(s, t, &p, 32, mat::CAST);
    for (a, b) in [(-0.186, -0.150), (-0.018, 0.018), (0.142, 0.174)] {
        hoop(s, t, (r - 0.004, r + 0.0075), (a, b), 32, mat::STEEL);
        for y in [a + 0.008, b - 0.008] {
            studs(s, t, r + 0.0065, y, 22, 0.0048, mat::STEEL);
        }
    }
    // la giunta lungo il fianco, e la targa del costruttore
    for x in [-1.0f32, 1.0] {
        let d = vec3(x * 0.62, -0.78, 0.0).normalize();
        s.within(Transform::from_translation(mid + d * r).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), |s| {
            s.bx(Vec3::ZERO, vec3(0.013, 0.0045, 0.165), 0.002, mat::STEEL);
            for k in 0..13 {
                s.within(Transform::from_xyz(0.0, 0.004, -0.15 + 0.025 * k as f32), |s| dome(s, 0.0045, mat::STEEL));
            }
        });
    }
    let d = vec3(-0.62, 0.78, 0.0);
    s.within(Transform::from_translation(mid + d * (r - 0.001) + Vec3::Z * 0.085).with_rotation(Quat::from_rotation_arc(Vec3::Y, d)), |s| {
        s.bx(Vec3::ZERO, vec3(0.022, 0.004, 0.032), 0.002, mat::BRASS);
        for k in 0..4 {
            s.bx(vec3(-0.012 + 0.008 * k as f32, 0.0045, -0.002 * (k % 2) as f32), vec3(0.0016, 0.001, 0.022 - 0.004 * (k % 3) as f32), 0.0005, mat::CAST);
        }
    });
    // il livello dell'acqua: un tubo di vetro tra due rubinetti, con la gabbia
    for x in [-1.0f32, 1.0] {
        let c = vec3(x * 0.128, 0.045, -0.083);
        for z in [-0.062, 0.062] {
            let e = c + Vec3::Z * z;
            s.rod(vec3(x * 0.098, 0.042, e.z), e + Vec3::X * x * 0.010, 0.0095, 8, mat::BRASS);
            nut(s, e - Vec3::X * x * 0.018, Vec3::X * x, 0.0135, 0.010, mat::BRASS);
        }
        s.rod(c - Vec3::Z * 0.056, c + Vec3::Z * 0.056, 0.0088, 10, mat::VISOR);
        for y in [-0.013, 0.013] {
            s.rod(c + vec3(x * 0.007, y, -0.064), c + vec3(x * 0.007, y, 0.064), 0.0026, 5, mat::STEEL);
        }
    }
    // il manicotto in cui la canna rincula
    let axis = ahead(Vec3::ZERO);
    lathe(s, axis, &[(0.066, 0.150), (0.082, 0.156), (0.086, 0.176), (0.086, 0.196), (0.078, 0.200), (0.078, 0.226), (0.086, 0.230), (0.086, 0.240), (0.080, 0.246), (0.052, 0.246)], 28, mat::CAST);
    for k in 0..10 {
        let d = Vec2::from_angle((k as f32 + 0.5) / 10.0 * TAU) * 0.066;
        nut(s, vec3(d.x, d.y, -0.244), Vec3::NEG_Z, 0.0070, 0.006, mat::STEEL);
    }
    // il tubo del vapore, coi bocchettoni esagonali
    let (a, b) = (vec3(0.0, 0.135, -0.030), vec3(0.0, 0.080, -0.215));
    let path = [vec![a], bend(a + Vec3::Y * 0.030, a + vec3(0.0, 0.066, -0.004), a + vec3(0.0, 0.066, -0.050), 6), bend(vec3(0.0, 0.201, -0.140), vec3(0.0, 0.200, -0.212), vec3(0.0, 0.140, -0.215), 7), vec![b]].concat();
    s.wire(&path, 0.0135, 10, mat::BRASS);
    nut(s, a - Vec3::Y * 0.004, Vec3::Y, 0.025, 0.020, mat::BRASS);
    nut(s, b - Vec3::Y * 0.006, Vec3::Y, 0.024, 0.020, mat::BRASS);
    hoop(s, along(a, Vec3::NEG_Y), (0.0, 0.030), (-0.004, 0.012), 20, mat::STEEL);
    // la gomma, fasciata a spirale
    let path = bend(vec3(0.085, 0.0, 0.18), vec3(0.150, -0.10, 0.10), vec3(0.030, -0.085, -0.02), 26);
    s.wire(&path, 0.0105, 8, mat::DARK);
    for w in path.windows(2).step_by(2) {
        s.rod(w[0], w[0].lerp(w[1], 0.55), 0.0128, 8, mat::DARK);
    }
    for (p, q) in [(path[0], path[1]), (path[26], path[25])] {
        nut(s, p - (q - p) * 0.3, q - p, 0.0175, 0.016, mat::BRASS);
    }
    // manometro rivolto a chi la porta: cassa, vetro acceso, tacche
    s.rod(vec3(0.0, 0.125, 0.10), DIAL - Vec3::Y * 0.040, 0.0105, 10, mat::BRASS);
    nut(s, vec3(0.0, 0.136, 0.10), Vec3::Y, 0.019, 0.014, mat::BRASS);
    let back = along(DIAL, Vec3::Z);
    lathe(s, back, &[(0.0, -0.020), (0.040, -0.018), (0.047, -0.010), (0.047, 0.014), (0.051, 0.018), (0.051, 0.026), (0.046, 0.030), (0.041, 0.028), (0.039, 0.020)], 28, mat::BRASS);
    lathe(s, back, &[(0.039, 0.0205), (0.0, 0.0215)], 28, mat::VISOR);
    for k in 0..9 {
        let d = Vec2::from_angle(-0.7 + k as f32 / 8.0 * 4.54);
        let l = if k % 2 == 0 { 0.010 } else { 0.006 };
        let c = DIAL + (d * 0.036).extend(0.0225);
        s.rod(c, c - (d * l).extend(0.0), 0.0015, 4, mat::DARK);
    }
    // il perno della valvola
    s.rod(vec3(-0.08, 0.05, 0.085), VALVE, 0.0085, 10, mat::BRASS);
    nut(s, vec3(-0.095, 0.057, 0.085), SPOKE, 0.017, 0.014, mat::BRASS);
    // il castello: una trave alleggerita, viti a vista
    let beam = cut(vec2(0.026, 0.022), 0.006);
    s.pull(vec3(0.0, -0.084, 0.0), (Vec3::X, Vec3::Y), &beam, (-0.235, 0.135), Vec2::ZERO, mat::CAST);
    for x in [-1.0f32, 1.0] {
        s.bx(vec3(x * 0.026, -0.084, -0.125), vec3(0.003, 0.012, 0.075), 0.002, mat::STEEL);
        s.bx(vec3(x * 0.027, -0.086, 0.035), vec3(0.0045, 0.030, 0.062), 0.003, mat::STEEL);
        for z in [-0.190, -0.060, -0.012, 0.082] {
            nut(s, vec3(x * 0.029, -0.084, z), Vec3::X * x, 0.0070, 0.0045, mat::STEEL);
        }
    }
    for z in [-0.165, 0.080] {
        // le selle che reggono il serbatoio
        s.bx(vec3(0.0, -0.072, z), vec3(0.036, 0.020, 0.016), 0.005, mat::STEEL);
    }
    grip(s, vec3(0.0, -0.10, 0.096), vec3(0.0, -0.206, 0.115), 0.029);
    trigger(s, vec3(0.0, -0.126, 0.035));
    // il cuscino di cuoio dietro, a spicchi
    lathe(s, along(vec3(0.0, 0.03, 0.225), Vec3::Z), &[(0.070, 0.0), (0.080, 0.012), (0.080, 0.030), (0.070, 0.046), (0.042, 0.054), (0.0, 0.056)], 28, mat::LEATHER);
    hoop(s, along(vec3(0.0, 0.03, 0.225), Vec3::Z), (0.060, 0.084), (0.004, 0.013), 28, mat::STEEL);
    // la rotaia su cui scorre la maniglia
    s.pull(vec3(-0.118, 0.020, 0.0), (Vec3::X, Vec3::Y), &cut(vec2(0.0075, 0.012), 0.003), (-0.480, -0.160), Vec2::ZERO, mat::STEEL);
    s.bx(vec3(-0.118, 0.020, -0.478), vec3(0.012, 0.017, 0.006), 0.002, mat::CAST);
    for z in [-0.215, -0.175] {
        s.rod(vec3(-0.070, 0.008, z), vec3(-0.118, 0.020, z), 0.0105, 8, mat::STEEL);
        nut(s, vec3(-0.124, 0.021, z), Vec3::NEG_X, 0.0095, 0.006, mat::STEEL);
    }
}
fn barrel(s: &mut Smith) {
    let t = ahead(Vec3::ZERO);
    lathe(s, t, &[(0.0, 0.14), (0.043, 0.14), (0.043, 0.56), (0.050, 0.566), (0.050, 0.600)], 24, mat::CAST);
    // il paracalore: anelli e stecche, in mezzo si vede la canna
    for (a, b) in [(0.236, 0.262), (0.310, 0.322), (0.372, 0.384), (0.434, 0.446), (0.522, 0.548)] {
        let w = if b - a > 0.02 { 0.0795 } else { 0.0735 };
        hoop(s, t, (0.062, w), (a, b), 28, if b - a > 0.02 { mat::STEEL } else { mat::ARMOR });
    }
    for k in 0..8 {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        let p = [vec2(0.064, 0.25), vec2(0.072, 0.25), vec2(0.072, 0.535), vec2(0.064, 0.535), vec2(0.064, 0.25)];
        s.within(t, |s| s.turn(Vec3::ZERO, &p, (a - 0.21, a + 0.21), 3, true, 0.0, mat::ARMOR));
        let d = Vec2::from_angle(-a);
        for z in [-0.249, -0.535] {
            s.within(along(vec3(d.x, d.y, 0.0) * 0.079 + Vec3::Z * z, vec3(d.x, d.y, 0.0)), |s| dome(s, 0.0055, mat::STEEL));
        }
    }
    // la bocca svasata, annerita dentro, con l'orlo arrotolato
    let wide = |z: f32| 0.054 + (z - 0.56f32).clamp(0.0, 0.18).powf(1.25) * 0.62;
    let mut p: Vec<(f32, f32)> = vec![(0.050, 0.548), (0.060, 0.552), (0.060, 0.568)];
    p.extend((1..=7).map(|k| 0.568 + 0.024 * k as f32).map(|z| (wide(z), z)));
    lathe(s, t, &p, 32, mat::STEEL);
    let q: Vec<(f32, f32)> = (0..=7).rev().map(|k| 0.572 + 0.0234 * k as f32).map(|z| (wide(z) - 0.006, z)).collect();
    lathe(s, t, &q, 32, mat::DARK);
    let rim = wide(0.736);
    let ring: Vec<(f32, f32)> = (0..=8).map(|k| Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.0075).map(|v| (rim + v.x, 0.738 + v.y)).collect();
    lathe(s, t, &ring, 32, mat::BRASS);
    lathe(s, t, &[(0.056, 0.602), (0.030, 0.602), (0.024, 0.628), (0.012, 0.632), (0.012, 0.606), (0.0, 0.606)], 16, mat::BRASS);
}
fn valve(s: &mut Smith) {
    let t = along(VALVE, SPOKE);
    let ring: Vec<Vec3> = (0..=28).map(|k| k as f32 / 28.0 * TAU).map(|a| t * vec3(a.cos() * 0.040, 0.010, a.sin() * 0.040)).collect();
    // chiuso esatto, se no l'anello ha le teste
    let ring: Vec<Vec3> = ring[..28].iter().chain([&ring[0]]).copied().collect();
    s.wire(&ring, 0.0062, 8, mat::PAINT);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        s.rod(t.translation, t * vec3(a.cos() * 0.038, 0.010, a.sin() * 0.038), 0.0042, 6, mat::PAINT);
    }
    nut(s, VALVE - SPOKE * 0.002, SPOKE, 0.0110, 0.014, mat::BRASS);
    let k = t * vec3(0.040, 0.010, 0.0);
    s.rod(k, k + SPOKE * 0.026, 0.0080, 10, mat::WOOD);
}
fn needle(s: &mut Smith) {
    s.wire(&[DIAL + Vec3::Z * 0.026 - Vec3::Y * 0.008, DIAL + vec3(0.0, 0.031, 0.026)], 0.0026, 5, mat::DARK);
    s.within(along(DIAL + Vec3::Z * 0.023, Vec3::Z), |s| dome(s, 0.0075, mat::BRASS));
}
fn pump(s: &mut Smith) {
    s.bx(vec3(-0.122, 0.020, LEVER.z), vec3(0.017, 0.022, 0.034), 0.004, mat::CAST);
    for z in [-0.022, 0.022] {
        nut(s, vec3(-0.139, 0.020, LEVER.z + z), Vec3::NEG_X, 0.0080, 0.005, mat::STEEL);
    }
    // l'arco di ferro che regge il manico
    let y = |k: f32| LEVER + Vec3::Y * k;
    let path = [vec![y(0.080)], bend(y(0.092) + Vec3::X * 0.004, vec3(-0.160, 0.128, LEVER.z), vec3(-0.140, 0.036, LEVER.z), 6)].concat();
    s.wire(&path, 0.0085, 8, mat::STEEL);
    let path = [vec![y(-0.076)], bend(y(-0.090) + Vec3::X * 0.004, vec3(-0.160, -0.070, LEVER.z), vec3(-0.140, 0.004, LEVER.z), 6)].concat();
    s.wire(&path, 0.0085, 8, mat::STEEL);
    let t = Transform::from_translation(LEVER);
    let wood: Vec<(f32, f32)> = (0..=10).map(|k| k as f32 / 10.0 * 2.0 - 1.0).map(|u| (0.0245 - 0.0045 * u * u, u * 0.066)).collect();
    lathe(s, t, &wood, 14, mat::WOOD);
    for u in [-0.070f32, 0.070] {
        hoop(s, t, (0.0, 0.0225), (u - 0.006, u + 0.006), 14, mat::BRASS);
    }
}

fn punch(s: &mut Smith) {
    let side = (Vec3::X, Vec3::Y);
    // il castello: ponte sopra, culla sotto, fondello, e in mezzo il vano del tamburo
    s.pull(vec3(0.0, 0.034, 0.0), side, &cut(vec2(0.031, 0.011), 0.004), (-0.350, 0.024), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, 0.012, 0.0), side, &cut(vec2(0.036, 0.032), 0.007), (-0.352, -0.124), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, -0.078, 0.0), side, &cut(vec2(0.020, 0.0095), 0.004), (-0.130, 0.030), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, -0.040, 0.0), side, &cut(vec2(0.024, 0.036), 0.005), (-0.140, -0.122), Vec2::ZERO, mat::CAST);
    s.pull(vec3(0.0, -0.012, 0.0), side, &cut(vec2(0.036, 0.070), 0.009), (0.010, 0.036), Vec2::ZERO, mat::CAST);
    for x in [-1.0f32, 1.0] {
        s.bx(vec3(x * 0.036, 0.004, -0.240), vec3(0.0035, 0.016, 0.092), 0.002, mat::STEEL);
        for (y, z) in [(0.004, -0.322), (0.004, -0.158), (-0.045, 0.023), (0.022, 0.023)] {
            nut(s, vec3(x * 0.037, y, z), Vec3::X * x, 0.0065, 0.004, mat::STEEL);
        }
    }
    // il cardine del tamburo
    s.rod(HINGE - Vec3::Z * 0.082, HINGE - Vec3::Z * 0.064, 0.0105, 10, mat::STEEL);
    s.rod(HINGE - Vec3::Z * 0.075, vec3(-0.018, -0.010, HINGE.z - 0.075), 0.0085, 8, mat::STEEL);
    // il cane, con la cresta zigrinata
    s.wire(&bend(vec3(0.0, 0.030, 0.034), vec3(0.0, 0.075, 0.036), vec3(0.0, 0.100, 0.066), 6), 0.0082, 8, mat::STEEL);
    s.bx(vec3(0.0, 0.100, 0.066), vec3(0.012, 0.0055, 0.011), 0.003, mat::STEEL);
    grip(s, vec3(0.0, -0.045, 0.052), vec3(0.0, -0.172, 0.072), 0.031);
    // la canna del pistone, sotto il carrello
    lathe(s, ahead(vec3(0.0, 0.045, 0.0)), &[(0.030, 0.340), (0.034, 0.344), (0.034, 0.378), (0.030, 0.382), (0.024, 0.382)], 18, mat::STEEL);
    trigger(s, vec3(0.0, -0.092, -0.030));
}
fn slide(s: &mut Smith) {
    let side = (Vec3::X, Vec3::Y);
    let c = vec3(0.0, 0.072, 0.0);
    // un guscio a U: tetto e due fianchi, aperto dove si vede il pistone acceso
    let roof = [vec2(-0.040, 0.004), vec2(-0.027, 0.028), vec2(0.027, 0.028), vec2(0.040, 0.004)];
    s.pull(c, side, &roof, (-0.384, 0.024), Vec2::ZERO, mat::ARMOR);
    for x in [-1.0f32, 1.0] {
        for (a, b) in [(-0.384, -0.292), (-0.158, 0.024)] {
            s.pull(c + vec3(x * 0.034, -0.012, 0.0), side, &cut(vec2(0.0065, 0.017), 0.003), (a, b), Vec2::ZERO, mat::ARMOR);
        }
        s.pull(c + vec3(x * 0.034, -0.024, 0.0), side, &cut(vec2(0.0065, 0.0055), 0.002), (-0.30, -0.15), Vec2::ZERO, mat::STEEL);
        for k in 0..7 {
            s.bx(c + vec3(x * 0.0405, -0.010, 0.012 - 0.0085 * k as f32), vec3(0.0022, 0.013, 0.0024), 0.0008, mat::STEEL);
        }
        for z in [-0.345, -0.120] {
            nut(s, c + vec3(x * 0.040, -0.012, z), Vec3::X * x, 0.0078, 0.004, mat::STEEL);
        }
    }
    s.rod(c + vec3(0.0, -0.012, -0.30), c + vec3(0.0, -0.012, -0.15), 0.020, 12, mat::VISOR);
    // rigatura contro i riflessi, tacca e mirino
    for k in 0..14 {
        s.bx(c + vec3(0.0, 0.0285, -0.335 + 0.022 * k as f32), vec3(0.011, 0.0016, 0.0050), 0.0008, mat::STEEL);
    }
    s.pull(c + vec3(0.0, 0.028, -0.360), (Vec3::Z, Vec3::Y), &[vec2(-0.016, 0.0), vec2(0.016, 0.0), vec2(0.006, 0.020), vec2(-0.002, 0.020)], (-0.0030, 0.0030), Vec2::ZERO, mat::BRASS);
    for x in [-0.013, 0.013] {
        s.bx(c + vec3(x, 0.036, 0.008), vec3(0.0075, 0.009, 0.007), 0.002, mat::STEEL);
    }
}
fn chambers(s: &mut Smith) {
    let t = ahead(DRUMS);
    let n = DRUM as usize;
    lathe(s, t, &[(0.0, -0.058), (0.070, -0.058), (0.074, -0.054), (0.074, -0.036), (0.066, -0.032)], 32, mat::STEEL);
    lathe(s, t, &[(0.058, -0.034), (0.058, 0.058)], 32, mat::CAST);
    lathe(s, t, &[(0.066, 0.040), (0.071, 0.044), (0.071, 0.056), (0.067, 0.060), (0.020, 0.060), (0.020, 0.068), (0.0, 0.070)], 32, mat::STEEL);
    for k in 0..n {
        let d = Vec2::from_angle(k as f32 / n as f32 * TAU) * 0.050;
        let c = DRUMS + d.extend(0.0);
        // ogni camera è una canna a sé; davanti la bocca, dietro il fondello del colpo
        s.rod(c + Vec3::Z * 0.034, c - Vec3::Z * 0.050, 0.0195, 12, mat::PAINT);
        lathe(s, ahead(c), &[(0.0155, 0.0605), (0.0155, 0.0625), (0.0120, 0.0625), (0.0115, 0.0585), (0.0, 0.0585)], 12, mat::DARK);
        lathe(s, along(c, Vec3::Z), &[(0.0150, 0.0575), (0.0150, 0.0600), (0.0060, 0.0605), (0.0050, 0.0590), (0.0, 0.0590)], 12, mat::BRASS);
    }
    // la tacca chiara che dice se ha girato
    s.bx(DRUMS + vec3(0.0, 0.0735, 0.045), vec3(0.0060, 0.0024, 0.0085), 0.001, mat::STRIPE);
}
fn piston(s: &mut Smith) {
    let t = ahead(vec3(0.0, 0.045, 0.0));
    lathe(s, t, &[(0.0, 0.315), (0.0200, 0.315), (0.0200, 0.462)], 18, mat::STEEL);
    coil(s, t, 0.0285, (0.384, 0.456), 5.0, 0.0046, mat::STEEL);
    lathe(s, t, &[(0.020, 0.458), (0.044, 0.458), (0.048, 0.462), (0.048, 0.474), (0.044, 0.478), (0.030, 0.480), (0.030, 0.494)], 24, mat::CAST);
    for k in 0..6 {
        let d = Vec2::from_angle(k as f32 / 6.0 * TAU) * 0.038;
        nut(s, vec3(d.x, 0.045 + d.y, -0.477), Vec3::NEG_Z, 0.0062, 0.005, mat::STEEL);
    }
    // la punta temprata: quattro facce, il filo consumato
    s.within(t * Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)), |s| {
        let p = [vec2(0.040, 0.488), vec2(0.042, 0.494), vec2(0.038, 0.520), vec2(0.018, 0.572), vec2(0.0, 0.590)];
        s.turn(Vec3::ZERO, &p, (0.0, TAU), 4, false, 0.0, mat::STEEL);
    });
    hoop(s, t, (0.026, 0.0325), (0.480, 0.489), 20, mat::BRASS);
}
fn loader(s: &mut Smith) {
    let t = ahead(Vec3::ZERO);
    lathe(s, t, &[(0.0, -0.026), (0.018, -0.026), (0.022, -0.021), (0.022, 0.018), (0.016, 0.022)], 16, mat::STEEL);
    for k in 0..12 {
        let d = Vec2::from_angle(k as f32 / 12.0 * TAU) * 0.0220;
        s.rod(vec3(d.x, d.y, 0.018), vec3(d.x, d.y, -0.014), 0.0024, 5, mat::STEEL);
    }
    lathe(s, t, &[(0.0, 0.021), (0.060, 0.021), (0.064, 0.025), (0.064, 0.036), (0.060, 0.040), (0.0, 0.040)], 28, mat::CAST);
    for k in 0..DRUM as usize {
        let d = Vec2::from_angle(k as f32 / DRUM as f32 * TAU) * 0.050;
        let c = ahead(vec3(d.x, d.y, 0.0));
        lathe(s, c, &[(0.0, 0.034), (0.0135, 0.034), (0.0135, 0.040), (0.0110, 0.042), (0.0110, 0.074)], 12, mat::BRASS);
        lathe(s, c, &[(0.0110, 0.074), (0.0095, 0.086), (0.0050, 0.095), (0.0, 0.097)], 12, mat::VISOR);
    }
}

/// La lama del Raschiatoio e il suo attacco, pezzo per pezzo: piastra, tagliente avvitato, traversa, bracci.
fn blade(s: &mut Smith) {
    // di piatto: x di lato, v in avanti
    let flat = (Vec3::X, Vec3::NEG_Z);
    let wide = |v: f32| 0.405 + (v - 1.39) * 0.26;
    // la piastra si apre dritta verso il filo
    let slab = |s: &mut Smith, (a, b): (f32, f32), left: Option<f32>, right: Option<f32>| {
        let side = |x: Option<f32>, v: f32, k: f32| x.unwrap_or(k * wide(v));
        let p = [vec2(side(left, a, -1.0), a), vec2(side(right, a, 1.0), a), vec2(side(right, b, 1.0), b), vec2(side(left, b, -1.0), b)];
        s.pull(Vec3::ZERO, flat, &p, (-0.0125, 0.0125), Vec2::ZERO, mat::STEEL);
    };
    // due fori per appenderla: attorno a loro un riquadro a parte
    let (near, far) = (1.435, 1.545);
    slab(s, (1.400, near), None, None);
    slab(s, (near, far), None, Some(-0.110));
    slab(s, (near, far), Some(0.110), None);
    for a in [-FRAC_PI_2, FRAC_PI_2] {
        let t = Transform::from_translation(vec3(0.0, 0.0, -1.490)).with_rotation(Quat::from_rotation_x(a));
        s.within(t, |s| s.holed(Vec3::Z * 0.0125, IVec2::new(2, 1), 0.110, 0.0135, 0.0125, mat::STEEL));
    }
    slab(s, (far, 1.640), None, None);
    // il tagliente: un ferro da cambiare, tenuto da una fila di dadi, con poche tacche nette
    let nicks = [(-0.365f32, 0.010f32, 0.008f32), (-0.130, 0.013, 0.012), (0.068, 0.006, 0.005), (0.272, 0.017, 0.014), (0.405, 0.007, 0.006)];
    let (heel, start, edge) = (1.622, 1.662, 1.738);
    let strap = [(-1.0, heel), (1.0, heel), (1.0, start), (-1.0, start)].map(|(k, v): (f32, f32)| vec2(k * wide(v), v));
    s.pull(Vec3::ZERO, flat, &strap, (-0.0160, 0.0160), Vec2::ZERO, mat::ARMOR);
    let mut line = vec![(-wide(start), -wide(edge), edge)];
    for (x, w, deep) in nicks {
        line.extend([(x - w, x - w, edge), (x, x, edge - deep), (x + w, x + w, edge)]);
    }
    line.push((wide(start), wide(edge), edge));
    s.honed(&line, start, (0.0160, 0.0018), mat::ARMOR);
    // la traversa, con le strisce di vernice tagliate a squadra e girate verso il centro
    s.bx(vec3(0.0, 0.0, -1.388), vec3(0.425, 0.024, 0.027), 0.006, mat::CAST);
    for k in 0..3 {
        for x in [-1.0f32, 1.0] {
            let c = x * (0.0625 + 0.125 * k as f32);
            let slant = |lo: f32, hi: f32| [vec2(c - 0.026 - x * 0.021, lo), vec2(c + 0.026 - x * 0.021, lo), vec2(c + 0.026 + x * 0.021, hi), vec2(c - 0.026 + x * 0.021, hi)];
            for y in [(0.0232, 0.0252), (-0.0252, -0.0232)] {
                s.pull(Vec3::ZERO, flat, &slant(1.3675, 1.4085), y, Vec2::ZERO, mat::STRIPE);
            }
            s.pull(Vec3::ZERO, (Vec3::X, Vec3::Y), &slant(-0.0175, 0.0175), (-1.3618, -1.3598), Vec2::ZERO, mat::STRIPE);
        }
    }
    s.bx(vec3(0.0, 0.0, -1.262), vec3(0.064, 0.034, 0.074), 0.009, mat::CAST);
    s.bx(vec3(0.0, 0.0, -1.262), vec3(0.024, 0.0365, 0.050), 0.003, mat::BRASS);
    for x in [-1.0f32, 1.0] {
        // due bracci di ferro piatto, dritti, col perno dove piegano
        let (a, m, b) = (vec3(0.050 * x, 0.0, -1.216), vec3(0.172 * x, 0.0, -1.222), vec3(0.338 * x, 0.0, -1.372));
        s.bx_from(a, m, vec2(0.0150, 0.0115), mat::CAST);
        s.bx_from(m, b, vec2(0.0150, 0.0115), mat::CAST);
        s.rod(m - Vec3::Y * 0.0165, m + Vec3::Y * 0.0165, 0.0215, 12, mat::CAST);
        s.rod(m - Vec3::Y * 0.0205, m + Vec3::Y * 0.0205, 0.0100, 6, mat::STEEL);
        s.bx_from(vec3(0.050 * x, 0.0, -1.306), vec3(0.186 * x, 0.0, -1.372), vec2(0.0115, 0.0095), mat::CAST);
        for y in [-1.0f32, 1.0] {
            // le nervature stampate e i dadi del tagliente
            s.bx(vec3(0.205 * x, y * 0.0125, -1.570), vec3(0.165, 0.0042, 0.0085), 0.0030, mat::STEEL);
            for k in 0..4 {
                nut(s, vec3(x * (0.058 + 0.118 * k as f32), y * 0.0155, -1.642), Vec3::Y * y, 0.0090, 0.0050, mat::STEEL);
            }
        }
    }
}
fn scraper(s: &mut Smith) {
    let t = ahead(Vec3::ZERO);
    lathe(s, t, &[(0.0, -0.545), (0.0185, -0.545), (0.0195, 0.0), (0.0205, 1.110)], 14, mat::STEEL);
    // cuoio a spirale tra due ghiere
    for (a, b) in [(-0.44, 0.24), (0.50, 0.74)] {
        lathe(s, t, &[(0.0265, a), (0.0275, (a + b) * 0.5), (0.0265, b)], 14, mat::LEATHER);
        coil(s, t, 0.0258, (a, b), (b - a) * 34.0, 0.0052, mat::LEATHER);
        for y in [a, b] {
            hoop(s, t, (0.018, 0.0340), (y - 0.011, y + 0.011), 16, mat::BRASS);
            studs(s, t, 0.0335, y, 4, 0.0042, mat::STEEL);
        }
    }
    // pomolo e anello
    lathe(s, t, &[(0.0, -0.590), (0.014, -0.588), (0.030, -0.574), (0.034, -0.558), (0.028, -0.542), (0.020, -0.536)], 16, mat::CAST);
    let ring: Vec<Vec3> = (0..20).map(|k| k as f32 / 20.0 * TAU).map(|a| vec3(a.cos() * 0.026, 0.0, 0.610 + a.sin() * 0.026)).collect();
    s.wire(&ring.iter().chain([&ring[0]]).copied().collect::<Vec<_>>(), 0.0052, 7, mat::STEEL);
    // la gorbia: si allarga verso la lama, fermata da due perni passanti
    lathe(s, t, &[(0.021, 1.080), (0.031, 1.084), (0.033, 1.100), (0.029, 1.108), (0.031, 1.140), (0.044, 1.200), (0.046, 1.215)], 18, mat::CAST);
    for z in [-1.128f32, -1.160] {
        s.rod(vec3(-0.044, 0.0, z), vec3(0.044, 0.0, z), 0.0068, 8, mat::STEEL);
    }
    for y in [-1.0f32, 1.0] {
        for (x, z) in [(-0.042, -1.225), (0.042, -1.225), (-0.042, -1.300), (0.042, -1.300)] {
            nut(s, vec3(x, y * 0.032, z), Vec3::Y * y, 0.0110, 0.0075, mat::STEEL);
        }
        for k in -3i32..=3 {
            s.within(along(vec3(k as f32 * 0.125, y * 0.0232, -1.388), Vec3::Y * y), |s| dome(s, 0.0110, mat::STEEL));
        }
    }
}

/// Un pezzo dell'arma nel grado 2, numerati come in `tools::form`.
pub fn made(arm: Arm, part: usize) -> Option<Mesh> {
    let mut s = Smith::default();
    match (arm, part) {
        (Arm::Scraper, 0) => {
            scraper(&mut s);
            return Some(s.done());
        }
        // la lama sta per conto suo: è lei che cresce
        (Arm::Scraper, 1) => {
            blade(&mut s);
            return Some(s.done());
        }
        (Arm::Scraper, _) => return None,
        (Arm::Punch, 0) => punch(&mut s),
        (Arm::Punch, 1) => slide(&mut s),
        (Arm::Punch, 2) => chambers(&mut s),
        (Arm::Punch, 3) => piston(&mut s),
        (Arm::Punch, 4) => loader(&mut s),
        (_, 0) => boiler(&mut s),
        (_, 1) => barrel(&mut s),
        (_, 2) => valve(&mut s),
        (_, 3) => needle(&mut s),
        (_, 4) => pump(&mut s),
        _ => return None,
    }
    Some(s.done())
}
