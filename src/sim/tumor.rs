//! Ciò che cresce addosso agli scorticati: masse, e dentro le masse pezzi di corpo finiti nel posto sbagliato (bocche,
//! occhi, denti, branchie), come nei teratomi veri. E gli organi con cui qualcuno di loro spara.
use super::model::{add, blend, both, cap, ell};
use super::skinned::{Shape, h, rough, worn};
use super::voxel::{Grid, mat};
use bevy::math::{Quat, Vec3, vec3};

/// Una massa di lobi fusi insieme. `skin`: quanto è coperta di pelle tesa invece che di muscolo, da 0 a 1.
pub(super) struct Mass {
    pub at: Vec3,
    pub r: f32,
    pub skin: f32,
    lobes: Vec<(Vec3, f32)>,
}
impl Mass {
    pub fn new(at: Vec3, r: f32, skin: f32, seed: i32) -> Mass {
        let lobe = |k: i32| {
            let k = seed * 13 + k;
            let d = vec3(h(k, 61), h(k, 62), h(k, 63)).normalize_or(Vec3::Y);
            (at + d * r * (0.62 + 0.3 * h(k, 64)), r * (0.46 + 0.34 * h(k, 65)))
        };
        Mass { at, r, skin, lobes: (0..6).map(lobe).collect() }
    }
    /// Fin dove arriva di sicuro.
    pub fn reach(&self) -> f32 {
        self.r * 1.42
    }
    pub fn shape(&self, p: Vec3) -> Shape {
        let far = p.distance(self.at);
        if far > self.reach() + 0.10 {
            return (mat::AIR, far - self.reach());
        }
        let mut d = far - self.r * 0.80;
        for (c, r) in &self.lobes {
            d = blend(d, p.distance(*c) - r, self.r * 0.20);
        }
        if d > 0.06 {
            return (mat::AIR, d - 0.02);
        }
        // noduli grossi e piccoli, e vene che ci corrono sopra
        let d = d - 0.034 * rough(p * 8.5, 71).max(-0.1) - 0.018 * rough(p * 19.0, 72);
        let vein = 1.0 - rough(p * 6.5, 73).abs() * 16.0;
        if d >= 0.0 {
            return (mat::AIR, d - 0.007 * vein.max(0.0));
        }
        let m = if vein > 0.25 {
            mat::SINEW
        } else if rough(p * 4.2, 74) + 0.5 < self.skin {
            mat::TUMOR
        } else {
            mat::MUSCLE
        };
        (if d < -0.07 { mat::FLESH } else { m }, d - 0.007 * vein.max(0.0))
    }
}

/// Pezzi di corpo fuori posto.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    /// Labbra, denti, e a volte una lingua che pende.
    Mouth { long: f32, open: f32, tongue: bool },
    /// Un grappolo di bulbi sotto palpebre gonfie.
    Eyes,
    /// Denti cresciuti da tutte le parti.
    Teeth,
    /// Fessure che respirano.
    Gills,
    /// Bolle tese, una addosso all'altra.
    Boils,
    /// Buchi col bordo gonfio, che vanno dentro.
    Pits,
    /// Una crosta secca, spaccata a scaglie.
    Crust,
}
/// Un tratto di vena o di tendine che corre sulla superficie, o tirato fra due punti.
#[derive(Clone, Copy)]
pub(super) struct Cord {
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
    /// Teso per aria: sempre tendine.
    pub taut: bool,
}
impl Cord {
    pub fn on(&self, o: Shape, p: Vec3) -> Shape {
        let d = cap(p, self.a, self.b, self.ra, self.rb);
        if d > o.1 + 0.03 && d > 0.0 {
            return o;
        }
        // sulla pelle è un vaso scuro, sul muscolo un tendine chiaro; l'osso le copre
        let m = match o.0 {
            _ if self.taut => mat::SINEW,
            mat::TUMOR | mat::FLESH => mat::FLESH,
            _ => mat::SINEW,
        };
        (if d < 0.0 && o.0 != mat::MAW { m } else { o.0 }, blend(o.1, d, 0.012))
    }
}
/// Dove sta un pezzo: un punto della superficie, la direzione che guarda (`w`) e quella in cui è lungo (`u`).
pub(super) struct Mark {
    pub what: What,
    pub at: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub w: Vec3,
    pub seed: i32,
}
impl Mark {
    pub fn new(what: What, at: Vec3, out: Vec3, along: Vec3, seed: i32) -> Mark {
        let w = out.normalize_or(Vec3::Y);
        let u = (along - w * along.dot(w)).normalize_or(w.any_orthonormal_vector());
        Mark { what, at, u, v: w.cross(u), w, seed }
    }
    pub fn reach(&self) -> f32 {
        match self.what {
            What::Mouth { long, .. } => long + 0.13,
            _ => 0.24,
        }
    }
    pub fn on(&self, o: Shape, p: Vec3) -> Shape {
        let q = p - self.at;
        if q.length_squared() > self.reach() * self.reach() {
            return o;
        }
        let q = vec3(q.dot(self.u), q.dot(self.v), q.dot(self.w));
        match self.what {
            What::Mouth { long, open, tongue } => mouth(o, q, long, open, tongue, self.seed),
            What::Eyes => eyes(o, q, self.seed),
            What::Teeth => teeth(o, q, self.seed),
            What::Gills => gills(o, q),
            What::Boils => boils(o, q, self.seed),
            What::Pits => pits(o, q, self.seed),
            What::Crust => crust(o, q, self.seed),
        }
    }
}

/// Scava: dove il taglio passa, la parete è di `m`.
fn hollow(o: Shape, cave: f32, m: u8) -> Shape {
    let d = both(o.1, -cave);
    (if d >= 0.0 { o.0 } else if cave < 0.045 && o.0 != mat::BONE { m } else { o.0 }, d)
}

/// Una bocca lunga `2 * l`: x lungo le labbra, y da un labbro all'altro, z verso fuori.
fn mouth(mut o: Shape, q: Vec3, l: f32, open: f32, tongue: bool, seed: i32) -> Shape {
    let gap = |x: f32| open * (1.0 - (x / l).powi(2)).max(0.0) * (1.0 + 0.35 * h(seed, 81) * x / l);
    let x = q.x.clamp(-l, l);
    let past = (q.x - x).abs();
    // labbra: un cordone gonfio attorno al taglio, spaccato qua e là
    let y = q.y.abs() - gap(x);
    let fat = 0.044 - 0.014 * (x / l).powi(2) + 0.012 * rough(q * vec3(30.0, 8.0, 8.0), 82);
    let lip = vec3(past, y - 0.012, (q.z - 0.012) * 0.85).length() - fat;
    let was = o.1;
    o = (if lip < 0.0 && lip < was { mat::TUMOR } else { o.0 }, blend(was, lip, 0.03));
    let cave = y.max(past - 0.004).max(-(q.z + 0.125 * (1.0 - 0.6 * (x / l).powi(2)))) + 0.006;
    o = hollow(o, cave, mat::MAW);
    // denti, mai due uguali; qualcuno manca
    let n = (l / 0.036) as i32;
    for s in [-1.0f32, 1.0] {
        if (q.y * s) < -open - 0.02 {
            continue;
        }
        let near = (q.x / 0.036).round() as i32;
        for k in (near - 1).max(-n)..=(near + 1).min(n) {
            let j = k * 2 + (s > 0.0) as i32 + seed * 31;
            if h(j, 83) > 0.38 {
                continue;
            }
            let x = k as f32 * 0.036 + 0.012 * h(j, 84);
            let g = gap(x);
            let long = (g * (0.9 + 0.9 * h(j, 85)) + 0.030).max(0.030);
            let from = vec3(x, s * (g + 0.012), -0.012);
            let to = vec3(x + 0.03 * h(j, 86), s * (g - long), 0.018 + 0.03 * h(j, 87));
            o = add(o, mat::BONE, cap(q, from, to, 0.019, 0.006) + 0.4 * worn(q));
        }
    }
    if tongue {
        let (a, b, c) = (vec3(0.0, 0.0, -0.10), vec3(l * 0.25, -open * 0.4, 0.05), vec3(l * 0.4, -open - 0.13, 0.055));
        let d = cap(q, a, b, 0.042, 0.036).min(cap(q, b, c, 0.036, 0.022));
        o = add(o, mat::MUSCLE_Z, d);
    }
    o
}
fn eyes(mut o: Shape, q: Vec3, seed: i32) -> Shape {
    let n = 3 + (seed.rem_euclid(5));
    for k in 0..n {
        let j = seed * 17 + k;
        let a = k as f32 * 2.4;
        let far = if k == 0 { 0.0 } else { 0.055 + 0.018 * k as f32 };
        let r = if k == 0 { 0.066 } else { 0.036 + 0.026 * (h(j, 91) + 0.3).max(0.0) };
        let c = vec3(a.cos() * far, a.sin() * far, 0.012 - far * far * 1.4);
        let d = q - c;
        // la palpebra è un anello gonfio
        let lid = (d.truncate().length() - r * 0.98).hypot(d.z - r * 0.15) - 0.017;
        o = (if lid < 0.0 && lid < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, lid, 0.012));
        let ball = d.length() - r;
        let look = vec3(h(j, 92) * 0.7, h(j, 93) * 0.7, 1.0).normalize();
        let iris = d.normalize_or(Vec3::Z).dot(look);
        if ball < o.1 || ball < 0.0 {
            o = (if ball < 0.0 { if iris > 0.86 { mat::MAW } else { mat::SALT } } else { o.0 }, o.1.min(ball));
        }
    }
    o
}
fn teeth(mut o: Shape, q: Vec3, seed: i32) -> Shape {
    for k in 0..13 {
        let j = seed * 19 + k;
        let a = k as f32 * 2.4;
        let far = 0.038 * (k as f32).sqrt() + 0.01 * h(j, 95);
        let at = vec3(a.cos() * far, a.sin() * far, -0.02 - far * far * 1.4);
        let to = at + vec3(at.x * 1.2 + 0.09 * h(j, 96), at.y * 1.2 + 0.09 * h(j, 97), 0.07 + 0.07 * (h(j, 98) + 0.5));
        let r = 0.018 + 0.012 * (h(j, 99) + 0.5);
        let gum = q.distance(at.lerp(to, 0.22)) - r * 1.45;
        o = (if gum < 0.0 && gum < o.1 { mat::FLESH } else { o.0 }, blend(o.1, gum, 0.014));
        o = add(o, mat::BONE, cap(q, at, to, r, r * 0.35) + 0.4 * worn(q));
    }
    o
}
fn boils(mut o: Shape, q: Vec3, seed: i32) -> Shape {
    for k in 0..11 {
        let j = seed * 23 + k;
        let a = k as f32 * 2.4 + h(j, 101);
        let far = 0.050 * (k as f32).sqrt();
        let r = 0.026 + 0.034 * (h(j, 102) + 0.5) * (1.0 - far * 2.5);
        let d = q.distance(vec3(a.cos() * far, a.sin() * far, 0.004 - far * far * 1.4)) - r;
        o = (if d < 0.0 && d < o.1 { if h(j, 103) > 0.12 { mat::FLESH } else { mat::TUMOR } } else { o.0 }, blend(o.1, d, 0.008));
    }
    o
}
fn pits(mut o: Shape, q: Vec3, seed: i32) -> Shape {
    for k in 0..5 {
        let j = seed * 29 + k;
        let a = k as f32 * 2.4 + h(j, 105);
        let far = if k == 0 { 0.0 } else { 0.105 + 0.025 * h(j, 106) };
        let r = 0.026 + 0.022 * (h(j, 107) + 0.5) + if k == 0 { 0.016 } else { 0.0 };
        let c = q - vec3(a.cos() * far, a.sin() * far, -far * far * 1.4);
        let l = c.truncate().length();
        let lip = (l - r - 0.012).hypot(c.z - 0.004) - 0.020;
        o = (if lip < 0.0 && lip < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, lip, 0.016));
        o = hollow(o, (l - r).max(-c.z - 0.10), mat::MAW);
    }
    o
}
fn crust(o: Shape, q: Vec3, seed: i32) -> Shape {
    // scaglie d'osso cresciute male: spesse in mezzo, rotte sull'orlo
    let s = q * 15.0 + seed as f32;
    let far = q.truncate().length() + 0.06 * rough(q * 9.0 + seed as f32, 108);
    let thick = 0.030 * (1.0 - (far / 0.17).powi(2));
    let split = (0.13 - rough(s * 0.55, 109).abs() * 1.1).max(0.0) * 0.28;
    let d = o.1 - thick + split + 0.012 * rough(s, 110);
    if thick <= 0.0 || d > o.1 { o } else { (if d < 0.0 && o.1 > -0.02 && split < 0.012 { mat::BONE } else if d < 0.0 && o.0 == mat::AIR { mat::FLESH } else { o.0 }, d) }
}
fn gills(mut o: Shape, q: Vec3) -> Shape {
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.072;
        let l = 0.125 - 0.02 * (k as f32 - 1.5).abs();
        let y = q.y.clamp(-l, l);
        let wide = 0.017 * (1.0 - (y / l).powi(2));
        let bow = x + 0.03 * (1.0 - (y / l).powi(2));
        let side = (q.x - bow).abs();
        let flap = vec3((side - wide - 0.014).abs(), q.y - y, q.z - 0.008).length() - 0.019;
        o = (if flap < 0.0 && flap < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, flap, 0.02));
        o = hollow(o, vec3((side - wide).max(0.0), q.y - y, (-(q.z + 0.07)).max(0.0)).length() - 0.006, mat::MAW);
    }
    o
}

// ---------------------------------------------------------------------- armi

/// Che cosa sputa.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ammo {
    /// Un dente.
    Tooth,
    Acid,
    /// Muco che incolla le gambe.
    Mucus,
}
impl Ammo {
    pub const ALL: [Ammo; 3] = [Ammo::Tooth, Ammo::Acid, Ammo::Mucus];
    pub fn mat(self) -> u8 {
        match self {
            Ammo::Tooth => mat::BONE,
            Ammo::Acid => mat::BILE,
            Ammo::Mucus => mat::PHLEGM,
        }
    }
}
/// Con che organo.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Way {
    /// Un collo in più, col gozzo: la mascella si spalanca e sputa dritto.
    Gullet,
    /// Uno sfintere sulla schiena: la ghiandola si gonfia, si strizza, e il colpo cade dall'alto.
    Mortar,
    /// Un braccio cresciuto sulla schiena, con in cima una mano che stringe il colpo: lo scaglia come una frusta.
    Sling,
}
impl Way {
    pub const ALL: [Way; 3] = [Way::Gullet, Way::Mortar, Way::Sling];
}
/// L'organo montato su un corpo. La parte che si muove è un pezzo a sé: se si stacca, non spara più.
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub way: Way,
    pub ammo: Ammo,
    /// Dove è attaccata la parte che si muove, nel corpo, e da dove esce il colpo.
    pub(super) at: Vec3,
    pub(super) muzzle: Vec3,
    /// Com'è girato l'organo: y lungo l'organo, z dietro.
    pub(super) set: Quat,
}
/// Lunghezza del braccio che scaglia.
const ARM: f32 = 0.74;
impl Gun {
    /// Come sta la parte mobile rispetto al corpo, con `gape` da 0 (a riposo) a 1 (il colpo parte).
    pub(super) fn pose(&self, gape: f32) -> (Vec3, Quat) {
        match self.way {
            Way::Gullet => (self.at, self.set * Quat::from_rotation_x(-0.75 * gape)),
            Way::Mortar => (self.at + self.set * Vec3::Y * 0.10 * gape, self.set),
            Way::Sling => (self.at, self.set * Quat::from_rotation_x(1.15 - 1.75 * gape)),
        }
    }
    /// L'organo fermo, fuso nel corpo. Coordinate del progetto.
    pub(super) fn base(&self, o: Shape, p: Vec3) -> Shape {
        let q = self.set.inverse() * (p - self.at);
        match self.way {
            // z è dietro: la bocca guarda verso -z
            Way::Gullet => {
                if q.length() > 0.62 {
                    return o;
                }
                // il collo scende sempre nella schiena, comunque sia girata la bocca
                let root = self.set.inverse() * vec3(0.0, -0.34, 0.26);
                let neck = cap(q, root, vec3(0.0, 0.02, 0.05), 0.17, 0.135) - 0.012 * (q.y * 40.0).sin();
                let head = ell(q, vec3(0.0, 0.055, -0.07), vec3(0.165, 0.125, 0.25));
                let d = blend(neck, head, 0.06) - 0.025 * rough(q * 9.0, 71);
                let mut o = (if d < 0.0 && d < o.1 { if rough(q * 4.0, 74) > -0.05 { mat::TUMOR } else { mat::MUSCLE_Z } } else { o.0 }, blend(o.1, d, 0.05));
                // il palato: sotto e davanti è vuoto
                let cave = ell(q, vec3(0.0, -0.045, -0.16), vec3(0.125, 0.105, 0.23));
                o = hollow(o, cave, mat::MAW);
                arc(o, q, 1.0)
            }
            Way::Mortar => {
                if vec3(q.x, (q.y - 0.12).abs() - 0.3, q.z).length() > 0.45 {
                    return o;
                }
                let t = ((q.y + 0.10) / 0.52).clamp(0.0, 1.0);
                let r = 0.185 - 0.09 * (t * std::f32::consts::PI * 0.85).sin() + 0.035 * t;
                let round = vec3(q.x, 0.0, q.z);
                // anelli di muscolo, uno sull'altro
                let ring = 0.014 * (q.y * 62.0).sin();
                let tube = (round.length() - r + ring).max(q.y - 0.42).max(-q.y - 0.14);
                let lip = (round.length() - 0.115).hypot(q.y - 0.41) - 0.052 - 0.012 * (q.x.atan2(q.z) * 7.0).sin();
                let mut o = (if tube < 0.0 && tube < o.1 { mat::MUSCLE } else { o.0 }, blend(o.1, tube, 0.05));
                o = (if lip < 0.0 && lip < o.1 { mat::TUMOR } else { o.0 }, blend(o.1, lip, 0.02));
                o = hollow(o, (round.length() - 0.072).max(0.10 - q.y), mat::MAW);
                for k in 0..8 {
                    let a = k as f32 * 0.785 + 0.2 * h(k, 41);
                    let (s, c) = a.sin_cos();
                    let l = 0.10 + 0.05 * h(k, 42);
                    o = add(o, mat::BONE, cap(q, vec3(s * 0.115, 0.40, c * 0.115), vec3(s * 0.085, 0.42 + l, c * 0.085), 0.020, 0.006));
                }
                o
            }
            Way::Sling => {
                // la spalla: un nodo di muscolo con dentro una testa d'osso
                let d = ell(q, vec3(0.0, -0.05, 0.02), vec3(0.17, 0.15, 0.19)) - 0.02 * rough(q * 10.0, 71);
                (if d < 0.0 && d < o.1 { mat::MUSCLE_Z } else { o.0 }, blend(o.1, d, 0.05))
            }
        }
    }
    /// La parte che si muove, attorno al suo perno.
    pub(super) fn moving(way: Way, ammo: Ammo) -> (Vec3, Vec3, fn(Vec3, Ammo) -> Shape) {
        let _ = ammo;
        match way {
            Way::Gullet => (vec3(-0.24, -0.42, -0.42), vec3(0.24, 0.12, 0.20), jaw),
            Way::Mortar => (vec3(-0.30, -0.24, -0.02), vec3(0.30, 0.26, 0.46), gland),
            Way::Sling => (vec3(-0.20, -0.12, -0.22), vec3(0.20, ARM + 0.24, 0.22), whip),
        }
    }
    /// Da dove parte il colpo quando la frusta è a mezz'aria, o la bocca è spalancata.
    pub(super) fn tip(&self) -> Vec3 {
        match self.way {
            Way::Sling => {
                let (at, q) = self.pose(0.75);
                at + q * Vec3::Y * (ARM + 0.06)
            }
            _ => self.muzzle,
        }
    }
}
/// Denti ad arco: sopra (`s` = 1) o sotto (-1).
fn arc(mut o: Shape, q: Vec3, s: f32) -> Shape {
    for k in -4i32..=4 {
        let a = k as f32 * 0.36;
        let (x, z) = (a.sin() * 0.135, -0.09 - a.cos() * 0.185);
        let l = 0.075 + 0.05 * h(k + 9 * s as i32, 44) + if k.abs() == 2 { 0.05 } else { 0.0 };
        let from = vec3(x, 0.035 * s, z);
        o = add(o, mat::BONE, cap(q, from, from - vec3(0.02 * h(k, 45), l * s, 0.02), 0.021, 0.006) + 0.4 * worn(q));
    }
    o
}
/// Una sacca piena di ciò che spara: lucida, coi vasi sopra. Per i denti è una gengiva che ne è piena.
fn sac(o: Shape, q: Vec3, c: Vec3, r: Vec3, ammo: Ammo) -> Shape {
    let d = ell(q, c, r) - 0.020 * rough(q * 11.0, 46);
    let strap = 1.0 - rough(q * 7.0, 47).abs() * 14.0;
    let m = if ammo == Ammo::Tooth { mat::TUMOR } else if strap > 0.3 { mat::SINEW } else { ammo.mat() };
    let mut o = (if d < 0.0 && d < o.1 { m } else { o.0 }, blend(o.1, d - 0.006 * strap.max(0.0), 0.02));
    if ammo == Ammo::Tooth {
        for k in 0..16 {
            let d = vec3(h(k, 48), h(k, 49), h(k, 50)).normalize_or(Vec3::Y);
            let at = c + d * r * 0.92;
            o = add(o, mat::BONE, cap(q, at, at + d * 0.055, 0.022, 0.007));
        }
    }
    o
}
fn jaw(q: Vec3, ammo: Ammo) -> Shape {
    // un cucchiaio di carne coi denti, e il gozzo che gli pende sotto
    let bowl = ell(q, vec3(0.0, -0.06, -0.09), vec3(0.155, 0.095, 0.24)) - 0.015 * rough(q * 12.0, 51);
    let mut o = (if bowl < 0.0 { mat::TUMOR } else { mat::AIR }, bowl);
    o = hollow(o, ell(q, vec3(0.0, 0.035, -0.12), vec3(0.105, 0.105, 0.20)), mat::MAW);
    o = add(o, mat::MUSCLE_Z, cap(q, vec3(q.x.signum() * 0.10, 0.0, 0.05), vec3(q.x.signum() * 0.11, -0.05, -0.06), 0.045, 0.040));
    o = sac(o, q, vec3(0.0, -0.21, 0.0), vec3(0.155, 0.165, 0.165), ammo);
    arc(o, q, -1.0)
}
fn gland(q: Vec3, ammo: Ammo) -> Shape {
    // sta dietro la canna, legata da due fasce che la strizzano
    let o = sac((mat::AIR, 1.0), q, vec3(0.0, 0.0, 0.24), vec3(0.235, 0.20, 0.185), ammo);
    let band = |y: f32| {
        let a = vec3(q.x / 0.255, 0.0, (q.z - 0.22) / 0.215);
        let r = (a.length() - 1.0) * 0.21;
        r.hypot((q.y - y - 0.05 * q.x.abs()) * 0.8) - 0.034
    };
    let d = band(0.06).min(band(-0.08)).max(-q.z + 0.02);
    add(o, mat::MUSCLE, d)
}
fn whip(q: Vec3, ammo: Ammo) -> Shape {
    // un omero troppo lungo, il gomito, e dita d'osso che stringono il colpo
    let bend = 0.07 * (q.y / ARM * std::f32::consts::PI).sin();
    let p = q - Vec3::Z * bend;
    let t = (p.y / ARM).clamp(0.0, 1.0);
    let r = 0.105 * (1.0 - 0.45 * t) + 0.022 * (t * 9.4).sin().abs();
    let arm = cap(p, Vec3::ZERO, Vec3::Y * ARM, 0.0, 0.0) - r + 0.010 * (p.x.atan2(p.z) * 5.0 + p.y * 9.0).sin();
    let mut o = (if arm < 0.0 { mat::MUSCLE } else { mat::AIR }, arm);
    o = add(o, mat::SINEW, cap(p, vec3(0.0, 0.0, 0.09), vec3(0.0, ARM, 0.055), 0.020, 0.018));
    let c = Vec3::Y * (ARM + 0.08);
    o = sac(o, q, c, Vec3::splat(0.105), ammo);
    for k in 0..5 {
        let a = k as f32 * 1.256;
        let (s, z) = a.sin_cos();
        let (from, mid) = (Vec3::Y * (ARM - 0.04) + vec3(s, 0.0, z) * 0.05, c + vec3(s, -0.1, z) * 0.150);
        let to = c + vec3(s * 0.075, 0.150, z * 0.075);
        o = add(o, mat::BONE, cap(q, from, mid, 0.027, 0.022).min(cap(q, mid, to, 0.022, 0.007)) + 0.4 * worn(q));
    }
    o
}
/// Gli stampi delle parti mobili: nove in tutto, gli stessi per ogni razza.
pub(super) fn part(way: Way, ammo: Ammo, vox: f32, fine: i32) -> Grid {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Grid>; 9] = [const { OnceLock::new() }; 9];
    ALL[way as usize * 3 + ammo as usize]
        .get_or_init(|| {
            let (lo, hi, f) = Gun::moving(way, ammo);
            let mut g = Grid::sculpt_fine(lo, hi, vox, fine, |p| {
                let o = f(p, ammo);
                if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
            });
            g.tidy();
            g
        })
        .clone()
}
