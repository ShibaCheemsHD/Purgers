//! Simulazione del gioco, separata dalla grafica.
//!
//! `World::step` avanza a passo fisso dati i comandi dei giocatori e produce eventi da mostrare.
//! È fatta così per il co-op: chi ospita fa girare questo, gli altri mandano `Input`.
pub mod demon;
pub mod flayed;
pub mod flea;
pub mod hoarder;
pub mod matter;
pub mod model;
pub mod prop;
pub mod swarm;
pub mod voxel;

#[cfg(test)]
mod tests;

use bevy::math::{IVec3, Vec2, Vec3, vec3};
use demon::{Demon, Mode};
use flayed::{Flayed, SIZE};
use flea::Flea;
use hoarder::Hoarder;
use matter::Break;
use prop::Prop;
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::{
    ActiveCollisionTypes, Capsule, Collider, ColliderBuilder, ColliderHandle, Group as Mask, ImpulseJointHandle,
    InteractionGroups, InteractionTestMode, PhysicsWorld, Pose, QueryFilter, RigidBodyBuilder, RigidBodyHandle,
    SharedShape, SphericalJointBuilder,
};
use std::f32::consts::FRAC_PI_2;
use swarm::{Portal, Rite};
use voxel::{Grid, mat};

pub const DT: f32 = 1.0 / 60.0;
const MAX_CHUNKS: usize = 150;
const ARENA: f32 = 30.0;
/// Sotto questo peso, in kg, un pezzo non ferma chi cammina: lo si calcia via.
const LIGHT: f32 = 14.0;
/// Gradino che si sale camminando.
const STEP: f32 = 0.42;

const G_STATIC: Mask = Mask::GROUP_1;
const G_DEBRIS: Mask = Mask::GROUP_2;
const G_BODY: Mask = Mask::GROUP_3;

fn groups(a: Mask, b: Mask) -> InteractionGroups {
    InteractionGroups::new(a, b, InteractionTestMode::And)
}

/// Sotto questa misura un pezzo è solo polvere.
fn min_cells(size: f32, kind: Break) -> usize {
    let vol = match kind {
        Break::Shatter => 0.0008,
        Break::Splinter | Break::Bend => 0.0015,
        _ => 0.0045,
    };
    ((vol / size.powi(3)) as usize).max(if vol < 0.002 { 3 } else { 8 })
}

pub struct Rng(u64);
impl Rng {
    pub fn new(s: u64) -> Rng {
        Rng(s.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// -1..1
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

/// Un pezzo visibile: la grafica disegna questi e basta.
pub struct Body {
    pub id: u32,
    pub grid: Grid,
    pub pose: Pose,
    pub prev: Pose,
}
impl Body {
    pub fn new(id: u32, grid: Grid, pose: Pose) -> Body {
        Body { id, grid, pose, prev: pose }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snd {
    Shot,
    Slug,
    Plate,
    Flesh,
    Stone,
    Crack,
    Roar,
    Grunt,
    Groan,
    Whoosh,
    Thud,
    Splat,
    Boom,
    Crumble,
    Glass,
    Wood,
    Metal,
    Flame,
}

/// Cosa è successo in questo passo: particelle, suoni, scritte.
pub enum Ev {
    Voxels {
        cells: Vec<(Vec3, u8)>,
        size: f32,
        dir: Vec3,
        force: f32,
    },
    Tracer {
        player: usize,
        to: Vec3,
        heavy: bool,
        hit: bool,
    },
    Sound(Snd, Vec3, f32),
    Label(String),
    Severed(Vec3),
    Burst(Vec3),
    Died(Vec3, bool),
    Dust(Vec3, f32),
    Thud(Vec3, f32),
    Step(Vec3, f32),
    Hurt,
    /// Fiamme che escono da questi punti.
    Fire(Vec<Vec3>),
    /// Il colpo rimbalza: scintille verso `dir`.
    Sparks(Vec3, Vec3),
    /// Lingua di fuoco dell'arma.
    Jet {
        player: usize,
        to: Vec3,
    },
    Blast(Vec3),
}

pub struct Shot {
    /// Cratere sui corpi e, più largo, sulle strutture.
    pub radius: f32,
    pub wide: f32,
    pub power: f32,
    /// Spinta.
    pub force: f32,
    /// Fino a che durezza entra: vedi `matter::Matter::hard`.
    pub pierce: f32,
    /// Fin dove arrivano le crepe.
    pub crack: f32,
    pub heat: f32,
}
pub const BURST: Shot = Shot { radius: 0.11, wide: 0.14, power: 1.3, force: 1.0, pierce: 1.0, crack: 0.34, heat: 0.0 };
pub const SLUG: Shot = Shot { radius: 0.22, wide: 0.30, power: 2.6, force: 6.0, pierce: 2.5, crack: 0.80, heat: 0.0 };
pub const FLAME: Shot =
    Shot { radius: 0.12, wide: 0.10, power: 0.12, force: 0.2, pierce: 0.35, crack: 0.0, heat: 0.45 };
pub const BLAST: Shot = Shot { radius: 0.45, wide: 0.62, power: 4.5, force: 12.0, pierce: 2.2, crack: 1.35, heat: 0.6 };
/// Il demone che carica attraverso qualcosa.
const RAM: Shot = Shot { radius: 0.95, wide: 0.95, power: 6.0, force: 8.0, pierce: 2.6, crack: 1.3, heat: 0.0 };

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Arm {
    #[default]
    Burst,
    Slug,
    Flame,
    Blast,
}
impl Arm {
    pub const ALL: [Arm; 4] = [Arm::Burst, Arm::Slug, Arm::Flame, Arm::Blast];
    pub fn shot(self) -> &'static Shot {
        match self {
            Arm::Burst => &BURST,
            Arm::Slug => &SLUG,
            Arm::Flame => &FLAME,
            Arm::Blast => &BLAST,
        }
    }
    /// Secondi tra un colpo e l'altro.
    pub fn pause(self) -> f32 {
        match self {
            Arm::Burst => 0.105,
            Arm::Slug => 0.85,
            Arm::Flame => 0.05,
            Arm::Blast => 1.3,
        }
    }
}

/// Pezzi che passano alla fisica, uniti da articolazioni (a, b, punto in a, punto in b).
pub struct Group {
    pub items: Vec<(Grid, Pose)>,
    pub links: Vec<(usize, usize, Vec3, Vec3)>,
    pub vel: Vec3,
    pub ang: Vec3,
}

#[derive(Default)]
pub struct Out {
    pub ev: Vec<Ev>,
    pub groups: Vec<Group>,
    /// (punto, direzione, velocità)
    pub smash: Vec<(Vec3, Vec3, f32)>,
    /// (spinta, danno)
    pub hurt: Vec<(Vec3, f32)>,
}

pub trait WallProbe {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)>;
}
impl WallProbe for Vec<Prop> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        self.iter().filter_map(|w| w.probe(pos, r, lo, hi)).max_by_key(|h| h.1)
    }
}

pub struct Chunk {
    pub body: Body,
    rb: RigidBodyHandle,
    vel: Vec3,
    /// Materia più presente: decide suono, attrito e come si spezza.
    main: u8,
    splits: u8,
    age: f32,
}
struct Link {
    joint: ImpulseJointHandle,
    ends: [(u32, Vec3); 2],
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub mv: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub sprint: bool,
    pub aim: bool,
    pub fire: bool,
    pub arm: Arm,
    /// Raggio di mira: parte dalla telecamera di chi gioca.
    pub ray_o: Vec3,
    pub ray_d: Vec3,
}

pub struct Player {
    pub pos: Vec3,
    pub prev: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub aim: bool,
    pub arm: Arm,
    pub cd: f32,
    pub hp: f32,
    pub since_hurt: f32,
    pub grounded: bool,
    /// Secondi da quando ha perso il terreno, e per cui vale ancora un salto o un colpo chiesto un attimo prima.
    pub air: f32,
    want_jump: f32,
    want_fire: f32,
    pub since_shot: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Nothing,
    Demon(model::P),
    Flayed(usize, flayed::Bit),
    Flea(usize, flea::Bit),
    Hoarder(usize, hoarder::Hit),
    Portal(usize),
    Prop(usize),
    Chunk(usize),
    Ground,
}

pub struct World {
    pub phys: PhysicsWorld,
    pub players: Vec<Player>,
    pub demon: Demon,
    /// Branco di scorticati, solo i vivi.
    pub pack: Vec<Flayed>,
    pub kills: usize,
    /// Sciame di pulci, solo le vive.
    pub fleas: Vec<Flea>,
    pub squashed: usize,
    /// Rigattieri, solo i vivi.
    pub hoard: Vec<Hoarder>,
    pub junked: usize,
    pub rite: Option<Rite>,
    pub portals: Vec<Portal>,
    /// Secondi prima del prossimo rito.
    pub calm: f32,
    /// Dove nasce il demone, e verso dove guarda.
    home: (Vec3, f32),
    pub props: Vec<Prop>,
    tick: u32,
    pub chunks: Vec<Chunk>,
    links: Vec<Link>,
    proxies: Vec<(model::P, RigidBodyHandle, ColliderHandle)>,
    pub rng: Rng,
    pub time: f32,
    ids: u32,
    pub ev: Vec<Ev>,
}

/// Che suono fa una materia: colpita, o quando cade a terra.
fn knock(m: u8, fall: bool) -> Snd {
    match matter::of(m).kind {
        Break::Shatter => Snd::Glass,
        Break::Splinter => Snd::Wood,
        Break::Bend => Snd::Metal,
        Break::Pulp => Snd::Flesh,
        Break::Crumble => Snd::Thud,
        Break::Chunk if m == mat::PLATE || m == mat::BONE => Snd::Plate,
        Break::Chunk if fall => Snd::Crumble,
        Break::Chunk => Snd::Stone,
    }
}

/// Sposta l'origine di un pezzo nel suo baricentro, senza muoverlo.
fn pivot(grid: &mut Grid, pose: &mut Pose) {
    let c = grid.centroid();
    pose.translation = pose.transform_point(c);
    grid.origin -= c;
    grid.home += c;
}

impl World {
    pub fn new(mode: Mode, players: usize) -> World {
        let mut phys = PhysicsWorld::new();
        phys.gravity = vec3(0.0, -13.0, 0.0);
        phys.integration_parameters.dt = DT;
        phys.insert_collider(
            ColliderBuilder::cuboid(80.0, 1.0, 80.0)
                .translation(vec3(0.0, -1.0, 0.0))
                .friction(0.9)
                .collision_groups(groups(G_STATIC, G_DEBRIS)),
            None,
        );
        let mut ids = 0;
        let home = (vec3(0.0, 0.0, -4.0), std::f32::consts::PI);
        let mut w = World {
            home,
            demon: Demon::new(home.0, home.1, mode, &mut ids),
            players: (0..players)
                .map(|i| Player {
                    pos: vec3(i as f32 * 1.5, 0.0, 5.0),
                    prev: vec3(i as f32 * 1.5, 0.0, 5.0),
                    vel: Vec3::ZERO,
                    yaw: 0.0,
                    pitch: 0.0,
                    aim: false,
                    arm: Arm::Burst,
                    cd: 0.0,
                    hp: 100.0,
                    since_hurt: 99.0,
                    grounded: true,
                    air: 0.0,
                    want_jump: 0.0,
                    want_fire: 0.0,
                    since_shot: 99.0,
                })
                .collect(),
            pack: vec![],
            kills: 0,
            fleas: vec![],
            squashed: 0,
            hoard: vec![],
            junked: 0,
            rite: None,
            portals: vec![],
            calm: swarm::CALM,
            props: vec![],
            tick: 0,
            chunks: vec![],
            links: vec![],
            proxies: vec![],
            rng: Rng::new(7),
            time: 0.0,
            ids,
            phys,
            ev: vec![],
        };
        // porta e finestra: (x0, x1, y0, y1)
        let holes = [(1.6, 2.9, -1.0, 2.3), (5.2, 6.4, 1.2, 2.3)];
        w.add(vec3(4.0, 0.0, 0.0), 0.0, prop::brick_wall(8.8, 3.6, &holes, 3));
        w.add(vec3(12.4, 0.0, 0.0), FRAC_PI_2, prop::brick_wall(5.0, 3.2, &[(1.6, 2.8, 1.1, 2.1)], 8));
        w.solidify();
        w
    }

    /// Campo prova: un blocco per ogni materia davanti, dietro le strutture miste, il demone di lato.
    pub fn range(mode: Mode, players: usize) -> World {
        let mut w = World::new(mode, players);
        for p in std::mem::take(&mut w.props) {
            w.phys.remove_collider(p.collider.unwrap());
        }
        w.home = (vec3(-14.5, 0.0, -9.0), std::f32::consts::PI + 0.6);
        w.respawn_demon(mode);
        for (k, m) in prop::SAMPLES.into_iter().enumerate() {
            let (edge, g) = prop::sample(m);
            w.add(vec3(-9.3 + k as f32 * 2.4 - edge, 0.0, -2.5 - edge), 0.0, g);
        }
        for (x, z, g) in [
            (-10.2, -10.5, prop::shed()),
            (-5.4, -10.5, prop::portal()),
            (0.0, -10.2, prop::greenhouse()),
            (2.6, -11.6, prop::sandbox()),
            (7.6, -11.6, prop::tower()),
            (12.2, -9.6, prop::container()),
        ] {
            w.add(vec3(x, 0.0, z), 0.0, g);
        }
        w.spawn_flayed(vec3(4.6, 0.0, 0.4), std::f32::consts::PI + 0.5, mode);
        w.spawn_flea(vec3(2.9, 0.0, 1.4), std::f32::consts::PI + 0.3, mode);
        w.add(
            vec3(-4.0, 0.0, -16.0),
            0.0,
            prop::brick_wall(8.8, 3.6, &[(1.6, 2.9, -1.0, 2.3), (5.2, 6.4, 1.2, 2.3)], 3),
        );
        w
    }

    /// Sagome fisiche del demone e primo aggiornamento degli urti.
    fn solidify(&mut self) {
        let w = self;
        // sagome che spostano le macerie quando il demone ci passa
        for (p, r) in [(model::P::Torso, 0.55), (model::P::ForeL, 0.26), (model::P::ForeR, 0.26)] {
            let (rb, col) = w.phys.insert(
                RigidBodyBuilder::kinematic_position_based(),
                ColliderBuilder::ball(r).collision_groups(groups(G_BODY, G_DEBRIS)),
            );
            w.proxies.push((p, rb, col));
        }
        w.phys.detect_collisions(&(), &());
    }

    pub fn add(&mut self, at: Vec3, yaw: f32, grid: Grid) -> usize {
        self.ids += 1;
        let mut prop = Prop::new(self.ids, at, yaw, grid);
        let g = &prop.body.grid;
        let cells: Vec<IVec3> = g.solid().map(|i| g.cell_of(i)).collect();
        let col = ColliderBuilder::voxels(Vec3::splat(g.size), &cells)
            .position(prop.body.pose)
            .friction(0.8)
            .collision_groups(groups(G_STATIC, G_DEBRIS));
        prop.collider = Some(self.phys.insert_collider(col, None));
        self.props.push(prop);
        self.props.len() - 1
    }

    pub fn respawn_demon(&mut self, mode: Mode) {
        self.demon = Demon::new(self.home.0, self.home.1, mode, &mut self.ids);
    }

    /// Uno scorticato in più.
    pub fn spawn_flayed(&mut self, at: Vec3, yaw: f32, mode: Mode) {
        self.pack.push(Flayed::new(at, yaw, mode, &mut self.ids, &mut self.rng));
    }
    /// Un branco che arriva da lontano, davanti a chi gioca.
    pub fn spawn_pack(&mut self, n: usize, mode: Mode) {
        let p = &self.players[0];
        let front = bevy::math::Quat::from_rotation_y(p.yaw);
        let c = p.pos;
        for i in 0..n {
            let (row, col) = ((i / 3) as f32, (i % 3) as f32 - 1.0);
            let j = vec3(self.rng.s(), 0.0, self.rng.s()) * 0.4;
            let mut at = c + front * (vec3(col * 2.1 + row * 0.7, 0.0, -13.0 - row * 2.2) + j);
            at = vec3(at.x, 0.0, at.z).clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
            // mai dentro una struttura
            for _ in 0..12 {
                match self.props.probe(at, 0.8, 0.1, 1.2) {
                    Some((push, _)) => at += push + front * vec3(0.0, 0.0, 0.5),
                    None => break,
                }
            }
            let d = c - at;
            self.spawn_flayed(at, (-d.x).atan2(-d.z), mode);
        }
    }

    /// Ferite inferte a un giocatore nell'ultimo passo.
    fn wound(&mut self, who: usize, out: &mut Out) {
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            let p = &mut self.players[who];
            p.vel += push;
            // i morsetti scuotono ma non tolgono i piedi da terra: se no sotto uno sciame non si comanda più niente
            if push.length() > 1.5 {
                p.grounded = false;
                p.pos.y += 0.05;
            }
            p.hp = (p.hp - dmg).max(1.0); // nel banco di prova non si muore
            p.since_hurt = 0.0;
            out.ev.push(Ev::Hurt);
            out.ev.push(Ev::Sound(Snd::Thud, p.pos, 1.0));
        }
    }

    fn nearest(&self, at: Vec3) -> usize {
        let d = |i: &usize| self.players[*i].pos.distance(at);
        (0..self.players.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(0)
    }

    /// Il branco: ognuno va per conto suo, ma si spingono e inciampano uno sull'altro.
    fn run_pack(&mut self, out: &mut Out) {
        for i in 0..self.pack.len() {
            let who = self.nearest(self.pack[i].pos);
            let target = self.players[who].pos;
            let f = &mut self.pack[i];
            f.update(DT, target, &self.props, &mut self.rng, out);
            f.pos = f.pos.clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
            self.wound(who, out);
        }
        for f in &mut self.pack {
            f.over = (f.over - 1.5 * DT).max(0.0);
        }
        for i in 0..self.pack.len() {
            let (a, b) = self.pack.split_at_mut(i + 1);
            let a = &mut a[i];
            for b in b {
                let d = vec3(b.pos.x - a.pos.x, 0.0, b.pos.z - a.pos.z);
                let l = d.length();
                // chi è a terra si scavalca, tra chi è in piedi ci si spintona
                let mixed = a.down() != b.down();
                let (gap, k) = if mixed { (1.15 * SIZE, 0.02) } else { (1.5 * SIZE, 0.12) };
                if l > gap {
                    continue;
                }
                let n = d.normalize_or(Vec3::X);
                if mixed {
                    // gli passa sopra, o ci inciampa
                    let (x, n) = if b.down() { (&mut *a, n) } else { (&mut *b, -n) };
                    x.over = (x.over + 4.0 * DT).min(0.34 * SIZE);
                    if x.vel.dot(n) > 2.6 && self.rng.f() < 0.05 {
                        x.trip(&mut self.rng, out);
                    }
                }
                let push = n * (gap - l) * k;
                a.pos -= push;
                b.pos += push;
            }
        }
        // i morti sono già passati alla fisica: chi segue può inciamparci
        let fallen: Vec<Vec3> = self.pack.iter().filter(|f| !f.alive).map(|f| f.pos).collect();
        self.kills += fallen.len();
        self.pack.retain(|f| f.alive);
        for f in &mut self.pack {
            if fallen.iter().any(|p| p.distance(f.pos) < 1.9 * SIZE && f.vel.dot(*p - f.pos) > 1.0)
                && self.rng.f() < 0.5
            {
                f.trip(&mut self.rng, out);
            }
        }
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.demon
            .parts
            .iter()
            .flatten()
            .map(|p| &p.body)
            .chain(self.pack.iter().flat_map(|f| f.bodies()))
            .chain(self.fleas.iter().flat_map(|f| f.bodies()))
            .chain(self.hoard.iter().flat_map(|h| h.bodies()))
            .chain(self.portals.iter().flat_map(|p| p.bodies()))
            .chain(self.props.iter().map(|w| &w.body))
            .chain(self.chunks.iter().map(|c| &c.body))
    }

    // ---------------------------------------------------------------- passo

    pub fn step(&mut self, inputs: &[Input]) {
        self.time += DT;
        for c in &mut self.chunks {
            c.body.prev = c.body.pose;
        }
        let mut out = Out::default();
        for (i, inp) in inputs.iter().enumerate().take(self.players.len()) {
            self.move_player(i, inp);
            self.fire(i, inp, &mut out);
        }

        // il demone punta il giocatore più vicino
        let near = self.nearest(self.demon.pos);
        let target = self.players[near].pos;
        self.demon.update(DT, target, &self.props, &mut self.rng, &mut out);
        self.demon.pos = self.demon.pos.clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
        self.wound(near, &mut out);
        self.run_pack(&mut out);
        self.run_swarm(&mut out);
        self.run_hoard(&mut out);
        for (at, dir, speed) in std::mem::take(&mut out.smash) {
            for w in 0..self.props.len() {
                self.hit_prop(w, at, dir, &Shot { force: speed * 1.1, ..RAM }, &mut out);
            }
        }
        self.live(&mut out);
        self.absorb(&mut out);

        // fisica dei pezzi staccati
        for (p, rb, col) in &self.proxies {
            let part = self.demon.parts[*p as usize].as_ref();
            self.phys.colliders[*col].set_enabled(part.is_some());
            if let Some(q) = part {
                let c = if *p == model::P::Torso { vec3(0.0, 0.5, 0.0) } else { vec3(0.0, -0.7, 0.0) };
                let t = q.body.pose.transform_point(c);
                let b = &mut self.phys.bodies[*rb];
                if b.translation().distance(t) > 2.0 {
                    b.set_translation(t, true);
                }
                b.set_next_kinematic_translation(t);
            }
        }
        self.phys.step();
        self.settle_chunks(&mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    /// Porta nella fisica i gruppi di pezzi prodotti da danni e crolli.
    fn absorb(&mut self, out: &mut Out) {
        for g in std::mem::take(&mut out.groups) {
            let center = g.items.first().map_or(Vec3::ZERO, |(g, p)| p.transform_point(g.centroid()));
            let offs: Vec<Vec3> = g.items.iter().map(|(g, _)| g.centroid()).collect();
            let ids: Vec<u32> = g
                .items
                .into_iter()
                .map(|(grid, pose)| {
                    let c = pose.transform_point(grid.centroid());
                    let v = g.vel + g.ang.cross(c - center);
                    self.spawn_chunk(grid, pose, v, g.ang, 0)
                })
                .collect();
            for (a, b, la, lb) in g.links {
                self.link((ids[a], la - offs[a]), (ids[b], lb - offs[b]));
            }
        }
        while self.chunks.len() > MAX_CHUNKS {
            // via i detriti più piccoli e vecchi, mai i pezzi appena caduti
            let k = (0..self.chunks.len())
                .max_by(|a, b| {
                    let s = |c: &Chunk| c.age / (c.body.grid.count as f32).sqrt();
                    s(&self.chunks[*a]).total_cmp(&s(&self.chunks[*b]))
                })
                .unwrap();
            self.remove_chunk(k);
        }
    }

    fn collider(grid: &Grid) -> ColliderBuilder {
        let vol: f32 = 8.0 * grid.boxes().iter().map(|(_, h)| (*h * 0.94).element_product()).sum::<f32>();
        let slick = matches!(grid.matter_of_main().kind, Break::Shatter | Break::Bend);
        let parts = grid
            .boxes()
            .into_iter()
            .map(|(c, h)| {
                let h = h * 0.94;
                (Pose::from_translation(c), SharedShape::cuboid(h.x, h.y, h.z))
            })
            .collect();
        ColliderBuilder::compound(parts)
            .density(grid.mass() / vol.max(1e-5))
            .friction(if slick { 0.45 } else { 0.8 })
            .restitution(0.08)
            .collision_groups(groups(G_DEBRIS, G_STATIC | G_DEBRIS | G_BODY))
            .active_collision_types(ActiveCollisionTypes::default())
    }

    /// Il pezzo nuovo ha l'origine nel suo baricentro: ruota attorno a sé e non a un punto lontano.
    fn spawn_chunk(&mut self, mut grid: Grid, mut pose: Pose, vel: Vec3, ang: Vec3, splits: u8) -> u32 {
        let main = grid.main();
        let hard = !matches!(matter::of(main).kind, Break::Pulp);
        pivot(&mut grid, &mut pose);
        let mut rb = RigidBodyBuilder::dynamic()
            .pose(pose)
            .linear_damping(0.08)
            .angular_damping(if hard { 0.3 } else { 1.2 })
            .build();
        rb.set_angvel(ang, true);
        let (rb, _) = self.phys.insert(rb, Self::collider(&grid));
        // la velocità vale per il baricentro, non per l'origine del pezzo
        self.phys.bodies[rb].set_linvel(vel.clamp_length_max(24.0), true);
        self.ids += 1;
        self.chunks.push(Chunk { body: Body::new(self.ids, grid, pose), rb, vel, main, splits, age: 0.0 });
        self.ids
    }

    fn chunk(&self, id: u32) -> Option<usize> {
        self.chunks.iter().position(|c| c.body.id == id)
    }

    fn link(&mut self, a: (u32, Vec3), b: (u32, Vec3)) {
        let (Some(i), Some(j)) = (self.chunk(a.0), self.chunk(b.0)) else { return };
        let mut joint = SphericalJointBuilder::new().contacts_enabled(false).local_anchor1(a.1).local_anchor2(b.1);
        use rapier3d::prelude::JointAxis::{AngX, AngY, AngZ};
        for (ax, l) in [(AngX, 1.3), (AngY, 0.5), (AngZ, 0.9)] {
            joint = joint.limits(ax, [-l, l]);
        }
        let joint = self.phys.insert_impulse_joint(self.chunks[i].rb, self.chunks[j].rb, joint.build());
        self.links.push(Link { joint, ends: [a, b] });
    }

    fn remove_chunk(&mut self, k: usize) -> Body {
        let c = self.chunks.swap_remove(k);
        self.links.retain(|l| l.ends.iter().all(|e| e.0 != c.body.id));
        self.phys.remove_body(c.rb);
        c.body
    }

    fn settle_chunks(&mut self, out: &mut Out) {
        let mut breaking = Vec::new();
        for (k, c) in self.chunks.iter_mut().enumerate() {
            let b = &self.phys.bodies[c.rb];
            c.body.pose = *b.position();
            c.age += DT;
            let v = b.linvel();
            let jerk = (v - c.vel).length();
            c.vel = v;
            if jerk > 2.5 && c.age > 0.05 {
                let at = b.center_of_mass();
                let vol = (c.body.grid.count as f32 / 900.0).min(1.0) * (jerk / 8.0).min(1.0);
                if vol > 0.08 {
                    out.ev.push(Ev::Sound(knock(c.main, true), at, vol));
                    if !matches!(matter::of(c.main).kind, Break::Bend | Break::Shatter) {
                        out.ev.push(Ev::Dust(at, jerk * 0.5));
                    }
                }
                if c.splits < 2 && jerk > matter::of(c.main).jolt {
                    breaking.push(k);
                }
            }
        }
        breaking.reverse();
        for k in breaking {
            let c = &self.chunks[k];
            let (pose, vel, splits) = (c.body.pose, c.vel, c.splits + 1);
            let ang = self.phys.bodies[c.rb].angvel();
            let mut grid = c.body.grid.clone();
            let all: Vec<usize> = grid.solid().collect();
            let pieces = grid.fracture(&all, true);
            if pieces.len() < 2 {
                continue;
            }
            self.remove_chunk(k);
            let com = pose.transform_point(grid.centroid());
            for cells in pieces {
                self.piece(&mut grid, &cells, pose, splits, out, |c, r| {
                    vel * 0.5 + ang.cross(c - com) + (c - com) * 0.8 + vec3(r.s(), r.f(), r.s()) * 0.5
                });
            }
        }
    }

    /// Un gruppo di cubetti diventa pezzo fisico, o polvere se è troppo piccolo.
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &mut self,
        grid: &mut Grid,
        cells: &[usize],
        pose: Pose,
        splits: u8,
        out: &mut Out,
        vel: impl Fn(Vec3, &mut Rng) -> Vec3,
    ) {
        let sub = grid.extract(cells);
        let c = pose.transform_point(sub.centroid());
        let v = vel(c, &mut self.rng);
        if sub.count < min_cells(sub.size, sub.matter_of_main().kind) {
            out.ev.push(Ev::Voxels {
                cells: sub.solid().map(|i| (pose.transform_point(sub.center(sub.cell_of(i))), sub.cells[i])).collect(),
                size: sub.size,
                dir: v.normalize_or(Vec3::Y),
                force: 1.0,
            });
        } else {
            let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.8;
            self.spawn_chunk(sub, pose, v, ang, splits);
        }
    }

    // ------------------------------------------------------------ giocatore

    fn move_player(&mut self, i: usize, inp: &Input) {
        let p = &mut self.players[i];
        p.prev = p.pos;
        p.yaw = inp.yaw;
        p.pitch = inp.pitch;
        p.aim = inp.aim;
        p.arm = inp.arm;
        p.cd -= DT;
        p.since_hurt += DT;
        p.since_shot += DT;
        if p.since_hurt > 3.0 {
            p.hp = (p.hp + 25.0 * DT).min(100.0);
        }
        let (s, c) = inp.yaw.sin_cos();
        let mv = inp.mv.clamp_length_max(1.0);
        let dir = vec3(mv.x * c - mv.y * s, 0.0, -mv.x * s - mv.y * c);
        let speed = if inp.aim {
            2.8
        } else if inp.sprint && mv.y > 0.1 {
            7.6
        } else {
            5.0
        };
        let k = 1.0 - (-(if p.air < 0.1 { 14.0 } else { 2.5 }) * DT).exp();
        let want = dir * speed;
        p.vel.x += (want.x - p.vel.x) * k;
        p.vel.z += (want.z - p.vel.z) * k;
        // un salto premuto un attimo prima di atterrare, o un attimo dopo il bordo, vale lo stesso
        p.want_jump = if inp.jump { 0.13 } else { p.want_jump - DT };
        p.air = if p.grounded { 0.0 } else { p.air + DT };
        if p.want_jump > 0.0 && p.air < 0.10 {
            p.vel.y = 6.2;
            (p.grounded, p.want_jump, p.air) = (false, 0.0, 1.0);
        }
        // coi piedi a terra non si preme contro il terreno: il passo si incepperebbe
        if !p.grounded {
            p.vel.y -= 16.0 * DT;
        }
        let (from, want, rising) = (p.pos, p.vel * DT, p.vel.y > 0.0);
        let (moved, ground) = self.walk(from, want, rising);
        let p = &mut self.players[i];
        p.pos += moved;
        // contro un ostacolo la velocità si perde, non si accumula
        let got = moved / DT;
        for a in [0, 2] {
            if got[a].abs() < p.vel[a].abs() * 0.5 {
                p.vel[a] = got[a];
            }
        }
        if rising && moved.y < want.y * 0.5 {
            p.vel.y = 0.0;
        }
        if self.demon.alive {
            let low = self.demon.y < 0.9;
            for (part, r) in [(model::P::Torso, 0.95), (model::P::Pelvis, 0.7)] {
                if let Some(q) = &self.demon.parts[part as usize] {
                    let t =
                        q.body.pose.transform_point(if part == model::P::Torso { Vec3::Y * 0.5 } else { Vec3::ZERO });
                    let d = vec3(p.pos.x - t.x, 0.0, p.pos.z - t.z);
                    if d.length() < r && !(low && p.pos.y > 1.0) {
                        p.pos += d.normalize_or(Vec3::Z) * (r - d.length());
                    }
                }
            }
        }
        let near = 0.35 + 0.40 * SIZE;
        for f in &self.pack {
            let c = f.center();
            let d = vec3(p.pos.x - c.x, 0.0, p.pos.z - c.z);
            if d.length() < near && p.pos.y < c.y + 0.2 {
                p.pos += d.normalize_or(Vec3::Z) * (near - d.length()) * 0.5;
            }
        }
        for (c, r) in self.hoard.iter().flat_map(|h| h.girth()) {
            let d = vec3(p.pos.x - c.x, 0.0, p.pos.z - c.z);
            if d.length() < r && p.pos.y < 1.3 {
                p.pos += d.normalize_or(Vec3::Z) * (r - d.length()) * 0.6;
            }
        }
        p.pos = p.pos.clamp(vec3(-ARENA, 0.0, -ARENA), vec3(ARENA, 20.0, ARENA));
        p.grounded = !rising && ground || p.pos.y <= 0.0;
        if p.grounded {
            p.vel.y = p.vel.y.max(0.0);
        }
    }

    /// Muove chi gioca tra strutture e macerie: ci sbatte, ci sale, scavalca i gradini bassi, e sposta ciò che può.
    /// Restituisce lo spostamento vero e se ha qualcosa sotto i piedi.
    fn walk(&mut self, from: Vec3, want: Vec3, rising: bool) -> (Vec3, bool) {
        let shape = Capsule::new(Vec3::Y * -0.53, Vec3::Y * 0.53, 0.32);
        let mid = Vec3::Y * 0.85;
        // qui solo i pezzi caduti: il terreno è il piano y = 0, e contro una lastra il passo ogni tanto si fermava.
        // Le strutture in piedi si guardano sotto, cubetto per cubetto: costa molto meno
        let heavy = |_: ColliderHandle, c: &Collider| match c.parent() {
            Some(_) => c.mass() >= LIGHT,
            None => false,
        };
        let filter = QueryFilter::default().groups(groups(G_DEBRIS, G_STATIC | G_DEBRIS)).predicate(&heavy);
        let q = self.phys.query_pipeline_with_filter(filter);
        let legs = KinematicCharacterController {
            offset: CharacterLength::Absolute(0.02),
            autostep: Some(CharacterAutostep {
                max_height: CharacterLength::Absolute(STEP),
                min_width: CharacterLength::Absolute(0.12),
                include_dynamic_bodies: true,
            }),
            max_slope_climb_angle: 0.9,
            min_slope_slide_angle: 1.0,
            snap_to_ground: (!rising).then_some(CharacterLength::Absolute(0.25)),
            ..Default::default()
        };
        // prima esce da ciò che gli è finito addosso, poi cammina
        let out = legs.move_shape(DT, &q, &shape, &Pose::from_translation(from + mid), Vec3::ZERO, |_| {});
        let at = from + out.translation;
        let mut hits = vec![];
        let go = legs.move_shape(DT, &q, &shape, &Pose::from_translation(at + mid), want, |c| {
            hits.push(c.handle);
        });
        for h in hits {
            let Some(rb) = self.phys.colliders[h].parent() else { continue };
            let b = &mut self.phys.bodies[rb];
            let d = b.center_of_mass() - at;
            let push = vec3(want.x, 0.0, want.z) / DT;
            // solo ciò che sta davanti, non ciò su cui cammina
            if d.y > 0.2 && push.dot(d) > 0.0 && b.linvel().dot(push) < push.length_squared() * 0.5 {
                b.apply_impulse(push * b.mass().min(45.0) * 0.12, true);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let d = b.center_of_mass() - at;
            let push = vec3(want.x, 0.0, want.z) / DT;
            if b.mass() < LIGHT && d.y < 1.8 && vec3(d.x, 0.0, d.z).length() < 0.5 && push.dot(d) > 0.0 {
                b.apply_impulse((push * 0.25 + Vec3::Y * 0.3) * b.mass(), true);
            }
        }
        let mut to = at + go.translation;
        let mut grounded = go.grounded;
        if let Some((push, _)) = self.props.probe(to, 0.34, STEP + 0.02, 1.7) {
            to += push;
        }
        let below = if rising { 0.0 } else { -0.25 };
        let floor = self.props.iter().filter_map(|w| w.floor(to, 0.24, below, STEP + 0.02)).max_by(f32::total_cmp);
        if let Some(y) = floor.filter(|y| !rising || *y > to.y) {
            // sale in fretta ma non di scatto; in discesa resta attaccato
            to.y = if y > to.y {
                y.min(to.y + 0.09)
            } else if want.y / DT > -2.0 {
                y
            } else {
                to.y.max(y)
            };
            grounded |= to.y <= y + 0.01;
        }
        (to - from, grounded)
    }

    /// Bocca dell'arma, uguale per tutti i giocatori.
    pub fn muzzle(p: &Player) -> Vec3 {
        let q = bevy::math::Quat::from_rotation_y(p.yaw) * bevy::math::Quat::from_rotation_x(p.pitch);
        let eye = p.pos + Vec3::Y * 1.62;
        eye + q * if p.aim { vec3(0.10, -0.12, -0.75) } else { vec3(0.30, -0.22, -0.8) }
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> (f32, Target, Vec3, u8) {
        let mut best = (max, Target::Nothing, -d, 0);
        if d.y < -1e-4 {
            let t = -o.y / d.y;
            if t > 0.0 && t < max {
                best = (t, Target::Ground, Vec3::Y, voxel::mat::MORTAR);
            }
        }
        if self.demon.alive {
            if let Some((t, p, n, m)) = self.demon.raycast(o, d, best.0) {
                best = (t, Target::Demon(p), n, m);
            }
        }
        for (i, f) in self.pack.iter().enumerate() {
            if let Some((t, b, n, m)) = f.raycast(o, d, best.0) {
                best = (t, Target::Flayed(i, b), n, m);
            }
        }
        for (i, f) in self.fleas.iter().enumerate() {
            if let Some((t, b, n, m)) = f.raycast(o, d, best.0) {
                best = (t, Target::Flea(i, b), n, m);
            }
        }
        for (i, h) in self.hoard.iter().enumerate() {
            if let Some((t, b, n, m)) = h.raycast(o, d, best.0) {
                best = (t, Target::Hoarder(i, b), n, m);
            }
        }
        let mut test = |b: &Body, t: Target| {
            if let Some(h) = voxel::raycast_world(&b.grid, &b.pose, o, d, best.0) {
                best = (h.t, t, b.pose.rotation * h.normal, b.grid.get(h.cell));
            }
        };
        for (i, p) in self.portals.iter().enumerate().filter(|p| p.1.alive) {
            p.bodies().for_each(|b| test(b, Target::Portal(i)));
        }
        for (i, w) in self.props.iter().enumerate() {
            test(&w.body, Target::Prop(i));
        }
        for (i, c) in self.chunks.iter().enumerate() {
            test(&c.body, Target::Chunk(i));
        }
        best
    }

    fn fire(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        // un clic dato appena prima che l'arma sia pronta non va perso
        p.want_fire = if inp.fire { 0.25 } else { p.want_fire - DT };
        if p.want_fire <= 0.0 || p.cd > 0.0 {
            return;
        }
        p.want_fire = 0.0;
        let shot = inp.arm.shot();
        let heavy = matches!(inp.arm, Arm::Slug | Arm::Blast);
        p.cd = inp.arm.pause();
        p.since_shot = 0.0;
        let muzzle = Self::muzzle(p);
        let eye = p.pos + Vec3::Y * 1.62;
        // il soffio della fiamma dura più di un colpo: ne basta uno ogni tanto
        if inp.arm != Arm::Flame || self.tick % 15 < 3 {
            let snd = match inp.arm {
                Arm::Burst => Snd::Shot,
                Arm::Flame => Snd::Flame,
                _ => Snd::Slug,
            };
            out.ev.push(Ev::Sound(snd, muzzle, 1.0));
        }
        self.demon.hear(self.players[i].pos);

        // Prima dove guarda il mirino, poi dalla bocca dell'arma verso quel punto:
        // così non si spara attraverso uno spigolo che copre solo l'arma.
        let spread = match inp.arm {
            Arm::Flame => 0.05,
            _ if inp.aim => 0.002,
            Arm::Burst => 0.011,
            _ => 0.004,
        };
        let r = &mut self.rng;
        let d = (inp.ray_d + vec3(r.s(), r.s(), r.s()) * spread).normalize_or(Vec3::NEG_Z);
        let skip = (eye - inp.ray_o).dot(d).max(0.0);
        let (t, ..) = self.raycast(inp.ray_o + d * skip, d, 120.0);
        let aim_at = inp.ray_o + d * (skip + t);
        let dir = (aim_at - muzzle).normalize_or(d);
        let (t, target, n, m) = self.raycast(muzzle, dir, aim_at.distance(muzzle) + 0.5);
        let mut at = muzzle + dir * t;
        if inp.arm == Arm::Flame {
            // la fiamma arriva solo fin qui
            let far = t > 8.0;
            at = muzzle + dir * t.min(8.0);
            out.ev.push(Ev::Jet { player: i, to: at });
            if far {
                return;
            }
        } else {
            out.ev.push(Ev::Tracer {
                player: i,
                to: at,
                heavy,
                hit: matches!(
                    target,
                    Target::Demon(_) | Target::Flayed(..) | Target::Flea(..) | Target::Hoarder(..) | Target::Portal(_)
                ),
            });
        }
        if inp.arm == Arm::Blast && target != Target::Nothing {
            self.blast(at - dir * 0.05, out);
            return;
        }
        match target {
            Target::Demon(p) => {
                let snd = if m == voxel::mat::PLATE || m == voxel::mat::BONE { Snd::Plate } else { Snd::Flesh };
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(snd, at, 1.0));
                }
                self.demon.damage(p, at, dir, shot, &mut self.rng, out);
            }
            Target::Flayed(i, b) => {
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(knock(m, false), at, 1.0));
                }
                self.pack[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Flea(i, b) => {
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(knock(m, false), at, 0.8));
                }
                self.fleas[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Hoarder(i, b) => {
                match b {
                    hoarder::Hit::Slab(_) => self.ring(m, at, dir.reflect(n), shot, out),
                    _ if shot.heat == 0.0 => out.ev.push(Ev::Sound(knock(m, false), at, 1.0)),
                    _ => {}
                }
                self.hoard[i].damage(b, at, dir, shot, &mut self.rng, out);
            }
            Target::Portal(i) => {
                if shot.heat == 0.0 {
                    out.ev.push(Ev::Sound(knock(m, false), at, 1.0));
                }
                self.portals[i].damage(at, dir, shot, out);
            }
            Target::Prop(w) => {
                self.ring(m, at, dir.reflect(n), shot, out);
                self.hit_prop(w, at + dir * 0.03, dir, shot, out);
            }
            Target::Chunk(c) => {
                self.ring(m, at, dir.reflect(n), shot, out);
                self.hit_chunk(c, at, dir, shot, out);
            }
            Target::Ground if inp.arm == Arm::Flame => {}
            Target::Ground => out.ev.push(Ev::Voxels {
                cells: (0..if heavy { 14 } else { 4 }).map(|_| (at + n * 0.05, voxel::mat::MORTAR)).collect(),
                size: 0.05,
                dir: dir.reflect(n),
                force: shot.force * 0.6,
            }),
            Target::Nothing => {}
        }
    }

    /// Suono della materia colpita, e scintille se il colpo non entra.
    fn ring(&mut self, m: u8, at: Vec3, away: Vec3, shot: &Shot, out: &mut Out) {
        if shot.heat > 0.0 {
            return;
        }
        out.ev.push(Ev::Sound(knock(m, false), at, 0.8));
        let mt = matter::of(m);
        if mt.kind == Break::Bend || mt.hard >= 1.0 && matter::bite(shot.pierce, mt.hard) < 0.5 {
            out.ev.push(Ev::Sparks(at, away));
        }
    }

    /// Esplosione: tutto ciò che è vicino prende il colpo nel verso opposto al centro.
    pub fn blast(&mut self, at: Vec3, out: &mut Out) {
        out.ev.push(Ev::Blast(at));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.0));
        for w in 0..self.props.len() {
            let b = &self.props[w].body;
            let p = b.pose.inverse_transform_point(at);
            let far = b.grid.origin + b.grid.dims.as_vec3() * b.grid.size;
            let near = p.clamp(b.grid.origin, far);
            if near.distance(p) < BLAST.crack {
                let mid = b.pose.transform_point((b.grid.origin + far) * 0.5);
                let dir = vec3(mid.x - at.x, 0.4, mid.z - at.z).normalize_or(Vec3::Y);
                self.hit_prop(w, at, dir, &BLAST, out);
            }
        }
        let ids: Vec<u32> = self.chunks.iter().map(|c| c.body.id).collect();
        for id in ids {
            let Some(k) = self.chunk(id) else { continue };
            let c = self.chunks[k].body.pose.translation;
            let d = c.distance(at);
            if d < 0.8 {
                self.hit_chunk(k, at, (c - at).normalize_or(Vec3::Y), &BLAST, out);
            } else if d < 5.0 {
                let b = &mut self.phys.bodies[self.chunks[k].rb];
                b.apply_impulse(((c - at) / d + Vec3::Y * 0.6) * b.mass() * 9.0 / (1.0 + d), true);
            }
        }
        // il demone: colpisce la parte più vicina al centro
        if self.demon.alive {
            let dir = (self.demon.waist() + Vec3::Y * 0.3 - at).normalize_or(Vec3::Y);
            if let Some((_, p, ..)) = self.demon.raycast(at - dir * 0.3, dir, 1.8) {
                self.demon.damage(p, at, dir, &BLAST, &mut self.rng, out);
            }
        }
        // il branco: chi è vicino si apre, chi è un po' più in là vola
        for f in &mut self.pack {
            let d = f.center() - at;
            let l = d.length();
            if l > 3.4 {
                continue;
            }
            let dir = d.normalize_or(Vec3::Y);
            if let Some((t, b, ..)) = f.raycast(at - dir * 0.4, dir, 1.7) {
                f.damage(b, at + dir * (t - 0.4), dir, &BLAST, &mut self.rng, out);
            }
            let k = 1.0 - l / 3.4;
            f.toss(vec3(dir.x, 0.0, dir.z) * (2.0 + 6.0 * k) + Vec3::Y * (3.0 + 4.5 * k), &mut self.rng, out);
        }
        self.blast_swarm(at, &BLAST, out);
        self.blast_hoard(at, out);
        for p in &mut self.players {
            let d = p.pos + Vec3::Y - at;
            if d.length() < 3.0 {
                p.vel += (d.normalize_or(Vec3::Y) + Vec3::Y * 0.4) * (3.0 - d.length()) * 3.0;
                p.grounded = false;
                p.since_hurt = 0.0;
                out.ev.push(Ev::Hurt);
            }
        }
    }

    /// Un colpo solo su una struttura, da test e prove automatiche.
    pub fn strike(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot) {
        let mut out = Out::default();
        self.hit_prop(w, at, dir, shot, &mut out);
        self.absorb(&mut out);
        self.ev.append(&mut out.ev);
    }

    fn hit_prop(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let prop = &mut self.props[w];
        let pose = prop.body.pose;
        let (p, d) = (pose.inverse_transform_point(at), pose.rotation.inverse() * dir * shot.force);
        let g = &mut prop.body.grid;
        if shot.heat > 0.0 {
            g.warm(p, shot.wide * 3.0, shot.heat);
        }
        let gone = g.strike(p, d, shot.wide, shot.power, shot.pierce);
        let blocks = if shot.crack > 0.0 { g.cracks(p, shot.crack, shot.power, shot.pierce) } else { vec![] };
        g.loosen(p, shot.wide * 3.0);
        prop.flowing = true;
        if gone.is_empty() && blocks.is_empty() {
            return;
        }
        let size = g.size;
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
            size,
            dir,
            force: shot.force.max(1.0),
        });
        let reach = shot.crack * 1.5 + 0.4;
        self.drop(w, blocks, out, |c, r| {
            let near = (1.0 - c.distance(at) / reach).max(0.1);
            dir * shot.force * 0.6 * near + vec3(r.s(), r.f(), r.s()) * 0.5
        });
        self.settle(w, at, out);
        self.wake(at);
    }

    /// Pezzi di una struttura che passano alla fisica.
    fn drop(&mut self, w: usize, pieces: Vec<Vec<usize>>, out: &mut Out, vel: impl Fn(Vec3, &mut Rng) -> Vec3) {
        if pieces.is_empty() {
            return;
        }
        let pose = self.props[w].body.pose;
        let none = Grid::build(Vec3::ZERO, Vec3::ONE, 1.0, |_, _| 0);
        let mut grid = std::mem::replace(&mut self.props[w].body.grid, none);
        for cells in pieces {
            self.piece(&mut grid, &cells, pose, 0, out, &vel);
        }
        self.props[w].body.grid = grid;
    }

    /// Fa cadere ciò che non arriva più a terra e aggiorna la sagoma fisica.
    fn settle(&mut self, w: usize, at: Vec3, out: &mut Out) {
        let prop = &mut self.props[w];
        let check = prop.check();
        let (lean, base) = (std::mem::replace(&mut prop.lean, check.lean), prop.body.pose.translation.y);
        if check.crushed.is_empty() {
            prop.strain = 0.0;
        } else if prop.strain == 0.0 {
            prop.strain = 1e-3;
        }
        if !check.loose.is_empty() {
            let pieces = prop.pieces(&check.loose);
            if check.loose.len() as f32 * prop.body.grid.size.powi(3) > 0.2 {
                out.ev.push(Ev::Sound(Snd::Crumble, at, 1.0));
                out.ev.push(Ev::Dust(at, 8.0));
            }
            // chi si ribalta parte di lato, tanto più veloce quanto più è in alto
            self.drop(w, pieces, out, |c, r| vec3(r.s(), 0.0, r.s()) * 0.3 + lean * (c.y - base) * 0.8);
            self.props[w].flowing = true;
        }
        self.sync_shape(w);
    }

    /// La sagoma fisica segue quella visibile.
    fn sync_shape(&mut self, w: usize) {
        let prop = &self.props[w];
        let g = &prop.body.grid;
        if let Some(v) = prop.collider.and_then(|c| self.phys.colliders[c].shape_mut().as_voxels_mut()) {
            let stale: Vec<IVec3> = v
                .voxels()
                .filter(|x| !x.state.is_empty() && g.get(x.grid_coords) == 0)
                .map(|x| x.grid_coords)
                .collect();
            for c in stale {
                v.set_voxel(c, false);
            }
        }
    }

    /// Sveglia ciò che stava appoggiato lì vicino.
    fn wake(&mut self, at: Vec3) {
        for c in &self.chunks {
            if c.body.pose.translation.distance(at) < 12.0 {
                self.phys.bodies[c.rb].wake_up(true);
            }
        }
    }

    /// Ciò che va avanti da solo: sabbia che scorre, fuoco, strutture che scricchiolano.
    fn live(&mut self, out: &mut Out) {
        self.tick += 1;
        let t = self.tick;
        // chi brucia, e dove ha le fiamme
        let mut hot: Vec<(u32, Vec<Vec3>)> = vec![];
        for w in 0..self.props.len() {
            let prop = &mut self.props[w];
            let pose = prop.body.pose;
            let mid = pose.transform_point(prop.body.grid.dims.as_vec3() * prop.body.grid.size * 0.5);
            if prop.flowing && t % 3 == 0 {
                let moves = prop.body.grid.flow();
                prop.flowing = !moves.is_empty();
                if let Some(v) = prop.collider.and_then(|c| self.phys.colliders[c].shape_mut().as_voxels_mut()) {
                    for (from, to) in &moves {
                        v.set_voxel(*from, false);
                        v.set_voxel(*to, true);
                    }
                }
                if moves.len() > 12 && t % 12 == 0 {
                    let g = &prop.body.grid;
                    let at = pose.transform_point(g.center(moves[t as usize % moves.len()].1));
                    out.ev.push(Ev::Dust(at, 2.0));
                    out.ev.push(Ev::Sound(Snd::Whoosh, at, 0.25));
                }
                if !prop.flowing || t % 30 == 0 {
                    self.settle(w, mid, out);
                }
            }
            let prop = &mut self.props[w];
            if prop.body.grid.burning() && t % 6 == 0 {
                let id = prop.body.id;
                let (flames, _) = prop.body.grid.burn(DT * 6.0, 1.0);
                let flames: Vec<Vec3> = flames.iter().map(|p| pose.transform_point(*p)).collect();
                if t % 36 == 0 {
                    out.ev.push(Ev::Sound(Snd::Flame, flames.first().copied().unwrap_or(mid), 0.5));
                    self.settle(w, mid, out);
                    self.wake(mid);
                }
                hot.push((id, flames));
            }
            let prop = &mut self.props[w];
            if prop.strain > 0.0 {
                if t % 10 == 0 {
                    // avviso: polvere e scricchiolii dalla sezione che sta per cedere
                    let c = prop.check().crushed;
                    if let Some(&i) = c.get(t as usize % c.len().max(1)) {
                        let g = &prop.body.grid;
                        let at = pose.transform_point(g.center(g.cell_of(i)));
                        out.ev.push(Ev::Sound(Snd::Crack, at, 0.5));
                        out.ev.push(Ev::Dust(at, 3.0));
                    }
                }
                prop.strain += DT;
                if prop.strain > prop::CREAK {
                    prop.strain = 0.0;
                    let crushed = prop.check().crushed;
                    let g = &mut prop.body.grid;
                    let mut cells = vec![];
                    for i in crushed {
                        cells.push((pose.transform_point(g.center(g.cell_of(i))), g.remove(i)));
                    }
                    let at = cells.first().map_or(mid, |c| c.0);
                    let size = g.size;
                    out.ev.push(Ev::Voxels { cells, size, dir: Vec3::Y, force: 2.0 });
                    self.settle(w, at, out);
                    self.wake(at);
                }
            }
        }
        if t % 6 == 0 {
            let mut spent = vec![];
            for (k, c) in self.chunks.iter_mut().enumerate() {
                if c.body.grid.burning() {
                    let (flames, _) =
                        c.body.grid.burn(DT * 6.0, if matter::of(c.main).kind == Break::Pulp { 0.35 } else { 1.0 });
                    let pose = c.body.pose;
                    let flames: Vec<Vec3> = flames.iter().take(3).map(|p| pose.transform_point(*p)).collect();
                    hot.push((c.body.id, flames));
                    if c.body.grid.count < min_cells(c.body.grid.size, Break::Splinter) {
                        spent.push(k);
                    }
                }
            }
            for k in spent.into_iter().rev() {
                self.remove_chunk(k);
            }
            if self.demon.alive {
                let flames = self.demon.blaze(DT * 6.0, &mut self.rng, out);
                if !flames.is_empty() {
                    if t % 24 == 0 {
                        out.ev.push(Ev::Sound(Snd::Flame, flames[0], 0.6));
                    }
                    hot.push((0, flames));
                }
            }
            for f in &mut self.pack {
                let flames = f.blaze(DT * 6.0, &mut self.rng, out);
                if !flames.is_empty() {
                    hot.push((f.id, flames));
                }
            }
            hot.append(&mut self.blaze_swarm(out));
            hot.append(&mut self.blaze_hoard(out));
            for (id, flames) in hot {
                self.kindle(id, &flames);
                out.ev.push(Ev::Fire(flames));
            }
        }
    }

    /// Il fuoco di `id` (0 = il demone) scalda ciò che sta vicino alle sue fiamme.
    fn kindle(&mut self, id: u32, flames: &[Vec3]) {
        let props = self.props.iter_mut().map(|p| &mut p.body);
        let chunks = self.chunks.iter_mut().map(|c| &mut c.body);
        let demon = self.demon.parts.iter_mut().flatten().map(|p| &mut p.body).filter(|_| id != 0);
        let pack = self.pack.iter_mut().filter(|f| f.id != id).flat_map(|f| f.bodies_mut());
        let hoard = self.hoard.iter_mut().flat_map(|h| h.bodies_mut());
        for b in props.chain(chunks).chain(demon).chain(pack).chain(hoard).filter(|b| b.id != id) {
            for f in flames.iter().take(3) {
                b.grid.warm(b.pose.inverse_transform_point(*f + Vec3::Y * 0.1), 0.25, 0.25);
            }
        }
    }

    fn hit_chunk(&mut self, k: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let c = &mut self.chunks[k];
        let (pose, id, splits) = (c.body.pose, c.body.id, c.splits);
        let kind = matter::of(c.main).kind;
        let local = pose.inverse_transform_point(at + dir * shot.radius * 0.4);
        if shot.heat > 0.0 {
            c.body.grid.warm(local, shot.radius * 3.0, shot.heat);
        }
        let d = pose.rotation.inverse() * dir * shot.force;
        let gone = c.body.grid.strike(local, d, shot.radius, shot.power, shot.pierce);
        // i cadaveri si scavano soltanto; il resto si spacca
        let blocks = if kind == Break::Pulp || self.links.iter().any(|l| l.ends.iter().any(|e| e.0 == id)) {
            vec![]
        } else {
            c.body.grid.cracks(local, shot.crack * 0.7, shot.power, shot.pierce)
        };
        let size = c.body.grid.size;
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
            size,
            dir,
            force: shot.force,
        });
        let b = &mut self.phys.bodies[c.rb];
        let push = shot.force * (18.0 + b.mass() * 0.25).min(90.0);
        b.apply_impulse_at_point(dir * push + Vec3::Y * push * 0.25, at, true);
        if gone.is_empty() && blocks.is_empty() {
            return;
        }
        let vel = b.linvel();
        let mut grid = c.body.grid.clone();
        if blocks.len() > 1 || blocks.first().is_some_and(|b| b.len() < grid.count) {
            for cells in &blocks {
                self.piece(&mut grid, cells, pose, splits, out, |_, r| vel + dir * 2.0 + vec3(r.s(), r.f(), r.s()));
            }
        }
        let k = self.chunk(id).unwrap();
        let c = &mut self.chunks[k];
        c.body.grid = grid;
        if c.body.grid.count < min_cells(size, kind) {
            let g = &c.body.grid;
            let cells = g.solid().map(|i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
            out.ev.push(Ev::Voxels { cells, size, dir, force: shot.force });
            self.remove_chunk(k);
            return;
        }
        let comps = c.body.grid.components();
        let mut grid = c.body.grid.clone();
        let old = self.phys.bodies[c.rb].colliders().to_vec();
        for h in old {
            self.phys.remove_collider(h);
        }
        // articolazioni rimaste senza carne attorno
        let near =
            |cs: &[usize], g: &Grid, p: Vec3| cs.iter().filter(|&&i| g.center(g.cell_of(i)).distance(p) < 0.22).count();
        let mut moved = Vec::new();
        let mut dead = Vec::new();
        for (li, l) in self.links.iter().enumerate() {
            for e in 0..2 {
                if l.ends[e].0 != id {
                    continue;
                }
                let best = (0..comps.len()).max_by_key(|&i| near(&comps[i], &grid, l.ends[e].1)).unwrap_or(0);
                if near(&comps[best], &grid, l.ends[e].1) < 20 {
                    dead.push(li);
                } else if best != 0 {
                    dead.push(li);
                    moved.push((best, l.ends[e].1, l.ends[1 - e]));
                }
            }
        }
        dead.sort();
        dead.dedup();
        for li in dead.into_iter().rev() {
            let l = self.links.remove(li);
            self.phys.remove_impulse_joint(l.joint);
        }
        for (i, cells) in comps.iter().enumerate().skip(1) {
            let n = self.chunks.len();
            let off = cells.iter().map(|&i| grid.center(grid.cell_of(i))).sum::<Vec3>() / cells.len() as f32;
            self.piece(&mut grid, cells, pose, splits, out, |_, r| vel + dir * 1.5 + vec3(r.s(), r.f(), r.s()));
            if self.chunks.len() > n {
                let new = self.chunks[n].body.id;
                for (b, anchor, other) in &moved {
                    if *b == i {
                        self.link((new, *anchor - off), *other);
                    }
                }
            }
        }
        let c = &mut self.chunks[k];
        self.phys.insert_collider(Self::collider(&grid), Some(c.rb));
        c.body.grid = grid;
    }
}
