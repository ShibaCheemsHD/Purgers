//! Lo scorticato com'è fatto davvero: muscoli separati, ognuno teso tra due ossa, su una gabbia toracica che si vede.
//! Stesse misure, stessi attacchi e stessi pezzi di `flayed.rs`: cambia solo la forma.
use super::flayed::strands;
use super::model::{add, blend, both, cap, ell, horn};
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec3, vec2, vec3};
use std::f32::consts::PI;

pub(crate) type Shape = (u8, f32);

pub(crate) fn h(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 5, 0), s) - 0.5
}
/// Rumore liscio in tre dimensioni, da -0,5 a 0,5.
pub(crate) fn rough(p: Vec3, s: u32) -> f32 {
    let b = p.floor();
    let t = p - b;
    let t = t * t * (3.0 - 2.0 * t);
    let b = b.as_ivec3();
    let mut sum = 0.0;
    for k in 0..8 {
        let o = IVec3::new(k & 1, k >> 1 & 1, k >> 2);
        let w = Vec3::select(o.cmpeq(IVec3::ONE), t, 1.0 - t);
        sum += w.x * w.y * w.z * hash3(b + o, s);
    }
    sum - 0.5
}

/// Un muscolo: fuso da `a` a `b`, largo `r` alla pancia, schiacciato `flat` volte lungo `n`. Ai capi diventa tendine.
#[derive(Clone, Copy)]
pub(crate) struct Muscle {
    pub a: Vec3,
    pub b: Vec3,
    pub n: Vec3,
    pub r: f32,
    pub flat: f32,
    /// Fasci visibili attorno.
    pub many: f32,
}
pub(crate) const fn muscle(a: Vec3, b: Vec3, n: Vec3, r: f32, flat: f32, many: f32) -> Muscle {
    Muscle { a, b, n, r, flat, many }
}
impl Muscle {
    /// `cut`: quanto sono profondi i solchi fra i fasci; 1 è lo scorticato di prima.
    fn at(&self, p: Vec3, cut: f32) -> Shape {
        let ax = self.b - self.a;
        let l = ax.length();
        let u = ax / l;
        let t = (p - self.a).dot(u) / l;
        let k = t.clamp(0.0, 1.0);
        let n = (self.n - u * self.n.dot(u)).normalize();
        let v = u.cross(n);
        let q = p - self.a - ax * k;
        // la pancia si arcua verso fuori, non è una salsiccia dritta
        let arch = (k * PI).sin();
        let q = q - n * arch * self.r * 0.35;
        let r = self.r * (0.20 + 0.80 * arch.powf(0.85) * (1.12 - 0.24 * k));
        let e = vec2(q.dot(v), q.dot(n) * self.flat);
        let away = (t - k).abs() * l;
        let d = (e.length().hypot(away) - r) / self.flat.sqrt();
        if d > 0.05 {
            return (mat::MUSCLE, d);
        }
        let wave = strands(e.y.atan2(e.x), k * l * 0.7, self.many);
        // solchi stretti e fasci pieni
        let d = d - 0.0085 * cut * wave - 0.004 * strands(e.y.atan2(e.x) + 0.4, k * l * 1.1, self.many * 2.0);
        let end = (k - 0.5).abs() * 2.0;
        let film = rough(p * 13.0, 40) - 0.5 * wave;
        let m = if end + 0.16 * film > 0.90 {
            mat::SINEW
        } else if self.along() {
            mat::MUSCLE_Z
        } else {
            mat::MUSCLE
        };
        (m, d)
    }
    /// La fibra corre lungo il corpo più che in alto?
    fn along(&self) -> bool {
        let e = (self.b - self.a).abs();
        e.z > e.y
    }
}
/// Tanti muscoli uno accanto all'altro: si toccano ma non si fondono, e dove si toccano resta il solco.
pub(crate) fn bundle(p: Vec3, list: &[Muscle]) -> Shape {
    bundle_cut(p, list, 1.0)
}
pub(crate) fn bundle_cut(p: Vec3, list: &[Muscle], cut: f32) -> Shape {
    let mut o = (mat::AIR, f32::MAX);
    let mut next = f32::MAX;
    for m in list {
        let (m, d) = m.at(p, cut);
        if d < o.1 {
            next = o.1;
            o = (m, d);
        } else {
            next = next.min(d);
        }
    }
    // il solco tra due muscoli è scavato, scuro e bagnato
    let seam = (1.0 - (next - o.1) / (0.012 * cut)).clamp(0.0, 1.0);
    (if seam > 0.55 && o.1 < 0.0 { mat::FLESH } else { o.0 }, o.1 + 0.010 * cut * seam)
}
/// Osso lungo: stretto in mezzo, largo ai capi, mai tondo del tutto.
fn long(p: Vec3, a: Vec3, b: Vec3, r: f32, head: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    let end = (2.0 * t - 1.0).abs().powi(5);
    let q = p - a.lerp(b, t);
    q.length() - r - (head - r) * end + 0.10 * r * (q.x.atan2(q.z) * 3.0).cos()
}
/// Graffi, pori e scheggiature dell'osso.
pub(crate) fn worn(p: Vec3) -> f32 {
    0.0030 * rough(p * vec3(34.0, 7.0, 34.0), 51) + 0.004 * (rough(p * 21.0, 52) - 0.24).max(0.0) * 4.0
}

/// Denti storti e consumati, radicati nella gengiva.
fn fangs(mut o: Shape, p: Vec3, down: bool) -> Shape {
    let s = if down { -1.0 } else { 1.0 };
    for k in -5i32..=5 {
        let r = |i| h(k, i + down as u32 * 20);
        let x = k as f32 * 0.043 + 0.012 * r(1);
        let (z, y) = if down { (-0.655 + x * x * 1.9, 0.050 - x * x * 1.2) } else { (-0.475 + x * x * 2.6, -0.045) };
        let big = k.abs() == 2 || k.abs() == 5 && !down;
        let l = 0.085 + 0.055 * r(3) + if big { 0.065 } else { 0.0 };
        let from = vec3(x, y - s * 0.015, z + 0.028);
        let tip = vec3(x + 0.045 * r(4), y + s * l, z - 0.004 + 0.045 * r(5));
        let mid = from.lerp(tip, 0.45) - Vec3::Z * 0.028;
        // la gengiva sale attorno alla radice
        let gum = cap(p, from, from.lerp(mid, 0.55), 0.030, 0.020);
        if gum < o.1 {
            o = (if gum < 0.0 { mat::FLESH } else { o.0 }, blend(o.1, gum, 0.014));
        }
        o = add(o, mat::BONE, horn(p, from, mid, tip, if big { 0.023 } else { 0.017 }) + 0.004 + worn(p) * 0.4);
    }
    o
}

pub fn body(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    // il sacco dentro la gabbia: scuro, si vede tra le costole
    let hollow = ell(p, vec3(0.0, 0.035, -0.04), vec3(0.27, 0.170, 0.46));
    let mut o = (if hollow < 0.0 { mat::MAW } else { mat::AIR }, hollow);
    // gabbia toracica vera: ogni costola scende dalla spina, gira sul fianco e si assottiglia davanti
    for k in 0..8 {
        let z = -0.20 + 0.082 * k as f32;
        let s = 1.0 - 0.055 * (k as f32 - 1.5).abs();
        let lean = p.z - z - (0.20 - p.y) * 0.30 - 0.010 * h(k, 9);
        let (rx, ry) = (0.330 * s, 0.215 * s);
        let e = vec2(p.x / rx, (p.y - 0.02) / ry);
        let ring = (e.length() - 1.0) * ry;
        let low = ((0.02 - p.y) / ry).clamp(-1.0, 1.0);
        let r = 0.0155 - 0.006 * low.max(0.0);
        let rib = vec2(ring * 0.8, lean * 0.62).length() - r * 0.80 + if p.y < -0.15 { (-0.15 - p.y) * 0.6 } else { 0.0 };
        o = add(o, mat::BONE, rib + worn(p) * 0.5);
    }
    // sterno e ventre
    let flesh = [
        // dorsali lunghi, ai lati della spina
        muscle(vec3(0.075, 0.215, 0.56), vec3(0.085, 0.235, -0.46), Y, 0.070, 1.25, 5.0),
        // trapezio, a ventaglio in tre fasci
        muscle(vec3(0.050, 0.262, -0.44), vec3(0.315, 0.205, -0.335), Y, 0.064, 1.7, 4.0),
        muscle(vec3(0.050, 0.268, -0.26), vec3(0.335, 0.200, -0.270), Y, 0.066, 1.7, 4.0),
        muscle(vec3(0.050, 0.255, -0.06), vec3(0.325, 0.180, -0.215), Y, 0.060, 1.8, 4.0),
        // deltoide: tre capi che coprono la spalla
        muscle(vec3(0.215, 0.215, -0.42), vec3(0.385, 0.035, -0.360), X, 0.078, 1.2, 5.0),
        muscle(vec3(0.255, 0.235, -0.27), vec3(0.410, 0.030, -0.290), X, 0.080, 1.2, 5.0),
        muscle(vec3(0.235, 0.205, -0.13), vec3(0.385, 0.025, -0.225), X, 0.066, 1.3, 5.0),
        // gran dorsale: lascia scoperte le costole basse
        muscle(vec3(0.090, 0.185, 0.24), vec3(0.330, 0.055, -0.160), Y, 0.082, 1.9, 6.0),
        // dentati: una mano di dita aggrappate alle costole
        muscle(vec3(0.300, -0.010, -0.14), vec3(0.240, -0.120, -0.07), X, 0.040, 1.5, 3.0),
        muscle(vec3(0.315, 0.000, -0.07), vec3(0.250, -0.115, 0.01), X, 0.037, 1.5, 3.0),
        muscle(vec3(0.318, 0.005, 0.00), vec3(0.250, -0.105, 0.09), X, 0.034, 1.5, 3.0),
        // pettorale, da sotto fino alla spalla
        muscle(vec3(0.020, -0.135, -0.13), vec3(0.345, -0.010, -0.290), -Y, 0.088, 1.6, 6.0),
        muscle(vec3(0.020, -0.130, -0.26), vec3(0.345, 0.010, -0.340), -Y, 0.076, 1.6, 6.0),
        // retto e obliqui: la vita stretta
        muscle(vec3(0.060, -0.150, -0.10), vec3(0.055, -0.045, 0.52), -Y, 0.060, 1.5, 4.0),
        muscle(vec3(0.200, -0.115, 0.12), vec3(0.190, 0.030, 0.46), X, 0.062, 1.7, 5.0),
        // anca
        muscle(vec3(0.060, 0.200, 0.36), vec3(0.330, 0.015, 0.420), Y, 0.092, 1.2, 6.0),
        muscle(vec3(0.070, 0.130, 0.55), vec3(0.310, 0.000, 0.450), Y, 0.078, 1.2, 5.0),
        muscle(vec3(0.110, -0.030, 0.34), vec3(0.300, -0.030, 0.415), -Y, 0.066, 1.2, 5.0),
        // attacco della zampa di mezzo
        muscle(vec3(0.255, 0.150, 0.03), vec3(0.420, -0.010, 0.085), X, 0.062, 1.2, 5.0),
        muscle(vec3(0.265, -0.080, 0.09), vec3(0.415, -0.030, 0.080), -Y, 0.050, 1.2, 4.0),
        // masseteri: ciò che stringe il morso
        muscle(vec3(0.200, 0.200, -0.40), vec3(0.262, -0.090, -0.505), X, 0.078, 1.35, 6.0),
        muscle(vec3(0.140, 0.225, -0.42), vec3(0.175, 0.080, -0.640), Y, 0.072, 1.4, 5.0),
        muscle(vec3(0.030, 0.245, -0.44), vec3(0.050, 0.090, -0.680), Y, 0.066, 1.4, 5.0),
    ];
    let (m, d) = bundle(q, &flesh);
    if d < o.1 {
        o = (if d < 0.0 { m } else { o.0 }, d);
    }
    // il muso è uno squarcio: dentro è vuoto, l'orlo è carne strappata
    let gash = ell(p, vec3(0.0, -0.075, -0.56), vec3(0.262, 0.120 + 0.020 * rough(p * 14.0, 60), 0.34));
    if gash < 0.030 && o.1 < 0.0 {
        o.0 = if gash < 0.016 { mat::MAW } else { mat::FLESH };
    }
    o.1 = both(o.1, -gash);
    if o.1 >= 0.0 {
        o.0 = mat::AIR;
    }
    o = fangs(o, p, true);
    // la spina: una vertebra dopo l'altra, col suo processo che ha bucato la pelle
    for k in 0..13 {
        let t = k as f32 / 12.0;
        let z = -0.44 + 0.98 * t;
        let y = 0.250 - 0.36 * (t - 0.28).powi(2);
        let c = vec3(0.006 * h(k, 3), y, z);
        if (p - c).length() > 0.42 {
            continue;
        }
        let bead = ell(p, c, vec3(0.036, 0.034, 0.032));
        let wing = cap(q, c.with_x(0.015), c + vec3(0.080, -0.010, 0.022), 0.015, 0.009);
        o = add(o, mat::BONE, blend(bead, wing, 0.018) + worn(p) * 0.6);
        // uno sì e uno no diventa spuntone
        let l = if k % 2 == 1 { 0.27 - 0.20 * (t - 0.30).abs() - 0.09 * t + 0.05 * h(k, 4) } else { 0.075 };
        let x = 0.05 * h(k, 5);
        let r = if k % 2 == 1 { 0.036 } else { 0.022 };
        let tip = vec3(x, y + l, z + 0.13 * l / 0.25);
        o = add(o, mat::BONE, horn(p, c, c.lerp(tip, 0.5) - Vec3::Z * 0.025, tip, r) + 0.004 + worn(p));
    }
    // scapola: una lama d'osso che affiora dalla spalla, con le sue due punte
    let bladed = ell(q - vec3(0.245, 0.225, -0.255), Vec3::ZERO, vec3(0.085, 0.018, 0.105)) + worn(p);
    o = add(o, mat::BONE, bladed);
    for (a, c, r) in [
        (vec3(0.30, 0.215, -0.33), vec3(0.490, 0.375, -0.24), 0.028),
        (vec3(0.33, 0.185, -0.19), vec3(0.540, 0.270, -0.05), 0.023),
    ] {
        o = add(o, mat::BONE, horn(q, a, a.lerp(c, 0.5) + Vec3::Y * 0.035, c, r) + worn(p));
    }
    o
}

/// Mandibola: osso vero, col ramo che sale alla cerniera, e i muscoli che la tirano.
pub fn jaw(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let ramus = cap(q, vec3(0.232, 0.015, 0.0), vec3(0.215, -0.070, -0.105), 0.034, 0.036);
    let arm = cap(q, vec3(0.215, -0.070, -0.105), vec3(0.165, -0.070, -0.345), 0.036, 0.033);
    let chin = cap(q, vec3(0.165, -0.070, -0.345), vec3(0.0, -0.082, -0.455), 0.033, 0.040);
    let bone = blend(blend(ramus, arm, 0.030), chin, 0.030) + worn(p);
    let mut o = (if bone < 0.0 { mat::BONE } else { mat::AIR }, bone);
    let flesh = [
        muscle(vec3(0.245, 0.030, 0.02), vec3(0.205, -0.095, -0.235), Vec3::X, 0.056, 1.5, 5.0),
        muscle(vec3(0.130, -0.075, 0.02), vec3(0.110, -0.100, -0.375), Vec3::NEG_Y, 0.056, 1.6, 5.0),
        muscle(vec3(0.030, -0.070, 0.02), vec3(0.030, -0.105, -0.410), Vec3::NEG_Y, 0.052, 1.6, 4.0),
    ];
    let (m, d) = bundle(q, &flesh);
    if d < o.1 {
        o = (if d < 0.0 { m } else { o.0 }, d);
    }
    fangs(o, p, false)
}

/// Parte alta di una zampa: estensori, flessori e il tendine teso sul gomito. L'osso si vede in mezzo.
pub fn upper(p: Vec3, l: f32, r: f32) -> Shape {
    let at = |x: f32, t: f32, z: f32| vec3(x * r, -l * t, z * r);
    let bone = long(p, Vec3::ZERO, vec3(0.0, -l, 0.0), r * 0.24, r * 0.52) + worn(p);
    let mut o = (if bone < 0.0 { mat::BONE } else { mat::AIR }, bone);
    let flesh = [
        muscle(at(0.35, 0.02, 0.35), at(0.22, 0.93, 0.18), vec3(1.0, 0.0, 0.8), r * 0.66, 1.15, 4.0),
        muscle(at(0.35, 0.0, -0.35), at(0.22, 0.90, -0.18), vec3(1.0, 0.0, -0.8), r * 0.62, 1.15, 4.0),
        muscle(at(-0.35, 0.02, 0.25), at(-0.20, 0.82, 0.16), vec3(-1.0, 0.0, 0.6), r * 0.58, 1.2, 4.0),
        muscle(at(-0.35, 0.02, -0.25), at(-0.20, 0.72, -0.16), vec3(-1.0, 0.0, -0.6), r * 0.52, 1.2, 4.0),
        muscle(at(0.05, -0.05, 0.0), at(0.42, 0.34, 0.0), Vec3::X, r * 0.58, 1.1, 5.0),
    ];
    let (m, d) = bundle(p, &flesh);
    if d < o.1 {
        o = (if d < 0.0 { m } else { o.0 }, d);
    }
    // tendini: corde tese fino al gomito
    for z in [-0.26, 0.26] {
        o = add(o, mat::SINEW, cap(p, at(0.24, 0.62, z), at(0.30, 1.02, z * 0.7), r * 0.12, r * 0.09));
    }
    // il gomito: due condili con la gola in mezzo, e l'olecrano a sperone
    let j = vec3(p.x, p.y + l, p.z.abs());
    let knob = blend(j.distance(vec3(0.0, 0.0, r * 0.34)) - r * 0.36, j.distance(vec3(0.0, r * 0.16, 0.0)) - r * 0.28, r * 0.12);
    o = add(o, mat::BONE, knob + worn(p));
    let (a, c) = (vec3(0.01, -l + 0.03, 0.0), vec3(r * 1.35, -l - r * 1.75, 0.0));
    o = add(o, mat::BONE, horn(p, a, vec3(r * 0.95, -l - r * 0.45, 0.0), c, r * 0.36) + worn(p));
    o
}

/// La lama: un osso lungo cresciuto troppo, affilato dall'uso. Punta in (0, -l, 0).
pub fn blade(p: Vec3, l: f32) -> Shape {
    let t = (-p.y / l).clamp(0.0, 1.0);
    let mid = 0.115 * (t * PI).sin() * (1.0 - 0.25 * t);
    let wide = (0.036 + 0.062 * (t * PI * 0.9).sin()) * (1.0 - t.powi(6)) + 0.007;
    let thick = 0.032 * (1.0 - 0.62 * t) + 0.004;
    let e = vec2(p.x - mid, p.z);
    let k = 1.0 / (1.0 / (wide * wide) + 1.0 / (thick * thick)).sqrt();
    // dorso tondo e spesso, filo sottile e sbeccato
    let back = (e.x / wide).max(0.0);
    let keen = (-e.x / wide).max(0.0);
    let chip = 0.18 * (rough(vec3(p.y * 17.0, 3.0, 0.0), 71) - 0.24).max(0.0) * keen * 2.0;
    let d = (keen + back.powi(2) + (e.y / thick).abs().powf(1.35) - 1.0 + chip) * k * 0.85;
    // un canale lungo la faccia, dove passavano i vasi
    let vein = 0.006 * (1.0 - ((e.x + 0.004) / 0.012).powi(2)).max(0.0) * (1.0 - t);
    let d = (d + vein + worn(p)).max(p.y).max(-p.y - l);
    let mut o = (if d < 0.0 { mat::BONE } else { mat::AIR }, d);
    let knob = blend(vec3(p.x, p.y, p.z.abs()).distance(vec3(0.0, 0.0, 0.028)) - 0.044, cap(p, Vec3::ZERO, vec3(0.03, -0.14, 0.0), 0.040, 0.030), 0.03);
    o = add(o, mat::BONE, knob + worn(p));
    let flesh = [
        muscle(vec3(0.020, 0.0, 0.034), vec3(0.075, -0.33, 0.012), Vec3::Z, 0.036, 1.2, 3.0),
        muscle(vec3(0.020, 0.0, -0.034), vec3(0.070, -0.27, -0.012), Vec3::NEG_Z, 0.034, 1.2, 3.0),
        muscle(vec3(0.045, 0.0, 0.0), vec3(0.115, -0.24, 0.0), Vec3::X, 0.030, 1.1, 3.0),
    ];
    let (m, d) = bundle(p, &flesh);
    if d < o.1 {
        o = (if d < 0.0 { m } else { o.0 }, d);
    }
    // speroni sul dorso: escono dall'osso, non ci sono incollati sopra
    for (k, (t, s)) in [(0.27, 0.12), (0.40, 0.14), (0.54, 0.09), (0.66, 0.06)].into_iter().enumerate() {
        let x = 0.115 * (t * PI).sin() * (1.0 - 0.25 * t) + 0.03;
        let a = vec3(x, -l * t, 0.006 * h(k as i32, 8));
        let thorn = horn(p, a, a + vec3(s * 0.55, 0.0, 0.0), a + vec3(s * 0.95, s * 0.85, 0.0), 0.021);
        o = add(o, mat::BONE, blend(thorn + 0.003, o.1.max(-0.02), 0.012) + worn(p) * 0.6);
    }
    o
}

/// La stampella: una tibia spezzata e consumata a punta dal camminarci sopra.
pub fn spike(p: Vec3, l: f32) -> Shape {
    let t = (-p.y / l).clamp(0.0, 1.0);
    let c = 0.045 * (t * PI).sin();
    let q = vec3(p.x - c, 0.0, p.z);
    let r = 0.030 + 0.020 * (1.0 - t).powi(6) + 0.006 * (t * PI).sin();
    let r = r * (1.0 - ((t - 0.62) / 0.38).max(0.0).powf(1.6)) + 0.004;
    // sezione a tre spigoli, come una tibia
    let a = q.z.atan2(q.x);
    let bone = (q.length() - r * (1.0 + 0.16 * (a * 3.0).cos())) * 0.9 + worn(p);
    // la punta è scheggiata di sbieco
    let split = 0.010 * (rough(vec3(p.y * 30.0, a * 2.0, 1.0), 77)).max(0.0) * t;
    let mut o = (mat::AIR, (bone + split).max(p.y).max(-p.y - l));
    if o.1 < 0.0 {
        o.0 = mat::BONE;
    }
    let head = blend(vec3(p.x, p.y, p.z.abs()).distance(vec3(0.0, 0.0, 0.024)) - 0.038, cap(p, Vec3::ZERO, vec3(0.012, -0.10, 0.0), 0.036, 0.030), 0.025);
    o = add(o, mat::BONE, head + worn(p));
    let flesh = [
        muscle(vec3(0.010, 0.0, 0.028), vec3(0.045, -0.29, 0.010), Vec3::Z, 0.031, 1.2, 3.0),
        muscle(vec3(0.010, 0.0, -0.028), vec3(0.040, -0.21, -0.012), Vec3::NEG_Z, 0.029, 1.2, 3.0),
        muscle(vec3(-0.018, 0.0, 0.0), vec3(0.005, -0.25, 0.0), Vec3::NEG_X, 0.027, 1.2, 3.0),
    ];
    let (m, d) = bundle(p, &flesh);
    if d < o.1 {
        o = (if d < 0.0 { m } else { o.0 }, d);
    }
    let a = vec3(0.055, -l * 0.36, 0.0);
    add(o, mat::BONE, horn(p, a, a + vec3(0.04, 0.0, 0.0), a + vec3(0.075, 0.055, 0.0), 0.017))
}
