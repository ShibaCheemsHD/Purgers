//! Pulce, Rigattiere e otre fatti come lo scorticato di `skinned.rs`: muscoli separati, ossa vere, tendini tesi.
//! Stessi attacchi e stesse misure dei loro file: cambia ciò che si vede, i cubetti sotto restano quelli di prima
//! (`Grid::weighing`).
use super::flayed::strands;
use super::model::{add, blend, both, cap, ell, horn};
use super::skinned::{Muscle, Shape, bundle_cut, h, muscle, rough, spike, upper, worn};
use super::voxel::mat;
use bevy::math::{Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Una forma pensata `s` volte più grande.
fn scaled(p: Vec3, s: f32, f: impl Fn(Vec3) -> Shape) -> Shape {
    let (m, d) = f(p / s);
    (m, d * s)
}
/// Muscoli in metri veri, coi solchi larghi `s` volte quelli dello scorticato.
pub(super) fn flesh(p: Vec3, s: f32, list: &[Muscle]) -> Shape {
    flesh_cut(p, s, list, 1.0)
}
/// Come `flesh`, coi solchi più profondi `cut` volte.
fn flesh_cut(p: Vec3, s: f32, list: &[Muscle], cut: f32) -> Shape {
    let near = list.iter().any(|m| {
        let t = ((p - m.a).dot(m.b - m.a) / (m.b - m.a).length_squared()).clamp(0.0, 1.0);
        p.distance(m.a.lerp(m.b, t)) < m.r * 1.6 + 0.10 * s
    });
    if !near {
        return (mat::AIR, 0.10 * s);
    }
    let k = 1.0 / s;
    let mut small = [muscle(Vec3::ZERO, Vec3::Y, Vec3::X, 1.0, 1.0, 1.0); 32];
    for (to, m) in small.iter_mut().zip(list) {
        *to = Muscle { a: m.a * k, b: m.b * k, r: m.r * k, ..*m };
    }
    scaled(p, s, |p| bundle_cut(p, &small[..list.len()], cut))
}
/// Mette `n` sopra `o`: la materia è di chi sta più fuori.
pub(super) fn over(o: Shape, n: Shape) -> Shape {
    if n.1 < o.1 { (if n.1 < 0.0 { n.0 } else { o.0 }, n.1) } else { o }
}

// ---------------------------------------------------------------------- pulce

/// Una schiena gobba di fasce di muscolo che si accavallano, su un ventre gonfio di sangue. La testa è un teschio cieco.
pub fn flea(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    // dove sta il dorso e quanto è larga, lungo il corpo
    let form = |z: f32| {
        let t = ((z + 0.17) / 0.40).clamp(0.0, 1.0);
        let r = (t * PI).sin().powf(0.55);
        (0.048 + 0.030 * (t * PI).sin(), 0.088 * r, 0.118 * r)
    };
    let sac = ell(p, vec3(0.0, 0.020, 0.080), vec3(0.092, 0.118, 0.152)).min(ell(p, vec3(0.0, 0.065, -0.06), vec3(0.072, 0.095, 0.120)));
    let vein = strands((p.y - 0.02).atan2(p.x) * 1.7 + (p.z * 30.0).sin() * 0.5, p.z * 5.0, 5.0);
    let sac = sac - 0.004 * vein;
    let mut o = (if sac >= 0.0 { mat::AIR } else if sac < -0.012 { mat::MAW } else { mat::FLESH }, sac);
    // fasce dal filo della schiena alla pancia, una sull'altra come tegole
    let mut list = [muscle(Vec3::ZERO, Vec3::Y, Vec3::X, 0.0, 1.0, 1.0); 14];
    for k in 0..7 {
        let z = -0.125 + 0.052 * k as f32;
        let (y, wide, high) = form(z);
        let (top, side, low) = (vec3(0.012, y + high, z - 0.022), vec3(wide * 1.06, y - high * 0.05, z + 0.012), vec3(wide * 0.62, y - high * 0.92, z + 0.030));
        list[k * 2] = muscle(top, side, vec3(0.7, 0.7, 0.0), 0.034, 1.55, 3.0);
        list[k * 2 + 1] = muscle(side + Vec3::Y * 0.030, low, vec3(1.0, -0.3, 0.0), 0.027, 1.5, 3.0);
    }
    o = over(o, flesh_cut(q, 0.45, &list, CUT));
    // spalla, anca e collo
    let more = [
        muscle(vec3(0.020, 0.110, 0.13), vec3(0.092, -0.010, 0.075), Vec3::X, 0.046, 1.2, 4.0),
        muscle(vec3(0.025, 0.060, 0.19), vec3(0.090, -0.015, 0.085), Vec3::X, 0.036, 1.2, 4.0),
        muscle(vec3(0.020, 0.160, -0.07), vec3(0.030, 0.030, -0.215), Vec3::Y, 0.034, 1.3, 4.0),
        muscle(vec3(0.070, 0.090, -0.07), vec3(0.046, -0.005, -0.200), Vec3::X, 0.032, 1.3, 4.0),
        muscle(vec3(0.040, -0.020, -0.05), vec3(0.030, -0.045, -0.200), Vec3::NEG_Y, 0.028, 1.3, 3.0),
        muscle(vec3(0.045, -0.055, 0.12), vec3(0.030, -0.040, -0.07), Vec3::NEG_Y, 0.036, 1.4, 4.0),
    ];
    o = over(o, flesh_cut(q, 0.45, &more, CUT));
    // sella di tendine sotto la pancia: è lì che le zampe si stringono quando si pianta
    let seat = ell(p, vec3(0.0, -0.075, 0.045), vec3(0.060, 0.034, 0.075)) - 0.003 * strands(p.x * 60.0, p.z * 4.0, 1.0);
    o = add(o, mat::SINEW, seat);
    // il teschio: un cuneo, con le orbite vuote e la cresta
    let skull = blend(ell(p, vec3(0.0, 0.004, -0.205), vec3(0.049, 0.054, 0.075)), cap(q, vec3(0.026, -0.030, -0.215), vec3(0.018, -0.040, -0.275), 0.020, 0.013), 0.018);
    let brow = cap(q, vec3(0.014, 0.036, -0.262), vec3(0.050, 0.030, -0.205), 0.012, 0.009);
    let skull = blend(skull, brow, 0.010) + worn(p * 2.0) * 0.5;
    o = add(o, mat::BONE, skull);
    let pit = ell(q, vec3(0.033, 0.006, -0.258), vec3(0.017, 0.015, 0.028));
    let nose = ell(q, vec3(0.006, -0.010, -0.290), vec3(0.006, 0.014, 0.022));
    let pit = pit.min(nose);
    if o.1 < 0.0 && pit < 0.007 {
        o.0 = mat::MAW;
    }
    o.1 = both(o.1, -pit);
    // vertebre, e setole d'osso piegate all'indietro
    for k in 0..9 {
        let z = -0.15 + 0.043 * k as f32;
        let (y, _, high) = form(z);
        let c = vec3(0.0, y + high + 0.006, z);
        o = add(o, mat::BONE, ell(p, c, vec3(0.013, 0.014, 0.014)) + worn(p * 2.0) * 0.4);
    }
    for (y, z, l) in [(0.150, -0.11, 0.10), (0.170, -0.03, 0.14), (0.145, 0.11, 0.12), (0.095, 0.18, 0.09)] {
        let a = vec3(0.022, y - 0.01, z);
        o = add(o, mat::BONE, horn(q, a, a + vec3(0.012, l * 0.5, l * 0.3), a + vec3(0.02, l * 0.75, l), 0.0125));
    }
    // bocca: tre uncini, con la gengiva scoperta
    let gum = cap(q, vec3(0.030, -0.040, -0.245), vec3(0.0, -0.034, -0.282), 0.017, 0.015);
    o = add(o, mat::FLESH, gum);
    let f = horn(q, vec3(0.034, -0.045, -0.255), vec3(0.046, -0.095, -0.30), vec3(0.016, -0.135, -0.275), 0.0130)
        .min(horn(p, vec3(0.0, -0.02, -0.28), vec3(0.0, -0.05, -0.335), vec3(0.0, -0.115, -0.32), 0.0140));
    o = add(o, mat::BONE, f);
    // uncini del petto, per tenersi alla preda
    o = add(o, mat::BONE, horn(q, vec3(0.06, -0.01, -0.12), vec3(0.115, -0.05, -0.17), vec3(0.080, -0.115, -0.215), 0.0140));
    if o.1 >= 0.0 {
        o.0 = mat::AIR;
    }
    o
}
/// Coscia da salto: gli stessi muscoli di una zampa, corti e gonfi.
pub fn flea_thigh(p: Vec3, l: f32) -> Shape {
    let o = scaled(p, 0.52, |p| upper(p, l / 0.52, 0.112));
    let n = vec3(1.0, 0.0, 0.0);
    let more = [
        muscle(vec3(0.004, 0.0, 0.0), vec3(0.016, -l * 0.62, 0.0), n, 0.050, 1.0, 5.0),
        muscle(vec3(-0.012, -0.01, 0.0), vec3(-0.004, -l * 0.70, 0.0), -n, 0.044, 1.0, 5.0),
    ];
    over(o, flesh_cut(p, 0.45, &more, CUT))
}
pub fn flea_shin(p: Vec3, l: f32) -> Shape {
    let o = scaled(p, 0.74, |p| spike(p, l / 0.74));
    let mut o = add(o, mat::BONE, p.length() - 0.029 + worn(p * 2.0) * 0.4);
    for t in [0.48, 0.66] {
        let a = vec3(0.030 * (t * PI).sin(), -l * t, 0.0);
        o = add(o, mat::BONE, horn(p, a, a + vec3(0.03, 0.01, 0.0), a + vec3(0.055, 0.045, 0.0), 0.011));
    }
    o
}

// ---------------------------------------------------------------------- rigattiere

/// Quanto sono più larghi i solchi dei suoi muscoli.
const HUGE: f32 = 1.75;
/// Quanto sono più profondi i solchi, per pulce e Rigattiere.
const CUT: f32 = 1.9;

/// Petto da bue: trapezi, deltoidi, pettorali. Davanti, al posto della faccia, un anello di muscoli che si stringe.
pub fn ox_chest(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    let core = ell(p, vec3(0.0, 0.02, 0.05), vec3(0.50, 0.45, 0.52)).min(ell(p, vec3(0.0, -0.06, -0.44), vec3(0.24, 0.21, 0.22)));
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let back = [
        muscle(vec3(0.050, 0.490, 0.46), vec3(0.500, 0.340, -0.04), Y, 0.150, 1.6, 6.0),
        muscle(vec3(0.050, 0.520, 0.18), vec3(0.520, 0.390, -0.13), Y, 0.140, 1.6, 6.0),
        muscle(vec3(0.050, 0.500, -0.08), vec3(0.480, 0.380, -0.22), Y, 0.120, 1.6, 5.0),
        muscle(vec3(0.080, 0.480, -0.06), vec3(0.070, 0.130, -0.62), Y, 0.115, 1.4, 5.0),
        muscle(vec3(0.230, 0.420, -0.12), vec3(0.180, 0.080, -0.62), Y, 0.110, 1.4, 5.0),
        muscle(vec3(0.390, 0.270, -0.20), vec3(0.240, -0.060, -0.60), X, 0.120, 1.4, 5.0),
        muscle(vec3(0.400, 0.030, -0.24), vec3(0.210, -0.200, -0.56), X, 0.110, 1.4, 5.0),
        muscle(vec3(0.440, 0.420, -0.05), vec3(0.690, 0.060, -0.17), X, 0.140, 1.2, 6.0),
        muscle(vec3(0.450, 0.400, 0.10), vec3(0.680, 0.030, -0.05), X, 0.120, 1.2, 5.0),
        muscle(vec3(0.400, 0.370, -0.26), vec3(0.640, 0.020, -0.29), X, 0.125, 1.2, 5.0),
        muscle(vec3(0.090, 0.430, 0.58), vec3(0.610, 0.030, 0.060), vec3(0.7, 0.7, 0.2), 0.170, 1.7, 7.0),
        muscle(vec3(0.300, 0.250, 0.62), vec3(0.600, -0.060, 0.090), X, 0.150, 1.6, 6.0),
        muscle(vec3(0.360, -0.060, 0.62), vec3(0.560, -0.140, 0.020), X, 0.135, 1.5, 6.0),
    ];
    o = over(o, flesh_cut(q, HUGE, &back, CUT));
    let front = [
        muscle(vec3(0.040, -0.380, -0.20), vec3(0.600, 0.000, -0.260), vec3(0.0, -0.8, -0.6), 0.165, 1.5, 7.0),
        muscle(vec3(0.040, -0.300, -0.40), vec3(0.560, 0.050, -0.340), vec3(0.0, -0.5, -0.9), 0.130, 1.5, 6.0),
        muscle(vec3(0.090, -0.440, -0.10), vec3(0.090, -0.420, 0.62), -Y, 0.125, 1.5, 5.0),
        muscle(vec3(0.290, -0.360, -0.04), vec3(0.280, -0.340, 0.62), -Y, 0.125, 1.5, 5.0),
        // dentati, a mano aperta sulle costole
        muscle(vec3(0.590, -0.040, 0.04), vec3(0.440, -0.310, 0.02), X, 0.080, 1.4, 3.0),
        muscle(vec3(0.590, -0.030, 0.16), vec3(0.440, -0.300, 0.18), X, 0.076, 1.4, 3.0),
        muscle(vec3(0.570, -0.020, 0.29), vec3(0.430, -0.290, 0.34), X, 0.072, 1.4, 3.0),
        muscle(vec3(0.550, -0.010, 0.42), vec3(0.410, -0.280, 0.49), X, 0.070, 1.4, 3.0),
    ];
    o = over(o, flesh_cut(q, HUGE, &front, CUT));
    // lo sfintere: dieci petali di muscolo verso un buco che non è una bocca
    let hub = vec3(0.0, -0.065, -0.700);
    let a = ((p.y - hub.y).atan2(p.x) / TAU * 10.0).round() * TAU / 10.0;
    let ray = |r: f32, z: f32| hub + vec3(a.cos() * r, a.sin() * r * 0.92, z);
    let petal = [muscle(ray(0.270, 0.22), ray(0.045, -0.010), vec3(a.cos() * 0.5, a.sin() * 0.5, -1.0), 0.088, 1.35, 4.0)];
    o = over(o, flesh(p, 1.1, &petal));
    let hole = ell(p, hub - Vec3::Z * 0.05, vec3(0.042, 0.040, 0.13));
    if o.1 < 0.0 && hole < 0.035 {
        o.0 = if hole < 0.016 { mat::MAW } else { mat::FLESH };
    }
    o.1 = both(o.1, -hole);
    // cornetti ciechi: un fascio di nervo scoperto, col bulbo in cima
    let (s0, s1) = (vec3(0.13, 0.10, -0.58), vec3(0.21, 0.36, -0.82));
    let stalk = cap(q, s0, s1, 0.058, 0.034) - 0.006 * strands((q.x - 0.17).atan2(q.y - 0.2), q.y * 2.0, 4.0);
    o = add(o, mat::SINEW, blend(stalk, q.distance(vec3(0.21, 0.37, -0.83)) - 0.050, 0.02));
    spine(o, p, 0.565, -0.16, 0.70, 7)
}
/// Vertebre grosse come pugni lungo il dorso.
fn spine(mut o: Shape, p: Vec3, y: f32, from: f32, to: f32, n: i32) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        let z = from + (to - from) * t;
        let c = vec3(0.012 * h(k, 90), y - 0.10 * (t - 0.45).powi(2), z);
        if p.distance(c) > 0.30 {
            continue;
        }
        let bead = ell(p, c, vec3(0.058, 0.052, 0.050));
        let wing = cap(q, c.with_x(0.02), c + vec3(0.135, -0.030, 0.03), 0.026, 0.014);
        let fin = cap(p, c, c + vec3(0.02 * h(k, 91), 0.070, 0.050), 0.028, 0.012);
        o = add(o, mat::BONE, blend(blend(bead, wing, 0.03), fin, 0.03) + worn(p * 0.6) * 1.6);
    }
    o
}
/// Ventre: obliqui che si incrociano attorno a un sacco pesante.
pub fn ox_belly(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let core = ell(p, vec3(0.0, 0.0, 0.40), vec3(0.49, 0.44, 0.60));
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let blank = muscle(Vec3::ZERO, Vec3::Y, Vec3::X, 0.0, 1.0, 1.0);
    let mut list = [blank; 14];
    for k in 0..7 {
        let z = -0.16 + 0.185 * k as f32;
        let s = (1.0 - ((z - 0.40) / 0.70).powi(2)).max(0.05).sqrt();
        list[k * 2] = muscle(vec3(0.050, 0.470 * s, z - 0.05), vec3(0.550 * s, 0.040, z + 0.06), vec3(0.7, 0.7, 0.0), 0.118, 1.65, 5.0);
        list[k * 2 + 1] = muscle(vec3(0.555 * s, 0.100, z + 0.02), vec3(0.260 * s, -0.440 * s, z - 0.05), vec3(1.0, -0.5, 0.0), 0.112, 1.65, 5.0);
    }
    o = over(o, flesh_cut(q, HUGE, &list, CUT));
    // la suola: tendine calloso, a solchi di traverso
    let sole = ell(q, vec3(0.22, -0.34, 0.42), vec3(0.24, 0.130, 0.54)) + 0.010 * (p.z * 38.0 + (p.x * 9.0).sin()).sin().max(0.0);
    let o = over(o, (mat::SINEW, sole));
    spine(o, p, 0.505, 0.68, 1.06, 3)
}
/// Coda: fasci lunghi che si stringono in punta.
pub fn ox_tail(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let t = (p.z / 1.10).clamp(0.0, 1.0);
    let wide = |t: f32| 0.45 * (1.0 - t).powf(0.55) + 0.05;
    let mid = |t: f32| -0.16 * t * t;
    let core = (vec2(p.x, (p.y - mid(t)) * 1.18).length() - wide(t) + 0.075).max(-p.z - 0.26).max(p.z - 1.02) * 0.85;
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    let mut list = [muscle(Vec3::ZERO, Vec3::Y, Vec3::X, 0.0, 1.0, 1.0); 15];
    for k in 0..5 {
        let a = -PI * 0.5 + PI * (k as f32 + 0.5) / 5.0;
        for (j, (from, to, r)) in [(-0.26f32, 0.42f32, 0.128), (0.12, 0.80, 0.100), (0.50, 1.10, 0.062)].into_iter().enumerate() {
            let at = |z: f32| {
                let t = (z / 1.10).clamp(0.0, 1.0);
                let r = wide(t) - 0.055 * (1.0 - t * 0.7);
                vec3(a.cos() * r, a.sin() * r / 1.18 + mid(t), z)
            };
            list[k * 3 + j] = muscle(at(from), at(to), vec3(a.cos(), a.sin(), 0.0), r, 1.45, 5.0);
        }
    }
    o = over(o, flesh_cut(q, HUGE, &list, CUT));
    for k in 0..8 {
        let z = -0.14 + 0.150 * k as f32;
        let t = (z / 1.10).clamp(0.0, 1.0);
        let s = 1.0 - 0.6 * t;
        let c = vec3(0.0, mid(t) + wide(t) / 1.18 - 0.005, z);
        o = add(o, mat::BONE, blend(ell(p, c, vec3(0.055, 0.045, 0.050) * s), cap(p, c, c + vec3(0.0, 0.055, 0.05) * s, 0.026 * s, 0.011), 0.02) + worn(p * 0.6) * 1.5);
    }
    o
}
/// Un muscolo solo delle braccia, per `hoarder::flex`.
pub fn thew(p: Vec3, a: Vec3, b: Vec3, r: f32, n: f32) -> (f32, u8) {
    let u = (b - a).normalize();
    // guarda verso fuori dall'asse del braccio
    let out = (a + b) * 0.5;
    let out = (out - u * out.dot(u)).normalize_or(u.any_orthonormal_vector());
    let (m, d) = flesh_cut(p, HUGE, &[muscle(a, b, out, r * 0.98, 1.10, n)], CUT);
    (d, m)
}
/// La pelle dell'osso dei più grossi.
pub fn chipped(p: Vec3) -> f32 {
    worn(p * 0.6) * 1.5
}

/// Una pozza di colla: orlo sfrangiato, gobbe basse, e due colate verso il basso.
pub fn ooze(p: Vec3, c: Vec3, r: f32) -> f32 {
    let away = p.distance(c);
    if away > r * 2.6 {
        return away - r * 1.6;
    }
    let edge = rough(p * 7.0, 95) * 0.11 + rough(p * 19.0, 96) * 0.035;
    let pool = ell(p, c - Vec3::Y * r * 0.10, vec3(r * 1.10, r * 0.62, r * 1.10)) + edge;
    let side = vec3(p.x.signum() * r * 0.9, -r * 0.95, 0.0);
    let run = |z: f32, l: f32| cap(p, c + Vec3::Z * z * r, c + Vec3::Z * z * r * 1.4 + side * l, r * 0.26, r * 0.15) + edge * 0.35;
    blend(pool, run(0.35, 1.25).min(run(-0.45, 0.85)), 0.05)
}

// ---------------------------------------------------------------------- otre

/// Vertebre dell'otre: la prima dietro in basso, poi su per la schiena fino a scavalcare la cima.
const CHINE: (f32, f32, i32) = (-0.80, 0.235, 14);
/// Cinghie dal collo in su: verso dove guardano, quanto salgono, quanto sono larghe.
const BANDS: [(f32, f32, f32); 8] = [
    (-1.50, 0.45, 0.082),
    (-0.78, 0.05, 0.110),
    (-0.10, 0.72, 0.078),
    (0.52, 0.22, 0.118),
    (1.18, 0.80, 0.070),
    (1.85, 0.15, 0.092),
    (2.75, -0.40, 0.080),
    (-2.45, -0.35, 0.086),
];
/// Una vescica cresciuta dentro una cassa toracica: spina dorsale dietro e sopra, coste che la stringono di lato, il
/// davanti aperto da cui preme fuori. Gonfiandosi la membrana si strappa e fra una costa e l'altra si vede la brace.
pub struct Bag<F: Fn(Vec3) -> f32> {
    k: f32,
    /// Da 0 sgonfia a 1 tesa.
    full: f32,
    mid: Vec3,
    lumps: F,
}
impl<F: Fn(Vec3) -> f32> Bag<F> {
    pub fn new(k: f32, lumps: F) -> Bag<F> {
        let mid = vec3(0.02, 0.27, 0.0) * k;
        Bag { k, full: (k - 1.0) / 0.85, mid, lumps }
    }
    pub fn at(&self, p: Vec3) -> Shape {
        hided(p, 0.45, 600, 0.02, false, |p| self.bare(p))
    }
    fn bare(&self, p: Vec3) -> Shape {
        let d = (self.lumps)(p);
        if d > 0.30 {
            return (mat::AIR, d - 0.22);
        }
        // in fondo non si vede niente, e là fuori ci sono solo le ossa: scolpire costa
        let neck = p.y < -0.18;
        if d < -0.10 && !neck {
            return (mat::MAW, d);
        }
        let near = d < 0.10 || neck;
        let (k, full) = (self.k, self.full);
        let u = p - self.mid;
        let r = u.length().max(0.05);
        // lungo la spina: 0 dietro, un quarto di giro in cima. Di lato: quanto ci si allontana da lei
        let along = u.y.atan2(-u.x);
        let along = if along < -2.4 { along + TAU } else { along };
        let side = (u.z / r).clamp(-1.0, 1.0).asin();
        let (first, step, many) = CHINE;
        let last = first + step * (many - 1) as f32;
        // le coste scendono in avanti, una ogni due vertebre
        let sweep = along - 0.22 * side * side;
        let i = ((sweep - first) / (step * 2.0)).round().clamp(0.0, 6.0);
        let j = i as i32 * 2 + (side > 0.0) as i32;
        let off = sweep - first - i * step * 2.0 - 0.10 * h(j, 81);
        let caged = ((sweep - first + 0.2) / 0.2).min((last + 0.2 - sweep) / 0.2).clamp(0.0, 1.0);
        let reach = 1.02 + 0.55 * (h(j, 82) + 0.5) - 0.35 * (i - 3.0).abs() / 3.0;
        let t = (side.abs() / reach).clamp(0.0, 1.0);

        let pinch = (off / step).abs().min(1.0);
        let membrane = || {
            // la membrana preme fuori fra una costa e l'altra; sgonfia è tutta grinze
            let swell = (pinch * PI * 0.5).sin() * caged * (1.0 - t.powi(4));
            let fold = (1.0 - rough(u / k * vec3(9.0, 3.2, 9.0), 83).abs() / 0.16).max(0.0);
            let sheet = d - (0.018 + 0.020 * full) * swell + (0.030 - 0.022 * full) * fold;
            // il tessuto che la riveste, più spesso; tirandosi si apre in strappi, e lì sotto c'è la brace
            let q = u / k;
            let bend = vec3(rough(q * 9.0, 84), rough(q * 9.0 + 5.0, 85), rough(q * 9.0 + 11.0, 86));
            let hide = rough(q * 5.2 + bend * 0.35, 87) + 0.10 * rough(q * 17.0, 88) + 0.26 - 0.42 * full;
            let on = (hide / 0.020).clamp(0.0, 1.0);
            let lip = (1.0 - ((hide - 0.02) / 0.03).powi(2)).max(0.0);
            let lace = (1.0 - rough(q * 13.0 + bend, 89).abs() / 0.06).max(0.0) * (1.0 + hide / 0.16).clamp(0.0, 1.0) * (1.0 - on);
            let skin = sheet - 0.013 * on - 0.010 * lip - 0.012 * lace;
            let m = if on > 0.4 { if lip > 0.5 { mat::TUMOR } else { mat::FLESH } } else if lace > 0.4 { mat::SINEW } else { mat::BLISTER };
            (if skin < 0.0 { m } else { mat::AIR }, skin)
        };
        let mut o = if near { membrane() } else { (mat::AIR, d - 0.05) };

        // muscolo fra le coste, vicino alla spina, che finisce sfrangiato
        let hem = 0.62 + 0.34 * h(j, 90) + 0.75 * rough(vec3(along * r / 0.085, side * 1.5, j as f32), 91) - side.abs();
        if near && caged > 0.0 && hem > -0.1 {
            let wave = strands(along * r / 0.085 + 0.5 * rough(p * 6.0, 92), side * r * 1.5, 6.0);
            let thick = 0.030 * (hem / 0.10).clamp(0.0, 1.0).sqrt() * caged * (0.45 + 0.55 * pinch);
            let e = d - thick - 0.010 * wave * (hem / 0.1).clamp(0.0, 1.0);
            if hem > 0.0 && e < o.1 {
                o = (if e >= 0.0 { mat::AIR } else if wave < -0.6 { mat::FLESH } else { mat::MUSCLE }, e);
            }
        }
        // cinghie
        let flat = u.x.hypot(u.z);
        let (turn, up) = (u.z.atan2(u.x), u.y.atan2(flat));
        for (i, (a, top, w)) in BANDS.into_iter().enumerate().filter(|_| near) {
            let i = i as i32;
            // 0 nel collo, 1 dove finisce in tendine
            let t = (up + 1.45) / (top + 1.45);
            if !(-0.3..1.15).contains(&t) {
                continue;
            }
            let x = turn - a - 0.45 * h(i, 80) * t - 0.10 * (t * 5.0 + i as f32).sin();
            let x = (x + PI).rem_euclid(TAU) - PI;
            let belly = (0.45 + 0.75 * (t.clamp(0.0, 1.0) * 2.6 + 0.2).sin()) * (1.0 - ((t - 0.6) / 0.4).max(0.0).powi(2) * 0.8);
            let wide = (0.84 * w * k.sqrt() * belly).min(flat * 0.36 + 0.012);
            let x = x * flat.max(0.03) / wide;
            if x.abs() > 1.6 {
                continue;
            }
            // un fascio piatto e gonfio, coi margini netti, diviso in tre per il lungo
            let tall = 0.046 * belly;
            let past = (t - 1.0).max(0.0) * 0.6;
            let split = 0.55 * (x * 4.4 + 0.5 * (t * 6.0 + i as f32).sin()).cos().abs() + 0.45;
            let e = (x.abs().powi(4) + ((d - 0.004) / (tall * split.sqrt())).abs().powi(4)).powf(0.25) - 1.0;
            let fibre = strands(x * 3.0, t * 3.0, 3.0);
            let e = if t > 1.0 { (e * tall).max(past) } else { e * tall };
            // subito fuori dal margine il tessuto rientra
            let ditch = (1.0 - (x.abs() - 1.12).abs() / 0.20).max(0.0) * (1.0 - past * 20.0).max(0.0);
            o.1 += 0.020 * ditch;
            if o.1 >= 0.0 {
                o.0 = mat::AIR;
            }
            let m = if t + 0.10 * fibre > 0.84 || rough(p * 12.0, 40) - 0.2 * fibre > 0.44 { mat::SINEW } else if split < 0.52 { mat::FLESH } else { mat::MUSCLE };
            o = over(o, (m, e * 0.8));
        }

        let fat = 0.35 + 0.65 * k;
        // coste: piatte, larghe alla spina, e la punta si stacca dalla vescica e diventa uno sperone
        let thick = 0.036 * k.sqrt() * (1.0 - 0.45 * t) * (0.9 + 0.35 * h(j, 93));
        let lift = 0.012 + 0.085 * t.powi(5);
        let x = off * r * side.cos();
        let past = (side.abs() - reach).max(0.0) * r;
        let rib = vec3(x * 0.72, (d - lift) * 1.15, past).length() - thick * (1.0 - 0.75 * ((t - 0.7) / 0.3).max(0.0).powi(2));
        let mut bone = rib * 0.85 + worn(vec3(x, side * r, d));
        // vertebre, con la spina più lunga dove scavalca la cima
        let v = ((along - first) / step).round().clamp(0.0, (many - 1) as f32);
        let n = v as i32;
        let e = vec3((along - first - v * step) * r, u.z, d) / fat;
        let big = 0.75 + 0.5 * ((v + 1.5) / many as f32 * PI).sin();
        let knob = ell(e, vec3(0.0, 0.0, 0.018), vec3(0.050, 0.056, 0.050) * big);
        let wing = cap(vec3(e.x, e.y.abs(), e.z), vec3(0.0, 0.03, 0.02), vec3(0.012, 0.105 * big, 0.040), 0.024, 0.014);
        let tall = (0.10 + 0.13 * (h(n, 94) + 0.5)) * big * if n % 3 == 1 { 1.5 } else { 0.8 };
        let thorn = cap(e, vec3(0.0, 0.0, 0.03), vec3(-0.35 * tall, 0.05 * h(n, 95), tall), 0.026, 0.007);
        let back = blend(blend(knob, wing, 0.018), thorn, 0.022) * fat + worn(p);
        bone = bone.min(back);
        o = add(o, mat::BONE, bone);

        // il fondo del collo: un anello di muscolo che si stringe, e uncini tutti diversi attorno al buco
        if p.y < -0.22 {
            let g = p - vec3(0.0, -0.375, 0.0);
            let a = g.z.atan2(g.x);
            let round = vec3(g.x, 0.0, g.z).length();
            let ring = (round - 0.082).hypot(g.y * 0.8) - 0.040 - 0.009 * (a * 9.0 + 3.0 * rough(p * 8.0, 96)).cos();
            o = (if ring < 0.0 && ring < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, ring, 0.015));
            let hole = (round - 0.048).max(g.y - 0.08);
            let cut = both(o.1, -hole);
            o = (if cut >= 0.0 { mat::AIR } else if hole < 0.03 { mat::MAW } else { o.0 }, cut);
            for i in 0..5 {
                let a = i as f32 * TAU / 5.0 + 0.5 * h(i, 97);
                let way = vec3(a.cos(), 0.0, a.sin());
                let long = 0.17 + 0.09 * h(i, 98);
                let at = vec3(0.0, -0.375, 0.0);
                let fang = horn(p, at + way * 0.085, at + way * 0.150 - Vec3::Y * long * 0.5, at + way * 0.045 - Vec3::Y * long, 0.030);
                o = add(o, mat::BONE, fang + worn(p));
            }
        }
        o
    }
}
/// Un filamento lungo `l`, da 0 in giù: due funi di muscolo attorcigliate che si assottigliano, il tendine nudo, e in
/// fondo un uncino con la barba. `v` = quale dei tre: ognuno storto a modo suo.
pub fn lash(p: Vec3, l: f32, v: i32) -> Shape {
    let t = (-p.y / l).clamp(0.0, 1.0);
    let bow = |t: f32| vec3(0.050 * (t * 5.0 + v as f32 * 2.0).sin() * t, 0.0, 0.036 * (t * 3.6 + v as f32).cos() * t);
    let q = p - bow(t);
    let end = 0.84;
    let past = (-p.y - l * end).max(p.y - 0.03).max(0.0);
    let core = vec3(q.x, past, q.z).length() - (0.030 - 0.008 * t);
    let mut o = (if core < 0.0 { mat::SINEW } else { mat::AIR }, core);
    // le due funi: finiscono ad altezze diverse, sfilacciandosi
    let mut near = [(mat::AIR, 1.0f32); 2];
    for (i, n) in near.iter_mut().enumerate() {
        let stop = 0.62 + 0.16 * i as f32 + 0.10 * h(v, 100);
        let s = (t / stop).min(1.0);
        let belly = 0.75 + 0.35 * (t * 13.0 + i as f32 * 2.0 + v as f32).sin();
        let r = 0.034 * (1.0 - s.powi(3)) * belly + 0.002;
        let a = t * 11.0 + i as f32 * PI;
        let g = vec2(q.x - a.cos() * 0.024, q.z - a.sin() * 0.024);
        let wave = strands(g.y.atan2(g.x), t * 5.0, 4.0);
        let d = vec2(g.length(), (t - stop).max(0.0) * l + past).length() - r - 0.004 * wave;
        *n = (if wave < -0.75 { mat::FLESH } else { mat::MUSCLE }, d * 0.85);
    }
    let seam = (1.0 - (near[0].1 - near[1].1).abs() / 0.014).clamp(0.0, 1.0);
    let n = if near[0].1 < near[1].1 { near[0] } else { near[1] };
    o = over(o, (if seam > 0.6 { mat::FLESH } else { n.0 }, n.1 + 0.008 * seam));
    // l'uncino, nella sua coppa di carne
    let a = bow(end) - Vec3::Y * l * (end - 0.03);
    let cup = ell(p, a, vec3(0.034, 0.050, 0.034)) + 0.006 * strands((p.z - a.z).atan2(p.x - a.x), 0.0, 5.0);
    o = (if cup < 0.0 && cup < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, cup, 0.016));
    let hook = horn(p, a - Vec3::Y * 0.02, a + vec3(0.085, -0.13, 0.0), a + vec3(-0.075, -0.19, 0.01), 0.031);
    let barb = horn(p, a + vec3(0.030, -0.09, 0.0), a + vec3(0.075, -0.10, 0.0), a + vec3(0.085, -0.045, 0.0), 0.014);
    add(o, mat::BONE, hook.min(barb) + worn(p))
}

/// Rete di vene: sporgono dalla pelle tesa e si diramano.
pub fn veins(p: Vec3) -> f32 {
    let q = p + 0.35 * vec3(rough(p * 1.7, 85), rough(p * 1.7 + 9.0, 86), rough(p * 1.7 + 21.0, 87));
    (1.0 - rough(q, 88).abs() / 0.045).max(0.0).max(0.6 * (1.0 - rough(q * 2.3 + 4.0, 89).abs() / 0.05).max(0.0))
}

/// Ciò che copre il muscolo nudo della forma `f`: pochi lembi grandi di pelle spessa, con l'orlo arricciato e le pieghe che
/// lo seguono, e qualche piaga col bordo gonfio. Il resto resta muscolo, le ossa restano nude. `s` è la taglia: 1 per il
/// Rigattiere. `less` toglie pelle dove non la si vuole.
pub fn cover(p: Vec3, s: f32, seed: u32, less: f32, f: impl Fn(Vec3) -> Shape) -> Shape {
    hided(p, s, seed, less, true, f)
}
/// Come `cover`; `sores` = anche le piaghe.
fn hided(p: Vec3, s: f32, seed: u32, less: f32, sores: bool, f: impl Fn(Vec3) -> Shape) -> Shape {
    let o = f(p);
    let deep = o.1 / s;
    if !(-0.09..0.045).contains(&deep) {
        return o;
    }
    let q = p / s;
    let bend = vec3(rough(q * 4.0, seed), rough(q * 4.0 + 9.0, seed + 1), rough(q * 4.0 + 21.0, seed + 2));
    let on = rough(q * 1.4 + bend * 0.35, seed + 3) + 0.045 * rough(q * 8.0, seed + 4) + 0.040 * rough(q * 19.0, seed + 5) - 0.03 - less;
    let sore = rough(q * 2.6 + bend * 0.3, seed + 8);
    let hole = if sores { ((0.27 - sore) / 0.07).clamp(-1.0, 1.0) } else { 1.0 }; // sotto zero: dentro la piaga
    if on <= -0.03 && hole >= 1.0 {
        return o;
    }
    // fuori non c'è materia: si guarda quale sta lì sotto
    let under = if o.0 == mat::AIR {
        let e = 0.01 * s;
        let n = vec3(f(p + Vec3::X * e).1, f(p + Vec3::Y * e).1, f(p + Vec3::Z * e).1) - o.1;
        f(p - n.normalize_or(Vec3::Y) * (o.1 + 0.012 * s)).0
    } else {
        o.0
    };
    if !matches!(under, mat::MUSCLE | mat::MUSCLE_Z | mat::FLESH | mat::SINEW) {
        return o;
    }
    // l'orlo è uno strappo: un gradino netto e sottile, alzato solo qua e là; subito fuori la carne rientra, e la pelle ci
    // resta attaccata a filamenti
    let skin = (on / 0.007).clamp(0.0, 1.0);
    let up = (rough(q * 5.0, seed + 6) * 2.4 + 0.15).clamp(0.0, 1.0);
    let lip = (1.0 - ((on - 0.012) / 0.014).powi(2)).max(0.0) * up;
    let under_lip = (1.0 - (on + 0.012).abs() / 0.020).max(0.0);
    let web = (1.0 - rough(q * 13.0 + bend * 0.6, seed + 7).abs() / 0.07).max(0.0) * (1.0 + on / 0.055).clamp(0.0, 1.0) * (1.0 - skin);
    let fold = ((on * 42.0 + 3.2 * bend.x).sin() * (0.35 + 1.6 * rough(q * 3.0, seed + 9)) + 0.9 * rough(q * vec3(24.0, 9.0, 24.0), seed + 10)) * skin * (1.0 - lip);
    let rim = (1.0 - hole.abs()).max(0.0);
    let d = deep - 0.017 * skin - 0.017 * lip - 0.012 * fold + 0.022 * under_lip - 0.024 * web - 0.028 * rim + 0.060 * (-hole).max(0.0);
    let m = if d >= 0.0 {
        mat::AIR
    } else if hole < -0.25 {
        mat::MAW
    } else if rim > 0.25 || skin > 0.4 && d > -0.05 {
        mat::TUMOR
    } else if web > 0.35 && d > -0.04 {
        mat::SINEW
    } else if under_lip > 0.3 {
        mat::FLESH
    } else {
        under
    };
    (m, d * s)
}

// ---------------------------------------------------------------------- portale

/// Quante funi di muscolo si attorcigliano nell'anello, e quanti giri fanno.
const ROPES: f32 = 7.0;
/// Vertebre lungo l'anello.
const BEADS: f32 = 22.0;

/// Una spina dorsale piegata a cerchio: funi di muscolo attorcigliate attorno, le vertebre fuori, le zanne verso il
/// buco. Le pustole le mette chi chiama. `on` dà il punto dell'anello all'angolo `a` contato dalla cima.
pub fn portal(p: Vec3, mid: Vec3, size: (f32, f32), on: impl Fn(f32) -> Vec3) -> Shape {
    let q = p - mid;
    let a = (q.x / size.0).atan2(q.y / size.1);
    let out = |a: f32| vec3(a.sin(), a.cos(), 0.0);
    let (u, v) = ((p - on(a)).dot(out(a)), p.z);
    let l = vec2(u, v).length();
    // in basso è più grosso: è da lì che è cresciuto
    let r = 0.150 + 0.022 * (a * 3.0 + 0.6).sin() + 0.055 * (-a.cos()).max(0.0);
    let core = l - r * 0.80;
    if core > 0.75 {
        return (mat::AIR, core - 0.55);
    }
    let mut o = (if core < 0.0 { mat::FLESH } else { mat::AIR }, core);
    if core < 0.20 {
        // la fune più vicina, e le due accanto: dove si toccano resta il solco
        let e = v.atan2(u);
        let turn = e / TAU * ROPES + a / TAU * ROPES * 2.0;
        let (mut best, mut next, mut fat, mut round) = (f32::MAX, f32::MAX, 0.0, 0.0);
        for k in -1..=1 {
            let n = turn.round() + k as f32;
            let i = (n as i32).rem_euclid(ROPES as i32);
            // ogni fune si gonfia e si assottiglia per conto suo
            let belly = 0.5 + 0.5 * (a * (3.0 + (i % 3) as f32) + i as f32 * 2.4).sin();
            let w = r * (0.22 + 0.27 * belly);
            let g = vec2(l - r * (0.80 + 0.16 * belly), (turn - n) / ROPES * TAU * l.max(r * 0.5));
            let d = g.length() - w;
            if d < best {
                (next, best, fat, round) = (best, d, belly, g.y.atan2(g.x));
            } else {
                next = next.min(d);
            }
        }
        let wave = strands(round, a * 2.6, 5.0);
        let seam = (1.0 - (next - best) / 0.018).clamp(0.0, 1.0);
        let d = (best - 0.009 * wave - 0.004 * strands(round + 0.4, a * 4.0, 10.0) + 0.014 * seam) * 0.8;
        let dry = 0.30 * rough(p * 11.0, 40) - 0.14 * wave;
        let m = if seam > 0.55 {
            mat::FLESH
        } else if fat + dry < 0.10 {
            mat::SINEW
        } else {
            mat::MUSCLE
        };
        o = over(o, (m, d));
    }
    // tendini che lo tengono al terreno, ognuno finisce in un artiglio piantato
    let f = vec3(q.x.abs(), p.y, p.z.abs());
    for (x, z, w) in [(0.62, 0.36, 0.085), (0.98, 0.40, 0.075), (1.36, 0.17, 0.090)] {
        let (from, to) = (vec3(0.50 + x * 0.42, 0.42, 0.05), vec3(x, 0.02, z));
        let t = ((f - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
        let c = from.lerp(to, t) + vec3(0.0, 0.05 * (t * PI).sin(), 0.0);
        let g = f - c;
        let root = g.length() - w * (1.0 - 0.55 * t) - 0.007 * strands(g.z.atan2(g.x + g.y), t * 0.9, 4.0);
        let m = if t > 0.55 + 0.5 * rough(p * 9.0, 41) { mat::SINEW } else { mat::MUSCLE };
        o = (if root < 0.0 && root < o.1 { m } else { o.0 }, blend(o.1, root, 0.035));
        let side = vec3(x * 0.22, 0.0, z * 0.5).normalize();
        let claw = horn(f, to - side * 0.04 + Vec3::Y * 0.05, to + side * 0.10 + Vec3::Y * 0.08, to + side * 0.17 - Vec3::Y * 0.16, 0.042);
        o = add(o, mat::BONE, claw + worn(p) * 0.6);
    }
    // vertebre sul filo di fuori: corpo, due ali e una spina, più lunga verso la cima
    let n = (a / TAU * BEADS).round();
    let b = n * TAU / BEADS;
    let i = (n as i32).rem_euclid(BEADS as i32);
    let (w, along) = (out(b), vec3(b.cos(), -b.sin(), 0.0));
    let from = on(b) + w * r * 1.30;
    let g = p - from;
    let g = vec3(g.z, g.dot(w), g.dot(along));
    if g.length() < 0.70 && b.cos() > -0.93 {
        let m = vec3(g.x.abs(), g.y, g.z);
        let body = ell(m, vec3(0.0, 0.0, 0.0), vec3(0.088, 0.078, 0.076));
        let wing = cap(m, vec3(0.02, 0.0, 0.0), vec3(0.185, -0.085, 0.030 * h(i, 60)), 0.036, 0.017);
        let bone = blend(body, wing, 0.030);
        let long = (0.15 + 0.18 * (0.5 + 0.5 * h(i, 61)) + if i % 3 == 0 { 0.16 } else { 0.0 }) * (0.62 + 0.38 * b.cos());
        // piegate tutte dallo stesso verso, come squame
        let fin = horn(g, vec3(0.0, 0.02, 0.0), vec3(0.03 * h(i, 62), long * 0.55, long * 0.10), vec3(0.09 * h(i, 63), long, long * 0.48), 0.046);
        o = add(o, mat::BONE, blend(bone, fin, 0.022) + worn(p) * 0.8);
        // il disco tra una vertebra e l'altra
        let disc = ell(vec3(g.x, g.y, g.z.abs()), vec3(0.0, -0.010, TAU * 0.5 / BEADS * 1.25), vec3(0.062, 0.055, 0.090));
        o = add(o, mat::SINEW, disc);
    }
    // gengiva e zanne, su due file storte
    let gum = vec2(u + r * 1.18, v * 0.60).length() - 0.050 - 0.010 * (a * 34.0).sin();
    o = over(o, (mat::FLESH, gum));
    for (row, many) in [(0, 26.0f32), (1, 19.0)] {
        let n = (a / TAU * many).round();
        let i = (n as i32).rem_euclid(many as i32) + row * 40;
        let b = (n + 0.32 * h(i, 64)) * TAU / many;
        let w = out(b);
        let z = if row == 0 { 0.045 } else { -0.055 } + 0.025 * h(i, 65);
        let base = on(b) - w * r * 1.16 + Vec3::Z * z;
        let long = (if row == 0 { 0.21 } else { 0.15 }) * (1.0 + 0.45 * h(i, 66));
        let lean = vec3(b.cos(), -b.sin(), 0.0) * 0.05 * h(i, 67) + Vec3::Z * z * 0.9;
        o = add(o, mat::BONE, horn(p, base, base - w * long * 0.55 + lean, base - w * long + lean * 0.3, 0.032) + worn(p) * 0.5);
    }
    if o.1 >= 0.0 {
        o.0 = mat::AIR;
    }
    o
}
