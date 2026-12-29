//! Le piante dei nidi: stanze, gallerie, rampe, volte, e dove si aprono le gole.
//!
//! Qui ci sono solo numeri. Le coordinate sono in metri dal centro del nido, con l'ingresso principale verso +y;
//! `Plan::turn` le gira. Riempire le stanze è compito di `nest.rs`.
use super::lair::Lid;
use super::nest::Kind;
use super::soil::Dig;
use super::throat::{GREAT, PLAIN, SMALL};
use bevy::math::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub at: Vec2,
    pub r: f32,
    /// Zero se è uno spiazzo in superficie.
    pub deep: f32,
    /// Coperta da una volta, con tante colonne.
    pub lid: Option<usize>,
}

/// Dove finisce una galleria: in una stanza o all'aperto.
#[derive(Clone, Copy, Debug)]
pub enum End {
    In(usize),
    Out(Vec2),
}
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: usize,
    pub to: End,
    pub wide: f32,
    pub lid: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub rooms: Vec<Room>,
    pub ways: Vec<Way>,
    /// Stanza, angolo in gradi visto dal centro della stanza, taglia. Guardano verso il centro.
    pub throats: Vec<(usize, f32, f32)>,
    /// Gole messe a mano: dove, verso dove guardano, taglia.
    pub free: Vec<(Vec2, Vec2, f32)>,
    /// Collinette: dove, quanto larghe, quanto alte.
    pub hills: Vec<(Vec2, f32, f32)>,
    /// Dove una galleria sbuca nelle stanze (`warren.rs`).
    pub bores: Vec<Vec2>,
    /// Di quanto è girata rispetto a com'è disegnata: serve a ciò che sta dentro le volte.
    pub spin: f32,
}

fn room(x: f32, y: f32, r: f32, deep: f32) -> Room {
    Room { at: vec2(x, y), r, deep, lid: None }
}
fn under(x: f32, y: f32, r: f32, deep: f32, posts: usize) -> Room {
    Room { at: vec2(x, y), r, deep, lid: Some(posts) }
}
fn way(from: usize, to: usize, wide: f32, lid: bool) -> Way {
    Way { from, to: End::In(to), wide, lid }
}
fn ramp(from: usize, x: f32, y: f32, wide: f32) -> Way {
    Way { from, to: End::Out(vec2(x, y)), wide, lid: false }
}

impl Kind {
    pub fn plan(self) -> Plan {
        match self {
            // otto stanze attorno a una caverna: largo più di trecento metri, stanze da orda
            Kind::Womb => Plan {
                rooms: vec![
                    under(0.0, 0.0, 33.0, 12.0, 8),
                    room(-73.0, -20.0, 23.0, 8.0),
                    room(-115.0, 17.0, 19.0, 5.0),
                    under(-29.0, -66.0, 18.5, 8.5, 3),
                    room(73.0, 19.0, 24.0, 8.0),
                    under(118.0, -18.0, 18.5, 6.0, 3),
                    room(10.0, 65.0, 19.0, 6.5),
                    room(38.0, -71.0, 21.0, 9.5),
                ],
                ways: vec![
                    ramp(6, 18.0, 114.0, 13.0),
                    way(0, 1, 11.5, true),
                    way(1, 2, 12.0, false),
                    // le due strettoie: lì un branco arriva in fila, e chi si ritira ha sempre un'altra strada
                    way(1, 3, 6.5, true),
                    way(3, 0, 11.0, true),
                    way(0, 4, 11.5, true),
                    way(4, 5, 11.5, false),
                    way(0, 6, 13.0, false),
                    way(6, 4, 6.5, false),
                    way(3, 7, 11.0, false),
                    way(7, 0, 11.0, true),
                    ramp(2, -148.0, 39.0, 12.0),
                    ramp(5, 155.0, -40.0, 12.0),
                ],
                throats: vec![
                    (0, 284.0, GREAT),
                    (0, 205.0, PLAIN),
                    (0, 118.0, PLAIN),
                    (0, 48.0, SMALL),
                    (1, 232.0, GREAT),
                    (1, 76.0, SMALL),
                    (2, 230.0, PLAIN),
                    (3, 255.0, PLAIN),
                    (4, 290.0, PLAIN),
                    (4, 72.0, PLAIN),
                    (4, 345.0, SMALL),
                    (5, 262.0, PLAIN),
                    (6, 172.0, SMALL),
                    (7, 235.0, GREAT),
                    (7, 330.0, SMALL),
                ],
                free: vec![],
                hills: vec![
                    (vec2(-52.0, 40.0), 19.0, 4.5),
                    (vec2(100.0, 59.0), 15.0, 3.6),
                    (vec2(-82.0, -66.0), 17.0, 4.0),
                ],
                bores: vec![],
                spin: 0.0,
            },
            // la carcassa di una bestia: cranio, navata di costole alte tredici metri, tre spiazzi, la coda
            Kind::Ossuary => Plan {
                rooms: vec![
                    room(0.0, -2.0, 23.0, 0.0),
                    room(46.0, 9.0, 22.0, 0.0),
                    room(-46.0, -11.0, 22.0, 0.0),
                    room(-9.0, -60.0, 21.0, 0.0),
                ],
                ways: vec![
                    Way { from: 0, to: End::Out(vec2(0.0, 48.0)), wide: 9.0, lid: false },
                    way(0, 1, 12.0, false),
                    way(0, 2, 12.0, false),
                    way(0, 3, 12.0, false),
                ],
                throats: vec![
                    (1, 55.0, PLAIN),
                    (1, 300.0, SMALL),
                    (2, 125.0, PLAIN),
                    (2, 245.0, GREAT),
                    (3, 200.0, PLAIN),
                    (3, 320.0, SMALL),
                ],
                free: vec![
                    (vec2(0.0, -25.0), vec2(0.0, 1.0), GREAT),
                    (vec2(-15.5, 11.0), vec2(1.0, 0.3), SMALL),
                    (vec2(15.5, -7.0), vec2(-1.0, 0.2), SMALL),
                ],
                hills: vec![
                    (vec2(0.0, -8.0), 86.0, 3.4),
                    (vec2(74.0, -20.0), 13.0, 4.2),
                    (vec2(-74.0, 17.0), 14.0, 4.8),
                    (vec2(-29.0, 36.0), 11.0, 3.2),
                    (vec2(32.0, -41.0), 12.0, 3.8),
                    (vec2(31.0, 38.0), 10.0, 2.8),
                ],
                bores: vec![],
                spin: 0.0,
            },
            // una caverna sola molto grande, con due stanze di lato e un pozzo in fondo
            Kind::Crypt => Plan {
                rooms: vec![
                    under(0.0, 0.0, 34.0, 12.5, 8),
                    under(-70.0, -26.0, 19.5, 9.0, 3),
                    room(58.0, -45.0, 23.0, 9.0),
                    room(-34.0, -75.0, 19.0, 10.5),
                ],
                ways: vec![
                    ramp(0, 0.0, 79.0, 13.0),
                    way(0, 1, 11.5, true),
                    way(0, 2, 12.5, false),
                    // la strettoia: in fila, con la sala grande come seconda uscita
                    way(1, 3, 6.5, false),
                    way(3, 0, 11.0, true),
                    ramp(2, 93.0, -83.0, 12.0),
                ],
                throats: vec![
                    (0, 285.0, GREAT),
                    (0, 175.0, PLAIN),
                    (0, 5.0, PLAIN),
                    (0, 128.0, SMALL),
                    (0, 50.0, SMALL),
                    (1, 225.0, PLAIN),
                    (1, 110.0, SMALL),
                    (2, 235.0, GREAT),
                    (2, 45.0, SMALL),
                    (3, 260.0, PLAIN),
                ],
                free: vec![],
                hills: vec![(vec2(47.0, 31.0), 17.0, 4.2), (vec2(-51.0, 29.0), 15.0, 3.4)],
                bores: vec![],
                spin: 0.0,
            },
        }
    }
}

fn unit(deg: f32) -> Vec2 {
    Vec2::from_angle(deg.to_radians())
}

impl Plan {
    /// Gira la pianta: l'ingresso, che era verso +y, guarda verso `dir`.
    pub fn turn(mut self, dir: Vec2) -> Plan {
        let q = Vec2::from_angle(dir.to_angle() - FRAC_PI_2);
        let by = q.to_angle().to_degrees();
        self.spin += q.to_angle();
        self.rooms.iter_mut().for_each(|r| r.at = q.rotate(r.at));
        for w in &mut self.ways {
            if let End::Out(p) = &mut w.to {
                *p = q.rotate(*p);
            }
        }
        self.throats.iter_mut().for_each(|l| l.1 += by);
        self.free.iter_mut().for_each(|l| (l.0, l.1) = (q.rotate(l.0), q.rotate(l.1)));
        self.hills.iter_mut().for_each(|h| h.0 = q.rotate(h.0));
        self
    }
    pub fn throat(&self, (k, a, size): (usize, f32, f32)) -> (Vec2, Vec2, f32) {
        let r = &self.rooms[k];
        // il cono si addossa alla parete
        let far = r.r - if r.deep > 0.0 { 0.6 + 1.9 * size } else { 1.4 };
        (r.at + unit(a) * far, -unit(a), size)
    }
    pub fn all_throats(&self) -> Vec<(Vec2, Vec2, f32)> {
        self.free.iter().copied().chain(self.throats.iter().map(|l| self.throat(*l))).collect()
    }
    /// I due capi di una galleria, sul bordo delle stanze, e quanto sono profondi.
    pub fn span(&self, w: &Way) -> (Vec2, Vec2, (f32, f32)) {
        let a = &self.rooms[w.from];
        let (to, r, deep) = match w.to {
            End::In(k) => (self.rooms[k].at, self.rooms[k].r, self.rooms[k].deep),
            End::Out(p) => (p, 1.0, 0.0),
        };
        let d = (to - a.at).normalize();
        (a.at + d * (a.r - 1.0), to - d * (r - 1.0), (a.deep, deep))
    }
    /// Lo scavo di una galleria: entra nelle stanze oltre i loro lobi, se no resterebbe un muro in mezzo.
    fn way(&self, w: &Way) -> Dig {
        let (a, b, deep) = self.span(w);
        let d = (b - a).normalize();
        let more = |k: usize| 0.5 + 0.13 * self.rooms[k].r;
        let end = if let End::In(k) = w.to { more(k) } else { 0.0 };
        Dig::Way { a: a - d * more(w.from), b: b + d * end, deep, wide: w.wide }
    }
    /// Gli scavi, nell'ordine stanze poi gallerie, e se restano scoperti. Coordinate del mondo.
    pub fn digs(&self, at: Vec2) -> Vec<(Dig, bool)> {
        let rooms = self.rooms.iter().filter(|r| r.deep > 0.0);
        let rooms = rooms.map(|r| (Dig::Room { at: at + r.at, r: r.r, deep: r.deep }, r.lid.is_none()));
        let ways = self.ways.iter().filter(|w| self.rooms[w.from].deep > 0.0).map(|w| {
            let Dig::Way { a, b, deep, wide } = self.way(w) else { unreachable!() };
            (Dig::Way { a: at + a, b: at + b, deep, wide }, !w.lid)
        });
        rooms.chain(ways).collect()
    }
    /// Le volte: dove sta il centro, di quanto è girata, com'è.
    pub fn lids(&self) -> Vec<(Vec2, f32, Lid)> {
        let mut out = vec![];
        for (k, r) in self.rooms.iter().enumerate() {
            let Some(n) = r.lid else { continue };
            // le colonne a metà raggio, sfalsate rispetto alle gallerie
            let ring = (0..n).map(|i| {
                let a = 25.0 + 360.0 * i as f32 / n as f32 + 9.0 * (i as f32 * 2.1).sin();
                unit(a) * r.r * (0.56 + 0.04 * (i as f32 * 1.7).cos())
            });
            let hole = |a: f32, far: f32, w: f32| (unit(a) * r.r * far, w);
            let holes = if n > 4 {
                // il cielo entra dal mezzo, e da due crolli più piccoli
                vec![hole(200.0, 0.06, 0.27 * r.r), hole(100.0, 0.80, 1.5), hole(320.0, 0.78, 1.9)]
            } else {
                vec![hole(70.0 + 50.0 * k as f32, 0.12, 0.20 * r.r)]
            };
            let lid =
                Lid { long: 0.0, wide: r.r * 1.08 + 1.8, deep: r.deep, posts: ring.collect(), holes, seed: k as u32 };
            out.push((r.at, -self.spin, lid));
        }
        for (k, w) in self.ways.iter().enumerate().filter(|w| w.1.lid) {
            let (a, b, _) = self.span(w);
            let (long, d) = (a.distance(b) * 0.5, (b - a).normalize());
            let wide = w.wide * 0.5 + 2.6;
            let lid = Lid {
                long: (long - wide * 0.35).max(0.5),
                wide,
                deep: 0.0,
                posts: vec![],
                holes: if long > 6.0 { vec![(vec2(long * 0.35, 0.6), 1.1)] } else { vec![] },
                seed: 20 + k as u32,
            };
            out.push(((a + b) * 0.5, -d.y.atan2(d.x), lid));
        }
        out
    }
    /// Quanto un punto è dentro il nido: metri dal bordo, positivi dentro. Il secondo dice se è una stanza.
    pub fn inside(&self, p: Vec2) -> (f32, bool) {
        let mut best = (f32::MIN, false);
        for r in &self.rooms {
            let (d, _) = Dig::Room { at: r.at, r: r.r, deep: 1.0 }.inside(p);
            if d > best.0 {
                best = (d, true);
            }
        }
        for w in &self.ways {
            let (d, _) = self.way(w).inside(p);
            if d > best.0 {
                best = (d, false);
            }
        }
        best
    }
    /// La strada più breve, di stanza in stanza, da `k` alla stanza centrale: i punti da toccare.
    pub fn home(&self, k: usize) -> Vec<Vec2> {
        let mut from = vec![None; self.rooms.len()];
        let mut todo = std::collections::VecDeque::from([0]);
        while let Some(i) = todo.pop_front() {
            for w in &self.ways {
                let End::In(j) = w.to else { continue };
                let next = if w.from == i {
                    j
                } else if j == i {
                    w.from
                } else {
                    continue;
                };
                if next != 0 && from[next].is_none() {
                    from[next] = Some((i, w));
                    todo.push_back(next);
                }
            }
        }
        let (mut at, mut out) = (k, vec![]);
        while let Some((next, w)) = from[at] {
            let (a, b, _) = self.span(w);
            out.extend(if w.from == at { [a, b] } else { [b, a] });
            at = next;
        }
        out.push(self.rooms[0].at);
        out
    }
    /// In che stanza sta un punto, o la più vicina.
    pub fn room_of(&self, p: Vec2) -> usize {
        let d = |k: &usize| self.rooms[*k].at.distance(p) - self.rooms[*k].r;
        (0..self.rooms.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap()
    }
    /// Distanza dal centro al punto più lontano.
    pub fn reach(&self) -> f32 {
        let rooms = self.rooms.iter().map(|r| r.at.length() + r.r);
        let ways = self.ways.iter().map(|w| self.span(w).1.length());
        rooms.chain(ways).fold(0.0, f32::max)
    }
    /// Angoli da lasciare liberi lungo il muro della stanza `k`: dove si aprono le gallerie, con mezza apertura.
    pub fn doors(&self, k: usize) -> Vec<(f32, f32)> {
        let r = &self.rooms[k];
        let open = |to: Vec2, w: f32| ((to - r.at).to_angle().rem_euclid(TAU), (w * 0.5 + 1.5) / r.r);
        self.ways
            .iter()
            .filter_map(|w| {
                let (a, b, _) = self.span(w);
                match w.to {
                    _ if w.from == k => Some(open(a, w.wide)),
                    End::In(j) if j == k => Some(open(b, w.wide)),
                    _ => None,
                }
            })
            .collect()
    }
}
