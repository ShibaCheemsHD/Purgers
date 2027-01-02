//! Il Carro di fuoco: arriva da dietro, chi l'ha chiamato ci sale al volo e insieme travolgono tutto fino a dove si
//! era mirato. Poi il carro riparte per il cielo da solo. Restano due solchi che bruciano.
use super::flayed::flat;
use super::miracle::Leap;
use super::model::{add, both, bx, cap, disc, ell, groove, hoop};
use super::soil::Scar;
use super::voxel::{Grid, mat};
use super::{ARENA, Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{Mat3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Quanta strada fa con chi lo guida, al minimo e al massimo, e quanto è largo ciò che travolge.
pub const LONG: (f32, f32) = (12.0, 45.0);
pub const WIDE: f32 = 5.0;
/// Quanta rincorsa prende prima di raccogliere chi l'ha chiamato, e a che velocità corre.
const RUN: f32 = 14.0;
const SPEED: f32 = 31.0;
/// Secondi per sparire in cielo, e quelli per cui i solchi bruciano.
const AWAY: f32 = 1.3;
const BURN: f32 = 6.0;
const HIGH: f32 = 3.6;
/// Trasformato: secondi alla guida, quanto corre rispetto al solito, quanto sterza in un secondo.
const DRIVE: f32 = 6.0;
const EASY: f32 = 0.72;
const STEER: f32 = 2.1;
const MOST: usize = 10;
const DEEP: f32 = 0.34;
/// Dove stanno le ruote e dove i piedi di chi guida, col muso verso -z.
const WHEEL: Vec3 = vec3(1.28, 1.15, 0.25);
const FEET: Vec3 = vec3(0.0, 0.86, 0.55);
const FIST: Shot = Shot { way: Way::Burst, radius: 0.8, wide: 1.4, power: 14.0, force: 14.0, pierce: 5.0, crack: 0.0, heat: 0.4 };

pub enum Sign {
    Call { at: Vec3, dir: Vec3 },
    Mount { at: Vec3, dir: Vec3 },
    Leave { at: Vec3, dir: Vec3 },
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Come,
    Ride,
    Away,
}
pub struct Chariot {
    pub who: usize,
    pub phase: Phase,
    t: f32,
    /// Trasformato: lo si guida per `DRIVE` secondi.
    plus: bool,
    /// Metri dal punto in cui raccoglie chi l'ha chiamato, e dove finisce la corsa.
    pub far: f32,
    end: f32,
    from: Vec3,
    pub dir: Vec3,
    /// Fin dove ha già solcato la terra.
    cut: f32,
    scar: Scar,
    seen: BTreeMap<u32, u32>,
    /// La cassa, e le due ruote.
    pub bodies: Vec<Body>,
}
impl Chariot {
    pub fn pose(&self) -> Pose {
        self.bodies[0].pose
    }
}

/// La cassa: uno scudo curvo davanti con un occhio, sponde a lama, il timone col rostro; dietro è aperta.
fn case() -> Grid {
    let shape = |p: Vec3| {
        let l = vec2(p.x * 0.95, (p.z - 0.30).min(0.0) * 0.92).length();
        // le sponde sono alte davanti e scendono verso dietro
        let top = 1.95 - 0.95 * ((p.z + 0.75) / 1.6).clamp(0.0, 1.0).powf(0.8);
        let wall = both((l - 0.98).abs() - 0.07, both(p.y - top, 0.70 - p.y)).max(p.z - 0.95);
        let ribs = 0.05 * ((p.x.atan2(-p.z + 0.3)) * 9.0).sin().abs();
        let mut o = add((0, 9.0), mat::ARMOR, wall - ribs);
        o = add(o, mat::BRASS, both((l - 0.98).abs() - 0.12, (p.y - top).abs() - 0.07).max(p.z - 1.0));
        o = add(o, mat::CAST, bx(p, vec3(0.0, 0.76, 0.12), vec3(0.98, 0.09, 0.86), 0.05) + groove(p.x, 0.02, 0.03));
        o = add(o, mat::STEEL, cap(p, vec3(-1.45, 1.15, 0.25), vec3(1.45, 1.15, 0.25), 0.10, 0.10));
        // il timone, e in punta un rostro d'ottone
        o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.78, -0.4), vec3(0.0, 0.95, -2.3), 0.11, 0.09));
        o = add(o, mat::BRASS, cap(p, vec3(0.0, 0.95, -2.2), vec3(0.0, 1.05, -3.1), 0.24, 0.03));
        o = add(o, mat::BRASS, disc(p, vec3(0.0, 0.95, -2.18), Vec3::Z, 0.30, 0.09, 0.03));
        for s in [-1.0f32, 1.0] {
            o = add(o, mat::BRASS, cap(p, vec3(s * 0.75, 1.75, -0.55), vec3(s * 1.55, 2.45, 0.45), 0.10, 0.02));
            o = add(o, mat::BRASS, cap(p, vec3(s * 0.90, 1.45, -0.35), vec3(s * 1.65, 1.90, 0.75), 0.09, 0.02));
        }
        // l'occhio sullo scudo
        let e = p - vec3(0.0, 1.42, -0.72);
        o = add(o, mat::STEEL, ell(e, Vec3::ZERO, vec3(0.42, 0.30, 0.20)));
        let r = vec2(e.x, e.y).length();
        let ball = ell(e, vec3(0.0, 0.0, -0.10), vec3(0.28, 0.20, 0.18));
        add(o, if r < 0.07 { mat::DARK } else if r < 0.14 { mat::VISOR } else { mat::TAPE }, ball)
    };
    Grid::sculpt(vec3(-1.8, 0.5, -3.3), vec3(1.8, 2.6, 1.2), 0.055, shape).stamp()
}
/// Una ruota dentro l'altra, coi cerchioni pieni di occhi; l'asse è x.
fn wheel() -> Grid {
    let shape = |p: Vec3| {
        let r = vec2(p.y, p.z).length();
        let a = p.y.atan2(p.z);
        let mut o = add((0, 9.0), mat::CAST, hoop(p, Vec3::ZERO, Vec3::X, 1.02, 0.11));
        o = add(o, mat::BRASS, both((r - 1.10).abs() - 0.045, p.x.abs() - 0.13));
        o = add(o, mat::BRASS, hoop(p, Vec3::ZERO, vec3(0.0, 0.0, 1.0), 0.62, 0.05));
        let part = ((a / TAU * 8.0).fract() + 1.0).fract() - 0.5;
        o = add(o, mat::STEEL, both(both((part * r * TAU / 8.0).abs() - 0.045, p.x.abs() - 0.05), both(r - 1.0, 0.1 - r)));
        o = add(o, mat::BRASS, cap(p, vec3(-0.20, 0.0, 0.0), vec3(0.26, 0.0, 0.0), 0.20, 0.12));
        for k in 0..8 {
            let (s, c) = ((k as f32 + 0.5) / 8.0 * TAU).sin_cos();
            let e = p - vec3(0.10, s * 1.02, c * 1.02);
            o = add(o, if e.x > 0.045 { mat::FIRE } else { mat::TAPE }, e.length() - 0.085);
        }
        o
    };
    Grid::sculpt(vec3(-0.75, -1.22, -1.22), vec3(0.75, 1.22, 1.22), 0.05, shape).stamp()
}
pub fn grids() -> &'static [Grid; 2] {
    static ALL: OnceLock<[Grid; 2]> = OnceLock::new();
    ALL.get_or_init(|| {
        std::thread::scope(|s| {
            let (a, b) = (s.spawn(case), s.spawn(wheel));
            [a.join().unwrap(), b.join().unwrap()]
        })
    })
}

impl World {
    /// Fin dove arriverebbe il carro chiamato adesso verso `at`.
    pub fn chariot_end(&self, me: Vec3, at: Vec3) -> Vec3 {
        let d = flat(at - me);
        let end = me + d.normalize_or(Vec3::NEG_Z) * d.length().clamp(LONG.0, LONG.1);
        self.soil.on(end.clamp(vec3(8.0 - ARENA, -99.0, 8.0 - ARENA), vec3(ARENA - 8.0, 99.0, ARENA - 8.0)))
    }
    /// Chiama il carro: passa di qui e corre fino a `at`. Uno alla volta.
    pub fn call_chariot(&mut self, who: usize, at: Vec3) -> bool {
        if !self.chariots.is_empty() || self.players[who].leap.is_some() {
            return false;
        }
        let from = self.players[who].pos;
        let d = flat(self.chariot_end(from, at) - from);
        let dir = d.normalize_or(Vec3::NEG_Z);
        let [case, wheel] = grids();
        let bodies = [case, wheel, wheel]
            .into_iter()
            .map(|g| {
                self.ids += 1;
                Body::new(self.ids, g.clone(), Pose::from_translation(from))
            })
            .collect();
        let scar = Scar { deep: DEEP, rim: 0.05, ..Default::default() };
        let mut c = Chariot {
            who,
            phase: Phase::Come,
            t: 0.0,
            plus: self.players[who].halo.blest(super::deck::Wonder::Chariot),
            far: -RUN,
            end: d.length(),
            from,
            dir,
            cut: 0.0,
            scar,
            seen: BTreeMap::new(),
            bodies,
        };
        self.roll_on(&mut c, 0.0);
        c.bodies.iter_mut().for_each(|b| b.prev = b.pose);
        self.ev.push(Ev::Chariot(Sign::Call { at: c.from - dir * RUN, dir }));
        self.chariots.push(c);
        true
    }
    /// Mette cassa e ruote al loro posto, `up` metri sopra la terra.
    fn roll_on(&self, c: &mut Chariot, up: f32) {
        // arriva da destra curvando: dritto da dietro passerebbe in faccia a chi guarda
        let side = c.dir.cross(Vec3::Y);
        let on = |s: f32| self.soil.on(c.from + c.dir * s + side * 7.0 * ((-s - 1.6).max(0.0) / RUN).powi(2));
        let (nose, tail) = (on(c.far + 1.6), on(c.far - 1.6));
        let lift = if c.phase == Phase::Away { 0.85 * (c.t / AWAY).min(1.0) } else { 0.0 };
        let z = -((nose - tail).normalize_or(c.dir) + Vec3::Y * lift).normalize_or(c.dir);
        let x = Vec3::Y.cross(z).normalize_or(Vec3::X);
        let jolt = 0.05 * (c.far * 2.1).sin().abs();
        let rot = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)) * Quat::from_rotation_z(0.02 * (c.far * 1.3).sin());
        let at = (nose + tail) * 0.5 + Vec3::Y * (up + jolt);
        let spin = Quat::from_rotation_x(-c.far / 1.12);
        let side = |s: f32| {
            let flip = Quat::from_rotation_y(if s < 0.0 { std::f32::consts::PI } else { 0.0 });
            let spin = if s < 0.0 { spin.inverse() } else { spin };
            Pose::from_parts(at + rot * vec3(WHEEL.x * s, WHEEL.y, WHEEL.z), rot * flip * spin)
        };
        let all = [Pose::from_parts(at, rot), side(1.0), side(-1.0)];
        for (b, pose) in c.bodies.iter_mut().zip(all) {
            (b.prev, b.pose) = (b.pose, pose);
        }
    }

    pub(super) fn run_chariots(&mut self, out: &mut Out) {
        for mut c in std::mem::take(&mut self.chariots) {
            c.t += DT;
            let drive = c.plus && c.phase == Phase::Ride;
            c.far += SPEED * DT * if drive { EASY } else { 1.0 };
            if drive {
                self.steer(&mut c);
            }
            let up = if c.phase == Phase::Away { 26.0 * (c.t / AWAY).powi(2) } else { 0.0 };
            self.roll_on(&mut c, up);
            let seat = c.pose().transform_point(FEET);
            match c.phase {
                Phase::Come if c.far >= 0.0 => {
                    let p = &mut self.players[c.who];
                    // chi intanto è morto o è già per aria lo perde: il carro passa e se ne va
                    let on = p.hp > 0.0 && p.leap.is_none() && flat(p.pos - c.from).length() < 6.0;
                    if on {
                        p.fly = None;
                        p.leap = Some(Leap::Ride { seat });
                        out.ev.push(Ev::Chariot(Sign::Mount { at: seat, dir: c.dir }));
                    }
                    (c.phase, c.t) = (if on { Phase::Ride } else { Phase::Away }, 0.0);
                }
                Phase::Ride => {
                    self.players[c.who].leap = Some(Leap::Ride { seat });
                    self.trample(&mut c, out);
                    if c.far >= c.end {
                        self.furrow(&mut c, true);
                        let to = self.stand(c.from + c.dir * c.end);
                        let p = &mut self.players[c.who];
                        (p.leap, p.pos, p.vel) = (None, to + Vec3::Y * 0.3, c.dir * 7.0 + Vec3::Y * 3.0);
                        out.ev.push(Ev::Chariot(Sign::Leave { at: to, dir: c.dir }));
                        (c.phase, c.t) = (Phase::Away, 0.0);
                    }
                }
                _ => {}
            }
            if c.phase != Phase::Away || c.t < AWAY {
                self.chariots.push(c);
            }
        }
    }
    /// Gira verso dove guarda chi lo guida: la strada riparte da dove si è, nel verso nuovo.
    fn steer(&mut self, c: &mut Chariot) {
        let here = c.from + c.dir * c.far;
        let yaw = self.players[c.who].yaw;
        let (want, now) = ((-yaw.sin()).atan2(-yaw.cos()), c.dir.x.atan2(c.dir.z));
        let gap = (want - now + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
        let a = now + gap.clamp(-STEER * DT, STEER * DT);
        // un solco è dritto: se si gira troppo se ne comincia un altro
        c.dir = vec3(a.sin(), 0.0, a.cos());
        c.from = here - c.dir * c.far;
        let (nose, edge) = (here + c.dir * 7.0, ARENA - 8.0);
        let out = super::gloom::hold(nose, 0.0).distance(nose) > 0.5 || nose.x.abs().max(nose.z.abs()) > edge;
        // finito il tempo, o davanti al confine, si scende
        c.end = if c.t > DRIVE || out || self.players[c.who].hp <= 0.0 { c.far } else { c.far + 30.0 };
        // chi è già stato travolto e si rialza lo si riprende
        let now = self.tick;
        c.seen.retain(|_, t| now.wrapping_sub(*t) < 75);
    }
    /// Tutto ciò che sta davanti al carro: la gente vola di lato, i muri si aprono.
    fn trample(&mut self, c: &mut Chariot, out: &mut Out) {
        let (from, dir) = (c.from, c.dir);
        let right = dir.cross(Vec3::Y);
        let on = move |p: Vec3| vec2((p - from).dot(right), (p - from).dot(dir));
        let (far, floor) = (c.far, c.pose().translation.y);
        self.reap(
            &mut c.seen,
            MOST,
            |f| {
                let q = on(f.at);
                let near = q.x.abs() < WIDE * 0.5 + f.r && q.y > far - 3.0 && q.y < far + 3.6;
                let side = right * if q.x < 0.0 { -1.0 } else { 1.0 };
                (near && f.at.y < floor + HIGH + 1.0).then(|| (2.4, side * 6.0 + dir * 9.0 + Vec3::Y * 6.0))
            },
            out,
        );
        self.furrow(c, false);
        // le strutture ogni tre passi: in un passo si fa mezzo metro
        if self.tick % 3 == 0 {
            let nose = from + dir * (far + 2.6);
            let inside = move |p: Vec3| {
                let q = on(p);
                q.x.abs() < WIDE * 0.5 && q.y > far - 2.0 && q.y < far + 3.4 && p.y > floor + 0.1 && p.y < floor + HIGH
            };
            let away = move |p: Vec3| dir * 13.0 + right * on(p).x * 2.0 + Vec3::Y * 4.0;
            self.gouge(nose, WIDE, inside, away, out);
            self.scour(nose, WIDE * 0.5, dir, 5.0, |_| 2.0, out);
            self.maul_throats(nose, 2.2, &FIST, 4, out);
            self.blast_portals(nose, 2.4, &FIST, out);
        }
        if self.tick % 9 == 0 {
            self.meadow.kindle(from + dir * (far - 1.0), 1.0);
            out.ev.push(Ev::Sound(Snd::Flame, from + dir * far, 1.0));
        }
    }
    /// I due solchi, a tratti: scavare di continuo costerebbe a ogni passo.
    fn furrow(&mut self, c: &mut Chariot, last: bool) {
        const PIECE: f32 = 7.5;
        let to = c.far.min(c.end);
        if to - c.cut < if last { 1.0 } else { PIECE } {
            return;
        }
        let (from, dir) = (c.from, c.dir);
        let right = dir.cross(Vec3::Y);
        let mid = from + dir * (c.cut + to) * 0.5;
        let (a, b) = (c.cut, to);
        self.gash(&mut c.scar, mid, (b - a) * 0.5 + 2.6, |p| {
            let d = vec3(p.x - from.x, 0.0, p.y - from.z);
            let (x, y) = (d.dot(right), d.dot(dir));
            let l = (x.abs() - WHEEL.x).abs();
            if y < a - 0.6 || y > b + 0.6 { (0.0, 0.0) } else { (((0.62 - l) / 0.5).clamp(0.0, 1.0), 0.0) }
        });
        for s in [-1.0, 1.0] {
            let on = |y: f32| self.soil.on(from + dir * y + right * WHEEL.x * s);
            let (a, b) = (on(a), on(b));
            self.scorch(a, b, BURN);
        }
        c.cut = to;
    }
}
