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

fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    ((p - c) / r).length() * r.min_element() - r.min_element()
}
fn cap(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}
/// Unione morbida: le due forme si raccordano su una larghezza `k`.
fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
fn bx(p: Vec3, c: Vec3, h: Vec3, r: f32) -> f32 {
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

/// Strati: `plated` dice se qui fuori c'è la corazza, `bone` è la distanza dall'osso portante.
fn layers(p: Vec3, d: f32, plated: bool, bone: f32, seed: u32) -> u8 {
    if d >= if plated { 0.0 } else { -0.05 } {
        mat::AIR
    } else if plated && d > -0.10 {
        let s = seam(p, 0.36, seed);
        // le fessure sono anche incise
        if s > 0.045 {
            mat::PLATE
        } else if d > -0.05 {
            mat::AIR
        } else {
            mat::TAR
        }
    } else if d > -0.13 {
        mat::TAR
    } else if bone < 0.0 {
        mat::BONE
    } else {
        mat::FLESH
    }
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
    Grid::build(lo, hi, VOX, |p0, _| {
        let p = m(p0);
        match part {
            P::Torso => {
                // sacche sulla spalla sinistra, come nel disegno
                for (c, r) in [
                    (vec3(-0.34, 0.98, 0.34), 0.17),
                    (vec3(-0.08, 1.02, 0.30), 0.14),
                    (vec3(-0.22, 0.82, 0.50), 0.16),
                    (vec3(-0.50, 0.84, 0.36), 0.12),
                ] {
                    if p.distance(c) < r {
                        return mat::SAC;
                    }
                }
                let chest = ell(p, vec3(0.0, 0.56, 0.0), vec3(0.74, 0.48, 0.46));
                let belly = ell(p, vec3(0.0, 0.14, 0.0), vec3(0.46, 0.38, 0.32));
                let hump = ell(p, vec3(0.0, 0.76, 0.22), vec3(0.54, 0.34, 0.34));
                let d = blend(blend(chest, belly, 0.10), hump, 0.08);
                let core = p.distance(vec3(0.0, 0.52, -0.08));
                if core < 0.17 {
                    return mat::CORE;
                }
                let spine = cap(p, vec3(0.0, -0.1, 0.12), vec3(0.0, 0.9, 0.14), 0.09, 0.09);
                let ribs = if core < 0.29 && (p.y * 8.0).rem_euclid(1.0) < 0.5 { -1.0 } else { 1.0 };
                let front = p.y > 0.26 && (p.z < 0.12 || p.x.abs() > 0.45);
                layers(p, d, front, spine.min(ribs), seed)
            }
            P::Pelvis => {
                let d = ell(p, vec3(0.0, -0.14, 0.0), vec3(0.48, 0.25, 0.30)).min(ell(
                    p,
                    vec3(0.0, 0.05, 0.0),
                    vec3(0.36, 0.2, 0.27),
                ));
                let bone = bx(p, vec3(0.0, -0.12, 0.05), vec3(0.32, 0.08, 0.09), 0.02);
                layers(p, d, p.y < -0.02, bone, seed)
            }
            P::Head => {
                // teschio lungo: calotta, arcata sopra gli occhi, zigomi, mandibola, collo
                let q = vec3(p.x.abs(), p.y, p.z);
                let d = ell(p, vec3(0.0, 0.22, -0.14), vec3(0.23, 0.27, 0.32));
                let d = blend(d, cap(q, vec3(0.0, 0.25, -0.43), vec3(0.20, 0.31, -0.28), 0.06, 0.05), 0.05);
                let d = blend(d, cap(q, vec3(0.14, 0.06, -0.40), vec3(0.22, 0.12, -0.12), 0.055, 0.05), 0.05);
                let d = blend(d, bx(p, vec3(0.0, -0.06, -0.30), vec3(0.13 + p.y * 0.12, 0.13, 0.16), 0.05), 0.06);
                let d = blend(d, cap(p, vec3(0.0, -0.18, 0.06), vec3(0.0, 0.1, -0.08), 0.17, 0.18), 0.06);
                // corna: escono di lato e salgono in avanti
                let horn = cap(q, vec3(0.16, 0.36, -0.10), vec3(0.36, 0.50, -0.14), 0.09, 0.065).min(cap(
                    q,
                    vec3(0.36, 0.50, -0.14),
                    vec3(0.38, 0.80, -0.32),
                    0.065,
                    0.02,
                ));
                if horn < 0.0 && d > -0.04 {
                    return mat::BONE;
                }
                // occhi: quattro, due per lato della bocca verticale
                for (c, r) in [(vec3(0.105, 0.165, -0.42), 0.078), (vec3(0.20, 0.17, -0.33), 0.056)] {
                    if q.distance(c) < r && d < 0.03 {
                        // incassati nell'orbita
                        return if d > -0.02 { mat::AIR } else { mat::EYE };
                    }
                }
                // bocca verticale
                if p.x.abs() < 0.05 && p.z < -0.26 && (p.y + 0.02).abs() < 0.16 {
                    let tooth = p.x.abs() > 0.02 && ((p.y * 9.0).rem_euclid(1.0) < 0.45);
                    if d < -0.08 {
                        return mat::MAW;
                    }
                    return if d < 0.0 && tooth { mat::PLATE } else { mat::AIR };
                }
                let brain = p.distance(vec3(0.0, 0.2, -0.12)) - 0.12;
                if d < 0.0 && d > -0.10 && p.y > -0.04 {
                    return if hash3((p / 0.12).floor().as_ivec3(), 9) < 0.06 { mat::TAR } else { mat::PLATE };
                }
                layers(p, d, false, -brain, seed)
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
                // tre spuntoni sulla spalla
                for (a, b) in [
                    (vec3(0.20, 0.20, 0.0), vec3(0.42, 0.54, 0.02)),
                    (vec3(0.26, 0.08, -0.12), vec3(0.54, 0.26, -0.18)),
                    (vec3(0.26, 0.06, 0.14), vec3(0.52, 0.22, 0.22)),
                ] {
                    if d > -0.04 && cap(p, a, b, 0.075, 0.02) < 0.0 {
                        return mat::BONE;
                    }
                }
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.7, 0.0), 0.075, 0.075);
                layers(p, d, p.y > -0.28 && p.x > -0.12, bone, seed)
            }
            P::ForeL | P::ForeR => {
                let arm = cap(p, Vec3::ZERO, vec3(0.0, -0.58, 0.0), 0.20, 0.26);
                let fist = bx(p, vec3(0.0, -0.78, -0.02), vec3(0.28, 0.22, 0.30), 0.10);
                let mut d = blend(arm, fist, 0.05);
                // dita: tre solchi sul davanti del pugno
                if p.y < -0.62 && p.z < -0.18 && ((p.x + 0.09).abs() < 0.03 || (p.x - 0.09).abs() < 0.03) {
                    d += 0.12;
                }
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.8, 0.0), 0.08, 0.09);
                layers(p, d, p.y < -0.10 && (p.z < 0.16 || p.x > 0.0), bone, seed)
            }
            P::ThighL | P::ThighR => {
                let d = cap(p, vec3(0.0, 0.0, 0.0), vec3(0.0, -0.56, 0.0), 0.23, 0.16);
                let d = blend(d, ell(p, vec3(0.03, -0.20, -0.06), vec3(0.22, 0.26, 0.20)), 0.05);
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.66, 0.0), 0.075, 0.075);
                layers(p, d, p.y < 0.04 && p.z < 0.10, bone, seed)
            }
            P::ShinL | P::ShinR => {
                let q = vec3(p.x.abs(), p.y, p.z);
                // piede ad artiglio: tre dita e uno sperone
                let toe = cap(q, vec3(0.05, -0.50, -0.02), vec3(0.15, -0.60, -0.30), 0.125, 0.10);
                let mid = cap(p, vec3(0.0, -0.50, -0.02), vec3(0.0, -0.60, -0.36), 0.125, 0.10);
                let spur = cap(p, vec3(0.0, -0.50, 0.02), vec3(0.0, -0.61, 0.20), 0.12, 0.09);
                let foot = toe.min(mid).min(spur);
                let claw = cap(q, vec3(0.15, -0.59, -0.27), vec3(0.18, -0.64, -0.42), 0.052, 0.012).min(cap(
                    p,
                    vec3(0.0, -0.59, -0.33),
                    vec3(0.0, -0.64, -0.48),
                    0.052,
                    0.012,
                ));
                if claw < 0.0 {
                    return mat::BONE;
                }
                let knee = p.distance(vec3(0.0, 0.0, -0.08)) - 0.17;
                let calf = ell(p, vec3(0.0, -0.20, 0.05), vec3(0.15, 0.20, 0.14));
                let d = cap(p, Vec3::ZERO, vec3(0.0, -0.5, 0.0), 0.16, 0.12);
                let d = blend(blend(d, foot, 0.06), knee.min(calf), 0.04);
                let bone = cap(p, vec3(0.0, 0.1, 0.0), vec3(0.0, -0.55, 0.0), 0.065, 0.065);
                layers(p, d, p.z < -0.02 && p.y > -0.38, bone, seed)
            }
        }
    })
}
