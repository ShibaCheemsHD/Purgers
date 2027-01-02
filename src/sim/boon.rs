//! Ciò che si ottiene in cinque dei luoghi unici, una volta sola per turno: dal mulino si segna la zona, al mercato
//! c'è una scorta doppia, l'albero cavo ha la linfa, il cimitero presta un miracolo, le pietre ricaricano gli altri.
use super::arms::{SPARE_DRUM, SPARE_TANK};
use super::deck::Wonder;
use super::mind::Mind;
use super::miracle::GRACE;
use super::model::{add, both, bx, cap, disc, groove};
use super::outpost::{Spot, carve, shelf};
use super::places::Place;
use super::shift::{Shift, Zone};
use super::voxel::{Grid, mat};
use super::{DT, Ev, Out, Rng, Snd, World};
use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Da che distanza si usa, e quanto più in alto o in basso si può stare.
const REACH: f32 = 2.3;
const TALL: f32 = 2.0;
/// Fin dove si segna la zona dal ballatoio.
pub const SCOUT: f32 = 260.0;
/// La crosta che lascia la linfa: danni che assorbe al posto della vita.
pub const BARK: f32 = 100.0;
/// Chi esce dalle tombe, quanti possono restare quando la cappella si apre, e secondi dopo cui si apre comunque.
const RISEN: (usize, usize) = (10, 26);
const LEFT: usize = 3;
const VIGIL: f32 = 80.0;
/// Il cerchio di pietre: raggio, secondi che dura, Grazia al secondo, quante volte più in fretta passa l'attesa.
pub const RING: f32 = 9.0;
pub const HUM: f32 = 40.0;
const FLOW: f32 = 5.0;
const QUICK: f32 = 6.0;
/// Chi arriva mentre le pietre cantano: ogni quanti secondi, quanti, e quanti vivi al massimo.
const DRAWN: (f32, usize, usize) = (9.0, 3, 11);
const CROWD: usize = 90;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Fresh,
    /// In corso, da quanti secondi.
    Busy(f32),
    /// La cappella è aperta: dentro c'è questo.
    Ripe,
    Spent,
}
pub struct Boon {
    pub place: Place,
    /// Dove ci si mette per usarlo.
    pub at: Vec3,
    pub yaw: f32,
    pub state: State,
    /// Il centro del luogo.
    pub mid: Vec3,
    prop: Option<u32>,
    /// Secondi al prossimo gruppo attirato dalle pietre.
    next: f32,
}
impl Boon {
    /// Cosa dice lo schermo a chi ci sta davanti: il gesto, e che cosa succede.
    pub fn say(&self) -> (&'static str, &'static str) {
        match (self.place, self.state) {
            (Place::Mill, _) => ("Look through the spyglass", "Marks nearby crates and packs on the map"),
            (Place::Market, _) => ("Open the market stockroom", "Full ammo, and as much again on top"),
            (Place::Hollow, _) => ("Drink the sap", "Closes your wounds and covers you in bark"),
            (Place::Graves, State::Ripe) => ("Free the Eye", "It will spy on the demons for you, from the war table"),
            (Place::Graves, _) => ("Force the chapel", "You will wake them all. It opens once they are down"),
            _ => ("Wake the stones", "Miracles recharge fast inside the ring, but the horde can hear it"),
        }
    }
    pub fn usable(&self) -> bool {
        matches!(self.state, State::Fresh | State::Ripe)
    }
}
impl Shift {
    /// Quello che chi sta in `p` può usare adesso.
    pub fn near_boon(&self, p: Vec3) -> Option<usize> {
        self.boons.iter().position(|b| {
            let d = p - b.at;
            b.usable() && d.with_y(0.0).length() < REACH && d.y.abs() < TALL
        })
    }
}

// ---------------------------------------------------------------------- forma

/// Scolpisce una di queste forme e le dà il nome con cui chi disegna trova la sua veste.
fn shaped(name: &'static str, seed: u32, lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    shelf(name, seed, || carve(lo, hi, size, f))
}
/// La riserva del mercato: due file di serbatoi in piedi e i tamburi sopra, dentro una gabbia di ferro.
pub fn hoard(open: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    let both_ways = KEPT.get_or_init(|| {
        [false, true].map(|open| {
            shaped("riserva", open as u32, vec3(-1.3, 0.0, -0.8), vec3(1.3, 2.1, 0.8), 0.05, |p| {
                let q = p.with_x(p.x.abs()).with_z(p.z.abs());
                let mut o = (mat::BEAM, bx(p, vec3(0.0, 0.10, 0.0), vec3(1.2, 0.10, 0.7), 0.02) + groove((p.x * 3.4).fract().abs() - 0.5, 0.02, 0.02));
                o = add(o, mat::STEEL, bx(q, vec3(1.14, 1.0, 0.64), vec3(0.05, 0.95, 0.05), 0.01));
                for y in [1.05, 1.92] {
                    let rim = both(bx(p, vec3(0.0, y, 0.0), vec3(1.19, 0.05, 0.69), 0.01), -bx(p, vec3(0.0, y, 0.0), vec3(1.08, 0.2, 0.58), 0.0));
                    o = add(o, mat::STRIPE, rim);
                }
                o = add(o, mat::IRON, bx(p, vec3(0.0, 1.05, 0.0), vec3(1.15, 0.03, 0.65), 0.0));
                for i in 0..5 {
                    for j in 0..2 {
                        // aperta: ne resta qualcuno, coricato e vuoto
                        if open && (i * 2 + j) % 4 != 1 {
                            continue;
                        }
                        let c = vec3(-0.86 + 0.43 * i as f32, 0.0, -0.3 + 0.6 * j as f32);
                        let m = if open { mat::SUIT } else { mat::ARMOR };
                        o = add(o, m, cap(p, c + Vec3::Y * 0.38, c + Vec3::Y * 0.80, 0.17, 0.17));
                        if !open {
                            o = add(o, mat::BRASS, disc(p, c + Vec3::Y * 0.98, Vec3::Y, 0.07, 0.04, 0.01));
                            o = add(o, mat::STEEL, disc(p, c + Vec3::Y * 1.30, Vec3::Y, 0.17, 0.20, 0.02));
                            o = add(o, mat::VISOR, disc(p, c + Vec3::Y * 1.53, Vec3::Y, 0.10, 0.04, 0.01));
                        }
                    }
                }
                o
            })
        })
    });
    &both_ways[open as usize]
}
/// Una radice che esce dal muro dell'albero e fa da conca: piena di linfa accesa, o asciutta.
pub fn sap(dry: bool) -> &'static Grid {
    static KEPT: OnceLock<[Grid; 2]> = OnceLock::new();
    let both_ways = KEPT.get_or_init(|| {
        [false, true].map(|dry| {
            shaped("linfa", dry as u32, vec3(-0.9, 0.0, -0.9), vec3(1.2, 2.6, 0.9), 0.06, |p| {
                let far = vec2(p.x, p.z).length();
                let a = p.z.atan2(p.x);
                let bark = 0.05 * (a * 9.0 + p.y * 2.0).sin();
                // il ceppo si allarga in cima, e sopra è scavato
                let wide = 0.42 + 0.34 * (p.y / 0.95).clamp(0.0, 1.0).powi(2) + 0.18 * (1.0 - p.y / 0.3).max(0.0);
                let stump = both(far - wide - bark, p.y - 0.98);
                let bowl = both(far - 0.54, 0.74 - p.y);
                let mut o = (mat::WOOD, both(stump, -bowl));
                // la radice sale lungo il muro, da lì cola
                o = add(o, mat::WOOD, cap(p, vec3(0.95, 0.0, 0.0), vec3(0.98, 2.4, 0.1), 0.26, 0.18) + bark * 0.6);
                if !dry {
                    o = add(o, mat::HALO, both(far - 0.58, (p.y - 0.82).abs() - 0.10));
                    let drip = cap(p, vec3(0.80, 2.1, 0.05), vec3(0.62, 1.0, 0.0), 0.06, 0.11);
                    o = add(o, mat::HALO, drip);
                    o = add(o, mat::HALO, p.distance(vec3(0.78, 1.95, 0.05)) - 0.17);
                }
                o
            })
        })
    });
    &both_ways[dry as usize]
}
/// La porta della cappella: due ante di ferro col sigillo di ottone.
pub fn door() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        shaped("porta", 0, vec3(-0.9, 0.0, -0.3), vec3(0.9, 2.9, 0.3), 0.06, |p| {
            let slab = bx(p, vec3(0.0, 1.38, 0.0), vec3(0.84, 1.38, 0.12), 0.01);
            let seam = groove(p.x, 0.02, 0.05).max(groove((p.x.abs() - 0.42).abs() - 0.28, 0.02, 0.03));
            let mut o = (mat::IRON, slab + seam);
            for y in [0.35, 1.38, 2.42] {
                o = add(o, mat::STEEL, bx(p, vec3(0.0, y, 0.10), vec3(0.82, 0.07, 0.07), 0.01));
            }
            o = add(o, mat::BRASS, both(disc(p, vec3(0.0, 1.38, 0.16), Vec3::Z, 0.34, 0.07, 0.02), -(vec2(p.x, p.y - 1.38).length() - 0.20)));
            add(o, mat::HALO, disc(p, vec3(0.0, 1.38, 0.13), Vec3::Z, 0.20, 0.05, 0.01))
        })
    })
}
/// Ciò che sta sul sarcofago quando la cappella è aperta: un'aureola ritta con dentro una brace.
pub fn relic() -> &'static Grid {
    static KEPT: OnceLock<Grid> = OnceLock::new();
    KEPT.get_or_init(|| {
        shaped("aureola", 0, vec3(-0.5, 0.0, -0.3), vec3(0.5, 1.1, 0.3), 0.04, |p| {
            let c = p - Vec3::Y * 0.60;
            let ring = vec2(vec2(c.x, c.y).length() - 0.36, c.z).length() - 0.055;
            let mut o = (mat::HALO, ring);
            o = add(o, mat::FIRE, c.length() - 0.15);
            for k in 0..8 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4);
                o = add(o, mat::HALO, cap(c, vec3(d.x, d.y, 0.0) * 0.40, vec3(d.x, d.y, 0.0) * 0.47, 0.035, 0.02));
            }
            add(o, mat::BRASS, cap(p, Vec3::ZERO, Vec3::Y * 0.22, 0.12, 0.04))
        })
    })
}
/// Prepara le forme prima che servano.
pub(super) fn warm() {
    _ = (hoard(true), sap(true), door(), relic());
}

// ---------------------------------------------------------------------- regole

impl World {
    /// Mette in zona le cinque cose, ognuna nel suo luogo.
    pub(super) fn endow(&mut self, zone: &Zone) -> Vec<Boon> {
        let mut all = vec![];
        for (at, turn, spot) in &zone.yards {
            let Spot::Only(place) = *spot else { continue };
            let Some((off, face)) = place.boon() else { continue };
            let q = Quat::from_rotation_y(*turn);
            let mid = self.soil.on(vec3(at.x, 0.0, at.y));
            let (spot, yaw) = (mid + q * off, turn + face);
            let form = match place {
                Place::Market => Some((spot, hoard(false))),
                Place::Hollow => Some((spot, sap(false))),
                Place::Graves => Some((mid + q * Place::DOOR, door())),
                _ => None,
            };
            let prop = form.map(|(p, g)| {
                let k = self.add(p, yaw, g.clone());
                self.props[k].body.id
            });
            all.push(Boon { place, at: spot, yaw, state: State::Fresh, mid, prop, next: 3.0 });
        }
        all
    }
    /// Toglie la struttura `id`, se c'è ancora, e mette `with` al suo posto.
    pub(super) fn trade(&mut self, id: Option<u32>, at: Vec3, yaw: f32, with: Option<&Grid>) -> Option<u32> {
        if let Some(w) = self.props.iter().position(|w| Some(w.body.id) == id)
            && let Some(c) = self.props.remove(w).collider
        {
            self.phys.remove_collider(c);
        }
        let k = self.add(at, yaw, with?.clone());
        Some(self.props[k].body.id)
    }

    /// Chi gioca usa la cosa `k`.
    pub(super) fn use_boon(&mut self, s: &mut Shift, i: usize, k: usize, out: &mut Out) {
        let b = &mut s.boons[k];
        let (at, yaw, mid) = (b.at, b.yaw, b.mid);
        let mut say = |t: String| out.ev.push(Ev::Label(t));
        match (b.place, b.state) {
            (Place::Mill, _) => {
                b.state = State::Spent;
                s.scouted.push(vec2(mid.x, mid.z));
                let near = |p: Vec2| p.distance(vec2(mid.x, mid.z)) < SCOUT;
                let boxes = self.boxes.iter().filter(|b| !b.open && near(vec2(b.at.x, b.at.z))).count();
                let packs = s.bands.iter().filter(|b| near(b.at)).count();
                say(format!("On the map: {boxes} crates and {packs} packs on the move"));
                out.ev.push(Ev::Sound(Snd::Metal, at, 0.6));
            }
            (Place::Market, _) => {
                let kit = &mut self.players[i].kit;
                if kit.spare_tank >= 2 * SPARE_TANK && kit.spare_drum >= 2 * SPARE_DRUM {
                    return;
                }
                (kit.spare_tank, kit.spare_drum) = (2 * SPARE_TANK, 2 * SPARE_DRUM);
                b.state = State::Spent;
                say("Ammo doubled".into());
                b.prop = self.trade(b.prop, at, yaw, Some(hoard(true)));
                out.ev.push(Ev::Supplied(at));
                out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
            }
            (Place::Hollow, _) => {
                let p = &mut self.players[i];
                (p.hp, p.bark) = (100.0, BARK);
                b.state = State::Spent;
                say("Wounds closed. The bark holds until they tear it off".into());
                b.prop = self.trade(b.prop, at, yaw, Some(sap(true)));
                out.ev.push(Ev::Supplied(at));
                out.ev.push(Ev::Sound(Snd::Wood, at, 1.0));
            }
            (Place::Graves, State::Ripe) => {
                b.state = State::Spent;
                s.eyes += 1;
                say("An Eye joins you. Send it from the war table to see their next move".into());
                b.prop = self.trade(b.prop, at, yaw, None);
                out.ev.push(Ev::Supplied(at));
                out.ev.push(Ev::Sound(Snd::Bell, at, 0.6));
            }
            (Place::Graves, _) => {
                b.state = State::Busy(0.0);
                let q = Quat::from_rotation_y(yaw);
                let yard = Place::Graves.yard();
                self.gather_at(mid + q * vec3(yard.x, 0.0, yard.y), RISEN.0, RISEN.1, Mind::awake());
                say("The graves are opening: put them all down".into());
                out.ev.push(Ev::Thud(at, 8.0));
                out.ev.push(Ev::Sound(Snd::Roar, mid, 1.0));
            }
            _ => {
                b.state = State::Busy(0.0);
                say("The stones are singing: stay in the ring".into());
                out.ev.push(Ev::Thud(at, 6.0));
                out.ev.push(Ev::Sound(Snd::Roar, at, 0.6));
            }
        }
    }

    /// Ciò che è in corso: l'ondata del cimitero, il canto delle pietre.
    pub(super) fn run_boons(&mut self, s: &mut Shift, out: &mut Out) {
        for k in 0..s.boons.len() {
            let b = &mut s.boons[k];
            let State::Busy(t) = &mut b.state else { continue };
            let (at, yaw, mid) = (b.at, b.yaw, b.mid);
            if b.place == Place::Graves {
                *t += DT;
                let late = *t > VIGIL;
                if self.tick % 30 != 0 || *t < 3.0 || !self.due.is_empty() {
                    continue;
                }
                let me = self.players[0].pos;
                let left = self.foes().iter().filter(|f| f.at.distance(mid).min(f.at.distance(me)) < 45.0).count();
                if left > LEFT && !late {
                    continue;
                }
                b.state = State::Ripe;
                // la porta va in frantumi verso fuori: un'anta intera restava ritta tra le colonne, e non si entrava più
                let q = Quat::from_rotation_y(yaw);
                let door = b.prop.take();
                let table = mid + q * Place::TABLE;
                b.at = table.with_y(mid.y + 0.5);
                if let Some(w) = self.props.iter().position(|w| Some(w.body.id) == door) {
                    // pezzi da calciare via, sotto `LIGHT`; uno su nove resta per terra, gli altri sono schegge
                    let mut grid = self.props[w].body.grid.clone();
                    let pose = self.props[w].body.pose;
                    let mut bits: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
                    for i in grid.solid() {
                        let c = grid.cell_of(i) / 2;
                        bits.entry((c.y, c.x)).or_default().push(i);
                    }
                    let mut dust = vec![];
                    for (n, (_, bit)) in bits.into_iter().enumerate() {
                        if n % 9 == 0 {
                            self.piece(&mut grid, &bit, pose, 2, out, |_, r| q * vec3(r.s() * 1.5, 1.0 + 1.5 * r.f(), 3.0 + 2.5 * r.f()));
                        } else {
                            dust.extend(bit.iter().map(|&i| (pose.transform_point(grid.center(grid.cell_of(i))), grid.cells[i])));
                        }
                    }
                    out.ev.push(Ev::Voxels { cells: dust, size: grid.size, dir: q * vec3(0.0, 0.3, 1.0), force: 1.6 });
                }
                let relic = self.trade(door, table, yaw, Some(relic()));
                s.boons[k].prop = relic;
                out.ev.push(Ev::Label("The chapel is open".into()));
                out.ev.push(Ev::Thud(at, 9.0));
                out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
                continue;
            }
            // le pietre: il tempo passa solo per chi ci resta dentro
            let p = &mut self.players[0];
            if (p.pos - mid).with_y(0.0).length() > RING || p.hp <= 0.0 {
                continue;
            }
            *t += DT;
            let h = &mut p.halo;
            h.grace = (h.grace + FLOW * DT).min(GRACE);
            h.wait.iter_mut().for_each(|w| *w = (*w - (QUICK - 1.0) * DT).max(0.0));
            if *t > HUM {
                b.state = State::Spent;
                out.ev.push(Ev::Label("The stones fall silent".into()));
                out.ev.push(Ev::Sound(Snd::Steam, at, 0.6));
                continue;
            }
            b.next -= DT;
            if b.next < 0.0 {
                b.next = DRAWN.0;
                if self.alive() + self.due.len() < CROWD
                    && let Some(from) = self.offstage(None)
                {
                    self.gather_at(from, DRAWN.1, DRAWN.2, Mind::awake());
                    out.ev.push(Ev::Sound(Snd::Roar, from, 1.0));
                }
            }
        }
    }
}

impl World {
    /// Il nido più grande purificato: presta uno dei miracoli grandi, che chi gioca non ha già. Si lancia una volta sola.
    pub(super) fn lend(&mut self, seed: u32, out: &mut Out) {
        let deck = self.players[0].halo.deck;
        let big = [Wonder::Hand, Wonder::Star, Wonder::Organ, Wonder::Chariot, Wonder::Lazarus];
        let new: Vec<Wonder> = big.into_iter().filter(|w| deck.seat(*w).is_none()).collect();
        let new = if new.is_empty() { big.to_vec() } else { new };
        let mut r = Rng::new(seed as u64 + 131);
        (0..4).for_each(|_| _ = r.f());
        let w = new[(r.f() * new.len() as f32) as usize % new.len()];
        let h = &mut self.players[0].halo;
        (h.guest, h.loan) = (w, true);
        out.ev.push(Ev::Label(format!("The Womb gives up a miracle: {}. You can cast it once, no Grace needed", w.card().name)));
        out.ev.push(Ev::Supplied(self.players[0].pos));
    }
}
