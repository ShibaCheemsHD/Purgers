//! L'aquilone: una pelle tesa su stecche d'osso, legate a croce attorno a una spina. Sotto la pancia porta un rocchetto
//! del proprio tendine, con in cima un arpione. Per ora è solo il modello, fermo a mezz'aria: si vede nel campione
//! (`--prova campione --aquilone`) e nessuna partita lo fa comparire.
use super::carnal::{flesh, over, veins};
use super::flayed::strands;
use super::gait::drift;
use super::model::{add, both, cap, ell, horn};
use super::skinned::{Shape, h, muscle, rough, worn};
use super::voxel::{Grid, mat};
use super::{Body, Mode, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::PI;
use std::sync::OnceLock;

const VOX: f32 = 0.05;
/// Dove si incrociano le stecche.
const KNOT: Vec3 = Vec3::new(0.13, 0.06, -0.15);
/// Il perno del rocchetto.
const REEL: Vec3 = Vec3::new(0.0, -0.50, -0.30);
/// Pezzi della coda, e quanto è lungo uno.
const TAIL: usize = 9;
const LINK: f32 = 0.34;
/// Un tratto del tendine lanciato.
const CORD: f32 = 0.60;

/// Una stecca: verso dove va (angolo da x a z), quanto è lunga, quanto si inarca.
#[derive(Clone, Copy)]
struct Stick {
    way: f32,
    long: f32,
    arch: f32,
}
const fn stick(way: f32, long: f32, arch: f32) -> Stick {
    Stick { way, long, arch }
}
/// L'albero verso la prua, la diagonale davanti, la traversa, la diagonale dietro, e la spina verso la coda.
const PROW: Stick = stick(-1.80, 2.00, 0.03);
const SLANT: Stick = stick(-0.74, 1.90, 0.28);
const SPAR: Stick = stick(-0.03, 3.05, 0.60);
const HIND: Stick = stick(0.80, 2.45, 0.42);
const STERN: Stick = stick(1.72, 1.75, 0.06);
/// Fin dove arriva la pelle su ognuna: un rombo, un po' più largo dietro.
const REACH: [f32; 5] = [1.86, 1.64, 2.78, 2.16, 1.52];

impl Stick {
    /// Il punto a `s` della sua lunghezza, contato dal nodo.
    fn at(self, s: f32) -> Vec3 {
        vec3(self.way.cos() * self.long * s, 2.0 * s * (1.0 - s) * self.arch, self.way.sin() * self.long * s)
    }
    fn bone(self, p: Vec3, r: f32) -> f32 {
        let mid = vec3(self.way.cos() * self.long * 0.5, self.arch, self.way.sin() * self.long * 0.5);
        horn(p, Vec3::ZERO, mid, self.at(1.0), r) + worn(p)
    }
}

/// La pelle fra due stecche: si gonfia in mezzo, fa le grinze dove tira, e l'orlo è un festone strappato.
/// `reach` = fin dove arriva lungo le due stecche.
fn hide(p: Vec3, a: Stick, b: Stick, reach: (f32, f32), thick: f32, seed: u32) -> Shape {
    let far = vec2(p.x, p.z).length();
    let way = p.z.atan2(p.x);
    let t = (way - a.way) / (b.way - a.way);
    let k = t.clamp(0.0, 1.0);
    // dritto da una punta all'altra, come un orlo cucito e non come un'ala
    let (u, v) = (k * (b.way - a.way), (1.0 - k) * (b.way - a.way));
    let edge = reach.0 * reach.1 * (u + v).sin() / (reach.0 * u.sin() + reach.1 * v.sin());
    let bow = (k * PI).sin();
    let torn = 0.10 * rough(vec3(way * 9.0, 0.0, 0.0), seed)
        + 0.16 * (rough(vec3(way * 23.0, 3.0, 0.0), seed) - 0.12).max(0.0);
    let edge = edge * (1.0 - 0.10 * bow - torn * bow.sqrt());
    let long = a.long + (b.long - a.long) * k;
    let s = (far / long).min(1.0);
    let high = 2.0 * s * (1.0 - s) * (a.arch + (b.arch - a.arch) * k) + 0.20 * bow * s;
    let side = (a.way - way).max(way - b.way) * far;
    let slab = (p.y - high).abs() * 0.88;
    if slab > 0.12 || side > 0.12 || far > edge + 0.12 {
        return (mat::AIR, (slab - thick).max(side).max(far - edge).max(0.02));
    }
    // le grinze partono dal nodo e si allargano; sotto la pelle corrono le vene
    let pull = strands(t * 7.0, far * 0.5, 3.0) * (1.0 - 0.5 * s);
    let vein = veins(vec3(p.x, 0.0, p.z) * 2.6 + seed as f32);
    let hem = (1.0 - (edge - far) / 0.05).clamp(0.0, 1.0);
    let d = both(slab - thick - 0.007 * pull - 0.010 * vein - 0.010 * hem, (far - edge).max(side));
    // buchi vecchi, verso l'orlo
    let hole = (rough(vec3(p.x, 0.0, p.z) * 5.2, seed + 3) - 0.40 + 0.10 * (1.0 - s)) * 0.16;
    let d = both(d, hole);
    let root = (1.0 - far / 0.75).max(0.0) + 0.3 * rough(p * 6.0, seed + 5);
    let m = if vein > 0.62 || root > 0.42 {
        mat::MUSCLE
    } else if hem > 0.2 || hole > -0.010 {
        mat::FLESH
    } else {
        mat::SAIL
    };
    (if d < 0.0 { m } else { mat::AIR }, d)
}
/// Legacci di tendine: dove la pelle è cucita alla stecca.
fn lash(o: Shape, p: Vec3, k: Stick, r: f32, from: f32, to: f32) -> Shape {
    let s = vec2(p.x, p.z).length() / k.long;
    if s < from - 0.02 || s > to + 0.02 {
        return o;
    }
    const N: f32 = 13.0;
    let i = (s * N).round();
    let at = k.at(i / N);
    let ring = both(
        p.distance(k.at(s.min(1.0))) - r * (1.0 - s).powf(0.8) - 0.026,
        (s - i / N).abs() * k.long - 0.030 - 0.008 * h(i as i32, 7),
    );
    if p.distance(at) > 0.2 { o } else { add(o, mat::SINEW, ring) }
}

/// La vela davanti, a destra: dalla prua alla traversa, con una diagonale in mezzo.
fn front(p: Vec3, fat: bool) -> Shape {
    let thick = if fat { 0.042 } else { 0.016 };
    let o = hide(p, PROW, SLANT, (REACH[0], REACH[1]), thick, 21);
    let mut o = over(o, hide(p, SLANT, SPAR, (REACH[1], REACH[2]), thick, 27));
    o = add(o, mat::BONE, SPAR.bone(p, 0.082));
    o = add(o, mat::BONE, SLANT.bone(p, 0.050));
    o = lash(o, p, SPAR, 0.082, 0.38, 0.90);
    o = lash(o, p, SLANT, 0.050, 0.30, 0.86);
    // i muscoli che tirano le stecche: corti, gonfi alla radice, tendine fin quasi a metà
    let up = |k: Stick, s: f32, y: f32| k.at(s) + Vec3::Y * y;
    let list = [
        muscle(vec3(-0.02, 0.07, -0.04), up(SPAR, 0.42, 0.055), Vec3::Y, 0.105, 1.25, 6.0),
        muscle(vec3(-0.02, -0.06, -0.04), up(SPAR, 0.34, -0.055), Vec3::NEG_Y, 0.100, 1.25, 6.0),
        muscle(vec3(0.02, 0.03, -0.12), up(SPAR, 0.27, 0.01) - Vec3::Z * 0.07, Vec3::NEG_Z, 0.080, 1.2, 5.0),
        muscle(vec3(-0.02, 0.05, -0.08), up(SLANT, 0.38, 0.040), Vec3::Y, 0.074, 1.3, 5.0),
        muscle(vec3(-0.02, -0.06, -0.08), up(SLANT, 0.32, -0.040), Vec3::NEG_Y, 0.070, 1.3, 5.0),
    ];
    o = over(o, flesh(p, 1.15, &list));
    // uncini in punta alla traversa: a terra ci si trascina
    let a = SPAR.at(0.93);
    o = add(o, mat::BONE, horn(p, a, a + vec3(0.05, -0.02, -0.14), a + vec3(0.02, -0.17, -0.25), 0.036) + worn(p));
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}
/// La vela dietro, a destra: dalla traversa alla spina.
fn rear(p: Vec3, fat: bool) -> Shape {
    let thick = if fat { 0.042 } else { 0.016 };
    let o = hide(p, SPAR, HIND, (REACH[2], REACH[3]), thick, 33);
    let mut o = over(o, hide(p, HIND, STERN, (REACH[3], REACH[4]), thick, 47));
    o = add(o, mat::BONE, HIND.bone(p, 0.062));
    o = lash(o, p, HIND, 0.062, 0.34, 0.86);
    let list = [
        muscle(vec3(-0.02, 0.06, 0.03), HIND.at(0.38) + Vec3::Y * 0.045, Vec3::Y, 0.088, 1.3, 5.0),
        muscle(vec3(-0.02, -0.06, 0.03), HIND.at(0.32) - Vec3::Y * 0.045, Vec3::NEG_Y, 0.080, 1.3, 5.0),
    ];
    o = over(o, flesh(p, 1.15, &list));
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// La spina, la gabbia, i muscoli delle ali e il rocchetto appeso. Niente faccia.
fn trunk(p: Vec3) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    const X: Vec3 = Vec3::X;
    const Y: Vec3 = Vec3::Y;
    let hollow = ell(p, vec3(0.0, -0.04, -0.28), vec3(0.165, 0.175, 0.44));
    let mut o = (if hollow < 0.0 { mat::MAW } else { mat::AIR }, hollow);
    for k in 0..7 {
        let z = -0.64 + 0.105 * k as f32;
        let s = 1.0 - 0.07 * (k as f32 - 3.0).abs();
        let lean = p.z - z - (0.12 - p.y) * 0.35;
        let ring = (vec2(p.x / (0.215 * s), (p.y + 0.03) / (0.230 * s)).length() - 1.0) * 0.215 * s;
        o = add(o, mat::BONE, vec2(ring * 0.85, lean * 0.7).length() - 0.017 + worn(p) * 0.6);
    }
    let list = [
        muscle(vec3(0.060, 0.170, 0.95), vec3(0.070, 0.190, -0.55), Y, 0.080, 1.25, 5.0),
        muscle(vec3(0.045, 0.190, 0.42), vec3(0.260, 0.110, -0.08), Y, 0.092, 1.5, 6.0),
        muscle(vec3(0.045, 0.200, 0.12), vec3(0.280, 0.125, -0.16), Y, 0.095, 1.5, 6.0),
        muscle(vec3(0.045, 0.195, -0.50), vec3(0.270, 0.115, -0.24), Y, 0.092, 1.5, 6.0),
        muscle(vec3(0.030, -0.245, -0.52), vec3(0.265, 0.000, -0.24), X, 0.085, 1.5, 6.0),
        muscle(vec3(0.030, -0.235, 0.05), vec3(0.265, 0.000, -0.08), X, 0.080, 1.5, 6.0),
        muscle(vec3(0.050, -0.120, 0.05), vec3(0.040, 0.030, 0.98), -Y, 0.070, 1.3, 5.0),
        muscle(vec3(0.080, 0.120, -0.50), vec3(0.030, 0.060, -1.02), Y, 0.070, 1.3, 5.0),
        muscle(vec3(0.080, -0.120, -0.55), vec3(0.030, 0.000, -1.00), -Y, 0.062, 1.3, 5.0),
        // le due braccia che reggono il rocchetto
        muscle(vec3(0.120, -0.150, -0.42), vec3(0.235, REEL.y + 0.02, REEL.z), X, 0.066, 1.2, 5.0),
        muscle(vec3(0.120, -0.150, -0.12), vec3(0.235, REEL.y + 0.02, REEL.z), X, 0.062, 1.2, 5.0),
    ];
    o = over(o, flesh(q, 1.0, &list));
    // il perno è un osso, col tendine avvolto attorno a croce
    let r = vec2(p.y - REEL.y, p.z - REEL.z).length();
    let axle = cap(q, REEL, REEL + X * 0.30, 0.040, 0.034).min((q - REEL - X * 0.315).length() - 0.058) + worn(p);
    o = add(o, mat::BONE, axle);
    let a = (p.y - REEL.y).atan2(p.z - REEL.z);
    let wide = (q.x / 0.185).min(1.2);
    let body = r - 0.185 * (1.0 - 0.30 * wide * wide);
    let wound = ((p.x * 120.0 + a * 1.3).sin().abs()).max((p.x * 95.0 - a * 2.0 + 0.7).sin().abs() * 0.9);
    o = add(o, mat::SINEW, both(body - 0.012 * wound, q.x - 0.185));
    let tail = cap(p, vec3(0.0, 0.07, 0.85), vec3(0.0, 0.01, 1.40), 0.075, 0.050);
    o = add(o, mat::MUSCLE_Z, tail - 0.010 * strands(p.y.atan2(p.x), p.z, 5.0));
    // vertebre, coi processi piegati all'indietro
    for k in 0..19 {
        let t = k as f32 / 18.0;
        let c = vec3(0.004 * h(k, 3), 0.205 - 0.17 * (2.0 * t - 0.85).powi(2), -1.05 + 2.42 * t);
        if p.distance(c) > 0.45 {
            continue;
        }
        let big = 1.0 - 0.18 * (2.0 * t - 0.8).abs();
        o = add(o, mat::BONE, ell(p, c, vec3(0.052, 0.047, 0.050) * big) + worn(p));
        let l = if k % 2 == 0 { 0.25 * big } else { 0.12 * big };
        let tip = c + vec3(0.05 * h(k, 5), l, 0.6 * l);
        o = add(o, mat::BONE, horn(p, c, c.lerp(tip, 0.5) - Vec3::Z * 0.02, tip, 0.032 * big) + worn(p));
    }
    // l'albero: la spina continua dritta fino in punta alla vela, stretta da tre legature
    let (a, b) = (vec3(0.0, 0.085, -0.80), vec3(0.0, 0.055, -2.16));
    let mast = horn(p, a, a.lerp(b, 0.5) + vec3(0.02, 0.03, 0.0), b, 0.075) + worn(p);
    o = add(o, mat::BONE, mast);
    for z in [-1.12, -1.50, -1.82] {
        let tie = both(mast - 0.022 - 0.008 * (p.z * 150.0 + p.x * 20.0).sin().abs(), (p.z - z).abs() - 0.055);
        o = add(o, mat::SINEW, tie);
    }
    if o.1 >= 0.0 { (mat::AIR, o.1) } else { o }
}

/// L'arpione, con la punta verso -z e il tendine annodato in coda.
fn harpoon(p: Vec3) -> Shape {
    let d = horn(p, vec3(0.0, 0.0, 0.28), vec3(0.015, 0.02, -0.2), vec3(0.0, 0.0, -0.72), 0.058);
    let mut o = (if d < 0.0 { mat::BONE } else { mat::AIR }, d + worn(p));
    for (k, z) in [(0, -0.46), (1, -0.40), (2, -0.24), (3, -0.17)] {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let a = vec3(0.0, 0.0, z);
        o = add(
            o,
            mat::BONE,
            horn(p, a, a + vec3(0.07 * s, 0.03 * s, 0.03), a + vec3(0.150 * s, 0.05 * s, 0.17), 0.032) + worn(p),
        );
    }
    let tie = cap(p, vec3(0.0, 0.0, 0.10), vec3(0.0, 0.0, 0.30), 0.066, 0.050)
        - 0.010 * (p.z * 110.0 + p.y.atan2(p.x)).sin().abs();
    add(o, mat::SINEW, tie)
}
/// Tendine tirato lungo -y: due capi ritorti.
fn cord(p: Vec3, l: f32, r: f32) -> Shape {
    let a = p.z.atan2(p.x) * 2.0 + p.y * 26.0;
    let d = cap(p, Vec3::ZERO, vec3(0.0, -l, 0.0), r, r) - 0.24 * r * a.sin();
    (if d < 0.0 { mat::SINEW } else { mat::AIR }, d)
}
/// Un nodo della coda: vertebra, tendine, e due costole aperte come i fiocchi di un aquilone.
fn link(p: Vec3, fat: bool) -> Shape {
    let q = vec3(p.x.abs(), p.y, p.z);
    let mut o = cord(p, LINK, if fat { 0.040 } else { 0.020 });
    o = add(o, mat::BONE, ell(p, vec3(0.0, -0.05, 0.0), vec3(0.042, 0.062, 0.042)) + worn(p));
    o = add(o, mat::BONE, ell(p, vec3(0.0, -0.21, 0.0), vec3(0.034, 0.052, 0.034)) + worn(p));
    let r = if fat { 0.045 } else { 0.030 };
    o = add(o, mat::BONE, horn(q, vec3(0.0, -0.05, 0.0), vec3(0.17, 0.02, 0.0), vec3(0.27, -0.15, 0.03), r) + worn(p));
    let slab = (p.z - 0.006 * strands(p.x * 40.0, p.y * 4.0, 1.0)).abs() - if fat { 0.030 } else { 0.012 };
    add(o, mat::FLESH, both(slab, cap(q, vec3(0.02, -0.06, 0.0), vec3(0.17, -0.09, 0.0), 0.05, 0.04)))
}

/// Tronco, ali (davanti e dietro, destra e sinistra), arpione, nodo della coda, tendine.
const PARTS: usize = 8;
pub(super) fn shapes() -> &'static [Grid; PARTS] {
    static MODEL: OnceLock<[Grid; PARTS]> = OnceLock::new();
    MODEL.get_or_init(|| {
        let wing = |right: bool, back: bool| {
            let f = move |p: Vec3, fat: bool| {
                let p = if right { p } else { p * vec3(-1.0, 1.0, 1.0) };
                if back { rear(p, fat) } else { front(p, fat) }
            };
            let (lo, hi) = if back {
                (vec3(-0.45, -0.25, -0.25), vec3(3.15, 0.70, 2.00))
            } else {
                (vec3(-0.45, -0.25, -2.10), vec3(3.20, 0.70, 0.20))
            };
            let (lo, hi) = if right { (lo, hi) } else { (vec3(-hi.x, lo.y, lo.z), vec3(-lo.x, hi.y, hi.z)) };
            Grid::creature((lo, hi, VOX), 4, move |p| f(p, true), move |p| f(p, false))
        };
        let plain = |lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3) -> Shape + Sync)| {
            let mut g = Grid::sculpt_fine(lo, hi, 0.04, 4, f);
            g.tidy();
            g
        };
        // più sottili di un cubetto: sotto c'è una corda grossa, da vedere quella vera
        let slim = |lo: Vec3, hi: Vec3, f: &(dyn Fn(Vec3, bool) -> Shape + Sync)| {
            Grid::creature((lo, hi, 0.04), 4, |p| f(p, true), |p| f(p, false))
        };
        let rope = |l: f32, r: f32| {
            slim(vec3(-0.08, -l - 0.06, -0.08), vec3(0.08, 0.06, 0.08), &move |p, fat| {
                cord(p, l, if fat { 0.040 } else { r })
            })
        };
        [
            plain(vec3(-0.48, -0.78, -2.25), vec3(0.48, 0.56, 1.50), &trunk),
            wing(true, false),
            wing(false, false),
            wing(true, true),
            wing(false, true),
            plain(vec3(-0.24, -0.16, -0.80), vec3(0.24, 0.16, 0.38), &harpoon),
            slim(vec3(-0.34, -0.42, -0.12), vec3(0.34, 0.10, 0.12), &link),
            rope(CORD, 0.024),
        ]
    })
}
/// Dove le briglie si attaccano alle stecche, contate dal nodo.
const TIES: [(Stick, f32); 2] = [(SPAR, 0.58), (HIND, 0.62)];
/// Tratti di corda in ogni briglia, e dove cominciano la coda e il tendine lanciato.
const BRIDLE: usize = 4;
const TAIL_AT: usize = 6 + 4 * BRIDLE;
const LINE_AT: usize = TAIL_AT + TAIL;

pub struct Kite {
    pub id: u32,
    /// Tronco, quattro ali, arpione, quattro briglie, coda, e il tendine teso se l'arpione è fuori.
    pub parts: Vec<Body>,
    pub pos: Vec3,
    pub yaw: f32,
    pub tilt: Vec3,
    pub t: f32,
    /// Dove si è piantato l'arpione.
    pub hook: Option<Vec3>,
    pub mode: Mode,
}
impl Kite {
    fn new(pos: Vec3, yaw: f32, tilt: Vec3, hook: Option<Vec3>, ids: &mut u32) -> Kite {
        let far = hook.map_or(0.0, |h| h.distance(pos) + 2.0);
        let mut list = vec![0, 1, 2, 3, 4, 5];
        list.extend([7; 4 * BRIDLE]);
        list.extend([6; TAIL]);
        list.extend(vec![7; (far / CORD) as usize]);
        let parts: Vec<Body> = list
            .into_iter()
            .map(|k| {
                *ids += 1;
                Body::new(*ids, shapes()[k].clone(), Pose::identity())
            })
            .collect();
        let mut k = Kite { id: parts[0].id, parts, pos, yaw, tilt, t: pos.x * 3.7, hook, mode: Mode::Dummy };
        k.place();
        k.parts.iter_mut().for_each(|b| b.prev = b.pose);
        k
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.parts.iter()
    }
    fn place(&mut self) {
        let t = self.t;
        let sway = vec3(drift(t * 0.5, 1.0), drift(t * 0.4, 5.0), drift(t * 0.6, 9.0)) * 0.10;
        let q = Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_z(self.tilt.z + sway.x)
            * Quat::from_rotation_x(self.tilt.x + sway.z);
        let root = Pose::from_parts(self.pos + Vec3::Y * sway.y * 2.0, q);
        self.parts[0].pose = root;
        // la vela pompa piano, e la parte di dietro segue in ritardo
        let mut hinge = [Pose::identity(); 4];
        for k in 0..4 {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let late = if k < 2 { 0.0 } else { 0.7 };
            let lift = 0.10 + 0.11 * (t * 1.7 - late).sin();
            hinge[k] = root * Pose::from_parts(KNOT * vec3(side, 1.0, 1.0), Quat::from_rotation_z(lift * side));
            self.parts[1 + k].pose = hinge[k];
        }
        let line = |a: Vec3, b: Vec3| {
            Pose::from_parts(a, Quat::from_rotation_arc(Vec3::NEG_Y, (b - a).normalize_or(Vec3::NEG_Y)))
        };
        for k in 0..4 {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let (stick, s) = TIES[k / 2];
            let to = hinge[k].transform_point(stick.at(s) * vec3(side, 1.0, 1.0));
            let from = root.transform_point(REEL + Vec3::X * 0.31 * side);
            for i in 0..BRIDLE {
                let s = i as f32 / (BRIDLE - 1) as f32 * (1.0 - CORD / from.distance(to)).max(0.0);
                self.parts[6 + k * BRIDLE + i].pose = line(from.lerp(to, s), to);
            }
        }
        // la coda resta indietro e serpeggia
        let (mut at, back) = (root.transform_point(vec3(0.0, 0.02, 1.34)), q * Vec3::Z);
        let side = q * Vec3::X;
        for k in 0..TAIL {
            let s = k as f32 / TAIL as f32;
            let way =
                back + Vec3::NEG_Y * (0.25 + 0.75 * s) + side * 0.55 * (t * 2.2 - k as f32 * 0.75).sin() * (0.3 + s);
            let way = way.normalize();
            self.parts[TAIL_AT + k].pose =
                Pose::from_parts(at, Quat::from_rotation_arc(Vec3::NEG_Y, way) * Quat::from_rotation_y(0.5 * k as f32));
            at += way * LINK;
        }
        let from = root.transform_point(REEL + vec3(0.0, -0.19, 0.0));
        match self.hook {
            None => {
                self.parts[5].pose =
                    root * Pose::from_parts(REEL + vec3(0.0, -0.235, -0.14), Quat::from_rotation_x(-0.10))
            }
            Some(h) => {
                let way = (h - from).normalize();
                self.parts[5].pose = Pose::from_parts(h - way * 0.45, Quat::from_rotation_arc(Vec3::NEG_Z, way));
                let end = h - way * 0.75;
                let far = end.distance(from);
                let n = self.parts.len() - LINE_AT;
                let used = (far / CORD).ceil().max(1.0);
                for k in 0..n {
                    let s = (k as f32 / used).min(1.0 - CORD / far);
                    self.parts[LINE_AT + k].pose = line(from.lerp(end, s), end);
                }
            }
        }
    }
}
impl World {
    /// Uno fermo a mezz'aria, per guardarlo.
    pub fn spawn_kite(&mut self, at: Vec3, yaw: f32, tilt: Vec3, hook: Option<Vec3>) {
        let k = Kite::new(at, yaw, tilt, hook, &mut self.ids);
        self.kites.push(k);
    }
    pub(super) fn run_kites(&mut self) {
        for k in &mut self.kites {
            k.parts.iter_mut().for_each(|b| b.prev = b.pose);
            k.t += super::DT;
            k.place();
        }
    }
}
