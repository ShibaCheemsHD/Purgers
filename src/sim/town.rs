//! Le case del borgo che servono a chi combatte, finché stanno in piedi: la bottega riempie le riserve, le cantine portano
//! da un capo all'altro del paese senza farsi vedere, la campana richiama tutti i demoni attorno, via da chi gioca.
use super::boon::hoard;
use super::flora::Kind;
use super::mind::Mind;
use super::model::{add, bx, groove};
use super::outpost::{carve, shelf};
use super::scape::Plan;
use super::shift::{Shift, Zone};
use super::voxel::{Grid, mat};
use super::{DT, Ev, Input, Out, Snd, World};
use bevy::math::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::sync::OnceLock;

/// Da che distanza si usa.
const REACH: f32 = 2.4;
/// Secondi prima che la bottega abbia di nuovo qualcosa, e prima che la campana si possa risuonare.
const RESTOCK: f32 = 75.0;
const REST: f32 = 100.0;
/// Le cantine: quante, e secondi prima di poter tornare giù.
const CELLARS: usize = 4;
const BREATH: f32 = 3.0;
/// La campana: secondi che suona, fin dove la sentono, e da chi gioca gli altri non si staccano se è così vicino.
const TOLL: f32 = 26.0;
const HEARD: f32 = 230.0;
const GRIP: f32 = 7.0;
/// Una casa conta come crollata quando le resta meno di questa parte.
const STANDS: f32 = 0.55;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Help {
    Shop,
    Cellar,
    Bell,
}
pub struct House {
    pub help: Help,
    /// Dove ci si mette, e da che parte dà la facciata.
    pub at: Vec3,
    pub yaw: f32,
    /// Secondi prima che serva di nuovo.
    pub rest: f32,
    /// La casa è crollata: qui non c'è più niente.
    pub gone: bool,
    /// La casa, e di quanti cubetti era fatta.
    wall: (u32, usize),
}
impl House {
    pub fn name(&self) -> &'static str {
        match self.help {
            Help::Shop => "Shop",
            Help::Cellar => "Cellar",
            Help::Bell => "Bell tower",
        }
    }
    /// Il gesto, e che cosa succede.
    pub fn say(&self) -> (&'static str, &'static str) {
        match self.help {
            Help::Shop if self.rest > 0.0 => ("The shop is empty", "They are bringing more up from the back"),
            Help::Shop => ("Stock up", "Fills ammo and gauze. The shop restocks as long as it stands"),
            Help::Cellar => ("Down the cellar", "You come up on the far side of town, and they lose you"),
            Help::Bell if self.rest > 0.0 => ("The bell is still ringing out", "Give it a moment"),
            Help::Bell => ("Ring the bell", "Every demon around runs to it. Do not be here when they come"),
        }
    }
}
impl Shift {
    pub fn near_house(&self, p: Vec3) -> Option<usize> {
        self.town.iter().position(|h| !h.gone && h.at.xz().distance(p.xz()) < REACH && (h.at.y - p.y).abs() < 2.0)
    }
}

/// La botola di una cantina: due ante di legno inclinate contro il muro, una aperta sul buio.
pub fn hatch() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        shelf("cantina", 0, || {
            carve(vec3(-1.3, 0.0, -1.0), vec3(1.7, 1.9, 1.1), 0.05, |p| {
                // il telaio di pietra sale verso il muro, che sta a -z
                let top = 0.62 - 0.34 * p.z;
                let frame = bx(p, vec3(0.0, 0.35, 0.0), vec3(1.12, 0.75, 0.88), 0.03).max((p.y - top) * 0.94);
                let hole = bx(p, vec3(0.0, 0.70, 0.0), vec3(0.86, 0.62, 0.66), 0.0);
                let mut o = (mat::ASHLAR, frame.max(-hole) + groove((p.x * 1.6).fract().abs() - 0.5, 0.02, 0.02));
                o = add(o, mat::COAL, bx(p, vec3(0.0, 0.10, 0.0), vec3(0.86, 0.06, 0.66), 0.0));
                // l'anta chiusa
                let q = p - vec3(-0.44, 0.0, 0.0);
                let slab = bx(q, vec3(0.0, 0.35, 0.0), vec3(0.42, 0.75, 0.70), 0.0).max((q.y - top - 0.07) * 0.94).max((top + 0.0 - q.y) * 0.94);
                o = add(o, mat::BEAM, slab + groove((q.x * 5.0).fract().abs() - 0.5, 0.03, 0.02));
                for z in [-0.4, 0.4] {
                    o = add(o, mat::IRON, bx(q, vec3(0.0, 0.35, z), vec3(0.40, 0.75, 0.05), 0.0).max((q.y - top - 0.11) * 0.94).max((top - q.y) * 0.94));
                }
                // quella aperta, ribaltata di lato
                let r = Quat::from_rotation_z(0.42) * (p - vec3(1.02, 0.55, 0.0));
                o = add(o, mat::BEAM, bx(r, vec3(0.0, 0.45, 0.0), vec3(0.05, 0.50, 0.70), 0.0));
                for z in [-0.4, 0.4] {
                    o = add(o, mat::IRON, bx(r, vec3(0.0, 0.45, z), vec3(0.08, 0.48, 0.05), 0.0));
                }
                o
            })
        })
    })
}

impl World {
    /// Sceglie le case e ci mette davanti ciò che offrono. `plan` è la pianta da cui il borgo è stato posato.
    pub(super) fn settle_town(&mut self, zone: &Zone, plan: &Plan) -> Vec<House> {
        let (Some(c), span) = (plan.town, plan.span) else { return vec![] };
        let mut all: Vec<House> = vec![];
        let front = |i: &super::scape::Item| vec2(i.turn.sin(), i.turn.cos());
        let homes: Vec<_> = plan.items.iter().filter(|i| matches!(i.kind, Kind::House(_)) && i.at.distance(c) < span).collect();
        // davanti alla facciata, di fianco alla porta, dove non ci sia altro
        let place = |w: &World, i: &super::scape::Item, off: f32, all: &[House]| {
            let (d, (wide, deep)) = (front(i), i.kind.plot());
            let hit = |p: Vec3| w.props.probe(p, 1.1, 0.35, 1.9).is_some();
            [0.30, -0.30, 0.0].into_iter().find_map(|k| {
                let q = i.at + d * (deep * 0.5 + off) + d.perp() * wide * k;
                let p = w.soil.on(vec3(q.x, 0.0, q.y));
                (!hit(p) && w.soil.slope(p).length() < 0.35 && all.iter().all(|h| h.at.distance(p) > 12.0)).then_some(p)
            })
        };
        let wall = |w: &World, at: Vec2| {
            let near = w.props.iter().filter(|p| p.body.pose.translation.xz().distance(at) < 14.0 && p.body.grid.count > 4000);
            let far = |p: &&super::prop::Prop| {
                let g = &p.body.grid;
                p.body.pose.transform_point(g.origin + g.dims.as_vec3() * g.size * 0.5).xz().distance(at)
            };
            near.min_by(|a, b| far(a).total_cmp(&far(b))).map(|p| (p.body.id, p.body.grid.count))
        };
        // la bottega sta sulla piazza, o appena dietro
        let mut close = homes.clone();
        close.sort_by(|a, b| a.at.distance(c).total_cmp(&b.at.distance(c)));
        if let Some((i, p, w)) = close.iter().take(40).find_map(|i| Some((*i, place(self, i, 1.25, &all)?, wall(self, i.at)?))) {
            self.add(p, i.turn, hoard(false).clone());
            let d = front(i);
            all.push(House { help: Help::Shop, at: self.soil.on(p + vec3(d.x, 0.0, d.y) * 1.3), yaw: i.turn, rest: 0.0, gone: false, wall: w });
        }
        // le cantine ai quattro capi del paese
        for k in 0..CELLARS {
            let a = (k as f32 + 0.35) * std::f32::consts::TAU / CELLARS as f32 + zone.seed as f32;
            let want = c + Vec2::from_angle(a) * span * 0.72;
            let mut list = homes.clone();
            list.sort_by(|a, b| a.at.distance(want).total_cmp(&b.at.distance(want)));
            if let Some((i, p, w)) = list.iter().take(24).find_map(|i| Some((*i, place(self, i, 1.05, &all)?, wall(self, i.at)?))) {
                self.add(p, i.turn, hatch().clone());
                let d = front(i);
                all.push(House { help: Help::Cellar, at: self.soil.on(p + vec3(d.x, 0.0, d.y) * 1.5), yaw: i.turn, rest: 0.0, gone: false, wall: w });
            }
        }
        // la campana si suona dal piede del campanile, dalla parte sgombra
        if let Some(i) = plan.items.iter().find(|i| matches!(i.kind, Kind::Belfry(_)) && i.at.distance(c) < span)
            && let Some(w) = wall(self, i.at)
        {
            let r = i.kind.plot().0.max(i.kind.plot().1) * 0.5 + 0.9;
            let spot = (0..12).map(|k| Quat::from_rotation_y(i.turn + k as f32 * 0.5236) * Vec3::Z * r).map(|d| (self.soil.on(vec3(i.at.x, 0.0, i.at.y) + d), d));
            if let Some((p, d)) = spot.into_iter().find(|(p, _)| self.props.probe(*p, 0.5, 0.35, 1.8).is_none()) {
                all.push(House { help: Help::Bell, at: p, yaw: d.x.atan2(d.z), rest: 0.0, gone: false, wall: w });
            }
        }
        all
    }

    pub(super) fn use_house(&mut self, s: &mut Shift, who: usize, k: usize, out: &mut Out) {
        let (help, at, rest) = (s.town[k].help, s.town[k].at, s.town[k].rest);
        if rest > 0.0 {
            return;
        }
        match help {
            Help::Shop => {
                let kit = &mut self.players[who].kit;
                let most = kit.most();
                if kit.spare_tank >= most.0 && kit.spare_drum >= most.1 && self.players[who].hurt.full() {
                    return;
                }
                let kit = &mut self.players[who].kit;
                (kit.spare_tank, kit.spare_drum) = (kit.spare_tank.max(most.0), kit.spare_drum.max(most.1));
                self.players[who].hurt.gauze = super::hurt::GAUZE;
                s.town[k].rest = RESTOCK;
                out.ev.push(Ev::Label("Reserves full. The shop restocks in a minute".into()));
                out.ev.push(Ev::Supplied(at));
                out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
            }
            Help::Cellar => {
                // si sbuca dalla botola ancora in piedi più lontana
                let far = |h: &House| h.at.distance(at);
                let to = (0..s.town.len()).filter(|j| *j != k && s.town[*j].help == Help::Cellar && !s.town[*j].gone);
                let Some(to) = to.max_by(|a, b| far(&s.town[*a]).total_cmp(&far(&s.town[*b]))) else {
                    out.ev.push(Ev::Label("The tunnel has caved in: every other cellar is rubble".into()));
                    return;
                };
                let (q, yaw) = (s.town[to].at, s.town[to].yaw);
                (s.town[k].rest, s.town[to].rest) = (BREATH, BREATH);
                let p = &mut self.players[who];
                (p.pos, p.prev, p.vel, p.dark, p.fly) = (q, q, Vec3::ZERO, 1.0, None);
                p.yaw = yaw + std::f32::consts::PI;
                // chi inseguiva resta a cercare dall'altra parte
                self.lead_off(at, 90.0, 0.0, 0.0);
                out.ev.push(Ev::Label("You come up on the far side of town".into()));
                out.ev.push(Ev::Sound(Snd::Wood, q, 1.0));
            }
            Help::Bell => {
                s.town[k].rest = REST;
                self.toll = Some((at, 0.0));
                out.ev.push(Ev::Label("The bell is ringing: every demon around is coming to it".into()));
            }
        }
    }
    /// Chi sta entro `far` da `at` ci va, e si scorda di chi gioca, se non gli sta già addosso entro `grip`.
    fn lead_off(&mut self, at: Vec3, far: f32, grip: f32, long: f32) {
        let me: Vec<Vec3> = self.players.iter().map(|p| p.pos).collect();
        let free = |p: Vec3| p.distance(at) < far && me.iter().all(|m| m.distance(p) > grip);
        let minds = self.pack.iter_mut().map(|f| (f.pos, &mut f.mind)).chain(self.fleas.iter_mut().map(|f| (f.pos, &mut f.mind)));
        for (n, (p, m)) in minds.enumerate() {
            let to = at + Quat::from_rotation_y(n as f32 * 2.4) * Vec3::X * (2.0 + (n % 7) as f32);
            if free(p) && m.bound().is_none_or(|b| b.distance(at) > 12.0) {
                *m = Mind::drawn(p, to, long);
            }
        }
    }
    pub(super) fn run_town(&mut self, s: &mut Shift, _: &[Input], out: &mut Out) {
        for p in &mut self.players {
            p.dark = (p.dark - DT / 0.9).max(0.0);
        }
        for h in s.town.iter_mut() {
            h.rest = (h.rest - DT).max(0.0);
        }
        if self.tick % 30 == 0 {
            let me = self.players[0].pos;
            for h in s.town.iter_mut().filter(|h| !h.gone) {
                let left = self.props.iter().find(|p| p.body.id == h.wall.0).map_or(0, |p| p.body.grid.count);
                if (left as f32) < h.wall.1 as f32 * STANDS {
                    h.gone = true;
                    if h.at.distance(me) < 120.0 {
                        out.ev.push(Ev::Label(match h.help {
                            Help::Shop => "The shop is rubble: no more stock from there",
                            Help::Cellar => "A cellar has caved in",
                            Help::Bell => "The bell tower is down",
                        }.into()));
                    }
                }
            }
        }
        let Some((at, t)) = self.toll else { return };
        let gone = s.town.iter().any(|h| h.help == Help::Bell && h.gone);
        // un rintocco ogni due secondi, dall'alto
        if ((t + DT) / 2.0).floor() > (t / 2.0).floor() || t == 0.0 {
            out.ev.push(Ev::Sound(Snd::Bell, at + Vec3::Y * 14.0, 1.6));
        }
        if self.tick % 20 == 0 {
            self.lead_off(at, HEARD, GRIP, TOLL - t);
        }
        self.toll = Some((at, t + DT)).filter(|t| t.1 < TOLL && !gone);
    }
}
