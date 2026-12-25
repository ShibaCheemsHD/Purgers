//! Lo sciame: chi circonda, chi attacca, e il rito che apre il portale.
//!
//! Sei pulci libere bastano per un rito: cinque si impalano sulle punte del pentacolo, la sesta al centro.
//! Quando sono tutte piantate la stella si incide da sola, linea dopo linea. Chi cade viene sostituito finché
//! nello sciame ne restano sei; sotto le sei il rito si spezza.
use super::demon::Mode;
use super::flayed::{Flayed, flat, meat, strands};
use super::flea::{Flea, Goal};
use super::model::{VOX, add, blend, cap, horn};
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, Body, DT, Ev, Group, Out, Shot, Snd, WallProbe, World};
use bevy::math::{IVec3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Pulci che servono per il rito: "più di cinque".
pub const NEED: usize = 6;
/// Raggio del pentacolo.
pub const STAR: f32 = 2.5;
/// Secondi per incidere tutta la stella, una volta piantate.
const DRAW: f32 = 4.0;
/// Quanto aspetta uno sciame prima di provare, e tra un rito e l'altro.
pub const CALM: f32 = 8.0;
const REST: f32 = 14.0;
const MAX_PORTALS: usize = 2;
/// Un portale non genera oltre questi vivi: senza fine sì, ma non tutti insieme.
pub const MAX_FLEAS: usize = 14;
pub const MAX_FLAYED: usize = 6;
/// Secondi tra un'uscita e l'altra.
const EVERY: f32 = 4.0;
/// Secondi che il portale ci mette a salire dal terreno.
const RISE: f32 = 1.3;
/// Raggio del cerchio attorno alla preda.
const RING: f32 = 2.7;

/// Punta `k` della stella. La linea `k` va dalla punta `k*2` alla `k*2+2`, come si disegna a mano.
pub fn point(at: Vec3, yaw: f32, k: usize) -> Vec3 {
    at + Quat::from_rotation_y(yaw - k as f32 * TAU / 5.0) * vec3(0.0, 0.0, -STAR)
}

/// Il segno a terra: quanto è inciso e quanto è acceso, tutti 0..1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub cut: f32,
    pub glow: f32,
}

pub struct Rite {
    pub mark: Mark,
    /// Chi occupa le cinque punte e il centro.
    pub(super) seats: [Option<u32>; NEED],
    t: f32,
    pub broken: bool,
}

pub struct Portal {
    pub mark: Mark,
    pub body: Body,
    /// Quanto è salito, 0..1.
    pub grow: f32,
    t: f32,
    /// Secondi alla prossima uscita.
    next: f32,
    /// Quanti ne ha già fatti uscire.
    pub sent: usize,
    pub alive: bool,
    /// Cubetti per spicchio dell'anello e per nucleo, da intero.
    whole: Census,
}

// ---------------------------------------------------------------------- forma del portale

const SLICES: usize = 20;
/// Sotto questa parte di uno spicchio l'anello è rotto.
pub const BREAK: f32 = 0.58;
const MID: Vec3 = Vec3::new(0.0, 1.22, 0.0);
const WIDE: f32 = 1.12;
const TALL: f32 = 1.22;
/// Apertura dentro l'anello, per la membrana.
pub const HOLE: (f32, f32) = (0.98, 1.08);
pub const HOLE_AT: Vec3 = MID;

fn on_ring(a: f32) -> Vec3 {
    MID + vec3(a.sin() * WIDE, a.cos() * TALL, 0.0)
}
fn slice(p: Vec3) -> usize {
    let a = ((p.x) / WIDE).atan2((p.y - MID.y) / TALL);
    (((a / TAU).rem_euclid(1.0)) * SLICES as f32) as usize % SLICES
}

/// Anello di carne in piedi, cucito attorno a vertebre: denti verso l'interno, spuntoni fuori, cinque nuclei.
fn ring(p: Vec3) -> (u8, f32) {
    let q = p - MID;
    let a = (q.x / WIDE).atan2(q.y / TALL);
    let c = on_ring(a);
    let away = vec3(a.sin(), a.cos(), 0.0);
    let (u, v) = ((p - c).dot(away), p.z);
    let r = 0.155 + 0.035 * (a * 3.0 + 0.6).sin() + 0.06 * (-a.cos()).max(0.0);
    let twist = v.atan2(u) + a * 2.0;
    let wave = strands(twist, a * 1.4, 6.0);
    let d = vec2(u, v).length() - r - wave * 0.013;
    let pull = 0.22 + 0.45 * (a * 7.0 + 1.0).sin().max(0.0);
    let mut out = (if d < 0.0 { meat(d, -wave, pull, mat::MUSCLE) } else { mat::AIR }, d);
    if d > 0.55 {
        return out;
    }
    // radici che lo tengono al terreno
    for (x, z) in [(0.75, 0.22), (-0.75, 0.22), (0.75, -0.22), (-0.75, -0.22), (1.25, 0.05), (-1.25, 0.05)] {
        let root = cap(p, vec3(x * 0.85, 0.42, z * 0.3), vec3(x * 1.15, -0.25, z * 1.5), 0.10, 0.075);
        if root < 0.0 && out.1 > 0.0 {
            out.0 = mat::MUSCLE;
        }
        out.1 = blend(out.1, root, 0.06);
        if out.1 < 0.0 && out.0 == mat::AIR {
            out.0 = mat::MUSCLE;
        }
    }
    // vertebre: anelli d'osso attorno al tubo
    let n = (a / TAU * 14.0).round();
    let b = n * TAU / 14.0;
    let along = vec3(b.cos(), -b.sin(), 0.0);
    let s = (p - on_ring(b)).dot(along);
    let rib = vec2(vec2(u, v).length() - r - 0.004, s).length() - 0.030;
    out = add(out, mat::BONE, rib);
    // denti e spuntoni, solo quelli vicini
    let m = (a / TAU * 22.0).round();
    let h = |s| hash3(IVec3::new((m as i32).rem_euclid(22), 5, 0), s);
    let b = (m + (h(1) - 0.5) * 0.4) * TAU / 22.0;
    let (c, w) = (on_ring(b), vec3(b.sin(), b.cos(), 0.0));
    let z = (h(2) - 0.5) * 0.16;
    let base = c - w * 0.11 + Vec3::Z * z;
    let long = 0.16 + 0.12 * h(3);
    out = add(out, mat::BONE, horn(p, base, base - w * long * 0.5 + Vec3::Z * z * 0.4, base - w * long, 0.034));
    let m = (a / TAU * 14.0 - 0.5).round() + 0.5;
    let b = m * TAU / 14.0;
    if b.cos() > -0.55 {
        let h = |s| hash3(IVec3::new((m * 2.0) as i32, 6, 0), s);
        let (c, w) = (on_ring(b), vec3(b.sin(), b.cos(), 0.0));
        let side = Vec3::Z * (h(1) - 0.5) * 0.30;
        let long = 0.26 + 0.20 * h(2);
        let base = c + w * 0.10 + side * 0.4;
        out = add(out, mat::BONE, horn(p, base, base + w * long * 0.55 + side * 0.4, base + w * long + side, 0.050));
    }
    // un nucleo per ogni punta della stella
    for k in 0..5 {
        let b = k as f32 * TAU / 5.0;
        out = add(out, mat::HEART, p.distance(on_ring(b)) - 0.185);
    }
    out
}

fn shape() -> &'static (Grid, Census) {
    static MODEL: OnceLock<(Grid, Census)> = OnceLock::new();
    MODEL.get_or_init(|| {
        let mut g = Grid::sculpt(vec3(-1.72, -0.24, -0.44), vec3(1.72, 3.0, 0.44), VOX, ring);
        g.tidy();
        let w = census(&g);
        (g, w)
    })
}
/// Cubetti di ogni spicchio, poi quelli dei cinque nuclei.
type Census = [usize; SLICES + 5];
fn census(g: &Grid) -> Census {
    let mut n = [0; SLICES + 5];
    for i in g.solid() {
        let k = slice(g.center(g.cell_of(i)));
        n[k] += 1;
        if g.cells[i] == mat::HEART {
            n[SLICES + ((k as f32 + 0.5) * 5.0 / SLICES as f32).round() as usize % 5] += 1;
        }
    }
    n
}
/// Un esemplare di ciò che in gioco compare di colpo: la grafica ne prepara le superfici all'avvio.
pub fn samples() -> Vec<Body> {
    let far = Pose::from_translation(Vec3::Y * -60.0);
    [shape().0.clone(), super::flea::pin_shape()]
        .map(|g| Body::new(0, g, far))
        .into_iter()
        .zip(1..)
        .map(|(b, k)| Body { id: u32::MAX - k, ..b })
        .collect()
}

impl Portal {
    fn new(mark: Mark, ids: &mut u32) -> Portal {
        *ids += 1;
        let (g, whole) = shape().clone();
        let pose = Pose::from_parts(mark.at - Vec3::Y * 3.1, Quat::from_rotation_y(mark.yaw));
        Portal { mark, body: Body::new(*ids, g, pose), grow: 0.0, t: 0.0, next: 0.8, sent: 0, alive: true, whole }
    }
    pub fn mid(&self) -> Vec3 {
        self.body.pose.transform_point(MID)
    }
    /// Punto più rovinato, tra spicchi e nuclei: 1 intero, 0 bucato da parte a parte.
    /// I nuclei tengono insieme l'anello: romperne uno è la via più corta.
    pub fn weakest(&self) -> f32 {
        let now = census(&self.body.grid);
        (0..now.len()).map(|k| now[k] as f32 / self.whole[k].max(1) as f32).fold(1.0, f32::min)
    }

    pub fn damage(&mut self, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        if !self.alive {
            return;
        }
        let pose = self.body.pose;
        // tubo spesso e teso: le armi grosse strappano più a fondo, non molto più largo
        let radius = 0.10 + shot.radius * 0.4;
        let p = pose.inverse_transform_point(at + dir * radius * 0.5);
        let g = &mut self.body.grid;
        if shot.heat > 0.0 {
            g.warm(p, radius * 3.0, shot.heat);
        }
        let gone = g.strike(p, pose.rotation.inverse() * dir, radius, shot.power * 0.7, shot.pierce);
        if !gone.is_empty() {
            out.ev.push(Ev::Voxels {
                cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
                size: VOX,
                dir,
                force: shot.force.max(1.0),
            });
        }
        self.shed(dir, shot.force, out);
    }

    /// Schegge rimaste per aria, e controllo dell'anello: se si apre in un punto, il portale si chiude.
    fn shed(&mut self, dir: Vec3, force: f32, out: &mut Out) {
        let pose = self.body.pose;
        let g = &mut self.body.grid;
        for cells in g.components().into_iter().skip(1) {
            if cells.len() < 14 {
                let gone = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i]));
                out.ev.push(Ev::Voxels { cells: gone.collect(), size: VOX, dir, force });
                cells.iter().for_each(|&i| _ = g.remove(i));
            } else {
                let vel = dir * (1.0 + force * 0.4) + Vec3::Y;
                out.groups.push(Group { items: vec![(g.extract(&cells), pose)], links: vec![], vel, ang: dir * 4.0 });
            }
        }
        if self.weakest() < BREAK {
            self.close(out);
        }
    }

    fn close(&mut self, out: &mut Out) {
        self.alive = false;
        let pose = self.body.pose;
        let mid = self.mid();
        out.ev.push(Ev::Burst(mid));
        out.ev.push(Ev::Dust(self.mark.at, 14.0));
        out.ev.push(Ev::Sound(Snd::Groan, mid, 1.0));
        out.ev.push(Ev::Sound(Snd::Splat, mid, 1.0));
        out.ev.push(Ev::Label("Anello spezzato: il portale si richiude".into()));
        // si apre in spicchi che cadono dove capita
        let g = &mut self.body.grid;
        let mut parts: Vec<Vec<usize>> = vec![vec![]; 7];
        for i in g.solid() {
            let c = g.center(g.cell_of(i));
            parts[slice(c) * 7 / SLICES].push(i);
        }
        for cells in parts.iter().filter(|c| c.len() > 60) {
            let n = cells.len() as f32;
            let c = cells.iter().map(|&i| g.center(g.cell_of(i))).sum::<Vec3>() / n;
            let away = pose.rotation * (c - MID).normalize_or(Vec3::Y);
            let lean = pose.rotation * Vec3::Z * (hash3((c * 9.0).as_ivec3(), 3) - 0.5) * 3.0;
            out.groups.push(Group {
                items: vec![(g.extract(cells), pose)],
                links: vec![],
                vel: away * 1.2 + lean,
                ang: lean.cross(Vec3::Y) * 0.8,
            });
        }
    }
}

// ---------------------------------------------------------------------- mondo

impl World {
    pub fn spawn_flea(&mut self, at: Vec3, yaw: f32, mode: Mode) -> usize {
        let mut f = Flea::new(at, yaw, mode, &mut self.ids, &mut self.rng);
        let d = at - self.players[self.nearest(at)].pos;
        f.slot = d.x.atan2(d.z);
        self.fleas.push(f);
        self.fleas.len() - 1
    }

    /// Uno sciame che arriva da lontano, davanti a chi gioca.
    pub fn spawn_swarm(&mut self, n: usize, mode: Mode) {
        let front = Quat::from_rotation_y(self.players[0].yaw);
        let c = self.players[0].pos;
        for i in 0..n {
            let (row, col) = ((i / 4) as f32, (i % 4) as f32 - 1.5);
            let j = vec3(self.rng.s(), 0.0, self.rng.s()) * 0.4;
            let mut at = c + front * (vec3(col * 1.3 + row * 0.5, 0.0, -11.0 - row * 1.5) + j);
            at = vec3(at.x, 0.0, at.z).clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
            for _ in 0..12 {
                match self.props.probe(at, 0.4, 0.05, 0.6) {
                    Some((push, _)) => at += push + front * vec3(0.0, 0.0, 0.4),
                    None => break,
                }
            }
            let d = c - at;
            self.spawn_flea(at, (-d.x).atan2(-d.z), mode);
        }
    }

    pub(super) fn run_swarm(&mut self, out: &mut Out) {
        self.surround();
        self.run_rite(out);
        self.run_portals(out);
        for i in 0..self.fleas.len() {
            let who = self.nearest(self.fleas[i].pos);
            let target = self.players[who].pos;
            let f = &mut self.fleas[i];
            f.update(DT, target, &self.props, &mut self.rng, out);
            f.pos = f.pos.clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
            self.wound(who, out);
        }
        // a terra non si sovrappongono, e chi cammina le sposta
        for i in 0..self.fleas.len() {
            let (a, b) = self.fleas.split_at_mut(i + 1);
            let a = &mut a[i];
            if a.airborne() || a.held() {
                continue;
            }
            for b in b.iter_mut().filter(|b| !b.airborne()) {
                let d = flat(b.pos - a.pos);
                if d.length() < 0.42 {
                    let push = d.normalize_or(Vec3::X) * (0.42 - d.length()) * 0.25;
                    a.pos -= push;
                    if !b.held() {
                        b.pos += push;
                    }
                }
            }
            let near = self.players.iter().map(|p| (p.pos, 0.45)).chain(self.pack.iter().map(|f| (f.pos, 0.7)));
            for (p, r) in near {
                let d = flat(a.pos - p);
                if d.length() < r {
                    a.pos += d.normalize_or(Vec3::X) * (r - d.length()) * 0.3;
                }
            }
        }
        self.squashed += self.fleas.iter().filter(|f| !f.alive).count();
        self.fleas.retain(|f| f.alive);
    }

    /// Dà a ognuna il suo posto attorno alla preda, e a qualcuna il turno di attaccare.
    fn surround(&mut self) {
        let busy = |id: u32, r: &Option<Rite>| r.as_ref().is_some_and(|r| r.seats.contains(&Some(id)));
        for who in 0..self.players.len() {
            let c = self.players[who].pos;
            let mut free: Vec<usize> = (0..self.fleas.len())
                .filter(|&i| self.nearest(self.fleas[i].pos) == who && !busy(self.fleas[i].id, &self.rite))
                .collect();
            free.sort_by(|&a, &b| self.fleas[a].slot.total_cmp(&self.fleas[b].slot));
            let n = free.len();
            let slots: Vec<f32> = free.iter().map(|&i| self.fleas[i].slot).collect();
            let mut turns = (1 + n / 4).saturating_sub(free.iter().filter(|&&i| self.fleas[i].biting()).count());
            for (k, &i) in free.iter().enumerate() {
                // si allarga verso il vuoto più grande: così il cerchio si chiude da solo
                let next = slots[(k + 1) % n] + if k + 1 == n { TAU } else { 0.0 };
                let prev = slots[(k + n - 1) % n] - if k == 0 { TAU } else { 0.0 };
                let f = &mut self.fleas[i];
                f.slot += ((next + prev) * 0.5 - slots[k]) * 2.0 * DT + 0.22 * DT;
                if f.slot > PI {
                    f.slot -= TAU;
                }
                let d = flat(f.pos - c);
                let r = RING + 0.45 * (f.seed * 5.0).sin();
                // chi deve andare dall'altra parte ci gira attorno
                let now = d.x.atan2(d.z);
                let turn = super::demon::wrap(f.slot - now);
                let a = if d.length() < r + 2.0 { now + turn.clamp(-0.9, 0.9) } else { f.slot };
                let spot = c + vec3(a.sin(), 0.0, a.cos()) * r;
                if f.goal == Goal::Strike && f.cool > 0.0 || !matches!(f.goal, Goal::Strike) {
                    f.goal = Goal::Ring(spot);
                }
                let ready = f.mode == Mode::Fight && f.cool <= 0.0 && d.length() < 3.4 && !f.airborne();
                if turns > 0 && ready && f.legs() > 0 && f.goal != Goal::Strike {
                    turns -= 1;
                    f.goal = Goal::Strike;
                }
            }
        }
    }

    /// Un posto libero per la stella: vicino ma non addosso a chi gioca, lontano dalle strutture.
    fn star_spot(&mut self) -> Option<Vec3> {
        let n = self.fleas.len().max(1) as f32;
        let mid = self.fleas.iter().map(|f| f.pos).sum::<Vec3>() / n;
        let p = self.players[self.nearest(mid)].pos;
        let mut best: Option<(f32, Vec3)> = None;
        for _ in 0..24 {
            let (a, r) = (self.rng.f() * TAU, 6.5 + 3.0 * self.rng.f());
            let at = vec3(p.x + a.sin() * r, 0.0, p.z + a.cos() * r);
            let edge = ARENA - STAR - 0.5;
            let clear = at.x.abs() < edge
                && at.z.abs() < edge
                && self.props.probe(at, STAR + 0.4, 0.05, 2.5).is_none()
                && self.portals.iter().all(|q| q.mark.at.distance(at) > 7.0);
            let far = at.distance(mid);
            if clear && best.is_none_or(|b| far < b.0) {
                best = Some((far, at));
            }
        }
        best.map(|b| b.1)
    }

    fn run_rite(&mut self, out: &mut Out) {
        let able = |f: &Flea| f.alive && f.mode == Mode::Fight && f.legs() > 0;
        let count = self.fleas.iter().filter(|f| able(f)).count();
        let Some(mut rite) = self.rite.take() else {
            let open = self.portals.iter().filter(|p| p.alive).count();
            if count < NEED || open >= MAX_PORTALS {
                self.calm = self.calm.max(CALM);
                return;
            }
            self.calm -= DT;
            if self.calm > 0.0 {
                return;
            }
            self.calm = 1.0;
            if let Some(at) = self.star_spot() {
                self.ids += 1;
                let d = self.players[self.nearest(at)].pos - at;
                let mark = Mark { id: self.ids, at, yaw: (-d.x).atan2(-d.z), cut: 0.0, glow: 0.0 };
                self.rite = Some(Rite { mark, seats: [None; NEED], t: 0.0, broken: false });
                out.ev.push(Ev::Label("Le pulci cercano il posto per il rito".into()));
            }
            return;
        };
        rite.t += DT;
        let m = &mut rite.mark;
        if rite.broken {
            m.glow -= DT / 1.2;
            if m.glow > 0.0 {
                self.rite = Some(rite);
            }
            return;
        }
        // chi è caduto lascia il posto a un'altra
        let (mut free, mut swaps) = (vec![], 0);
        for f in &self.fleas {
            if able(f) && !rite.seats.contains(&Some(f.id)) {
                free.push((f.id, f.pos));
            }
        }
        for k in 0..NEED {
            let live = rite.seats[k].is_some_and(|id| self.fleas.iter().any(|f| f.id == id && (able(f) || f.held())));
            if live {
                continue;
            }
            swaps += rite.seats[k].is_some() as usize;
            let seat = if k < 5 { point(m.at, m.yaw, k) } else { m.at };
            let near = (0..free.len()).min_by(|a, b| free[*a].1.distance(seat).total_cmp(&free[*b].1.distance(seat)));
            rite.seats[k] = near.map(|i| free.swap_remove(i).0);
        }
        let seated: usize = rite.seats.iter().flatten().count();
        if seated < NEED || rite.t > 14.0 && m.cut == 0.0 {
            rite.broken = true;
            m.glow = m.glow.max(0.05);
            self.calm = REST * 0.5;
            if m.cut > 0.0 {
                out.ev.push(Ev::Label("Sono rimaste in meno di sei: il pentacolo si spegne".into()));
                out.ev.push(Ev::Sound(Snd::Groan, m.at, 0.8));
            }
            for f in &mut self.fleas {
                f.release(&mut self.rng);
            }
            // tornano tutte a caccia
            rite.seats = [None; NEED];
            self.rite = Some(rite);
            return;
        }
        if swaps > 0 {
            out.ev.push(Ev::Label("Un'altra pulce prende il posto di quella caduta".into()));
        }
        let mut held = 0;
        for (k, id) in rite.seats.iter().enumerate() {
            if let Some(f) = self.fleas.iter_mut().find(|f| Some(f.id) == *id) {
                f.goal = Goal::Stake(if k < 5 { point(m.at, m.yaw, k) } else { m.at });
                held += f.held() as usize;
            }
        }
        // si incide solo quando sono tutte piantate; se ne manca una torna indietro piano
        let was = m.cut;
        if held == NEED {
            m.cut = (m.cut + DT / DRAW).min(1.0);
            if self.tick % 5 == 0 {
                // schegge accese dal punto in cui si sta incidendo
                let k = (m.cut * 5.0) as usize;
                let (a, b) = (point(m.at, m.yaw, k * 2 % 5), point(m.at, m.yaw, (k * 2 + 2) % 5));
                let tip = a.lerp(b, (m.cut * 5.0).fract());
                out.ev.push(Ev::Voxels { cells: vec![(tip, mat::HEART); 2], size: 0.03, dir: Vec3::Y, force: 1.5 });
            }
            if was == 0.0 {
                out.ev.push(Ev::Label("Impalate: stanno aprendo un portale".into()));
                out.ev.push(Ev::Sound(Snd::Roar, m.at, 0.8));
            }
        } else {
            m.cut = (m.cut - DT * 0.05).max(0.0);
        }
        let hot = if held == NEED { 1.0 } else { 0.15 + 0.1 * held as f32 };
        m.glow += (hot - m.glow) * 0.06;
        if m.cut > was && (m.cut * 5.0) as u32 > (was * 5.0) as u32 {
            out.ev.push(Ev::Sound(Snd::Crack, m.at, 0.8));
        }
        if m.cut >= 1.0 {
            out.ev.push(Ev::Burst(m.at + Vec3::Y));
            out.ev.push(Ev::Sound(Snd::Boom, m.at, 0.7));
            out.ev.push(Ev::Label("Portale aperto: spezza l'anello per chiuderlo".into()));
            let portal = Portal::new(Mark { glow: 1.0, ..*m }, &mut self.ids);
            self.portals.push(portal);
            for f in self.fleas.iter_mut().filter(|f| rite.seats.contains(&Some(f.id))) {
                f.release(&mut self.rng);
            }
            self.calm = REST;
            return;
        }
        self.rite = Some(rite);
    }

    /// Un portale già aperto, per prove e test.
    pub fn open_portal(&mut self, at: Vec3, yaw: f32) {
        self.ids += 1;
        let mark = Mark { id: self.ids, at, yaw, cut: 1.0, glow: 1.0 };
        let p = Portal::new(mark, &mut self.ids);
        self.portals.push(p);
    }

    fn run_portals(&mut self, out: &mut Out) {
        for k in 0..self.portals.len() {
            let (fleas, flayed) = (self.fleas.len(), self.pack.len());
            let p = &mut self.portals[k];
            p.t += DT;
            if !p.alive {
                p.mark.glow -= DT / 1.5;
                continue;
            }
            p.body.prev = p.body.pose;
            if p.grow < 1.0 {
                p.grow = (p.grow + DT / RISE).min(1.0);
                let e = 1.0 - (1.0 - p.grow).powi(3);
                let shake = (p.t * 43.0).sin() * 0.02 * (1.0 - p.grow);
                p.body.pose.translation = p.mark.at + vec3(shake, -3.1 * (1.0 - e), shake);
                if (p.t * 8.0) as u32 != ((p.t - DT) * 8.0) as u32 {
                    out.ev.push(Ev::Dust(p.mark.at, 6.0));
                    out.ev.push(Ev::Sound(Snd::Crumble, p.mark.at, 0.5));
                }
                continue;
            }
            p.next -= DT;
            if p.next > 0.0 {
                continue;
            }
            p.next = EVERY;
            // due uscite di pulci, poi uno scorticato; se di uno ce n'è già troppi tocca all'altro
            let big = p.sent % 3 == 2;
            let (big, small) = match (fleas < MAX_FLEAS, flayed < MAX_FLAYED) {
                (true, true) => (big, !big),
                (a, b) => (b, a),
            };
            if !big && !small {
                p.next = 1.0;
                continue;
            }
            p.sent += 1;
            let mid = p.mid();
            let to = self.players[self.nearest(mid)].pos;
            let p = &self.portals[k];
            let n = p.body.pose.rotation * Vec3::Z;
            let n = n * if (to - mid).dot(n) < 0.0 { -1.0 } else { 1.0 };
            let yaw = (-n.x).atan2(-n.z);
            out.ev.push(Ev::Sound(Snd::Splat, mid, 0.8));
            out.ev.push(Ev::Sound(Snd::Roar, mid, 0.4));
            if big {
                let mut f = Flayed::new(flat(mid) + n * 0.2, yaw, Mode::Fight, &mut self.ids, &mut self.rng);
                f.burst_out(1.05, n * 5.0 + Vec3::Y * 2.0);
                self.pack.push(f);
            }
            for i in 0..if small { 2.min(MAX_FLEAS - fleas) } else { 0 } {
                let s = i as f32 * 2.0 - 1.0;
                let across = n.cross(Vec3::Y) * s;
                let i = self.spawn_flea(flat(mid) + across * 0.30, yaw, Mode::Fight);
                let v = n * (4.0 + self.rng.f() * 2.0) + across * 1.5 + Vec3::Y * (2.5 + self.rng.f());
                self.fleas[i].burst_out(0.9, v);
            }
        }
        self.portals.retain(|p| p.alive || p.mark.glow > 0.0);
        // l'anello è solido: ci si passa attraverso solo dal buco
        for q in self.portals.iter().filter(|q| q.alive && q.grow > 0.5) {
            for p in &mut self.players {
                let l = q.body.pose.inverse_transform_point(p.pos);
                let side = l.x.abs() - 1.05;
                if l.z.abs() < 0.55 && side.abs() < 0.55 && l.y < 2.5 {
                    p.pos += q.body.pose.rotation * Vec3::Z * (0.55 - l.z.abs()) * if l.z < 0.0 { -0.5 } else { 0.5 };
                }
            }
        }
    }

    /// Segni accesi a terra: quello del rito in corso e quelli sotto i portali.
    pub fn marks(&self) -> impl Iterator<Item = &Mark> {
        self.rite.iter().map(|r| &r.mark).chain(self.portals.iter().map(|p| &p.mark))
    }

    /// Esplosione sullo sciame e sui portali.
    pub(super) fn blast_swarm(&mut self, at: Vec3, shot: &Shot, out: &mut Out) {
        for f in &mut self.fleas {
            let d = f.center() - at;
            let l = d.length();
            let dir = (d + Vec3::Y * 0.3).normalize_or(Vec3::Y);
            if l < 2.3 {
                f.die(dir, shot.force * (1.0 - l / 3.5), &mut self.rng, out);
            } else if l < 4.5 && !f.held() {
                let k = 1.0 - l / 4.5;
                f.toss(vec3(dir.x, 0.0, dir.z) * (2.0 + 7.0 * k) + Vec3::Y * (2.5 + 4.0 * k), &mut self.rng);
            }
        }
        for p in &mut self.portals {
            // la carne più vicina al centro dello scoppio
            let l = p.body.pose.inverse_transform_point(at);
            let a = (l.x / WIDE).atan2((l.y - MID.y) / TALL);
            let near = p.body.pose.transform_point(on_ring(a));
            let d = near - at;
            if d.length() < 1.3 {
                let dir = d.normalize_or(Vec3::Y);
                p.damage(near - dir * 0.12, dir, shot, out);
            }
        }
    }

    /// Fuoco sullo sciame: si passa dall'una all'altra. Restituisce chi brucia e dove.
    pub(super) fn blaze_swarm(&mut self, out: &mut Out) -> Vec<(u32, Vec<Vec3>)> {
        let mut hot = vec![];
        let lit: Vec<Vec3> = self.fleas.iter().filter(|f| f.burning).map(|f| f.center()).collect();
        for f in &mut self.fleas {
            if f.burning {
                hot.push((f.id, vec![f.center()]));
                f.scorch(DT * 6.0, &mut self.rng, out);
            } else if lit.iter().any(|p| p.distance(f.center()) < 0.75) && self.rng.f() < 0.12 {
                f.ignite(out);
            }
        }
        for p in self.portals.iter_mut().filter(|p| p.alive && p.body.grid.burning()) {
            let (flames, eaten) = p.body.grid.burn(DT * 6.0, 0.25);
            let pose = p.body.pose;
            hot.push((p.body.id, flames.iter().take(4).map(|l| pose.transform_point(*l)).collect()));
            if eaten && self.tick % 24 == 0 {
                p.body.grid.rev += 1;
                p.shed(Vec3::NEG_Y, 0.5, out);
            }
        }
        hot
    }
}
