//! L'otre: una vescica di carne che galleggia sopra i gruppi più grossi. Quando si accorge di chi gioca gli ronza
//! attorno in cerchi sempre più stretti, si gonfia, fa luce e schizza verso il nido più vicino: se ci arriva, da lì parte
//! un'orda. Se non c'è più un nido da avvisare, si butta addosso a chi gioca e scoppia.

use super::flayed::{damp, flat, meat, strands};
use super::gait::{dice, drift};
use super::mind::Mind;
use super::model::{self, add, blend, cap, ell, horn};
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Group, Mode, Out, Rng, Shot, Snd, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::TAU;
use std::sync::OnceLock;

const VOX: f32 = model::VOX * 0.5;
/// Attivi insieme oltre i quali gli altri restano a galleggiare.
pub const BUSY: usize = 2;
/// L'orda che parte dal nido: scorticati e pulci. E i nemici svegli oltre i quali se ne tagliano.
pub const HORDE: (usize, usize) = (14, 50);
pub const FULL: usize = 100;
/// Da che distanza vede chi gioca, o sente un compagno che lo ha già visto.
const SIGHT: f32 = 24.0;
const NEAR: f32 = 15.0;
/// I cerchi, dal più largo al più stretto, e quanto di ognuno percorre, in giri.
const RINGS: [f32; 4] = [11.0, 8.0, 5.6, 3.8];
const TURNS: f32 = 0.72;
/// Metri al secondo: in cerchio, verso il nido, in picchiata.
const BUZZ: f32 = 7.5;
const FLY: f32 = 17.0;
const DIVE: f32 = 19.0;
/// Quanto ci mette a gonfiarsi: in quel tempo è quasi fermo, e si vede da lontano.
pub const SWELL: f32 = 1.7;
/// Quanto sale prima di puntare il nido.
const HIGH: f32 = 15.0;
/// Lo scoppio addosso a chi gioca: raggio, danno al centro.
const BURST: (f32, f32) = (3.6, 48.0);
/// L'orda non compare mai più vicina di così a chi gioca.
const CLOSE: f32 = 30.0;
/// Le taglie della vescica, da sgonfia a tesa.
const SIZES: [f32; 5] = [1.0, 1.18, 1.38, 1.60, 1.85];
const ARMS: usize = 4;
const ARM: f32 = 0.42;

// ---------------------------------------------------------------------- forma

/// La vescica: tesa e venata sopra, stretta sotto in un collo d'osso da cui sfiata.
fn sack(p: Vec3, k: f32) -> (u8, f32) {
    // più si gonfia più diventa tonda, e il collo resta com'è
    let r = vec3(0.150, 0.170 - 0.010 * k, 0.150) * k;
    let up = 0.10 * k;
    let bag = ell(p, vec3(0.0, up, 0.0), r);
    let neck = cap(p, vec3(0.0, up - r.y * 0.8, 0.0), vec3(0.0, -0.14, 0.0), 0.062, 0.040);
    let a = p.z.atan2(p.x);
    let mut d = blend(bag, neck, 0.05);
    let wave = strands(a, p.y * 1.6, 7.0);
    d -= wave * 0.006;
    let mut out = (if d < 0.0 { meat(d * 2.0, -wave, 0.02, mat::MUSCLE) } else { mat::AIR }, d);
    // vene accese in rilievo: gonfiandosi si allargano, e la carne in mezzo si assottiglia
    let vein = ((a * 3.5 + (p.y / k * 16.0).sin() * 0.8).sin()).abs();
    let wide = 0.10 + 0.30 * ((k - 1.0) / 0.85);
    if d < 0.004 && d > -0.02 && vein < wide && p.y > -0.04 {
        out = (if k > 1.3 { mat::EMBER } else { mat::VEIN }, d - 0.004);
    }
    // costole d'osso che la stringono come un cesto, e si aprono
    for i in 0..3 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 3.0 + 0.4) * p;
        let (lo, hi) = (vec3(0.045, -0.10, 0.0), vec3(r.x * 0.55, up + r.y * 0.98, 0.0));
        let mid = vec3(r.x * 1.32, up - r.y * 0.15, 0.0);
        out = add(out, mat::BONE, horn(q, lo, mid, hi, 0.019));
    }
    // il becco da cui sfiata
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 4.0) * p;
        out = add(out, mat::BONE, horn(q, vec3(0.034, -0.12, 0.0), vec3(0.060, -0.17, 0.0), vec3(0.022, -0.215, 0.0), 0.014));
    }
    out
}
/// Un filamento che penzola, con un uncino in punta. Da 0 a -ARM lungo y.
fn string(p: Vec3) -> (u8, f32) {
    let t = (-p.y / ARM).clamp(0.0, 1.0);
    let r = 0.017 - 0.008 * t + 0.006 * (t * 19.0).sin().max(0.0);
    let d = cap(p - vec3(0.02 * (t * 7.0).sin(), 0.0, 0.0), Vec3::ZERO, vec3(0.0, -ARM * 0.86, 0.0), r, r);
    let out = (if d < 0.0 { mat::SINEW } else { mat::AIR }, d);
    let a = vec3(0.004, -ARM * 0.82, 0.0);
    add(out, mat::BONE, horn(p, a, a + vec3(0.03, -0.06, 0.0), a + vec3(-0.025, -0.085, 0.0), 0.012))
}
fn shapes() -> &'static [Grid; 6] {
    static MODEL: OnceLock<[Grid; 6]> = OnceLock::new();
    MODEL.get_or_init(|| {
        std::thread::scope(|s| {
            let jobs = [0, 1, 2, 3, 4, 5].map(|i| {
                s.spawn(move || {
                    let mut g = if i < 5 {
                        let k = SIZES[i];
                        let w = 0.24 * k;
                        Grid::sculpt(vec3(-w, -0.24, -w), vec3(w, 0.10 * k + 0.22 * k, w), VOX, move |p| sack(p, k))
                    } else {
                        Grid::sculpt(vec3(-0.07, -ARM - 0.05, -0.07), vec3(0.07, 0.04, 0.07), VOX, string)
                    };
                    g.tidy();
                    g
                })
            });
            jobs.map(|j| j.join().unwrap())
        })
    })
}

// ---------------------------------------------------------------------- stato

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Galleggia sopra il suo gruppo.
    Float,
    /// Ronza attorno a chi gioca: quanta strada ha già fatto, in giri.
    Buzz(f32),
    /// Si gonfia, e sale appena.
    Swell,
    /// Verso il nido, in questo punto.
    Flee(Vec3),
    /// In picchiata verso il punto dove stava chi gioca.
    Dive(Vec3),
}

pub struct Otre {
    pub id: u32,
    sack: Option<Body>,
    arms: [Option<Body>; ARMS],
    swing: [Vec3; ARMS],
    pub pos: Vec3,
    pub vel: Vec3,
    pub act: Act,
    pub t: f32,
    /// Quanto è gonfio, 0..1: è anche quanta luce fa.
    pub full: f32,
    size: usize,
    pub pool: f32,
    pub alive: bool,
    /// Scoppiando fa danno: se era già gonfio per buttarsi addosso a qualcuno.
    pub live: bool,
    pub mode: Mode,
    home: Vec3,
    way: f32,
    seed: f32,
}
impl Otre {
    fn new(pos: Vec3, mode: Mode, ids: &mut u32, rng: &mut Rng) -> Otre {
        let mut make = |k: usize| {
            *ids += 1;
            Body::new(*ids, shapes()[k].clone(), Pose::identity())
        };
        let sack = make(0);
        let mut o = Otre {
            id: sack.id,
            sack: Some(sack),
            arms: [(); ARMS].map(|_| Some(make(5))),
            swing: [Vec3::NEG_Y; ARMS],
            pos,
            vel: Vec3::ZERO,
            act: Act::Float,
            t: 0.0,
            full: 0.0,
            size: 0,
            pool: 1.0,
            alive: true,
            live: false,
            mode,
            home: pos,
            way: if rng.f() < 0.5 { -1.0 } else { 1.0 },
            seed: rng.f() * 50.0,
        };
        o.place(1.0);
        o.bodies_mut().for_each(|b| b.prev = b.pose);
        o
    }
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * 0.12 * SIZES[self.size]
    }
    /// Quanto è largo adesso.
    pub fn girth(&self) -> f32 {
        0.17 * SIZES[self.size]
    }
    pub fn awake(&self) -> bool {
        self.act != Act::Float
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.sack.iter().chain(self.arms.iter().flatten())
    }
    fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        self.sack.iter_mut().chain(self.arms.iter_mut().flatten())
    }
    fn set(&mut self, act: Act) {
        (self.act, self.t) = (act, 0.0);
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Vec3, u8)> {
        let c = self.center();
        let along = (c - o).dot(d);
        let miss = (o + d * along.max(0.0)).distance(c);
        if miss > 1.2 || along < 0.0 {
            return None;
        }
        let b = self.sack.as_ref()?;
        if let Some(h) = super::voxel::raycast_world(&b.grid, &b.pose, o, d, max) {
            return Some((h.t, b.pose.rotation * h.normal, b.grid.get(h.cell)));
        }
        // è piccolo e non sta mai fermo: un colpo che lo sfiora vale come preso
        (miss < self.girth() + 0.12 && along < max).then_some((along, -d, mat::MUSCLE))
    }

    pub fn damage(&mut self, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        // tre colpi di Caldaia, uno di tutto il resto
        self.smite(if shot.force > 3.0 { 1.0 } else if shot.heat > 0.0 { 0.12 } else { 0.34 }, dir, shot.force, rng, out);
    }
    pub fn smite(&mut self, by: f32, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.pool -= by;
        self.vel += dir * (1.0 + force);
        if self.pool <= 0.0 {
            self.die(dir, force, rng, out);
        } else {
            out.ev.push(Ev::Sound(Snd::Flesh, self.pos, 0.6));
        }
    }
    /// Scoppia: la vescica è solo pelle, restano le costole e i filamenti.
    pub fn die(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.alive = false;
        let c = self.center();
        out.ev.push(Ev::Severed(c));
        out.ev.push(Ev::Pop(c));
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        if let Some(b) = self.sack.take() {
            let g = &b.grid;
            out.ev.push(Ev::Voxels {
                cells: g.solid().map(|i| (b.pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect(),
                size: VOX * 1.4,
                dir: (dir + Vec3::Y * 0.4).normalize_or(Vec3::Y),
                force: force.max(3.0) + 3.0 * self.full,
            });
        }
        for a in self.arms.iter_mut().filter_map(|a| a.take()) {
            let vel = self.vel * 0.4 + dir * 2.0 + vec3(rng.s(), 1.5 + rng.f(), rng.s()) * 1.8;
            let ang = vec3(rng.s(), rng.s(), rng.s()) * 12.0;
            out.groups.push(Group { items: vec![(a.grid, a.pose)], links: vec![], vel, ang });
        }
    }

    fn place(&mut self, dt: f32) {
        let t = self.t + self.seed;
        // si inclina verso dove va, e la vescica trema quando è tesa
        let lean = flat(self.vel).clamp_length_max(14.0) * 0.045;
        let shake = self.full * 0.05;
        let up = (Vec3::Y
            + lean
            + vec3((t * 41.0).sin(), 0.0, (t * 37.0).cos()) * shake
            + vec3(drift(t * 0.7, self.seed), 0.0, drift(t * 0.6, self.seed + 9.0)) * 0.10)
            .normalize();
        let q = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(self.seed + t * 0.5 * self.way);
        let root = Pose::from_parts(self.pos, q);
        if let Some(b) = &mut self.sack {
            b.pose = root;
        }
        for k in 0..ARMS {
            let a = k as f32 * TAU / ARMS as f32 + 0.5;
            let hip = root.transform_point(vec3(a.cos() * 0.035, -0.10, a.sin() * 0.035));
            // ognuno penzola in ritardo, col suo tempo
            let own = |w: u32| dice(self.id, k, 0, w);
            let sway = vec3(drift(t * 1.3, own(1) * 30.0), 0.0, drift(t * 1.1, own(2) * 30.0)) * 0.35;
            let out = q * vec3(a.cos(), 0.0, a.sin()) * (0.20 + 0.45 * self.full);
            let want = (Vec3::NEG_Y + out + sway - self.vel * (0.09 + 0.03 * own(3))).normalize_or(Vec3::NEG_Y);
            self.swing[k] = (self.swing[k] + (want - self.swing[k]) * damp(7.0 + 3.0 * own(4), dt)).normalize_or(want);
            if let Some(b) = &mut self.arms[k] {
                b.pose = Pose::from_parts(hip, Quat::from_rotation_arc(Vec3::NEG_Y, self.swing[k]));
            }
        }
    }
    /// La vescica cambia taglia a scatti, come se pompasse.
    fn inflate(&mut self) {
        let want = ((self.full * SIZES.len() as f32) as usize).min(SIZES.len() - 1);
        if want != self.size
            && let Some(b) = &mut self.sack
        {
            let rev = b.grid.rev;
            b.grid = shapes()[want].clone();
            // la grafica rifà la superficie solo se la versione cambia
            b.grid.rev = rev + 1;
            self.size = want;
        }
    }
}

impl World {
    /// Un colpo che prende chi sta in un punto: `hit` dice quanto fa male e verso dove spinge.
    pub(super) fn prick(&mut self, hit: impl Fn(Vec3) -> Option<(f32, Vec3)>, out: &mut Out) {
        for k in 0..self.otri.len() {
            if let Some((by, dir)) = hit(self.otri[k].center()).filter(|_| self.otri[k].alive) {
                self.otri[k].smite(by, dir, 3.0, &mut self.rng, out);
                self.touch(self.otri[k].id);
            }
        }
    }
    pub fn spawn_otre(&mut self, at: Vec3, mode: Mode) {
        let at = self.soil.on(at) + Vec3::Y * 2.6;
        let o = Otre::new(at, mode, &mut self.ids, &mut self.rng);
        self.otri.push(o);
    }
    /// Il nido ancora vivo più vicino: il centro.
    fn hive(&self, at: Vec3) -> Option<usize> {
        let far = |k: &usize| flat(self.nests[*k].at - at).length();
        let live = |k: &usize| self.nests[*k].pure.is_none() && !self.nests[*k].lone();
        (0..self.nests.len()).filter(live).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    pub(super) fn run_otri(&mut self, out: &mut Out) {
        // chi sta per comparire: uno a passo, così un'orda intera non si sente
        if let Some((at, big, mind)) = self.due.pop() {
            self.join(at, big, mind);
        }
        let mut otri = std::mem::take(&mut self.otri);
        let mut busy = otri.iter().filter(|o| o.awake()).count();
        let (mut arrived, mut bang): (Vec<Vec3>, Vec<Vec3>) = (vec![], vec![]);
        for o in &mut otri {
            o.bodies_mut().for_each(|b| b.prev = b.pose);
            if !o.alive {
                continue;
            }
            let who = self.nearest(o.pos);
            let (c, hp) = (self.players[who].pos, self.players[who].hp);
            let floor = self.soil.at(o.pos);
            let time = o.t + o.seed;
            o.t += DT;
            let far = flat(o.pos - c).length();
            // dove vuole andare, con che fretta, e quanto si gonfia
            let (want, mut pull): (Vec3, f32);
            pull = 3.0;
            let mut swell = 0.0;
            match o.act {
                Act::Float => {
                    // sta sopra il più vicino dei suoi; senza più nessuno resta dov'è
                    let near = self.pack.iter().map(|f| f.pos).filter(|p| p.distance(o.home) < 18.0);
                    if let Some(p) = near.min_by(|a, b| a.distance(o.pos).total_cmp(&b.distance(o.pos))) {
                        o.home = p;
                    }
                    let to = o.home + vec3((time * 0.5).sin(), 0.0, (time * 0.4).cos()) * 1.6;
                    let high = floor + 2.7 + 0.35 * (time * 1.3).sin();
                    want = (flat(to - o.pos) * 0.8).clamp_length_max(2.4) + Vec3::Y * (high - o.pos.y) * 1.5;
                    if o.mode == Mode::Fight && busy < BUSY && hp > 0.0 {
                        let told = far < 40.0
                            && (self.pack.iter().any(|f| f.mind.aware() && f.pos.distance(o.pos) < NEAR)
                                || self.fleas.iter().any(|f| f.mind.aware() && f.pos.distance(o.pos) < NEAR));
                        if told || far < SIGHT && self.tick % 10 == o.id % 10 && self.sees(o.pos, c + Vec3::Y * 1.3) {
                            busy += 1;
                            o.set(Act::Buzz(0.0));
                            out.ev.push(Ev::Sound(Snd::Trill, o.pos, 1.6));
                            out.ev.push(Ev::Label("Un otre ti ha visto: scoppialo prima che voli via".into()));
                        }
                    }
                }
                Act::Buzz(gone) => {
                    let k = ((gone / TURNS) as usize).min(RINGS.len() - 1);
                    let r = RINGS[k];
                    // un cerchio alla volta: il successivo è più stretto
                    let d = flat(o.pos - c);
                    let a = d.z.atan2(d.x) + o.way * (0.35 + 1.2 / r);
                    let high = c.y + 2.0 + 0.7 * (time * 2.1).sin() + 0.3 * k as f32;
                    let to = c + vec3(a.cos(), 0.0, a.sin()) * r;
                    let quick = if far > r + 6.0 { BUZZ * 1.5 } else { BUZZ };
                    want = flat(to - o.pos).normalize_or_zero() * quick
                        + Vec3::Y * (high.max(floor + 1.2) - o.pos.y) * 3.0
                        + vec3((time * 9.0).sin(), (time * 7.0).cos(), (time * 8.0).sin()) * 0.9;
                    pull = 5.0;
                    swell = 0.18 * k as f32 / (RINGS.len() - 1) as f32;
                    if far < r + 4.0 {
                        o.act = Act::Buzz(gone + quick * DT / (r * TAU));
                    }
                    if (time * 2.0) as u32 != ((time - DT) * 2.0) as u32 {
                        out.ev.push(Ev::Sound(Snd::Trill, o.pos, 0.5 + 0.15 * k as f32));
                    }
                    if hp <= 0.0 {
                        (o.home, o.act) = (o.pos, Act::Float);
                    } else if gone > TURNS * RINGS.len() as f32 {
                        o.live = self.hive(o.pos).is_none();
                        o.set(Act::Swell);
                        out.ev.push(Ev::Sound(Snd::Steam, o.pos, 1.0));
                        let what = if o.live { "si butta su di te" } else { "vola verso il nido" };
                        out.ev.push(Ev::Label(format!("L'otre si gonfia: tra poco {what}")));
                    }
                }
                Act::Swell => {
                    want = Vec3::Y * 1.6;
                    swell = 0.2 + 0.8 * (o.t / SWELL).min(1.0);
                    if o.t > SWELL {
                        match self.hive(o.pos) {
                            Some(k) if !o.live => o.set(Act::Flee(self.nests[k].at)),
                            // guarda dov'è adesso: chi si sposta lo schiva
                            _ => {
                                o.live = true;
                                o.set(Act::Dive(c + Vec3::Y * 0.7));
                            }
                        }
                        out.ev.push(Ev::Sound(Snd::Whoosh, o.pos, 1.6));
                    }
                }
                Act::Flee(to) => {
                    swell = 1.0;
                    let d = flat(to - o.pos);
                    // prima su, poi dritto; sopra il nido ci cade dentro
                    let climb = (o.t / 1.2).min(1.0);
                    let high = if d.length() < 16.0 { to.y + d.length() } else { floor.max(c.y) + HIGH };
                    want = d.normalize_or_zero() * FLY * climb + Vec3::Y * (high - o.pos.y).clamp(-FLY, 11.0);
                    pull = 4.0;
                    if d.length() < 4.0 {
                        o.alive = false;
                        arrived.push(to);
                    }
                }
                Act::Dive(to) => {
                    swell = 1.0;
                    let d = to - o.pos;
                    want = d.normalize_or(Vec3::NEG_Y) * DIVE;
                    pull = 9.0;
                    if d.length() < 0.9 || o.pos.y < floor + 0.25 || o.t > 2.5 {
                        o.die(Vec3::Y, 4.0, &mut self.rng, out);
                    }
                }
            }
            o.vel += (want - o.vel) * damp(pull, DT);
            o.pos += o.vel * DT;
            if !matches!(o.act, Act::Flee(_)) {
                if let Some((push, _)) = self.props.probe(o.pos - Vec3::Y * 0.3, 0.32, 0.0, 0.7) {
                    o.pos += flat(push);
                    // contro un muro la picchiata finisce lì
                    if matches!(o.act, Act::Dive(_)) {
                        o.die(Vec3::Y, 4.0, &mut self.rng, out);
                    }
                }
                o.pos.y = o.pos.y.max(floor + 0.2);
            }
            o.full += (swell - o.full) * damp(if swell > o.full { 6.0 } else { 2.0 }, DT);
            if swell == 1.0 {
                o.full = 1.0;
            }
            if o.alive {
                o.inflate();
                o.place(DT);
                if matches!(o.act, Act::Flee(_) | Act::Dive(_)) && self.tick % 2 == 0 {
                    out.ev.push(Ev::Fire(vec![o.pos - Vec3::Y * 0.2, o.pos - o.vel * 0.02]));
                }
            }
        }
        // da bomba scoppia comunque finisca: anche abbattuto prima, ma allora lontano da chi gioca
        bang.extend(otri.iter().filter(|o| !o.alive && o.live).map(|o| o.center()));
        let dead: Vec<u32> = otri.iter().filter(|o| !o.alive).map(|o| o.id).collect();
        dead.into_iter().for_each(|id| self.alms(id, super::miracle::ALMS[0]));
        otri.retain(|o| o.alive);
        // intanto può esserne nato un altro
        otri.append(&mut self.otri);
        self.otri = otri;
        for at in bang {
            self.blast(at, out);
            for who in 0..self.players.len() {
                let d = self.players[who].pos + Vec3::Y * 0.9 - at;
                let k = 1.0 - d.length() / BURST.0;
                if k > 0.0 {
                    out.hurt.push((d.normalize_or(Vec3::Y) * 3.0, BURST.1 * (0.35 + 0.65 * k)));
                    self.wound(who, out);
                }
            }
        }
        for to in arrived {
            self.answer(to, out);
        }
    }

    /// Il nido è stato avvisato: dal bordo più vicino a chi gioca esce un'orda che sa già dove andare.
    fn answer(&mut self, hive: Vec3, out: &mut Out) {
        self.stirred += 1;
        out.ev.push(Ev::Blast(self.soil.on(hive) + Vec3::Y * 4.0));
        out.ev.push(Ev::Sound(Snd::Roar, hive, 2.0));
        out.ev.push(Ev::Label("L'otre ha raggiunto il nido: arriva un'orda".into()));
        let Some(k) = self.nests.iter().position(|n| n.at == hive) else { return };
        let me = self.players[self.nearest(hive)].pos;
        let to = flat(me - hive).normalize_or(Vec3::X);
        let edge = |d: Vec3| (0..90).map(|i| hive + d * i as f32 * 2.0).find(|p| self.nests[k].inside(*p) < -7.0);
        // chi gioca è sull'orlo o già dentro: escono dalla stanza più vicina che non gli stia addosso
        let rooms = self.nests[k].plan.rooms.iter().map(|r| hive + vec3(r.at.x, 0.0, r.at.y));
        let gap = |p: &Vec3| flat(*p - me).length();
        let room = rooms.filter(|p| gap(p) > CLOSE).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        // tre bocche affiancate, così non escono in fila
        let mouths: Vec<Vec3> = [0.0, 0.3, -0.3]
            .iter()
            .map(|a| {
                let out = edge(Quat::from_rotation_y(*a) * to).filter(|p| gap(p) > CLOSE);
                self.soil.on(out.or(room).unwrap_or(hive))
            })
            .collect();
        let room = FULL.saturating_sub(self.alive() + self.due.len());
        let all = HORDE.0 + HORDE.1;
        for i in 0..all.min(room) {
            // mescolati: ogni quattro o cinque pulci uno scorticato
            let big = i * HORDE.0 / all != (i + 1) * HORDE.0 / all;
            let at = self.berth(mouths[i % 3], i / 3);
            self.due.push((at, big, Mind::sent()));
        }
        mouths.iter().for_each(|m| out.ev.push(Ev::Dust(*m, 3.0)));
    }

    /// Mette in arrivo un gruppo attorno ad `at`.
    pub(super) fn gather_at(&mut self, at: Vec3, big: usize, small: usize, mind: Mind) {
        for i in 0..big + small {
            let p = self.berth(at, i);
            self.due.push((p, i < big, mind.clone()));
        }
    }
    /// Uno nuovo in `at`, con in testa `mind`.
    fn join(&mut self, at: Vec3, big: bool, mind: Mind) {
        let d = self.players[0].pos - at;
        let yaw = (-d.x).atan2(-d.z);
        if big {
            self.spawn_flayed(at, yaw, Mode::Fight);
            self.pack.last_mut().unwrap().mind = mind;
        } else {
            let i = self.spawn_flea(at, yaw, Mode::Fight);
            self.fleas[i].mind = mind;
        }
    }
}
