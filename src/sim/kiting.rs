//! Come vive l'aquilone: vola in cerchio attorno a chi gioca, si ferma, prende la mira e gli tira l'arpione. Se lo prende
//! lo trascina a strattoni verso gli altri, finché l'arpione si strappa o qualcuno taglia il tendine.
//! Ogni pezzo perso lo cambia: pelle bucata = scende; stecca spezzata = si avvita e cade; rocchetto rotto = non può più
//! tirare e si butta giù a graffiare; coda tagliata = sbanda e mira peggio. A terra striscia sugli uncini, e avanza ancora.
use super::flayed::{damp, flat};
use super::gait::drift;
use super::kite::{BRIDLE_AT, CORD, DRUM, EYE, HIND, KNOT, LINK, LIPS, REEL, SPAR, TEETH, shapes};
use super::voxel::{Grid, mat, raycast_world};
use super::{Body, DT, Ev, Group, Mode, Out, Rng, Shot, Snd, Target, World, own, wrap};
use bevy::math::{IVec3, Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::TAU;

/// Vita del tronco: un colpo pesante, uno di Caldaia, un istante di fiamma. E quanto conta un colpo sulla pelle.
const HURT: (f32, f32, f32) = (0.34, 0.060, 0.018);
const SKIN: f32 = 0.12;
/// Da che distanza si accorge di chi gioca.
const SIGHT: f32 = 46.0;
/// Il cerchio che gli fa attorno, quanto sta in alto, quanto va veloce.
const RING: f32 = 23.0;
const HIGH: f32 = 12.5;
const GLIDE: f32 = 9.5;
/// Quanto prende la mira: da fermo, col dente che rientra nella guaina. Si vede e si sente.
pub const AIM: f32 = 1.35;
/// L'arpione: metri al secondo, fin dove arriva, quanto deve passare vicino.
const FLY: f32 = 46.0;
const REACH: f32 = 42.0;
const NEAR: f32 = 0.62;
/// Fra un lancio e l'altro, e quanto ci mette a ricrescere il dente.
const REST: (f32, f32) = (8.0, 13.0);
const GROW: f32 = 10.0;
/// Agganciato: per quanto al massimo, uno strattone ogni tanto, quanto dura, quanto accorcia il tendine.
const HOLD: f32 = 7.0;
const BEAT: f32 = 1.15;
const YANK: f32 = 0.38;
const HAUL: f32 = 2.6;
/// Danni: l'arpione che entra, che si strappa, un graffio.
const PAIN: (f32, f32, f32) = (9.0, 11.0, 12.0);
/// Quanta pelle deve restare a una vela, e a tutte insieme, per stare in aria.
const TORN: f32 = 0.42;
const SINK: f32 = 0.55;
const CRAWL: f32 = 2.1;
/// Quanto sta alto da terra il tronco, poggiato sugli uncini e sul rocchetto.
const LOW: f32 = 0.78;
const TAIL: usize = 13;
const BRIDLE: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Gira sopra il suo gruppo.
    Drift,
    Circle,
    Aim,
    /// L'arpione è in volo, con questa velocità.
    Throw(Vec3),
    /// Piantato in qualcosa: lo strappa via.
    Stuck,
    /// Ha preso chi gioca, il numero tale.
    Hook(usize),
    /// Riavvolge.
    Wind,
    /// Il tendine è saltato mentre tirava: vola all'indietro.
    Reel,
    /// Senza rocchetto si butta verso questo punto a graffiare.
    Swoop(Vec3),
    Fall,
    Crawl,
}
/// Come sta usando l'aria mentre gira. Non sta mai a lungo in un modo solo: sale battendo le ali, plana, si butta e
/// trasforma la quota in velocità, vira di scatto dall'altra parte, prende una raffica in faccia e si impenna.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Air {
    Beat,
    Soar,
    Stoop,
    Veer,
    Gust,
}
/// Le ali: quanto alte, quanto raccolte indietro, quanto ampio e quanto rapido il battito.
#[derive(Clone, Copy)]
struct Span {
    up: f32,
    row: f32,
    amp: f32,
    quick: f32,
}
const PLAIN: Span = Span { up: 0.10, row: 0.0, amp: 0.11, quick: 1.7 };
/// Dove prende un colpo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Trunk,
    Wing(usize),
    Drum,
    Tail(usize),
    Line,
}

pub struct Kite {
    pub id: u32,
    trunk: Option<Body>,
    /// Davanti a destra e a sinistra, dietro a destra e a sinistra.
    wings: [Option<Body>; 4],
    /// Pelle che aveva da intera, e quanta ne resta, 0..1.
    full: [usize; 4],
    skin: [f32; 4],
    /// La stecca che regge quella vela è spezzata.
    pub broken: [bool; 4],
    tooth: Option<Body>,
    drum: Option<Body>,
    /// Il tratto di tendine dal rocchetto alla guaina.
    feed: Option<Body>,
    ties: [Vec<Body>; 4],
    tail: Vec<Body>,
    /// I nodi della coda, dove sono e dov'erano: è una catena col suo peso. L'età serve a non muoverla due volte.
    lash: Vec<(Vec3, Vec3)>,
    lashed: f32,
    line: Vec<Body>,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pitch: f32,
    roll: f32,
    turn: f32,
    /// Quanto in fretta cambiano beccheggio e rollio.
    veer: (f32, f32),
    pub air: Air,
    /// E quello prima, per non ripetersi.
    before: Air,
    /// Secondi prima di cambiare modo, e quando ha perso l'assetto per una raffica: di quanto, da che parte.
    left: f32,
    puff: f32,
    span: Span,
    goal: Span,
    /// A che punto è il battito, in radianti.
    beat: f32,
    /// Quanto le ali si flettono sotto il peso, e quanto in fretta: una molla.
    bend: (f32, f32),
    was: Vec3,
    /// Posa fissa, per guardarlo.
    tilt: Vec3,
    pub t: f32,
    age: f32,
    pub act: Act,
    /// Punta dell'arpione quando è fuori, e verso dove guarda.
    pub tip: Vec3,
    way: Vec3,
    /// Quanto tendine è fuori, e quanto è molle.
    pub rope: f32,
    slack: f32,
    /// Resistenza del tendine e del rocchetto.
    cord: f32,
    reel: f32,
    spin: f32,
    /// Quanto è rientrato il dente, e quanto è cresciuto: 1 = pronto.
    draw: f32,
    pub grown: f32,
    pub rest: f32,
    pub pool: f32,
    pub alive: bool,
    pub mode: Mode,
    home: Vec3,
    side: f32,
    burn: f32,
    pub still: f32,
    sore: f32,
}

fn mirror(k: usize) -> f32 {
    if k % 2 == 0 { 1.0 } else { -1.0 }
}
/// Il punto in mezzo alla vela `k`, nel suo sistema.
fn middle(k: usize) -> Vec3 {
    vec3(1.15 * mirror(k), 0.25, if k < 2 { -0.65 } else { 0.70 })
}
fn between(a: Vec3, b: Vec3) -> Pose {
    Pose::from_parts(a, Quat::from_rotation_arc(Vec3::NEG_Y, (b - a).normalize_or(Vec3::NEG_Y)))
}
fn skin(g: &Grid) -> usize {
    g.cells.iter().filter(|m| matches!(**m, mat::SAIL | mat::FLESH)).count()
}
/// La stecca tiene ancora fino alla briglia?
fn whole(g: &Grid, k: usize) -> bool {
    let (stick, end) = if k < 2 { (SPAR, BRIDLE_AT.0) } else { (HIND, BRIDLE_AT.1) };
    let at = |s: f32| stick.at(s) * vec3(mirror(k), 1.0, 1.0);
    (0..=36).all(|i| {
        let s = 0.10 + (end - 0.10) * i as f32 / 36.0;
        let (p, way) = (at(s), (at(s + 0.01) - at(s - 0.01)).normalize());
        let c = ((p - g.origin) / g.size).floor().as_ivec3();
        // una fetta sottile di traverso: basta che lì non ci sia più osso
        (0..125).map(|n| c + IVec3::new(n % 5, n / 5 % 5, n / 25) - 2).any(|c| {
            let d = g.center(c) - p;
            let along = d.dot(way);
            g.get(c) == mat::BONE && along.abs() < 0.040 && (d - way * along).length() < 0.10
        })
    })
}

impl Kite {
    fn new(pos: Vec3, yaw: f32, mode: Mode, ids: &mut u32) -> Kite {
        let mut make = |k: usize| {
            *ids += 1;
            Body::new(*ids, shapes()[k].clone(), Pose::identity())
        };
        let trunk = make(0);
        let id = trunk.id;
        let mut k = Kite {
            id,
            trunk: Some(trunk),
            wings: [1, 2, 3, 4].map(|k| Some(make(k))),
            full: [1, 2, 3, 4].map(|k| skin(&shapes()[k]).max(1)),
            skin: [1.0; 4],
            broken: [false; 4],
            tooth: Some(make(5)),
            drum: Some(make(8)),
            feed: Some(make(7)),
            ties: [(); 4].map(|_| (0..BRIDLE).map(|_| make(7)).collect()),
            tail: (0..TAIL).map(|_| make(6)).collect(),
            lash: vec![],
            lashed: -1.0,
            line: vec![],
            pos,
            vel: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            turn: 0.0,
            veer: (0.0, 0.0),
            air: Air::Soar,
            before: Air::Soar,
            left: 1.0,
            puff: 0.0,
            span: PLAIN,
            goal: PLAIN,
            beat: own(id) * TAU,
            bend: (0.0, 0.0),
            was: Vec3::ZERO,
            tilt: Vec3::ZERO,
            t: 0.0,
            age: own(id) * 40.0,
            act: Act::Drift,
            tip: pos,
            way: Vec3::NEG_Z,
            rope: 0.0,
            slack: 0.0,
            cord: 1.0,
            reel: 1.0,
            spin: 0.0,
            draw: 0.0,
            grown: 1.0,
            rest: 3.0,
            pool: 1.0,
            alive: true,
            mode,
            home: pos,
            side: if own(id) < 0.5 { -1.0 } else { 1.0 },
            burn: 0.0,
            still: 0.0,
            sore: 0.0,
        };
        k.place(ids);
        k.bodies_mut().for_each(|b| b.prev = b.pose);
        k
    }
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        let one = self.trunk.iter().chain(self.wings.iter().flatten()).chain(&self.tooth).chain(&self.drum);
        one.chain(&self.feed).chain(self.ties.iter().flatten()).chain(&self.tail).chain(&self.line)
    }
    fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        let one = self.trunk.iter_mut().chain(self.wings.iter_mut().flatten());
        let one = one.chain(&mut self.tooth).chain(&mut self.drum).chain(&mut self.feed);
        one.chain(self.ties.iter_mut().flatten()).chain(&mut self.tail).chain(&mut self.line)
    }
    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * 0.05
    }
    pub fn awake(&self) -> bool {
        self.act != Act::Drift
    }
    /// L'arpione è fuori dalla guaina, attaccato al suo tendine.
    pub fn out(&self) -> bool {
        matches!(self.act, Act::Throw(_) | Act::Stuck | Act::Hook(_) | Act::Wind)
    }
    /// Quanto è inclinato di lato, in radianti.
    pub fn bank(&self) -> f32 {
        self.roll
    }
    pub fn grounded(&self) -> bool {
        self.act == Act::Crawl
    }
    /// Quanto regge ogni vela, 0..1.
    pub fn sail(&self, k: usize) -> f32 {
        if self.broken[k] || self.broken[k % 2] { 0.0 } else { self.skin[k] }
    }
    pub fn lift(&self) -> f32 {
        (0..4).map(|k| self.sail(k)).sum::<f32>() / 4.0
    }
    /// Un punto della stecca che regge la vela `k`, per prove e scene.
    pub fn on_wing(&self, k: usize, s: f32) -> Vec3 {
        let p = if k < 2 { SPAR.at(s) } else { HIND.at(s) } * vec3(mirror(k), 1.0, 1.0);
        self.wings[k].as_ref().map_or(self.pos, |b| b.pose.transform_point(p))
    }
    /// Un punto del tendine fuori, dalla bocca all'arpione.
    pub fn on_line(&self, s: f32) -> Vec3 {
        self.along(self.lips(), self.tail_of_tooth(), s)
    }
    /// Un punto della pelle, lontano dalle stecche.
    pub fn on_skin(&self, k: usize, s: f32, turn: f32) -> Vec3 {
        let a = if k < 2 { -0.10 - 1.45 * turn } else { 0.10 + 1.40 * turn };
        let far = 1.9 * s;
        let o = vec3(a.cos() * far * mirror(k), 1.6, a.sin() * far);
        let Some(b) = &self.wings[k] else { return self.pos };
        let hit = b.grid.raycast(o, Vec3::NEG_Y, 3.0);
        b.pose.transform_point(o + Vec3::NEG_Y * hit.map_or(1.3, |h| h.t))
    }
    fn set(&mut self, act: Act) {
        (self.act, self.t) = (act, 0.0);
    }
    fn root(&self) -> Pose {
        self.trunk.as_ref().map_or(Pose::from_parts(self.pos, Quat::IDENTITY), |b| b.pose)
    }
    /// La bocca della guaina: da lì parte l'arpione.
    pub fn lips(&self) -> Vec3 {
        self.root().transform_point(LIPS)
    }

    // ------------------------------------------------------------- i colpi

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Hit, Vec3, u8)> {
        let c = self.center();
        let miss = (o + d * (c - o).dot(d).max(0.0)).distance(c);
        let mut best: Option<(f32, Hit, Vec3, u8)> = None;
        if miss < 6.0 {
            let mut test = |b: &Body, hit: Hit| {
                if let Some(h) = raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                    best = Some((h.t, hit, b.pose.rotation * h.normal, b.grid.get(h.cell)));
                }
            };
            self.trunk.iter().chain(&self.tooth).filter(|b| !self.out() || b.id == self.id).for_each(|b| test(b, Hit::Trunk));
            self.wings.iter().enumerate().for_each(|(k, b)| b.iter().for_each(|b| test(b, Hit::Wing(k))));
            self.drum.iter().for_each(|b| test(b, Hit::Drum));
            self.tail.iter().enumerate().for_each(|(k, b)| test(b, Hit::Tail(k)));
        }
        // il tendine è sottile: chi gli tira vicino lo prende, ma chi mira al corpo prende il corpo
        if best.is_none() && self.out() {
            let (a, b) = (self.lips(), self.tail_of_tooth());
            let n = (a.distance(b) / 0.25) as usize + 1;
            let near = |p: &Vec3| {
                let along = (*p - o).dot(d);
                (along > 1.0 && along < max && (o + d * along).distance(*p) < 0.14 + 0.007 * along).then_some(along)
            };
            let hit = (0..=n).filter_map(|i| near(&self.along(a, b, i as f32 / n as f32))).min_by(f32::total_cmp);
            best = hit.map(|t| (t, Hit::Line, -d, mat::SINEW));
        }
        best
    }
    fn tail_of_tooth(&self) -> Vec3 {
        self.tip - self.way * 0.98
    }
    /// Un punto del tendine fra la bocca e l'arpione: molle fa la pancia, teso trema.
    fn along(&self, a: Vec3, b: Vec3, s: f32) -> Vec3 {
        let belly = 4.0 * s * (1.0 - s);
        let hum = (1.0 - self.slack) * 0.018 * (self.age * 70.0).sin();
        a.lerp(b, s) + Vec3::NEG_Y * belly * (self.slack * 0.10 * a.distance(b)) + Vec3::Y * hum * belly
    }

    pub fn damage(&mut self, hit: Hit, at: Vec3, dir: Vec3, shot: &Shot, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        if self.still > 0.0 && shot.force > 0.5 {
            return self.smash(dir, rng, out);
        }
        let by = if shot.force > 3.0 {
            HURT.0
        } else if shot.heat > 0.0 {
            HURT.2
        } else {
            HURT.1 * (shot.power / 1.3)
        };
        if shot.heat > 0.0 && shot.force < 1.0 {
            self.burn = self.burn.max(0.8);
        }
        self.vel += dir * (0.25 * shot.force).min(2.0);
        match hit {
            Hit::Line => {
                self.cord -= if shot.force > 3.0 { 1.0 } else { 0.5 * (shot.power / 1.3).max(0.2) };
                out.ev.push(Ev::Sound(Snd::Flesh, at, 0.7));
                if self.cord <= 0.0 {
                    self.snap(at, out);
                }
                return;
            }
            Hit::Trunk => {
                self.pool -= by;
                if let Some(b) = &mut self.trunk {
                    dig(b, at, dir, shot.radius, shot, out);
                    out.ev.push(Ev::Dent { body: b.id, at, dir, deep: super::dent(shot.force) });
                }
                // una botta forte gli guasta la mira
                if self.act == Act::Aim && shot.force > 3.0 {
                    self.rest = 2.5;
                    self.set(Act::Circle);
                }
            }
            Hit::Wing(k) => {
                self.pool -= by * SKIN;
                self.tear(k, at, dir, shot.radius * 2.0, shot, out);
            }
            Hit::Drum => {
                self.pool -= by * 0.5;
                self.reel -= by * 1.6;
                if let Some(b) = &mut self.drum {
                    dig(b, at, dir, shot.radius, shot, out);
                }
                if self.reel <= 0.0 {
                    self.unreel(dir, rng, out);
                }
            }
            Hit::Tail(k) => {
                self.pool -= by * SKIN;
                for b in self.tail.drain(k..) {
                    out.groups.push(loose(b, self.vel + dir * 2.0, rng));
                }
                out.ev.push(Ev::Severed(at));
                out.ev.push(Ev::Sound(Snd::Crack, at, 0.8));
            }
        }
        if self.pool <= 0.0 {
            self.die(dir, shot.force, rng, out);
        }
    }
    /// Un buco in una vela. La pelle è tesa: si apre più larga del colpo, e quel che non è più attaccato vola via.
    fn tear(&mut self, k: usize, at: Vec3, dir: Vec3, r: f32, shot: &Shot, out: &mut Out) {
        let full = self.full[k];
        let Some(b) = &mut self.wings[k] else { return };
        dig(b, at, dir, shot.radius, shot, out);
        let c = b.pose.inverse_transform_point(at);
        let span = IVec3::splat((r * 1.3 / b.grid.size).ceil() as i32);
        let mid = ((c - b.grid.origin) / b.grid.size).floor().as_ivec3();
        let mut rags = vec![];
        for n in 0..(span.x * 2 + 1).pow(3) {
            let w = span.x * 2 + 1;
            let q = mid + IVec3::new(n % w, n / w % w, n / (w * w)) - span;
            let skin = matches!(b.grid.get(q), mat::SAIL | mat::FLESH);
            if skin && b.grid.center(q).distance(c) < r * (0.75 + 0.5 * super::voxel::hash3(q, 31)) {
                rags.push((b.pose.transform_point(b.grid.center(q)), b.grid.get(q)));
                let i = b.grid.idx(q).unwrap();
                b.grid.remove(i);
            }
        }
        if !rags.is_empty() {
            out.ev.push(Ev::Voxels { cells: rags, size: 0.05, dir, force: (shot.force + 0.6).min(4.0) });
        }
        out.ev.push(Ev::Sound(Snd::Flesh, at, 0.6));
        let near = |g: &Grid, c: &[usize]| {
            c.iter().map(|i| g.center(g.cell_of(*i)).length()).fold(f32::MAX, f32::min)
        };
        let mut parts = b.grid.components();
        if parts.len() > 1 {
            // resta chi è attaccato al nodo
            let keep = (0..parts.len()).min_by(|x, y| {
                let d = |i: usize| near(&b.grid, &parts[i]) - parts[i].len() as f32 * 1e-4;
                d(*x).total_cmp(&d(*y))
            });
            parts.remove(keep.unwrap_or(0));
            for c in parts {
                let g = b.grid.extract(&c);
                c.iter().for_each(|i| _ = b.grid.remove(*i));
                if g.count > 30 {
                    let vel = self.vel * 0.6 + dir * 1.5;
                    out.groups.push(Group { items: vec![(g, b.pose)], links: vec![], vel, ang: dir * 2.0 });
                }
            }
        }
        let left = skin(&b.grid) as f32 / full as f32;
        self.skin[k] = left;
        let cracked = !self.broken[k] && (left < TORN || !whole(&b.grid, k));
        if cracked {
            self.broken[k] = true;
            let ties = std::mem::take(&mut self.ties[k]);
            drops(ties.iter().map(|b| b.pose.translation), dir, out);
            out.ev.push(Ev::Severed(at));
            out.ev.push(Ev::Sound(Snd::Crack, at, 1.6));
            out.ev.push(Ev::Sound(Snd::Groan, self.pos, 1.0));
        }
    }
    /// Il tendine si spezza in `at`: l'arpione resta dov'è, e chi tirava vola all'indietro.
    fn snap(&mut self, at: Vec3, out: &mut Out) {
        if !self.out() {
            return;
        }
        let pull = matches!(self.act, Act::Hook(_) | Act::Stuck);
        out.ev.push(Ev::Severed(at));
        out.ev.push(Ev::Sound(Snd::Crack, at, 1.4));
        self.shed(out);
        if self.act != Act::Fall && self.act != Act::Crawl {
            self.set(if pull { Act::Reel } else { Act::Circle });
            if pull {
                let away = (self.pos - at).normalize_or(Vec3::Y);
                self.vel = flat(away).normalize_or(Vec3::X) * 9.0 + Vec3::Y * 2.5;
                out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 1.0));
            }
        }
        self.rest = GROW + 2.0;
    }
    /// L'arpione e il tendine fuori cadono: il dente dovrà ricrescere.
    fn shed(&mut self, out: &mut Out) {
        if !self.out() {
            return;
        }
        drops(self.line.iter().map(|b| b.pose.translation), Vec3::NEG_Y, out);
        self.line.clear();
        if let Some(b) = &self.tooth {
            out.groups.push(Group { items: vec![(b.grid.clone(), b.pose)], links: vec![], vel: Vec3::Y, ang: Vec3::ONE });
        }
        (self.grown, self.cord, self.rope, self.draw) = (0.0, 1.0, 0.0, 0.0);
    }
    /// Il rocchetto si stacca dalle braccia: niente più arpione.
    fn unreel(&mut self, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        self.shed(out);
        if let Some(b) = self.drum.take() {
            out.ev.push(Ev::Severed(b.pose.translation));
            out.ev.push(Ev::Sound(Snd::Crack, b.pose.translation, 1.2));
            out.groups.push(loose(b, self.vel + dir * 2.0, rng));
        }
        (self.tooth, self.feed) = (None, None);
        if !matches!(self.act, Act::Fall | Act::Crawl) {
            self.rest = 2.5;
            self.set(Act::Circle);
        }
    }

    /// Una botta che prende tutto il corpo: strappa anche la vela più vicina a chi l'ha data.
    pub fn smite(&mut self, by: f32, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        if self.still > 0.0 {
            return self.smash(dir, rng, out);
        }
        self.pool -= by;
        self.vel += dir * force.min(8.0) * 0.6;
        let shot = Shot { radius: 0.26, power: 3.0, force: force.min(6.0), ..super::SLUG };
        let k = (0..4).filter(|k| self.wings[*k].is_some()).min_by(|a, b| {
            let d = |k: usize| self.wings[k].as_ref().unwrap().pose.transform_vector(middle(k)).dot(dir);
            d(*a).total_cmp(&d(*b))
        });
        if let (Some(k), true) = (k, by > 0.1) {
            let c = middle(k) * vec3(0.6 + 0.7 * rng.f(), 1.0, 0.6 + 0.8 * rng.f());
            let at = self.wings[k].as_ref().unwrap().pose.transform_point(c);
            self.tear(k, at, dir, 0.30, &shot, out);
        }
        if self.pool <= 0.0 {
            self.die(dir, force, rng, out);
        }
    }
    pub fn ignite(&mut self, out: &mut Out) {
        if self.burn <= 0.0 {
            out.ev.push(Ev::Sound(Snd::Grunt, self.pos, 0.8));
        }
        self.burn = 3.5;
    }
    /// Di sale non regge l'aria: viene giù come un piatto.
    pub fn petrify(&mut self, secs: f32, out: &mut Out) {
        self.shed(out);
        self.still = self.still.max(secs);
        self.burn = 0.0;
        self.bodies_mut().for_each(|b| b.salt = true);
    }
    fn smash(&mut self, dir: Vec3, rng: &mut Rng, out: &mut Out) {
        self.alive = false;
        out.ev.push(Ev::Died(self.center(), false));
        let mut parts: Vec<Body> = self.trunk.take().into_iter().collect();
        parts.extend(self.wings.iter_mut().filter_map(|b| b.take()));
        parts.extend(self.tail.drain(..));
        super::miracle::shatter(parts, self.vel * 0.4 + dir * 2.0, rng, out);
    }
    /// Il corpo passa alla fisica tutto intero: le vele restano appese alle coppe e si afflosciano cadendo.
    pub fn die(&mut self, dir: Vec3, force: f32, rng: &mut Rng, out: &mut Out) {
        if !self.alive {
            return;
        }
        self.shed(out);
        self.alive = false;
        out.ev.push(Ev::Died(self.center(), false));
        out.ev.push(Ev::Sound(Snd::Groan, self.pos, 1.2));
        drops(self.ties.iter().flatten().map(|b| b.pose.translation), Vec3::NEG_Y, out);
        let mut g = Group {
            items: vec![],
            links: vec![],
            vel: self.vel * 0.7 + dir * force.min(6.0) * 0.5,
            ang: vec3(rng.s(), self.turn + rng.s(), rng.s()) * 1.2,
        };
        let Some(b) = self.trunk.take() else { return };
        g.items.push((b.grid, b.pose));
        for k in 0..4 {
            if let Some(b) = self.wings[k].take() {
                g.items.push((b.grid, b.pose));
                g.links.push((0, g.items.len() - 1, KNOT * vec3(mirror(k), 1.0, 1.0), Vec3::ZERO));
            }
        }
        if let Some(b) = self.drum.take() {
            g.items.push((b.grid, b.pose));
            g.links.push((0, g.items.len() - 1, REEL, Vec3::ZERO));
        }
        for (k, b) in self.tail.drain(..).enumerate() {
            let me = g.items.len();
            let from = if k == 0 { (0, vec3(0.0, 0.02, 1.34)) } else { (me - 1, Vec3::NEG_Y * LINK) };
            g.items.push((b.grid, b.pose));
            g.links.push((from.0, me, from.1, Vec3::ZERO));
        }
        out.groups.push(g);
    }

    // --------------------------------------------------------------- la posa

    /// La punta della coda vista dal corpo: per le prove.
    #[cfg(test)]
    pub fn lash_tip(&self) -> Option<Vec3> {
        Some(self.trunk.as_ref()?.pose.inverse().transform_point(self.lash.last()?.0))
    }
    /// La coda: una catena di vertebre che ha peso. Il tronco la tira, l'aria la frena, e lei resta indietro in virata,
    /// passa oltre, frusta quando picchia. Ci corre sopra l'onda dei muscoli, più ampia verso la punta.
    fn whip(&mut self, root: Pose, down: bool) {
        let q = root.rotation;
        let (from, rear, side, up) = (root.transform_point(vec3(0.0, 0.02, 1.34)), q * Vec3::Z, q * Vec3::X, q * Vec3::Y);
        if self.lash.is_empty() || self.lash[0].0.distance(from) > 4.0 {
            let way = (rear + Vec3::NEG_Y * 0.3).normalize();
            self.lash = (0..=TAIL).map(|k| (from + way * LINK * k as f32, from + way * LINK * k as f32)).collect();
        }
        if self.lashed != self.age {
            self.lashed = self.age;
            let t = self.age;
            // mirando la tiene alta e tesa, come uno scorpione, e la punta freme; cadendo è un cencio
            let aims = if self.act == Act::Aim { self.draw } else { 0.0 };
            let limp = down || self.act == Act::Fall || self.still > 0.0;
            let force = if limp { 0.25 } else { 1.0 };
            let old: Vec<Vec3> = self.lash.iter().map(|p| p.0).collect();
            for k in 1..=TAIL {
                let s = k as f32 / TAIL as f32;
                let (at, was) = self.lash[k];
                // la radice è dura e segue la spina, la punta è molle
                let before = if k > 1 { old[k - 1] - old[k - 2] } else { rear * LINK };
                let bend = old[k - 1] + before.normalize_or(rear) * LINK - at;
                let firm = 620.0 * (1.0 - s).powi(2) + 60.0 + 120.0 * aims;
                // frusta, ma non schiocca: rispetto al corpo non corre più di tanto
                let vel = self.vel + ((at - was) / DT - self.vel).clamp_length_max(8.0);
                // a destra e a sinistra da sola, in su e in giù coi colpi d'ala che la percorrono
                let wave = side * (21.0 * (t * 3.4 - k as f32 * 0.55).sin() + 15.0 * (t * 1.3 - k as f32 * 0.3).sin()) * (0.25 + s) * (1.0 - 0.8 * aims)
                    - up * 36.0 * self.span.amp * (self.beat - 0.6 - k as f32 * 0.42).sin() * (0.3 + s)
                    + (up * 34.0 - side * 14.0 * (t * 31.0).sin() * s) * aims;
                let acc = wave * force + Vec3::NEG_Y * if down { 16.0 } else { 6.5 } - vel * 2.6 + bend * firm;
                let mut to = at + vel * DT + acc * DT * DT;
                if down {
                    to.y = to.y.max(self.pos.y - LOW + 0.06);
                }
                self.lash[k] = (to, at);
            }
            self.lash[0] = (from, from);
            for _ in 0..14 {
                for k in 1..=TAIL {
                    let (a, b) = (self.lash[k - 1].0, self.lash[k].0);
                    let off = (b - a).normalize_or(rear) * LINK - (b - a);
                    if k == 1 {
                        self.lash[k].0 += off;
                    } else {
                        self.lash[k - 1].0 -= off * 0.5;
                        self.lash[k].0 += off * 0.5;
                    }
                }
            }
        } else {
            let by = from - self.lash[0].0;
            self.lash.iter_mut().for_each(|p| *p = (p.0 + by, p.1 + by));
        }
        // ogni vertebra gira dalla precedente il meno possibile: così non si torce di colpo
        let mut turn = q * Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::Z);
        for (k, b) in self.tail.iter_mut().enumerate() {
            let (at, to) = (self.lash[k].0, self.lash[k + 1].0);
            let way = (to - at).normalize_or(rear);
            turn = (Quat::from_rotation_arc((turn * Vec3::NEG_Y).normalize(), way) * turn).normalize();
            b.pose = Pose::from_parts(at, turn * Quat::from_rotation_y(0.35 * k as f32));
        }
    }
    fn place(&mut self, ids: &mut u32) {
        let t = self.age;
        let down = self.act == Act::Crawl;
        // senza coda sbanda
        let loose = 1.0 + 2.2 * (1.0 - self.tail.len() as f32 / TAIL as f32);
        let calm = if down || self.still > 0.0 { 0.0 } else { 0.09 * loose };
        let sway = vec3(drift(t * 0.5, 1.0), drift(t * 0.4, 5.0), drift(t * 0.6, 9.0)) * calm;
        // mentre mira la pelle freme
        let shake = if self.act == Act::Aim { 0.022 * self.draw * (t * 47.0).sin() } else { 0.0 };
        let q = Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_z(self.roll + self.tilt.z + sway.x + shake)
            * Quat::from_rotation_x(self.pitch + self.tilt.x + sway.z);
        let root = Pose::from_parts(self.pos + Vec3::Y * sway.y * 2.0, q);
        if let Some(b) = &mut self.trunk {
            b.pose = root;
        }
        // le vele pompano, quelle dietro in ritardo; più buchi hanno, più in fretta devono battere
        let need = (1.0 - self.lift()).clamp(0.0, 0.6);
        let yank = self.yank();
        let mut hinge = [Pose::identity(); 4];
        for k in 0..4 {
            let side = mirror(k);
            let mut row = 0.0;
            let up = if down {
                // cammina sugli uncini, un'ala alla volta
                let step = t * 4.2 + if k % 2 == 0 { 0.0 } else { TAU / 2.0 };
                row = if !self.broken[k % 2] { 0.30 * step.cos() } else { 0.0 };
                if self.broken[k % 2] { -0.12 } else { -0.27 + 0.20 * step.sin().max(0.0) }
            } else if self.broken[k % 2] {
                // la stecca non tiene: l'aria la rovescia in su, e sbatte
                0.95 + 0.18 * (t * 13.0 + k as f32).sin()
            } else if self.act == Act::Fall {
                0.42 + 0.08 * (t * 9.0 + k as f32).sin()
            } else if self.still > 0.0 {
                0.1
            } else {
                let w = &self.span;
                // tutte e due le vele di un lato stanno sulla stessa traversa: raccolte, si chiudono a ventaglio
                row = w.row * if k < 2 { 1.0 } else { 0.55 };
                w.up + (w.amp + 0.20 * need) * self.beat.sin() - 0.20 * yank + self.bend.0 + 0.16 * self.puff * side
            };
            let turn = Quat::from_rotation_y(row * side) * Quat::from_rotation_z(up * side);
            // davanti e dietro stanno sulla stessa traversa: dietro si piega attorno a lei, in ritardo, come un alettone
            let flap = if k < 2 {
                0.0
            } else if self.broken[k] {
                -0.8 + 0.2 * (t * 14.0).sin()
            } else if down {
                0.05
            } else {
                -(0.05 + 0.45 * self.span.amp) * (self.beat - 1.2).sin() - 0.10 * yank - 0.5 * self.bend.0
            };
            let turn = turn * Quat::from_rotation_x(flap);
            hinge[k] = root * Pose::from_parts(KNOT * vec3(side, 1.0, 1.0), turn);
            if let Some(b) = &mut self.wings[k] {
                b.pose = hinge[k];
            }
        }
        for k in 0..4 {
            let side = mirror(k);
            let to = if k < 2 { SPAR.at(BRIDLE_AT.0) } else { HIND.at(BRIDLE_AT.1) };
            let to = hinge[k].transform_point(to * vec3(side, 1.0, 1.0));
            let from = root.transform_point(REEL + Vec3::X * (EYE + 0.02) * side);
            let last = (1.0 - CORD / from.distance(to)).max(0.0);
            for (i, b) in self.ties[k].iter_mut().enumerate() {
                b.pose = between(from.lerp(to, i as f32 / (BRIDLE - 1) as f32 * last), to);
            }
        }
        // l'artiglio lo spinge un dente alla volta
        let notch = TAU / TEETH;
        let spin = if self.out() { (self.spin / notch).floor() * notch } else { self.spin };
        if let Some(b) = &mut self.drum {
            b.pose = root * Pose::from_parts(REEL, Quat::from_rotation_x(spin));
        }
        if let Some(b) = &mut self.feed {
            let from = root.transform_point(REEL + vec3(0.0, 0.5 * DRUM, -0.8 * DRUM));
            b.pose = between(from, root.transform_point(LIPS + vec3(0.0, 0.02, 0.10)));
        }
        self.whip(root, down);
        // il dente: nella guaina, o in punta al tendine
        let fired = self.out();
        if fired {
            let (a, b) = (self.lips(), self.tail_of_tooth());
            let n = ((a.distance(b) * (1.0 + 0.05 * self.slack) / (CORD * 0.94)).ceil() as usize).clamp(1, 90);
            while self.line.len() < n {
                *ids += 1;
                self.line.push(Body::new(*ids, shapes()[7].clone(), Pose::from_parts(a, Quat::IDENTITY)));
            }
            self.line.truncate(n);
            for i in 0..n {
                let (p, q) = (self.along(a, b, i as f32 / n as f32), self.along(a, b, (i + 1) as f32 / n as f32));
                let fresh = self.line[i].pose.rotation == Quat::IDENTITY;
                self.line[i].pose = between(p, q);
                if fresh {
                    self.line[i].prev = self.line[i].pose;
                }
            }
        } else {
            self.line.clear();
        }
        let way = (LIPS - vec3(0.0, -0.19, -0.28)).normalize();
        if let Some(b) = &mut self.tooth {
            b.pose = if fired {
                Pose::from_parts(self.tip - self.way * 0.72, Quat::from_rotation_arc(Vec3::NEG_Z, self.way))
            } else {
                let deep = -0.12 - 0.30 * self.draw - 0.66 * (1.0 - self.grown);
                root * Pose::from_parts(LIPS + way * deep, Quat::from_rotation_arc(Vec3::NEG_Z, way))
            };
        }
    }
    /// Quanto sta tirando adesso, 0..1.
    pub fn yank(&self) -> f32 {
        if !matches!(self.act, Act::Hook(_) | Act::Stuck) {
            return 0.0;
        }
        let k = (self.t % BEAT) / YANK;
        if k < 1.0 { (k * std::f32::consts::PI).sin() } else { 0.0 }
    }
    /// Un passo di volo attorno a `mid`: decide come usare l'aria, vira come può, e lascia in `vel` dove va.
    /// Ridà muso e piega.
    fn cruise(&mut self, mid: Vec3, ring: f32, speed: f32, (base, high): (f32, f32), rng: &mut Rng, out: &mut Out) -> (f32, f32) {
        self.left -= DT;
        let d = flat(self.pos - mid);
        let far = d.length();
        if self.left < 0.0 {
            let (pick, from) = (rng.f(), self.air);
            self.air = match self.air {
                // dalla picchiata si risale sempre: di slancio, poi a colpi d'ala
                Air::Stoop => Air::Beat,
                _ if far > ring + 10.0 => if self.air == Air::Beat { Air::Soar } else { Air::Beat },
                Air::Beat if pick < 0.30 && self.before != Air::Stoop => Air::Stoop,
                Air::Beat if pick < 0.72 => Air::Veer,
                Air::Beat => Air::Soar,
                Air::Soar if pick < 0.45 => Air::Stoop,
                Air::Soar if pick < 0.75 => Air::Gust,
                Air::Soar => Air::Veer,
                Air::Veer if pick < 0.55 => Air::Stoop,
                Air::Veer => Air::Beat,
                Air::Gust if pick < 0.65 => Air::Stoop,
                Air::Gust => Air::Beat,
            };
            self.before = from;
            let (a, b) = match self.air {
                Air::Beat => (1.5, 2.4),
                Air::Soar => (1.0, 1.9),
                Air::Stoop => (1.1, 1.6),
                Air::Veer => (1.1, 1.5),
                Air::Gust => (0.8, 1.1),
            };
            self.left = a + (b - a) * rng.f();
            match self.air {
                Air::Veer => self.side = -self.side,
                Air::Stoop => out.ev.push(Ev::Sound(Snd::Whoosh, self.pos, 0.7)),
                Air::Gust => self.puff = if rng.f() < 0.5 { -1.0 } else { 1.0 },
                _ => {}
            }
        }
        // quanto veloce, quanto largo il giro, quanto più in alto o in basso, quanto stretta la virata
        let (fast, wide, climb, tight, span) = match self.air {
            Air::Beat => (1.0, 1.0, 2.6, 1.3, Span { up: 0.14, row: 0.0, amp: 0.46, quick: 8.6 }),
            Air::Soar => (1.1, 1.05, 0.5, 1.0, Span { up: 0.20, row: 0.0, amp: 0.04, quick: 2.2 }),
            Air::Stoop => (1.9, 0.62, -6.0, 1.7, Span { up: 0.40, row: -0.62, amp: 0.02, quick: 3.0 }),
            Air::Veer => (1.25, 0.85, -1.0, 2.7, Span { up: 0.26, row: -0.14, amp: 0.05, quick: 3.0 }),
            Air::Gust => (0.35, 1.0, 2.4, 0.5, Span { up: 0.48, row: 0.10, amp: 0.10, quick: 21.0 }),
        };
        self.goal = span;
        let a = d.z.atan2(d.x) + self.side * (0.40 + 1.5 / ring);
        let to = mid + vec3(a.cos(), 0.0, a.sin()) * ring * wide;
        let to = flat(to - self.pos);
        // la velocità ha una direzione, e la direzione gira solo di tanto al secondo: niente scivolate
        let v = flat(self.vel);
        let now = if v.length() > 0.5 { v.x.atan2(v.z) } else { (-self.yaw.sin()).atan2(-self.yaw.cos()) };
        let off = wrap(to.x.atan2(to.z) - now);
        let turn = (off * 2.2).clamp(-tight, tight);
        let way = now + turn * DT;
        let quick = v.length() + (speed * fast - v.length()) * damp(if self.air == Air::Gust { 2.6 } else { 1.5 }, DT);
        // chi ha già perso quota non si butta più giù di quanto gli resta
        let goal = base + high + climb * (high / HIGH).min(1.0) - self.pos.y;
        let push = if self.air == Air::Beat { -2.8 * self.beat.cos() } else { 0.0 };
        let rise = (goal * 1.5).clamp(-9.5, 5.5) + push;
        let y = self.vel.y + (rise - self.vel.y) * damp(if self.air == Air::Stoop { 3.2 } else { 2.4 }, DT);
        self.vel = vec3(way.sin() * quick, y, way.cos() * quick);
        let lead = self.yaw;
        self.yaw += wrap((-self.vel.x).atan2(-self.vel.z) - self.yaw) * damp(9.0, DT);
        self.turn = wrap(self.yaw - lead) / DT;
        // muso lungo la traiettoria; la piega è quella che serve a quella virata, a quella velocità
        let rear = if self.air == Air::Gust { 0.62 } else { 0.0 };
        let pitch = (y.atan2(quick.max(4.0)) * 0.9 + rear).clamp(-0.85, 0.85);
        let bank = (quick * turn / 9.8).atan().clamp(-1.15, 1.15) + 0.55 * self.puff;
        (pitch, bank)
    }
    /// Le ali seguono: battito, piega, e la molla che cede quando il corpo accelera in su.
    fn flex(&mut self) {
        let k = damp(6.5, DT);
        let (s, g) = (&mut self.span, &self.goal);
        s.up += (g.up - s.up) * k;
        s.row += (g.row - s.row) * k;
        s.amp += (g.amp - s.amp) * k;
        s.quick += (g.quick - s.quick) * k;
        let need = (1.0 - self.lift()).clamp(0.0, 0.6);
        self.beat = (self.beat + (self.span.quick + 5.0 * need) * DT) % TAU;
        self.puff *= 1.0 - damp(1.6, DT);
        // richiamando dalla picchiata le ali si inarcano in su, poi tornano oscillando
        let load = ((self.vel.y - self.was.y) / DT / 60.0).clamp(-0.45, 0.45);
        self.was = self.vel;
        let pull = 130.0 * (load - self.bend.0) - 7.0 * self.bend.1;
        self.bend.1 += pull * DT;
        self.bend.0 += self.bend.1 * DT;
    }
    /// Punta il muso verso `to` e ci si volta.
    fn face(&mut self, to: Vec3, quick: f32) {
        let d = to - self.pos;
        let was = self.yaw;
        self.yaw += wrap((-d.x).atan2(-d.z) - self.yaw) * damp(quick, DT);
        self.turn = wrap(self.yaw - was) / DT;
    }
}

/// Toglie i cubetti attorno a un colpo, e li fa schizzare.
fn dig(b: &mut Body, at: Vec3, dir: Vec3, r: f32, shot: &Shot, out: &mut Out) {
    let back = b.pose.rotation.inverse();
    let gone = b.grid.strike(b.pose.inverse_transform_point(at + dir * 0.02), back * dir, r, shot.power, shot.pierce);
    if !gone.is_empty() {
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (b.pose.transform_point(*l), *m)).collect(),
            size: 0.05,
            dir,
            force: (shot.force + 1.0).min(5.0),
        });
    }
}
fn loose(b: Body, vel: Vec3, rng: &mut Rng) -> Group {
    let ang = vec3(rng.s(), rng.s(), rng.s()) * 5.0;
    Group { items: vec![(b.grid, b.pose)], links: vec![], vel, ang }
}
/// Un tendine che si sfilaccia: brandelli lungo dov'era.
fn drops(at: impl Iterator<Item = Vec3>, dir: Vec3, out: &mut Out) {
    let cells: Vec<_> = at.flat_map(|p| [(p, mat::SINEW), (p + Vec3::Y * 0.1, mat::SINEW)]).collect();
    if !cells.is_empty() {
        out.ev.push(Ev::Voxels { cells, size: 0.05, dir, force: 1.0 });
    }
}

impl World {
    /// Uno fermo a mezz'aria, per guardarlo.
    pub fn show_kite(&mut self, at: Vec3, yaw: f32, tilt: Vec3, hook: Option<Vec3>) {
        let mut k = Kite::new(at, yaw, Mode::Dummy, &mut self.ids);
        k.tilt = tilt;
        k.place(&mut self.ids);
        if let Some(h) = hook {
            (k.tip, k.act) = (h, Act::Wind);
            k.way = (h - k.lips()).normalize_or(Vec3::NEG_Y);
            k.place(&mut self.ids);
        }
        self.kites.push(k);
    }
    /// Uno che vola sopra `at`.
    pub fn spawn_kite(&mut self, at: Vec3, mode: Mode) {
        let at = self.soil.on(at) + Vec3::Y * HIGH;
        let d = self.players[self.nearest(at)].pos - at;
        self.kites.push(Kite::new(at, (-d.x).atan2(-d.z), mode, &mut self.ids));
    }
    /// Botte ad area: vedi `prick`.
    pub(super) fn prick_kites(&mut self, hit: impl Fn(Vec3) -> Option<(f32, Vec3)>, out: &mut Out) {
        for i in 0..self.kites.len() {
            let k = &self.kites[i];
            if !k.alive || k.sore > 0.0 {
                continue;
            }
            // il tendine passa vicino a chi è agganciato: la lama ci arriva
            if k.out()
                && let Some(p) = k.line.iter().map(|b| b.pose.translation).find(|p| hit(*p).is_some())
            {
                out.ev.push(Ev::Cut(p));
                self.kites[i].snap(p, out);
                self.kites[i].sore = 0.4;
                self.touch(self.kites[i].id);
                continue;
            }
            let wing = |n: usize| k.wings[n].as_ref().map(|b| b.pose.transform_point(middle(n)));
            let found = std::iter::once(k.center()).chain((0..4).filter_map(wing)).find_map(&hit);
            if let Some((by, dir)) = found {
                self.kites[i].smite(by * 0.34, dir, 3.0, &mut self.rng, out);
                self.kites[i].sore = 0.4;
                self.touch(self.kites[i].id);
            }
        }
    }

    pub(super) fn run_kites(&mut self, out: &mut Out) {
        let mut kites = std::mem::take(&mut self.kites);
        for k in &mut kites {
            k.bodies_mut().for_each(|b| b.prev = b.pose);
            k.sore -= DT;
            if k.mode == Mode::Dummy {
                k.age += DT;
                k.place(&mut self.ids);
            } else if k.alive {
                self.run_kite(k, out);
            }
        }
        let dead: Vec<u32> = kites.iter().filter(|k| !k.alive).map(|k| k.id).collect();
        dead.into_iter().for_each(|id| self.alms(id, super::miracle::ALMS[0]));
        kites.retain(|k| k.alive);
        kites.append(&mut self.kites);
        self.kites = kites;
    }

    fn run_kite(&mut self, k: &mut Kite, out: &mut Out) {
        (k.t, k.age) = (k.t + DT, k.age + DT);
        k.rest -= DT;
        let floor = self.soil.at(k.pos);
        if k.still > 0.0 {
            // una statua larga sei metri: cade, e a terra va in pezzi
            k.still -= DT;
            k.vel = k.vel * 0.99 + Vec3::NEG_Y * 11.0 * DT;
            k.pos += k.vel * DT;
            k.place(&mut self.ids);
            if k.act != Act::Crawl && k.pos.y < floor + 0.5 {
                return k.smash(Vec3::NEG_Y, &mut self.rng, out);
            }
            k.pos.y = k.pos.y.max(floor + LOW);
            if k.still <= 0.0 {
                k.bodies_mut().for_each(|b| b.salt = false);
            }
            return;
        }
        let who = match k.act {
            Act::Hook(w) => w,
            _ => self.nearest(k.pos),
        };
        let (c, pv, hp) = (self.players[who].pos, self.players[who].vel, self.players[who].hp);
        let chest = c + Vec3::Y * 1.15;
        let away = !self.players[who].drop && self.players[who].leap.is_none();
        let far = flat(k.pos - c).length();
        // il dente ricresce da sé, se c'è ancora il rocchetto
        if !k.out() {
            k.grown = (k.grown + DT / GROW).min(1.0);
        }
        // in fiamme la pelle si apre da sola
        if k.burn > 0.0 {
            k.burn -= DT;
            k.pool -= 0.05 * DT;
            if self.tick % 9 == 0 {
                let n = (self.rng.f() * 4.0) as usize % 4;
                let at = middle(n) * vec3(0.4 + 1.3 * self.rng.f(), 1.0, 0.3 + 1.6 * self.rng.f());
                if let Some(at) = k.wings[n].as_ref().map(|b| b.pose.transform_point(at)) {
                    out.ev.push(Ev::Fire(vec![at, k.pos]));
                    let ember = Shot { power: 0.9, force: 0.2, ..super::BURST };
                    k.tear(n, at, Vec3::NEG_Y, 0.17, &ember, out);
                }
            }
            if k.pool <= 0.0 {
                return k.die(Vec3::Y, 1.0, &mut self.rng, out);
            }
        }
        // una stecca spezzata, o troppa pelle persa: non sta più in aria
        let lift = k.lift();
        if !matches!(k.act, Act::Fall | Act::Crawl) && (k.broken.contains(&true) || lift < SINK) {
            k.shed(out);
            k.set(Act::Fall);
            out.ev.push(Ev::Sound(Snd::Groan, k.pos, 1.4));
        }
        // chi perde pelle vola più basso
        let high = HIGH * (0.25 + 0.75 * ((lift - SINK) / (0.95 - SINK)).clamp(0.0, 1.0));
        let time = k.age;
        let (mut want, mut pull) = (Vec3::ZERO, 2.0);
        let (mut pitch, mut roll) = ((k.vel.y * 0.05).clamp(-0.35, 0.35), 0.0);
        let mut slack = 1.0;
        k.goal = PLAIN;
        k.draw += (0.0 - k.draw) * damp(9.0, DT) * (k.act != Act::Aim) as u32 as f32;
        // le due metà non reggono uguale: pende dalla parte bucata
        let lame = (k.sail(0) + k.sail(2) - k.sail(1) - k.sail(3)) * 0.5;
        let steer = |k: &Kite, to: Vec3, speed: f32, high: f32| {
            flat(to - k.pos).normalize_or_zero() * speed + Vec3::Y * ((high - k.pos.y) * 1.4).clamp(-6.0, 5.0)
        };
        match k.act {
            Act::Drift => {
                let near = self.pack.iter().map(|f| f.pos).filter(|p| p.distance(k.home) < 30.0);
                if let Some(p) = near.min_by(|a, b| flat(*a - k.pos).length().total_cmp(&flat(*b - k.pos).length())) {
                    k.home = p;
                }
                let base = (floor.max(k.home.y) + 2.0, high);
                (pitch, roll) = k.cruise(k.home, 13.0, 0.72 * GLIDE, base, &mut self.rng, out);
                let told = far < 70.0 && self.pack.iter().any(|f| f.mind.aware() && f.pos.distance(k.pos) < 30.0);
                let seen = far < SIGHT && self.tick % 10 == k.id % 10 && self.sees(k.pos, chest);
                if hp > 0.0 && away && (told || seen) {
                    k.set(Act::Circle);
                    k.rest = k.rest.max(2.5);
                    out.ev.push(Ev::Sound(Snd::Groan, k.pos, 1.5));
                }
            }
            Act::Circle => {
                let quick = if far > RING + 10.0 { GLIDE * 1.4 } else { GLIDE };
                (pitch, roll) = k.cruise(c, RING, quick, (floor.max(c.y), high), &mut self.rng, out);
                if hp <= 0.0 || far > 130.0 {
                    (k.home, k.act) = (k.pos, Act::Drift);
                } else if k.rest < 0.0 && away && self.tick % 6 == k.id % 6 && far < 32.0 && self.sees(k.lips(), chest) {
                    if k.drum.is_none() {
                        k.set(Act::Swoop(c));
                        out.ev.push(Ev::Sound(Snd::Roar, k.pos, 0.8));
                    } else if k.grown >= 1.0 && far > 8.0 && !matches!(k.air, Air::Stoop | Air::Veer) {
                        k.set(Act::Aim);
                        out.ev.push(Ev::Sound(Snd::Steam, k.pos, 1.3));
                        out.ev.push(Ev::Label("L'aquilone prende la mira".into()));
                    }
                }
            }
            Act::Aim => {
                // si pianta controvento: muso in giù verso chi gioca, il dente rientra
                k.draw += (1.0 - k.draw) * damp(3.2, DT);
                k.face(c, 5.0);
                let d = chest - k.pos;
                pitch = -(-d.y).atan2(flat(d).length()).clamp(0.0, 0.8);
                want = Vec3::Y * (floor.max(c.y) + high - k.pos.y).clamp(-2.0, 2.0);
                pull = 3.0;
                if k.t > AIM {
                    let from = k.lips();
                    // anticipa chi corre dritto: si schiva cambiando passo quando parte
                    let mut at = chest + flat(pv) * (chest.distance(from) / FLY);
                    let off = 1.6 * (1.0 - k.tail.len() as f32 / TAIL as f32);
                    at += vec3(self.rng.s(), 0.0, self.rng.s()) * off;
                    let way = (at - from).normalize_or(Vec3::NEG_Y);
                    (k.way, k.tip, k.rope, k.cord) = (way, from + way * 0.9, 1.0, 1.0);
                    k.set(Act::Throw(way * FLY));
                    k.vel -= way * 4.0;
                    out.ev.push(Ev::Sound(Snd::Whoosh, from, 1.8));
                    out.ev.push(Ev::Sound(Snd::Splat, from, 0.7));
                } else if !away || hp <= 0.0 {
                    k.set(Act::Circle);
                }
            }
            Act::Throw(v) => {
                k.face(k.tip, 5.0);
                (pitch, slack) = (-0.35, 0.25);
                k.spin -= FLY * DT / DRUM;
                let step = v * DT;
                let (d, long) = (step.normalize_or(Vec3::NEG_Y), step.length());
                let hit = self.players.iter().enumerate().find_map(|(i, p)| {
                    if p.hp <= 0.0 || p.drop || p.leap.is_some() {
                        return None;
                    }
                    let mid = p.pos + Vec3::Y * 0.95;
                    let q = k.tip + d * (mid - k.tip).dot(d).clamp(0.0, long);
                    let miss = q - mid;
                    (flat(miss).length() < NEAR && miss.y.abs() < 1.1).then_some(i)
                });
                let (t, what, ..) = self.raycast(k.tip, d, long);
                let wall = matches!(what, Target::Ground | Target::Prop(_) | Target::Chunk(_));
                if let Some(i) = hit {
                    let was = self.players[i].hp + self.players[i].bark;
                    out.hurt.push((d * 1.2, PAIN.0));
                    self.wound(i, out);
                    let p = &self.players[i];
                    if p.hp + p.bark < was && p.hp > 0.0 {
                        k.set(Act::Hook(i));
                        k.rope = p.pos.distance(k.pos);
                        out.ev.push(Ev::Sound(Snd::Flesh, p.pos, 1.5));
                        out.ev.push(Ev::Label("Agganciato: spara al tendine o taglialo".into()));
                    } else {
                        // lo scudo lo ha respinto
                        k.set(Act::Wind);
                    }
                } else if wall {
                    k.tip += d * t;
                    k.set(Act::Stuck);
                    k.rope = k.tip.distance(k.lips());
                    match what {
                        Target::Prop(w) => self.hit_prop(w, k.tip + d * 0.03, d, &super::SLUG, out),
                        _ => out.ev.push(Ev::Dust(k.tip, 1.0)),
                    }
                    out.ev.push(Ev::Sound(Snd::Thud, k.tip, 1.2));
                } else {
                    k.tip += step;
                    let v = v + Vec3::NEG_Y * 5.0 * DT;
                    (k.act, k.way) = (Act::Throw(v), v.normalize_or(d));
                    if k.tip.distance(k.lips()) > REACH {
                        k.set(Act::Wind);
                    }
                }
            }
            Act::Stuck => {
                // ha mancato: due strattoni per liberarlo, e intanto è quasi fermo
                k.face(k.tip, 4.0);
                let y = k.yank();
                (pitch, slack) = (0.15 + 0.35 * y, 0.25 * (1.0 - y));
                want = flat(k.pos - k.tip).normalize_or(Vec3::X) * 3.0 * y
                    + Vec3::Y * (floor.max(c.y) + high - k.pos.y).clamp(-1.0, 1.5);
                pull = 4.0;
                self.tug(k, y, out);
                if k.t > BEAT * 2.0 + YANK * 0.6 {
                    out.ev.push(Ev::Dust(k.tip, 1.2));
                    out.ev.push(Ev::Sound(Snd::Crack, k.tip, 0.9));
                    k.set(Act::Wind);
                }
            }
            Act::Hook(w) => {
                k.face(c, 6.0);
                let y = k.yank();
                (pitch, slack) = (0.12 + 0.45 * y, 0.10 * (1.0 - y));
                self.tug(k, y, out);
                // tira verso il branco se ce n'è uno, se no all'indietro
                let pals = self.pack.iter().map(|f| f.pos).filter(|p| p.distance(c) < 30.0 && p.distance(c) > 4.0);
                let pal = pals.min_by(|a, b| a.distance(c).total_cmp(&b.distance(c)));
                let back = pal.map_or(flat(k.pos - c), |p| flat(p - c)).normalize_or(Vec3::X);
                let spot = c + back * 13.0;
                want = flat(spot - k.pos).clamp_length_max(5.0)
                    + Vec3::Y * ((floor.max(c.y) + high * 0.8 - k.pos.y) * 1.4).clamp(-4.0, 4.0);
                pull = 2.5;
                k.way = k.way.lerp((chest - k.lips()).normalize_or(Vec3::NEG_Y), damp(14.0, DT)).normalize_or(Vec3::NEG_Y);
                k.tip = chest + k.way * 0.12;
                let p = &mut self.players[w];
                let line = k.pos - p.pos;
                let along = line.normalize_or(Vec3::Y);
                let level = flat(line).normalize_or_zero();
                // chi è agganciato non vola, e non va più lontano di quanto è lungo il tendine
                (p.fly, p.since_hurt) = (None, 0.0);
                p.vel += level * 27.0 * y * DT;
                k.rope = (k.rope - HAUL * y * DT).max(6.0);
                let over = line.length() - k.rope;
                if over > 0.0 {
                    let out = p.vel.dot(along).min(0.0);
                    p.vel -= flat(along * out);
                    p.vel += level * (over * 9.0).min(5.0) * DT * 6.0;
                    // e chi pesa tira giù lui
                    k.vel -= along * (over * 6.0).min(6.0) * DT * 4.0;
                }
                if p.hp <= 0.0 || p.drop || p.leap.is_some() {
                    k.set(Act::Wind);
                } else if k.t > HOLD {
                    out.hurt.push((level * 3.0 + Vec3::Y * 2.2, PAIN.1));
                    self.wound(w, out);
                    out.ev.push(Ev::Sound(Snd::Splat, chest, 1.0));
                    k.set(Act::Wind);
                }
            }
            Act::Wind => {
                k.face(k.tip, 4.0);
                slack = 0.5;
                let home = k.lips();
                let d = home - k.tip;
                let quick = 19.0 * DT;
                k.spin += quick / DRUM;
                k.way = k.way.lerp(-d.normalize_or(Vec3::Y), damp(10.0, DT)).normalize_or(Vec3::NEG_Y);
                k.tip += d.normalize_or_zero() * quick;
                k.tip.y = k.tip.y.max(self.soil.at(k.tip) + 0.10);
                want = Vec3::Y * (floor.max(c.y) + high - k.pos.y).clamp(-3.0, 3.0);
                if d.length() < 1.2 || k.t > 5.0 {
                    k.rest = REST.0 + (REST.1 - REST.0) * self.rng.f();
                    (k.rope, k.side) = (0.0, if self.rng.f() < 0.5 { -k.side } else { k.side });
                    k.set(Act::Circle);
                    out.ev.push(Ev::Sound(Snd::Flesh, home, 0.8));
                }
            }
            Act::Reel => {
                // tirava, e di colpo non c'è più niente: si rovescia
                let s = k.t / 1.5;
                k.spin += 30.0 * (1.0 - s).max(0.0) * DT;
                pitch = 1.1 * (1.0 - s).max(0.0);
                roll = 0.8 * (k.t * 8.0).sin() * (1.0 - s).max(0.0);
                pull = 0.9;
                want = Vec3::NEG_Y * 1.5;
                if s > 1.0 {
                    k.set(Act::Circle);
                }
            }
            Act::Swoop(to) => {
                // passa radente dove stava chi gioca, e risale dall'altra parte
                let d = flat(to - k.pos);
                let past = k.t > 0.8 && (d.length() < 2.5 || k.vel.dot(d) < 0.0);
                want = d.normalize_or(k.vel.normalize_or(Vec3::X)) * 15.0;
                want.y = ((c.y + 1.7 - k.pos.y) * 2.2).clamp(-11.0, 6.0);
                pull = 3.0;
                if past || k.t > 5.0 {
                    k.rest = 4.0 + 3.0 * self.rng.f();
                    k.set(Act::Circle);
                }
                self.claw(k, who, 2.6, out);
            }
            Act::Fall => {
                // l'ala buona gira attorno a quella che non regge più: si avvita, sempre più in fretta
                let over = if lame.abs() < 0.05 { k.side } else { lame.signum() };
                k.turn += (over * 7.5 - k.turn) * damp(0.9, DT);
                k.yaw = wrap(k.yaw + k.turn * DT);
                roll = over * 0.75;
                pitch = -0.30;
                let a = k.yaw;
                want = vec3(a.cos(), 0.0, -a.sin()) * over * 2.4 + Vec3::NEG_Y * 8.5;
                pull = 1.8;
                if self.tick % 14 == 0 {
                    out.ev.push(Ev::Sound(Snd::Whoosh, k.pos, 0.6));
                }
                if k.pos.y < floor + LOW + 0.1 {
                    k.pool -= 0.20;
                    k.vel = Vec3::ZERO;
                    k.set(Act::Crawl);
                    k.rest = 1.2;
                    out.ev.push(Ev::Thud(k.pos, 1.4));
                    out.ev.push(Ev::Dust(k.pos, 2.4));
                    out.ev.push(Ev::Sound(Snd::Thud, k.pos, 1.8));
                    if k.pool <= 0.0 {
                        return k.die(Vec3::Y, 2.0, &mut self.rng, out);
                    }
                }
            }
            Act::Crawl => {
                // un po' stordito, poi avanza sugli uncini che gli restano
                let arms = (0..2).filter(|n| !k.broken[*n] && k.wings[*n].is_some()).count() as f32;
                let beat = 0.45 + 0.75 * (time * 8.4).sin().max(0.0);
                if k.rest < 0.0 && hp > 0.0 {
                    k.face(c, 1.6);
                    let ahead = Quat::from_rotation_y(k.yaw) * Vec3::NEG_Z;
                    let stop = if far < 1.6 { 0.0 } else { 1.0 };
                    want = ahead * CRAWL * beat * (0.35 + 0.325 * arms) * stop;
                    if (time * 1.34) as u32 != ((time - DT) * 1.34) as u32 {
                        out.ev.push(Ev::Dust(k.pos + ahead * 1.2, 0.6));
                        out.ev.push(Ev::Sound(Snd::Thud, k.pos, 0.5));
                    }
                }
                pull = 8.0;
                pitch = 0.05 * (time * 8.4).sin();
                roll = 0.10 * lame.signum() * (lame.abs() > 0.05) as u32 as f32;
                k.turn = 0.0;
                self.claw(k, who, 2.3, out);
            }
        }
        let round = matches!(k.act, Act::Drift | Act::Circle);
        if round {
            want = k.vel;
        }
        if round || matches!(k.act, Act::Swoop(_)) {
            // davanti c'è un muro: ci passa sopra
            let ahead = flat(k.vel).normalize_or_zero();
            if ahead != Vec3::ZERO && self.props.blocks(k.pos - Vec3::Y * 0.6, ahead, 7.0) {
                want.y = 6.0;
            }
            let v = flat(k.vel);
            if !round {
                if v.length() > 1.0 {
                    k.face(k.pos + v, 3.0);
                }
                // una virata si fa piegandosi dentro
                roll = (k.turn * 0.55).clamp(-0.75, 0.75);
            }
        }
        if !matches!(k.act, Act::Fall | Act::Crawl | Act::Reel) {
            roll += (-lame * 0.9).clamp(-0.5, 0.5);
        }
        // anche l'assetto ha inerzia: prima a ogni cambio di volo girava di dieci gradi in un istante
        let veer = |x: &mut f32, v: &mut f32, to: f32, w: f32| {
            *v += (w * w * (to - *x) - 2.0 * w * *v) * DT;
            *x += *v * DT;
        };
        veer(&mut k.pitch, &mut k.veer.0, pitch, 9.0);
        veer(&mut k.roll, &mut k.veer.1, roll, if round { 10.0 } else { 6.5 });
        k.flex();
        k.slack += (slack - k.slack) * damp(12.0, DT);
        k.vel += (want - k.vel) * damp(pull, DT);
        k.pos += k.vel * DT;
        if let Some((push, _)) = self.props.probe(k.pos, 0.9, -0.7, 0.5) {
            k.pos += flat(push);
        }
        let floor = self.soil.at(k.pos) + LOW;
        k.pos.y = if k.act == Act::Crawl { k.pos.y + (floor - k.pos.y) * damp(14.0, DT) } else { k.pos.y.max(floor) };
        k.place(&mut self.ids);
    }
    /// Uno scatto del rocchetto: l'artiglio lo fa girare, e si sente.
    fn tug(&mut self, k: &mut Kite, y: f32, out: &mut Out) {
        k.spin += 5.0 * y * DT;
        if k.t % BEAT < DT {
            out.ev.push(Ev::Sound(Snd::Grunt, k.pos, 0.9));
            out.ev.push(Ev::Sound(Snd::Flesh, k.tip, 0.6));
        }
    }
    /// Gli uncini in punta alle ali graffiano chi sta a tiro.
    fn claw(&mut self, k: &mut Kite, who: usize, r: f32, out: &mut Out) {
        let p = &self.players[who];
        let d = p.pos + Vec3::Y - k.pos;
        if k.rest < 0.0 && p.hp > 0.0 && !p.drop && p.leap.is_none() && flat(d).length() < r && d.y.abs() < 2.0 {
            k.rest = 1.3;
            out.hurt.push((flat(d).normalize_or(Vec3::X) * 3.0, PAIN.2));
            self.wound(who, out);
            out.ev.push(Ev::Sound(Snd::Whoosh, k.pos, 1.0));
        }
    }
}
