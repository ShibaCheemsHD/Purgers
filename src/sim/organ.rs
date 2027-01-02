//! L'Organo: due mantici con quindici canne montati sulle spalle. Agganciano da soli i nemici attorno e tirano un razzo a
//! testa; chi li porta ha le mani libere e continua a sparare. Se non c'è nessuno aspettano, fino a `WAIT` secondi.
use super::flayed::flat;
use super::model::{add, both, bx, cap, disc};
use super::soil::Scar;
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

/// Quante canne, e quanti secondi per montarlo, tra un razzo e l'altro, e per farlo sparire.
pub const PIPES: usize = 15;
pub const RAISE: f32 = 0.70;
const EACH: f32 = 0.11;
const FOLD: f32 = 0.45;
/// Per quanto resta in spalla ad aspettare bersagli.
const WAIT: f32 = 12.0;
/// Fin dove aggancia, ogni quanto prende un nemico nuovo, e da quanto deve averlo preso per tirargli.
const REACH: f32 = 46.0;
const CATCH: f32 = 0.05;
const SURE: f32 = 0.30;
/// Fin dove uno scoppio uccide, e fin dove ferisce.
const CORE: f32 = 1.9;
pub const R: f32 = 3.6;
const DEEP: f32 = 0.55;
const FIST: Shot = Shot { way: Way::Burst, radius: 0.55, wide: 1.0, power: 9.0, force: 9.0, pierce: 3.0, crack: 1.8, heat: 0.3 };
/// Le canne dalla testa verso fuori, quelle dietro e quelle davanti.
const HIGH: [[f32; 4]; 2] = [[1.06, 0.94, 0.82, 0.70], [0.80, 0.70, 0.60, 0.50]];
pub const STEP: f32 = 0.170;
/// Il modello è disegnato più grande di quanto si porta.
pub const SCALE: f32 = 0.62;
/// Dove sta il mantice destro, da chi lo porta; il sinistro è il suo specchio.
const SEAT: Vec3 = vec3(0.50, 1.60, 0.24);

pub enum Sign {
    Open { at: Vec3 },
    Shot { at: Vec3, dir: Vec3, k: usize },
    /// `k`: quanto è grande rispetto a quello di un razzo.
    Burst { at: Vec3, k: f32 },
}
pub struct Rocket {
    pub k: usize,
    pub vel: Vec3,
    pub t: f32,
    /// Chi sta inseguendo, e dove va se non c'è più.
    prey: Option<u32>,
    /// Trasformato: in volo si divide in tre. Le figlie non scavano.
    split: bool,
    child: bool,
    pub goal: Vec3,
    pub body: Body,
}
/// Un nemico agganciato: chi è, e da quanti secondi.
pub struct Lock {
    pub id: u32,
    pub at: Vec3,
    pub t: f32,
}
pub struct Organ {
    pub who: usize,
    pub t: f32,
    /// Quanti ne sono partiti, e quando il prossimo può andare.
    pub gone: usize,
    next: f32,
    catch: f32,
    /// Da quando si sta ripiegando.
    fold: Option<f32>,
    pub locks: Vec<Lock>,
    pub racks: [Body; 2],
    /// Quelli ancora nelle canne e quelli in volo.
    pub rockets: Vec<Rocket>,
}
impl Organ {
    pub fn held(&self) -> bool {
        self.fold.is_none_or(|f| self.t < f + FOLD)
    }
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Le canne di un mantice (0 destro con sette, 1 sinistro con otto): piede e altezza.
pub fn pipes(side: usize) -> impl Iterator<Item = (Vec3, f32)> {
    let s = if side == 0 { 1.0 } else { -1.0 };
    (0..7 + side).map(move |j| {
        let (row, n) = (j / 4, j % 4);
        let x = (n as f32 - 1.5 + if row == 1 && side == 0 { 0.5 } else { 0.0 }) * STEP;
        (vec3(x * s, 0.0, if row == 0 { -0.085 } else { 0.085 }), HIGH[row][n])
    })
}
/// Il razzo `k` in che mantice sta, e in quale canna: partono uno per parte.
fn slot(k: usize) -> (usize, Vec3, f32) {
    let side = 1 - k % 2;
    let (at, high) = pipes(side).nth(k / 2).unwrap();
    (side, at, high)
}

fn small(lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    let shape = |p: Vec3| {
        let (m, d) = f(p / SCALE);
        (m, d * SCALE)
    };
    Grid::sculpt(lo * SCALE, hi * SCALE, 0.024, shape).stamp()
}
/// I due mantici, le bocche verso l'alto (+y).
pub fn racks() -> &'static [Grid; 2] {
    static ONE: OnceLock<[Grid; 2]> = OnceLock::new();
    ONE.get_or_init(|| {
        [0, 1].map(|side| {
            let shape = move |p: Vec3| {
                let mut o = add((0, 9.0), mat::CAST, bx(p, vec3(0.0, -0.08, 0.0), vec3(0.37, 0.13, 0.19), 0.04));
                o = add(o, mat::BRASS, bx(p, vec3(0.0, 0.07, 0.0), vec3(0.40, 0.03, 0.21), 0.02));
                for (k, (at, high)) in pipes(side).enumerate() {
                    let q = p - at;
                    let l = vec2(q.x, q.z).length();
                    let tube = both((l - 0.068).abs() - 0.018, (q.y - high * 0.5).abs() - high * 0.5);
                    o = add(o, if k % 2 == 1 { mat::STEEL } else { mat::BRASS }, tube);
                }
                add(o, mat::HIDE, bx(p, vec3(0.0, -0.27, 0.0), vec3(0.30, 0.08, 0.15), 0.05))
            };
            small(vec3(-0.48, -0.42, -0.30), vec3(0.48, 1.16, 0.30), shape)
        })
    })
}
/// Un razzo, la punta verso +y: una candela d'ottone con la testa accesa.
pub fn rocket() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        let shape = |p: Vec3| {
            let mut o = add((0, 9.0), mat::ARMOR, cap(p, vec3(0.0, -0.16, 0.0), vec3(0.0, 0.12, 0.0), 0.075, 0.075));
            o = add(o, mat::BRASS, cap(p, vec3(0.0, 0.14, 0.0), vec3(0.0, 0.30, 0.0), 0.075, 0.015));
            o = add(o, mat::STEEL, disc(p, vec3(0.0, 0.02, 0.0), Vec3::Y, 0.09, 0.03, 0.01));
            for k in 0..4 {
                let (s, c) = (k as f32 / 4.0 * TAU).sin_cos();
                let q = vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s);
                o = add(o, mat::STEEL, bx(q, vec3(0.11, -0.20, 0.0), vec3(0.06, 0.07, 0.012), 0.005));
            }
            add(o, mat::FIRE, disc(p, vec3(0.0, -0.25, 0.0), Vec3::Y, 0.05, 0.03, 0.01))
        };
        small(vec3(-0.22, -0.32, -0.22), vec3(0.22, 0.36, 0.22), shape)
    })
}

impl World {
    /// Monta l'Organo sulle spalle. Uno alla volta per ciascuno.
    pub fn call_organ(&mut self, who: usize) -> bool {
        if self.organs.iter().any(|o| o.who == who) {
            return false;
        }
        let at = self.players[who].pos + Vec3::Y;
        let mut body = |g: &Grid| {
            self.ids += 1;
            Body::new(self.ids, g.clone(), Pose::from_translation(at))
        };
        let racks = [0, 1].map(|k| body(&racks()[k]));
        let split = self.players[who].halo.blest(super::deck::Wonder::Organ);
        let rockets = (0..PIPES)
            .map(|k| Rocket { k, vel: Vec3::ZERO, t: 0.0, prey: None, split, child: false, goal: at, body: body(rocket()) })
            .collect();
        let mut o = Organ { who, t: 0.0, gone: 0, next: RAISE, catch: RAISE - SURE, fold: None, locks: vec![], racks, rockets };
        self.hoist(&mut o);
        o.racks.iter_mut().for_each(|b| b.prev = b.pose);
        o.rockets.iter_mut().for_each(|r| r.body.prev = r.body.pose);
        self.organs.push(o);
        self.ev.push(Ev::Organ(Sign::Open { at }));
        true
    }
    /// Un mantice per spalla, puntati in avanti e in su; salgono da dietro la schiena e ci tornano.
    fn hoist(&self, o: &mut Organ) {
        let p = &self.players[o.who];
        let out = ease(o.t / 0.40) * (1.0 - o.fold.map_or(0.0, |f| ease((o.t - f) / FOLD)));
        let turn = Quat::from_rotation_y(p.yaw);
        let mut set = [(Vec3::ZERO, Quat::IDENTITY); 2];
        for (side, b) in o.racks.iter_mut().enumerate() {
            let s = if side == 0 { 1.0 } else { -1.0 };
            // ogni razzo che parte spinge indietro la sua spalla
            let last = o.gone > 0 && slot(o.gone - 1).0 == side;
            let kick = if last { 0.13 * (1.0 - (o.t - o.next + EACH) / 0.20).clamp(0.0, 1.0).powi(2) } else { 0.0 };
            let lean = -FRAC_PI_2 + 0.86 + p.pitch.clamp(-0.4, 0.8) * 0.4 + (1.0 - out) * 1.5 + kick;
            let rot = turn * Quat::from_rotation_z(-0.16 * s) * Quat::from_rotation_x(lean);
            let at = p.pos + turn * (SEAT * vec3(s, 1.0, 1.0) + vec3(-0.25 * s, -0.55, 0.22) * (1.0 - out) + Vec3::Z * kick);
            b.prev = b.pose;
            b.pose = Pose::from_parts(at, rot);
            set[side] = (at, rot);
        }
        for r in o.rockets.iter_mut().filter(|r| r.k >= o.gone) {
            let (side, at, high) = slot(r.k);
            let (from, rot) = set[side];
            r.body.prev = r.body.pose;
            r.body.pose = Pose::from_parts(from + rot * (at + Vec3::Y * (high - 0.18)) * SCALE, rot);
        }
    }
    /// Aggancia e tira da solo: prima chi è vicino e davanti, un razzo a testa.
    fn aim_organ(&self, o: &mut Organ) {
        let p = &self.players[o.who];
        let left = PIPES - o.gone;
        o.locks.iter_mut().for_each(|l| l.t += DT);
        o.locks.retain_mut(|l| self.foe(l.id).map(|f| l.at = f.at).is_some());
        if o.t < o.catch || o.locks.len() >= left {
            return;
        }
        o.catch = o.t + CATCH;
        let eye = p.pos + Vec3::Y * 1.6;
        let front = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
        let fly = || o.rockets.iter().filter(|r| r.vel != Vec3::ZERO);
        let taken = |id: u32| o.locks.iter().any(|l| l.id == id) || fly().any(|r| r.prey == Some(id));
        // chi sta già sotto lo scoppio di un altro razzo viene per ultimo
        let shared = |p: Vec3| o.locks.iter().map(|l| l.at).chain(fly().map(|r| r.goal)).any(|g| g.distance(p) < R * 0.9);
        let worth = |at: Vec3| {
            let d = at - eye;
            let side = 1.0 - flat(d).normalize_or(front).dot(front);
            d.length() * (1.0 + 0.8 * side) + if shared(at) { 100.0 } else { 0.0 }
        };
        // addosso a chi lo porta no: scoppierebbe in faccia
        let near = self.foes().into_iter().filter(|f| (4.0..REACH).contains(&f.at.distance(eye)) && !taken(f.id));
        if let Some(f) = near.min_by(|a, b| worth(a.at).total_cmp(&worth(b.at))) {
            o.locks.push(Lock { id: f.id, at: f.at, t: 0.0 });
        }
    }

    pub(super) fn run_organs(&mut self, out: &mut Out) {
        for mut o in std::mem::take(&mut self.organs) {
            o.t += DT;
            let dead = self.players[o.who].hp <= 0.0;
            if o.fold.is_none() {
                self.aim_organ(&mut o);
                if o.gone >= PIPES && o.t > o.next + 0.15 || o.t > WAIT || dead {
                    o.fold = Some(o.t);
                    o.locks.clear();
                }
            }
            self.hoist(&mut o);
            if o.t >= o.next && o.locks.first().is_some_and(|l| l.t > SURE) {
                let l = o.locks.remove(0);
                let k = o.gone;
                o.gone += 1;
                o.next = o.t + EACH;
                let r = o.rockets.iter_mut().find(|r| r.k == k).unwrap();
                let dir = r.body.pose.rotation * Vec3::Y;
                (r.prey, r.goal, r.vel) = (Some(l.id), l.at, dir * 17.0);
                out.ev.push(Ev::Organ(Sign::Shot { at: r.body.pose.translation, dir, k }));
            }
            let gone = o.gone;
            let mut kids = vec![];
            for mut r in std::mem::take(&mut o.rockets) {
                if r.split && r.t > 0.26 {
                    r.split = false;
                    self.divide(&r, &mut kids, out);
                }
                if r.k >= gone || self.fly(&mut r, out) {
                    o.rockets.push(r);
                }
            }
            o.rockets.append(&mut kids);
            if !o.held() {
                o.rockets.retain(|r| r.k < gone);
            }
            if o.held() || !o.rockets.is_empty() {
                self.organs.push(o);
            }
        }
    }
    /// Un razzo ne diventa tre: le due figlie si aprono ai lati e vanno su altri due lì attorno.
    fn divide(&mut self, r: &Rocket, kids: &mut Vec<Rocket>, out: &mut Out) {
        let at = r.body.pose.translation;
        let side = flat(r.vel).cross(Vec3::Y).normalize_or(Vec3::X);
        let prey: Vec<_> = self.close(r.goal, 11.0, r.prey.unwrap_or(u32::MAX));
        let mut near: Vec<_> = prey.into_iter().filter(|f| f.at.distance(r.goal) > 1.6).collect();
        near.sort_by(|a, b| a.at.distance(r.goal).total_cmp(&b.at.distance(r.goal)));
        for (n, s) in [-1.0, 1.0].into_iter().enumerate() {
            self.ids += 1;
            let mut body = Body::new(self.ids, rocket().clone(), r.body.pose);
            body.prev = r.body.pose;
            let f = near.get(n);
            // senza nessun altro scoppiano ai lati dello stesso
            let goal = f.map_or(r.goal + side * s * 3.0, |f| f.at);
            kids.push(Rocket { k: r.k, vel: r.vel + side * s * 16.0, t: 0.13, prey: f.map(|f| f.id), split: false, child: true, goal, body });
        }
        out.ev.push(Ev::Organ(Sign::Shot { at, dir: r.vel.normalize_or(Vec3::Y), k: r.k + 3 }));
    }
    /// Sale dritto, poi piega sul bersaglio. Falso quando è scoppiato.
    fn fly(&mut self, r: &mut Rocket, out: &mut Out) -> bool {
        r.t += DT;
        if let Some(f) = r.prey.and_then(|id| self.foe(id)) {
            r.goal = f.at;
        }
        let at = r.body.pose.translation;
        let to = r.goal - at;
        let speed = (17.0 + 60.0 * r.t).min(52.0);
        // la virata si stringe col tempo: gira sempre abbastanza da arrivarci
        let turn = 1.0 - (-DT * (1.5 + 22.0 * r.t)).exp();
        // finché è lontano punta un po' sopra, e arriva dall'alto
        let aim = to + Vec3::Y * flat(to).length() * 0.45 * (1.0 - r.t).max(0.0);
        let dir = r.vel.normalize_or(Vec3::Y).lerp(aim.normalize_or(Vec3::NEG_Y), turn).normalize_or(Vec3::NEG_Y);
        r.vel = dir * speed;
        let step = speed * DT;
        // appena uscito non scoppia addosso a chi lo porta
        let hit = if r.t < 0.12 { step } else { self.look(at, dir, step + 0.3).0 };
        r.body.prev = r.body.pose;
        let next = at + dir * step.min(hit);
        r.body.pose = Pose::from_parts(next, Quat::from_rotation_arc(Vec3::Y, dir));
        if hit < step || to.length() < step + 0.5 || r.t > 3.0 {
            self.organ_burst(next, !r.child, out);
            return false;
        }
        true
    }
    fn organ_burst(&mut self, at: Vec3, dig: bool, out: &mut Out) {
        out.ev.push(Ev::Organ(Sign::Burst { at, k: if dig { 1.0 } else { 0.8 } }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.1));
        let floor = self.soil.at(at);
        if dig && at.y - floor < 1.2 {
            let mut scar = Scar { deep: DEEP, rim: 0.12, ..Default::default() };
            self.gash(&mut scar, at, 3.4, |p| {
                let l = p.distance(vec2(at.x, at.z));
                (ease((2.2 - l) / 2.0), ease((l - 1.6) / 0.6) * ease((3.0 - l) / 0.8))
            });
            self.meadow.kindle(at, 1.0);
        }
        let mut seen = BTreeMap::new();
        self.reap(
            &mut seen,
            6,
            |f| {
                let d = f.at - at;
                let l = (d.length() - f.r).max(0.0);
                let k = 1.0 - l / R;
                let v = flat(d).normalize_or(Vec3::X) * (2.0 + 6.0 * k) + Vec3::Y * (2.5 + 4.0 * k);
                (l < R).then(|| (if l < CORE { 2.2 } else { 0.7 * k + 0.2 }, v))
            },
            out,
        );
        for w in self.props.touched(at, FIST.crack) {
            let d = self.props[w].body.pose.translation - at;
            self.hit_prop(w, at, flat(d).normalize_or(Vec3::NEG_Y), &FIST, out);
        }
        self.maul_throats(at, 2.0, &FIST, 3, out);
        self.blast_portals(at, 2.0, &FIST, out);
        self.scour(at, 2.8, Vec3::Y, 6.0, |p| 1.8 - 0.5 * p.distance(at), out);
        self.gust(at, 0.5, R + 1.0, (6.0, 4.0));
        for i in 0..self.players.len() {
            let d = self.players[i].pos + Vec3::Y - at;
            if d.length() < 2.8 {
                self.bruise(i, flat(d).normalize_or(Vec3::X) * 5.0 + Vec3::Y * 3.0, 18.0, out);
            }
        }
    }
}
