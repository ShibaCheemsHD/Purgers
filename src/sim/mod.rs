//! Simulazione del gioco, separata dalla grafica.
//!
//! `World::step` avanza a passo fisso dati i comandi dei giocatori e produce eventi da mostrare.
//! È fatta così per il co-op: chi ospita fa girare questo, gli altri mandano `Input`.
pub mod demon;
pub mod model;
pub mod voxel;
pub mod wall;

#[cfg(test)]
mod tests;

use bevy::math::{IVec3, Vec2, Vec3, vec3};
use demon::{Demon, Mode};
use rapier3d::prelude::{
    ActiveCollisionTypes, ColliderBuilder, ColliderHandle, Group as Mask, ImpulseJointHandle, InteractionGroups,
    InteractionTestMode, PhysicsWorld, Pose, RigidBodyBuilder, RigidBodyHandle, SharedShape, SphericalJointBuilder,
};
use voxel::Grid;
use wall::Wall;

pub const DT: f32 = 1.0 / 60.0;
const MAX_CHUNKS: usize = 150;
const ARENA: f32 = 30.0;

const G_STATIC: Mask = Mask::GROUP_1;
const G_DEBRIS: Mask = Mask::GROUP_2;
const G_BODY: Mask = Mask::GROUP_3;

fn groups(a: Mask, b: Mask) -> InteractionGroups {
    InteractionGroups::new(a, b, InteractionTestMode::And)
}

/// Sotto questa misura un pezzo è solo polvere.
fn min_cells(size: f32) -> usize {
    ((0.0045 / size.powi(3)) as usize).max(8)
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
}

/// Cosa è successo in questo passo: particelle, suoni, scritte.
pub enum Ev {
    Voxels { cells: Vec<(Vec3, u8)>, size: f32, dir: Vec3, force: f32 },
    Tracer { player: usize, to: Vec3, heavy: bool, hit: bool },
    Sound(Snd, Vec3, f32),
    Label(String),
    Severed(Vec3),
    Burst(Vec3),
    Died(Vec3, bool),
    Dust(Vec3, f32),
    Thud(Vec3, f32),
    Step(Vec3, f32),
    Hurt,
}

pub struct Shot {
    pub radius: f32,
    pub power: f32,
    pub force: f32,
}
pub const BURST: Shot = Shot { radius: 0.11, power: 1.3, force: 1.0 };
pub const SLUG: Shot = Shot { radius: 0.22, power: 2.4, force: 6.0 };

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
impl WallProbe for Vec<Wall> {
    fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        self.iter().filter_map(|w| w.probe(pos, r, lo, hi)).max_by_key(|h| h.1)
    }
}

pub struct Chunk {
    pub body: Body,
    rb: RigidBodyHandle,
    vel: Vec3,
    stone: bool,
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
    pub slug: bool,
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
    pub slug: bool,
    pub cd: f32,
    pub hp: f32,
    pub since_hurt: f32,
    pub grounded: bool,
    pub since_shot: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Nothing,
    Demon(model::P),
    Wall(usize),
    Chunk(usize),
    Ground,
}

pub struct World {
    pub phys: PhysicsWorld,
    pub players: Vec<Player>,
    pub demon: Demon,
    pub walls: Vec<Wall>,
    pub chunks: Vec<Chunk>,
    links: Vec<Link>,
    proxies: Vec<(model::P, RigidBodyHandle, ColliderHandle)>,
    pub rng: Rng,
    pub time: f32,
    ids: u32,
    pub ev: Vec<Ev>,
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
        let mut w = World {
            demon: Demon::new(vec3(0.0, 0.0, -4.0), std::f32::consts::PI, mode, &mut ids),
            players: (0..players)
                .map(|i| Player {
                    pos: vec3(i as f32 * 1.5, 0.0, 5.0),
                    prev: vec3(i as f32 * 1.5, 0.0, 5.0),
                    vel: Vec3::ZERO,
                    yaw: 0.0,
                    pitch: 0.0,
                    aim: false,
                    slug: false,
                    cd: 0.0,
                    hp: 100.0,
                    since_hurt: 99.0,
                    grounded: true,
                    since_shot: 99.0,
                })
                .collect(),
            walls: vec![],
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
        w.add_wall(vec3(4.0, 0.0, 0.0), 0.0, 8.8, 3.6, &[(1.6, 2.9, -1.0, 2.3), (5.2, 6.4, 1.2, 2.3)], 3);
        w.add_wall(vec3(12.4, 0.0, 0.0), std::f32::consts::FRAC_PI_2, 5.0, 3.2, &[(1.6, 2.8, 1.1, 2.1)], 8);
        // sagome che spostano le macerie quando il demone ci passa
        for (p, r) in [(model::P::Torso, 0.55), (model::P::ForeL, 0.26), (model::P::ForeR, 0.26)] {
            let (rb, col) = w.phys.insert(
                RigidBodyBuilder::kinematic_position_based(),
                ColliderBuilder::ball(r).collision_groups(groups(G_BODY, G_DEBRIS)),
            );
            w.proxies.push((p, rb, col));
        }
        w.phys.detect_collisions(&(), &());
        w
    }

    fn add_wall(&mut self, at: Vec3, yaw: f32, len: f32, h: f32, holes: &[(f32, f32, f32, f32)], seed: u32) {
        self.ids += 1;
        let mut wall = Wall::new(self.ids, at, yaw, len, h, holes, seed);
        let g = &wall.body.grid;
        let cells: Vec<IVec3> = g.solid().map(|i| g.cell_of(i)).collect();
        let col = ColliderBuilder::voxels(Vec3::splat(g.size), &cells)
            .position(wall.body.pose)
            .friction(0.8)
            .collision_groups(groups(G_STATIC, G_DEBRIS));
        wall.collider = Some(self.phys.insert_collider(col, None));
        self.walls.push(wall);
    }

    pub fn respawn_demon(&mut self, mode: Mode) {
        self.demon = Demon::new(vec3(0.0, 0.0, -4.0), std::f32::consts::PI, mode, &mut self.ids);
    }

    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.demon
            .parts
            .iter()
            .flatten()
            .map(|p| &p.body)
            .chain(self.walls.iter().map(|w| &w.body))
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
        let dp = self.demon.pos;
        let near = (0..self.players.len())
            .min_by(|a, b| self.players[*a].pos.distance(dp).total_cmp(&self.players[*b].pos.distance(dp)))
            .unwrap_or(0);
        let target = self.players[near].pos;
        self.demon.update(DT, target, &self.walls, &mut self.rng, &mut out);
        self.demon.pos = self.demon.pos.clamp(Vec3::splat(-ARENA), Vec3::splat(ARENA));
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            let p = &mut self.players[near];
            p.vel += push;
            p.grounded = false;
            p.pos.y += 0.05;
            p.hp = (p.hp - dmg).max(1.0); // nel banco di prova non si muore
            p.since_hurt = 0.0;
            out.ev.push(Ev::Hurt);
            out.ev.push(Ev::Sound(Snd::Thud, p.pos, 1.0));
        }
        for (at, dir, speed) in std::mem::take(&mut out.smash) {
            for w in 0..self.walls.len() {
                self.hit_wall(w, at, dir, 0.95, 6.0, speed * 1.1, &mut out);
            }
        }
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
            let stone = g.items.iter().all(|(g, _)| g.solid().take(1).any(|i| voxel::is_stone(g.cells[i])));
            let center = g.items.first().map_or(Vec3::ZERO, |(g, p)| p.transform_point(g.centroid()));
            let offs: Vec<Vec3> = g.items.iter().map(|(g, _)| g.centroid()).collect();
            let ids: Vec<u32> = g
                .items
                .into_iter()
                .map(|(grid, pose)| {
                    let c = pose.transform_point(grid.centroid());
                    let v = g.vel + g.ang.cross(c - center);
                    self.spawn_chunk(grid, pose, v, g.ang, stone, 0)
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

    fn collider(grid: &Grid, stone: bool) -> ColliderBuilder {
        let parts = grid
            .boxes()
            .into_iter()
            .map(|(c, h)| {
                let h = h * 0.94;
                (Pose::from_translation(c), SharedShape::cuboid(h.x, h.y, h.z))
            })
            .collect();
        ColliderBuilder::compound(parts)
            .density(if stone { 1800.0 } else { 900.0 })
            .friction(if stone { 0.8 } else { 0.7 })
            .restitution(0.08)
            .collision_groups(groups(G_DEBRIS, G_STATIC | G_DEBRIS | G_BODY))
            .active_collision_types(ActiveCollisionTypes::default())
    }

    /// Il pezzo nuovo ha l'origine nel suo baricentro: ruota attorno a sé e non a un punto lontano.
    fn spawn_chunk(&mut self, mut grid: Grid, mut pose: Pose, vel: Vec3, ang: Vec3, stone: bool, splits: u8) -> u32 {
        let c = grid.centroid();
        pose.translation = pose.transform_point(c);
        grid.origin -= c;
        grid.home += c;
        let mut rb = RigidBodyBuilder::dynamic()
            .pose(pose)
            .linear_damping(0.08)
            .angular_damping(if stone { 0.3 } else { 1.2 })
            .build();
        rb.set_angvel(ang, true);
        let (rb, _) = self.phys.insert(rb, Self::collider(&grid, stone));
        // la velocità vale per il baricentro, non per l'origine del pezzo
        self.phys.bodies[rb].set_linvel(vel, true);
        self.ids += 1;
        self.chunks.push(Chunk { body: Body::new(self.ids, grid, pose), rb, vel, stone, splits, age: 0.0 });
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

    fn remove_chunk(&mut self, k: usize) {
        let c = self.chunks.swap_remove(k);
        self.links.retain(|l| l.ends.iter().all(|e| e.0 != c.body.id));
        self.phys.remove_body(c.rb);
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
                    out.ev.push(Ev::Sound(if c.stone { Snd::Crumble } else { Snd::Flesh }, at, vol));
                    out.ev.push(Ev::Dust(at, jerk * 0.5));
                }
                if c.stone && c.splits < 2 && c.body.grid.count > 260 && jerk > 3.6 {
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
            let pieces = grid.shatter(&all, 0.42, self.ids);
            if pieces.len() < 2 {
                continue;
            }
            self.remove_chunk(k);
            let com = pose.transform_point(grid.centroid());
            for cells in pieces {
                self.piece(&mut grid, &cells, pose, true, splits, out, |c, r| {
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
        stone: bool,
        splits: u8,
        out: &mut Out,
        vel: impl Fn(Vec3, &mut Rng) -> Vec3,
    ) {
        let sub = grid.extract(cells);
        let c = pose.transform_point(sub.centroid());
        let v = vel(c, &mut self.rng);
        if sub.count < min_cells(sub.size) {
            out.ev.push(Ev::Voxels {
                cells: sub.solid().map(|i| (pose.transform_point(sub.center(sub.cell_of(i))), sub.cells[i])).collect(),
                size: sub.size,
                dir: v.normalize_or(Vec3::Y),
                force: 1.0,
            });
        } else {
            let ang = vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.8;
            self.spawn_chunk(sub, pose, v, ang, stone, splits);
        }
    }

    // ------------------------------------------------------------ giocatore

    fn move_player(&mut self, i: usize, inp: &Input) {
        let p = &mut self.players[i];
        p.prev = p.pos;
        p.yaw = inp.yaw;
        p.pitch = inp.pitch;
        p.aim = inp.aim;
        p.slug = inp.slug;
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
        let k = 1.0 - (-(if p.grounded { 14.0 } else { 2.5 }) * DT).exp();
        let want = dir * speed;
        p.vel.x += (want.x - p.vel.x) * k;
        p.vel.z += (want.z - p.vel.z) * k;
        if inp.jump && p.grounded {
            p.vel.y = 6.2;
            p.grounded = false;
        }
        p.vel.y -= 16.0 * DT;
        p.pos += p.vel * DT;
        // niente attraverso il muro o il demone
        if let Some((push, _)) = self.walls.probe(p.pos, 0.34, 0.3, 1.7) {
            p.pos += push;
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
        p.pos = p.pos.clamp(vec3(-ARENA, 0.0, -ARENA), vec3(ARENA, 20.0, ARENA));
        p.grounded = p.pos.y <= 0.0;
        if p.grounded {
            p.vel.y = p.vel.y.max(0.0);
        }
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
        let mut test = |b: &Body, t: Target| {
            if let Some(h) = voxel::raycast_world(&b.grid, &b.pose, o, d, best.0) {
                best = (h.t, t, b.pose.rotation * h.normal, b.grid.get(h.cell));
            }
        };
        for (i, w) in self.walls.iter().enumerate() {
            test(&w.body, Target::Wall(i));
        }
        for (i, c) in self.chunks.iter().enumerate() {
            test(&c.body, Target::Chunk(i));
        }
        best
    }

    fn fire(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        if !inp.fire || p.cd > 0.0 {
            return;
        }
        let (shot, cd) = if inp.slug { (&SLUG, 0.85) } else { (&BURST, 0.105) };
        p.cd = cd;
        p.since_shot = 0.0;
        let muzzle = Self::muzzle(p);
        let eye = p.pos + Vec3::Y * 1.62;
        out.ev.push(Ev::Sound(if inp.slug { Snd::Slug } else { Snd::Shot }, muzzle, 1.0));
        self.demon.hear(self.players[i].pos);

        // Prima dove guarda il mirino, poi dalla bocca dell'arma verso quel punto:
        // così non si spara attraverso uno spigolo che copre solo l'arma.
        let spread = if inp.aim {
            0.002
        } else if inp.slug {
            0.004
        } else {
            0.011
        };
        let r = &mut self.rng;
        let d = (inp.ray_d + vec3(r.s(), r.s(), r.s()) * spread).normalize_or(Vec3::NEG_Z);
        let skip = (eye - inp.ray_o).dot(d).max(0.0);
        let (t, ..) = self.raycast(inp.ray_o + d * skip, d, 120.0);
        let aim_at = inp.ray_o + d * (skip + t);
        let dir = (aim_at - muzzle).normalize_or(d);
        let (t, target, n, m) = self.raycast(muzzle, dir, aim_at.distance(muzzle) + 0.5);
        let at = muzzle + dir * t;
        out.ev.push(Ev::Tracer { player: i, to: at, heavy: inp.slug, hit: matches!(target, Target::Demon(_)) });
        match target {
            Target::Demon(p) => {
                let snd = if m == voxel::mat::PLATE || m == voxel::mat::BONE { Snd::Plate } else { Snd::Flesh };
                out.ev.push(Ev::Sound(snd, at, 1.0));
                self.demon.damage(p, at, dir, shot, &mut self.rng, out);
            }
            Target::Wall(w) => {
                out.ev.push(Ev::Sound(Snd::Stone, at, 0.8));
                let r = if inp.slug { 0.42 } else { 0.16 };
                self.hit_wall(w, at + dir * 0.08, dir, r, shot.power * 1.3, shot.force * 0.5, out);
            }
            Target::Chunk(c) => {
                out.ev.push(Ev::Sound(if self.chunks[c].stone { Snd::Stone } else { Snd::Flesh }, at, 0.8));
                self.hit_chunk(c, at, dir, shot, out);
            }
            Target::Ground => out.ev.push(Ev::Voxels {
                cells: (0..if inp.slug { 14 } else { 4 }).map(|_| (at + n * 0.05, voxel::mat::MORTAR)).collect(),
                size: 0.05,
                dir: dir.reflect(n),
                force: shot.force * 0.6,
            }),
            Target::Nothing => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hit_wall(&mut self, w: usize, at: Vec3, dir: Vec3, radius: f32, power: f32, speed: f32, out: &mut Out) {
        let wall = &mut self.walls[w];
        let pose = wall.body.pose;
        let gone = wall.body.grid.carve(pose.inverse_transform_point(at), radius, power);
        if gone.is_empty() {
            return;
        }
        let size = wall.body.grid.size;
        out.ev.push(Ev::Voxels {
            cells: gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect(),
            size,
            dir,
            force: speed.max(1.0),
        });
        let fall = wall.unsupported();
        if !fall.is_empty() {
            let pieces = wall.body.grid.shatter(&fall, 0.85, 40 + w as u32);
            if fall.len() > 400 {
                out.ev.push(Ev::Sound(Snd::Crumble, at, 1.0));
                out.ev.push(Ev::Dust(at, 8.0));
            }
            let mut grid =
                std::mem::replace(&mut self.walls[w].body.grid, Grid::build(Vec3::ZERO, Vec3::ONE, 1.0, |_, _| 0));
            for cells in pieces {
                self.piece(&mut grid, &cells, pose, true, 0, out, |c, r| {
                    let near = (1.0 - c.distance(at) / (radius * 2.5 + 0.5)).max(0.0);
                    dir * speed * near + vec3(r.s(), 0.0, r.s()) * 0.35
                });
            }
            self.walls[w].body.grid = grid;
        }
        // il muro fisico segue quello visibile
        let wall = &self.walls[w];
        let g = &wall.body.grid;
        if let Some(v) = wall.collider.and_then(|c| self.phys.colliders[c].shape_mut().as_voxels_mut()) {
            let stale: Vec<IVec3> = v
                .voxels()
                .filter(|x| !x.state.is_empty() && g.get(x.grid_coords) == 0)
                .map(|x| x.grid_coords)
                .collect();
            for c in stale {
                v.set_voxel(c, false);
            }
        }
        // sveglia ciò che ci era appoggiato
        for c in &self.chunks {
            if c.body.pose.translation.distance(at) < 12.0 {
                self.phys.bodies[c.rb].wake_up(true);
            }
        }
    }

    fn hit_chunk(&mut self, k: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let c = &mut self.chunks[k];
        let (pose, id, stone, splits) = (c.body.pose, c.body.id, c.stone, c.splits);
        let local = pose.inverse_transform_point(at + dir * shot.radius * 0.4);
        let gone = c.body.grid.carve(local, shot.radius, shot.power);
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
        if gone.is_empty() {
            return;
        }
        let vel = b.linvel();
        if c.body.grid.count < min_cells(size) {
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
            self.piece(&mut grid, cells, pose, stone, splits, out, |_, r| vel + dir * 1.5 + vec3(r.s(), r.f(), r.s()));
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
        self.phys.insert_collider(Self::collider(&grid, stone), Some(c.rb));
        c.body.grid = grid;
    }
}
