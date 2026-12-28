//! Le razze dello scorticato: corpi generati a caso da una base comune.
//!
//! La base è sempre la stessa: un tronco di muscolo vivo appeso a una spina dorsale scoperta, senza testa né bocca, che
//! cammina sulle proprie ossa. A caso sono la curva della schiena, quante zampe, dove escono e quanto sono lunghe, cosa
//! gli è cresciuto addosso e dove ha placche d'osso. Vita, velocità, colpi e modo di agire sono quelli di `flayed.rs`,
//! uguali per tutti: le placche contano solo perché sono d'osso (`matter.rs`), dove stanno.
//!
//! Le ossa delle zampe vengono da pochi stampi comuni (`bone`): così cento nemici diversi restano pochi disegni.
use super::carnal::over;
use super::flayed::{Kind, Limb, SIZE};
use super::model::{self, add, blend, both, cap, ell, tube};
use super::tumor::{self, Ammo, Cord, Gun, Mark, Mass, Way, What};
use super::skinned::{self, Muscle, Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use bevy::math::{Mat3, Quat, Vec3, vec3};
use std::f32::consts::PI;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

const VOX: f32 = model::VOX * SIZE;
/// Punti della superficie per lato di cubetto.
const FINE: i32 = 3;
/// Quante razze ha ogni nido.
pub const LITTER: usize = 5;

struct Dice(u32, i32);
impl Dice {
    /// Da 0 a 1.
    fn f(&mut self) -> f32 {
        self.1 += 1;
        super::voxel::hash3(bevy::math::IVec3::new(self.1, 17, 3), self.0)
    }
    fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn yes(&mut self, p: f32) -> bool {
        self.f() < p
    }
    fn side(&mut self) -> f32 {
        if self.yes(0.5) { 1.0 } else { -1.0 }
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n - 1)
    }
}

// ---------------------------------------------------------------------- schiena

/// Gli estremi fra cui sta ogni schiena, dal collo alla coda: quota da terra e posto lungo il corpo.
const BACKS: [[(f32, f32); 5]; LITTER] = [
    // un arco alto
    [(0.76, -0.74), (1.02, -0.44), (1.14, -0.02), (1.00, 0.40), (0.66, 0.78)],
    // tesa fra zampe lunghissime, e cede in mezzo
    [(1.38, -0.62), (1.20, -0.32), (1.13, 0.00), (1.17, 0.30), (1.30, 0.58)],
    // spalle alte, e il resto si trascina
    [(0.74, -0.46), (0.80, -0.12), (0.70, 0.30), (0.45, 0.74), (0.18, 1.12)],
    // spezzata e piegata all'insù
    [(0.52, -0.58), (0.92, -0.36), (1.42, 0.00), (0.92, 0.36), (0.50, 0.58)],
    // il davanti a terra e il didietro per aria
    [(0.42, -0.70), (0.50, -0.38), (0.68, -0.02), (1.00, 0.32), (1.40, 0.50)],
];

/// La curva della schiena, già divisa in tratti dritti.
struct Back {
    at: Vec<Vec3>,
}
const CUTS: usize = 20;
impl Back {
    fn new(p: [Vec3; 5]) -> Back {
        let get = |k: i32| p[k.clamp(0, 4) as usize];
        let at = (0..=CUTS).map(|i| {
            let t = i as f32 / CUTS as f32 * 4.0;
            let k = (t as i32).min(3);
            let u = t - k as f32;
            let (a, b, c, d) = (get(k - 1), get(k), get(k + 1), get(k + 2));
            0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u)
        });
        Back { at: at.collect() }
    }
    fn at(&self, t: f32) -> Vec3 {
        let x = t.clamp(0.0, 1.0) * CUTS as f32;
        let k = (x as usize).min(CUTS - 1);
        self.at[k].lerp(self.at[k + 1], x - k as f32)
    }
    /// Verso la coda.
    fn run(&self, t: f32) -> Vec3 {
        (self.at(t + 0.06) - self.at(t - 0.06)).normalize_or(Vec3::Z)
    }
    /// Via dal corpo: dove escono gli spuntoni.
    fn up(&self, t: f32) -> Vec3 {
        let d = self.run(t);
        vec3(0.0, d.z, -d.y)
    }
    /// A che punto della schiena è più vicino `p`.
    fn near(&self, p: Vec3, cuts: std::ops::Range<usize>) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for k in cuts {
            let (a, e) = (self.at[k], self.at[k + 1] - self.at[k]);
            let u = ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
            let d = p.distance_squared(a + e * u);
            if d < best.0 {
                best = (d, (k as f32 + u) / CUTS as f32);
            }
        }
        best.1
    }
}

// ---------------------------------------------------------------------- progetto

/// Un pezzo d'osso cresciuto dove capita.
struct Spur {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    r: f32,
}
/// Una placca: a che punto della schiena, girata di quanto attorno al tronco, quanto è lunga e quanto abbraccia.
struct Shield {
    t: f32,
    turn: f32,
    long: f32,
    wide: f32,
    seed: u32,
}
struct Plan {
    seed: i32,
    back: Back,
    /// Grossezza del tronco, dov'è più grosso e quanto si assottiglia.
    fat: f32,
    bulge: f32,
    thin: f32,
    thews: Vec<Muscle>,
    joints: Vec<(Vec3, Vec<Muscle>)>,
    spurs: Vec<Spur>,
    /// Quanto sono lunghi gli spuntoni, e dove di più.
    spikes: (f32, f32),
    shields: Vec<Shield>,
    /// Tendini e brandelli che pendono.
    rags: Vec<(Vec3, Vec3, u8)>,
    /// Bitorzoli di muscolo.
    lumps: Vec<(Vec3, Vec3)>,
    /// Le masse, e i pezzi di corpo cresciuti dove capita: questi si posano solo a forma finita.
    masses: Vec<Mass>,
    marks: Vec<Mark>,
    cords: Vec<Cord>,
    gun: Option<Gun>,
}
impl Plan {
    /// Quanto è grosso il tronco lungo la schiena.
    fn girth(&self, t: f32) -> f32 {
        let k = (t - self.bulge) / if t < self.bulge { 0.55 } else { 0.75 };
        self.fat * (1.0 - self.thin * k * k).max(0.30) * (1.0 - (2.0 * t - 1.0).abs().powi(8) * 0.35)
    }
    /// L'asse della carne: sotto la schiena, che le sta sopra come una cresta.
    fn core(&self, t: f32) -> Vec3 {
        self.back.at(t) - self.back.up(t) * self.girth(t) * 0.92
    }
}

fn plan(seed: u32, base: usize, gun: Option<(Way, Ammo)>) -> (Plan, [Limb; 6], [Mold; 6]) {
    let d = &mut Dice(seed.wrapping_mul(0x9e37_79b9) ^ 0x51ab, 0);
    // un po' di un'altra schiena, e i punti spostati: due con la stessa base non si somigliano
    let other = (base + 1 + d.pick(LITTER - 1)) % LITTER;
    let (mix, long, high) = (0.38 * d.f() * d.f().sqrt(), d.of(0.84, 1.14), d.of(0.90, 1.10));
    let pts = std::array::from_fn(|k| {
        let ((ya, za), (yb, zb)) = (BACKS[base][k], BACKS[other][k]);
        let y = (ya + (yb - ya) * mix) * high + 0.07 * (d.f() - 0.5);
        vec3(0.0, y.max(0.17), (za + (zb - za) * mix) * long + 0.06 * (d.f() - 0.5))
    });
    let mut p = Plan {
        seed: (seed % 100_000) as i32,
        back: Back::new(pts),
        fat: d.of(0.180, 0.245) / long.sqrt(),
        bulge: d.of(0.15, 0.75),
        thin: d.of(0.15, 0.65),
        thews: vec![],
        joints: vec![],
        spurs: vec![],
        spikes: (if d.yes(0.5) { 0.05 } else { d.of(0.10, 0.24) }, d.f()),
        shields: vec![],
        rags: vec![],
        lumps: vec![],
        masses: vec![],
        marks: vec![],
        cords: vec![],
        gun: None,
    };
    p.gun = gun.map(|(way, ammo)| mount(&p.back, way, ammo, d));
    // muscoli lunghi in tre file, ognuno accavallato al successivo
    for k in 0..4 {
        let (a, b) = (0.23 * k as f32 - 0.01, 0.23 * k as f32 + 0.33);
        let r = p.girth((a + b) * 0.5);
        let on = |t: f32, x: f32, y: f32| p.core(t) + p.back.up(t) * y * p.girth(t) + Vec3::X * x * p.girth(t);
        let n = p.back.up((a + b) * 0.5);
        let list = [
            muscle(on(a, 0.40, 0.72), on(b, 0.44, 0.66), n, r * 0.52, 1.3, 6.0),
            muscle(on(a + 0.05, 0.92, 0.18), on(b + 0.03, 0.88, 0.06), Vec3::X, r * 0.56, 1.35, 6.0),
            muscle(on(a, 0.80, -0.48), on(b, 0.72, -0.42), vec3(1.0, 0.0, 0.0) - n * 0.6, r * 0.50, 1.35, 6.0),
            muscle(on(a, 0.28, -0.86), on(b, 0.28, -0.80), -n, r * 0.50, 1.35, 5.0),
        ];
        p.thews.extend(list);
    }

    // zampe: davanti le due che colpiscono, poi due o quattro che spingono
    let four = matches!(base, 1 | 2) && d.yes(0.7) || d.yes(0.25);
    let drag = p.back.at(1.0).y < 0.40;
    // ogni tanto una delle due davanti è enorme e l'altra piccola
    let giant = d.yes(if base == 2 { 0.75 } else { 0.22 }).then(|| d.side());
    let thigh = d.of(0.0, 1.0);
    // le zampe stanno sotto il corpo e il ginocchio piega avanti o indietro, come nelle bestie: mai di lato e in alto,
    // se no torna un ragno
    let bend = [d.side(), d.side(), d.side()];
    let spread = d.of(0.4, 1.0);
    // le zampe di dietro non sono per forza pari
    let odd = d.yes(0.45).then(|| (1 + d.pick(2), d.side()));
    let mut limbs = [Limb::NONE; 6];
    let mut molds = [Mold::default(); 6];
    let arms = d.pick(2) == 0;
    let clad = d.of(0.0, 0.8);
    for pair in 0..3 {
        if pair == if drag { 2 } else { 1 } && four {
            continue;
        }
        let t = match pair {
            0 => d.of(0.05, 0.20),
            1 => d.of(0.40, 0.56),
            _ => d.of(0.80, 0.93),
        };
        let toe = match pair {
            0 => vec3(d.of(0.04, 0.24), 0.0, d.of(-0.50, -0.24)),
            1 => vec3(d.of(0.12, 0.34), 0.0, d.of(-0.18, 0.22)),
            _ => vec3(d.of(0.06, 0.28), 0.0, d.of(0.06, 0.40)),
        };
        // lo stesso attacco a destra e a sinistra, ma mai preciso
        for s in [0usize, 1] {
            let k = pair * 2 + s;
            let side = if s == 0 { -1.0 } else { 1.0 };
            if odd == Some((pair, side)) && !(four && drag) {
                continue;
            }
            let big = pair == 0 && giant == Some(side);
            let small = pair == 0 && giant == Some(-side);
            let t = (t + 0.05 * (d.f() - 0.5)).clamp(0.03, 0.96);
            let g = p.girth(t);
            let hip = p.core(t) + p.back.up(t) * g * 0.30 + Vec3::X * side * (g + if big { 0.10 } else { 0.06 });
            let far = if big { 1.7 } else { 1.0 };
            let foot = vec3(hip.x + side * toe.x * spread * if big { 0.4 } else { 1.0 }, 0.0, hip.z + toe.z * far);
            let gap = hip.distance(foot);
            // coscia corta su un osso lungo, o quasi uguali
            let up = if big { 0.80 } else { (gap * (0.26 + 0.24 * thigh)).max(0.27) + 0.04 * d.f() };
            let mold = Mold { blade: pair == 0 && (arms && d.yes(0.6) || big), clad: !small && d.yes(clad * 0.6), thick: big, sick: d.yes(0.65), ..Mold::fit(up, gap) };
            let (up, low) = mold.size();
            // la zampa davanti deve arrivare a chi ha di fronte
            let pole = if big { vec3(side * 0.45, 1.0, -0.3) } else { vec3(side * d.of(0.10, 0.45), 0.15, bend[pair]) };
            limbs[k] = Limb { hip, rest: foot, up, low, beat: ((pair + s) % 2) as f32 * 0.5, pole, on: true };
            molds[k] = mold;
            // il muscolo a ventaglio che la muove
            let m = |a: f32, y: f32, r: f32| {
                let q = (t + a).clamp(0.0, 1.0);
                muscle(p.core(q) + p.back.up(q) * p.girth(q) * y + Vec3::X * side * 0.05, hip + Vec3::X * side * 0.03, Vec3::X * side + p.back.up(t) * y, g * r, 1.2, 6.0)
            };
            let fat = if big { 0.90 } else { 0.70 };
            let fan = vec![m(-0.15, 0.80, fat), m(0.16, 0.80, fat), m(0.02, -0.70, fat), m(0.15, -0.10, fat * 0.9)];
            p.joints.push((hip, fan));
        }
    }

    // il davanti finisce in un troncone: schegge in avanti, o un collo che pende con in fondo una punta
    let (front, ahead) = (p.back.at(0.0), -p.back.run(0.03));
    if d.yes(0.30) && front.y > 0.7 {
        let end = front + ahead * 0.22 - Vec3::Y * d.of(0.40, 0.62);
        p.spurs.push(Spur { a: front, b: front + ahead * 0.52 + Vec3::Y * 0.06, c: end, r: 0.078 });
    } else {
        for k in 0..2 + d.pick(3) {
            let a = k as f32 * 2.4 + d.f();
            let off = vec3(a.cos(), a.sin() * 0.8, 0.0);
            let from = p.core(0.04) + off * p.fat * 0.45;
            let to = from + ahead.lerp(off, 0.35) * d.of(0.16, 0.36);
            p.spurs.push(Spur { a: from, b: from.lerp(to, 0.5) + off * 0.04, c: to, r: 0.046 });
        }
    }

    // escrescenze: due o tre tipi diversi, ognuna dove capita
    let first = d.pick(5);
    for g in 0..1 + d.pick(2) {
        match (first + g * (1 + d.pick(2))) % 5 {
            // costole aperte, tutte e due i fianchi o uno solo
            0 | 1 => {
                let (from, n) = (d.of(0.10, 0.45), 3 + d.pick(4));
                let (l, out) = (d.of(0.30, 0.62), d.of(0.30, 0.62));
                let one = d.yes(0.35).then(|| d.side());
                for k in 0..n {
                    let t = from + 0.085 * k as f32;
                    if t > 0.95 {
                        break;
                    }
                    for s in [-1.0, 1.0] {
                        if one == Some(-s) {
                            continue;
                        }
                        let (a, up, run) = (p.back.at(t), p.back.up(t), p.back.run(t));
                        let l = l * (1.0 - 0.10 * (k as f32 - n as f32 * 0.4).abs()) * d.of(0.85, 1.12);
                        let c = a + vec3(s * out * 0.62, 0.0, 0.0) - up * l + run * l * 0.25;
                        p.spurs.push(Spur { a, b: a + vec3(s * (out + 0.14), 0.0, 0.0) + up * 0.05, c, r: 0.047 });
                    }
                }
            }
            // un ciuffo di corna
            2 => {
                let (t, s) = (d.of(0.10, 0.95), d.side());
                let n = 3 + d.pick(3);
                for k in 0..n {
                    let a = p.core(t) + p.back.up(t) * p.girth(t) * 0.7;
                    let dir = (p.back.up(t) + Vec3::X * s * d.of(-0.2, 1.1) + p.back.run(t) * d.of(-0.7, 0.7)).normalize();
                    let l = d.of(0.26, 0.58) * if k == 0 { 1.25 } else { 1.0 };
                    let bend = vec3(d.f() - 0.5, d.f() - 0.2, d.f() - 0.5) * 0.18;
                    p.spurs.push(Spur { a, b: a + dir * l * 0.55 + bend, c: a + dir * l + bend * 0.4, r: d.of(0.044, 0.068) });
                }
            }
            // ossa lunghe che bucano la schiena sopra le anche, come pali
            3 => {
                let on: Vec<Vec3> = limbs.iter().filter(|l| l.on).map(|l| l.hip).collect();
                let from = d.pick(on.len() / 2) * 2;
                for h in on.iter().skip(from).take(2 + 2 * d.pick(2)) {
                    let l = d.of(0.45, 0.78);
                    let c = *h + vec3(h.x.signum() * 0.06, l, 0.20 * (d.f() - 0.5));
                    p.spurs.push(Spur { a: *h, b: h.lerp(c, 0.5) + Vec3::X * h.x.signum() * 0.05, c, r: 0.072 });
                }
            }
            // un braccino secco, mai cresciuto
            _ => {
                let (t, s) = (d.of(0.15, 0.85), d.side());
                let a = p.core(t) + Vec3::X * s * p.girth(t) * 0.7;
                let elbow = a + vec3(s * d.of(0.20, 0.32), d.of(0.05, 0.28), d.of(-0.15, 0.15));
                let tip = elbow + vec3(s * d.of(-0.05, 0.15), -d.of(0.22, 0.40), d.of(-0.20, 0.10));
                p.spurs.push(Spur { a: elbow, b: a.lerp(elbow, 0.5) + Vec3::Y * 0.04, c: a, r: 0.052 });
                p.spurs.push(Spur { a: elbow, b: elbow.lerp(tip, 0.5) + Vec3::X * s * 0.06, c: tip, r: 0.048 });
            }
        }
    }
    if d.yes(0.45) {
        for _ in 0..4 + d.pick(5) {
            let t = d.of(0.12, 0.90);
            let a = p.core(t) - p.back.up(t) * p.girth(t) * 0.7 + Vec3::X * 0.12 * (d.f() - 0.5);
            let c = a + vec3(0.14 * (d.f() - 0.5), -d.of(0.12, 0.40).min(a.y - 0.15).max(0.05), 0.14 * (d.f() - 0.5));
            p.rags.push((a, c, if d.yes(0.35) { mat::MUSCLE } else { mat::SINEW }));
        }
    }
    for _ in 0..d.pick(4) {
        let (t, a) = (d.of(0.10, 0.90), d.of(-2.2, 2.2));
        let out = p.back.up(t) * a.cos() + Vec3::X * a.sin();
        p.lumps.push((p.core(t) + out * p.girth(t) * 0.85, vec3(d.of(0.07, 0.13), d.of(0.07, 0.12), d.of(0.08, 0.16))));
    }
    // le masse: una grande e fuori posto, le altre dove trovano da crescere, quasi tutte dallo stesso lato
    let (sick, skin) = (d.side(), d.of(0.30, 0.95));
    for k in 0..4 + d.pick(4) {
        let t = d.of(0.10, 0.92);
        let side = if d.yes(0.75) { sick } else { -sick };
        let a = side * d.of(0.2, 2.3);
        let r = if k == 0 { d.of(0.30, 0.42) } else { d.of(0.14, 0.27) };
        let out = p.back.up(t) * a.cos() + Vec3::X * a.sin();
        let mut at = p.core(t) + out * p.girth(t) * 0.92;
        at.y = at.y.max(r * 1.3 + 0.16);
        let far = vec3(1.08, 2.5, 1.66) - Vec3::splat(r * 1.35);
        at = at.clamp(-far, far);
        // davanti alla canna di chi spara non cresce niente
        if p.gun.is_some_and(|g| at.distance(g.at) < r + 0.34 || cap(at, g.at, g.muzzle + (g.muzzle - g.at), 0.0, 0.0) < r + 0.14) {
            continue;
        }
        p.masses.push(Mass::new(at, r, skin, p.seed + k as i32));
    }
    if let Some(g) = p.gun {
        let free = |v: Vec3| cap(v, g.at, g.muzzle + (g.muzzle - g.at) * 0.8, 0.0, 0.0) > 0.27;
        p.spurs.retain(|s| free(s.b) && free(s.c));
    }
    // placche: da nessuna a tre
    for k in 0..[0, 1, 1, 2, 2, 3][d.pick(6)] {
        let shield = Shield { t: d.of(0.12, 0.88), turn: d.of(-1.5, 1.5), long: d.of(0.15, 0.30), wide: d.of(0.55, 1.05), seed: seed ^ k as u32 };
        // due sulla stessa carne si fonderebbero
        let near = |o: &Shield| (o.t - shield.t).abs() < o.long + shield.long && (o.turn - shield.turn).abs() < o.wide + shield.wide;
        let gun = p.gun.is_some_and(|g| p.back.at(shield.t).distance(g.at) < shield.long + 0.45 && shield.turn.abs() < shield.wide + 0.4);
        if !gun && !p.shields.iter().any(near) {
            p.shields.push(shield);
        }
    }
    (p, limbs, molds)
}

/// Dove l'organo per sparare esce dalla schiena.
fn mount(back: &Back, way: Way, ammo: Ammo, d: &mut Dice) -> Gun {
    let high = |from: f32, to: f32| (0..=8).map(|k| from + (to - from) * k as f32 / 8.0).max_by(|a, b| back.at(*a).y.total_cmp(&back.at(*b).y)).unwrap();
    match way {
        Way::Gullet => {
            let t = high(0.06, 0.40);
            let at = back.at(t) + vec3(d.of(-0.08, 0.08), 0.30, -0.22);
            // si apre di traverso, mai come un muso
            let set = Quat::from_rotation_y(d.of(-0.12, 0.12)) * Quat::from_rotation_z(d.side() * d.of(0.95, 1.55)) * Quat::from_rotation_x(0.10);
            Gun { way, ammo, at, muzzle: at + set * vec3(0.0, 0.0, -0.36), set }
        }
        Way::Mortar => {
            let t = high(0.42, 0.72);
            let y = (back.up(t) * 0.8 + Vec3::Y * 0.6 + Vec3::X * d.of(-0.25, 0.25)).normalize();
            let x = y.cross(Vec3::Z).normalize();
            let set = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
            let at = back.at(t) + y * 0.10;
            Gun { way, ammo, at, muzzle: at + y * 0.48, set }
        }
        Way::Sling => {
            let t = high(0.25, 0.60);
            let at = back.at(t) + back.up(t) * 0.05 + Vec3::Y * 0.04;
            Gun { way, ammo, at, muzzle: at + Vec3::Y * 0.8, set: Quat::from_rotation_z(d.of(-0.15, 0.15)) }
        }
    }
}

/// Bocche, occhi, denti e branchie: si posano sulla superficie finita, dove capita ma mai davanti come un muso.
fn scars(w: &Plan, near: &Blocks, seed: u32, rich: bool) -> Vec<Mark> {
    let d = &mut Dice(seed.wrapping_mul(0x85eb_ca6b) ^ 0x33, 0);
    let mut out: Vec<Mark> = vec![];
    // prima bocche, occhi, denti e fessure, che danno il carattere; poi bolle, buchi e croste dove resta posto
    let many = if rich { 3 + d.pick(3) } else { d.pick(2) };
    let first = d.pick(4);
    let (mut more, mut tries) = (None, 0..);
    loop {
        let n: usize = tries.next().unwrap();
        if more.is_none() && (out.len() == many || n >= many * 5) {
            more = Some((n + 18, out.len() + 3));
        }
        if more.is_some_and(|(last, all)| n >= last || out.len() >= all) {
            break;
        }
        // la prima è la più grande, e sta sulla massa più grande; ogni tanto invece si apre un fianco intero
        let what = match if more.is_some() { 4 + (first + out.len()) % 3 } else if out.is_empty() { 0 } else { (first + out.len()) % 4 } {
            0 => What::Mouth { long: if out.is_empty() { d.of(0.20, 0.30) } else { d.of(0.11, 0.17) }, open: d.of(0.045, 0.085), tongue: d.yes(0.5) },
            1 => What::Eyes,
            2 => What::Teeth,
            3 => What::Gills,
            4 => What::Boils,
            5 => What::Pits,
            _ => What::Crust,
        };
        let (from, dir, along) = if !w.masses.is_empty() && (out.is_empty() && n == 0 || d.yes(0.65)) {
            let m = if out.is_empty() { &w.masses[0] } else { &w.masses[d.pick(w.masses.len())] };
            let t = w.back.near(m.at, 0..CUTS);
            let away = (m.at - w.core(t)).normalize_or(Vec3::Y);
            (m.at, away + vec3(d.f() - 0.5, d.of(-0.3, 0.6), d.f() - 0.5) * 0.9, vec3(d.f() - 0.5, d.f() - 0.5, d.f() - 0.5))
        } else {
            let t = d.of(0.18, 0.85);
            let a = d.side() * d.of(0.9, 1.9);
            (w.core(t), w.back.up(t) * a.cos() + Vec3::X * a.sin(), w.back.run(t) + w.back.up(t) * d.of(-0.4, 0.4))
        };
        let dir = dir.normalize_or(Vec3::Y);
        if dir.z < -0.72 || dir.y < -0.6 {
            continue;
        }
        // da dentro verso fuori, fino all'aria aperta
        let (mut l, mut clear) = (0.0, 0);
        while clear < 5 && l < 0.7 {
            l += 0.012;
            let o = body(from + dir * l, w, near);
            clear = if o.1 > 0.0 { clear + 1 } else { 0 };
        }
        let at = from + dir * (l - 0.012 * 5.0);
        let mark = Mark::new(what, at, dir, along, (seed % 9973) as i32 + n as i32);
        let hip = w.joints.iter().any(|j| j.0.distance(at) < mark.reach() * 0.7 + 0.08);
        let gun = w.gun.is_some_and(|g| g.at.distance(at) < mark.reach() + 0.30);
        let plate = body(at - dir * 0.02, w, near).0;
        if l >= 0.7 || hip || gun || matches!(plate, mat::PLATE | mat::BONE) || out.iter().any(|m| m.at.distance(at) < (m.reach() + mark.reach()) * 0.85) {
            continue;
        }
        out.push(mark);
    }
    out
}

/// Vene e tendini: partono dalle masse, seguono la superficie e si dividono, sempre più sottili. E qualche filo teso per
/// aria fra una massa e l'altra, dove la carne si è allontanata.
fn lace(w: &Plan, near: &Blocks, seed: u32) -> Vec<Cord> {
    let d = &mut Dice(seed.wrapping_mul(0x9e37_79b1) ^ 0x71, 0);
    let lean = |p: Vec3| {
        let e = 0.02;
        let f = |v: Vec3| body(p + v, w, near).1 - body(p - v, w, near).1;
        vec3(f(Vec3::X * e), f(Vec3::Y * e), f(Vec3::Z * e)).normalize_or(Vec3::Y)
    };
    // fin sulla superficie, da dove ci si trova; lontano dalla carne non c'è
    let settle = |mut p: Vec3| {
        for _ in 0..4 {
            let o = body(p, w, near).1.clamp(-0.06, 0.06);
            p -= lean(p) * o * 0.9;
        }
        (body(p, w, near).1.abs() < 0.03).then_some(p)
    };
    let mut out = vec![];
    let mut todo: Vec<(Vec3, Vec3, f32, usize)> = vec![];
    for _ in 0..12 + d.pick(5) {
        let m = &w.masses[..];
        let t = d.of(0.12, 0.9);
        let from = if m.is_empty() || d.yes(0.3) { w.core(t) + (w.back.up(t) + Vec3::X * d.side() * d.of(0.3, 1.5)).normalize() * w.girth(t) } else {
            let m = &m[d.pick(m.len())];
            m.at + vec3(d.f() - 0.5, d.f() - 0.2, d.f() - 0.5).normalize_or(Vec3::Y) * m.r
        };
        todo.push((from, vec3(d.f() - 0.5, d.f() - 0.5, d.f() - 0.5), d.of(0.024, 0.034), 6 + d.pick(5)));
    }
    while let Some((p, mut way, mut r, left)) = todo.pop() {
        let Some(mut p) = settle(p) else { continue };
        for k in 0..left {
            let n = lean(p);
            way += vec3(d.f() - 0.5, d.f() - 0.5, d.f() - 0.5) * 1.1;
            way = (way - n * way.dot(n)).normalize_or(n.any_orthonormal_vector());
            let Some(q) = settle(p + way * 0.075) else { break };
            let m = body(q - n * 0.02, w, near).0;
            if q.distance(p) < 0.02 || matches!(m, mat::BONE | mat::PLATE) {
                break;
            }
            let thin = (r * 0.93).max(0.014);
            out.push(Cord { a: p, b: q, ra: r, rb: thin, taut: false });
            if r > 0.018 && k > 0 && d.yes(0.35) && todo.len() < 18 {
                let side = way.cross(n) * d.side();
                todo.push((q, way + side * 1.3, r * 0.72, left - k));
            }
            (p, r) = (q, thin);
        }
    }
    for (i, a) in w.masses.iter().enumerate() {
        for b in &w.masses[i + 1..] {
            let gap = a.at.distance(b.at);
            if gap < (a.r + b.r) * 1.05 || gap > (a.r + b.r) * 2.3 {
                continue;
            }
            for _ in 0..2 + d.pick(3) {
                let spot = |m: &Mass, to: Vec3, d: &mut Dice| m.at + ((to - m.at).normalize() + vec3(d.f() - 0.5, d.f() - 0.1, d.f() - 0.5) * 1.3).normalize() * m.r * 0.9;
                let (p, q) = (spot(a, b.at, d), spot(b, a.at, d));
                out.push(Cord { a: p, b: p.lerp(q, 0.5), ra: 0.034, rb: 0.017, taut: true });
                out.push(Cord { a: p.lerp(q, 0.5), b: q, ra: 0.017, rb: 0.034, taut: true });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------- forma

/// Il corpo diviso a blocchi: ognuno sa quali pezzi gli arrivano vicino, gli altri non si guardano nemmeno.
struct Blocks {
    lo: Vec3,
    dims: bevy::math::IVec3,
    all: Vec<Block>,
}
#[derive(Default)]
struct Block {
    /// Già nella scala di `bundle`.
    thews: Vec<Muscle>,
    fans: Vec<Muscle>,
    spurs: Vec<u16>,
    rags: Vec<u16>,
    masses: Vec<u16>,
    cords: Vec<u16>,
    /// Quali tratti della schiena possono essere i più vicini.
    cuts: std::ops::Range<usize>,
}
const BLOCK: f32 = 0.14;
/// Oltre questa distanza basta sapere che non c'è niente.
const CLEAR: f32 = 0.10;
const GRAIN: f32 = 0.85;
impl Blocks {
    fn new(w: &Plan, lo: Vec3, hi: Vec3) -> Blocks {
        let dims = ((hi - lo) / BLOCK).ceil().as_ivec3();
        let reach = CLEAR + BLOCK * 0.87;
        let small = |m: &Muscle| Muscle { a: m.a / GRAIN, b: m.b / GRAIN, r: m.r / GRAIN, ..*m };
        let all = (0..dims.element_product()).map(|i| {
            let c = bevy::math::IVec3::new(i % dims.x, i / dims.x % dims.y, i / (dims.x * dims.y));
            let p = lo + (c.as_vec3() + 0.5) * BLOCK;
            let q = vec3(p.x.abs(), p.y, p.z);
            let near = |p: Vec3, m: &Muscle| cap(p, m.a, m.b, 0.0, 0.0) < m.r * 1.5 + reach;
            let tri = |a: Vec3, b: Vec3, c: Vec3| (p - p.clamp(a.min(b).min(c), a.max(b).max(c))).length();
            let far = |k: usize| cap(p, w.back.at[k], w.back.at[k + 1], 0.0, 0.0);
            let least = (0..CUTS).map(far).fold(f32::MAX, f32::min) + BLOCK * 1.74;
            let cuts = (0..CUTS).find(|k| far(*k) <= least).unwrap()..(0..CUTS).rfind(|k| far(*k) <= least).unwrap() + 1;
            Block {
                cuts,
                thews: w.thews.iter().filter(|m| near(q, m)).map(small).collect(),
                fans: w.joints.iter().flat_map(|j| &j.1).filter(|m| near(p, m)).map(small).collect(),
                spurs: (0..w.spurs.len()).filter(|k| tri(w.spurs[*k].a, w.spurs[*k].b, w.spurs[*k].c) < w.spurs[*k].r + reach).map(|k| k as u16).collect(),
                masses: (0..w.masses.len()).filter(|k| p.distance(w.masses[*k].at) < w.masses[*k].reach() + reach).map(|k| k as u16).collect(),
                cords: vec![],
                rags: (0..w.rags.len()).filter(|k| tri(w.rags[*k].0, w.rags[*k].1, w.rags[*k].1) < 0.08 + reach).map(|k| k as u16).collect(),
            }
        });
        Blocks { lo, dims, all: all.collect() }
    }
    /// Le vene si posano a corpo finito: qui si dice a ogni zona quali la toccano.
    fn lace(&mut self, cords: &[Cord]) {
        let reach = BLOCK * 0.87 + 0.08;
        for (i, b) in self.all.iter_mut().enumerate() {
            let i = i as i32;
            let c = bevy::math::ivec3(i % self.dims.x, i / self.dims.x % self.dims.y, i / (self.dims.x * self.dims.y));
            let p = self.lo + (c.as_vec3() + 0.5) * BLOCK;
            b.cords = (0..cords.len()).filter(|k| cap(p, cords[*k].a, cords[*k].b, cords[*k].ra, cords[*k].rb) < reach).map(|k| k as u16).collect();
        }
    }
    fn at(&self, p: Vec3) -> &Block {
        let c = ((p - self.lo) / BLOCK).as_ivec3().clamp(bevy::math::IVec3::ZERO, self.dims - 1);
        &self.all[(c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize]
    }
}
fn thew(p: Vec3, list: &[Muscle]) -> Shape {
    if list.is_empty() {
        return (mat::AIR, CLEAR);
    }
    let p = p / GRAIN;
    // prima la forma grezza di tutti, senza fibre; poi quella vera, che costa dieci volte tanto, solo dei più vicini
    let raw = |m: &Muscle| {
        let ax = m.b - m.a;
        let l = ax.length();
        let u = ax / l;
        let t = (p - m.a).dot(u) / l;
        let k = t.clamp(0.0, 1.0);
        let n = (m.n - u * m.n.dot(u)).normalize();
        let arch = (k * PI).sin();
        let q = p - m.a - ax * k - n * arch * m.r * 0.35;
        let r = m.r * (0.20 + 0.80 * arch * (1.12 - 0.24 * k));
        let far = (q.dot(u.cross(n)).hypot(q.dot(n) * m.flat)).hypot((t - k).abs() * l);
        (far - r) / m.flat.sqrt()
    };
    let mut far = [f32::MAX; 40];
    let list = &list[..list.len().min(far.len())];
    list.iter().zip(&mut far).for_each(|(m, d)| *d = raw(m));
    let first = far.iter().copied().fold(f32::MAX, f32::min);
    if first > CLEAR {
        return (mat::AIR, CLEAR);
    }
    let mut keep = [list[0]; 6];
    let mut n = 0;
    for (m, _) in list.iter().zip(&far).filter(|(_, d)| **d < first + 0.035).take(keep.len()) {
        keep[n] = *m;
        n += 1;
    }
    let (m, d) = skinned::bundle(p, &keep[..n]);
    (m, d * GRAIN)
}

/// Un corno troppo lontano per contare: più di `d`, la distanza che c'è già. Il conto vero costa venti volte tanto.
fn spare(p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32, d: f32) -> bool {
    let sag = (b - (a + c) * 0.5).length() * 0.5;
    cap(p, a, c, 0.0, 0.0) - sag - r - 0.02 > d
}

/// Come `horn` di `model.rs`, con metà delle prove: in un corpo ce ne sono decine.
fn quill(p: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> f32 {
    let at = |t: f32| p.distance_squared(a.lerp(b, t).lerp(b.lerp(c, t), t));
    let (mut best, mut t) = (f32::MAX, 0.0);
    for k in 0..=5 {
        let u = k as f32 / 5.0;
        let d = at(u);
        if d < best {
            (best, t) = (d, u);
        }
    }
    let mut step = 0.1;
    for _ in 0..4 {
        for u in [(t - step).max(0.0), (t + step).min(1.0)] {
            let d = at(u);
            if d < best {
                (best, t) = (d, u);
            }
        }
        step *= 0.5;
    }
    let ring = 1.0 - 0.10 * (1.0 - t) * ((t * 9.0).fract() * 2.0 - 1.0).abs().powi(3);
    best.sqrt() - r * (1.0 - t).powf(0.8) * ring - 0.009
}

fn body(p: Vec3, w: &Plan, near: &Blocks) -> Shape {
    let near = near.at(p);
    // graffi e pori sono gli stessi per tutte le ossa in quel punto: si contano una volta, e solo se serve
    let pores = std::cell::OnceCell::new();
    let worn = || *pores.get_or_init(|| skinned::worn(p));
    let t = w.back.near(p, near.cuts.clone());
    let g = w.girth(t);
    let (c, up) = (w.core(t), w.back.up(t));
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = (mat::AIR, CLEAR);
    // il cuore del tronco
    let away = p - c;
    let run = w.back.run(t);
    let (x, y, z) = (away.x, away.dot(up), away.dot(run));
    let rad = x.hypot(y).max(z.abs() * 1.2);
    let marked = w.marks.iter().any(|m| p.distance_squared(m.at) < m.reach() * m.reach());
    if rad < g * 0.92 - 0.09 && !marked {
        return (mat::FLESH, rad - g * 0.92);
    }
    let core = rad - g * 0.92 + 0.02 * rough(p * 9.0, 16);
    o = add(o, mat::FLESH, core);
    o = over(over(o, thew(q, &near.thews)), thew(p, &near.fans));
    for (hip, _) in &w.joints {
        if p.distance(*hip) < 0.20 {
            // il nodo attorno all'anca: è lì che la zampa sta attaccata
            o = add(o, mat::SINEW, p.distance(*hip) - 0.070 - 0.005 * (p.y * 90.0).sin());
        }
    }
    for (c, r) in &w.lumps {
        if p.distance(*c) > r.max_element() + CLEAR {
            continue;
        }
        let q = p - *c;
        let wave = super::flayed::strands(q.y.atan2(q.x) * 1.0, q.z * 5.0, 5.0);
        o = add(o, mat::MUSCLE_Z, ell(p, *c, *r) - 0.007 * wave);
    }
    for &k in &near.masses {
        let n = w.masses[k as usize].shape(p);
        if n.1 < o.1 + 0.07 {
            o = (if n.1 < o.1 && n.1 < 0.0 { n.0 } else { o.0 }, blend(o.1, n.1, 0.07));
        }
    }
    if let Some(gun) = &w.gun {
        o = gun.base(o, p);
    }
    if o.1 < 0.0 && o.0 == mat::AIR {
        // il raccordo fra due masse è pelle
        o.0 = mat::TUMOR;
    }
    for &k in &near.cords {
        o = w.cords[k as usize].on(o, p);
    }
    if marked {
        for m in &w.marks {
            o = m.on(o, p);
        }
    }
    for &k in &near.rags {
        let (a, c, m) = &w.rags[k as usize];
        o = add(o, *m, tube(p, *a, a.lerp(*c, 0.5) + Vec3::X * 0.05 * h(k as i32, 25), *c, 0.028, 0.012).0);
    }
    // placche: gusci staccati dalla carne, retti da due nodi di tendine; tagliati quelli, vengono via intere
    for s in &w.shields {
        let turn = x.atan2(y);
        let (u, v) = ((t - s.t) / s.long, (turn - s.turn) / s.wide);
        if u.abs() > 1.4 || v.abs() > 1.5 || rad > g * 1.05 + 0.20 {
            continue;
        }
        let ragged = 0.16 * rough(p * 8.0, s.seed);
        let rim = (u * u + v.abs().powf(2.6)).sqrt() - 1.0 + ragged;
        // tre scaglie una sull'altra, dalla coda verso il collo
        let step = ((u * 1.5 + 1.5) + 0.10 * v * v).fract();
        let r = g * 1.05 + 0.062 + 0.034 * step - 0.02 * (u * u + v * v);
        let shell = (rad - r).abs() - 0.024 * (1.0 - 0.25 * (u * u + v * v)).max(0.2);
        let edge = rim * (s.wide * r).min(s.long * 1.5) * 0.7;
        let ridge = 0.016 * (1.0 - (v * 5.0).abs()).max(0.0);
        let cut = (0.4 - rough(p * vec3(20.0, 5.0, 7.0), 93).abs() * 8.0).max(0.0) * 0.010;
        o = add(o, mat::PLATE, both(shell - ridge + cut, edge) + worn());
        for a in [-0.45, 0.45] {
            let q = (s.t + a * s.long).clamp(0.02, 0.98);
            let out = w.back.up(q) * s.turn.cos() + Vec3::X * s.turn.sin();
            let from = w.core(q);
            let r = w.girth(q);
            o = add(o, mat::SINEW, cap(p, from + out * r * 0.6, from + out * (r * 1.05 + 0.06), 0.050, 0.040));
        }
    }
    for s in near.spurs.iter().map(|k| &w.spurs[*k as usize]) {
        if spare(p, s.a, s.b, s.c, s.r, o.1) {
            continue;
        }
        o = add(o, mat::BONE, quill(p, s.a, s.b, s.c, s.r) + worn());
    }
    // la spina, una vertebra dopo l'altra
    const N: i32 = 15;
    for k in ((t * (N - 1) as f32) as i32 - 3).max(0)..=((t * (N - 1) as f32) as i32 + 4).min(N - 1) {
        let u = k as f32 / (N - 1) as f32;
        let (c, up, run) = (w.back.at(u), w.back.up(u), w.back.run(u));
        let q = p - c;
        let q = vec3(q.x.abs(), q.dot(up), q.dot(run));
        if q.length_squared() > 0.45 * 0.45 {
            continue;
        }
        let bead = blend(ell(q, Vec3::ZERO, vec3(0.042, 0.040, 0.034)), cap(q, Vec3::ZERO, vec3(0.092, -0.014, 0.020), 0.017, 0.010), 0.016);
        o = add(o, mat::BONE, bead + worn() * 0.6);
        let l = w.spikes.0 * (1.0 - 0.9 * (u - w.spikes.1).abs()) * (1.0 + 0.5 * h(k + w.seed, 4));
        if l > 0.05 {
            let tip = c + up * l + run * l * 0.55 + Vec3::X * 0.25 * h(k + w.seed, 5) * l;
            let mid = c.lerp(tip, 0.5) - run * 0.02;
            let gun = w.gun.is_some_and(|g| cap(tip, g.at, g.muzzle, 0.0, 0.0) < 0.34);
            if !gun && !spare(p, c, mid, tip, 0.044, o.1) {
                o = add(o, mat::BONE, quill(p, c, mid, tip, 0.044) + 0.003 + worn());
            }
        }
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

// ---------------------------------------------------------------------- ossa delle zampe

/// Lunghezze possibili, in centimetri: poche, così gli stampi si dividono fra tutte le razze.
const UPS: [i32; 4] = [28, 42, 56, 80];
const LOWS: [i32; 6] = [55, 75, 95, 115, 135, 160];
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
struct Mold {
    up: i32,
    low: i32,
    blade: bool,
    /// Con una placca sul muscolo.
    clad: bool,
    thick: bool,
    /// Con una massa cresciuta sopra.
    sick: bool,
}
impl Mold {
    /// L'osso giusto per tenere l'anca a `gap` dal piede col ginocchio appena piegato.
    fn fit(up: f32, gap: f32) -> Mold {
        let near = |list: &[i32], x: f32| *list.iter().min_by_key(|l| (**l - (x * 100.0) as i32).abs()).unwrap();
        let up = near(&UPS, up);
        // coscia e osso ad angolo: un quarto di ginocchio in più della distanza
        let want = gap * 100.0 * 1.10 - up as f32 * 0.45;
        let low = *LOWS.iter().find(|l| **l as f32 >= want && (**l + up) as f32 > gap * 106.0).unwrap_or(&LOWS[5]);
        Mold { up, low, ..Default::default() }
    }
    fn size(self) -> (f32, f32) {
        (self.up as f32 * 0.01, self.low as f32 * 0.01)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Up { long: i32, clad: bool, thick: bool, sick: bool },
    Low { long: i32, blade: bool, thick: bool, sick: bool },
}
/// Uno stampo, scolpito la prima volta che serve.
fn bone(part: Part) -> Grid {
    static RACK: LazyLock<Mutex<HashMap<Part, Arc<std::sync::OnceLock<Grid>>>>> = LazyLock::new(Default::default);
    let cell = RACK.lock().unwrap().entry(part).or_default().clone();
    cell.get_or_init(|| {
        let (lo, hi, f): (Vec3, Vec3, Box<dyn Fn(Vec3) -> Shape + Sync>) = match part {
            Part::Up { long, clad, thick, sick } => {
                let (l, s) = (long as f32 * 0.01, if thick { 1.60 } else { 1.10 });
                let lump = Mass::new(vec3(0.05 * s, -l * 0.42, 0.03), if thick { 0.20 } else { 0.155 }, 0.7, long);
                let f = move |p: Vec3| {
                    let r = if long < 40 { 0.088 } else { 0.098 };
                    let (m, d) = skinned::upper(p / s, l / s, r);
                    let mut o = (m, d * s);
                    if sick {
                        let n = lump.shape(p);
                        o = (if n.1 < 0.0 && n.1 < o.1 { n.0 } else { o.0 }, blend(o.1, n.1, 0.05));
                        o.0 = if o.1 < 0.0 && o.0 == mat::AIR { mat::TUMOR } else { o.0 };
                    }
                    if clad {
                        // un guscio sul lato di fuori, più lungo del muscolo, retto da due nodi
                        let c = vec3(0.0, -l * 0.46, 0.0);
                        let q = p - c;
                        let out = ell(q, Vec3::ZERO, vec3(r * s * 1.75, l * 0.56, r * s * 1.6));
                        let ins = ell(q, Vec3::ZERO, vec3(r * s * 1.75 - 0.046, l * 0.56, r * s * 1.6 - 0.046));
                        let rim = -p.x + r * s * 0.35 + 0.03 * rough(p * 14.0, 88);
                        let scale = 0.012 * ((p.y / l * 4.0).fract() - 0.5);
                        o = add(o, mat::PLATE, both(both(out + scale, -ins), rim) + worn(p));
                        for y in [-0.22, -0.68] {
                            o = add(o, mat::SINEW, cap(p, vec3(0.02, l * y, 0.0), vec3(r * s * 1.55, l * y, 0.0), 0.036, 0.034));
                        }
                    }
                    o
                };
                let w = if thick { 0.40 } else if sick || clad { 0.31 } else { 0.20 };
                (vec3(-w, -l - 0.24 * s, -w), vec3(w + 0.03, 0.14 * s, w), Box::new(f))
            }
            Part::Low { long, blade, thick, sick } => {
                let (l, s) = (long as f32 * 0.01, if thick { 1.45 } else if long > 100 { 1.50 } else { 1.30 });
                let lump = Mass::new(vec3(0.03, -l * 0.24, 0.02), 0.095 * s, 0.8, long + 7);
                let f = move |p: Vec3| {
                    let (m, d) = if blade { skinned::blade(p / s, l / s) } else { skinned::spike(p / s, l / s) };
                    // la carne scende a metà osso, a noduli
                    let t = (-p.y / l).clamp(0.0, 1.0);
                    let fat = 0.062 * s * (1.0 - (t / 0.62).powi(2)).max(-0.4) + 0.016 * rough(p * 13.0, 75) * 2.0;
                    let sleeve = (cap(p, vec3(0.012, 0.0, 0.0), vec3(0.045 * s, -l * 0.62, 0.0), 0.0, 0.0) - fat).max(-0.05 - p.y - l);
                    let mut o = (m, d * s);
                    if sleeve < o.1 {
                        o = (if sleeve < 0.0 { if rough(p * 6.0, 76) > 0.0 { mat::TUMOR } else { mat::MUSCLE } } else { o.0 }, sleeve);
                    }
                    if sick {
                        let n = lump.shape(p);
                        o = (if n.1 < 0.0 && n.1 < o.1 { n.0 } else { o.0 }, blend(o.1, n.1, 0.03));
                        o.0 = if o.1 < 0.0 && o.0 == mat::AIR { mat::TUMOR } else { o.0 };
                    }
                    o
                };
                let side = if sick { 0.17 * s } else { 0.11 * s };
                let (x, z) = (if blade { 0.34 * s } else { 0.17 * s }, side);
                (vec3(-side, -l - 0.03, -z), vec3(x, 0.10 * s, z), Box::new(f))
            }
        };
        let mut g = Grid::sculpt_fine(lo, hi, VOX, FINE, f);
        g.tidy();
        g
    })
    .clone()
}

// ---------------------------------------------------------------------- razza

/// Una razza intera. `base` è la schiena di partenza, da 0 a `LITTER`.
/// `rich`: pieno di pezzi fuori posto. `gun`: con che cosa spara, se spara.
pub fn sprout(seed: u32, base: usize, rich: bool, gun: Option<(Way, Ammo)>) -> Arc<Kind> {
    let (mut w, mut limbs, molds) = plan(seed, base % LITTER, gun);
    // il centro del corpo: metà della carne, da terra
    let tall = (0..=10).map(|k| w.core(k as f32 * 0.1).y).sum::<f32>() / 11.0;
    let mid = Vec3::Y * tall;
    let mut near = Blocks::new(&w, vec3(-1.22, 0.0, -1.64), vec3(1.22, 2.7, 1.90));
    w.marks = scars(&w, &near, seed, rich);
    w.cords = lace(&w, &near, seed);
    near.lace(&w.cords);
    let f = |p: Vec3| body(p + mid, &w, &near);
    // la scatola più stretta che lo contiene, guardando di grosso
    let step = 0.05;
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for i in 0..48 {
        for j in 0..53 {
            for k in 0..70 {
                let p = vec3(i as f32 * step - 1.2, j as f32 * step - tall, k as f32 * step - 1.6);
                let b = near.at(p + mid);
                let bare = b.thews.is_empty() && b.fans.is_empty() && b.spurs.is_empty() && b.rags.is_empty() && b.masses.is_empty() && b.cords.is_empty() && w.gun.is_none_or(|g| g.at.distance(p + mid) > 0.9);
                if !bare && f(p).1 < step * 0.75 {
                    (lo, hi) = (lo.min(p), hi.max(p));
                }
            }
        }
    }
    let (lo, hi) = (lo - step * 0.5, hi + step * 0.5);
    let snap = |v: Vec3| (v / VOX).floor() * VOX;
    let mut grid = Grid::sculpt_fine(snap(lo), snap(hi) + VOX, VOX, FINE, f);
    grid.tidy();
    // quanto sta sotto il centro la carne fra le zampe: a zampe rotte ci si appoggia
    let under = (1..=9).map(|k| w.core(k as f32 * 0.1).y - w.girth(k as f32 * 0.1)).fold(f32::MAX, f32::min);
    for l in &mut limbs {
        l.hip -= mid;
    }
    let part = |k: usize, f: fn(Mold) -> Part| limbs[k].on.then(|| bone(f(molds[k])));
    let up = std::array::from_fn(|k| part(k, |m| Part::Up { long: m.up, clad: m.clad, thick: m.thick, sick: m.sick }));
    let low = std::array::from_fn(|k| part(k, |m| Part::Low { long: m.low, blade: m.blade, thick: m.thick, sick: m.sick }));
    let gun = w.gun.map(|g| Gun { at: g.at - mid, muzzle: g.muzzle - mid, ..g });
    let jaw = gun.map(|g| tumor::part(g.way, g.ammo, VOX, FINE));
    Arc::new(Kind { limbs, gun, tall, low_at: (tall - under).clamp(0.30 * SIZE, 0.75 * tall), body: grid, wear: 0.87, brittle: 1.45, jaw, up, low })
}

/// Le razze di un nido: ognuna parte da una schiena diversa, in ordine a caso. Una spara sempre, ogni tanto due; ogni nido
/// ha il suo umore, e tre nidi di fila li hanno tutti e tre.
pub fn litter(seed: u32) -> [Arc<Kind>; LITTER] {
    let d = &mut Dice(seed ^ 0x2f1d, 0);
    let mut order: [usize; LITTER] = std::array::from_fn(|k| k);
    (1..LITTER).rev().for_each(|k| order.swap(k, d.pick(k + 1)));
    let (own, way) = (seed as usize % 3, d.pick(3));
    let other = d.yes(0.4).then(|| (way + 1 + d.pick(2)) % 3);
    let gun = [Some((Way::ALL[way], Ammo::ALL[own])), other.map(|w| (Way::ALL[w], Ammo::ALL[(own + 1 + d.pick(2)) % 3])), None, None, None];
    std::thread::scope(|s| {
        std::array::from_fn::<_, LITTER, _>(|k| {
            let gun = gun[k];
            s.spawn(move || sprout(seed.wrapping_mul(31).wrapping_add(k as u32 * 7919), order[k], k != 1, gun))
        })
        .map(|j| j.join().unwrap())
    })
}

#[cfg(test)]
mod tests {
    use super::super::flayed::{Bit, Flayed};
    use super::super::{flat, BURST, Mode, Out, Rng, SLUG, Shot, World};
    use super::*;

    fn many() -> &'static Vec<Arc<Kind>> {
        static ALL: LazyLock<Vec<Arc<Kind>>> = LazyLock::new(|| (0..4).flat_map(litter).collect());
        &ALL
    }

    /// Ogni corpo è intero, ha le due zampe che colpiscono, e sta in piedi coi piedi a terra.
    #[test]
    fn razze_intere_e_in_piedi() {
        for (n, kind) in many().iter().enumerate() {
            let mut w = World::new(1);
            w.clear();
            w.breeds = vec![std::array::from_fn(|_| kind.clone())];
            w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
            // da fermo ogni tanto alza una lama per affilarla: conta il momento in cui ognuno è più basso
            let mut air = [f32::MAX; 6];
            for _ in 0..240 {
                w.step(&[Default::default()]);
                for k in (0..6).filter(|k| kind.limbs[*k].on) {
                    let tip = w.pack[0].part(Bit::Low(k)).unwrap().pose.transform_point(Vec3::NEG_Y * kind.limbs[k].low);
                    air[k] = air[k].min((tip.y - w.soil.at(tip)).abs());
                }
            }
            let f = &w.pack[0];
            assert!(f.bodies().all(|b| b.grid.components().len() == 1), "razza {n}: pezzi sciolti");
            assert!(kind.limbs[0].on && kind.limbs[1].on);
            let air = (0..6).filter(|k| kind.limbs[*k].on).map(|k| air[k]).fold(0.0, f32::max);
            println!("RAZZA {n}: cubetti {}, alto {:.2}, zampe {}, piede più lontano da terra {air:.2}", kind.body.count, kind.tall, kind.limbs.iter().filter(|l| l.on).count());
            assert!(air < 0.16, "razza {n}: un piede sta a {air} da terra");
        }
    }

    /// Le razze si guardano in fretta, a cubetti: `FOTO=cartella`, un'immagine per ogni giro di seme.
    #[test]
    #[ignore]
    fn foto() {
        let dir = std::env::var("FOTO").unwrap();
        let from: u32 = std::env::var("SEME").map_or(0, |s| s.parse().unwrap());
        for seed in from..from + 3 {
            let t = std::time::Instant::now();
            let kinds = litter(seed);
            println!("nido {seed} in {:?}", t.elapsed());
            if dir.is_empty() {
                continue;
            }
            const W: usize = 420;
            const H: usize = 330;
            let mut img = vec![200u8; W * 5 * H * 2 * 3];
            for (n, kind) in kinds.into_iter().enumerate() {
                let f = Flayed::new(kind, Vec3::ZERO, 0.0, Mode::Dummy, &mut 0, &mut Rng::new(7));
                for (row, eye) in [vec3(-3.4, 1.9, -5.0), vec3(6.2, 1.3, 0.4)].into_iter().enumerate() {
                    let look = (vec3(0.0, 0.75, 0.0) - eye).normalize();
                    let right = look.cross(Vec3::Y).normalize();
                    let up = right.cross(look);
                    for i in 0..W * H {
                        let (x, y) = ((i % W) as f32 / W as f32 - 0.5, 0.5 - (i / W) as f32 / H as f32);
                        let d = (look + right * x * 0.52 + up * y * 0.52 * H as f32 / W as f32).normalize();
                        let Some((_, _, n1, m)) = f.raycast(eye, d, 20.0) else { continue };
                        let l = 0.45 + 0.55 * n1.dot(vec3(-0.4, 0.8, -0.45)).max(0.0);
                        let c = match m {
                            mat::BONE => [235.0, 225.0, 190.0],
                            mat::PLATE => [120.0, 150.0, 200.0],
                            mat::SINEW => [230.0, 150.0, 130.0],
                            mat::TUMOR => [215.0, 130.0, 115.0],
                            mat::BILE => [120.0, 200.0, 30.0],
                            mat::PHLEGM => [190.0, 170.0, 230.0],
                            mat::MAW => [30.0, 5.0, 10.0],
                            mat::SALT => [250.0, 250.0, 250.0],
                            _ => [150.0, 30.0, 25.0],
                        };
                        let o = ((row * H + i / W) * W * 5 + n * W + i % W) * 3;
                        (0..3).for_each(|k| img[o + k] = (c[k] * l) as u8);
                    }
                }
            }
            let mut out = format!("P6 {} {} 255\n", W * 5, H * 2).into_bytes();
            out.extend(img);
            std::fs::write(format!("{dir}/nido-{seed}.ppm"), out).unwrap();
        }
    }

    fn stood(kind: &Arc<Kind>, yaw: f32) -> Flayed {
        Flayed::new(kind.clone(), Vec3::ZERO, yaw, Mode::Dummy, &mut 0, &mut Rng::new(7))
    }

    /// Le corazze sono osso come il resto: assorbono, si scavano, e quando cedono i pioli cadono in un pezzo solo.
    #[test]
    fn razze_corazze_assorbono_e_cadono() {
        let (mut seen, mut fell, mut first) = (0, 0, true);
        for (n, kind) in many().iter().enumerate() {
            let plate = |g: &Grid| g.solid().filter(|&i| g.cells[i] == mat::PLATE).count();
            if plate(&kind.body) < 60 {
                continue;
            }
            seen += 1;
            let mut f = stood(kind, 0.0);
            // si mira sempre alla stessa placca, da fuori, dove ne resta ancora
            let start = f.part(Bit::Body).unwrap().grid.solid().find(|&i| kind.body.cells[i] == mat::PLATE).unwrap();
            let hub = kind.body.center(kind.body.cell_of(start));
            let mine = |b: &super::super::Body| -> Vec<Vec3> {
                b.grid.solid().filter(|&i| b.grid.cells[i] == mat::PLATE).map(|i| b.grid.center(b.grid.cell_of(i))).filter(|p| p.distance(hub) < 0.5).map(|p| b.pose.transform_point(p)).collect()
            };
            let (mut r, mut out) = (Rng::new(3), Out::default());
            let (had, mut shots) = (plate(&kind.body), 0);
            let mut big = 0;
            while f.alive && shots < 60 && big == 0 {
                shots += 1;
                let b = f.part(Bit::Body).unwrap();
                let left = mine(b);
                if left.is_empty() {
                    break;
                }
                let to = left[(r.f() * left.len() as f32) as usize % left.len()];
                let eye = to + (flat(to - f.center()) + Vec3::Y * 0.4).normalize_or(Vec3::Y) * 3.0;
                let d = (to - eye).normalize();
                if let Some((t, bit, ..)) = f.raycast(eye, d, 6.0) {
                    f.damage(bit, eye + d * t, d, &BURST, &mut r, &mut out);
                }
                if shots == 1 {
                    let left = plate(&f.part(Bit::Body).unwrap().grid);
                    first &= left * 10 > had * 6;
                }
                big = out.groups.iter().flat_map(|g| &g.items).map(|(g, _)| plate(g)).max().unwrap_or(0);
            }
            println!("CORAZZA {n}: {had} cubetti di placca, dopo {shots} colpi cade un pezzo da {big}, vivo {}", f.alive);
            fell += (big > 20 && f.alive) as usize;
        }
        println!("CORAZZE: {fell} su {seen} si staccano prima che muoia");
        assert!(first, "una corazza salta al primo colpo");
        assert!(seen > 5 && fell * 2 > seen);
    }

    /// Ogni zampa si può spezzare, e chi ne perde una continua ad avanzare.
    #[test]
    fn razze_zoppe_avanzano() {
        std::thread::scope(|s| {
            for (n, kind) in many().iter().enumerate() {
                s.spawn(move || {
                    for k in (0..6).filter(|k| kind.limbs[*k].on) {
                        let mut w = World::new(1);
                        w.clear();
                        w.breeds = vec![std::array::from_fn(|_| kind.clone())];
                        w.players[0].pos = vec3(0.0, 0.0, 30.0);
                        w.spawn_flayed(Vec3::ZERO, PI, Mode::Fight);
                        w.pack[0].mind = super::super::mind::Mind::awake();
                        let mut r = Rng::new(5);
                        let mut shots = 0;
                        while w.pack[0].leg(k) > 0.6 && shots < 30 {
                            let p = w.pack[0].part(Bit::Low(k)).unwrap().pose;
                            let at = p.transform_point(vec3(0.0, -kind.limbs[k].low * 0.35, 0.0)) + vec3(r.s(), r.s(), 0.0) * 0.03;
                            let d = p.rotation * Vec3::X;
                            let mut out = Out::default();
                            if let Some((t, bit, ..)) = w.pack[0].raycast(at - d, d, 2.0) {
                                w.pack[0].damage(bit, at - d + d * t, d, &BURST, &mut r, &mut out);
                            }
                            shots += 1;
                        }
                        assert!(shots < 30, "razza {n}: la zampa {k} non si spezza");
                        assert!(w.pack[0].alive);
                        (0..90).for_each(|_| w.step(&[Default::default()]));
                        let z = w.pack[0].pos.z;
                        (0..120).for_each(|_| w.step(&[Default::default()]));
                        let go = (w.pack[0].pos.z - z) / 2.0;
                        println!("ZOPPA {n}, zampa {k} rotta con {shots} colpi: {go:.1} m/s");
                        // chi spara si ferma quasi, quando tocca a lui
                        assert!(go > if kind.gun.is_some() { 0.5 } else { 0.8 }, "razza {n} senza la zampa {k} va a {go}");
                    }
                });
            }
        });
    }

    /// Il Punzone, che da vicino spesso basta con un colpo, toglie in media quanto toglieva allo scorticato di prima.
    #[test]
    fn razze_reggono_il_punzone() {
        let tried = |kind: &Arc<Kind>| {
            let (mut dead, mut worst, mut mean) = (0, 0.0f32, 0.0);
            for n in 0..48 {
                let mut f = stood(kind, n as f32 * PI / 8.0);
                let (mut r, mut out) = (Rng::new(n), Out::default());
                let eye = vec3(0.0, 1.62, -5.0);
                let d = (f.center() + vec3(r.s(), r.s() * 0.6, r.s()) * 0.2 - eye).normalize();
                if let Some((t, bit, ..)) = f.raycast(eye, d, 20.0) {
                    f.damage(bit, eye + d * t, d, &super::super::arms::PUNCH, &mut r, &mut out);
                }
                dead += !f.alive as usize;
                worst = worst.max(1.0 - f.pool);
                mean += (1.0 - f.pool) / 48.0;
            }
            (dead, worst, mean)
        };
        let old = tried(&Kind::first());
        println!("PUNZONE prima: {old:?}");
        let all: Vec<_> = std::thread::scope(|s| many().iter().map(|k| s.spawn(move || tried(k))).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect());
        all.iter().enumerate().for_each(|(n, a)| println!("PUNZONE {n}: morti {} su 48, peggio {:.2}, media {:.2}", a.0, a.1, a.2));
        assert!(all.iter().all(|a| (0.75..1.3).contains(&(a.2 / old.2))));
    }

    /// Quanti colpi, che danni fa e quanto corre: gli stessi dello scorticato di prima, o quasi, per ogni razza.
    #[test]
    fn razze_forti_uguali() {
        // mira al corpo da davanti, un po' sparsa: `n` colpi per ucciderlo
        let kill = |kind: &Arc<Kind>, shot: &Shot| {
            let mut sum = 0;
            for turn in 0..4 {
                let mut f = Flayed::new(kind.clone(), Vec3::ZERO, turn as f32 * PI * 0.5 + 0.4, Mode::Dummy, &mut 0, &mut Rng::new(7));
                let (mut r, mut out) = (Rng::new(turn), Out::default());
                let eye = vec3(0.0, 1.6, -8.0);
                for _ in 0..90 {
                    if !f.alive {
                        break;
                    }
                    let to = f.center() + vec3(r.s(), r.s() * 0.7, r.s()) * 0.16;
                    let d = (to - eye).normalize();
                    sum += 1;
                    if let Some((t, bit, ..)) = f.raycast(eye, d, 20.0) {
                        f.damage(bit, eye + d * t, d, shot, &mut r, &mut out);
                    }
                }
            }
            sum as f32 / 4.0
        };
        // corre dritto verso chi gioca: metri in due secondi, e quanto ci mette a mordere uno fermo
        let run = |kind: &Arc<Kind>| {
            let mut w = World::new(1);
            w.clear();
            w.breeds = vec![std::array::from_fn(|_| kind.clone())];
            w.players[0].pos = Vec3::ZERO;
            w.spawn_flayed(vec3(0.0, 0.0, -14.0), PI, Mode::Fight);
            w.pack[0].mind = super::super::mind::Mind::awake();
            let (mut go, mut bite) = (0.0, None);
            for k in 0..60 * 25 {
                w.step(&[Default::default()]);
                if k == 119 {
                    go = w.pack[0].pos.z + 14.0;
                }
                if w.players[0].hp < 99.0 && bite.is_none() {
                    bite = Some(k as f32 / 60.0);
                    break;
                }
            }
            (go, bite)
        };
        let one = |k: &Arc<Kind>| (kill(k, &BURST), kill(k, &SLUG), run(k));
        let old = one(&Kind::first());
        println!("PRIMA: {old:?}");
        let all: Vec<_> = std::thread::scope(|s| many().iter().map(|k| s.spawn(move || one(k))).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect());
        for (n, a) in all.iter().enumerate() {
            println!("RAZZA {n}: colpi {:.1} e {:.1}, corre {:.1} m in 2 s, morde dopo {:?}", a.0, a.1, a.2.0, a.2.1);
        }
        for (n, a) in all.iter().enumerate() {
            assert!((0.7..1.45).contains(&(a.0 / old.0)), "razza {n}: {} colpi contro {}", a.0, old.0);
            assert!(a.2.1.is_some(), "razza {n} non morde mai");
        }
    }
}

/// I pezzi di quattro nidi, uno per razza: per misurarne il peso.
#[cfg(test)]
pub fn pieces() -> Vec<Vec<Grid>> {
    let all = (0..4).flat_map(litter);
    all.map(|k| [Some(&k.body), k.jaw.as_ref()].into_iter().chain(k.up.iter().map(Option::as_ref)).chain(k.low.iter().map(Option::as_ref)).flatten().cloned().collect()).collect()
}
