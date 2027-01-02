//! La Valanga: le Macerie trasformate. Ciò che hanno strappato si fonde in una palla sola, che rotola dove si è mirato,
//! schiaccia chi incontra, si mangia muri e macerie crescendo. Alla fine si crepa di luce, salta in aria e si schianta sul
//! mucchio più fitto: lì si spacca nei suoi pezzi veri, che volano attorno e schiacciano chi trovano.
use super::flayed::flat;
use super::soil::Scar;
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, Body, DT, Ev, Out, Shot, Snd, Way, World};
use bevy::math::{IVec3, Quat, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Raggio appena nata e al massimo, e in quanti stampi cresce.
pub const SIZE: (f32, f32) = (2.3, 4.6);
const STEPS: usize = 9;
/// Metri al secondo appena tocca terra e a pieno, e per quanto rotola.
const SPEED: (f32, f32) = (6.0, 10.5);
pub const ROLL: f32 = 4.6;
/// Radianti al secondo con cui piega verso chi ha davanti, e da quanto lontano lo sente.
const BEND: f32 = 2.2;
/// Gira attorno a dove si è mirato, e da lì non si allontana più di così: se no la fine succede dove non la vede nessuno.
pub const LEASH: f32 = 11.0;
const NOSE: f32 = 26.0;
const MOST: usize = 10;
const CRUSH: f32 = 3.2;
/// Le misure della palla crepata, quanto ci mette a creparsi, quanto sta in aria e quanto sale.
const HOT: [f32; 3] = [3.4, 4.0, 4.6];
pub const CROUCH: f32 = 0.6;
pub const FLY: f32 = 1.3;
const HIGH: f32 = 15.0;
/// Fin dove salta, e fin dove arriva la botta: volte il raggio.
const JUMP: f32 = 20.0;
const QUAKE: f32 = 2.9;
/// Pezzi grossi che vanno a cercarsi un nemico.
const RAIN: usize = 12;
const SMASH: Shot = Shot { way: Way::Burst, radius: 0.9, wide: 1.6, power: 18.0, force: 14.0, pierce: 5.0, crack: 2.4, heat: 0.0 };
const RUT: f32 = 5.0;
const GRIND: Shot = Shot { way: Way::Burst, radius: 0.6, wide: 1.3, power: 14.0, force: 11.0, pierce: 4.0, crack: 1.8, heat: 0.0 };

#[derive(Clone, Debug)]
pub enum Sign {
    /// Si crepa, e sta per saltare.
    Crack { at: Vec3, r: f32 },
    /// Lo schianto: il punto a terra.
    Break { at: Vec3, r: f32 },
    /// Un pezzo grosso che ricade, e quanto è grosso.
    Stone { at: Vec3, r: f32 },
}
/// L'ultimo salto.
#[derive(Clone, Copy)]
pub struct Hop {
    pub from: Vec3,
    pub to: Vec3,
    /// Sotto zero si sta crepando.
    pub t: f32,
    high: f32,
}

pub struct Ball {
    pub who: usize,
    /// Il centro.
    pub at: Vec3,
    pub dir: Vec3,
    /// Attorno a dove gira.
    pub home: Vec3,
    pub r: f32,
    /// Da quanto rotola; sotto zero sta ancora cadendo.
    pub t: f32,
    drop: f32,
    step: usize,
    pub hop: Option<Hop>,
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

/// La luce che teneva insieme i pezzi si spegne, e resta la pietra.
pub(super) fn cool(g: &mut Grid) {
    for c in g.cells.iter_mut().filter(|c| **c == mat::FIRE) {
        *c = mat::EARTH;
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
        // le nove che rotolano, poi le tre crepate
        (0..STEPS + HOT.len())
            .map(|s| {
                let hot = s >= STEPS;
                let r = if hot { HOT[s - STEPS] } else { SIZE.0 + (SIZE.1 - SIZE.0) * s as f32 / (STEPS - 1) as f32 };
                let grown = (r - SIZE.0) / (SIZE.1 - SIZE.0);
                let made = |k: i32| {
                    if h(k, 4) > 0.20 + 0.50 * grown {
                        return if h(k, 5) < 0.12 { mat::EARTH } else { mat::ROCK };
                    }
                    [mat::STONE, mat::CONCRETE, mat::ROCK, mat::CONCRETE, mat::WOOD, mat::STONE_B][(h(k, 6) * 6.0) as usize % 6]
                };
                let half = Vec3::splat(r * 1.32);
                Grid::sculpt_fine(-half, half, r * 0.075, 2, |p| {
                    let p = p / r;
                    let (n, l) = (p.normalize_or(Vec3::Y), p.length());
                    if l < 0.5 {
                        // dentro c'è la luce che la tiene insieme: si vede solo quando si spacca
                        return (if hot && l < 0.26 { mat::FIRE } else { mat::ROCK }, (l - 0.9) * r);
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
                    let mut best = (if gap > 0.02 { if hot && l > 0.84 { mat::FIRE } else { mat::EARTH } } else { made(k) }, d);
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
        // mai così vicino a chi l'ha chiamata da doverlo scansare di continuo
        let me = self.players[who].pos;
        let far = flat(at + dir * 5.0 - me);
        let home = me + far.normalize_or(dir) * far.length().max(21.0);
        self.balls.push(Ball { who, at, dir, home, r: SIZE.0, t: -1.0, drop: 0.0, step: 0, hop: None, cut: at, scar, seen: BTreeMap::new(), body });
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
            if b.hop.is_some() {
                if self.hop(&mut b, out) {
                    self.balls.push(b);
                }
                continue;
            }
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
            // sotto un tetto o in galleria sobbalza e basta
            let roofed = self.soil.roofed(b.at);
            let to = if roofed { self.soil.on(b.at) } else { self.landing_for(&b) };
            b.hop = Some(Hop { from: b.at, to, t: -CROUCH, high: if roofed { 0.8 } else { HIGH } });
            let k = HOT.iter().position(|h| *h >= b.r - 0.05).unwrap_or(HOT.len() - 1);
            self.ids += 1;
            b.body = Body::new(self.ids, grids()[STEPS + k].clone(), b.body.pose);
            b.r = HOT[k];
            out.ev.push(Ev::Ball(Sign::Crack { at: b.at, r: b.r }));
            self.balls.push(b);
        }
    }
    /// Dove conviene cadere: il mucchio più fitto a portata di salto, lontano da chi l'ha chiamata.
    fn landing_for(&self, b: &Ball) -> Vec3 {
        let wide = b.r * QUAKE * 0.7;
        let clear = |p: Vec3| {
            self.players.iter().all(|q| flat(q.pos - p).length() > b.r * QUAKE + 2.0)
                && flat(p - b.home).length() < LEASH + 6.0
                && p.x.abs().max(p.z.abs()) < ARENA - 10.0
                && super::gloom::hold(p, 0.0).distance(p) < 0.5
                && (self.soil.at(p) - self.soil.at(b.at)).abs() < 9.0
        };
        let foes: Vec<Vec3> = self.foes().iter().map(|f| f.at).filter(|p| flat(*p - b.at).length() < JUMP + wide).collect();
        let crowd = |p: Vec3| foes.iter().filter(|f| flat(**f - p).length() < wide).count();
        let best = foes.iter().copied().filter(|p| flat(*p - b.at).length() < JUMP && clear(*p)).max_by_key(|p| crowd(*p));
        let ahead = b.at + b.dir * 7.0;
        self.soil.on(best.unwrap_or(if clear(ahead) { ahead } else { b.at }))
    }
    /// Si crepa, salta, ricade. Falso quando si è schiantata.
    fn hop(&mut self, b: &mut Ball, out: &mut Out) -> bool {
        let Some(h) = &mut b.hop else { return false };
        h.t += DT;
        let Hop { from, to, t, high } = *h;
        let rest = b.body.pose.rotation;
        let axis = Vec3::Y.cross(b.dir);
        if t < 0.0 {
            // si accuccia e trema sempre più forte
            let u = 1.0 + t / CROUCH;
            let n = self.tick as f32;
            let shake = vec3((n * 2.9).sin(), (n * 3.7).sin() * 0.6, (n * 2.3).cos()) * 0.13 * u * u;
            b.at = from - Vec3::Y * b.r * 0.16 * u * u;
            b.body.pose = Pose::from_parts(b.at + shake, rest);
            return true;
        }
        let u = (t / FLY).min(1.0);
        let land = to + Vec3::Y * b.r * 0.55;
        // sale svelta, si ferma un attimo in cima e viene giù a piombo
        let w = if u < 0.5 { 1.0 - (1.0 - 2.0 * u).powi(2) } else { 1.0 - (2.0 * u - 1.0).powi(3) };
        b.at = from.lerp(land, u * u * (3.0 - 2.0 * u)) + Vec3::Y * high * w;
        let turn = Quat::from_axis_angle(axis, DT * (3.0 + 9.0 * u));
        b.body.pose = Pose::from_parts(b.at, (turn * rest).normalize());
        if u < 1.0 {
            return true;
        }
        self.break_up(b, to, out);
        false
    }
    /// Lo schianto: cratere, onda, e la palla che si apre nei suoi pezzi.
    fn break_up(&mut self, b: &mut Ball, at: Vec3, out: &mut Out) {
        let (r, mid) = (b.r, at + Vec3::Y * 0.8);
        let wide = r * QUAKE;
        out.ev.push(Ev::Ball(Sign::Break { at, r }));
        let inside = move |p: Vec3| p.distance(mid) < r * 1.35;
        self.gouge(mid, r * 1.5, inside, |c| flat(c - at).normalize_or(Vec3::X) * 8.0 + Vec3::Y * 6.0, out);
        for w in self.props.touched(mid, wide * 0.55) {
            let d = self.props[w].body.pose.translation - at;
            self.hit_prop(w, mid, flat(d).normalize_or(Vec3::NEG_Y), &SMASH, out);
        }
        self.reap(
            &mut BTreeMap::new(),
            40,
            |f| {
                let d = flat(f.at - at);
                let l = (d.length() - f.r).max(0.0);
                let k = 1.0 - l / wide;
                // sotto non resta niente, attorno la terra li butta per aria
                (k > 0.0 && f.at.y - at.y < 7.0).then(|| (if l < r * 1.5 { CRUSH * 1.5 } else { 2.6 * k + 0.5 }, d.normalize_or(Vec3::X) * (4.0 + 7.0 * k) + Vec3::Y * (5.0 + 5.0 * k)))
            },
            out,
        );
        for i in 0..self.players.len() {
            let d = flat(self.players[i].pos - at);
            if d.length() < r * 1.8 && self.players[i].hp > 0.0 {
                self.bruise(i, d.normalize_or(Vec3::X) * 10.0 + Vec3::Y * 6.0, 10.0, out);
            }
        }
        self.maul_throats(at, r * 1.6, &SMASH, 8, out);
        self.blast_portals(at, r * 1.6, &SMASH, out);
        self.scour(at, wide, Vec3::Y, 8.0, |_| 2.6, out);
        self.cut_grass(at, r * 1.8, Vec3::X, 4.0, |_| true, out);
        self.gust(at, 0.6, wide * 1.5, (11.0, 5.0));
        let mut scar = Scar { deep: 1.5, rim: 0.55, ..Default::default() };
        self.gash(&mut scar, at, r * 2.0 + 1.0, |p| {
            let q = p - vec2(at.x, at.z);
            let a = q.y.atan2(q.x);
            let l = q.length() * (1.0 + 0.07 * (a * 3.0 + 1.0).sin() + 0.04 * (a * 7.0).sin()) / r;
            let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
            (ease((1.35 - l) / 0.9), ease((l - 1.1) / 0.3) * ease((1.9 - l) / 0.5))
        });
        // i pezzi veri, dal più grosso
        let g = &mut b.body.grid;
        let pose = Pose::from_parts(at + Vec3::Y * r * 0.95, b.body.pose.rotation);
        let cells: Vec<usize> = g.solid().collect();
        let mut parts: Vec<_> = g.shatter(&cells, r * 0.85, |_| 0.35).into_iter().map(|c| (c.len(), c)).collect();
        parts.sort_by(|a, b| b.0.cmp(&a.0));
        let prey = self.targets(at, (r * 1.6, 24.0), RAIN);
        // mai addosso a chi gioca
        let near = |p: Vec3| self.players.iter().any(|q| flat(q.pos - p).length() < 5.0);
        let mut free: Vec<_> = prey.into_iter().filter(|p| !near(p.0)).collect();
        for (n, (size, cells)) in parts.into_iter().enumerate() {
            let c = cells.iter().map(|&i| g.center(g.cell_of(i))).sum::<Vec3>() / size as f32;
            let c = pose.transform_point(c);
            let away = flat(c - at).normalize_or(Quat::from_rotation_y(n as f32 * 2.4) * Vec3::X);
            if n < RAIN && !free.is_empty() {
                // ognuno va dalla parte in cui già stava
                let side = |p: Vec3| flat(p - at).normalize_or(Vec3::X).dot(away);
                let k = (0..free.len()).max_by(|i, j| side(free[*i].0).total_cmp(&side(free[*j].0))).unwrap();
                let (to, prey) = free.swap_remove(k);
                let piece = g.extract(&cells);
                self.heave(piece, pose, to, prey);
            } else if size > 40 && n < 44 {
                let h = |s| hash3(IVec3::new(n as i32, 5, 9), s);
                let vel = away * (6.0 + 8.0 * h(1)) + Vec3::Y * (5.0 + 8.0 * h(2));
                let mut piece = g.extract(&cells);
                cool(&mut piece);
                self.spawn_chunk(piece, pose, vel, (vec3(h(3), h(4), h(5)) - 0.5) * 14.0, 0);
            } else {
                let cells = cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])).collect();
                out.ev.push(Ev::Voxels { cells, size: g.size, dir: away + Vec3::Y, force: 9.0 });
            }
        }
    }
    /// Piega piano verso il nemico più vicino fra quelli che ha davanti: dove si è mirato conta più di chi c'è.
    fn bend(&mut self, b: &mut Ball) {
        let near = |f: &super::miracle::Foe| flat(f.at - b.at).length();
        let ahead = |f: &super::miracle::Foe| (b.r..NOSE).contains(&near(f)) && flat(f.at - b.at).normalize_or(Vec3::Y).dot(b.dir) > 0.35;
        let me = self.players[b.who].pos;
        let mine = flat(me - b.at);
        let safe = |f: &super::miracle::Foe| flat(f.at - me).length() > b.r + 6.0 && flat(f.at - b.home).length() < LEASH + 3.0;
        let back = flat(b.home - b.at);
        let prey = self.foes().into_iter().filter(|f| ahead(f) && safe(f)).min_by(|x, y| near(x).total_cmp(&near(y)));
        // chi l'ha chiamata non lo insegue, e se ce l'ha davanti lo scansa
        let want = if mine.length() < b.r + 11.0 && mine.normalize_or(Vec3::Y).dot(b.dir) > 0.1 {
            -mine.normalize_or(-b.dir)
        } else if back.length() > LEASH && back.normalize_or(b.dir).dot(b.dir) < 0.8 {
            back.normalize_or(b.dir)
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
