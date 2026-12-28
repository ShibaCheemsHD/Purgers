//! Come vive la Macina. Da ruota insegue chi gioca e passa sopra a tutto; tre nodi di tendine la tengono in tensione, e a
//! ognuno che salta si deforma e sbanda. Al terzo il morso cede: la spina si raddrizza di colpo e cade sul dorso, lo stomaco
//! schizza avanti, legato alla bocca dal budello. Il millepiedi si rigira, corre allo stomaco ingoiando il budello, gli fa
//! un giro attorno, si morde la coda e si rialza. Si uccide in due modi: un miracolo nello stomaco mentre è fuori, o il
//! budello reciso mentre è teso, cioè da quando comincia a riavvolgersi a quando è di nuovo in piedi.
use super::flayed::{damp, flat};
use super::macina::{JOINT, KNOT, KNOTS, LINKS, PITCH, RING, WALK, shapes};
use super::voxel::{mat, raycast_world};
use super::{Body, DT, Ev, Group, Mode, Out, RAM, Rng, Shot, Snd, World, wrap};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Metri al secondo quando prende la rincorsa, e quando deve voltarsi.
const FAST: f32 = 10.5;
const SLOW: f32 = 4.6;
/// Radianti al secondo: lanciata curva poco, ed è così che la si schiva.
const TURN: (f32, f32) = (0.42, 1.15);
/// Quanto sta alta da terra una vertebra poggiata sulle sue spine.
const TREAD: f32 = 0.85;
/// Danni: travolto dalla ruota, frustato dalla spina che si apre, urtato dal millepiedi.
const PAIN: (f32, f32, f32) = (38.0, 24.0, 12.0);
/// Vita di un nodo e del budello teso: un colpo pesante, uno di Caldaia, un istante di fiamma.
const KNOT_HURT: (f32, f32, f32) = (0.34, 0.014, 0.006);
const CORD_HURT: (f32, f32, f32) = (0.50, 0.10, 0.012);
/// Quanto miracolo serve per strappare un nodo dalla ruota in corsa.
const JOLT: f32 = 0.9;
/// Quanto durano le fasi: aspetta di avere il morso in cima, si raddrizza, resta stordita, si rigira, stringe, si alza.
const WAIT: f32 = 2.8;
const OPEN: f32 = 0.85;
const DAZE: f32 = 2.2;
const FLIP: f32 = 1.5;
const CLAMP: f32 = 1.1;
const RISE: f32 = 1.7;
/// Quanto sta alta la ruota coricata.
const LAID: f32 = 1.25;
const SEEK: f32 = 5.4;
const LAP: f32 = 7.0;
/// Fra una vertebra che si affloscia e la prossima.
const FALL: f32 = 0.075;
/// Ogni quanto si segna un punto della scia che le vertebre seguono.
const MARK: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Roll,
    /// L'ultimo nodo è andato: ancora mezzo giro, e si apre.
    Snap,
    Burst,
    Daze,
    Flip,
    /// Corre allo stomaco.
    Seek,
    /// Gli gira attorno.
    Coil,
    /// Si morde la coda e gira il dorso in fuori.
    Clamp,
    Rise,
    Dying,
}
/// Dove prende un colpo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Shell(usize),
    Leg(usize),
    Knot(usize),
    Gut,
    Cord,
}
/// Come è morta.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    /// Un miracolo nello stomaco.
    Gut,
    /// Il budello reciso mentre si ricollegava.
    Cord,
}

pub struct Wheel {
    pub id: u32,
    links: Vec<Option<Body>>,
    /// Due per vertebra, destra e sinistra; testa e coda non ne hanno.
    legs: Vec<Option<Body>>,
    leg: Vec<f32>,
    knots: Vec<[Body; 2]>,
    /// Un nodo che cambia forma cambia anche nome, se no chi disegna non se ne accorge.
    spare: Vec<[u32; 2]>,
    /// Vita di ogni nodo; zero = strappato.
    pub knot: [f32; 3],
    hub: Option<Body>,
    mills: Vec<Body>,
    cord: Vec<Body>,
    /// Centro della ruota, o la testa quando cammina.
    pub pos: Vec3,
    /// Verso dove va: 0 = +z.
    pub way: f32,
    pub speed: f32,
    theta: f32,
    lean: f32,
    pub act: Act,
    pub t: f32,
    age: f32,
    /// La vertebra a terra quando si è aperta, e di quanto non era proprio sotto.
    pivot: (usize, f32),
    trail: VecDeque<Vec3>,
    lap: f32,
    /// Pose di partenza di un movimento che si fonde nel prossimo.
    from: Vec<Pose>,
    /// Lo stomaco: dov'è, come va, quanto è rotolato, quanto è coricato.
    pub gut: Vec3,
    fly: Vec3,
    spin: f32,
    tip: f32,
    grind: f32,
    /// Vita dello stomaco, che solo i miracoli toccano, e del budello, che si taglia solo teso.
    pub pool: f32,
    pub sinew: f32,
    jolt: f32,
    /// Quante volte si è già richiusa.
    pub rounds: usize,
    /// Quanti compagni ha travolto e quanti muri ha sfondato: è ciò che poi vomita.
    pub eaten: usize,
    pub rubble: usize,
    full: bool,
    pub end: Option<End>,
    pub alive: bool,
    pub mode: Mode,
    rest: f32,
    sore: f32,
    fallen: usize,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn blend(a: Pose, b: Pose, t: f32) -> Pose {
    Pose::from_parts(a.translation.lerp(b.translation, t), a.rotation.slerp(b.rotation, t))
}
fn step_of(k: usize) -> f32 {
    TAU * k as f32 / LINKS as f32
}

impl Wheel {
    fn new(at: Vec3, way: f32, mode: Mode, ids: &mut u32) -> Wheel {
        let mut make = |k: usize| {
            *ids += 1;
            Body::new(*ids, shapes()[k].clone(), Pose::identity())
        };
        let kind = |k: usize| match k {
            0 => 3,
            k if k == LINKS - 1 => 4,
            k if KNOTS.contains(&k) => 9,
            k => k % 3,
        };
        let links: Vec<_> = (0..LINKS).map(|k| Some(make(kind(k)))).collect();
        let limb = |k: usize| k > 1 && k < 2 * LINKS - 2;
        let id = links[0].as_ref().unwrap().id;
        let mut w = Wheel {
            id,
            links,
            legs: (0..2 * LINKS).map(|k| limb(k).then(|| make(6 + k % 2))).collect(),
            leg: vec![1.0; 2 * LINKS],
            knots: (0..3).map(|_| [make(10), make(10)]).collect(),
            spare: vec![[0; 2]; 3],
            knot: [1.0; 3],
            hub: Some(make(5)),
            mills: vec![make(12), make(12)],
            cord: vec![],
            pos: at + Vec3::Y * (RING + TREAD),
            way,
            speed: 0.0,
            theta: 0.0,
            lean: 0.0,
            act: Act::Roll,
            t: 0.0,
            age: 0.0,
            pivot: (0, 0.0),
            trail: VecDeque::new(),
            lap: 0.0,
            from: vec![],
            gut: at,
            fly: Vec3::ZERO,
            spin: 0.0,
            tip: 0.0,
            grind: 0.0,
            pool: 1.0,
            sinew: 1.0,
            jolt: 0.0,
            rounds: 0,
            eaten: 0,
            rubble: 0,
            full: true,
            end: None,
            alive: true,
            mode,
            rest: 0.0,
            sore: 0.0,
            fallen: 0,
        };
        for s in w.spare.iter_mut().flatten() {
            *ids += 1;
            *s = *ids;
        }
        w.gut = w.pos;
        w.place(&|_| at.y, ids);
        w.bodies_mut().for_each(|b| b.prev = b.pose);
        w
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        let one = self.links.iter().flatten().chain(self.legs.iter().flatten()).chain(self.knots.iter().flatten());
        one.chain(&self.hub).chain(&self.mills).chain(&self.cord)
    }
    fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        let one = self.links.iter_mut().flatten().chain(self.legs.iter_mut().flatten());
        one.chain(self.knots.iter_mut().flatten()).chain(&mut self.hub).chain(&mut self.mills).chain(&mut self.cord)
    }
    /// È in piedi e rotola.
    pub fn rolling(&self) -> bool {
        matches!(self.act, Act::Roll | Act::Snap)
    }
    /// Il budello è teso: adesso, e solo adesso, si può recidere.
    pub fn tense(&self) -> bool {
        matches!(self.act, Act::Coil | Act::Clamp | Act::Rise)
    }
    /// Il punto che i miracoli vedono, e quanto è grande: la ruota intera, o lo stomaco quando è fuori.
    pub fn target(&self) -> (Vec3, f32) {
        if self.rolling() { (self.pos, 3.9) } else { (self.gut, 1.6) }
    }
    pub fn broken(&self) -> usize {
        self.knot.iter().filter(|k| **k <= 0.0).count()
    }
    fn ahead(&self) -> Vec3 {
        vec3(self.way.sin(), 0.0, self.way.cos())
    }
    fn set(&mut self, act: Act) {
        (self.act, self.t) = (act, 0.0);
    }
    /// Dove sta il nodo `n`, dal lato `s`.
    pub fn on_knot(&self, n: usize, s: usize) -> Vec3 {
        self.knots[n][s].pose.transform_point(Vec3::X * 0.2)
    }
    pub fn link(&self, k: usize) -> Option<Vec3> {
        self.links[k].as_ref().map(|b| b.pose.translation)
    }
    /// Ciò che non si attraversa a piedi, per chi li ha a quota `foot`. In corsa invece travolge.
    pub fn girth(&self, foot: f32) -> impl Iterator<Item = (Vec3, f32)> {
        let still = self.act != Act::Dying && (!self.rolling() || self.speed < 2.0);
        let spine = self.links.iter().flatten().map(|b| (b.pose.translation, 1.25));
        let all = spine.chain(self.hub.iter().map(|b| (b.pose.translation, 1.7)));
        all.filter(move |(c, _)| still && c.y < foot + 2.6)
    }
    /// Un punto del budello, dalla bocca allo stomaco.
    pub fn on_cord(&self, s: f32) -> Vec3 {
        let (a, b) = self.ends();
        let belly = 4.0 * s * (1.0 - s);
        let sag = if self.tense() { 0.04 * (self.age * 60.0).sin() } else { -(a.y.min(b.y) - self.floor()).max(0.0) * 0.8 };
        a.lerp(b, s) + Vec3::Y * sag * belly
    }
    fn floor(&self) -> f32 {
        self.gut.y - 0.75
    }
    fn ends(&self) -> (Vec3, Vec3) {
        let a = self.links[0].as_ref().map_or(self.pos, |b| b.pose.transform_point(vec3(0.0, 0.0, -1.0)));
        (a, self.gut + (a - self.gut).normalize_or(Vec3::Y) * 0.8)
    }

    // ------------------------------------------------------------- i colpi

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Hit, Vec3, u8)> {
        let mut best: Option<(f32, Hit, Vec3, u8)> = None;
        if self.act == Act::Dying {
            return None;
        }
        let mut test = |b: &Body, r: f32, hit: Hit| {
            let c = b.pose.translation;
            let t = (c - o).dot(d).max(0.0);
            if (o + d * t).distance_squared(c) > r * r {
                return;
            }
            if let Some(h) = raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, hit, b.pose.rotation * h.normal, b.grid.get(h.cell)));
            }
        };
        self.links.iter().enumerate().for_each(|(k, b)| b.iter().for_each(|b| test(b, 3.4, Hit::Shell(k))));
        self.legs.iter().enumerate().for_each(|(k, b)| b.iter().for_each(|b| test(b, 2.8, Hit::Leg(k))));
        for (n, pair) in self.knots.iter().enumerate() {
            let hit = if self.knot[n] > 0.0 { Hit::Knot(n) } else { Hit::Shell(KNOTS[n]) };
            pair.iter().for_each(|b| test(b, 1.6, hit));
        }
        self.hub.iter().chain(&self.mills).for_each(|b| test(b, 3.0, Hit::Gut));
        self.cord.iter().for_each(|b| test(b, 2.0, Hit::Cord));
        // teso è sottile e si guarda da lontano: chi ci tira vicino lo prende
        if self.tense() && !self.cord.is_empty() {
            for p in (0..=12).map(|k| self.on_cord(k as f32 / 12.0)) {
                let t = (p - o).dot(d);
                if t > 0.0 && t < best.map_or(max, |b| b.0) && (o + d * t).distance(p) < 0.42 {
                    best = Some((t, Hit::Cord, -d, mat::MUSCLE_Z));
                }
            }
        }
        best
    }

    pub fn damage(&mut self, hit: Hit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        if !self.alive || self.act == Act::Dying {
            return;
        }
        let of = |h: (f32, f32, f32)| {
            // la Caldaia in pressione spinge fino a 3,6, ma resta un colpo leggero
            if shot.force > 4.5 {
                h.0
            } else if shot.heat > 0.0 {
                h.2
            } else {
                h.1 * (shot.power / 1.3)
            }
        };
        match hit {
            Hit::Knot(n) => {
                self.knot[n] -= of(KNOT_HURT);
                for b in &self.knots[n] {
                    out.ev.push(Ev::Dent { body: b.id, at, dir, deep: super::dent(shot.force) });
                }
                if self.knot[n] <= 0.0 {
                    self.untie(n, out);
                }
            }
            Hit::Cord if self.tense() => {
                self.sinew -= of(CORD_HURT);
                splash(at, dir, mat::MUSCLE_Z, out);
                if self.sinew <= 0.0 {
                    self.cut(at, out);
                }
            }
            // molle, il budello cede sotto il colpo e non si taglia
            Hit::Cord => {
                for b in &self.cord {
                    out.ev.push(Ev::Dent { body: b.id, at, dir, deep: 2.0 * super::dent(shot.force) });
                }
            }
            Hit::Gut => {
                if let Some(b) = &self.hub {
                    out.ev.push(Ev::Dent { body: b.id, at, dir, deep: 1.5 * super::dent(shot.force) });
                }
            }
            Hit::Shell(k) => chip(&mut self.links[k], at, dir, shot, out),
            Hit::Leg(k) => {
                self.leg[k] -= 2.5 * of(KNOT_HURT);
                chip(&mut self.legs[k], at, dir, shot, out);
                if self.leg[k] <= 0.0 {
                    self.shed_leg(k, dir, rng, out);
                }
            }
        }
    }
    /// Una costa spezzata: da ruota è un raggio in meno, da millepiedi una zampa in meno, e va più piano.
    fn shed_leg(&mut self, k: usize, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        let Some(b) = self.legs[k].take() else { return };
        out.ev.push(Ev::Severed(b.pose.translation));
        out.ev.push(Ev::Sound(Snd::Crack, b.pose.translation, 1.2));
        let ang = vec3(rng.s(), rng.s(), rng.s()) * 3.0;
        out.groups.push(Group { items: vec![(b.grid, b.pose)], links: vec![], vel: dir * 2.0 + self.ahead() * self.speed * 0.4, ang });
    }
    fn stride(&self) -> f32 {
        let all = (2 * LINKS - 4) as f32;
        0.45 + 0.55 * self.legs.iter().flatten().count() as f32 / all
    }
    fn reshape(&mut self, n: usize, shape: usize) {
        for (b, s) in self.knots[n].iter_mut().zip(&mut self.spare[n]) {
            b.grid = shapes()[shape].clone();
            std::mem::swap(&mut b.id, s);
        }
    }
    /// Un nodo si strappa: le funi si sfilacciano, e la ruota lì cede.
    fn untie(&mut self, n: usize, out: &mut Out) {
        self.knot[n] = 0.0;
        self.reshape(n, 11);
        for (s, b) in self.knots[n].iter().enumerate() {
            let at = b.pose.transform_point(Vec3::X * 0.25);
            out.ev.push(Ev::Severed(at));
            out.ev.push(Ev::Burst(at));
            if s == 0 {
                out.ev.push(Ev::Sound(Snd::Crack, at, 1.8));
                out.ev.push(Ev::Sound(Snd::Splat, at, 1.2));
            }
        }
        out.ev.push(Ev::Sound(Snd::Groan, self.pos, 1.8));
        self.speed *= 0.55;
        self.jolt = 0.0;
        let left = 3 - self.broken();
        if left == 0 && self.act == Act::Roll {
            self.set(Act::Snap);
        }
        out.ev.push(Ev::Label(match left {
            0 => "L'ultimo nodo: sta per aprirsi".into(),
            1 => "Un nodo solo tiene ancora la ruota".into(),
            _ => format!("Nodo strappato: ne restano {left}"),
        }));
    }
    /// Il budello teso si spezza: non arriva più niente a nessuno dei due, e muore lì.
    fn cut(&mut self, at: Vec3, out: &mut Out) {
        out.ev.push(Ev::Cut(at));
        for s in 0..=8 {
            splash(self.on_cord(s as f32 / 8.0), Vec3::Y, mat::MUSCLE_Z, out);
        }
        out.ev.push(Ev::Severed(at));
        out.ev.push(Ev::Burst(at));
        out.ev.push(Ev::Sound(Snd::Crack, at, 2.0));
        self.cord.clear();
        self.die(End::Cord, out);
    }
    fn die(&mut self, end: End, out: &mut Out) {
        if self.act == Act::Dying {
            return;
        }
        self.end = Some(end);
        self.set(Act::Dying);
        out.ev.push(Ev::Died(self.gut, false));
        out.ev.push(Ev::Sound(Snd::Roar, self.gut, 1.6));
        out.ev.push(Ev::Sound(Snd::Groan, self.pos, 2.0));
    }
    /// Un miracolo. In corsa la scuote, e se basta le strappa un nodo; con lo stomaco fuori lo uccide.
    pub fn smite(&mut self, by: f32, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        if !self.alive || self.act == Act::Dying {
            return;
        }
        if self.rolling() {
            self.jolt += by;
            self.lean += 0.12 * rng.s();
            if self.jolt > JOLT
                && self.sore <= 0.0
                && let Some(n) = (0..3).find(|n| self.knot[*n] > 0.0)
            {
                self.sore = 1.2;
                self.untie(n, out);
            }
            return;
        }
        self.pool -= by;
        splash(self.gut + Vec3::Y * 0.8, dir, mat::MUSCLE, out);
        if self.pool <= 0.0 {
            self.cord.clear();
            self.die(End::Gut, out);
        }
    }

    // --------------------------------------------------------------- la posa

    /// Le vertebre in cerchio, nel piano dato da `m`; `turn` le gira attorno alla spina: 0 = dorso in fuori.
    fn ring(&self, m: Quat, mid: Vec3, turn: f32) -> Vec<Pose> {
        let link = |k: usize| {
            let a = step_of(k) + self.theta;
            // dove un nodo è saltato la ruota rientra
            let soft: f32 = (0..3)
                .filter(|n| self.knot[*n] <= 0.0)
                .map(|n| (-(k as f32 - KNOTS[n] as f32).powi(2) / 2.5).exp())
                .sum();
            let r = RING - 0.42 * soft;
            Pose::from_parts(mid + m * vec3(0.0, a.cos(), a.sin()) * r, m * Quat::from_rotation_x(a) * Quat::from_rotation_z(turn))
        };
        (0..LINKS).map(link).collect()
    }
    /// La spina che si raddrizza: la vertebra a terra sta ferma, e la curva si perde da lì verso i due capi.
    fn whip(&self, u: f32, floor: &dyn Fn(Vec3) -> f32) -> Vec<Pose> {
        let (k0, off) = self.pivot;
        let m = Quat::from_rotation_y(self.way);
        let base = self.pos.with_y(floor(self.pos));
        let bend = (1.0 - u) * TAU / LINKS as f32;
        let turn = |j: f32| PI + off * (1.0 - u) + j * bend;
        let mut at = vec![Vec3::ZERO; LINKS];
        for way in [1.0f32, -1.0] {
            let mut p = Vec3::ZERO;
            let mut k = k0 as i32;
            while (0..LINKS as i32).contains(&(k + way as i32)) {
                let a = turn((k - k0 as i32) as f32 + 0.5 * way);
                p += vec3(0.0, -a.sin(), a.cos()) * PITCH * way;
                k += way as i32;
                at[k as usize] = p;
            }
        }
        (0..LINKS)
            .map(|k| {
                let q = base + m * at[k];
                let low = base.y + (floor(q) - base.y) * u;
                Pose::from_parts(q.with_y(low + TREAD + at[k].y.max(0.0)), m * Quat::from_rotation_x(turn(k as f32 - k0 as f32)))
            })
            .collect()
    }
    /// Il punto della scia a `s` metri dalla testa.
    fn sample(&self, s: f32) -> Vec3 {
        let head = self.trail.front().map_or(0.0, |p| flat(self.pos - *p).length());
        if s <= head {
            let way = self.trail.front().map_or(Vec3::ZERO, |p| flat(*p - self.pos).normalize_or_zero());
            return self.pos + way * s;
        }
        let i = (s - head) / MARK;
        let n = i as usize;
        match (self.trail.get(n), self.trail.get(n + 1)) {
            (Some(a), Some(b)) => a.lerp(*b, i.fract()),
            _ => self.trail.back().copied().unwrap_or(self.pos),
        }
    }
    fn walk(&self, floor: &dyn Fn(Vec3) -> f32) -> Vec<Pose> {
        let link = |k: usize| {
            let s = k as f32 * PITCH;
            let on = |s: f32| {
                let p = self.sample(s.max(0.0));
                let rise = if self.act == Act::Seek { 0.5 * (1.0 - s / 3.0).max(0.0).powi(2) } else { 0.0 };
                p.with_y(floor(p) + WALK + rise + 0.09 * (self.age * 7.0 - s * 1.1).sin())
            };
            let d = (on(s - 0.5) - on(s + 0.5)).normalize_or(self.ahead());
            Pose::from_parts(on(s), Quat::from_rotation_y((-d.x).atan2(-d.z)) * Quat::from_rotation_x(d.y.clamp(-0.7, 0.7).asin()))
        };
        (0..LINKS).map(link).collect()
    }
    /// Il piano della ruota mentre si rialza: 0 = coricata, 1 = in piedi.
    fn plane(&self, up: f32) -> Quat {
        Quat::from_rotation_y(self.way) * Quat::from_rotation_z(FRAC_PI_2 * (1.0 - up) + self.lean)
    }
    fn place(&mut self, floor: &dyn Fn(Vec3) -> f32, ids: &mut u32) {
        if self.act == Act::Dying {
            return;
        }
        let t = self.t;
        // le vertebre, e quanto le coste stringono: 1 = raggi, 0 = zampe
        let (spine, grip) = match self.act {
            Act::Roll | Act::Snap => (self.ring(self.plane(1.0), self.pos, 0.0), 1.0),
            Act::Burst => {
                let u = (t / OPEN).clamp(0.0, 1.0);
                (self.whip(u * u, floor), 1.0 - u)
            }
            Act::Daze => (self.whip(1.0, floor), 0.0),
            Act::Flip => {
                let mut all = self.whip(1.0, floor);
                for (k, p) in all.iter_mut().enumerate() {
                    // parte dalla testa e corre fino alla coda
                    let u = smooth((t / FLIP) * 2.0 - k as f32 / LINKS as f32);
                    p.translation.y += (WALK - TREAD) * u + 0.7 * (u * PI).sin();
                    p.rotation = p.rotation * Quat::from_rotation_z(PI * u);
                }
                (all, 0.0)
            }
            Act::Seek | Act::Coil => (self.walk(floor), 0.0),
            Act::Clamp => {
                let u = smooth(t / CLAMP);
                let mid = self.gut.with_y(self.floor() + WALK + (LAID - WALK) * u);
                let to = self.ring(self.plane(0.0), mid, -FRAC_PI_2 * (1.0 - u));
                let k = smooth(t / 0.5);
                (self.from.iter().zip(to).map(|(a, b)| blend(*a, b, k)).collect(), u)
            }
            Act::Rise => {
                let u = smooth(t / RISE);
                (self.ring(self.plane(u), self.pos, 0.0), 1.0)
            }
            Act::Dying => unreachable!(),
        };
        let flail = matches!(self.act, Act::Burst | Act::Daze | Act::Flip) as u32 as f32;
        for (k, at) in spine.iter().enumerate() {
            if let Some(b) = &mut self.links[k] {
                b.pose = *at;
            }
            for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
                let Some(b) = &mut self.legs[2 * k + i] else { continue };
                let beat = self.age * 9.0 - k as f32 * 0.9 + if i == 0 { 0.0 } else { PI };
                let step = (0.16 + 0.18 * beat.sin().max(0.0), 0.40 * beat.cos());
                // sul dorso annaspa, ogni zampa per conto suo
                let own = (k * 7 + i * 3) as f32;
                let wild = (0.35 + 0.30 * (self.age * 6.0 + own).sin(), 0.45 * (self.age * 5.0 + own * 1.7).sin());
                let free = (step.0 + (wild.0 - step.0) * flail, step.1 + (wild.1 - step.1) * flail);
                let (fold, sway) = (free.0 + (-0.32 - free.0) * grip, free.1 * (1.0 - grip));
                let turn = Quat::from_rotation_z(side * fold) * Quat::from_rotation_x(sway);
                b.pose = *at * Pose::from_parts(JOINT * vec3(side, 1.0, 1.0), turn);
            }
        }
        for (n, pair) in self.knots.iter_mut().enumerate() {
            let at = spine[KNOTS[n]];
            pair[0].pose = at * Pose::from_parts(KNOT, Quat::IDENTITY);
            pair[1].pose = at * Pose::from_parts(KNOT * vec3(-1.0, 1.0, 1.0), Quat::from_rotation_y(PI));
        }
        // lo stomaco: dentro la ruota gira con lei; fuori rotola per conto suo e si corica
        let turn = match self.act {
            Act::Roll | Act::Snap => self.plane(1.0) * Quat::from_rotation_x(self.theta),
            Act::Rise => self.plane(smooth(t / RISE)) * Quat::from_rotation_x(self.theta),
            Act::Clamp => {
                let was = self.lay();
                was.slerp(self.plane(0.0) * Quat::from_rotation_x(self.theta), smooth(t / CLAMP))
            }
            _ => self.lay(),
        };
        // in gola freme: di più quando sta per vomitare
        let gag = if self.act == Act::Daze { 0.05 * (self.age * 31.0).sin() } else { 0.0 };
        // stretto dalla spina si solleva, prima ancora che la ruota si alzi
        let hold = if self.act == Act::Clamp { (LAID - 0.78) * smooth(t / CLAMP) } else { 0.0 };
        let hub = Pose::from_parts(self.gut + Vec3::Y * (gag + hold), turn);
        self.hub.iter_mut().for_each(|b| b.pose = hub);
        for (i, b) in self.mills.iter_mut().enumerate() {
            let q = Quat::from_rotation_y(PI * i as f32) * Quat::from_rotation_x(self.grind);
            b.pose = hub * Pose::from_parts(Vec3::ZERO, q);
        }
        // il budello, dalla bocca allo stomaco
        let (a, b) = self.ends();
        let n = if self.rolling() || a.distance(b) < 0.9 { 0 } else { (a.distance(b) / 2.1).ceil() as usize };
        self.cord.truncate(n);
        while self.cord.len() < n {
            *ids += 1;
            self.cord.push(Body::new(*ids, shapes()[8].clone(), Pose::from_parts(a, Quat::IDENTITY)));
        }
        for i in 0..n {
            let (p, q) = (self.on_cord(i as f32 / n as f32), self.on_cord((i + 1) as f32 / n as f32));
            let fresh = self.cord[i].pose.rotation == Quat::IDENTITY;
            let at = Pose::from_parts((p + q) * 0.5, Quat::from_rotation_arc(Vec3::Z, (q - p).normalize_or(Vec3::Z)));
            self.cord[i].pose = at;
            if fresh {
                self.cord[i].prev = at;
            }
        }
    }
    fn lay(&self) -> Quat {
        Quat::from_rotation_y(self.way) * Quat::from_rotation_z(FRAC_PI_2 * smooth(self.tip)) * Quat::from_rotation_x(self.spin)
    }
}

/// Un colpo sull'osso: ne scheggia un poco, ma una vertebra non si consuma mai del tutto.
fn chip(to: &mut Option<Body>, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
    let Some(b) = to else { return };
    if shot.heat > 0.0 && shot.force < 1.0 {
        return;
    }
    let back = b.pose.rotation.inverse();
    let gone = b.grid.strike(b.pose.inverse_transform_point(at + dir * 0.02), back * dir, shot.radius, shot.power * 0.7, shot.pierce);
    if !gone.is_empty() {
        let cells = gone.iter().map(|(l, m)| (b.pose.transform_point(*l), *m)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.07, dir, force: shot.force.max(1.0) });
    }
}
fn splash(at: Vec3, dir: Vec3, m: u8, out: &mut Out) {
    let cells = (0..6).map(|k| (at + vec3((k as f32 * 2.4).sin(), 0.4 * k as f32 / 6.0, (k as f32 * 2.4).cos()) * 0.18, m)).collect();
    out.ev.push(Ev::Voxels { cells, size: 0.07, dir, force: 2.5 });
}

impl World {
    pub fn spawn_wheel(&mut self, at: Vec3, mode: Mode) {
        let at = self.soil.on(at);
        let d = self.players[self.nearest(at)].pos - at;
        self.wheels.push(Wheel::new(at, d.x.atan2(d.z), mode, &mut self.ids));
    }
    /// Botte ad area e lama: vedi `prick`.
    pub(super) fn prick_wheels(&mut self, hit: impl Fn(Vec3) -> Option<(f32, Vec3)>, out: &mut Out) {
        for i in 0..self.wheels.len() {
            let w = &self.wheels[i];
            if !w.alive || w.sore > 0.0 || w.act == Act::Dying {
                continue;
            }
            if w.tense()
                && let Some(p) = (0..=16).map(|k| w.on_cord(k as f32 / 16.0)).find(|p| hit(*p).is_some())
            {
                self.touch(w.id);
                self.wheels[i].cut(p, out);
                continue;
            }
            let near = |n: &usize| w.knot[*n] > 0.0 && w.act == Act::Roll && (0..2).any(|s| hit(w.on_knot(*n, s)).is_some());
            if let Some(n) = (0..3).find(near) {
                self.touch(w.id);
                let w = &mut self.wheels[i];
                w.sore = 0.4;
                w.knot[n] -= 0.5;
                if w.knot[n] <= 0.0 {
                    w.untie(n, out);
                }
            }
        }
    }

    pub(super) fn run_wheels(&mut self, out: &mut Out) {
        let mut all = std::mem::take(&mut self.wheels);
        for w in &mut all {
            w.bodies_mut().for_each(|b| b.prev = b.pose);
            if w.mode == Mode::Fight && w.alive {
                self.run_wheel(w, out);
            }
        }
        let dead: Vec<u32> = all.iter().filter(|w| !w.alive).map(|w| w.id).collect();
        dead.into_iter().for_each(|id| self.alms(id, super::miracle::ALMS[2]));
        all.retain(|w| w.alive);
        all.append(&mut self.wheels);
        self.wheels = all;
    }

    fn run_wheel(&mut self, w: &mut Wheel, out: &mut Out) {
        (w.t, w.age) = (w.t + DT, w.age + DT);
        (w.rest, w.sore) = (w.rest - DT, w.sore - DT);
        w.jolt = (w.jolt - 0.12 * DT).max(0.0);
        let who = self.nearest(w.pos);
        let p = &self.players[who];
        let (goal, there) = (p.pos, p.hp > 0.0 && !p.drop && p.leap.is_none());
        match w.act {
            Act::Roll | Act::Snap => self.trundle(w, goal, there, out),
            Act::Burst => {
                self.whipped(w, PAIN.1, 1.5, out);
                self.roll_over(w, out);
                if w.t > OPEN {
                    w.set(Act::Daze);
                    for k in (0..LINKS).step_by(2) {
                        out.ev.push(Ev::Dust(w.link(k).unwrap_or(w.pos), 1.6));
                    }
                    out.ev.push(Ev::Thud(w.pos, 2.0));
                    out.ev.push(Ev::Sound(Snd::Thud, w.pos, 2.4));
                    out.ev.push(Ev::Sound(Snd::Crumble, w.pos, 1.4));
                    out.ev.push(Ev::Label("Lo stomaco è fuori: un miracolo lo uccide".into()));
                }
            }
            Act::Daze => {
                self.roll_over(w, out);
                if w.t > DAZE {
                    w.set(Act::Flip);
                    out.ev.push(Ev::Sound(Snd::Roar, w.pos, 1.2));
                }
            }
            Act::Flip => {
                self.roll_over(w, out);
                if w.t > FLIP {
                    // da qui in poi le vertebre seguono la scia della testa
                    let spine: Vec<Vec3> = w.links.iter().flatten().map(|b| b.pose.translation).collect();
                    w.pos = spine[0];
                    w.trail.clear();
                    for i in 1..=((LINKS + 1) as f32 * PITCH / MARK) as usize {
                        let s = i as f32 * MARK / PITCH;
                        let k = (s as usize).min(LINKS - 2);
                        w.trail.push_back(spine[k].lerp(spine[k + 1], s - k as f32));
                    }
                    w.set(Act::Seek);
                }
            }
            Act::Seek | Act::Coil => {
                self.roll_over(w, out);
                let d = flat(w.pos - w.gut);
                let (far, away) = (d.length(), d.normalize_or(-w.ahead()));
                // un campo che da lontano porta dritto allo stomaco, e da vicino gli gira attorno
                let round = away.cross(Vec3::Y);
                let want = (round + away * ((RING - far) * 0.8).clamp(-2.5, 1.5)).normalize_or(round);
                let quick = w.stride() * if w.act == Act::Coil { LAP } else { SEEK };
                w.speed += (quick - w.speed) * damp(3.0, DT);
                let to = want.x.atan2(want.z);
                w.way = wrap(w.way + wrap(to - w.way).clamp(-3.2 * DT, 3.2 * DT));
                w.pos += w.ahead() * w.speed * DT;
                while flat(w.pos - *w.trail.front().unwrap()).length() > MARK {
                    let last = *w.trail.front().unwrap();
                    w.trail.push_front(last + flat(w.pos - last).normalize_or_zero() * MARK);
                    w.trail.truncate(((LINKS + 2) as f32 * PITCH / MARK) as usize);
                }
                if self.tick % 11 == 0 {
                    let k = (self.rng.f() * LINKS as f32) as usize % LINKS;
                    let at = w.link(k).unwrap_or(w.pos);
                    out.ev.push(Ev::Sound(Snd::Thud, at, 0.45));
                    out.ev.push(Ev::Dust(self.soil.on(at), 0.5));
                }
                self.whipped(w, PAIN.2, 1.5, out);
                if w.act == Act::Seek && (far - RING).abs() < 0.6 && w.t > 0.3 {
                    w.set(Act::Coil);
                    w.lap = 0.0;
                    out.ev.push(Ev::Sound(Snd::Groan, w.gut, 1.6));
                    out.ev.push(Ev::Label("Si sta ricollegando: recidi il budello".into()));
                } else if w.act == Act::Coil {
                    w.lap += w.speed * DT;
                    if w.lap > TAU * RING - 0.4 {
                        w.from = w.links.iter().flatten().map(|b| b.pose).collect();
                        // si rialzerà già rivolta verso chi gioca
                        let (e, r) = (goal - w.gut, flat(w.pos - w.gut));
                        w.way = e.x.atan2(e.z);
                        let r = Quat::from_rotation_y(-w.way) * r;
                        w.theta = r.z.atan2(-r.x);
                        w.lean = 0.0;
                        w.set(Act::Clamp);
                        out.ev.push(Ev::Sound(Snd::Crack, w.pos, 1.6));
                    }
                }
            }
            Act::Clamp => {
                if w.t > CLAMP {
                    w.pos = self.soil.on(w.gut) + Vec3::Y * LAID;
                    w.gut = w.pos;
                    w.set(Act::Rise);
                    out.ev.push(Ev::Sound(Snd::Roar, w.gut, 1.4));
                }
            }
            Act::Rise => {
                let u = smooth(w.t / RISE);
                let base = self.soil.at(w.gut);
                w.pos = w.gut.with_y(base + LAID * (1.0 - u) + (RING + TREAD) * (u * FRAC_PI_2).sin());
                w.gut = w.pos;
                if self.tick % 8 == 0 {
                    out.ev.push(Ev::Dust(w.gut.with_y(base), 1.2));
                }
                if w.t > RISE {
                    // i nodi ricrescono, ma ogni volta uno di meno
                    w.rounds += 1;
                    for n in 0..3usize.saturating_sub(w.rounds).max(1) {
                        w.knot[n] = 1.0;
                        w.reshape(n, 10);
                    }
                    (w.sinew, w.speed, w.lean, w.full) = (1.0, 0.0, 0.0, true);
                    w.cord.clear();
                    w.set(Act::Roll);
                    out.ev.push(Ev::Label("La Macina si è richiusa".into()));
                }
            }
            Act::Dying => return self.wither(w, out),
        }
        if w.act != Act::Dying {
            let soil = &self.soil;
            w.place(&|p| soil.at(p), &mut self.ids);
        }
    }

    /// Rotola verso chi gioca e passa sopra a quello che trova.
    fn trundle(&mut self, w: &mut Wheel, goal: Vec3, there: bool, out: &mut Out) {
        let hurt = w.broken() as f32;
        let d = flat(goal - w.pos);
        let off = if there { wrap(d.x.atan2(d.z) - w.way) } else { 0.5 };
        // sbagliata la mira tira dritto per un po', poi frena e si volta
        let lined = off.abs() < 0.75;
        let past = !lined && d.length() < 13.0;
        let snap = w.act == Act::Snap;
        let quick = if snap || lined || past { FAST } else { SLOW } * (1.0 - 0.15 * hurt.min(2.0));
        w.speed += (quick - w.speed) * damp(if quick > w.speed { 0.75 } else { 1.3 }, DT);
        let k = ((w.speed - SLOW) / (FAST - SLOW)).clamp(0.0, 1.0);
        let most = (TURN.1 + (TURN.0 - TURN.1) * k) * if past || snap { 0.15 } else { 1.0 };
        let turn = off.clamp(-most, most) * (w.speed / SLOW).min(1.0);
        w.way = wrap(w.way + turn * DT);
        // ogni nodo perso la fa sbandare di più
        let sway = [0.015, 0.08, 0.16, 0.24][w.broken()] * (w.age * (2.2 + 0.5 * hurt)).sin();
        w.way = wrap(w.way + sway * 0.8 * DT);
        w.lean += (sway - turn * 0.22 - w.lean) * damp(4.0, DT);
        let (fwd, side) = (w.ahead(), w.ahead().cross(Vec3::Y));
        w.pos += (fwd * w.speed + side * sway * 2.0) * DT;
        let was = w.theta;
        w.theta += w.speed / (RING + TREAD) * DT;
        w.grind -= (0.9 + w.speed * 0.45) * DT;
        // l'altezza la dà la vertebra più bassa: dove la ruota rientra, zoppica
        let ground = [0.0, 1.5, -1.5].map(|s| self.soil.at(w.pos + fwd * s)).into_iter().fold(f32::MIN, f32::max);
        let low = w.ring(w.plane(1.0), Vec3::ZERO, 0.0).iter().map(|p| p.translation.y).fold(f32::MAX, f32::min);
        w.pos.y += (ground + TREAD - low - w.pos.y) * damp(20.0, DT);
        w.gut = w.pos;
        let foot = w.pos.with_y(ground);
        let beat = 3.0 + hurt;
        if (w.theta * beat) as i32 != (was * beat) as i32 && w.speed > 1.5 {
            out.ev.push(Ev::Thud(foot, 0.35 + 0.05 * w.speed));
            out.ev.push(Ev::Dust(foot - fwd, 0.8 + 0.08 * w.speed));
            out.ev.push(Ev::Sound(if hurt > 0.0 { Snd::Crumble } else { Snd::Thud }, foot, 0.5 + 0.08 * w.speed));
        }
        // muri, alberi, case: li apre dal davanti, a più altezze
        if self.tick % 4 == 0 && w.speed > 1.0 {
            let high = [0.9, 2.9, 5.0, 7.2][(self.tick / 4 % 4) as usize];
            let reach = RING + 0.7;
            let far = (reach * reach - (high - reach).powi(2)).max(0.0).sqrt();
            let mut hit = false;
            for s in [-0.8, 0.8] {
                let at = foot + Vec3::Y * high + fwd * far + side * s;
                for i in self.props.touched(at, 1.0) {
                    if self.chisel(i, at, fwd, &Shot { force: w.speed, ..RAM }, out) {
                        self.ask(i, at);
                        hit = true;
                    }
                }
            }
            if hit {
                w.speed *= 0.93;
                w.rubble += 1;
                out.ev.push(Ev::Sound(Snd::Crumble, foot + fwd * far + Vec3::Y * high, 1.0));
            }
        }
        // chi sta sotto: i suoi compagni li macina, e li tiene nello stomaco
        let under = |p: Vec3| {
            let d = p - foot;
            d.dot(fwd).abs() < 2.1 && d.dot(side).abs() < 1.5 && d.y < 3.0
        };
        if self.tick % 3 == 0 && w.speed > 2.0 {
            for f in self.foes().into_iter().filter(|f| f.id != w.id && under(f.at)) {
                w.eaten += 1;
                self.harm(f, 3.0, fwd, 5.0, out);
                out.ev.push(Ev::Sound(Snd::Splat, f.at, 1.0));
            }
        }
        if w.speed > 2.0 {
            self.mangle(under, out);
        }
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if w.rest <= 0.0 && w.speed > 2.0 && p.hp > 0.0 && !p.drop && p.leap.is_none() && under(p.pos) {
                w.rest = 1.2;
                let s = if (p.pos - foot).dot(side) < 0.0 { -1.0 } else { 1.0 };
                out.hurt.push((side * s * 7.0 + fwd * 4.0 + Vec3::Y * 3.5, PAIN.0));
                self.wound(i, out);
                out.ev.push(Ev::Sound(Snd::Thud, self.players[i].pos, 1.6));
            }
        }
        // saltato l'ultimo nodo aspetta di avere il morso in cima: si apre in due metà uguali
        if snap {
            let bottom = (PI - w.theta).rem_euclid(TAU) / TAU * LINKS as f32;
            let k = (bottom.round() as usize) % LINKS;
            if (w.t > 0.5 && k.abs_diff(LINKS / 2) <= 1) || w.t > WAIT {
                w.pivot = (k, wrap(step_of(k) + w.theta - PI));
                w.fly = fwd * (w.speed * 0.6 + 7.0) + Vec3::Y * 4.5;
                (w.spin, w.tip, w.lean, w.pool, w.sinew) = (w.theta, 0.0, 0.0, 1.0, 1.0);
                w.set(Act::Burst);
                out.ev.push(Ev::Sound(Snd::Crack, w.pos, 2.4));
                out.ev.push(Ev::Sound(Snd::Whoosh, w.pos, 2.0));
                out.ev.push(Ev::Sound(Snd::Roar, w.pos, 1.8));
            }
        }
    }

    /// Lo stomaco per conto suo: vola, rimbalza, rotola sfondando ciò che trova, si corica e vomita.
    fn roll_over(&mut self, w: &mut Wheel, out: &mut Out) {
        w.grind -= 1.2 * DT;
        let flat_v = flat(w.fly);
        let high = 1.85 + (0.78 - 1.85) * smooth(w.tip);
        w.fly.y -= 16.0 * DT;
        w.gut += w.fly * DT;
        let floor = self.soil.at(w.gut) + high;
        if w.gut.y < floor {
            if w.fly.y < -3.0 {
                out.ev.push(Ev::Dust(w.gut, 2.0));
                out.ev.push(Ev::Thud(w.gut, 1.2));
                out.ev.push(Ev::Sound(Snd::Splat, w.gut, 1.6));
            }
            w.gut.y = floor;
            w.fly.y = if w.fly.y < -3.0 { -w.fly.y * 0.35 } else { 0.0 };
            w.fly -= flat(w.fly) * (0.75 * DT).min(1.0);
        }
        let quick = flat_v.length();
        w.spin += quick / 1.8 * DT;
        if quick > 2.0 && self.tick % 4 == 0 {
            let dir = flat_v / quick;
            let at = w.gut + dir * 1.6;
            for i in self.props.touched(at, 1.0) {
                if self.chisel(i, at, dir, &Shot { force: quick, ..RAM }, out) {
                    self.ask(i, at);
                    w.fly *= 0.70;
                    w.rubble += 1;
                }
            }
        }
        if quick < 2.2 {
            w.fly -= flat(w.fly) * (3.0 * DT).min(1.0);
            let was = w.tip;
            w.tip = (w.tip + DT / 0.7).min(1.0);
            if was < 1.0 && w.tip >= 1.0 {
                out.ev.push(Ev::Dust(w.gut, 1.6));
                out.ev.push(Ev::Sound(Snd::Thud, w.gut, 1.6));
            }
        }
        if w.full && w.tip >= 1.0 {
            w.full = false;
            self.retch(w, out);
        }
    }
    /// Fuori tutto: le macerie dei muri che ha sfondato, e chi ha ingoiato è ancora vivo.
    fn retch(&mut self, w: &mut Wheel, out: &mut Out) {
        let up = w.gut + Vec3::Y * 1.3;
        out.ev.push(Ev::Burst(up));
        out.ev.push(Ev::Sound(Snd::Splat, up, 2.0));
        out.ev.push(Ev::Sound(Snd::Steam, up, 1.2));
        for k in 0..(5 + w.rubble).min(12) {
            let a = k as f32 * 2.4;
            let m = [mat::STONE, mat::WOOD, mat::BONE, mat::STONE_B][k % 4];
            let size = vec3(0.25 + 0.30 * self.rng.f(), 0.16 + 0.16 * self.rng.f(), 0.2 + 0.2 * self.rng.f());
            let away = vec3(a.cos(), 0.0, a.sin());
            let vel = away * (2.0 + 3.0 * self.rng.f()) + Vec3::Y * (6.0 + 4.0 * self.rng.f());
            let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 6.0;
            let pose = Pose::from_parts(up + away * 0.4 + Vec3::Y * 0.1 * k as f32, Quat::from_rotation_y(a));
            out.groups.push(Group { items: vec![(super::crash::block(m, size), pose)], links: vec![], vel, ang });
        }
        for k in 0..w.eaten.min(6) {
            let a = k as f32 * 1.05 + 0.3;
            let away = vec3(a.cos(), 0.0, a.sin());
            self.spawn_flea(w.gut + away * 1.6, a, Mode::Fight);
            if let Some(f) = self.fleas.last_mut() {
                f.toss(away * 4.5 + Vec3::Y * 5.0, &mut self.rng);
            }
        }
        (w.eaten, w.rubble) = (0, 0);
    }
    /// Chi sta contro la spina mentre si muove: spinto via, e ferito.
    fn whipped(&mut self, w: &mut Wheel, dmg: f32, r: f32, out: &mut Out) {
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if w.rest > 0.0 || p.hp <= 0.0 || p.drop || p.leap.is_some() {
                continue;
            }
            let near = w.links.iter().flatten().map(|b| p.pos + Vec3::Y - b.pose.translation);
            let Some(d) = near.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared())) else { continue };
            if flat(d).length() < r && d.y.abs() < 2.2 {
                w.rest = 1.1;
                let push = flat(d).normalize_or(Vec3::X) * if dmg > 20.0 { 7.0 } else { 4.0 } + Vec3::Y * 2.0;
                out.hurt.push((push, dmg));
                self.wound(i, out);
            }
        }
    }
    /// Morta: lo stomaco va, e la spina si affloscia una vertebra dopo l'altra, dalla testa.
    fn wither(&mut self, w: &mut Wheel, out: &mut Out) {
        if let Some(mut hub) = w.hub.take() {
            let c = w.gut;
            if w.end == Some(End::Gut) {
                out.ev.push(Ev::Burst(c));
                out.ev.push(Ev::Sound(Snd::Boom, c, 1.0));
                out.ev.push(Ev::Sound(Snd::Splat, c, 2.2));
                let all: Vec<usize> = hub.grid.solid().collect();
                let mut left = 14;
                for cells in hub.grid.fracture(&all, true) {
                    let mid = hub.pose.transform_point(hub.grid.center(hub.grid.cell_of(cells[0])));
                    let away = (mid - c).normalize_or(Vec3::Y);
                    if cells.len() > 40 && left > 0 {
                        left -= 1;
                        let vel = away * (4.0 + 3.0 * self.rng.f()) + Vec3::Y * 4.0;
                        let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 6.0;
                        out.groups.push(Group { items: vec![(hub.grid.extract(&cells), hub.pose)], links: vec![], vel, ang });
                    } else {
                        let cells = cells.iter().map(|i| (hub.pose.transform_point(hub.grid.center(hub.grid.cell_of(*i))), hub.grid.cells[*i]));
                        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.08, dir: away, force: 4.0 });
                    }
                }
            } else {
                // senza budello lo stomaco è solo un sacco: cade e resta lì
                out.groups.push(Group { items: vec![(hub.grid, hub.pose)], links: vec![], vel: Vec3::ZERO, ang: Vec3::ZERO });
            }
            for b in w.mills.drain(..) {
                let vel = b.pose.rotation * Vec3::X * 3.0 + Vec3::Y * 2.0;
                out.groups.push(Group { items: vec![(b.grid, b.pose)], links: vec![], vel, ang: Vec3::X });
            }
        }
        while w.fallen < LINKS && w.t > 0.25 + w.fallen as f32 * FALL {
            let k = w.fallen;
            w.fallen += 1;
            let Some(b) = w.links[k].take() else { continue };
            let at = b.pose.translation;
            let mut g = Group { items: vec![(b.grid, b.pose)], links: vec![], vel: Vec3::NEG_Y, ang: vec3(self.rng.s(), 0.3 * self.rng.s(), self.rng.s()) };
            for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
                if let Some(l) = w.legs[2 * k + i].take() {
                    g.items.push((l.grid, l.pose));
                    g.links.push((0, g.items.len() - 1, JOINT * vec3(side, 1.0, 1.0), Vec3::ZERO));
                }
            }
            out.groups.push(g);
            out.ev.push(Ev::Sound(if k % 3 == 0 { Snd::Crumble } else { Snd::Crack }, at, 0.9));
            out.ev.push(Ev::Dust(self.soil.on(at), 1.0));
        }
        if w.fallen >= LINKS {
            w.alive = false;
        }
    }
}
