//! Forma del demone: ogni parte è una griglia piena, con strati veri (placca, pelle, carne, osso).
//! Il demone guarda verso -Z; la sua sinistra è -X.
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Vec3, vec3};

pub const VOX: f32 = 0.04;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(usize)]
pub enum P {
    Torso,
    Pelvis,
    Head,
    UpArmL,
    ForeL,
    UpArmR,
    ForeR,
    ThighL,
    ShinL,
    ThighR,
    ShinR,
}
pub const PARTS: [P; 11] =
    [P::Torso, P::Pelvis, P::Head, P::UpArmL, P::ForeL, P::UpArmR, P::ForeR, P::ThighL, P::ShinL, P::ThighR, P::ShinR];

impl P {
    pub fn parent(self) -> Option<P> {
        Some(match self {
            P::Torso => return None,
            P::Pelvis | P::Head | P::UpArmL | P::UpArmR => P::Torso,
            P::ForeL => P::UpArmL,
            P::ForeR => P::UpArmR,
            P::ThighL | P::ThighR => P::Pelvis,
            P::ShinL => P::ThighL,
            P::ShinR => P::ThighR,
        })
    }
    /// Posizione dell'articolazione rispetto a quella del genitore, a riposo.
    pub fn joint(self) -> Vec3 {
        match self {
            P::Torso | P::Pelvis => Vec3::ZERO,
            P::Head => vec3(0.0, 0.86, -0.22),
            P::UpArmL => vec3(-0.70, 0.72, 0.0),
            P::UpArmR => vec3(0.70, 0.72, 0.0),
            P::ForeL | P::ForeR => vec3(0.0, -0.66, 0.0),
            P::ThighL => vec3(-0.29, -0.24, 0.0),
            P::ThighR => vec3(0.29, -0.24, 0.0),
            P::ShinL | P::ShinR => vec3(0.0, -0.58, 0.0),
        }
    }
    /// -1 sinistra, +1 destra, 0 centro.
    pub fn side(self) -> f32 {
        match self {
            P::UpArmL | P::ForeL | P::ThighL | P::ShinL => -1.0,
            P::UpArmR | P::ForeR | P::ThighR | P::ShinR => 1.0,
            _ => 0.0,
        }
    }
    pub fn is_leg(self) -> bool {
        matches!(self, P::ThighL | P::ThighR | P::ShinL | P::ShinR)
    }
    pub fn is_arm(self) -> bool {
        matches!(self, P::UpArmL | P::UpArmR | P::ForeL | P::ForeR)
    }
    /// Raggio attorno all'articolazione che tiene attaccata la parte.
    pub fn joint_radius(self) -> f32 {
        match self {
            P::Pelvis => 0.34,
            P::Head | P::UpArmL | P::UpArmR => 0.26,
            _ => 0.22,
        }
    }
    #[cfg(test)]
    pub fn name(self) -> &'static str {
        match self {
            P::Torso => "torso",
            P::Pelvis => "bacino",
            P::Head => "testa",
            P::UpArmL => "braccio sinistro",
            P::ForeL => "avambraccio sinistro",
            P::UpArmR => "braccio destro",
            P::ForeR => "avambraccio destro",
            P::ThighL => "gamba sinistra",
            P::ShinL => "polpaccio sinistro",
            P::ThighR => "gamba destra",
            P::ShinR => "polpaccio destro",
        }
    }
}

pub(super) fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    ((p - c) / r).length() * r.min_element() - r.min_element()
}
pub(super) fn cap(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}
/// Unione morbida: le due forme si raccordano su una larghezza `k`.
pub(super) fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
pub(super) fn bx(p: Vec3, c: Vec3, h: Vec3, r: f32) -> f32 {
    let q = (p - c).abs() - h + r;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}

/// Distanza dal bordo tra le placche: vicino a zero c'è la fessura nera.
fn seam(p: Vec3, cell: f32, seed: u32) -> f32 {
    let q = p / cell;
    let b = q.floor().as_ivec3();
    let (mut d1, mut d2) = (f32::MAX, f32::MAX);
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let c = b + IVec3::new(x, y, z);
                let j = vec3(hash3(c, seed), hash3(c, seed + 1), hash3(c, seed + 2));
                let d = q.distance(c.as_vec3() + j);
                if d < d1 {
                    (d2, d1) = (d1, d);
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
    }
    (d2 - d1) * cell
}

/// Taglio: resta ciò che sta in entrambe le forme, con lo spigolo appena smussato.
pub(super) fn both(a: f32, b: f32) -> f32 {
    -blend(-a, -b, 0.012)
}

/// Corno ricurvo da `a` a `c` passando vicino a `b`: base larga, anelli di crescita, punta aguzza.
pub(super) fn horn(p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> f32 {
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

/// Strati: `plate` è positivo dove fuori c'è la corazza, `bone` è la distanza dall'osso portante.
/// Restituisce la materia e la distanza dalla superficie, negativa dentro.
fn layers(p: Vec3, d: f32, plate: f32, bone: f32, seed: u32) -> (u8, f32) {
    // le fessure tra le placche sono incise fino alla pelle
    let shell =
        if d < 0.08 && plate > -0.08 { both(both(d, -plate), 0.040 - seam(p, 0.36, seed)) } else { d.max(-plate) };
    let f = shell.min(d + 0.05);
    let m = if f >= 0.0 {
        mat::AIR
    } else if shell < 0.0 && d > -0.10 {
        mat::PLATE
    } else if d > -0.13 {
        mat::TAR
    } else if bone < 0.0 {
        mat::BONE
    } else {
        mat::FLESH
    };
    (m, f)
}
/// Grappolo di pustole: una grande e tante piccole gonfie attorno. È l'aspetto di ogni punto debole.
pub(super) fn boil(p: Vec3, c: Vec3, r: f32, seed: u32) -> f32 {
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
pub(super) fn fester(mut to: (u8, f32), m: u8, d: f32) -> (u8, f32) {
    if d < 0.06 && matches!(to.0, mat::SINEW | mat::MUSCLE | mat::MUSCLE_Z | mat::GLUE) {
        to.0 = mat::FLESH;
    }
    add(to, m, d)
}
/// Aggiunge una forma sopra quello che c'è.
pub(super) fn add(to: (u8, f32), m: u8, d: f32) -> (u8, f32) {
    (if d < 0.0 { m } else { to.0 }, to.1.min(d))
}

pub fn build_part(part: P) -> Grid {
    let s = part.side();
    // Costruisco sempre l'arto "destro" (x positivo verso l'esterno) e lo specchio.
    let m = move |p: Vec3| if s < 0.0 { vec3(-p.x, p.y, p.z) } else { p };
    let seed = part as u32 * 31 + 5;
    let (lo, hi): (Vec3, Vec3) = match part {
        P::Torso => (vec3(-0.84, -0.12, -0.54), vec3(0.84, 1.2, 0.72)),
        P::Pelvis => (vec3(-0.54, -0.42, -0.36), vec3(0.54, 0.18, 0.36)),
        P::Head => (vec3(-0.48, -0.24, -0.54), vec3(0.48, 0.84, 0.24)),
        P::UpArmL | P::UpArmR => (vec3(-0.60, -0.78, -0.36), vec3(0.60, 0.60, 0.36)),
        P::ForeL | P::ForeR => (vec3(-0.36, -1.02, -0.42), vec3(0.36, 0.24, 0.42)),
        P::ThighL | P::ThighR => (vec3(-0.30, -0.72, -0.30), vec3(0.30, 0.24, 0.30)),
        P::ShinL | P::ShinR => (vec3(-0.24, -0.66, -0.51), vec3(0.24, 0.18, 0.24)),
    };
    Grid::sculpt(lo, hi, VOX, |p0| {
        let p = m(p0);
        match part {
            P::Torso => {
                let chest = ell(p, vec3(0.0, 0.56, 0.0), vec3(0.74, 0.48, 0.46));
                let belly = ell(p, vec3(0.0, 0.14, 0.0), vec3(0.46, 0.38, 0.32));
                let hump = ell(p, vec3(0.0, 0.76, 0.22), vec3(0.54, 0.34, 0.34));
                let d = blend(blend(chest, belly, 0.10), hump, 0.08);
                let core = p.distance(vec3(0.0, 0.52, -0.08));
                let spine = cap(p, vec3(0.0, -0.1, 0.12), vec3(0.0, 0.9, 0.14), 0.09, 0.09);
                let ribs = if core < 0.29 && (p.y * 8.0).rem_euclid(1.0) < 0.5 { -1.0 } else { 1.0 };
                let front = (p.y - 0.26).min((0.12 - p.z).max(p.x.abs() - 0.45));
                let mut out = add(
                    layers(p, d, front, spine.min(ribs), seed),
                    mat::CORE,
                    boil(p, vec3(0.0, 0.52, -0.08), 0.17, 3),
                );
                // sacche sulla spalla sinistra, come nel disegno
                for (c, r) in [
                    (vec3(-0.34, 0.98, 0.34), 0.17),
                    (vec3(-0.08, 1.02, 0.30), 0.14),
                    (vec3(-0.22, 0.82, 0.50), 0.16),
                    (vec3(-0.50, 0.84, 0.36), 0.12),
                ] {
                    out = add(out, mat::SAC, boil(p, c, r * 0.95, (r * 1000.0) as u32));
                }
                out
            }
            P::Pelvis => {
                let d = ell(p, vec3(0.0, -0.14, 0.0), vec3(0.48, 0.25, 0.30)).min(ell(
                    p,
                    vec3(0.0, 0.05, 0.0),
                    vec3(0.36, 0.2, 0.27),
                ));
                let bone = bx(p, vec3(0.0, -0.12, 0.05), vec3(0.32, 0.08, 0.09), 0.02);
                layers(p, d, -0.02 - p.y, bone, seed)
            }
            P::Head => {
                // teschio lungo: calotta, arcata sopra gli occhi, zigomi, mandibola, collo
                let q = vec3(p.x.abs(), p.y, p.z);
                let d = ell(p, vec3(0.0, 0.22, -0.14), vec3(0.23, 0.27, 0.32));
                let d = blend(d, cap(q, vec3(0.0, 0.25, -0.43), vec3(0.20, 0.31, -0.28), 0.06, 0.05), 0.05);
                let d = blend(d, cap(q, vec3(0.14, 0.06, -0.40), vec3(0.22, 0.12, -0.12), 0.055, 0.05), 0.05);
                let d = blend(d, bx(p, vec3(0.0, -0.06, -0.30), vec3(0.13 + p.y * 0.12, 0.13, 0.16), 0.05), 0.06);
                let d = blend(d, cap(p, vec3(0.0, -0.18, 0.06), vec3(0.0, 0.1, -0.08), 0.17, 0.18), 0.06);
                // calotta d'osso sopra, pelle dalla mandibola in giù
                let shell = both(d, -0.04 - p.y);
                let mut f = shell.min(d + 0.05);
                let brain = p.distance(vec3(0.0, 0.2, -0.12)) - 0.12;
                let mut m = if shell < 0.0 && d > -0.10 { mat::PLATE } else { layers(p, d, -1.0, -brain, seed).0 };
                // occhi: quattro, due per lato della bocca verticale, incassati nell'orbita
                for (c, r) in [(vec3(0.105, 0.165, -0.42), 0.078), (vec3(0.226, 0.172, -0.348), 0.058)] {
                    let ball = q.distance(c) - r;
                    f = both(f, (-ball).min(d + 0.02));
                    if ball < 0.0 && d < 0.03 {
                        m = mat::EYE;
                    }
                }
                // bocca verticale con i denti
                let mouth = (p.x.abs() - 0.05).max(p.z + 0.26).max((p.y + 0.02).abs() - 0.16);
                let gap = (((p.y * 9.0).rem_euclid(1.0) - 0.225).abs() - 0.225) / 9.0;
                let tooth = d.max(0.02 - p.x.abs()).max(gap);
                if mouth < 0.0 {
                    m = if d < -0.08 { mat::MAW } else { mat::PLATE };
                }
                f = f.max(-mouth).min(mouth.max(tooth.min(d + 0.08)));
                let out = (if f < 0.0 { m } else { mat::AIR }, f);
                // corna: escono di lato e salgono in avanti
                let tusk = horn(q, vec3(0.14, 0.34, -0.10), vec3(0.50, 0.44, -0.10), vec3(0.37, 0.81, -0.34), 0.095);
                if d > -0.04 { add(out, mat::BONE, tusk) } else { out }
            }
            P::UpArmL | P::UpArmR => {
                let d = ell(p, vec3(0.04, 0.02, 0.0), vec3(0.32, 0.32, 0.32)).min(cap(
                    p,
                    Vec3::ZERO,
                    vec3(0.03, -0.66, 0.0),
                    0.20,
                    0.17,
                ));
                let d = blend(d, ell(p, vec3(0.03, -0.36, -0.05), vec3(0.20, 0.22, 0.20)), 0.05);
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.7, 0.0), 0.075, 0.075);
                let mut out = layers(p, d, (p.y + 0.28).min(p.x + 0.12), bone, seed);
                // tre spuntoni sulla spalla, curvi verso l'alto
                for (a, b, c, r) in [
                    (vec3(0.18, 0.17, 0.0), vec3(0.42, 0.28, 0.0), vec3(0.43, 0.57, 0.02), 0.085),
                    (vec3(0.24, 0.06, -0.12), vec3(0.47, 0.08, -0.20), vec3(0.56, 0.30, -0.22), 0.075),
                    (vec3(0.24, 0.04, 0.14), vec3(0.46, 0.05, 0.21), vec3(0.54, 0.26, 0.25), 0.075),
                ] {
                    if d > -0.04 {
                        out = add(out, mat::BONE, horn(p, a, b, c, r));
                    }
                }
                out
            }
            P::ForeL | P::ForeR => {
                let arm = cap(p, Vec3::ZERO, vec3(0.0, -0.58, 0.0), 0.20, 0.26);
                let fist = bx(p, vec3(0.0, -0.78, -0.02), vec3(0.28, 0.22, 0.30), 0.10);
                let mut d = blend(arm, fist, 0.05);
                // dita: tre solchi sul davanti del pugno
                let cut = (p.y + 0.62).max(p.z + 0.18).max((p.x.abs() - 0.09).abs() - 0.03);
                d = both(d, (-cut).min(d + 0.12));
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.8, 0.0), 0.08, 0.09);
                layers(p, d, (-0.10 - p.y).min((0.16 - p.z).max(p.x)), bone, seed)
            }
            P::ThighL | P::ThighR => {
                let d = cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, -0.56, 0.0), 0.23, 0.16);
                let d = blend(d, ell(p, vec3(0.03, -0.20, -0.06), vec3(0.22, 0.26, 0.20)), 0.05);
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.66, 0.0), 0.075, 0.075);
                layers(p, d, (0.04 - p.y).min(0.10 - p.z), bone, seed)
            }
            P::ShinL | P::ShinR => {
                let q = vec3(p.x.abs(), p.y, p.z);
                // piede ad artiglio: tre dita e uno sperone
                let toe = cap(q, vec3(0.05, -0.50, -0.02), vec3(0.15, -0.60, -0.30), 0.125, 0.10);
                let mid = cap(p, vec3(0.0, -0.50, -0.02), vec3(0.0, -0.60, -0.36), 0.125, 0.10);
                let spur = cap(p, vec3(0.0, -0.50, 0.02), vec3(0.0, -0.61, 0.20), 0.12, 0.09);
                let foot = toe.min(mid).min(spur);
                let claw =
                    horn(q, vec3(0.14, -0.58, -0.25), vec3(0.18, -0.57, -0.40), vec3(0.18, -0.655, -0.47), 0.056).min(
                        horn(p, vec3(0.0, -0.58, -0.31), vec3(0.0, -0.57, -0.45), vec3(0.0, -0.655, -0.505), 0.056),
                    );
                let knee = p.distance(vec3(0.0, 0.0, -0.08)) - 0.17;
                let calf = ell(p, vec3(0.0, -0.20, 0.05), vec3(0.15, 0.20, 0.14));
                let d = cap(p, Vec3::ZERO, vec3(0.0, -0.5, 0.0), 0.16, 0.12);
                let d = blend(blend(d, foot, 0.06), knee.min(calf), 0.04);
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.55, 0.0), 0.065, 0.065);
                add(layers(p, d, (-0.02 - p.z).min(p.y + 0.38), bone, seed), mat::BONE, claw)
            }
        }
    })
}
