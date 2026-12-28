//! Ciò che sputano gli scorticati che sparano: denti, acido e muco. Il colpo si vede arrivare e si può schivare; acido e
//! muco lasciano a terra una pozza.
use super::flayed::flat;
use super::model::{self, add, cap, ell};
use super::skinned::{h, rough};
use super::tumor::{Ammo, Gun, Way};
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Out, Snd, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::sync::OnceLock;

const FALL: f32 = 13.0;
/// Danno del colpo in pieno: dente, acido, muco.
const HIT: [f32; 3] = [13.0, 6.0, 3.0];
/// Raggio e durata delle pozze.
pub const WIDE: f32 = 1.35;
const LAST: f32 = 5.0;
/// Quanto brucia una pozza d'acido a ogni morso, e ogni quanti passi morde.
const BURN: (f32, u32) = (2.2, 15);
/// Quanto resta addosso il muco, e quanto toglie al passo.
const STICK: f32 = 2.6;
pub const DRAG: f32 = 0.55;
/// Fra un colpo e l'altro di tutto il branco: mai una scarica che non si può schivare.
const TURN: f32 = 0.45;
/// Un colpo che non trova niente si perde.
const LIFE: f32 = 5.0;

pub struct Spit {
    pub ammo: Ammo,
    vel: Vec3,
    t: f32,
    spin: Vec3,
    pub body: Body,
}
pub struct Pool {
    pub ammo: Ammo,
    pub at: Vec3,
    t: f32,
    pub body: Body,
}

fn shot(ammo: Ammo) -> Grid {
    static ALL: [OnceLock<Grid>; 3] = [const { OnceLock::new() }; 3];
    ALL[ammo as usize]
        .get_or_init(|| {
            let f = move |p: Vec3| match ammo {
                // un molare con le radici
                Ammo::Tooth => {
                    let crown = ell(p, vec3(0.0, 0.0, -0.05), vec3(0.085, 0.08, 0.10));
                    let mut o = add((mat::AIR, 1.0), mat::BONE, crown);
                    for x in [-1.0, 1.0] {
                        o = add(o, mat::BONE, cap(p, vec3(x * 0.035, 0.0, 0.0), vec3(x * 0.075, 0.0, 0.19), 0.042, 0.014));
                    }
                    o
                }
                _ => {
                    let d = ell(p, Vec3::ZERO, vec3(0.13, 0.13, 0.16)) - 0.05 * rough(p * 13.0, 21);
                    let tail = cap(p, Vec3::ZERO, vec3(0.02, 0.03, 0.30), 0.09, 0.02);
                    add((mat::AIR, 1.0), ammo.mat(), model::blend(d, tail, 0.04))
                }
            };
            let mut g = Grid::sculpt_fine(Vec3::splat(-0.26), vec3(0.26, 0.26, 0.38), 0.032, 3, f);
            g.tidy();
            g
        })
        .clone()
}
/// Una pozza: larga appena nata, poi si ritira. `step` da 0 a 2.
fn puddle(ammo: Ammo, step: usize) -> Grid {
    static ALL: [OnceLock<Grid>; 6] = [const { OnceLock::new() }; 6];
    ALL[(ammo == Ammo::Mucus) as usize * 3 + step]
        .get_or_init(|| {
            let r = WIDE * [1.0, 0.80, 0.52][step];
            let f = move |p: Vec3| {
                let a = p.x.atan2(p.z);
                let edge = r * (0.84 + 0.10 * (a * 3.0 + 1.0).sin() + 0.06 * (a * 7.0).sin());
                let far = p.with_y(0.0).length();
                let high = 0.045 * (1.0 - (far / edge).powi(4)).max(-1.0) + 0.02 * rough(p * 6.0, 23);
                let mut d = (p.y - high).max(-p.y - 0.10);
                for k in 0..9 {
                    // bolle
                    let (b, s) = (k as f32 * 2.4, 0.045 + 0.05 * (h(k, 24) + 0.5));
                    let c = vec3(b.cos(), 0.0, b.sin()) * r * 0.75 * (h(k, 25) + 0.5) + Vec3::Y * 0.02;
                    d = model::blend(d, p.distance(c) - s, 0.03);
                }
                add((mat::AIR, 1.0), ammo.mat(), d)
            };
            let mut g = Grid::sculpt_fine(vec3(-r * 1.1, -0.12, -r * 1.1), vec3(r * 1.1, 0.16, r * 1.1), 0.06, 2, f);
            g.tidy();
            g
        })
        .clone()
}

impl World {
    /// Fa partire i colpi pronti e decide a chi tocca caricare il prossimo.
    pub(super) fn run_guns(&mut self, out: &mut Out) {
        self.hush -= DT;
        for i in 0..self.pack.len() {
            let f = &mut self.pack[i];
            if let Some((from, gun)) = f.shot.take() {
                self.spit(from, gun, out);
            }
            let f = &mut self.pack[i];
            if std::mem::take(&mut f.leak)
                && let Some(gun) = f.kind.gun
            {
                let at = f.pos;
                self.spill(gun.ammo, at, out);
            }
            let f = &self.pack[i];
            if self.hush > 0.0 || !(self.tick + f.id).is_multiple_of(6) || !f.primed() {
                continue;
            }
            let p = &self.players[self.nearest(f.pos)];
            let far = flat(p.pos - f.pos).length();
            let span = if f.kind.gun.unwrap().way == Way::Mortar { 9.0..38.0 } else { 6.0..28.0 };
            let there = p.hp > 0.0 && !p.drop && p.leap.is_none();
            if there && span.contains(&far) && self.sees(f.center() + Vec3::Y * 0.5, p.pos + Vec3::Y * 1.2) {
                self.pack[i].load(out);
                self.hush = TURN;
            }
        }
    }

    fn spit(&mut self, from: Vec3, gun: Gun, out: &mut Out) {
        let p = &self.players[self.nearest(from)];
        let to = p.pos + Vec3::Y * if gun.way == Way::Mortar { 0.1 } else { 1.0 };
        let far = flat(to - from).length();
        let air = match gun.way {
            Way::Gullet => far / 21.0,
            Way::Sling => (far / 15.0).max(0.4),
            Way::Mortar => 1.15 + far * 0.03,
        };
        // indovina la corsa solo in parte, e mai allo stesso modo: chi cambia passo la evita
        let to = to + flat(p.vel) * air * (0.25 + 0.45 * self.rng.f()) + vec3(self.rng.s(), 0.0, self.rng.s()) * 0.02 * far;
        let vel = (to - from) / air + Vec3::Y * 0.5 * FALL * air;
        self.ids += 1;
        let face = Quat::from_rotation_arc(Vec3::NEG_Z, vel.normalize_or(Vec3::NEG_Z));
        let body = Body::new(self.ids, shot(gun.ammo), Pose::from_parts(from, face));
        let spin = vec3(9.0 + 5.0 * self.rng.f(), 0.0, 0.0);
        out.ev.push(Ev::Sound(if gun.way == Way::Sling { Snd::Whoosh } else { Snd::Splat }, from, 0.9));
        let cells = (0..7).map(|_| (from + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.08, gun.ammo.mat())).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.03, dir: vel.normalize_or(Vec3::Y), force: 2.5 });
        self.spits.push(Spit { ammo: gun.ammo, vel, t: 0.0, spin, body });
    }

    pub(super) fn run_spits(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.spits) {
            let was = s.body.pose.translation;
            s.body.prev = s.body.pose;
            s.t += DT;
            s.vel.y -= FALL * DT;
            let now = was + s.vel * DT;
            let turn = if s.ammo == Ammo::Tooth {
                s.body.pose.rotation * Quat::from_rotation_x(s.spin.x * DT)
            } else {
                Quat::from_rotation_arc(Vec3::NEG_Z, s.vel.normalize_or(Vec3::NEG_Z))
            };
            s.body.pose = Pose::from_parts(now, turn);
            // chi gioca è un cilindro: il punto più vicino della strada fatta in questo passo
            let struck = (0..self.players.len()).find(|i| {
                let p = &self.players[*i];
                let d = now - was;
                let t = (flat(p.pos - was).dot(flat(d)) / flat(d).length_squared().max(1e-6)).clamp(0.0, 1.0);
                let q = was + d * t;
                p.hp > 0.0 && !p.drop && flat(q - p.pos).length() < 0.50 && (-0.1..2.0).contains(&(q.y - p.pos.y))
            });
            let dir = s.vel.normalize_or(Vec3::NEG_Y);
            if let Some(i) = struck {
                self.burst(s.ammo, now, dir, out);
                let mut hit = Out::default();
                hit.hurt.push((flat(dir) * if s.ammo == Ammo::Tooth { 1.4 } else { 0.4 }, HIT[s.ammo as usize]));
                self.wound(i, &mut hit);
                out.ev.append(&mut hit.ev);
                if s.ammo == Ammo::Mucus {
                    self.players[i].mire = 1.0;
                }
                if s.ammo != Ammo::Tooth {
                    let at = self.players[i].pos;
                    self.spill(s.ammo, at, out);
                }
            } else if now.y < self.soil.at(now) || self.props.blocks(was, dir, (now - was).length() + 0.1) {
                self.burst(s.ammo, was, dir, out);
                if s.ammo != Ammo::Tooth && was.y - self.soil.at(was) < 0.8 {
                    self.spill(s.ammo, was, out);
                }
            } else if s.t < LIFE {
                self.spits.push(s);
            }
        }
        for mut p in std::mem::take(&mut self.pools) {
            let step = |t: f32| if t < LAST * 0.55 { 0 } else if t < LAST * 0.82 { 1 } else { 2 };
            let was = step(p.t);
            p.t += DT;
            p.body.prev = p.body.pose;
            if step(p.t) != was {
                self.ids += 1;
                p.body = Body::new(self.ids, puddle(p.ammo, step(p.t)), p.body.pose);
            }
            let wide = WIDE * [1.0, 0.80, 0.52][step(p.t)];
            for i in 0..self.players.len() {
                let q = &self.players[i];
                let d = q.pos - p.at;
                if q.hp <= 0.0 || q.drop || !q.grounded || flat(d).length() > wide || d.y.abs() > 0.7 {
                    continue;
                }
                match p.ammo {
                    Ammo::Mucus => self.players[i].mire = self.players[i].mire.max(0.85),
                    _ if self.tick.is_multiple_of(BURN.1) => {
                        let mut hit = Out::default();
                        hit.hurt.push((Vec3::ZERO, BURN.0));
                        self.wound(i, &mut hit);
                        out.ev.append(&mut hit.ev);
                    }
                    _ => {}
                }
            }
            if p.t < LAST {
                self.pools.push(p);
            }
        }
        for p in &mut self.players {
            p.mire = (p.mire - DT / STICK).max(0.0);
        }
    }

    /// Il colpo si spiaccica: schizzi della sua materia.
    fn burst(&mut self, ammo: Ammo, at: Vec3, dir: Vec3, out: &mut Out) {
        let n = if ammo == Ammo::Tooth { 9 } else { 22 };
        let cells = (0..n).map(|_| (at + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.14, ammo.mat())).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.035, dir: (Vec3::Y - dir * 0.6).normalize(), force: 3.0 });
        out.ev.push(Ev::Sound(if ammo == Ammo::Tooth { Snd::Crack } else { Snd::Splat }, at, 0.8));
    }

    /// Una pozza per terra. Due vicine sono la stessa, più fresca.
    pub(super) fn spill(&mut self, ammo: Ammo, at: Vec3, out: &mut Out) {
        if ammo == Ammo::Tooth {
            return;
        }
        let at = self.soil.on(at);
        self.pools.retain(|p| p.ammo != ammo || p.at.distance(at) > WIDE * 0.7);
        self.ids += 1;
        let lie = Quat::from_rotation_arc(Vec3::Y, self.soil.normal(at)) * Quat::from_rotation_y(self.rng.f() * 6.0);
        self.pools.push(Pool { ammo, at, t: 0.0, body: Body::new(self.ids, puddle(ammo, 0), Pose::from_parts(at, lie)) });
        out.ev.push(Ev::Sound(Snd::Splat, at, 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::super::flayed::{Act, Bit};
    use super::super::{BURST, Input, Mode, breed, mind::Mind};
    use super::*;

    fn stage(way: Way, ammo: Ammo, far: f32) -> World {
        let mut w = World::new(1);
        w.clear();
        let kind = breed::sprout(5 + way as u32 * 3 + ammo as u32, way as usize, true, Some((way, ammo)));
        w.breeds = vec![std::array::from_fn(|_| kind.clone())];
        w.players[0].pos = Vec3::ZERO;
        w.spawn_flayed(vec3(0.0, 0.0, -far), std::f32::consts::PI, Mode::Fight);
        w.pack[0].mind = Mind::awake();
        w
    }

    /// Ogni organo con ogni umore: parte, arriva addosso a chi sta fermo, e chi corre di lato lo schiva quasi sempre.
    #[test]
    fn sputo_colpisce_chi_sta_fermo() {
        std::thread::scope(|s| {
            for (way, ammo) in Way::ALL.iter().flat_map(|w| Ammo::ALL.map(|a| (*w, a))) {
                s.spawn(move || {
                    let tried = |run: bool| {
                        let mut w = stage(way, ammo, 18.0);
                        let (mut shots, mut hits, mut mired) = (0, 0, 0.0f32);
                        for _ in 0..1500 {
                            let was = w.spits.len();
                            let hp = w.players[0].hp;
                            let go = Input { mv: bevy::math::Vec2::X * run as i32 as f32, ..Default::default() };
                            w.pack[0].pos.z = w.pack[0].pos.z.min(-12.0);
                            w.step(&[go]);
                            shots += (w.spits.len() > was) as i32;
                            hits += (w.players[0].hp < hp - 2.5) as i32;
                            mired = mired.max(w.players[0].mire);
                            w.players[0].hp = 100.0;
                        }
                        (shots, hits, mired)
                    };
                    let (still, moving) = (tried(false), tried(true));
                    println!("SPUTO {way:?} {ammo:?}: fermo {still:?}, di corsa {moving:?}");
                    assert!(still.0 >= 3 && still.1 * 10 >= still.0 * 6, "{way:?} {ammo:?} non colpisce chi sta fermo: {still:?}");
                    assert!(moving.1 * 10 <= moving.0 * 4, "{way:?} {ammo:?} non si schiva: {moving:?}");
                    assert!((still.2 > 0.8) == (ammo == Ammo::Mucus));
                });
            }
        });
    }

    /// Strappato l'organo non spara più, ma viene avanti e morde come gli altri.
    #[test]
    fn sputo_senza_organo_carica() {
        for way in Way::ALL {
            let mut w = stage(way, Ammo::Acid, 18.0);
            let mut out = Out::default();
            let mut rng = super::super::Rng::new(3);
            let mut shots = 0;
            while w.pack[0].part(Bit::Jaw).is_some() && shots < 40 {
                // da davanti, mirando all'organo con un po' di errore
                let b = w.pack[0].part(Bit::Jaw).unwrap();
                let n = b.grid.count as f32;
                let to = b.grid.solid().map(|i| b.pose.transform_point(b.grid.center(b.grid.cell_of(i)))).sum::<Vec3>() / n;
                // la sacca del mortaio sta dietro: da davanti si vede solo la bocca del camino
                let g = w.pack[0].kind.gun.unwrap();
                let body = w.pack[0].part(Bit::Body).unwrap().pose;
                let to = if way == Way::Mortar { body.transform_point(g.at.lerp(g.muzzle, 0.75)) } else { to };
                let eye = w.players[0].pos + Vec3::Y * 1.6;
                let d = (to + vec3(rng.s(), rng.s(), 0.0) * 0.08 - eye).normalize();
                if let Some((t, bit, ..)) = w.pack[0].raycast(eye, d, 40.0) {
                    w.pack[0].damage(bit, eye + d * t, d, &BURST, &mut rng, &mut out);
                }
                shots += 1;
            }
            println!("ORGANO {way:?}: strappato con {shots} colpi, riserva {:.2}", w.pack[0].pool);
            assert!(w.pack[0].alive && w.pack[0].part(Bit::Jaw).is_none(), "{way:?}: {shots}");
            w.step(&[Default::default()]);
            assert_eq!(w.pools.len(), 1, "la sacca bucata lascia la sua pozza");
            let mut close = f32::MAX;
            for _ in 0..600 {
                w.step(&[Default::default()]);
                w.players[0].hp = 100.0;
                close = close.min(flat(w.pack[0].pos - w.players[0].pos).length());
                assert!(!matches!(w.pack[0].act, Act::Spit(_)) && w.spits.is_empty());
            }
            assert!(close < 2.5, "{way:?}: non arriva, {close}");
        }
    }

    /// Il muco rallenta, poi passa; un colpo d'ala lo strappa subito.
    #[test]
    fn sputo_muco_rallenta() {
        let run = |mire: f32, wing: bool| {
            let mut w = World::new(1);
            w.clear();
            w.players[0].mire = mire;
            let from = w.players[0].pos;
            let mut out = 0.0;
            for t in 0..60 {
                let go = Input { mv: bevy::math::Vec2::Y, dash: wing && t == 2, ..Default::default() };
                w.step(&[go]);
                out = w.players[0].mire;
            }
            (flat(w.players[0].pos - from).length(), out)
        };
        let (free, stuck, wing) = (run(0.0, false), run(1.0, false), run(1.0, true));
        println!("MUCO: libero {free:?}, impastato {stuck:?}, con l'ala {wing:?}");
        assert!(stuck.0 < free.0 * 0.75 && stuck.0 > free.0 * 0.35 && wing.1 == 0.0);
    }

    /// Le pozze si asciugano, non si ammucchiano, e un branco di tiratori non scarica tutto insieme.
    #[test]
    fn sputo_a_turno() {
        let mut w = stage(Way::Gullet, Ammo::Acid, 16.0);
        for k in 0..9 {
            w.spawn_flayed(vec3(k as f32 * 2.2 - 9.0, 0.0, -18.0), std::f32::consts::PI, Mode::Fight);
        }
        w.pack.iter_mut().for_each(|f| f.mind = Mind::awake());
        let (mut most, mut pools, mut shots, mut was) = (0, 0, 0, 0);
        for _ in 0..900 {
            w.pack.iter_mut().for_each(|f| f.pos.z = f.pos.z.min(-12.0));
            w.step(&[Default::default()]);
            w.players[0].hp = 100.0;
            shots += w.spits.len().saturating_sub(was);
            was = w.spits.len();
            most = most.max(was);
            pools = pools.max(w.pools.len());
        }
        println!("BRANCO: {shots} colpi in 15 s, al massimo {most} in aria e {pools} pozze");
        assert!(shots > 12 && most <= 4 && pools <= 6);
        w.pack.clear();
        (0..400).for_each(|_| w.step(&[Default::default()]));
        assert!(w.pools.is_empty() && w.spits.is_empty());
    }
}
