//! Il demone: scheletro procedurale, danni per parte e reazioni.
//!
//! Le reazioni non sono animazioni scritte caso per caso. Nascono componendo regole:
//! la fisica del colpo (spinta, torsione), la funzione persa (appoggio, braccio, vista) e
//! l'azione che il demone stava facendo in quel momento.
use super::model::{P, PARTS, build_part};
use super::voxel::{Grid, mat};
use super::{Body, Ev, Group, Out, Rng, Shot, Snd, WallProbe};
use bevy::math::{EulerRot, IVec3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};

pub struct Part {
    pub body: Body,
    /// Rotazione rispetto al genitore (x avanti, y torsione, z di lato) e sua velocità.
    pub rot: Vec3,
    rv: Vec3,
    support: Vec<Vec3>,
    anchor0: usize,
    sockets0: Vec<(P, usize)>,
    pub n0: usize,
    /// Cubetti per fetta orizzontale da intero: un arto troppo assottigliato si spezza lì.
    slices0: Vec<usize>,
    /// Mano o piede: senza, l'arto è un moncone che non serve più a niente.
    tip0: usize,
    stump: bool,
    /// Tiene per poco: penzola senza forza per questi secondi, poi si stacca.
    loose: Option<f32>,
    /// L'articolazione ha ceduto: al prossimo controllo la parte cade.
    give: bool,
}

/// Quanto deve restare, nel punto più debole, perché la parte regga (1 = intera).
fn limit(p: P) -> f32 {
    match p {
        P::Torso => 0.0,
        P::Pelvis => 0.38,
        P::Head => 0.50,
        P::UpArmL | P::UpArmR => 0.52,
        P::ForeL | P::ForeR => 0.56,
        P::ThighL | P::ThighR => 0.44,
        P::ShinL | P::ShinR => 0.48,
    }
}
/// Secondi in cui penzola prima di staccarsi.
const HANG: f32 = 0.8;

fn tip(p: P, g: &Grid) -> usize {
    let y = match p {
        P::ForeL | P::ForeR => -0.62,
        P::ShinL | P::ShinR => -0.44,
        _ => return 0,
    };
    g.count_of(|_, q| q.y < y)
}

fn slices(g: &Grid) -> Vec<usize> {
    let mut v = vec![0; g.dims.y as usize];
    for i in g.solid() {
        v[g.cell_of(i).y as usize] += 1;
    }
    v
}

/// Il corpo è umido: il fuoco ci cammina più piano che sul legno.
const SPREAD: f32 = 0.22;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Idle,
    Stalk,
    Windup,
    Charge {
        dir: Vec3,
    },
    /// arm: -1 / +1, 0 = testata
    Swipe {
        arm: f32,
        hit: bool,
    },
    Stagger {
        dir: Vec3,
    },
    Stun,
    /// Sta cadendo o strisciando per inerzia. tilt = (in avanti, verso sinistra).
    Topple {
        tilt: Vec2,
    },
    Down {
        tilt: Vec2,
        dur: f32,
    },
    Rise,
    /// Si stringe il moncone o l'occhio con la mano rimasta.
    Clutch {
        hand: f32,
        eye: bool,
    },
    Headless {
        charging: bool,
    },
    /// In fiamme: corre alla cieca e mena le braccia.
    Ablaze,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gait {
    Biped,
    /// Una gamba sola più un braccio come stampella. side = gamba mancante.
    Tripod {
        side: f32,
        arm: f32,
    },
    /// Una gamba sola e nessun braccio.
    Hop {
        side: f32,
    },
    Crawl {
        arms: u8,
        only: f32,
    },
    Worm,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Dummy,
    Fight,
}

pub struct Demon {
    pub parts: [Option<Part>; 11],
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    kb: Vec3,
    pub tilt: Vec2,
    tilt_v: Vec2,
    pub y: f32,
    y_v: f32,
    yaw_v: f32,
    pub act: Act,
    pub t: f32,
    phase: f32,
    pub stagger: f32,
    pub mode: Mode,
    cool: f32,
    next_arm: f32,
    eyes0: [usize; 2],
    pub eyes: [bool; 2],
    noise: Vec3,
    pub rage: f32,
    /// Secondi prima che le fiamme lo facciano dimenare di nuovo.
    panic: f32,
    pub alive: bool,
    core0: usize,
    sacs0: usize,
    sacs: bool,
    /// Ultima reazione, in parole: si vede a schermo.
    pub last: String,
    pub arms_lost: [bool; 2],
    pub legs_lost: [bool; 2],
}

struct Targets {
    tilt: Vec2,
    rot: [Vec3; 11],
    k: f32,
}

fn damp(k: f32, dt: f32) -> f32 {
    1.0 - (-k * dt).exp()
}
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
fn flat(v: Vec3) -> Vec3 {
    vec3(v.x, 0.0, v.z)
}
fn side_name(s: f32) -> &'static str {
    if s < 0.0 { "sinistra" } else { "destra" }
}
fn idx(side: f32) -> usize {
    (side > 0.0) as usize
}

impl Demon {
    pub fn new(pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32) -> Demon {
        // Le griglie sono sempre uguali: le costruisco una volta sola.
        static MODEL: std::sync::OnceLock<Vec<Grid>> = std::sync::OnceLock::new();
        let model = MODEL.get_or_init(|| {
            std::thread::scope(|s| {
                let jobs: Vec<_> = PARTS.iter().map(|p| s.spawn(|| build_part(*p))).collect();
                jobs.into_iter().map(|j| j.join().unwrap()).collect()
            })
        });
        let parts = PARTS.map(|p| {
            let grid = model[p as usize].clone();
            *ids += 1;
            let near = |g: &Grid, c: Vec3, r: f32| g.count_of(|_, q| q.distance(c) < r);
            Some(Part {
                rot: Vec3::ZERO,
                rv: Vec3::ZERO,
                support: grid.extremes(),
                anchor0: near(&grid, Vec3::ZERO, p.joint_radius()),
                sockets0: PARTS
                    .iter()
                    .filter(|c| c.parent() == Some(p))
                    .map(|c| (*c, near(&grid, c.joint(), c.joint_radius())))
                    .collect(),
                n0: grid.count,
                slices0: slices(&grid),
                tip0: tip(p, &grid),
                stump: false,
                loose: None,
                give: false,
                body: Body::new(*ids, grid, Pose::identity()),
            })
        });
        let count = |p: P, f: &dyn Fn(u8, Vec3) -> bool| model[p as usize].count_of(f);
        let mut d = Demon {
            eyes0: [
                count(P::Head, &|m, p| m == mat::EYE && p.x < 0.0),
                count(P::Head, &|m, p| m == mat::EYE && p.x > 0.0),
            ],
            core0: count(P::Torso, &|m, _| m == mat::CORE),
            sacs0: count(P::Torso, &|m, _| m == mat::SAC),
            parts,
            pos,
            yaw,
            vel: Vec3::ZERO,
            kb: Vec3::ZERO,
            tilt: Vec2::ZERO,
            tilt_v: Vec2::ZERO,
            y: 1.45,
            y_v: 0.0,
            yaw_v: 0.0,
            act: Act::Idle,
            t: 0.0,
            phase: 0.0,
            stagger: 0.0,
            mode,
            cool: 1.0,
            next_arm: 1.0,
            eyes: [true; 2],
            noise: pos,
            rage: 0.0,
            panic: 0.0,
            alive: true,
            sacs: true,
            last: String::new(),
            arms_lost: [false; 2],
            legs_lost: [false; 2],
        };
        d.pose_parts();
        for p in d.parts.iter_mut().flatten() {
            p.body.prev = p.body.pose;
        }
        d
    }

    pub fn has(&self, p: P) -> bool {
        self.parts[p as usize].is_some()
    }
    /// La parte c'è e fa ancora il suo lavoro.
    pub fn works(&self, p: P) -> bool {
        self.parts[p as usize].as_ref().is_some_and(|q| !q.stump)
    }
    fn hand(&self, side: f32) -> bool {
        let (up, fore) = if side < 0.0 { (P::UpArmL, P::ForeL) } else { (P::UpArmR, P::ForeR) };
        self.works(fore) && !self.hanging(fore) && !self.hanging(up)
    }
    fn leg(&self, side: f32) -> bool {
        let (thigh, shin) = if side < 0.0 { (P::ThighL, P::ShinL) } else { (P::ThighR, P::ShinR) };
        self.works(shin) && !self.hanging(shin) && !self.hanging(thigh)
    }
    /// Attaccata per poco: non ubbidisce più.
    pub fn hanging(&self, p: P) -> bool {
        self.parts[p as usize].as_ref().is_some_and(|q| q.loose.is_some())
    }
    pub fn forward(&self) -> Vec3 {
        vec3(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }
    fn right(&self) -> Vec3 {
        vec3(self.yaw.cos(), 0.0, -self.yaw.sin())
    }
    pub fn blind(&self) -> bool {
        !self.eyes[0] && !self.eyes[1]
    }

    pub fn gait(&self) -> Gait {
        let arms = [self.hand(-1.0), self.hand(1.0)];
        let n = arms[0] as u8 + arms[1] as u8;
        let only = if arms[0] { -1.0 } else { 1.0 };
        match (self.leg(-1.0), self.leg(1.0)) {
            (true, true) => Gait::Biped,
            (false, false) if n > 0 => Gait::Crawl { arms: n, only },
            (false, false) => Gait::Worm,
            (l, _) => {
                let side = if l { 1.0 } else { -1.0 };
                if n == 0 {
                    Gait::Hop { side }
                } else if arms[idx(side)] {
                    Gait::Tripod { side, arm: side }
                } else {
                    Gait::Tripod { side, arm: -side }
                }
            }
        }
    }
    fn prone(&self) -> bool {
        matches!(self.gait(), Gait::Crawl { .. } | Gait::Worm)
    }

    fn set(&mut self, a: Act) {
        self.act = a;
        self.t = 0.0;
    }

    pub fn order_charge(&mut self, target: Vec3) {
        if self.alive && self.has(P::Head) && matches!(self.gait(), Gait::Biped) {
            let d = flat(target - self.pos).normalize_or(self.forward());
            self.yaw = (-d.x).atan2(-d.z);
            self.set(Act::Windup);
        }
    }

    pub fn hear(&mut self, p: Vec3) {
        self.noise = p;
    }

    // ------------------------------------------------------------------ danni

    /// Raggio contro tutte le parti: (distanza, parte, punto, normale).
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, P, Vec3, u8)> {
        let mut best: Option<(f32, P, Vec3, u8)> = None;
        for p in PARTS {
            let Some(part) = &self.parts[p as usize] else { continue };
            let lim = best.map_or(max, |b| b.0);
            if let Some(h) = super::voxel::raycast_world(&part.body.grid, &part.body.pose, o, d, lim) {
                let n = part.body.pose.rotation * h.normal;
                best = Some((h.t, p, n, part.body.grid.get(h.cell)));
            }
        }
        best
    }

    pub fn damage(&mut self, part: P, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        // 1. Scavo: una sfera nel punto colpito, su tutte le parti che tocca.
        let c = at + dir * shot.radius * 0.45;
        for p in PARTS {
            let Some(q) = &mut self.parts[p as usize] else { continue };
            let local = q.body.pose.inverse_transform_point(c);
            let d = q.body.pose.rotation.inverse() * dir;
            if shot.heat > 0.0 {
                q.body.grid.warm(local, shot.radius * 3.0, shot.heat);
            }
            let removed = q.body.grid.strike(local, d, shot.radius, shot.power, shot.pierce);
            if removed.is_empty() {
                continue;
            }
            q.support = q.body.grid.extremes();
            let pose = q.body.pose;
            out.ev.push(Ev::Voxels {
                cells: removed.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: q.body.grid.size,
                dir,
                force: shot.force,
            });
        }

        // 2. Contraccolpo: ogni arto è una molla e prende la torsione del punto colpito.
        let charging = matches!(self.act, Act::Charge { .. } | Act::Headless { charging: true });
        let f = shot.force.powf(0.6);
        self.recoil(part, at, dir * f, 1.0);
        let mass = 0.4
            + 0.6 * self.parts.iter().flatten().map(|p| p.body.grid.count).sum::<usize>() as f32
                / self.parts.iter().flatten().map(|p| p.n0).sum::<usize>().max(1) as f32;
        self.kb += flat(dir) * shot.force * 0.35 / mass * if charging { 0.35 } else { 1.0 };
        if charging && part.is_leg() {
            self.vel *= 1.0 - 0.05 * f;
        }

        // chi già penzola cede prima se lo si colpisce ancora
        if let Some(t) = self.parts[part as usize].as_mut().and_then(|q| q.loose.as_mut()) {
            *t -= 0.12;
        }

        // 3. Cosa si è staccato, poi le reazioni.
        let was = self.act;
        let speed = flat(self.vel).length();
        let lost = self.structure(dir, shot.force, rng, out);
        let react = Ctx { was, speed, dir, heavy: shot.force > 3.0 };
        let mut reacted = false;
        for p in &lost {
            reacted |= self.on_lost(*p, &react, rng, out);
        }
        if !self.alive {
            return;
        }
        reacted |= self.check_organs(&react, rng, out);
        if !self.alive || reacted {
            return;
        }

        // 4. Stordimento: si accumula e cala col tempo; testa e gambe contano di più.
        let w = match part {
            P::Head => 1.4,
            P::Torso | P::Pelvis => 0.8,
            _ if part.is_leg() => 1.0,
            _ => 0.5,
        };
        self.stagger += shot.force * w * if charging && !part.is_leg() { 0.45 } else { 1.0 };
        match self.act {
            Act::Stagger { .. } if self.stagger > 10.0 => {
                self.stagger = 0.0;
                self.set(Act::Stun);
                self.say(out, "Colpi pesanti di fila: stordito, barcolla sul posto");
                out.ev.push(Ev::Sound(Snd::Groan, self.pos, 0.8));
            }
            Act::Charge { .. } if self.stagger > 8.0 => {
                self.stagger = 2.0;
                if part.is_leg() {
                    self.say(out, "Colpito alla gamba in carica: inciampa");
                    self.set(Act::Topple { tilt: vec2(1.35, 0.0) });
                } else {
                    self.say(out, "Fermato in piena carica: la spinta si spezza");
                    self.vel *= 0.3;
                    self.set(Act::Stagger { dir: flat(dir) });
                }
            }
            Act::Idle | Act::Stalk | Act::Windup | Act::Swipe { .. } | Act::Clutch { .. } | Act::Ablaze
                if self.stagger > 8.0 && !self.prone() =>
            {
                self.stagger = 3.0;
                let msg = match self.act {
                    Act::Windup => "Interrotto mentre preparava la carica",
                    Act::Swipe { .. } => "Colpo interrotto a metà",
                    _ => "Contraccolpo: arretra e perde l'equilibrio",
                };
                self.say(out, msg);
                self.set(Act::Stagger { dir: flat(dir).normalize_or(-self.forward()) });
                out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.7));
            }
            _ => {}
        }
    }

    /// Fa avanzare il fuoco sul corpo. Restituisce dove far vedere le fiamme.
    pub fn blaze(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) -> Vec<Vec3> {
        let (mut flames, mut eaten, mut hot) = (vec![], false, 0);
        for q in self.parts.iter_mut().flatten().filter(|q| q.body.grid.burning()) {
            hot += q.body.grid.embers();
            let (at, gone) = q.body.grid.burn(dt, SPREAD);
            let pose = q.body.pose;
            flames.extend(at.iter().take(4).map(|p| pose.transform_point(*p)));
            if gone {
                q.support = q.body.grid.extremes();
                eaten = true;
            }
        }
        if !self.alive || flames.is_empty() {
            return flames;
        }
        let was = self.act;
        self.rage = self.rage.max(1.0);
        if hot > 120 && self.panic <= 0.0 {
            self.panic = 6.0;
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 1.0));
            let free = matches!(
                self.act,
                Act::Idle | Act::Stalk | Act::Windup | Act::Swipe { .. } | Act::Stagger { .. } | Act::Clutch { .. }
            );
            if self.prone() {
                self.say(out, "In fiamme a terra: si contorce mentre brucia");
                self.tilt_v += vec2(3.0, 5.0 * rng.s());
            } else if free && self.gait() == Gait::Biped {
                self.say(out, "Prende fuoco: corre alla cieca menando le braccia");
                self.set(Act::Ablaze);
            } else {
                self.say(out, "Prende fuoco: le fiamme gli mangiano la pelle");
            }
        }
        if eaten {
            let ctx = Ctx { was, speed: flat(self.vel).length(), dir: Vec3::NEG_Y, heavy: false };
            for p in self.structure(Vec3::NEG_Y, 0.5, rng, out) {
                self.on_lost(p, &ctx, rng, out);
            }
            if self.alive {
                self.check_organs(&ctx, rng, out);
            }
        }
        flames
    }

    fn recoil(&mut self, part: P, at: Vec3, push: Vec3, gain: f32) {
        let root = Quat::from_rotation_y(self.yaw);
        if part == P::Torso || part == P::Pelvis || gain < 1.0 {
            let r = at - self.waist();
            let t = root.inverse() * r.cross(push);
            self.tilt_v += vec2(-t.x, t.z) * 1.3 * gain;
            self.yaw_v += t.y * 2.2 * gain;
        }
        if part == P::Torso {
            return;
        }
        let parent_rot = self.parts[part.parent().unwrap() as usize].as_ref().map_or(root, |p| p.body.pose.rotation);
        let k = match part {
            P::Head => 14.0,
            P::Pelvis => 3.0,
            _ if part.is_leg() => 7.0,
            _ => 15.0,
        };
        if let Some(p) = &mut self.parts[part as usize] {
            let r = at - p.body.pose.translation;
            p.rv += parent_rot.inverse() * r.cross(push) * k * gain;
            p.rv = p.rv.clamp_length_max(16.0);
        }
        // il colpo risale lungo il corpo, smorzato
        self.recoil(part.parent().unwrap(), at, push, gain * 0.4);
    }

    pub fn waist(&self) -> Vec3 {
        vec3(self.pos.x, self.y, self.pos.z)
    }

    fn say(&mut self, out: &mut Out, s: &str) {
        self.last = s.to_string();
        out.ev.push(Ev::Label(s.to_string()));
    }

    /// Controlla cosa regge ancora. Restituisce le parti perse, solo quelle più in alto.
    fn structure(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) -> Vec<P> {
        let mut lost = Vec::new();
        for p in PARTS {
            self.weaken(p, dir, force, out);
        }
        for p in PARTS {
            let Some(part) = &self.parts[p as usize] else { continue };
            let g = &part.body.grid;
            let comps = g.components();
            let near =
                |cs: &[usize], c: Vec3, r: f32| cs.iter().filter(|&&i| g.center(g.cell_of(i)).distance(c) < r).count();
            let main = if p == P::Torso {
                (!comps.is_empty()).then_some(0)
            } else {
                comps
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (near(c, Vec3::ZERO, p.joint_radius()), i))
                    .max()
                    .filter(|(n, _)| *n * 4 >= part.anchor0)
                    // un cranio consumato per un quarto non regge più
                    .filter(|_| p != P::Head || g.count * 100 >= part.n0 * 74)
                    .map(|(_, i)| i)
            };
            // figli che non hanno più niente a cui attaccarsi
            let mut falling: Vec<(P, Option<usize>)> = Vec::new();
            for (c, n0) in &part.sockets0 {
                if !self.has(*c) {
                    continue;
                }
                let held = main.map_or(0, |m| near(&comps[m], c.joint(), c.joint_radius()));
                let give = self.parts[*c as usize].as_ref().is_some_and(|q| q.give);
                if give || held * 4 < *n0 {
                    let carrier = (0..comps.len())
                        .filter(|i| Some(*i) != main)
                        .map(|i| (near(&comps[i], c.joint(), c.joint_radius()), i))
                        .max()
                        .filter(|(n, _)| *n >= 12)
                        .map(|(_, i)| i);
                    falling.push((*c, carrier));
                }
            }
            if comps.len() <= 1 && main.is_some() && falling.is_empty() {
                continue;
            }

            let vel = self.vel + self.kb + dir * (1.2 + force * 0.5) + Vec3::Y * (1.2 + force * 0.25);
            let ang = Vec3::new(rng.s(), rng.s(), rng.s()) * (2.0 + force);
            let pose = part.body.pose;
            let mut group = Group { items: vec![], links: vec![], vel, ang };
            let mut slot = vec![None; comps.len()];
            let grid = &mut self.parts[p as usize].as_mut().unwrap().body.grid;
            for (i, cells) in comps.iter().enumerate() {
                if Some(i) == main {
                    continue;
                }
                if cells.len() < 40 {
                    let v = cells.iter().map(|&k| (pose.transform_point(grid.center(grid.cell_of(k))), grid.cells[k]));
                    out.ev.push(Ev::Voxels { cells: v.collect(), size: grid.size, dir, force });
                    for &k in cells {
                        grid.remove(k);
                    }
                } else {
                    slot[i] = Some(group.items.len());
                    let piece = grid.extract(cells);
                    group.items.push((piece, pose));
                }
            }
            if main.is_none() {
                self.parts[p as usize] = None;
                lost.push(p);
            } else {
                let part = self.parts[p as usize].as_mut().unwrap();
                part.support = part.body.grid.extremes();
            }
            for (c, carrier) in falling {
                if main.is_some() {
                    lost.push(c);
                }
                let at = carrier.and_then(|i| slot[i]);
                self.take_subtree(c, at, &mut group);
            }
            if !group.items.is_empty() {
                out.groups.push(group);
            }
        }
        for p in [P::ForeL, P::ForeR, P::ShinL, P::ShinR] {
            if let Some(q) = &mut self.parts[p as usize] {
                if !q.stump && tip(p, &q.body.grid) * 100 < q.tip0 * 40 {
                    q.stump = true;
                    lost.push(p);
                }
            }
        }
        lost
    }

    /// Quanto tiene una parte, 0..1, e dove è più debole: una fetta dell'arto o (None) l'articolazione.
    /// Conta anche quanto è consumata nel complesso: un arto crivellato cede prima.
    pub fn hold(&self, p: P) -> Option<(f32, Option<usize>)> {
        let part = self.parts[p as usize].as_ref()?;
        let parent = self.parts[p.parent()? as usize].as_ref()?;
        let near = |g: &Grid, c: Vec3| g.count_of(|_, q| q.distance(c) < p.joint_radius()) as f32;
        let socket = parent.sockets0.iter().find(|s| s.0 == p).map_or(1, |s| s.1).max(1) as f32;
        let mut worst = (near(&part.body.grid, Vec3::ZERO) / part.anchor0.max(1) as f32)
            .min(near(&parent.body.grid, p.joint()) / socket);
        let mut row = None;
        if p.is_arm() || p.is_leg() {
            let now = slices(&part.body.grid);
            let mut below = 0;
            for y in 1..now.len().saturating_sub(1) {
                below += now[y - 1];
                let k = now[y] as f32 / part.slices0[y].max(1) as f32;
                // sopra l'articolazione la fetta non porta peso
                let bears = part.body.grid.center(IVec3::new(0, y as i32, 0)).y < 0.0;
                if bears && now[y] > 0 && below >= 90 && k < worst {
                    (worst, row) = (k, Some(y));
                }
            }
        }
        let spent = 1.0 - part.body.grid.count as f32 / part.n0 as f32;
        Some((worst - if p == P::Head { 2.6 } else { 1.3 } * spent, row))
    }

    /// Una parte rimasta attaccata per troppo poco cede da sola: prima penzola, poi si stacca.
    /// Un colpo pesante la strappa subito.
    fn weaken(&mut self, p: P, dir: Vec3, force: f32, out: &mut Out) {
        let Some((hold, row)) = self.hold(p) else { return };
        let Some(part) = self.parts[p as usize].as_mut().filter(|_| hold < limit(p)) else { return };
        if force <= 3.0 && p != P::Pelvis {
            match part.loose {
                None => {
                    part.loose = Some(HANG);
                    out.ev.push(Ev::Sound(Snd::Crack, part.body.pose.translation, 0.6));
                    return;
                }
                Some(t) if t > 0.0 => return,
                _ => {}
            }
        }
        part.loose = None;
        // vicino all'articolazione si stacca intera, più giù si spezza lì
        let low = |y: &usize| part.body.grid.center(IVec3::new(0, *y as i32, 0)).y < -p.joint_radius();
        let Some(y) = row.filter(low) else {
            part.give = true;
            return;
        };
        let g = &mut part.body.grid;
        let cells: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y == y as i32).collect();
        let pose = part.body.pose;
        let gone = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
        out.ev.push(Ev::Voxels { cells: gone, size: g.size, dir, force });
        for i in cells {
            g.remove(i);
        }
    }

    /// Fa scorrere il tempo delle parti che penzolano; quando scade si staccano e il demone reagisce.
    fn hang(&mut self, dt: f32, rng: &mut Rng, out: &mut Out) {
        let mut due = false;
        for p in PARTS {
            let Some(part) = &mut self.parts[p as usize] else { continue };
            let Some(t) = &mut part.loose else { continue };
            // gocciola dallo strappo
            if (*t / 0.1).floor() != ((*t - dt) / 0.1).floor() {
                let at = part.body.pose.translation + vec3(rng.s(), rng.s(), rng.s()) * 0.08;
                let cells = vec![(at, mat::FLESH), (at + Vec3::Y * 0.04, mat::FLESH)];
                out.ev.push(Ev::Voxels { cells, size: part.body.grid.size, dir: Vec3::NEG_Y, force: 0.4 });
            }
            *t -= dt;
            due |= *t <= 0.0;
        }
        if due {
            let ctx = Ctx { was: self.act, speed: flat(self.vel).length(), dir: Vec3::NEG_Y, heavy: false };
            for p in self.structure(Vec3::NEG_Y, 0.5, rng, out) {
                self.on_lost(p, &ctx, rng, out);
            }
        }
    }

    fn take_subtree(&mut self, p: P, link: Option<usize>, group: &mut Group) {
        let Some(part) = self.parts[p as usize].take() else { return };
        let me = group.items.len();
        group.items.push((part.body.grid, part.body.pose));
        if let Some(parent) = link {
            group.links.push((parent, me, p.joint(), Vec3::ZERO));
        }
        for c in PARTS {
            if c.parent() == Some(p) {
                self.take_subtree(c, Some(me), group);
            }
        }
    }

    // --------------------------------------------------------------- reazioni

    /// Reagisce alla perdita di una parte. Il risultato dipende da `ctx`.
    fn on_lost(&mut self, p: P, ctx: &Ctx, rng: &mut Rng, out: &mut Out) -> bool {
        if !self.alive {
            return false;
        }
        let s = p.side();
        out.ev.push(Ev::Severed(self.waist()));
        out.ev.push(Ev::Sound(Snd::Crack, self.pos, 1.0));
        self.rage += 1.0;
        // quale lato sta girando verso il colpo: la massa persa sbilancia
        self.yaw_v += s * if ctx.heavy { 3.5 } else { 2.0 };

        let charging = matches!(ctx.was, Act::Charge { .. });
        let falling = matches!(self.act, Act::Topple { .. } | Act::Down { .. });

        if p == P::Torso {
            self.die(false, rng, out);
            return true;
        }
        if p == P::Head {
            self.eyes = [false; 2];
            if self.prone() || falling {
                self.say(out, "Testa staccata a terra: il corpo si spegne");
                self.die(false, rng, out);
            } else {
                self.set(Act::Headless { charging });
                self.say(
                    out,
                    if charging {
                        "Testa staccata in carica: il corpo continua a correre alla cieca"
                    } else {
                        "Testa staccata: il corpo mena colpi a caso prima di cadere"
                    },
                );
            }
            return true;
        }
        if p == P::Pelvis {
            self.legs_lost = [true; 2];
            self.set(Act::Topple { tilt: vec2(1.35, 0.0) });
            self.say(out, "Tagliato in due: il busto cade e si trascina");
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 1.0));
            return true;
        }
        if p.is_leg() {
            let first = !std::mem::replace(&mut self.legs_lost[idx(s)], true);
            if !first {
                return false; // era già un moncone: nessuna funzione nuova persa
            }
            let both = self.legs_lost[0] && self.legs_lost[1];
            let name = side_name(s);
            if matches!(self.act, Act::Headless { .. }) {
                self.die(false, rng, out);
                return true;
            }
            if self.prone() && falling || both && self.prone() && self.tilt.x > 1.0 {
                self.say(out, &format!("Persa anche la gamba {name} mentre era a terra: ora può solo strisciare"));
                return true;
            }
            if ctx.speed > 4.0 {
                // la velocità diventa scivolata
                let msg = format!("Gamba {name} persa in carica: si pianta a terra e scivola per inerzia");
                self.say(out, &msg);
                self.set(Act::Topple { tilt: vec2(1.35, -s * 0.35) });
                self.yaw_v += s * 2.5;
            } else if let Act::Swipe { arm, .. } = ctx.was {
                self.say(
                    out,
                    &format!("Gamba {name} persa mentre colpiva: lo slancio del braccio lo fa girare e cadere"),
                );
                self.yaw_v -= arm.signum() * 6.0;
                self.set(Act::Topple { tilt: vec2(0.6, -s * 1.2) });
            } else if both {
                self.say(out, "Persa l'ultima gamba: crolla in avanti sulle braccia");
                self.set(Act::Topple { tilt: vec2(1.35, 0.0) });
            } else {
                self.say(out, &format!("Gamba {name} persa da fermo: cade dal lato che non lo regge più"));
                self.set(Act::Topple { tilt: vec2(0.25, -s * 1.3) });
            }
            out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.9));
            return true;
        }

        // braccia
        let first = !std::mem::replace(&mut self.arms_lost[idx(s)], true);
        if !first {
            return false;
        }
        let name = side_name(s).replace('a', "o");
        let other = self.hand(-s);
        out.ev.push(Ev::Sound(Snd::Roar, self.pos, 0.8));
        if matches!(self.act, Act::Headless { .. }) || falling {
            self.say(out, &format!("Braccio {name} staccato: il corpo sussulta"));
            return true;
        }
        match ctx.was {
            Act::Swipe { arm, .. } if arm == s => {
                self.say(
                    out,
                    &format!("Braccio {name} staccato mentre colpiva: l'attacco va a vuoto e si gira su sé stesso"),
                );
                self.yaw_v -= s * 9.0;
                self.set(Act::Stagger { dir: self.right() * -s });
            }
            Act::Charge { dir } => {
                // non si ferma: sbanda verso il lato ferito
                self.say(out, &format!("Braccio {name} perso in carica: sbanda ma non si ferma"));
                let q = Quat::from_rotation_y(-s * 0.55);
                self.act = Act::Charge { dir: q * dir };
                self.tilt_v.y -= s * 5.0;
            }
            _ if self.prone() => {
                self.say(out, &format!("Braccio {name} perso mentre si trascinava: faccia a terra"));
                self.set(Act::Down { tilt: vec2(1.45, -s * 0.3), dur: 0.9 });
            }
            _ if matches!(self.gait(), Gait::Hop { .. }) => {
                self.say(out, "Persa la stampella: cade e resta su una gamba sola");
                self.set(Act::Topple { tilt: vec2(1.2, -s * 0.6) });
            }
            _ if other => {
                self.say(out, &format!("Braccio {name} perso: si stringe il moncone, poi si infuria"));
                self.tilt_v.y -= s * 3.5;
                self.set(Act::Clutch { hand: -s, eye: false });
            }
            _ => {
                self.say(out, "Senza braccia: gli resta solo caricare a testa bassa");
                self.set(Act::Stagger { dir: flat(ctx.dir).normalize_or(-self.forward()) });
            }
        }
        true
    }

    /// Organi dentro le parti: occhi, sacche, nucleo.
    fn check_organs(&mut self, ctx: &Ctx, rng: &mut Rng, out: &mut Out) -> bool {
        let mut reacted = false;
        if let Some(h) = &self.parts[P::Head as usize] {
            let n = [
                h.body.grid.count_of(|m, p| m == mat::EYE && p.x < 0.0),
                h.body.grid.count_of(|m, p| m == mat::EYE && p.x > 0.0),
            ];
            for i in 0..2 {
                if self.eyes[i] && n[i] * 100 < self.eyes0[i] * 40 {
                    self.eyes[i] = false;
                    reacted = true;
                    let s = if i == 0 { -1.0 } else { 1.0 };
                    if let Some(h) = &mut self.parts[P::Head as usize] {
                        h.rv += vec3(9.0, -s * 9.0, 0.0);
                    }
                    out.ev.push(Ev::Sound(Snd::Roar, self.pos, 1.0));
                    let stand = !self.prone() && !matches!(self.act, Act::Topple { .. } | Act::Down { .. });
                    if self.blind() {
                        self.say(out, "Accecato: ora attacca dove sente gli spari");
                        if matches!(ctx.was, Act::Charge { .. }) {
                            // tira dritto
                        } else if stand {
                            self.set(Act::Stagger { dir: flat(ctx.dir) });
                        }
                    } else {
                        self.say(out, "Occhi di un lato persi: si copre la faccia e da lì non vede");
                        let hand = if self.hand(s) { s } else { -s };
                        if stand && !matches!(ctx.was, Act::Charge { .. }) && self.hand(hand) {
                            self.set(Act::Clutch { hand, eye: true });
                        }
                    }
                }
            }
        }
        let Some(t) = &self.parts[P::Torso as usize] else { return true };
        let sacs = t.body.grid.count_of(|m, _| m == mat::SAC);
        let core = t.body.grid.count_of(|m, _| m == mat::CORE);
        let frac = t.body.grid.count as f32 / t.n0 as f32;
        if core * 100 < self.core0 * 55 {
            self.say(out, "Nucleo distrutto: il demone si sfascia");
            self.die(true, rng, out);
            return true;
        }
        if frac < 0.42 {
            self.say(out, "Torso consumato: crolla");
            self.die(false, rng, out);
            return true;
        }
        if self.sacs && sacs * 100 < self.sacs0 * 55 {
            self.sacs = false;
            reacted = true;
            // la schiena esplode e lo spinge in avanti
            let part = self.parts[P::Torso as usize].as_mut().unwrap();
            let c = vec3(-0.28, 0.9, 0.36);
            let pose = part.body.pose;
            let mut gone = part.body.grid.carve(c, 0.42, 3.0);
            gone.retain(|(_, m)| *m != mat::CORE);
            part.support = part.body.grid.extremes();
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: super::model::VOX,
                dir: -self.forward() + Vec3::Y,
                force: 7.0,
            });
            let at = pose.transform_point(c);
            out.ev.push(Ev::Burst(at));
            out.ev.push(Ev::Sound(Snd::Splat, at, 1.0));
            self.kb += self.forward() * 3.0;
            self.tilt_v.x += 5.0;
            let lost = self.structure(self.forward(), 6.0, rng, out);
            self.say(out, "Sacche scoppiate: l'esplosione gli apre la schiena e lo butta in avanti");
            if !self.prone() && !matches!(self.act, Act::Topple { .. } | Act::Down { .. }) {
                self.set(Act::Topple { tilt: vec2(1.3, 0.0) });
            }
            for p in lost {
                self.on_lost(p, ctx, rng, out);
            }
        }
        reacted
    }

    /// Da qui in poi il corpo è fisica vera. `burst`: le parti si separano tutte.
    pub fn die(&mut self, burst: bool, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.alive = false;
        let c = self.waist() + Vec3::Y * 0.4;
        out.ev.push(Ev::Died(c, burst));
        out.ev.push(Ev::Sound(if burst { Snd::Boom } else { Snd::Groan }, c, 1.0));
        let v = self.vel + self.kb;
        let mut group = Group { items: vec![], links: vec![], vel: v, ang: self.right() * -self.tilt_v.x };
        self.take_subtree(P::Torso, None, &mut group);
        for p in PARTS {
            self.take_subtree(p, None, &mut group); // orfani, se ce ne sono
        }
        if burst {
            for item in group.items {
                let d = (item.1.transform_point(item.0.centroid()) - c).normalize_or(Vec3::Y);
                out.groups.push(Group {
                    items: vec![item],
                    links: vec![],
                    vel: v + d * (4.0 + rng.f() * 3.0) + Vec3::Y * 3.0,
                    ang: vec3(rng.s(), rng.s(), rng.s()) * 8.0,
                });
            }
        } else {
            out.groups.push(group);
        }
    }

    // ------------------------------------------------------ mente e movimento

    pub fn update(&mut self, dt: f32, player: Vec3, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        for p in self.parts.iter_mut().flatten() {
            p.body.prev = p.body.pose;
        }
        self.hang(dt, rng, out);
        if !self.alive {
            return;
        }
        self.t += dt;
        self.cool -= dt;
        self.panic -= dt;
        self.stagger = (self.stagger - 1.8 * dt).max(0.0);

        let blind = self.blind();
        let mut goal = if blind { self.noise } else { player };
        if !blind && !(self.eyes[0] && self.eyes[1]) {
            // con un lato cieco sbaglia la mira
            let s = if self.eyes[0] { 1.0 } else { -1.0 };
            goal += self.right() * -s * 0.9;
        }
        let to = flat(goal - self.pos);
        let dist = to.length();
        let dir = to.normalize_or(self.forward());
        let gait = self.gait();
        let fight = self.mode == Mode::Fight;

        // velocità voluta, rapidità nel girarsi
        let mut want = Vec3::ZERO;
        let mut accel = 8.0;
        let mut turn = 0.0;
        match self.act {
            Act::Idle | Act::Stalk => {
                let speed = match gait {
                    Gait::Biped => 2.1 + self.rage.min(3.0) * 0.35,
                    Gait::Tripod { .. } => 1.5,
                    Gait::Hop { .. } => 1.0,
                    Gait::Crawl { arms: 2, .. } => 1.25 * (0.55 + 0.45 * (self.phase * 2.0).sin()),
                    Gait::Crawl { .. } => 0.7 * (0.5 + 0.5 * self.phase.sin()).powi(2) * 2.0,
                    Gait::Worm => 0.0,
                };
                turn = match gait {
                    Gait::Biped => 2.6,
                    Gait::Worm => 0.5,
                    _ => 1.4,
                };
                if fight {
                    self.act = Act::Stalk;
                    let reach = if self.prone() { 2.0 } else { 2.5 };
                    if dist > reach * 0.8 {
                        want = self.forward() * speed;
                    }
                    let facing = self.forward().dot(dir);
                    if dist < reach && facing > 0.6 && self.cool < 0.0 && gait != Gait::Worm {
                        let arm = self.pick_arm(gait);
                        self.set(Act::Swipe { arm, hit: false });
                    } else if gait == Gait::Biped && (5.5..24.0).contains(&dist) && facing > 0.9 && self.cool < 0.0 {
                        self.set(Act::Windup);
                    }
                } else {
                    self.act = Act::Idle;
                    turn *= 0.35;
                }
            }
            Act::Windup => {
                turn = 3.0;
                if self.t < dt * 1.5 {
                    out.ev.push(Ev::Sound(Snd::Roar, self.pos, 1.0));
                }
                if self.t > 0.75 {
                    self.set(Act::Charge { dir: self.forward() });
                }
            }
            Act::Charge { dir: d } => {
                // corregge poco la rotta: si può schivare
                let a = wrap((-dir.x).atan2(-dir.z) - (-d.x).atan2(-d.z));
                let steer = if blind || dist < 3.0 { 0.0 } else { a.clamp(-0.7 * dt, 0.7 * dt) };
                let d = Quat::from_rotation_y(steer) * d;
                self.act = Act::Charge { dir: d };
                want = d * 9.0;
                accel = 5.0;
                self.yaw += wrap((-d.x).atan2(-d.z) - self.yaw) * damp(8.0, dt);
                if dist < 1.5 && (player - self.pos).length() < 1.9 {
                    out.hurt.push((flat(player - self.pos).normalize_or(d) * 6.0 + d * 7.0 + Vec3::Y * 4.0, 45.0));
                    self.cool = 2.0;
                    self.set(Act::Stagger { dir: d });
                } else if self.t > 2.6 {
                    self.cool = 2.5;
                    self.set(Act::Stagger { dir: d });
                }
            }
            Act::Swipe { arm, hit } => {
                turn = if self.t < 0.4 { 2.5 } else { 0.4 };
                if self.t > 0.32 && self.t < 0.55 && !self.prone() {
                    want = self.forward() * 3.0;
                    accel = 14.0;
                }
                if self.t > 0.45 && !hit {
                    self.act = Act::Swipe { arm, hit: true };
                    out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.8));
                    let pd = flat(player - self.pos);
                    if pd.length() < 2.7 && self.forward().dot(pd.normalize_or(self.forward())) > 0.35 {
                        out.hurt.push((self.forward() * 7.0 - self.right() * arm * 3.0 + Vec3::Y * 2.5, 25.0));
                    }
                }
                if self.t > 1.0 {
                    self.cool = 0.5 + rng.f() * 0.5;
                    self.next_arm = -self.next_arm;
                    self.set(Act::Stalk);
                }
            }
            Act::Stagger { dir: d } => {
                want = d * (1.8 * (1.0 - self.t / 0.7)).max(0.0);
                accel = 5.0;
                if self.t > 0.8 {
                    self.set(Act::Stalk);
                }
            }
            Act::Stun => {
                if self.t > 1.9 {
                    self.cool = 0.4;
                    self.set(Act::Stalk);
                }
            }
            Act::Topple { tilt } => {
                accel = 1.6; // scivola
                let v = flat(self.vel).length();
                if v > 2.0 && self.y < 1.0 {
                    out.ev.push(Ev::Dust(self.pos + self.forward() * 0.6, v));
                }
                if self.t > 0.7 && v < 0.8 {
                    let dur = if self.legs_lost[0] || self.legs_lost[1] { 0.9 } else { 0.6 };
                    self.set(Act::Down { tilt, dur });
                }
            }
            Act::Down { dur, .. } => {
                if self.t > dur {
                    self.cool = self.cool.max(0.6);
                    if self.prone() { self.set(Act::Stalk) } else { self.set(Act::Rise) }
                }
            }
            Act::Rise => {
                if self.t > 0.9 {
                    self.set(Act::Stalk);
                }
            }
            Act::Clutch { eye, .. } => {
                want = -self.forward() * 0.6;
                if self.t > if eye { 0.9 } else { 1.2 } {
                    self.cool = 0.0; // furia: riparte subito
                    self.set(Act::Stalk);
                    if fight && gait == Gait::Biped && dist > 4.0 {
                        self.set(Act::Windup);
                    }
                }
            }
            Act::Ablaze => {
                want = self.forward() * 4.6;
                self.yaw_v += ((self.t * 3.1).sin() * 13.0 + rng.s() * 9.0) * dt;
                if self.t > 2.6 {
                    self.cool = 0.0;
                    self.set(Act::Stalk);
                }
            }
            Act::Headless { charging } => {
                if charging {
                    want = self.forward() * 8.0;
                    self.yaw_v += rng.s() * 14.0 * dt;
                } else {
                    want = self.forward() * (1.2 + (self.t * 3.0).sin());
                    self.yaw_v += (self.t * 2.3).sin() * 9.0 * dt + rng.s() * 0.3;
                }
                if self.t > if charging { 1.8 } else { 4.2 } {
                    self.die(false, rng, out);
                    return;
                }
            }
        }

        let err = wrap((-dir.x).atan2(-dir.z) - self.yaw);
        self.yaw += err.clamp(-turn * dt, turn * dt) + self.yaw_v * dt;
        self.yaw_v *= 1.0 - damp(4.0, dt);
        self.vel += (want - self.vel) * damp(accel, dt);
        self.kb *= 1.0 - damp(7.0, dt);
        self.pos += (self.vel + self.kb) * dt;

        self.collide(walls, rng, out);
        if !self.alive {
            return;
        }

        // ------- posa
        let moving = flat(self.vel).length();
        let old = self.phase;
        self.phase += dt
            * match gait {
                Gait::Biped => 2.0 + moving * 2.1,
                Gait::Tripod { .. } => 5.0,
                Gait::Hop { .. } => 6.0,
                Gait::Crawl { .. } => 4.2,
                Gait::Worm => 7.0,
            };
        if moving > 1.0 && gait == Gait::Biped && (old / PI).floor() != (self.phase / PI).floor() {
            out.ev.push(Ev::Step(self.pos, moving));
        }
        let tg = self.targets(gait, moving);
        let (kt, ct) = if matches!(self.act, Act::Topple { .. }) { (26.0, 6.5) } else { (55.0, 11.0) };
        self.tilt_v += ((tg.tilt - self.tilt) * kt - self.tilt_v * ct) * dt;
        self.tilt_v = self.tilt_v.clamp_length_max(14.0);
        self.tilt += self.tilt_v * dt;
        for p in PARTS {
            if let Some(q) = &mut self.parts[p as usize] {
                // chi penzola non ha più muscoli: pende in giù e dondola
                let (goal, k, soft) = match q.loose {
                    Some(_) => (vec3(-self.tilt.x * 0.8, 0.0, p.side() * 0.25), 30.0, 0.35),
                    None => (tg.rot[p as usize], tg.k, 1.5),
                };
                q.rv += ((goal - q.rot) * k - q.rv * soft * k.sqrt()) * dt;
                q.rot += q.rv * dt;
            }
        }
        self.pose_parts();
        self.settle(gait, dt, out);
        self.pose_parts();
    }

    fn pick_arm(&self, gait: Gait) -> f32 {
        let crutch = if let Gait::Tripod { arm, .. } = gait { arm } else { 0.0 };
        for a in [self.next_arm, -self.next_arm] {
            if self.hand(a) && a != crutch {
                return a;
            }
        }
        0.0
    }

    fn collide(&mut self, walls: &dyn WallProbe, rng: &mut Rng, out: &mut Out) {
        let r = if self.y < 0.9 { 0.75 } else { 0.62 };
        let hi = if self.y < 0.9 { 0.9 } else { 2.3 };
        let Some((push, n)) = walls.probe(self.pos, r, 0.15, hi) else { return };
        let v = flat(self.vel);
        let speed = v.length();
        let into = -push.normalize_or_zero().dot(v.normalize_or_zero());
        if speed > 4.0 && n > 6 && into > 0.2 {
            let d = v / speed;
            out.smash.push((self.pos + d * 0.5 + Vec3::Y * hi * 0.5, d, speed));
            match self.act {
                Act::Headless { .. } => {
                    self.say(out, "Il corpo senza testa si schianta sul muro");
                    self.vel *= 0.3;
                    self.die(false, rng, out);
                }
                Act::Topple { .. } => {
                    self.vel *= 0.45;
                    self.say(out, "Scivola dentro il muro e lo tira giù");
                }
                _ => {
                    self.say(out, "Sfonda il muro in carica e resta stordito");
                    self.vel *= 0.35;
                    self.set(Act::Stun);
                }
            }
        } else {
            self.pos += push;
        }
    }

    /// Altezza da terra: la decide l'appoggio più basso che gli è rimasto.
    fn settle(&mut self, gait: Gait, dt: f32, out: &mut Out) {
        let low = |ps: &[P]| {
            let mut m = f32::MAX;
            for p in ps {
                if let Some(q) = &self.parts[*p as usize] {
                    for s in &q.support {
                        m = m.min(q.body.pose.transform_point(*s).y - self.y);
                    }
                }
            }
            if m == f32::MAX { 0.0 } else { -m }
        };
        let body = low(&[P::Torso, P::Pelvis]);
        let mut feet = low(&[P::ShinL, P::ShinR, P::ThighL, P::ThighR]).max(body);
        if let Gait::Tripod { arm, .. } = gait {
            feet = feet.max(low(&[if arm < 0.0 { P::ForeL } else { P::ForeR }]).min(feet + 0.25));
        }
        let f = ((self.tilt.length() - 0.8) / 0.45).clamp(0.0, 1.0);
        let mut target = feet + (body - feet) * f;
        if let (Gait::Hop { .. }, true) = (gait, flat(self.vel).length() > 0.3) {
            target += (self.phase.sin()).max(0.0) * 0.22;
        }
        if target > self.y {
            self.y += (target - self.y) * damp(16.0, dt);
            self.y_v = 0.0;
        } else {
            self.y_v -= 15.0 * dt;
            self.y += self.y_v * dt;
            if self.y <= target {
                self.y = target;
                if self.y_v < -2.2 {
                    let v = -self.y_v;
                    out.ev.push(Ev::Thud(self.pos, v));
                    out.ev.push(Ev::Sound(Snd::Thud, self.pos, (v / 5.0).min(1.0)));
                }
                self.y_v = 0.0;
            }
        }
    }

    fn pose_parts(&mut self) {
        let root =
            Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.tilt.y) * Quat::from_rotation_x(-self.tilt.x);
        let mut poses = [Pose::identity(); 11];
        for p in PARTS {
            // i genitori vengono sempre prima dei figli in PARTS
            let r = self.parts[p as usize].as_ref().map_or(Vec3::ZERO, |q| q.rot);
            let local = Quat::from_euler(EulerRot::ZYX, r.z, r.y, r.x);
            poses[p as usize] = match p.parent() {
                None => Pose::from_parts(self.waist(), root * local),
                Some(q) => {
                    let q = poses[q as usize];
                    Pose::from_parts(q.transform_point(p.joint()), q.rotation * local)
                }
            };
        }
        for p in PARTS {
            if let Some(q) = &mut self.parts[p as usize] {
                q.body.pose = poses[p as usize];
            }
        }
    }

    /// Posa voluta: andatura (cosa gli è rimasto) più azione in corso. Le molle fanno il resto.
    fn targets(&self, gait: Gait, moving: f32) -> Targets {
        let mut r = [Vec3::ZERO; 11];
        let mut tilt;
        let mut k = 110.0;
        let ph = self.phase;
        let t = self.t;
        let i = |p: P| p as usize;
        let arm = |s: f32| if s < 0.0 { (i(P::UpArmL), i(P::ForeL)) } else { (i(P::UpArmR), i(P::ForeR)) };
        let leg = |s: f32| if s < 0.0 { (i(P::ThighL), i(P::ShinL)) } else { (i(P::ThighR), i(P::ShinR)) };
        let run = (moving / 9.0).clamp(0.0, 1.0);
        let walk = (moving / 1.5).clamp(0.0, 1.0);

        // ---- andatura
        match gait {
            Gait::Biped => {
                let lean = 0.22 + run * 0.62;
                let breathe = (ph * 0.8).sin() * 0.03 * (1.0 - walk);
                tilt = vec2(lean + breathe, ph.sin() * 0.06 * walk);
                r[i(P::Pelvis)].x = lean * 0.9;
                r[i(P::Head)].x = lean * 0.7;
                for s in [-1.0, 1.0] {
                    let (th, sh) = leg(s);
                    let a = ph + if s < 0.0 { 0.0 } else { PI };
                    let amp = walk * (0.42 + run * 0.55);
                    r[th] = vec3(a.sin() * amp + 0.16, 0.0, s * 0.10);
                    r[sh].x = -(0.24 + (a.cos().max(0.0)) * walk * (0.55 + run * 0.7));
                    let (up, fo) = arm(s);
                    r[up] = vec3(-a.sin() * amp * 0.8 + lean * 0.8, 0.0, s * (0.24 + run * 0.15));
                    r[fo].x = 0.28 + run * 0.5;
                }
            }
            Gait::Tripod { side, arm: crutch } => {
                let step = ph.sin();
                tilt = vec2(0.78 + step * 0.10 * walk, side * -0.16);
                r[i(P::Pelvis)].x = 0.55;
                r[i(P::Head)].x = 0.65;
                let (th, sh) = leg(-side);
                r[th].x = 0.55 + step * 0.45 * walk;
                r[sh].x = -0.75 + step * 0.25 * walk;
                let (sth, _) = leg(side);
                r[sth].x = 0.3 - step * 0.5 * walk;
                let (up, fo) = arm(crutch);
                r[up] = vec3(0.95 - step * 0.45 * walk, 0.0, crutch * 0.06);
                r[fo].x = 0.05;
                let (up, fo) = arm(-crutch);
                r[up] = vec3(0.6 + step * 0.2, 0.0, -crutch * 0.35);
                r[fo].x = 0.7;
            }
            Gait::Hop { side } => {
                let h = ph.sin();
                tilt = vec2(0.35 + h * 0.12, -side * -0.14 + (ph * 0.5).sin() * 0.16);
                r[i(P::Pelvis)].x = 0.3;
                r[i(P::Head)].x = 0.2;
                let (th, sh) = leg(-side);
                r[th].x = 0.35 + h * 0.25 * walk;
                r[sh].x = -0.55 - h * 0.35 * walk;
                let (sth, _) = leg(side);
                r[sth].x = 0.4 - h * 0.3;
            }
            Gait::Crawl { arms, only } => {
                tilt = vec2(1.36 - 0.10 * ph.sin().abs() * walk, 0.0);
                r[i(P::Head)].x = 1.0;
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    let a = if arms == 2 { ph + if s < 0.0 { 0.0 } else { PI } } else { ph };
                    let reach = a.sin() * 0.5 + 0.5;
                    let active = arms == 2 || s == only;
                    if active && (walk > 0.02 || self.mode == Mode::Fight) {
                        // allunga la mano davanti a sé, poi tira
                        r[up] = vec3(1.7 + reach * 1.25, 0.0, s * (0.55 - reach * 0.3));
                        r[fo].x = 0.9 - reach * 0.75;
                    } else {
                        r[up] = vec3(2.3, 0.0, s * 0.5);
                        r[fo].x = 0.4;
                    }
                    let (th, sh) = leg(s);
                    r[th] = vec3(-0.05 + a.cos() * 0.15 * walk, 0.0, s * 0.18);
                    r[sh].x = -0.1;
                }
                if arms == 1 {
                    tilt.y = only * -0.22 * ph.sin();
                }
            }
            Gait::Worm => {
                tilt = vec2(1.4, (ph * 0.7).sin() * 0.3);
                r[i(P::Head)] = vec3(0.6 + ph.sin() * 0.5, (ph * 0.6).sin() * 0.5, 0.0);
                r[i(P::Pelvis)].x = (ph + 1.0).sin() * 0.3;
            }
        }
        let prone = self.prone();
        let still = tilt;

        // ---- vista: gira la testa per usare l'occhio buono
        if self.eyes[0] != self.eyes[1] {
            r[i(P::Head)].y = if self.eyes[0] { -0.55 } else { 0.55 };
        } else if self.blind() {
            r[i(P::Head)].y = (t * 3.1 + ph * 0.3).sin() * 0.5;
        }

        // ---- azione
        match self.act {
            Act::Idle | Act::Stalk => {}
            Act::Windup => {
                let u = (t / 0.55).min(1.0);
                tilt.x = 0.2 - 0.42 * u;
                r[i(P::Head)].x = 0.5;
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    r[up] = vec3(-0.5 * u, 0.0, s * 1.05 * u);
                    r[fo].x = 1.5 * u;
                }
            }
            Act::Charge { .. } => {
                r[i(P::Head)].x = 0.25;
                k = 150.0;
            }
            Act::Swipe { arm: a, .. } => {
                k = 190.0;
                let wind = t < 0.36;
                if a == 0.0 {
                    tilt.x += if wind {
                        -0.5
                    } else if t < 0.65 {
                        0.75
                    } else {
                        0.0
                    };
                    r[i(P::Head)].x = if wind { 0.9 } else { -0.5 };
                } else {
                    let (up, fo) = arm(a);
                    if wind {
                        r[up] = vec3(2.7, 0.0, a * 0.55);
                        r[fo].x = 0.9;
                        tilt.x -= if prone { 0.35 } else { 0.25 };
                        tilt.y += a * -0.18;
                    } else if t < 0.68 {
                        r[up] = vec3(if prone { 1.9 } else { 0.75 }, 0.0, -a * 0.45);
                        r[fo].x = 0.15;
                        tilt.x += if prone { 0.1 } else { 0.38 };
                        tilt.y += a * 0.16;
                    }
                }
            }
            Act::Stagger { dir } => {
                let u = 1.0 - (t / 0.8).min(1.0);
                let l = vec2(dir.dot(self.forward()), -dir.dot(self.right()));
                tilt = still + l * 0.45 * u;
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    r[up] = vec3(0.5, 0.0, s * (0.3 + 0.9 * u));
                    r[fo].x = 0.6;
                }
                r[i(P::Head)].x -= 0.4 * u;
            }
            Act::Stun => {
                let u = (1.0 - t / 1.9).max(0.0);
                tilt = vec2(0.42 + (t * 3.0).cos() * 0.12, (t * 4.1).sin() * 0.24 * u);
                r[i(P::Head)] = vec3(-0.55, (t * 5.0).sin() * 0.35 * u, (t * 4.1).cos() * 0.4 * u);
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    r[up] = vec3(0.45, 0.0, s * 0.12);
                    r[fo].x = 0.1;
                }
                k = 45.0;
            }
            Act::Topple { tilt: tl } | Act::Down { tilt: tl, .. } => {
                let down = matches!(self.act, Act::Down { .. });
                tilt = tl;
                k = 60.0;
                r = [Vec3::ZERO; 11];
                r[i(P::Head)].x = if down { 0.3 } else { 0.9 };
                let fl = if down { 0.12 } else { 0.55 };
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    // le mani cercano il terreno
                    r[up] = vec3(if tl.x > 0.8 { 2.2 } else { 0.7 } + (t * 13.0 + s).sin() * fl, 0.0, s * 0.7);
                    r[fo].x = 0.5 + (t * 11.0 + s).cos() * fl;
                    let (th, sh) = leg(s);
                    r[th] = vec3(0.1 + (t * 9.0 + s * 2.0).sin() * fl, 0.0, s * 0.15);
                    r[sh].x = -0.35;
                }
            }
            Act::Rise => {
                let u = (t / 0.9).min(1.0);
                let u = u * u * (3.0 - 2.0 * u);
                tilt = vec2(1.1, 0.0).lerp(still, u);
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    r[up] = vec3(1.2, 0.0, s * 0.25).lerp(r[up], u);
                    r[fo].x = 0.2;
                    let (th, _) = leg(s);
                    r[th].x = r[th].x * u + 1.0 * (1.0 - u);
                }
            }
            Act::Clutch { hand, eye } => {
                let (up, fo) = arm(hand);
                let shake = (t * 26.0).sin() * 0.06;
                if eye {
                    r[up] = vec3(1.75, 0.0, -hand * 0.35);
                    r[fo] = vec3(1.75, 0.0, -hand * 0.3);
                    r[i(P::Head)].x = -0.5 + shake;
                } else {
                    r[up] = vec3(0.95, 0.0, -hand * 0.75);
                    r[fo] = vec3(1.2, 0.0, -hand * 0.7);
                    r[i(P::Head)] = vec3(-0.35, -hand * -0.5 + shake, 0.0);
                    tilt += vec2(0.28, hand * 0.22);
                }
            }
            Act::Ablaze => {
                tilt += vec2((t * 9.0).sin() * 0.16, (t * 6.3).cos() * 0.20);
                r[i(P::Head)] = vec3(-0.5 + (t * 8.0).sin() * 0.3, (t * 11.0).sin() * 0.6, 0.0);
                for s in [-1.0, 1.0] {
                    let (up, fo) = arm(s);
                    r[up] = vec3(1.5 + (t * 12.0 + s * 1.4).sin(), 0.0, s * (0.7 + 0.5 * (t * 9.0 + s).cos()));
                    r[fo].x = 0.9 + (t * 14.0 + s).sin() * 0.6;
                }
            }
            Act::Headless { charging } => {
                if !charging {
                    tilt = vec2(0.15 + (t * 2.7).sin() * 0.25, (t * 3.7).cos() * 0.25);
                    for s in [-1.0, 1.0] {
                        let (up, fo) = arm(s);
                        r[up] = vec3(1.3 + (t * 7.0 + s * 1.3).sin() * 1.2, 0.0, s * (0.5 + 0.5 * (t * 5.0 + s).cos()));
                        r[fo].x = 0.6 + (t * 8.0 + s).sin() * 0.5;
                    }
                }
            }
        }
        Targets { tilt, rot: r, k }
    }

    pub fn status(&self) -> String {
        if !self.alive {
            return "MORTO".into();
        }
        let a = match self.act {
            Act::Idle => "fermo",
            Act::Stalk => "ti cerca",
            Act::Windup => "sta per caricare",
            Act::Charge { .. } => "IN CARICA",
            Act::Swipe { .. } => "attacca",
            Act::Stagger { .. } => "sbilanciato",
            Act::Stun => "STORDITO",
            Act::Topple { .. } => "sta cadendo",
            Act::Down { .. } => "a terra",
            Act::Rise => "si rialza",
            Act::Clutch { .. } => "si copre la ferita",
            Act::Headless { .. } => "senza testa",
            Act::Ablaze => "IN FIAMME",
        };
        let g = match self.gait() {
            Gait::Biped => "su due gambe",
            Gait::Tripod { .. } => "braccio come stampella",
            Gait::Hop { .. } => "saltella su una gamba",
            Gait::Crawl { arms: 2, .. } => "si trascina con le braccia",
            Gait::Crawl { .. } => "si trascina con un braccio",
            Gait::Worm => "si dimena a terra",
        };
        format!("{a} · {g}")
    }
}

struct Ctx {
    was: Act,
    speed: f32,
    dir: Vec3,
    heavy: bool,
}
