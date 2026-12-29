//! Forme di base con cui sono modellati i nemici: distanze dalla superficie, negative dentro.
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec3, vec3};

pub const VOX: f32 = 0.04;

pub fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    ((p - c) / r).length() * r.min_element() - r.min_element()
}
pub fn cap(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}
/// Tubo curvo da `a` a `c` passando vicino a `b`. Restituisce anche a che punto è, 0..1.
pub fn tube(p: Vec3, a: Vec3, b: Vec3, c: Vec3, ra: f32, rb: f32) -> (f32, f32) {
    let far = around(p, a, b, c) - ra.max(rb);
    if far > AWAY {
        return (far, 0.5);
    }
    const N: usize = 9;
    let at = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
    let mut best = (f32::MAX, 0.0);
    let mut from = a;
    for k in 0..N {
        let to = at((k + 1) as f32 / N as f32);
        let e = to - from;
        let u = ((p - from).dot(e) / e.length_squared()).clamp(0.0, 1.0);
        let t = (k as f32 + u) / N as f32;
        let d = p.distance(from + e * u) - (ra + (rb - ra) * t);
        if d < best.0 {
            best = (d, t);
        }
        from = to;
    }
    best
}
/// Distanza dalla scatola che contiene una curva: non più della distanza vera, e costa quasi niente.
fn around(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    (p - p.clamp(a.min(b).min(c), a.max(b).max(c))).length()
}
/// Oltre questa distanza basta sapere che si è lontani: nessun raccordo arriva fin lì.
const AWAY: f32 = 0.7;

/// Unione morbida: le due forme si raccordano su una larghezza `k`.
pub fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
pub fn bx(p: Vec3, c: Vec3, h: Vec3, r: f32) -> f32 {
    let q = (p - c).abs() - h + r;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}

/// Taglio: resta ciò che sta in entrambe le forme, con lo spigolo appena smussato.
pub fn both(a: f32, b: f32) -> f32 {
    -blend(-a, -b, 0.012)
}

/// Corno ricurvo da `a` a `c` passando vicino a `b`: base larga, anelli di crescita, punta aguzza.
pub fn horn(p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> f32 {
    let far = around(p, a, b, c) - r - 0.009;
    if far > AWAY {
        return far;
    }
    let at = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
    let (mut best, mut t) = (f32::MAX, 0.0);
    for k in 0..=12 {
        let u = k as f32 / 12.0;
        let d = p.distance_squared(at(u));
        if d < best {
            (best, t) = (d, u);
        }
    }
    // affino attorno al punto più vicino
    let mut step = 1.0 / 24.0;
    for _ in 0..5 {
        for u in [t - step, t + step] {
            let u = u.clamp(0.0, 1.0);
            let d = p.distance_squared(at(u));
            if d < best {
                (best, t) = (d, u);
            }
        }
        step *= 0.5;
    }
    let ring = 1.0 - 0.10 * (1.0 - t) * ((t * 9.0).fract() * 2.0 - 1.0).abs().powi(3);
    best.sqrt() - r * (1.0 - t).powf(0.8) * ring - 0.009
}

/// Grappolo di pustole: una grande e tante piccole gonfie attorno. È l'aspetto di ogni punto debole.
pub fn boil(p: Vec3, c: Vec3, r: f32, seed: u32) -> f32 {
    let far = p.distance(c);
    if far > r * 1.7 {
        return far - r * 1.35;
    }
    let mut d = far - r * 0.74;
    for k in 0..9 {
        let h = |s| hash3(IVec3::new(k, 11, 0), seed + s);
        let y = 1.0 - (k as f32 + 0.5) / 4.5;
        let a = k as f32 * 2.4 + h(1) * 0.9;
        let flat = (1.0 - y * y).sqrt();
        let at = c + vec3(a.cos() * flat, y, a.sin() * flat) * r * 0.74;
        d = blend(d, p.distance(at) - r * (0.32 + 0.24 * h(2)), r * 0.03);
    }
    d
}
/// Mette una pustola nella carne: attorno la pelle diventa rossa e infiammata.
pub fn fester(mut to: (u8, f32), m: u8, d: f32) -> (u8, f32) {
    if d < 0.06 && matches!(to.0, mat::SINEW | mat::MUSCLE | mat::MUSCLE_Z | mat::GLUE) {
        to.0 = mat::FLESH;
    }
    add(to, m, d)
}
/// Aggiunge una forma sopra quello che c'è.
pub fn add(to: (u8, f32), m: u8, d: f32) -> (u8, f32) {
    (if d < 0.0 { m } else { to.0 }, to.1.min(d))
}

/// Disco con lo spigolo smussato: centro `c`, asse `a` (unitario), raggio, mezza altezza, smusso.
pub fn disc(p: Vec3, c: Vec3, a: Vec3, r: f32, h: f32, b: f32) -> f32 {
    let q = p - c;
    let l = q.dot(a);
    let (x, y) = ((q - a * l).length() - r + b, l.abs() - h + b);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - b
}
/// Anello tondo: centro, asse, raggio dell'anello e del tondino.
pub fn hoop(p: Vec3, c: Vec3, a: Vec3, r: f32, w: f32) -> f32 {
    let q = p - c;
    let l = q.dot(a);
    ((q - a * l).length() - r).hypot(l) - w
}
/// Solco inciso largo `w` e profondo `deep` dove `s` vale zero: giunture tra pannelli, cuciture.
pub fn groove(s: f32, w: f32, deep: f32) -> f32 {
    deep * (1.0 - s.abs() / w).max(0.0).sqrt()
}
/// Pieghe di stoffa attorno a `at`, fitte `n` per metro: creste tonde e solchi stretti.
pub fn folds(l: f32, at: f32, span: f32, n: f32, a: f32, amp: f32) -> f32 {
    let on = (1.0 - ((l - at) / span).powi(2)).max(0.0);
    let w = ((l * n + (a * 2.0).sin() * 1.1 + (a * 3.0 + 1.3).sin() * 0.5).sin()).abs();
    amp * on * (w.sqrt() - 0.6)
}
/// Fascia che avvolge una forma: spessa `t`, larga `w` attorno a dove `s` vale zero.
pub fn band(d: f32, s: f32, w: f32, t: f32) -> f32 {
    both(d - t, s.abs() - w)
}

/// Grado di realismo, `--reale 0..3`: Marco ha scelto il 2; 0 = le forme e la resa di prima, per i confronti.
pub fn real() -> usize {
    static N: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| {
        let a: Vec<String> = std::env::args().collect();
        a.iter().position(|x| x == "--reale").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(2)
    });
    *N
}
