//! Le Macerie trasformate: massi e pezzi di muro strappati lì attorno girano intorno a chi le ha chiamate e gli fanno da
//! scudo. A ogni clic ne parte uno dove si mira, e si spacca su ciò che colpisce. Chi resta alla fine parte da solo.
use super::flayed::flat;
use super::miracle::Foe;
use super::voxel::{Grid, hash3, mat};
use super::{Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{IVec3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Quanti massi, per quanti secondi, e quanto passa fra un lancio e l'altro.
pub const MANY: usize = 14;
pub const LAST: f32 = 10.0;
const PACE: f32 = 0.26;
/// Secondi che un masso ci mette a salire dalla terra al suo posto.
const RISE: f32 = 0.75;
/// Giri al secondo, in radianti.
const SPIN: f32 = 2.1;
/// Metri al secondo di un masso scagliato.
const FAST: f32 = 46.0;
/// Danno che un masso si prende al posto di chi gioca, prima di rompersi.
const TOUGH: f32 = 22.0;
/// Fin dove arriva chi gira: chi si avvicina le prende.
const REACH: f32 = 3.4;
/// Quanto pesa un masso che ha colpito: in pieno e attorno, e quanto è largo l'attorno.
const BLOW: (f32, f32, f32) = (4.0, 1.9, 2.7);
const SLAM: Shot = Shot { way: Way::Burst, radius: 0.7, wide: 1.1, power: 16.0, force: 12.0, pierce: 4.5, crack: 2.0, heat: 0.0 };

#[derive(Clone, Debug)]
pub enum Sign {
    /// Un masso esce da terra.
    Rise { at: Vec3, r: f32 },
    /// Parte: da dove e verso dove.
    Throw { at: Vec3, dir: Vec3, r: f32 },
    /// Si spacca su qualcosa.
    Hit { at: Vec3, dir: Vec3, r: f32 },
    /// Ha preso un colpo al posto di chi gioca.
    Block { at: Vec3, r: f32 },
}

pub struct Stone {
    from: Pose,
    /// Da quanto è partito da terra; sotto zero aspetta.
    pub t: f32,
    /// Dove sta nel giro, e su quale dei due giri.
    ang: f32,
    high: bool,
    pub r: f32,
    tough: f32,
    axis: Vec3,
    pub body: Body,
}
impl Stone {
    pub fn up(&self) -> bool {
        self.t > 0.0
    }
}
/// Un masso in volo.
pub struct Pelt {
    to: Vec3,
    pub prey: Option<u32>,
    vel: Vec3,
    t: f32,
    pub r: f32,
    axis: Vec3,
    pub body: Body,
}
pub struct Belt {
    pub who: usize,
    pub t: f32,
    turn: f32,
    cool: f32,
    /// Dove guarda chi le tiene, ma con calma: i massi si abbassano davanti e dietro, per non coprire la vista.
    face: f32,
    pub stones: Vec<Stone>,
}

/// Pezzi di muro, rocchi di colonna, lastre coi ferri e rocce spaccate, pronti prima che servano.
pub fn grids() -> &'static [Grid; 7] {
    static ALL: OnceLock<[Grid; 7]> = OnceLock::new();
    ALL.get_or_init(|| {
        let wall = |x, y, seed| super::prop::torn_wall(vec2(x, y), seed).stamp();
        [wall(0.78, 0.58, 3), rock(0.50, 1), slab(0.62, 2), wall(0.60, 0.66, 11), drum(0.34, 0.52, 3), rock(0.42, 4), slab(0.48, 5)]
    })
}
fn odd(i: i32, k: i32, s: u32) -> f32 {
    hash3(IVec3::new(i, k, 17), s) * 2.0 - 1.0
}
/// Roccia spaccata: poche facce piane e spigoli vivi.
fn rock(half: f32, k: i32) -> Grid {
    Grid::sculpt(Vec3::splat(-half * 1.5), Vec3::splat(half * 1.5), 0.06, |p| {
        let q = p / vec3(1.25, 0.8, 1.0);
        let mut d = -9.0f32;
        for i in 0..7 {
            // le facce guardano da ogni parte, storte quanto basta
            let (y, a) = (1.0 - (i as f32 + 0.5) / 3.5, i as f32 * 2.4);
            let n = (vec3((1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin()) + 0.35 * vec3(odd(i, k, 1), odd(i, k, 2), odd(i, k, 3))).normalize();
            d = d.max(q.dot(n) - half * (0.72 + 0.16 * odd(i, k, 4)));
        }
        (if d < 0.0 { mat::ROCK } else { 0 }, d)
    })
    .stamp()
}
/// Il bordo di una rottura: a denti, non liscio.
fn jag(p: Vec3, k: i32) -> f32 {
    let c = (p / 0.17).floor().as_ivec3();
    0.16 * hash3(c, k as u32)
}
/// Lastra di cemento spezzata, coi ferri che escono dai due capi.
fn slab(half: f32, k: i32) -> Grid {
    Grid::sculpt(vec3(-half * 1.5, -half, -0.2), vec3(half * 1.5, half, 0.2), 0.05, |p| {
        let tilt = 0.25 * odd(1, k, 1);
        let mut d = (p.z.abs() - 0.13).max(p.y.abs() - half * 0.68);
        d = d.max((p.x + tilt * p.y).abs() - half + jag(vec3(0.0, p.y, p.z), k));
        let mut m = mat::CONCRETE;
        for y in [-0.45, 0.0, 0.45] {
            let bar = (vec2(p.y - y * half, p.z).length() - 0.035).max(p.x.abs() - half * (1.25 + 0.2 * odd((y * 9.0) as i32, k, 2)));
            if bar < d {
                (d, m) = (bar, mat::IRON);
            }
        }
        (if d < 0.0 { m } else { 0 }, d)
    })
    .stamp()
}
/// Rocchio di colonna scanalata, rotto ai due capi.
fn drum(r: f32, half: f32, k: i32) -> Grid {
    Grid::sculpt(vec3(-r * 1.1, -half, -r * 1.1), vec3(r * 1.1, half, r * 1.1), 0.05, |p| {
        let a = p.z.atan2(p.x);
        let d = (vec2(p.x, p.z).length() - r * (0.92 + 0.08 * (a * 10.0).cos())).max((p.y + 0.3 * p.x).abs() - half * 0.82 + jag(vec3(p.x, 0.0, p.z), k));
        (if d < 0.0 { mat::STONE } else { 0 }, d)
    })
    .stamp()
}

impl World {
    /// Strappa ciò che c'è attorno e lo mette a girare. Dove non c'è niente i massi escono da terra.
    pub(super) fn raise_belt(&mut self, who: usize, out: &mut Out) {
        let me = self.players[who].pos;
        // dalle strutture vicine qualche pezzo vero
        let mut left = 3;
        for w in 0..self.props.len() {
            if left == 0 {
                break;
            }
            if let Some(p) = self.surface(w, me + Vec3::Y * 1.4, 6.5) {
                left -= 1;
                self.hit_prop(w, p, (me + Vec3::Y * 3.0 - p).normalize_or(Vec3::Y), &SLAM, out);
            }
        }
        self.absorb(out);
        let mut near: Vec<(f32, u32)> = self
            .chunks
            .iter()
            .filter(|k| {
                let size = k.body.grid.count as f32 * k.body.grid.size.powi(3);
                (0.03..0.9).contains(&size) && !k.leafy && super::matter::firm(k.main) && !matches!(super::matter::of(k.main).kind, super::matter::Break::Pulp)
            })
            .map(|k| (k.body.pose.translation.distance(me), k.body.id))
            .filter(|k| k.0 < 9.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut stones = vec![];
        for k in 0..MANY {
            let real = near.get(k).filter(|_| k < MANY / 2).and_then(|n| self.chunk(n.1)).map(|i| self.remove_chunk(i));
            let ang = k as f32 * 2.4;
            let (grid, from) = match real {
                Some(b) => (b.grid, b.pose),
                None => {
                    let at = self.soil.on(me + Quat::from_rotation_y(ang) * Vec3::X * (2.6 + 0.5 * (k % 3) as f32)) - Vec3::Y * 0.7;
                    (grids()[k % grids().len()].clone(), Pose::from_parts(at, Quat::from_rotation_y(ang * 1.7)))
                }
            };
            self.ids += 1;
            let r = (grid.count as f32 * grid.size.powi(3) * 0.24).cbrt().clamp(0.25, 0.8);
            let h = |s| hash3(IVec3::new(k as i32, 3, 5), s) * 2.0 - 1.0;
            let axis = vec3(h(1), h(2), h(3)).normalize_or(Vec3::Y) * (1.2 + 0.8 * h(4).abs());
            let body = Body::new(self.ids, grid, from);
            stones.push(Stone { from, t: -0.045 * k as f32, ang, high: k % 5 > 2, r, tough: TOUGH, axis, body });
        }
        // chi le richiama mentre ne ha ancora ricomincia con la cintura piena
        self.belts.retain(|b| b.who != who);
        self.players[who].halo.orbit = LAST;
        self.belts.push(Belt { who, t: 0.0, turn: 0.0, cool: RISE * 0.6, face: self.players[who].yaw, stones });
        out.ev.push(Ev::Sound(Snd::Crumble, me, 1.5));
        out.ev.push(Ev::Dust(me, 6.0));
        out.ev.push(Ev::Label("Click to hurl the rubble".into()));
    }
    /// Un colpo arrivato a chi gioca lo prende il masso più vicino a chi l'ha dato. Vero se ce n'era uno.
    pub(super) fn guarded(&mut self, who: usize, out: &mut Out) -> bool {
        let Some(k) = self.belts.iter().position(|b| b.who == who && b.stones.iter().any(|s| s.t > RISE * 0.6)) else { return false };
        let me = self.players[who].pos + Vec3::Y;
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            let b = &mut self.belts[k];
            let side = flat(-push).normalize_or(Vec3::X);
            let face = |s: &Stone| (s.body.pose.translation - me).normalize_or(Vec3::Y).dot(side);
            let Some(n) = (0..b.stones.len()).filter(|n| b.stones[*n].up()).max_by(|i, j| face(&b.stones[*i]).total_cmp(&face(&b.stones[*j]))) else { continue };
            let s = &mut b.stones[n];
            s.tough -= dmg;
            let (at, r) = (s.body.pose.translation, s.r);
            out.ev.push(Ev::Orbit(Sign::Block { at, r }));
            out.ev.push(Ev::Sound(Snd::Crumble, at, 0.7));
            if s.tough <= 0.0 {
                let s = b.stones.remove(n);
                self.crumb(s.body, side * -2.0, 3, out);
            }
        }
        true
    }
    pub(super) fn run_belts(&mut self, out: &mut Out) {
        for mut b in std::mem::take(&mut self.belts) {
            b.t += DT;
            b.cool -= DT;
            let p = &self.players[b.who];
            let (me, alive, grip) = (p.pos, p.hp > 0.0 && !p.drop, p.halo.grip);
            b.turn += SPIN * DT;
            let off = (p.yaw - b.face + PI).rem_euclid(TAU) - PI;
            b.face += off * 6.0 * DT;
            let many = [false, true].map(|h| b.stones.iter().filter(|s| s.high == h).count().max(1));
            let mut seat = [0; 2];
            for s in &mut b.stones {
                let was = s.t;
                s.t += DT;
                s.body.prev = s.body.pose;
                let n = &mut seat[s.high as usize];
                // quando ne parte uno gli altri si riaccostano piano
                let want = *n as f32 / many[s.high as usize] as f32 * TAU;
                *n += 1;
                let gap = (want - s.ang + PI).rem_euclid(TAU) - PI;
                s.ang += gap * 3.0 * DT;
                if s.t <= 0.0 {
                    continue;
                }
                if was <= 0.0 {
                    out.ev.push(Ev::Orbit(Sign::Rise { at: s.from.translation + Vec3::Y * 0.7, r: s.r }));
                }
                let a = if s.high { -b.turn * 0.8 - s.ang } else { b.turn + s.ang };
                // davanti e dietro passano bassi, ai lati alti
                let side = (a + b.face).cos().powi(2);
                let (r, low, lift) = if s.high { (2.35, 0.95, 1.55) } else { (2.95, 0.55, 0.55) };
                let goal = me + vec3(a.cos() * r, low + lift * side + 0.10 * (b.t * 2.3 + s.ang * 3.0).sin(), a.sin() * r);
                let u = (s.t / RISE).min(1.0);
                let u = u * u * (3.0 - 2.0 * u);
                let at = s.from.translation.lerp(goal, u) + Vec3::Y * 0.9 * (u * PI).sin();
                let turn = Quat::from_scaled_axis(s.axis * s.t) * s.from.rotation;
                s.body.pose = Pose::from_parts(at, turn.normalize());
                if was <= 0.0 {
                    s.body.prev = s.body.pose;
                }
            }
            // chi si avvicina le prende
            if self.tick % 14 == 0 && alive && b.stones.iter().any(|s| s.t > RISE) {
                self.reap(
                    &mut BTreeMap::new(),
                    6,
                    |f| {
                        let d = flat(f.at - me);
                        (d.length() < REACH + f.r && (f.at.y - me.y).abs() < 3.0).then(|| (0.45, d.normalize_or(Vec3::X) * 5.5 + Vec3::Y * 2.5))
                    },
                    out,
                );
            }
            let over = b.t > LAST || !alive;
            let ready = |s: &Stone| s.t > RISE * 0.6;
            if b.cool <= 0.0 && (grip || over) && b.stones.iter().any(ready) {
                b.cool = if over { 0.07 } else { PACE };
                let (to, prey) = if over { self.stray(me, b.stones.len()) } else { self.mark_stone(b.who) };
                let d = (to - me - Vec3::Y * 1.3).normalize_or(Vec3::NEG_Z);
                // parte quello che è già dalla parte giusta
                let fit = |s: &Stone| (s.body.pose.translation - me - Vec3::Y).normalize_or(Vec3::Y).dot(d);
                let n = (0..b.stones.len()).filter(|n| ready(&b.stones[*n])).max_by(|i, j| fit(&b.stones[*i]).total_cmp(&fit(&b.stones[*j]))).unwrap();
                let s = b.stones.remove(n);
                let at = s.body.pose.translation;
                let dir = (to - at).normalize_or(d);
                out.ev.push(Ev::Orbit(Sign::Throw { at, dir, r: s.r }));
                out.ev.push(Ev::Sound(Snd::Whoosh, at, 1.2));
                if !over {
                    self.players[b.who].halo.shove = 0.20;
                }
                self.pelted.push(Pelt { to, prey, vel: dir * FAST, t: 0.0, r: s.r, axis: dir.cross(Vec3::Y).normalize_or(Vec3::X) * -9.0, body: s.body });
            }
            let p = &mut self.players[b.who];
            if b.stones.is_empty() {
                p.halo.orbit = 0.0;
                continue;
            }
            p.halo.orbit = if over { 0.25 } else { LAST - b.t + 0.3 };
            self.belts.push(b);
        }
        self.run_pelted(out);
    }
    /// Dove batte il mirino: un nemico lì vicino attira il masso.
    fn mark_stone(&self, who: usize) -> (Vec3, Option<u32>) {
        let p = &self.players[who];
        let eye = p.pos + Vec3::Y * 1.62;
        let (o, d) = p.halo.ray.unwrap_or((eye, Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch) * Vec3::NEG_Z));
        let hit = self.sight(who, o, d).map_or(o + d * 60.0, |s| s.0);
        let far = (hit - o).dot(d) + 3.0;
        let near = |f: &Foe| {
            let l = (f.at - o).dot(d);
            let off = (f.at - o - d * l).length() - f.r;
            (l > 3.0 && l < far && off < 0.5 + 0.045 * l).then_some(off + 0.03 * l)
        };
        let best = self.foes().into_iter().filter_map(|f| Some((near(&f)?, f))).min_by(|a, b| a.0.total_cmp(&b.0));
        best.map_or((hit, None), |(_, f)| (f.at, Some(f.id)))
    }
    /// Alla fine ognuno si cerca un nemico; senza nemici cadono attorno.
    fn stray(&mut self, me: Vec3, n: usize) -> (Vec3, Option<u32>) {
        let taken: Vec<u32> = self.pelted.iter().filter_map(|f| f.prey).collect();
        let foe = self.foes().into_iter().filter(|f| !taken.contains(&f.id) && flat(f.at - me).length() < 30.0).min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)));
        foe.map_or_else(|| (self.soil.on(me + Quat::from_rotation_y(n as f32 * 2.4) * Vec3::X * (8.0 + n as f32 * 0.6)), None), |f| (f.at, Some(f.id)))
    }
    fn run_pelted(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.pelted) {
            s.t += DT;
            let at = s.body.pose.translation;
            if let Some(f) = s.prey.and_then(|id| self.foe(id)) {
                s.to = f.at;
            }
            // piega quanto basta per non mancarlo
            let want = (s.to - at).normalize_or(s.vel / FAST);
            if s.t < 1.2 && want.dot(s.vel) > 0.0 {
                s.vel = (s.vel / FAST).lerp(want, (12.0 * DT).min(1.0)).normalize_or(want) * FAST;
            } else {
                s.vel.y -= 16.0 * DT;
            }
            let dir = s.vel.normalize_or(Vec3::NEG_Y);
            let step = s.vel.length() * DT;
            let near = self.foes().into_iter().any(|f| {
                let l = (f.at - at).dot(dir).clamp(0.0, step);
                f.at.distance(at + dir * l) < f.r + s.r + 0.25
            });
            let (t, target, ..) = self.look(at, dir, step + s.r);
            let wall = !matches!(target, super::Target::Nothing);
            let soil = at.y + dir.y * step < self.soil.at(at + dir * step) + s.r * 0.4;
            s.body.prev = s.body.pose;
            if near || wall || soil || s.t > 3.0 {
                let hit = at + dir * if wall { t.min(step) } else { step * 0.5 };
                self.burst_stone(s, hit, dir, out);
                continue;
            }
            s.body.pose = Pose::from_parts(at + dir * step, (Quat::from_scaled_axis(s.axis * DT) * s.body.pose.rotation).normalize());
            self.pelted.push(s);
        }
    }
    /// Il masso si spacca: chi ha colpito in pieno se lo prende tutto, le schegge fanno il resto.
    fn burst_stone(&mut self, s: Pelt, at: Vec3, dir: Vec3, out: &mut Out) {
        out.ev.push(Ev::Orbit(Sign::Hit { at, dir, r: s.r }));
        out.ev.push(Ev::Sound(Snd::Crumble, at, 1.2));
        let (full, some, wide) = BLOW;
        self.reap(
            &mut BTreeMap::new(),
            8,
            |f| {
                let d = f.at - at;
                let l = (d.length() - f.r).max(0.0);
                let k = 1.0 - l / wide;
                (k > 0.0).then(|| (if l < s.r + 0.5 { full } else { some * k }, flat(dir).normalize_or(Vec3::X) * 7.0 + flat(d).normalize_or(Vec3::X) * 3.0 * k + Vec3::Y * (3.0 + 2.0 * k)))
            },
            out,
        );
        for w in self.props.touched(at, SLAM.crack) {
            self.hit_prop(w, at, dir, &SLAM, out);
        }
        self.maul_throats(at, wide, &SLAM, 3, out);
        self.blast_portals(at, wide, &SLAM, out);
        self.scour(at, wide, Vec3::Y, 5.0, |_| 1.8, out);
        let mut body = s.body;
        body.pose.translation = at - dir * s.r * 0.6;
        self.crumb(body, flat(dir) * 4.5 + Vec3::Y * 4.0, 6, out);
    }
    /// Apre un masso in `big` pezzi veri e schegge.
    fn crumb(&mut self, body: Body, vel: Vec3, big: usize, out: &mut Out) {
        let (mut g, pose) = (body.grid, body.pose);
        let cells: Vec<usize> = g.solid().collect();
        let side = (g.count as f32 * g.size.powi(3)).cbrt() * 0.55;
        let mut parts = g.shatter(&cells, side, |_| 0.25);
        parts.sort_by_key(|c| std::cmp::Reverse(c.len()));
        let mid = pose.transform_point(g.centroid());
        for (n, cells) in parts.into_iter().enumerate() {
            let c = cells.iter().map(|&i| g.center(g.cell_of(i))).sum::<Vec3>() / cells.len() as f32;
            let away = (pose.transform_point(c) - mid).normalize_or(Vec3::Y);
            if n < big && cells.len() > 30 {
                let h = |s| hash3(IVec3::new(n as i32, body.id as i32, 9), s);
                let piece = g.extract(&cells);
                self.spawn_chunk(piece, pose, vel * (0.5 + 0.8 * h(1)) + away * (3.0 + 3.0 * h(2)), (vec3(h(3), h(4), h(5)) - 0.5) * 22.0, 0);
            } else {
                let cells = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
                out.ev.push(Ev::Voxels { cells, size: g.size, dir: (vel + away * 2.0).normalize_or(Vec3::Y), force: 6.0 });
            }
        }
    }
}
