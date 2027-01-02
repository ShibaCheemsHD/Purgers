//! Munizioni in partita: casse sparse per la zona da aprire con E, e la stazione che si chiama dal cielo.
//!
//! La scorta è in colpi, non in caricatori: ricaricare prima non butta via niente, perché sfiatare la Caldaia
//! deve restare una mossa e non uno spreco. Il Raschiatoio non consuma nulla, quindi non si resta mai disarmati.
use super::model::{add, both, bx, cap, disc, groove};
use super::voxel::{Grid, mat};
use super::{Body, DT, Ev, Input, Mode, Out, RAM, Rng, Snd, Target, World};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::sync::OnceLock;

/// Colpi in una cassa: due serbatoi di Caldaia e due tamburi di Punzone, quanto costa un gruppo di trenta.
pub const BOX: (u32, u32) = (400, 16);
/// Secondi tra una stazione e la prossima, e quanti ne mancano alla prima quando si atterra.
pub const CALL: f32 = 180.0;
const FIRST: f32 = 60.0;
/// Quanto ci mette ad arrivare, per quanto tempo la si vede cadere e a che velocità.
pub const FALL: f32 = 4.0;
const SEEN: f32 = 1.4;
const SPEED: f32 = 34.0;
/// Quanto davanti a chi la chiama, e da che distanza si apre qualcosa.
const AHEAD: f32 = 6.0;
pub const REACH: f32 = 2.2;

pub struct Crate {
    pub at: Vec3,
    pub open: bool,
    /// Una stazione riempie tutto e cura; una cassa dà solo un po' di colpi.
    pub station: bool,
    pub yaw: f32,
    /// La struttura che si vede, se nessuno l'ha ancora distrutta.
    pub(super) prop: u32,
}

pub struct Station {
    /// Secondi prima di poterla chiamare: zero vuol dire pronta.
    pub wait: f32,
    /// Dove sta arrivando, e tra quanti secondi.
    pub coming: Option<(Vec3, f32)>,
    yaw: f32,
    pub(super) body: Option<Body>,
}
impl Default for Station {
    fn default() -> Station {
        Station { wait: FIRST, coming: None, yaw: 0.0, body: None }
    }
}

// ---------------------------------------------------------------------- forma

const HALF: Vec3 = vec3(0.50, 0.24, 0.30);

/// La cassa, chiusa oppure col coperchio saltato e i serbatoi in vista. Appoggiata a y = 0.
fn chest(open: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    let both_ways = KEPT.get_or_init(|| {
        [false, true].map(|open| {
            Grid::sculpt(vec3(-0.6, 0.0, -0.4), vec3(0.6, 0.68, 0.4), 0.04, move |p| {
                let c = vec3(0.0, HALF.y + 0.02, 0.0);
                // lamiera con le costole di rinforzo
                let rib = groove((p.x.abs() - 0.25).abs() - 0.09, 0.012, 0.010);
                let mut wall = bx(p, c, HALF, 0.03) + rib;
                if open {
                    wall = both(wall, -bx(p, c + Vec3::Y * 0.10, HALF - vec3(0.045, 0.0, 0.045), 0.02));
                }
                let mut o = (mat::IRON, wall);
                // fascia arancione, angolari e maniglie
                let belt = both(bx(p, c, HALF + 0.012, 0.03), p.x.abs() - 0.10);
                let belt = if open { both(belt, -bx(p, c + Vec3::Y * 0.10, HALF - 0.045, 0.02)) } else { belt };
                o = add(o, mat::STRIPE, belt);
                let q = p.with_x(p.x.abs()).with_z(p.z.abs());
                o = add(o, mat::STEEL, bx(q, vec3(0.47, 0.24, 0.27), vec3(0.045, 0.25, 0.045), 0.012));
                let grip = cap(q, vec3(0.545, 0.32, 0.0), vec3(0.545, 0.32, 0.11), 0.020, 0.020);
                o = add(
                    o,
                    mat::LEATHER,
                    grip.min(cap(q, vec3(0.545, 0.32, 0.11), vec3(0.49, 0.32, 0.11), 0.018, 0.018)),
                );
                if open {
                    // vuota: restano due serbatoi scarichi sul fondo
                    for z in [-0.11, 0.11] {
                        o = add(o, mat::SUIT, cap(p, vec3(-0.30, 0.16, z), vec3(0.06, 0.16, z * 0.6), 0.075, 0.075));
                    }
                } else {
                    o = lid(o, p - Vec3::Y * 0.52);
                }
                o
            })
        })
    });
    &both_ways[open as usize]
}
/// Il coperchio, col fondo a y = 0: tre serbatoi stampati in rilievo e i ganci.
fn lid(mut o: (u8, f32), p: Vec3) -> (u8, f32) {
    o = add(o, mat::IRON, bx(p, Vec3::Y * 0.035, vec3(0.52, 0.045, 0.32), 0.02));
    o = add(o, mat::STRIPE, bx(p, Vec3::Y * 0.045, vec3(0.10, 0.048, 0.33), 0.02));
    // la spia: finché è accesa c'è qualcosa dentro
    o = add(o, mat::VISOR, bx(p, vec3(0.0, 0.10, 0.0), vec3(0.055, 0.022, 0.16), 0.02));
    for x in [-0.34, 0.34] {
        let q = p - vec3(x, 0.075, 0.0);
        o = add(o, mat::ARMOR, cap(q, vec3(0.0, 0.0, -0.13), vec3(0.0, 0.0, 0.13), 0.055, 0.055));
        o = add(o, mat::STEEL, bx(p, vec3(x, 0.0, 0.32), vec3(0.04, 0.06, 0.018), 0.008));
    }
    o
}
fn cover() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        Grid::sculpt(vec3(-0.6, -0.08, -0.4), vec3(0.6, 0.16, 0.4), 0.04, |p| lid((mat::IRON, f32::MAX), p))
    })
}

/// La stazione: un armadio di ferro su quattro piedi, con la caldaia in cima e i serbatoi appesi davanti.
fn cabinet(open: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    let both_ways = KEPT.get_or_init(|| {
        [false, true].map(|open| {
            Grid::sculpt(vec3(-0.9, 0.0, -0.72), vec3(0.9, 2.6, 0.72), 0.05, move |p| {
                let q = p.with_x(p.x.abs()).with_z(p.z.abs());
                let body = bx(p, vec3(0.0, 1.12, 0.0), vec3(0.62, 0.80, 0.42), 0.05);
                let panel = groove(q.x - 0.30, 0.012, 0.012).max(groove(p.y - 0.62, 0.012, 0.012));
                // il vano davanti, dove stanno i ricambi
                let bay = bx(p, vec3(0.0, 1.22, 0.42), vec3(0.50, 0.52, 0.26), 0.04);
                let mut o = (mat::IRON, both(body + panel, -bay));
                // piedi larghi che si piantano, e la fascia arancione alla base
                o = add(o, mat::STEEL, cap(q, vec3(0.52, 0.55, 0.32), vec3(0.76, 0.07, 0.58), 0.055, 0.075));
                o = add(o, mat::STEEL, disc(q, vec3(0.76, 0.04, 0.58), Vec3::Y, 0.13, 0.04, 0.015));
                o = add(o, mat::STRIPE, both(bx(p, vec3(0.0, 0.46, 0.0), vec3(0.65, 0.10, 0.45), 0.03), -bay));
                o = add(o, mat::ARMOR, both(bx(p, vec3(0.0, 1.88, 0.0), vec3(0.68, 0.07, 0.48), 0.03), -bay));
                // caldaia sdraiata, cerchi e sfiato
                let tank = cap(p, vec3(-0.36, 2.14, 0.0), vec3(0.36, 2.14, 0.0), 0.24, 0.24);
                o = add(o, mat::SUIT, tank);
                for x in [-0.26, 0.26] {
                    o = add(o, mat::STEEL, both(tank - 0.022, (p.x - x).abs() - 0.035));
                }
                o = add(o, mat::STEEL, cap(p, vec3(0.0, 2.30, 0.0), vec3(0.0, 2.50, 0.0), 0.05, 0.07));
                // ripiano, e i serbatoi finché qualcuno non se li porta via
                o = add(o, mat::STEEL, bx(p, vec3(0.0, 1.16, 0.28), vec3(0.50, 0.02, 0.13), 0.008));
                if !open {
                    o = add(o, mat::VISOR, bx(p, vec3(0.0, 1.70, 0.40), vec3(0.42, 0.022, 0.03), 0.012));
                    o = add(o, mat::VISOR, p.distance(vec3(0.0, 2.52, 0.0)) - 0.075);
                    for x in [-0.34, -0.11, 0.12, 0.35] {
                        o = add(o, mat::STRIPE, cap(p, vec3(x, 1.30, 0.32), vec3(x, 1.54, 0.32), 0.085, 0.085));
                        o = add(o, mat::ARMOR, cap(p, vec3(x, 0.84, 0.32), vec3(x, 1.02, 0.32), 0.075, 0.075));
                    }
                }
                o
            })
        })
    });
    &both_ways[open as usize]
}
/// Prepara le forme prima che servano: scolpirle a partita iniziata si sentirebbe.
pub(super) fn warm() {
    std::thread::scope(|s| {
        s.spawn(|| (chest(true), cover()));
        s.spawn(|| cabinet(true));
        s.spawn(super::boon::warm);
        s.spawn(|| _ = super::town::hatch());
        s.spawn(super::swarm::warm);
        s.spawn(super::otre::warm);
        s.spawn(super::kite::shapes);
        s.spawn(super::macina::shapes);
        s.spawn(super::miracle::warm);
        // e i tre nemici: il primo Rigattiere incontrato costava un secondo fermo
        s.spawn(|| super::hoarder::Hoarder::new(Vec3::ZERO, 0.0, Mode::Dummy, &mut 0, &mut Rng::new(1)));
        s.spawn(|| super::flayed::Flayed::new(super::flayed::Kind::first(), Vec3::ZERO, 0.0, Mode::Dummy, &mut 0, &mut Rng::new(1)));
        s.spawn(|| super::flea::Flea::new(Vec3::ZERO, 0.0, Mode::Dummy, &mut 0, &mut Rng::new(1)));
    });
}

// ---------------------------------------------------------------------- regole

impl World {
    /// Posa una cassa di munizioni vicino a `at`, dove c'è posto.
    pub fn leave_box(&mut self, at: Vec3, yaw: f32) {
        let at = self.clear_spot(at);
        self.put_crate(at, yaw, false);
    }
    fn put_crate(&mut self, at: Vec3, yaw: f32, station: bool) {
        let grid = if station { cabinet(false) } else { chest(false) }.clone();
        let k = self.add(at, yaw, grid);
        self.boxes.push(Crate { at, open: false, station, yaw, prop: self.props[k].body.id });
    }

    /// Le casse di una zona: una fuori da ogni nido, e una ogni tre stanze, e quelle dei punti di interesse.
    pub(super) fn stock(&mut self, zone: &super::shift::Zone) {
        for k in 0..self.nests.len() {
            let n = &self.nests[k];
            if n.lone() {
                continue;
            }
            // una sulla soglia, poi una ogni tre stanze, nell'angolo riparato
            let deep: Vec<Vec3> =
                n.nooks.iter().copied().enumerate().filter(|(i, _)| i % 3 == 1).map(|n| n.1 + Vec3::X * 1.5).collect();
            let (at, dir) = self.doorstep(k);
            self.leave_box(at + dir * 2.0 + dir.cross(Vec3::Y) * 2.6, (-dir.x).atan2(-dir.z) + 0.4);
            deep.into_iter().enumerate().for_each(|(i, p)| self.leave_box(p, i as f32 * 1.7));
        }
        for (k, (at, turn, spot)) in zone.yards.iter().enumerate() {
            for off in spot.crates() {
                let side = Quat::from_rotation_y(*turn) * vec3(off.x, 0.0, off.y);
                self.leave_box(self.soil.on(vec3(at.x, 0.0, at.y)) + side, k as f32 * 1.7);
            }
        }
    }

    /// La cassa ancora piena che chi gioca ha a portata di mano.
    pub fn near_box(&self, i: usize) -> Option<usize> {
        let p = self.players[i].pos;
        let far = |k: &usize| self.boxes[*k].at.distance(p);
        (0..self.boxes.len())
            .filter(|k| !self.boxes[*k].open && far(k) < REACH + self.boxes[*k].station as i32 as f32 * 0.6)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    pub(super) fn run_supply(&mut self, inputs: &[Input], out: &mut Out) {
        if self.shift.is_none() {
            return;
        }
        for (i, inp) in inputs.iter().enumerate().take(self.players.len()) {
            if self.players[i].hp <= 0.0 {
                continue;
            }
            let at = self.players[i].pos;
            if self.choose(i, inp, out) {
                continue;
            }
            if inp.hand
                && let Some(k) = self.shift.as_ref().and_then(|s| s.near_post(at))
            {
                let mut s = self.shift.take().unwrap();
                self.use_post(&mut s, k, out);
                self.shift = Some(s);
            } else if inp.hand && self.shift.as_ref().is_some_and(|s| s.near_cote(at)) {
                let mut s = self.shift.take().unwrap();
                self.free_eyes(&mut s, out);
                self.shift = Some(s);
            } else if inp.hand
                && let Some(k) = self.shift.as_ref().and_then(|s| s.near_boon(at))
            {
                let mut s = self.shift.take().unwrap();
                self.use_boon(&mut s, i, k, out);
                self.shift = Some(s);
            } else if inp.hand
                && let Some(k) = self.shift.as_ref().and_then(|s| s.near_house(at))
            {
                let mut s = self.shift.take().unwrap();
                self.use_house(&mut s, i, k, out);
                self.shift = Some(s);
            } else if inp.hand
                && let Some(k) = self.near_box(i)
            {
                self.open_box(i, k, out);
            } else if inp.hand
                && !self.shift.as_ref().is_some_and(|s| s.lift_near(at))
                && let Some(k) = self.near_beast(i)
            {
                self.pat(k, out);
            }
            if inp.call {
                self.call_station(i, out);
            }
        }
        if let Some(mut s) = self.shift.take() {
            self.run_boons(&mut s, out);
            self.run_town(&mut s, inputs, out);
            self.shift = Some(s);
        }
        self.station.wait = (self.station.wait - DT).max(0.0);
        self.drop_station(out);
    }

    fn open_box(&mut self, i: usize, k: usize, out: &mut Out) {
        let (at, station, yaw, id) = {
            let b = &self.boxes[k];
            (b.at, b.station, b.yaw, b.prop)
        };
        let p = &mut self.players[i];
        let full = p.kit.full(1);
        if full && (!station || p.hp >= 100.0 && p.hurt.full()) {
            out.ev.push(Ev::Label("Ammo already full: the crate stays here".into()));
            return;
        }
        let got = if station { vec![] } else { p.kit.unpack() };
        if station {
            p.kit.restock(1);
            p.hp = 100.0;
            p.hurt = Default::default();
        }
        self.boxes[k].open = true;
        out.ev.push(Ev::Label(match station {
            true => "Station: ammo and gauze full, wounds closed".into(),
            false => {
                let got: Vec<String> = got.iter().map(|(n, a)| format!("{n} for the {}", a.name())).collect();
                format!("Crate: {}", got.join(", "))
            }
        }));
        out.ev.push(Ev::Supplied(at));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
        // se è ancora in piedi si vede svuotata, e alla cassa salta via il coperchio
        let Some(w) = self.props.iter().position(|w| w.body.id == id) else { return };
        let old = self.props.remove(w);
        if let Some(c) = old.collider {
            self.phys.remove_collider(c);
        }
        let grid = if station { cabinet(true) } else { chest(true) }.clone();
        let w = self.add(at, yaw, grid);
        self.boxes[k].prop = self.props[w].body.id;
        if !station {
            let q = Quat::from_rotation_y(yaw);
            let pose = Pose::from_parts(at + Vec3::Y * 0.62, q);
            self.spawn_chunk(cover().clone(), pose, q * vec3(0.4, 3.6, -2.4), q * vec3(-6.0, 0.8, 0.5), 2);
        }
    }

    pub(super) fn call_station(&mut self, i: usize, out: &mut Out) {
        if self.station.coming.is_some() {
            return;
        }
        if self.station.wait > 0.0 {
            out.ev.push(Ev::Label(format!("Station ready in {:.0} s", self.station.wait.ceil())));
            return;
        }
        let p = &self.players[i];
        let (from, yaw) = (p.pos, p.yaw);
        if self.soil.roofed(from) {
            out.ev.push(Ev::Label("The station cannot reach you underground: get outside".into()));
            return;
        }
        // non attraverso un muro: si ferma prima di ciò che c'è davanti
        let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        let (t, ..) = self.raycast(from + Vec3::Y * 1.2, ahead, AHEAD + 1.2);
        let at = self.clear_spot(from + ahead * (t - 1.2).clamp(3.2, AHEAD));
        self.station.coming = Some((at, FALL));
        // il vano guarda chi l'ha chiamata
        self.station.yaw = yaw;
        self.station.wait = CALL;
        out.ev.push(Ev::Sound(Snd::Bell, from + Vec3::Y, 0.8));
        out.ev.push(Ev::Label("Station incoming: do not stand under it".into()));
    }

    fn drop_station(&mut self, out: &mut Out) {
        let Some((at, left)) = self.station.coming else { return };
        let left = left - DT;
        if left > SEEN {
            self.station.coming = Some((at, left));
            return;
        }
        let pose = Pose::from_parts(at + Vec3::Y * left.max(0.0) * SPEED, Quat::from_rotation_y(self.station.yaw));
        if left > 0.0 {
            self.station.coming = Some((at, left));
            match &mut self.station.body {
                Some(b) => (b.prev, b.pose) = (b.pose, pose),
                None => {
                    self.ids += 1;
                    self.station.body = Some(Body::new(self.ids, cabinet(false).clone(), pose));
                    out.ev.push(Ev::Sound(Snd::Whoosh, at + Vec3::Y * 4.0, 1.6));
                }
            }
            // un tetto o una volta non la fermano
            let (_, hit, ..) = self.raycast(pose.translation, Vec3::NEG_Y, SPEED * DT + 0.2);
            if let Target::Prop(w) = hit {
                self.hit_prop(w, pose.translation, Vec3::NEG_Y, &RAM, out);
            }
            return;
        }
        (self.station.coming, self.station.body) = (None, None);
        self.blast(at + Vec3::Y * 0.3, out);
        out.ev.push(Ev::Landed(at));
        out.ev.push(Ev::Thud(at, 10.0));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
        self.put_crate(at, self.station.yaw, true);
    }
}
