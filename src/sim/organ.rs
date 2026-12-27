//! L'Organo: sette canne in spalla, un accordo, sette razzi. Partono da soli uno dopo l'altro verso dove si sta
//! guardando, e ognuno si cerca un nemico diverso.
use super::flayed::flat;
use super::model::{add, both, bx, cap, disc, groove};
use super::soil::Scar;
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Input, Out, Shot, Snd, Way, World};
use bevy::math::{Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

/// Quante canne, e quanti secondi per montarlo, tra un razzo e l'altro, e per farlo sparire.
pub const PIPES: usize = 7;
pub const RAISE: f32 = 0.75;
const EACH: f32 = 0.13;
const FOLD: f32 = 0.45;
/// Quanto lontano dal punto guardato un razzo va a cercarsi un nemico.
const SEEK: f32 = 11.0;
/// Fin dove uno scoppio uccide, e fin dove ferisce.
const CORE: f32 = 1.9;
pub const R: f32 = 3.6;
const DEEP: f32 = 0.55;
const FIST: Shot = Shot { way: Way::Burst, radius: 0.55, wide: 1.0, power: 9.0, force: 9.0, pierce: 3.0, crack: 1.8, heat: 0.3 };
/// Altezza e posto di ogni canna, da sinistra a destra.
pub const HIGH: [f32; PIPES] = [0.66, 0.84, 1.02, 1.20, 1.06, 0.88, 0.70];
pub const STEP: f32 = 0.165;
/// Il modello è disegnato più grande di quanto si porta: a misura intera copriva mezza visuale.
pub const SCALE: f32 = 0.70;

pub enum Sign {
    Open { at: Vec3 },
    Shot { at: Vec3, dir: Vec3, k: usize },
    Burst { at: Vec3 },
}
pub struct Rocket {
    pub k: usize,
    pub vel: Vec3,
    t: f32,
    /// Chi sta inseguendo, e dove va se non c'è più.
    prey: Option<u32>,
    goal: Vec3,
    pub body: Body,
}
pub struct Organ {
    pub who: usize,
    pub t: f32,
    /// Quanti ne sono partiti.
    pub gone: usize,
    pub case: Body,
    /// Quelli ancora nelle canne e quelli in volo.
    pub rockets: Vec<Rocket>,
}
impl Organ {
    fn end() -> f32 {
        RAISE + EACH * PIPES as f32 + FOLD
    }
    /// Finché sta in spalla non si usano altre armi.
    pub fn held(&self) -> bool {
        self.t < Self::end()
    }
}
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub fn pipe(k: usize) -> Vec3 {
    vec3((k as f32 - 3.0) * STEP, 0.0, 0.0)
}

fn small(lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    let shape = |p: Vec3| {
        let (m, d) = f(p / SCALE);
        (m, d * SCALE)
    };
    Grid::sculpt(lo * SCALE, hi * SCALE, 0.024, shape).stamp()
}
/// La cassa con le canne, le bocche verso l'alto (+y) e la tastiera dietro.
pub fn case() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        let shape = |p: Vec3| {
            let mut o = add((0, 9.0), mat::CAST, bx(p, vec3(0.0, -0.08, 0.0), vec3(0.66, 0.16, 0.17), 0.04));
            o = add(o, mat::BRASS, bx(p, vec3(0.0, 0.10, 0.0), vec3(0.70, 0.03, 0.20), 0.02));
            o = add(o, mat::ARMOR, bx(p, vec3(0.0, -0.08, -0.17), vec3(0.50, 0.10, 0.03), 0.02));
            for (k, high) in HIGH.iter().enumerate() {
                let q = p - pipe(k);
                let l = vec2(q.x, q.z).length();
                let tube = both((l - 0.068).abs() - 0.018, (q.y - high * 0.5).abs() - high * 0.5);
                // la bocca da organo: un taglio sul davanti, col labbro sotto
                let lip = both(both(q.z + 0.03, (q.y - 0.30).abs() - 0.05), q.x.abs() - 0.045);
                o = add(o, if k % 2 == 1 { mat::STEEL } else { mat::BRASS }, tube.max(-lip) + groove(q.y - high * 0.72, 0.02, 0.01));
                o = add(o, mat::BRASS, both((l - 0.085).abs() - 0.022, (q.y - high).abs() - 0.025));
            }
            // la fascia che le tiene insieme, a punta come un frontone
            let top = 0.62 - p.x.abs() * 0.34;
            o = add(o, mat::BRASS, both((p.y - top).abs() - 0.045, both(p.x.abs() - 0.60, (p.z.abs() - 0.095).abs() - 0.02)));
            // chi lo porta lo vede da sotto: uno sfiato per canna, acceso dentro
            for k in 0..PIPES {
                let q = p - pipe(k) + Vec3::Y * 0.27;
                let l = vec2(q.x, q.z).length();
                o = add(o, mat::BRASS, both((l - 0.056).abs() - 0.016, q.y.abs() - 0.055));
                o = add(o, mat::FIRE, both(l - 0.042, (q.y - 0.02).abs() - 0.02));
            }
            add(o, mat::HIDE, cap(p, vec3(-0.40, -0.17, 0.17), vec3(0.40, -0.17, 0.17), 0.06, 0.06))
        };
        small(vec3(-0.80, -0.40, -0.30), vec3(0.80, 1.32, 0.30), shape)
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
    /// Monta l'Organo in spalla. Uno alla volta per ciascuno.
    pub fn call_organ(&mut self, who: usize) -> bool {
        if self.organs.iter().any(|o| o.who == who) {
            return false;
        }
        let at = self.players[who].pos + Vec3::Y;
        let mut body = |g: &Grid| {
            self.ids += 1;
            Body::new(self.ids, g.clone(), Pose::from_translation(at))
        };
        let case = body(case());
        let rockets = (0..PIPES)
            .map(|k| Rocket { k, vel: Vec3::ZERO, t: 0.0, prey: None, goal: at, body: body(rocket()) })
            .collect();
        let mut o = Organ { who, t: 0.0, gone: 0, case, rockets };
        self.hoist(&mut o);
        o.case.prev = o.case.pose;
        o.rockets.iter_mut().for_each(|r| r.body.prev = r.body.pose);
        self.organs.push(o);
        self.ev.push(Ev::Organ(Sign::Open { at }));
        true
    }
    /// Lo tiene sulla spalla destra, puntato in avanti e in su; cresce da dietro la schiena e ci torna.
    fn hoist(&self, o: &mut Organ) {
        let p = &self.players[o.who];
        let out = ease(o.t / 0.40) * (1.0 - ease((o.t - Organ::end() + FOLD) / FOLD));
        // ogni razzo che parte lo spinge indietro
        let beat = ((o.t - RAISE).max(0.0) / EACH).fract();
        let kick = if o.gone > 0 && o.gone < PIPES { 0.10 * (1.0 - beat).powi(2) } else { 0.0 };
        let turn = Quat::from_rotation_y(p.yaw);
        let lean = -FRAC_PI_2 + 0.60 + p.pitch.clamp(-0.4, 0.8) * 0.7 + (1.0 - out) * 1.7 + kick;
        let rot = turn * Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(lean);
        let at = p.pos + turn * vec3(0.62, 1.60 - 0.5 * (1.0 - out), 0.30 + 0.25 * (1.0 - out) + kick);
        o.case.prev = o.case.pose;
        o.case.pose = Pose::from_parts(at, rot);
        for r in o.rockets.iter_mut().filter(|r| r.k >= o.gone) {
            r.body.prev = r.body.pose;
            r.body.pose = Pose::from_parts(at + rot * (pipe(r.k) + Vec3::Y * (HIGH[r.k] - 0.18)) * SCALE, rot);
        }
    }
    /// Con l'Organo in spalla: parte un razzo per canna verso dove si guarda. Vero finché lo si porta.
    pub(super) fn play_organ(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let Some(n) = self.organs.iter().position(|o| o.who == i && o.held()) else { return false };
        let o = &self.organs[n];
        let k = o.gone;
        if k >= PIPES || o.t < RAISE + EACH * k as f32 {
            return true;
        }
        let far = self.players[i].pos + inp.ray_d * 40.0;
        let at = self.sight(i, inp.ray_o, inp.ray_d).map_or(self.soil.on(far), |s| s.0);
        // ognuno il suo: prima chi è più vicino al mirino e non ha già un razzo addosso
        let taken: Vec<u32> = o.rockets.iter().filter(|r| r.k < k).filter_map(|r| r.prey).collect();
        // vale tutta la linea dello sguardo: chi mira appena sopra le teste non deve tirare al prato dietro
        let eye = self.players[i].pos + Vec3::Y * 1.6;
        let line = at - eye;
        let off = |p: Vec3| {
            let u = ((p - eye).dot(line) / line.length_squared().max(1.0)).clamp(0.12, 1.0);
            p.distance(eye + line * u)
        };
        // e allargandosi: chi sta già sotto lo scoppio di un altro razzo viene per ultimo, i più vicini a te per primi
        let goals: Vec<Vec3> = o.rockets.iter().filter(|r| r.k < k).map(|r| r.goal).collect();
        let worth = |p: Vec3| {
            let shared = goals.iter().any(|g| g.distance(p) < R);
            off(p) + 0.25 * p.distance(eye) + if shared { 100.0 } else { 0.0 }
        };
        let near = self.foes().into_iter().filter(|f| off(f.at) < SEEK && !taken.contains(&f.id));
        let prey = near.min_by(|a, b| worth(a.at).total_cmp(&worth(b.at)));
        let a = k as f32 * 2.4;
        let spot = self.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * 1.5 * (k as f32).sqrt());
        let o = &mut self.organs[n];
        o.gone += 1;
        let r = o.rockets.iter_mut().find(|r| r.k == k).unwrap();
        let dir = r.body.pose.rotation * Vec3::Y;
        (r.prey, r.goal, r.vel) = (prey.map(|f| f.id), prey.map_or(spot, |f| f.at), dir * 17.0);
        out.ev.push(Ev::Organ(Sign::Shot { at: r.body.pose.translation, dir, k }));
        true
    }

    pub(super) fn run_organs(&mut self, out: &mut Out) {
        for mut o in std::mem::take(&mut self.organs) {
            o.t += DT;
            self.hoist(&mut o);
            let gone = o.gone;
            for mut r in std::mem::take(&mut o.rockets) {
                if r.k >= gone || self.fly(&mut r, out) {
                    o.rockets.push(r);
                }
            }
            if self.players[o.who].hp <= 0.0 {
                o.t = o.t.max(Organ::end());
                o.rockets.retain(|r| r.k < gone);
            }
            if o.held() || !o.rockets.is_empty() {
                self.organs.push(o);
            }
        }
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
            self.organ_burst(next, out);
            return false;
        }
        true
    }
    fn organ_burst(&mut self, at: Vec3, out: &mut Out) {
        out.ev.push(Ev::Organ(Sign::Burst { at }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.1));
        let floor = self.soil.at(at);
        if at.y - floor < 1.2 {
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
