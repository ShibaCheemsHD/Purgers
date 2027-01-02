//! La Valanga: le Macerie trasformate. Ciò che hanno strappato si fonde in una palla sola, che rotola dove si è mirato,
//! schiaccia chi incontra, si mangia muri e macerie crescendo, e alla fine scoppia in una pioggia di massi.
use super::flayed::flat;
use super::soil::Scar;
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{IVec3, Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Raggio appena nata e al massimo, e in quanti stampi cresce.
pub const SIZE: (f32, f32) = (1.9, 4.2);
const STEPS: usize = 9;
/// Metri al secondo appena tocca terra e a pieno, e per quanto rotola.
const SPEED: (f32, f32) = (6.0, 11.5);
pub const ROLL: f32 = 6.5;
/// Radianti al secondo con cui piega verso chi ha davanti, e da quanto lontano lo sente.
const BEND: f32 = 1.3;
const NOSE: f32 = 26.0;
const MOST: usize = 10;
const CRUSH: f32 = 3.2;
/// Massi che lancia scoppiando.
const RAIN: usize = 14;
const RUT: f32 = 5.0;
const GRIND: Shot = Shot { way: Way::Burst, radius: 0.6, wide: 1.3, power: 14.0, force: 11.0, pierce: 4.0, crack: 1.8, heat: 0.0 };

pub struct Ball {
    pub who: usize,
    /// Il centro.
    pub at: Vec3,
    pub dir: Vec3,
    pub r: f32,
    /// Da quanto rotola; sotto zero sta ancora cadendo.
    pub t: f32,
    drop: f32,
    step: usize,
    /// Da dove comincia il prossimo pezzo di solco.
    cut: Vec3,
    scar: Scar,
    seen: BTreeMap<u32, u32>,
    pub body: Body,
}
impl Ball {
    pub fn rolling(&self) -> bool {
        self.t >= 0.0
    }
    fn speed(&self) -> f32 {
        SPEED.0 + (SPEED.1 - SPEED.0) * (self.t / 1.2).clamp(0.0, 1.0)
    }
}

/// La stessa palla di macerie pressate in più grandezze. Più è grande e più dentro si vede ciò che ha mangiato.
pub fn grids() -> &'static [Grid] {
    static ALL: OnceLock<Vec<Grid>> = OnceLock::new();
    ALL.get_or_init(|| {
        const N: i32 = 70;
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 7, 11), s);
        // pezzi sparsi sulla sfera, ognuno con la sua faccia piatta
        let on: Vec<Vec3> = (0..N)
            .map(|k| {
                let y = 1.0 - 2.0 * (k as f32 + 0.5) / N as f32;
                let (a, r) = (k as f32 * 2.39996, (1.0 - y * y).sqrt());
                (vec3(a.cos() * r, y, a.sin() * r) + (vec3(h(k, 1), h(k, 2), h(k, 3)) - 0.5) * 0.30).normalize()
            })
            .collect();
        (0..STEPS)
            .map(|s| {
                let grown = s as f32 / (STEPS - 1) as f32;
                let r = SIZE.0 + (SIZE.1 - SIZE.0) * grown;
                let made = |k: i32| {
                    if h(k, 4) > 0.20 + 0.50 * grown {
                        return if h(k, 5) < 0.3 { mat::EARTH } else { mat::ROCK };
                    }
                    [mat::STONE, mat::CONCRETE, mat::TILE, mat::PLASTER, mat::WOOD, mat::STONE_B][(h(k, 6) * 6.0) as usize % 6]
                };
                let half = Vec3::splat(r * 1.32);
                Grid::sculpt_fine(-half, half, r * 0.075, 2, |p| {
                    let p = p / r;
                    let (n, l) = (p.normalize_or(Vec3::Y), p.length());
                    if l < 0.5 {
                        return (mat::ROCK, (l - 0.9) * r);
                    }
                    let (mut a, mut b, mut k) = (-2.0, -2.0, 0);
                    for (i, q) in on.iter().enumerate() {
                        let c = n.dot(*q);
                        if c > a {
                            (b, a, k) = (a, c, i as i32);
                        } else if c > b {
                            b = c;
                        }
                    }
                    // la faccia di ogni pezzo, un po' storta, e la fessura fra uno e l'altro
                    let tilt = (on[k as usize] + (vec3(h(k, 7), h(k, 8), h(k, 9)) - 0.5) * 0.45).normalize();
                    let d = p.dot(tilt) - (0.90 + 0.13 * h(k, 10));
                    let gap = (0.018 - (a - b)).max(0.0) * 6.0;
                    let d = d.max(l - 1.10).max(l - 1.0 + gap);
                    let mut best = (if gap > 0.02 { mat::EARTH } else { made(k) }, d);
                    // travi e lastre che spuntano
                    for j in 0..(3.0 + 6.0 * grown) as i32 {
                        let n = on[(j * 7 + 3) as usize % N as usize];
                        let run = n.cross(vec3(h(j, 20) - 0.5, 1.0, h(j, 21) - 0.5)).normalize();
                        let axis = (n * 0.75 + run * 0.65).normalize();
                        let q = p - n * 0.80;
                        let (u, v) = (q.dot(axis), q - axis * q.dot(axis));
                        let d = (u.abs() - 0.42).max(v.abs().max_element() - 0.055);
                        if d < best.1 {
                            best = (if j % 3 == 2 { mat::IRON } else { mat::WOOD }, d);
                        }
                    }
                    (if best.1 < 0.0 { best.0 } else { 0 }, best.1 * r)
                })
                .stamp()
            })
            .collect()
    })
}

impl World {
    /// Nasce in aria, nel punto in cui le macerie si sono strette, e cade.
    pub(super) fn roll_out(&mut self, who: usize, at: Vec3, dir: Vec3, out: &mut Out) {
        self.ids += 1;
        let body = Body::new(self.ids, grids()[0].clone(), Pose::from_translation(at));
        let scar = Scar { deep: 0.45, rim: 0.16, ..Default::default() };
        self.balls.push(Ball { who, at, dir, r: SIZE.0, t: -1.0, drop: 0.0, step: 0, cut: at, scar, seen: BTreeMap::new(), body });
        out.ev.push(Ev::Sound(Snd::Crumble, at, 1.6));
        out.ev.push(Ev::Dust(at, 3.0));
    }
    pub(super) fn run_balls(&mut self, out: &mut Out) {
        for mut b in std::mem::take(&mut self.balls) {
            b.body.prev = b.body.pose;
            if b.t < 0.0 {
                b.drop += 24.0 * DT;
                b.at.y -= b.drop * DT;
                let floor = self.soil.at(b.at) + b.r * 0.92;
                if b.at.y <= floor {
                    (b.at.y, b.t, b.cut) = (floor, 0.0, b.at);
                    out.ev.push(Ev::Thud(b.at - Vec3::Y * b.r, 2.5));
                    out.ev.push(Ev::Sound(Snd::Boom, b.at, 0.8));
                    out.ev.push(Ev::Dust(b.at - Vec3::Y * b.r, 4.0));
                }
                b.body.pose = Pose::from_parts(b.at, b.body.pose.rotation);
                self.balls.push(b);
                continue;
            }
            b.t += DT;
            self.bend(&mut b);
            let go = b.speed() * DT;
            b.at += b.dir * go;
            let low = self.soil.at(b.at);
            // non salta a ogni zolla, e da una scarpata cade
            b.at.y += (low + b.r * 0.92 - b.at.y).clamp(-9.0 * DT, 14.0 * DT);
            let turn = Quat::from_axis_angle(Vec3::Y.cross(b.dir), go / b.r);
            b.body.pose = Pose::from_parts(b.at, (turn * b.body.pose.rotation).normalize());
            self.grind(&mut b, out);
            self.rut(&mut b, false);
            let (nose, edge) = (b.at + b.dir * (b.r + 1.0), ARENA - 6.0);
            let edge = super::gloom::hold(nose, 0.0).distance(nose) > 0.5 || nose.x.abs().max(nose.z.abs()) > edge;
            // una parete a picco la ferma
            let cliff = self.soil.at(nose) - low > b.r * 1.5;
            if b.t < ROLL && !edge && !cliff {
                self.balls.push(b);
                continue;
            }
            self.rut(&mut b, true);
            self.boom(b.at, b.r * 2.7, 3.4, out);
            for (n, (to, prey)) in self.targets(b.at, (b.r + 1.5, 21.0), RAIN).into_iter().enumerate() {
                let d = flat(to - b.at).normalize_or(Vec3::X);
                self.hurl(b.at + d * b.r * 0.6 + Vec3::Y * 0.8, to, prey, false, 0.035 * n as f32, 3.4, 2.2);
            }
        }
    }
    /// Piega piano verso il nemico più vicino fra quelli che ha davanti: dove si è mirato conta più di chi c'è.
    fn bend(&mut self, b: &mut Ball) {
        let near = |f: &super::miracle::Foe| flat(f.at - b.at).length();
        let ahead = |f: &super::miracle::Foe| (b.r..NOSE).contains(&near(f)) && flat(f.at - b.at).normalize_or(Vec3::Y).dot(b.dir) > 0.35;
        let me = self.players[b.who].pos;
        let mine = flat(me - b.at);
        let safe = |f: &super::miracle::Foe| flat(f.at - me).length() > b.r + 6.0;
        let prey = self.foes().into_iter().filter(|f| ahead(f) && safe(f)).min_by(|x, y| near(x).total_cmp(&near(y)));
        // chi l'ha chiamata non lo insegue, e se ce l'ha davanti lo scansa
        let want = if mine.length() < b.r + 11.0 && mine.normalize_or(Vec3::Y).dot(b.dir) > 0.1 {
            -mine.normalize_or(-b.dir)
        } else if let Some(f) = prey {
            flat(f.at - b.at).normalize_or(b.dir)
        } else {
            return;
        };
        let a = b.dir.cross(want).y.atan2(b.dir.dot(want)).clamp(-PI, PI);
        b.dir = (Quat::from_rotation_y(a.clamp(-BEND * DT, BEND * DT)) * b.dir).normalize_or(b.dir);
    }
    /// Schiaccia chi ha sotto, apre ciò che ha davanti e se lo mangia.
    fn grind(&mut self, b: &mut Ball, out: &mut Out) {
        let (at, dir, r, now) = (b.at, b.dir, b.r, self.tick);
        b.seen.retain(|_, t| now.wrapping_sub(*t) < 40);
        let n = self.reap(
            &mut b.seen,
            MOST,
            |f| {
                let d = f.at - at;
                let side = (flat(d) - dir * flat(d).dot(dir)).normalize_or(Vec3::ZERO);
                if flat(d).length() < r * 0.95 + f.r && d.y < r + 1.0 && d.y > -r - 1.0 {
                    Some((CRUSH, dir * 5.0 + side * 5.0 + Vec3::Y * 2.5))
                } else {
                    None
                }
            },
            out,
        );
        let mut food = 0.10 * n as f32 + 1.8 * DT;
        for i in 0..self.players.len() {
            let d = flat(self.players[i].pos - at);
            if d.length() < r + 0.3 && self.players[i].hp > 0.0 && !b.seen.contains_key(&(u32::MAX - i as u32)) {
                // chi l'ha chiamata viene spinto via ammaccato: il proprio miracolo non uccide
                b.seen.insert(u32::MAX - i as u32, now);
                self.bruise(i, d.normalize_or(dir) * 9.0 + Vec3::Y * 5.0, 8.0, out);
            }
        }
        if now % 3 == 0 {
            let floor = at.y - r * 0.80;
            let (near, core) = (r * 1.02, r);
            let inside = move |p: Vec3| p.y > floor && p.distance_squared(at + dir * 0.4) < near * near;
            self.gouge(at, r + 1.0, inside, move |c| dir * 5.0 + flat(c - at).normalize_or(Vec3::X) * 1.5 + Vec3::Y * 2.5, out);
            self.absorb(out);
            let gone: Vec<u32> = self
                .chunks
                .iter()
                .filter(|c| c.body.pose.translation.distance(at) < core + 0.7)
                .map(|c| c.body.id)
                .collect();
            for id in gone.into_iter().take(24) {
                let Some(k) = self.chunk(id) else { continue };
                let g = self.remove_chunk(k).grid;
                food += g.count as f32 * g.size.powi(3);
            }
            self.scour(at - Vec3::Y * r * 0.8, r, dir, 5.0, |_| 2.4, out);
            self.cut_grass(self.soil.on(at), r * 0.9, dir, 3.0, |_| true, out);
            self.maul_throats(at, r, &GRIND, 4, out);
            self.blast_portals(at, r, &GRIND, out);
        }
        if now % 17 == 0 {
            out.ev.push(Ev::Sound(Snd::Crumble, at, 1.3));
        }
        if now % 29 == 0 {
            out.ev.push(Ev::Thud(at - Vec3::Y * r, 1.2));
            // la terra sobbalza: chi le sta attorno finisce gambe all'aria, e al giro dopo ce l'ha addosso
            self.reap(
                &mut BTreeMap::new(),
                MOST,
                |f| {
                    let d = flat(at + dir * 3.0 - f.at);
                    (d.length() < r + 4.5).then(|| (0.45, d.normalize_or(dir) * 2.5 + Vec3::Y * 4.5))
                },
                out,
            );
        }
        b.r = (r.powi(3) + food * 2.2).cbrt().min(SIZE.1);
        let step = ((b.r - SIZE.0) / (SIZE.1 - SIZE.0) * (STEPS - 1) as f32) as usize;
        if step > b.step {
            self.ids += 1;
            let (prev, pose) = (b.body.prev, b.body.pose);
            b.body = Body::new(self.ids, grids()[step].clone(), pose);
            (b.body.prev, b.step) = (prev, step);
        }
    }
    /// Il solco che lascia, a tratti.
    fn rut(&mut self, b: &mut Ball, last: bool) {
        let to = b.at;
        let d = flat(to - b.cut);
        let long = d.length();
        if long < if last { 1.0 } else { RUT } {
            return;
        }
        let (from, dir) = (b.cut, d / long);
        let (right, half) = (dir.cross(Vec3::Y), b.r * 0.55);
        self.gash(&mut b.scar, from + d * 0.5, long * 0.5 + b.r + 1.0, |p| {
            let q = vec3(p.x - from.x, 0.0, p.y - from.z);
            let (x, y) = (q.dot(right).abs(), q.dot(dir));
            if y < -0.8 || y > long + 0.8 {
                return (0.0, 0.0);
            }
            (((half + 0.5 - x) / 0.9).clamp(0.0, 1.0), ((x - half) / 0.5).clamp(0.0, 1.0) * ((half + 1.5 - x) / 0.8).clamp(0.0, 1.0))
        });
        b.cut = to;
    }
}
