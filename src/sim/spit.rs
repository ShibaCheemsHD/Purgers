//! Ciò che sputano gli scorticati che sparano: denti, acido e muco. Il colpo si vede arrivare e si può schivare; acido e
//! muco lasciano a terra una pozza.
use super::flayed::flat;
use super::model::{self, add, cap, ell};
use super::skinned::{h, rough};
use super::tumor::{Ammo, Fire, Gun};
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Out, Snd, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::sync::OnceLock;

const FALL: f32 = 13.0;
/// Danno di un colpo in pieno, per tipo di tiro: dardo, uno della raffica, mortaio, uno del grappolo, uno del ventaglio,
/// palla. Acido e muco fanno meno male subito e il resto dopo.
const HIT: [f32; 6] = [15.0, 4.0, 22.0, 9.0, 6.0, 14.0];
const MILD: [f32; 3] = [1.0, 0.5, 0.25];
/// Fin dove arriva lo schianto di mortaio e grappolo.
pub const SPLASH: [f32; 2] = [2.5, 1.25];
/// Raggio delle pozze, piccole, medie e del mortaio, e quanto durano.
pub const WIDE: [f32; 3] = [0.80, 1.35, 2.30];
const LAST: f32 = 5.0;
/// Quanto brucia una pozza d'acido a ogni morso, e ogni quanti passi morde.
const BURN: (f32, u32) = (2.2, 15);
/// Quanto resta addosso il muco, e quanto toglie al passo.
const STICK: f32 = 2.6;
pub const DRAG: f32 = 0.55;
/// Fra un colpo e l'altro di tutto il branco: mai una scarica che non si può schivare.
const TURN: f32 = 0.8;
/// Un colpo che non trova niente si perde.
const LIFE: f32 = 6.0;
/// Rimbalzi della palla prima di spiaccicarsi.
const HOPS: u8 = 4;

pub struct Spit {
    pub ammo: Ammo,
    pub fire: Fire,
    vel: Vec3,
    fall: f32,
    t: f32,
    /// Rimbalzi fatti.
    hops: u8,
    /// Dove cade, quando ci arriva, e i due cerchi a terra: quello fermo dice fin dove prende, l'altro si stringe.
    mark: Option<(Vec3, f32, [Body; 2])>,
    pub body: Body,
}
impl Spit {
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.mark.iter().flat_map(|m| &m.2).chain([&self.body])
    }
}
pub struct Pool {
    pub ammo: Ammo,
    pub at: Vec3,
    size: usize,
    t: f32,
    pub body: Body,
}

/// Il colpo in volo: ogni tiro ha la sua forma.
fn shot(ammo: Ammo, fire: Fire) -> Grid {
    static ALL: [OnceLock<Grid>; 18] = [const { OnceLock::new() }; 18];
    ALL[ammo as usize * 6 + fire as usize]
        .get_or_init(|| {
            let s = [0.85, 0.62, 1.75, 0.85, 0.70, 1.55][fire as usize];
            // il dardo è lungo e a punta
            let long = if fire == Fire::Dart { 2.1 } else { 1.0 };
            let f = move |p: Vec3| {
                let p = p / vec3(s, s, s * long);
                let (m, d) = match ammo {
                    Ammo::Tooth if fire == Fire::Dart => {
                        // una zanna, punta avanti
                        add((mat::AIR, 1.0), mat::BONE, cap(p, vec3(0.0, 0.0, 0.16), vec3(0.0, 0.02, -0.20), 0.075, 0.012))
                    }
                    Ammo::Tooth => {
                        // un molare con le radici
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
                (m, d * s)
            };
            let k = vec3(s, s, s * long);
            let mut g = Grid::sculpt_fine(vec3(-0.26, -0.26, -0.26) * k, vec3(0.26, 0.26, 0.38) * k, 0.032, 3, f);
            g.tidy();
            g
        })
        .clone()
}
/// Una pozza: larga appena nata, poi si ritira. `step` da 0 a 2.
fn puddle(ammo: Ammo, size: usize, step: usize) -> Grid {
    static ALL: [OnceLock<Grid>; 18] = [const { OnceLock::new() }; 18];
    ALL[(ammo == Ammo::Mucus) as usize * 9 + size * 3 + step]
        .get_or_init(|| {
            let r = WIDE[size] * SHRINK[step];
            let f = move |p: Vec3| {
                let a = p.x.atan2(p.z);
                let edge = r * (0.84 + 0.10 * (a * 3.0 + 1.0).sin() + 0.06 * (a * 7.0).sin());
                let far = p.with_y(0.0).length();
                let high = 0.045 * (1.0 - (far / edge).powi(4)).max(-1.0) + 0.02 * rough(p * 6.0, 23);
                // finisce al bordo anche sotto terra: senza, restava una lastra quadrata larga quanto il foglio, sepolta di quattro
                // dita, e veniva fuori appena la Mano scavava lì accanto
                let mut d = (p.y - high).max(-p.y - 0.10).max((far - edge) * 0.8);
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
/// Ogni colpo, pozza e cerchio che può comparire. Scolpiti al primo sputo fermavano il gioco fino a un decimo di secondo: li chiede
/// il caricamento, che ne fa anche le superfici.
pub fn grids() -> Vec<Grid> {
    use super::tumor::Ammo::*;
    let fires = [Fire::Dart, Fire::Volley, Fire::Shell, Fire::Cluster, Fire::Fan, Fire::Skip];
    let mut all: Vec<Box<dyn Fn() -> Grid + Send + Sync>> = vec![];
    for ammo in [Tooth, Acid, Mucus] {
        all.extend(fires.map(|f| Box::new(move || shot(ammo, f)) as Box<dyn Fn() -> Grid + Send + Sync>));
        if ammo != Tooth {
            all.extend((0..9).map(|k| Box::new(move || puddle(ammo, k / 3, k % 3)) as Box<dyn Fn() -> Grid + Send + Sync>));
        }
    }
    all.extend((0..4).map(|k| Box::new(move || hoop(k / 2, k % 2 == 1)) as Box<dyn Fn() -> Grid + Send + Sync>));
    std::thread::scope(|s| {
        let jobs: Vec<_> = all.chunks(10).map(|c| s.spawn(move || c.iter().map(|f| f()).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}
const SHRINK: [f32; 3] = [1.0, 0.80, 0.52];
/// Il cerchio a terra: archi staccati di sangue acceso, uguali per ogni umore, così dicono sempre la stessa cosa.
fn hoop(kind: usize, inner: bool) -> Grid {
    static ALL: [OnceLock<Grid>; 4] = [const { OnceLock::new() }; 4];
    ALL[kind * 2 + inner as usize]
        .get_or_init(|| {
            let r = SPLASH[kind];
            let f = move |p: Vec3| {
                let a = p.x.atan2(p.z);
                let gap = if inner { 0.0 } else { ((a * 4.0).cos() - 0.80).max(0.0) * 0.6 };
                let thick = if inner { 0.030 } else { 0.055 };
                let d = (p.with_y(0.0).length() - r + 0.08).hypot(p.y * 0.8) - thick + gap;
                add((mat::AIR, 1.0), mat::BLISTER, d)
            };
            let w = r + 0.06;
            // niente `tidy`: gli archi sono staccati, e ne lascerebbe uno solo
            Grid::sculpt_fine(vec3(-w, -0.10, -w), vec3(w, 0.10, w), 0.06, 2, f)
        })
        .clone()
}

impl World {
    /// Fa partire i colpi pronti e decide a chi tocca caricare il prossimo.
    pub(super) fn run_guns(&mut self, out: &mut Out) {
        self.hush -= DT * if self.players.iter().any(|p| p.strain.easing()) { 0.5 } else { 1.0 };
        for i in 0..self.pack.len() {
            let f = &mut self.pack[i];
            if let Some((from, gun, k)) = f.shot.take() {
                self.spit(from, gun, k, out);
            }
            let f = &mut self.pack[i];
            if std::mem::take(&mut f.leak)
                && let Some(gun) = f.kind.gun
            {
                let at = f.pos;
                self.spill(gun.ammo, at, 1, out);
            }
            let f = &self.pack[i];
            if self.hush > 0.0 || !(self.tick + f.id).is_multiple_of(6) || !f.primed() {
                continue;
            }
            let p = &self.players[self.nearest(f.pos)];
            let far = flat(p.pos - f.pos).length();
            let fire = f.kind.gun.unwrap().fire;
            let there = p.hp > 0.0 && !p.drop && p.leap.is_none();
            // sotto una volta il mortaio prenderebbe il soffitto
            let sky = fire.way() != super::tumor::Way::Mortar || !self.soil.roofed(f.pos) && !self.soil.roofed(p.pos);
            if there && sky && fire.span().contains(&far) && self.sees(f.center() + Vec3::Y * 0.5, p.pos + Vec3::Y * 1.2) {
                self.pack[i].load(out);
                self.hush = TURN + if fire.salvo() > 1 || fire == Fire::Cluster { 0.6 } else { 0.0 };
            }
        }
    }

    /// Il colpo numero `k` di una scarica.
    fn spit(&mut self, from: Vec3, gun: Gun, k: u8, out: &mut Out) {
        let p = &self.players[self.nearest(from)];
        let (pos, run) = (p.pos, flat(p.vel));
        let to = pos + Vec3::Y * if gun.fire.way() == super::tumor::Way::Mortar { 0.0 } else { 1.0 };
        let far = flat(to - from).length();
        let fall = match gun.fire {
            Fire::Dart => 3.0,
            Fire::Volley => 6.0,
            _ => FALL,
        };
        let air = match gun.fire {
            Fire::Dart => far / 42.0,
            Fire::Volley => far / 27.0,
            Fire::Shell => 2.0 + far * 0.03,
            Fire::Cluster => 1.9 + far * 0.03,
            Fire::Fan => (far / 17.0).max(0.25),
            Fire::Skip => far / 14.0,
        };
        // indovina la corsa solo in parte, e mai allo stesso modo: chi cambia passo la evita
        let to = to + run * air * (0.25 + 0.45 * self.rng.f()) + vec3(self.rng.s(), 0.0, self.rng.s()) * 0.02 * far;
        let ahead = flat(to - from).normalize_or(Vec3::NEG_Z);
        let side = vec3(-ahead.z, 0.0, ahead.x);
        let aim = |to: Vec3, air: f32| (to - from) / air + Vec3::Y * 0.5 * fall * air;
        out.ev.push(Ev::Sound(if gun.fire.way() == super::tumor::Way::Sling { Snd::Whoosh } else { Snd::Splat }, from, 0.9));
        let puff = aim(to, air).normalize_or(Vec3::Y);
        let cells = (0..7).map(|_| (from + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.08, gun.ammo.mat())).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.03, dir: puff, force: 2.5 });
        match gun.fire {
            Fire::Dart => self.throw(gun.ammo, gun.fire, from, aim(to, air), fall, None),
            Fire::Volley => {
                // i primi dov'è adesso, gli ultimi dove sarà se non cambia passo
                let turn = if run.dot(side) < 0.0 { -1.0 } else { 1.0 };
                let off = side * turn * (k as f32 - 1.5) * 0.40 + run * air * 0.22 * k as f32;
                self.throw(gun.ammo, gun.fire, from, aim(pos + Vec3::Y + off, air), fall, None);
            }
            Fire::Shell => {
                let to = self.soil.on(to);
                self.throw(gun.ammo, gun.fire, from, aim(to, air), fall, Some((to, air, 0)));
            }
            Fire::Cluster => self.throw(gun.ammo, gun.fire, from, aim(self.soil.on(to), air), fall, None),
            Fire::Fan => {
                for k in -2i32..=2 {
                    let turn = Quat::from_rotation_y(k as f32 * 0.17);
                    self.throw(gun.ammo, gun.fire, from, turn * aim(to, air), fall, None);
                }
            }
            Fire::Skip => {
                // tocca terra presto, poi salta
                let first = self.soil.on(from + ahead * far * 0.35);
                self.throw(gun.ammo, gun.fire, from, aim(first, air * 0.35), fall, None);
            }
        }
    }

    /// Mette in aria un colpo. `land`: dove cade, fra quanto, e di che misura è il cerchio.
    fn throw(&mut self, ammo: Ammo, fire: Fire, from: Vec3, vel: Vec3, fall: f32, land: Option<(Vec3, f32, usize)>) {
        let mark = land.map(|(at, air, kind)| {
            let lie = Quat::from_rotation_arc(Vec3::Y, self.soil.normal(at));
            let at = at + Vec3::Y * 0.09; // sopra le pozze
            let two = [false, true].map(|inner| {
                self.ids += 1;
                Body::new(self.ids, hoop(kind, inner), Pose::from_parts(at, lie))
            });
            (at, air, two)
        });
        self.ids += 1;
        let face = Quat::from_rotation_arc(Vec3::NEG_Z, vel.normalize_or(Vec3::NEG_Z));
        let body = Body::new(self.ids, shot(ammo, fire), Pose::from_parts(from, face));
        self.spits.push(Spit { ammo, fire, vel, fall, t: 0.0, hops: 0, mark, body });
    }

    pub(super) fn run_spits(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.spits) {
            let was = s.body.pose.translation;
            s.body.prev = s.body.pose;
            s.t += DT;
            s.vel.y -= s.fall * DT;
            let now = was + s.vel * DT;
            let turn = if s.ammo == Ammo::Tooth && s.fire != Fire::Dart || s.fire == Fire::Skip {
                s.body.pose.rotation * Quat::from_rotation_x(-11.0 * DT)
            } else {
                Quat::from_rotation_arc(Vec3::NEG_Z, s.vel.normalize_or(Vec3::NEG_Z))
            };
            s.body.pose = Pose::from_parts(now, turn);
            if let Some((_, air, two)) = &mut s.mark {
                // il cerchio di dentro si chiude quando il colpo tocca terra
                let k = (1.0 - s.t / *air).clamp(0.06, 1.0);
                let at = two[1].pose.translation;
                two[1].lens = Some((k, at * (1.0 - k)));
            }
            // una scia di gocce, per vedere da dove arriva
            if (self.tick + s.body.id).is_multiple_of(3) {
                let cells = vec![(was + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.05, s.ammo.mat())];
                out.ev.push(Ev::Voxels { cells, size: 0.028, dir: Vec3::Y, force: 0.4 });
            }
            // in cima il grappolo si apre
            if s.fire == Fire::Cluster && s.mark.is_none() && s.vel.y <= 0.0 {
                self.split(&s, now, out);
                continue;
            }
            // chi gioca è un cilindro: il punto più vicino della strada fatta in questo passo
            let struck = (0..self.players.len()).find(|i| {
                let p = &self.players[*i];
                let d = now - was;
                let t = (flat(p.pos - was).dot(flat(d)) / flat(d).length_squared().max(1e-6)).clamp(0.0, 1.0);
                let q = was + d * t;
                p.hp > 0.0 && !p.drop && flat(q - p.pos).length() < 0.50 && (-0.1..2.0).contains(&(q.y - p.pos.y))
            });
            let dir = s.vel.normalize_or(Vec3::NEG_Y);
            let blast = s.mark.is_some().then_some((s.fire == Fire::Cluster) as usize);
            let ground = self.soil.solid(now);
            let solid = !ground && self.props.blocks(was, dir, (now - was).length() + 0.1);
            if let Some(kind) = blast {
                if struck.is_some() || ground || solid {
                    self.spatter(&s, if ground { was } else { now }, kind, out);
                } else if s.t < LIFE {
                    self.spits.push(s);
                }
            } else if let Some(i) = struck {
                self.burst(s.ammo, now, dir, 1.0, out);
                self.soak(i, flat(dir) * 0.09 * HIT[s.fire as usize], HIT[s.fire as usize], s.ammo, out);
                if s.fire != Fire::Volley && s.fire != Fire::Fan {
                    let at = self.players[i].pos;
                    self.spill(s.ammo, at, 1, out);
                }
            } else if ground && s.fire == Fire::Skip && s.hops < HOPS {
                // rimbalza, e dove tocca lascia il segno
                s.hops += 1;
                let at = self.soil.on(was);
                s.vel.y = (s.vel.y.abs() * 0.62).clamp(3.6, 5.2);
                s.body.pose.translation = at + Vec3::Y * 0.12;
                self.burst(s.ammo, at, Vec3::NEG_Y, 0.5, out);
                self.spill(s.ammo, at, 0, out);
                out.ev.push(Ev::Thud(at, 0.5));
                self.spits.push(s);
            } else if ground || solid {
                self.burst(s.ammo, was, dir, 1.0, out);
                if was.y - self.soil.at(was) < 0.8 {
                    self.spill(s.ammo, was, (s.fire == Fire::Dart || s.fire == Fire::Skip) as usize, out);
                }
            } else if s.t < LIFE {
                self.spits.push(s);
            }
        }
        for mut p in std::mem::take(&mut self.pools) {
            let step = |t: f32| if t < LAST * 0.55 { 0 } else if t < LAST * 0.82 { 1 } else { 2 };
            let was = step(p.t);
            p.t += DT;
            // la terra sotto non c'è più: la pozza se ne va con lei, non resta per aria
            if [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().any(|o| self.soil.at(p.at + *o * WIDE[p.size] * 0.6) < p.at.y - 0.30 - WIDE[p.size] * 0.45) {
                continue;
            }
            p.body.prev = p.body.pose;
            if step(p.t) != was {
                self.ids += 1;
                p.body = Body::new(self.ids, puddle(p.ammo, p.size, step(p.t)), p.body.pose);
            }
            let wide = WIDE[p.size] * SHRINK[step(p.t)];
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

    /// Il danno di un colpo e ciò che lascia addosso.
    fn soak(&mut self, i: usize, push: Vec3, harm: f32, ammo: Ammo, out: &mut Out) {
        let mut hit = Out::default();
        hit.hurt.push((push * if ammo == Ammo::Tooth { 1.0 } else { 0.4 }, harm * MILD[ammo as usize]));
        self.wound(i, &mut hit);
        out.ev.append(&mut hit.ev);
        if ammo == Ammo::Mucus {
            self.players[i].mire = 1.0;
        }
    }

    /// In aria il grappolo si apre: uno cade dov'è diretto, gli altri attorno.
    fn split(&mut self, s: &Spit, at: Vec3, out: &mut Out) {
        self.burst(s.ammo, at, Vec3::NEG_Y, 1.0, out);
        // quanto manca a terra, da fermo in alto
        let left = |y: f32| (2.0 * (at.y - y).max(0.5) / s.fall).sqrt();
        let mid = at + flat(s.vel) * left(self.soil.at(at));
        let turn = self.rng.f() * 6.3;
        for k in 0..5 {
            let a = turn + k as f32 * std::f32::consts::TAU / 4.0;
            let off = if k == 4 { Vec3::ZERO } else { vec3(a.cos(), 0.0, a.sin()) * (2.3 + 0.9 * self.rng.f()) };
            let to = self.soil.on(mid + off);
            // non tutti insieme: uno dopo l'altro
            let lift = 0.7 * k as f32;
            let air = (lift + (lift * lift + 2.0 * s.fall * (at.y - to.y).max(0.5)).sqrt()) / s.fall;
            let vel = flat(to - at) / air + Vec3::Y * lift;
            self.throw(s.ammo, Fire::Cluster, at, vel, s.fall, Some((to, air, 1)));
        }
    }

    /// Lo schianto: prende tutto il cerchio, meno verso l'orlo.
    fn spatter(&mut self, s: &Spit, at: Vec3, kind: usize, out: &mut Out) {
        let wide = SPLASH[kind];
        for _ in 0..[4, 2][kind] {
            let off = vec3(self.rng.s(), 0.0, self.rng.s()) * wide * 0.4;
            self.burst(s.ammo, at + off, Vec3::NEG_Y, 1.0, out);
        }
        out.ev.push(Ev::Thud(at, [1.0, 0.5][kind]));
        out.ev.push(Ev::Dust(at, [1.0, 0.5][kind]));
        for i in 0..self.players.len() {
            let p = &self.players[i];
            let d = p.pos - at;
            let far = flat(d).length();
            if p.hp > 0.0 && !p.drop && far < wide && d.y.abs() < 1.8 {
                let k = 1.0 - 0.6 * far / wide;
                self.soak(i, flat(d).normalize_or(Vec3::X) * 2.2 * k, HIT[s.fire as usize] * k, s.ammo, out);
            }
        }
        self.spill(s.ammo, at, [2, 0][kind], out);
    }

    /// Il colpo si spiaccica: schizzi della sua materia.
    fn burst(&mut self, ammo: Ammo, at: Vec3, dir: Vec3, k: f32, out: &mut Out) {
        let n = (if ammo == Ammo::Tooth { 9.0 } else { 22.0 } * k) as usize;
        let cells = (0..n).map(|_| (at + vec3(self.rng.s(), self.rng.s(), self.rng.s()) * 0.14, ammo.mat())).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.035, dir: (Vec3::Y - dir * 0.6).normalize(), force: 3.0 });
        out.ev.push(Ev::Sound(if ammo == Ammo::Tooth { Snd::Crack } else { Snd::Splat }, at, 0.8));
    }

    /// Una pozza per terra, di misura `size`. Due vicine sono la stessa, più fresca.
    pub(super) fn spill(&mut self, ammo: Ammo, at: Vec3, size: usize, out: &mut Out) {
        if ammo == Ammo::Tooth {
            return;
        }
        let at = self.soil.on(at);
        // una piccola dentro una più grande non aggiunge niente
        if self.pools.iter().any(|p| p.ammo == ammo && p.size > size && p.t < LAST * 0.4 && p.at.distance(at) < WIDE[p.size]) {
            return;
        }
        self.pools.retain(|p| p.ammo != ammo || p.size > size || p.at.distance(at) > WIDE[size] * 0.7);
        self.ids += 1;
        let lie = Quat::from_rotation_arc(Vec3::Y, self.soil.normal(at)) * Quat::from_rotation_y(self.rng.f() * 6.0);
        self.pools.push(Pool { ammo, at, size, t: 0.0, body: Body::new(self.ids, puddle(ammo, size, 0), Pose::from_parts(at, lie)) });
        out.ev.push(Ev::Sound(Snd::Splat, at, 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::super::flayed::{Act, Bit};
    use super::super::{BURST, Input, Mode, breed, mind::Mind};
    use super::*;

    fn stage(fire: Fire, ammo: Ammo, far: f32) -> World {
        let mut w = World::new(1);
        w.clear();
        let kind = breed::sprout(5 + fire.way() as u32 * 3 + ammo as u32, fire.way() as usize, true, Some((fire, ammo)));
        w.breeds = vec![std::array::from_fn(|_| kind.clone())];
        w.players[0].pos = Vec3::ZERO;
        w.spawn_flayed(vec3(0.0, 0.0, -far), std::f32::consts::PI, Mode::Fight);
        w.pack[0].mind = Mind::awake();
        w
    }

    /// Ogni organo con ogni umore: parte, arriva addosso a chi sta fermo, e chi corre di lato lo schiva quasi sempre.
    /// Una pozza è tonda a ogni altezza: niente lastra quadrata sotto terra.
    #[test]
    fn la_pozza_non_e_una_lastra() {
        for size in 0..3 {
            for step in 0..3 {
                let g = puddle(Ammo::Acid, size, step);
                let r = WIDE[size] * SHRINK[step];
                let far = g.solid().map(|i| flat(g.center(g.cell_of(i))).length()).fold(0.0, f32::max);
                assert!(far < r * 1.08 + 0.09, "{size} {step}: arriva a {far:.2} su {r:.2}");
            }
        }
    }
    /// Scavato sotto, la pozza sparisce.
    #[test]
    fn la_pozza_cade_col_terreno() {
        let mut w = World::range(crate::sim::Mode::Dummy, 1);
        let at = w.soil.on(vec3(30.0, 0.0, 30.0));
        let mut out = Out::default();
        w.spill(Ammo::Acid, at, 1, &mut out);
        w.step(&[Default::default()]);
        assert_eq!(w.pools.len(), 1);
        w.soil.dig(&[crate::sim::soil::Dig::Room { at: bevy::math::Vec2::new(at.x, at.z), r: 3.0, deep: 1.5 }], |_| true);
        w.step(&[Default::default()]);
        assert!(w.pools.is_empty(), "resta per aria");
    }
    #[test]
    fn sputo_colpisce_chi_sta_fermo() {
        std::thread::scope(|s| {
            for (way, ammo) in Fire::ALL.iter().flat_map(|w| Ammo::ALL.map(|a| (*w, a))) {
                s.spawn(move || {
                    let tried = |run: bool| {
                        let stay = if way == Fire::Fan { 9.0 } else { 14.0 };
                        let mut w = stage(way, ammo, stay + 2.0);
                        let (mut shots, mut hits, mut mired, mut harm) = (0, 0, 0.0f32, 0.0f32);
                        let mut quiet = 0;
                        for _ in 0..1500 {
                            let was = w.spits.len();
                            let hp = w.players[0].hp;
                            let go = Input { mv: bevy::math::Vec2::X * run as i32 as f32, ..Default::default() };
                            w.pack[0].pos.z = w.pack[0].pos.z.min(-stay);
                            w.step(&[go]);
                            // una scarica conta una volta sola, e così chi ne prende un pezzo
                            shots += (matches!(w.pack[0].act, Act::Spit(1)) && w.spits.len() > was) as i32;
                            quiet += 1;
                            let lost = hp - w.players[0].hp;
                            harm += lost;
                            if lost > 0.4 && w.pools.iter().all(|p| flat(p.at - w.players[0].pos).length() > 0.1 || p.t < 0.1) && quiet > 60 {
                                hits += 1;
                                quiet = 0;
                            }
                            mired = mired.max(w.players[0].mire);
                            w.players[0].hp = 100.0;
                        }
                        (shots, hits, mired, harm)
                    };
                    let (still, moving) = (tried(false), tried(true));
                    println!("SPUTO {way:?} {ammo:?}: fermo {still:?}, di corsa {moving:?}");
                    assert!(still.0 >= 3 && still.1 * 10 >= still.0 * 6, "{way:?} {ammo:?} non colpisce chi sta fermo: {still:?}");
                    // la raffica insegue chi corre sempre dritto: uno lo prende spesso, tutti mai
                    assert!((way == Fire::Volley || moving.1 * 10 <= moving.0 * 5) && moving.3 < still.3 * 0.5, "{way:?} {ammo:?} non si schiva: {moving:?}");
                    assert!((still.2 > 0.8) == (ammo == Ammo::Mucus));
                });
            }
        });
    }

    /// Strappato l'organo non spara più, ma viene avanti e morde come gli altri.
    #[test]
    fn sputo_senza_organo_carica() {
        for way in [Fire::Dart, Fire::Shell, Fire::Skip] {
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
                let to = if way == Fire::Shell { body.transform_point(g.at.lerp(g.muzzle, 0.75)) } else { to };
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
        let mut w = stage(Fire::Dart, Ammo::Acid, 16.0);
        for k in 0..9 {
            w.spawn_flayed(vec3(k as f32 * 2.2 - 9.0, 0.0, -18.0), std::f32::consts::PI, Mode::Fight);
        }
        w.pack.iter_mut().for_each(|f| f.mind = Mind::awake());
        let (mut most, mut pools, mut shots, mut was) = (0, 0, 0, 0);
        for _ in 0..900 {
            w.pack.iter_mut().for_each(|f| f.pos.z = f.pos.z.min(-12.0));
            w.step(&[Default::default()]);
            w.players[0].hp = 100.0;
            // qui si conta il ritmo dei tiratori, non il respiro che la folla lascia a chi è colpito tanto
            w.players[0].strain = Default::default();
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
