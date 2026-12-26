//! Il turno: la zona estratta a sorte, la discesa, i nidi da purificare e il montacarichi per andarsene.
//!
//! `Zone` è solo una pianta e costa niente: la mostra anche il tavolo del deposito. `World::shift` la costruisce
//! davvero, e può volerci qualche secondo.
use super::arms::Kit;
use super::mind::Mind;
use super::nest::Kind;
use super::voxel::{Grid, mat};
use super::{ARENA, DT, Ev, Input, Mode, Out, Rng, Snd, World, lair, prop};
use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};

/// Nidi da purificare perché il turno conti come finito. Gli altri sono in più.
pub const GOAL: usize = 2;
/// Quante volte si può essere rimandati giù dopo essere caduti.
pub const SPARES: u32 = 3;
/// Secondi tra la chiamata e l'arrivo del montacarichi, e da che distanza si può chiamare.
pub const WAIT: f32 = 60.0;
pub const REACH: f32 = 4.5;
/// Oltre questa distanza dal montacarichi l'attesa si ferma.
pub const STAY: f32 = 28.0;
/// Mezzo lato della piattaforma, e quanto bisogna starci sopra perché parta.
pub const DECK: f32 = 2.1;
pub const HOLD: f32 = 2.0;
/// Quanto dura la salita che chiude il turno.
pub const RISE: f32 = 4.0;
/// Da che altezza e a che velocità si arriva.
const HIGH: f32 = 46.0;
const FALL: f32 = -30.0;
/// Secondi a terra prima di essere rimandati giù.
pub const DOWN: f32 = 2.8;
/// Nemici vivi oltre i quali non ne arrivano altri da fuori: di norma, e mentre si aspetta il montacarichi.
const CROWD: (usize, usize) = (12, 30);
/// E mai più di così in tutto.
const FULL: usize = 42;
/// Un cantiere si sveglia quando qualcuno arriva fin qui: appena oltre la foschia.
const WAKE: f32 = 40.0;

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: Kind,
    pub at: Vec2,
    pub dir: Vec2,
}

/// La pianta di una zona. Coordinate in metri dal centro, viste dall'alto (x, z).
#[derive(Clone, Debug)]
pub struct Zone {
    pub seed: u32,
    pub nests: Vec<Site>,
    /// Cantieri abbandonati: dove, girati di quanto, quale gruppo di strutture.
    pub yards: Vec<(Vec2, f32, usize)>,
    pub hills: Vec<(Vec2, f32, f32)>,
    /// Dove si atterra e dove arriva il montacarichi.
    pub land: Vec2,
    pub lift: Vec2,
}

/// I cerchi che un nido occupa, per tenergli lontano il resto.
fn footprint(s: &Site) -> Vec<(Vec2, f32)> {
    let p = s.kind.plan().turn(s.dir);
    let rooms = p.rooms.iter().map(|r| (r.at, r.r));
    let hills = p.hills.iter().map(|h| (h.0, h.1));
    let ways = p.ways.iter().flat_map(|w| {
        let (a, b, _) = p.span(w);
        [0.0, 0.33, 0.67, 1.0].map(|t| (a.lerp(b, t), w.wide * 0.5 + 1.0))
    });
    rooms.chain(hills).chain(ways).map(|(q, r)| (s.at + q, r)).collect()
}
/// Metri liberi tra due gruppi di cerchi.
fn gap(a: &[(Vec2, f32)], b: &[(Vec2, f32)]) -> f32 {
    a.iter().flat_map(|(p, r)| b.iter().map(move |(q, s)| p.distance(*q) - r - s)).fold(f32::MAX, f32::min)
}
fn inside(a: &[(Vec2, f32)], edge: f32) -> bool {
    a.iter().all(|(p, r)| p.abs().max_element() + r < edge)
}

impl Zone {
    pub fn roll(seed: u32) -> Zone {
        // qualche pianta non riesce: si riprova, sempre nello stesso modo per lo stesso seme
        (0..50).find_map(|k| Zone::attempt(seed, seed as u64 * 64 + k)).expect("nessuna pianta possibile")
    }
    fn attempt(seed: u32, luck: u64) -> Option<Zone> {
        let mut r = Rng::new(luck + 1);
        (0..8).for_each(|_| _ = r.f());
        let spot = |r: &mut Rng| vec2(r.s(), r.s()) * (ARENA - 8.0);
        // sempre un Grembo, che è il più grande, e gli altri più piccoli attorno
        let last = if r.f() < 0.5 { Kind::Ossuary } else { Kind::Crypt };
        let mut nests: Vec<Site> = vec![];
        let mut full: Vec<(Vec2, f32)> = vec![];
        for kind in [Kind::Womb, Kind::Ossuary, Kind::Crypt, last] {
            let mut best: Option<(f32, Site, Vec<(Vec2, f32)>)> = None;
            for _ in 0..90 {
                let s = Site { kind, at: spot(&mut r), dir: Vec2::from_angle(r.f() * TAU) };
                let f = footprint(&s);
                if !inside(&f, ARENA - 6.0) {
                    continue;
                }
                let free = gap(&f, &full).min(45.0);
                // lontani, ma non sempre il più lontano possibile: se no le zone si somigliano
                let score = free + 26.0 * r.f();
                if free > 20.0 && best.as_ref().is_none_or(|(b, ..)| score > *b) {
                    best = Some((score, s, f));
                }
            }
            let (_, s, f) = best?;
            nests.push(s);
            full.extend(f);
        }
        let away = |p: Vec2, far: f32, full: &[(Vec2, f32)]| gap(&[(p, 0.0)], full) > far;
        // si scende e si riparte da due capi diversi
        let mut ends: Option<(f32, Vec2, Vec2)> = None;
        for _ in 0..600 {
            let (a, b) = (spot(&mut r), spot(&mut r));
            let ok = away(a, 24.0, &full) && away(b, 18.0, &full) && a.distance(b) > 120.0;
            let far = a.distance(b) + 40.0 * r.f();
            if ok && ends.as_ref().is_none_or(|(d, ..)| far > *d) {
                ends = Some((far, a, b));
            }
        }
        let (_, land, lift) = ends?;
        full.extend([(land, 9.0), (lift, 9.0)]);
        let mut yards = vec![];
        for _ in 0..500 {
            let p = spot(&mut r);
            if yards.len() < 8 && away(p, 9.0, &full) {
                full.push((p, 13.0));
                yards.push((p, r.f() * TAU, yards.len() % YARDS));
            }
        }
        let mut hills = vec![];
        for _ in 0..500 {
            let (p, wide) = (spot(&mut r), 6.0 + 9.0 * r.f());
            if hills.len() < 16 && away(p, wide + 2.0, &full) {
                full.push((p, wide));
                hills.push((p, wide, 0.7 + 0.13 * wide * (0.6 + 0.7 * r.f())));
            }
        }
        (yards.len() > 3).then_some(Zone { seed, nests, yards, hills, land, lift })
    }
    /// Quanti nidi di un tipo.
    pub fn count(&self, kind: Kind) -> usize {
        self.nests.iter().filter(|n| n.kind == kind).count()
    }
}

const YARDS: usize = 5;
/// Un gruppo di strutture lasciate a metà: dove rispetto al centro, girate di quanto, che cosa.
fn yard(k: usize, seed: u32) -> Vec<(Vec2, f32, Grid)> {
    let wall = |len: f32, holes: &[(f32, f32, f32, f32)], s: u32| prop::brick_wall(len, 3.4, holes, seed + s);
    let door = [(1.4, 2.7, -1.0, 2.3)];
    match k {
        0 => vec![
            (vec2(0.0, -4.2), 0.0, wall(8.0, &[(1.6, 2.9, -1.0, 2.3), (5.0, 6.2, 1.2, 2.3)], 1)),
            (vec2(5.4, 0.0), PI * 0.5, wall(5.6, &door, 2)),
            (vec2(-2.4, 1.6), 0.2, prop::shed()),
            (vec2(2.0, 4.8), 0.5, prop::container()),
        ],
        1 => vec![
            (vec2(0.0, 0.0), 0.3, prop::tower()),
            (vec2(-6.0, 1.8), 0.9, prop::container()),
            (vec2(-6.4, -2.0), 1.4, prop::container()),
            (vec2(5.6, -2.0), -0.3, wall(4.8, &[], 3)),
            (vec2(4.8, 4.4), 0.1, prop::sandbox()),
        ],
        2 => vec![
            (vec2(-3.4, 0.0), 0.0, prop::portal()),
            (vec2(3.4, 0.6), 0.25, prop::portal()),
            (vec2(0.0, -6.0), 0.1, wall(6.4, &door, 4)),
            (vec2(6.4, 5.4), 0.7, prop::container()),
        ],
        3 => vec![
            (vec2(0.0, -1.0), 0.1, prop::greenhouse()),
            (vec2(-5.6, 0.6), 1.2, prop::greenhouse()),
            (vec2(5.2, -1.8), PI * 0.5, wall(6.4, &door, 5)),
            (vec2(0.6, 5.0), 0.0, prop::shed()),
        ],
        _ => vec![
            (vec2(-3.8, -3.0), 0.0, wall(6.4, &door, 6)),
            (vec2(-7.0, 1.6), PI * 0.5, wall(6.4, &[(3.0, 4.2, 1.1, 2.1)], 7)),
            (vec2(4.8, 0.0), 0.6, prop::tower()),
            (vec2(-1.6, 3.4), 0.3, prop::sandbox()),
        ],
    }
}

/// Come è finito il turno.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    /// Ripartito col montacarichi.
    Left,
    /// Caduto senza più ricambi.
    Lost,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Si gira la zona.
    Work,
    /// Montacarichi chiamato: secondi che mancano.
    Called(f32),
    /// È a terra: da quanto qualcuno ci sta sopra.
    Here(f32),
    /// Sale con chi gioca.
    Rise(f32),
    Done(End),
}

pub struct Shift {
    pub zone: Zone,
    pub phase: Phase,
    /// Quali cantieri hanno già svegliato i loro nemici.
    pub camps: Vec<bool>,
    /// Secondi al prossimo gruppo che arriva da fuori.
    next: f32,
    pub spares: u32,
    /// Secondi prima di essere rimandati giù.
    pub down: Option<f32>,
    pub time: f32,
}
impl Shift {
    /// Quota della piattaforma sopra il terreno.
    pub fn deck(&self) -> f32 {
        match self.phase {
            Phase::Work => 200.0,
            // gli ultimi secondi si vede scendere, e frena arrivando
            Phase::Called(t) => 60.0 * (t / 7.0).min(1.0).powi(2) + if t > 7.0 { 200.0 } else { 0.0 },
            Phase::Here(_) => 0.0,
            Phase::Rise(t) => 1.6 * t * t,
            Phase::Done(End::Left) => 1.6 * RISE * RISE,
            Phase::Done(End::Lost) => 200.0,
        }
    }
    pub fn riding(&self) -> bool {
        matches!(self.phase, Phase::Rise(_) | Phase::Done(_))
    }
}

impl World {
    /// Costruisce una zona. Con `stop` si abbandona a metà: chi gioca ne ha già scelta un'altra.
    pub fn shift(zone: Zone, players: usize, stop: &AtomicBool) -> Option<World> {
        let quit = || stop.load(Ordering::Relaxed);
        let mut w = World::new(players);
        w.clear();
        lair::warm(zone.nests.iter().flat_map(|n| n.kind.plan().turn(n.dir).lids()).map(|l| l.2).collect());
        for (at, wide, high) in &zone.hills {
            w.soil.raise(*at, *wide, *high);
        }
        for n in &zone.nests {
            if quit() {
                return None;
            }
            w.spawn_nest(n.kind, vec3(n.at.x, 0.0, n.at.y), vec3(n.dir.x, 0.0, n.dir.y));
        }
        for (at, turn, kind) in &zone.yards {
            let q = Quat::from_rotation_y(*turn);
            for (off, yaw, g) in yard(*kind, zone.seed % 1000) {
                let mid = vec3(at.x, 0.0, at.y) + q * vec3(off.x, 0.0, off.y);
                let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                let yaw = turn + yaw;
                w.add(mid - Quat::from_rotation_y(yaw) * (g.origin + half).with_y(0.0), yaw, g);
            }
        }
        w.lay();
        let yards: Vec<Vec3> = zone.yards.iter().map(|y| vec3(y.0.x, 0.0, y.0.y)).collect();
        w.stash(vec3(zone.land.x, 0.0, zone.land.y), &yards, zone.seed);
        super::supply::warm();
        w.stock(&yards);
        // il montacarichi si difende per un minuto intero: due casse, da una parte e dall'altra
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = zone.lift + Vec2::new(7.0 * side, 2.0);
            w.leave_box(w.soil.on(vec3(at.x, 0.0, at.y)), k as f32 * 2.6 + 0.3);
        }
        let (to, zone_land) = (zone.lift - zone.land, zone.land);
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = vec3(zone.land.x + 1.6 * i as f32, HIGH, zone.land.y);
            (p.prev, p.vel, p.drop, p.grounded) = (p.pos, Vec3::Y * FALL, true, false);
            p.yaw = (-to.x).atan2(-to.y);
            p.kit.endless = false;
        }
        w.shift = Some(Shift {
            camps: vec![false; zone.yards.len()],
            zone,
            phase: Phase::Work,
            next: 40.0,
            spares: SPARES,
            down: None,
            time: 0.0,
        });
        // la prima ricerca delle strade guarda tutta la zona: meglio qui che al primo passo
        w.paths.update([vec3(zone_land.x, 0.0, zone_land.y)].into_iter(), &w.props, 0);
        (!quit()).then_some(w)
    }

    /// Toglie le strutture con cui nasce un mondo.
    pub(super) fn clear(&mut self) {
        for p in std::mem::take(&mut self.props) {
            self.phys.remove_collider(p.collider.unwrap());
        }
    }

    pub fn cleansed(&self) -> usize {
        self.nests.iter().filter(|n| n.pure.is_some()).count()
    }
    fn alive(&self) -> usize {
        // chi pascola lontano e non sa niente non conta: non sta dando fastidio a nessuno
        let busy = |m: &Mind| m.aware() || m.roams;
        self.pack.iter().filter(|f| busy(&f.mind)).count()
            + self.miracles.giants.len()
            + self.hoard.iter().filter(|h| busy(&h.mind)).count() * 3
            + self.fleas.iter().filter(|f| busy(&f.mind)).count()
    }

    /// Un punto fuori dalla vista di chi gioca, in piano, libero e lontano dai nidi.
    fn offstage(&mut self) -> Option<Vec3> {
        let c = self.players[0].pos;
        (0..30).find_map(|_| {
            let a = self.rng.f() * TAU;
            let p = c + vec3(a.cos(), 0.0, a.sin()) * (42.0 + 10.0 * self.rng.f());
            let ok = p.x.abs().max(p.z.abs()) < ARENA - 4.0
                && self.nests.iter().all(|n| n.pure.is_some() || n.inside(p) < -5.0)
                && self.soil.even(p, 2.5)
                && !self.props.iter().any(|w| w.probe(p.with_y(0.0), 2.5, 0.1, 1.2).is_some());
            ok.then(|| p.with_y(0.0))
        })
    }
    /// Un gruppo che nasce attorno a un punto, con in testa `mind`: di guardia, di pattuglia, o già a caccia.
    pub(super) fn party(&mut self, at: Vec3, flayed: usize, fleas: usize, mind: Mind) {
        let d = self.players[0].pos - at;
        let yaw = (-d.x).atan2(-d.z);
        for i in 0..flayed + fleas {
            let a = i as f32 * 2.4;
            let mut p = at + vec3(a.cos(), 0.0, a.sin()) * 1.15 * (i as f32).sqrt();
            for _ in 0..8 {
                let Some((push, _)) = self.probe_props(p) else { break };
                p += push * 1.2;
            }
            if i < flayed {
                self.spawn_flayed(p, yaw, Mode::Fight);
                self.pack.last_mut().unwrap().mind = mind.clone();
            } else {
                let i = self.spawn_flea(p, yaw, Mode::Fight);
                self.fleas[i].mind = mind.clone();
            }
        }
    }
    fn probe_props(&self, p: Vec3) -> Option<(Vec3, usize)> {
        self.props.iter().filter_map(|w| w.probe(p, 0.8, 0.1, 1.2)).max_by_key(|h| h.1)
    }

    pub(super) fn run_shift(&mut self, inputs: &[Input], out: &mut Out) {
        let Some(mut s) = self.shift.take() else { return };
        self.manage(&mut s, inputs, out);
        self.shift = Some(s);
    }

    fn manage(&mut self, s: &mut Shift, inputs: &[Input], out: &mut Out) {
        if let Phase::Done(_) = s.phase {
            return;
        }
        s.time += DT;
        self.arrive(out);
        let lift = self.soil.on(vec3(s.zone.lift.x, 0.0, s.zone.lift.y));
        let here = self.players[0].pos;
        let far = (here - lift).with_y(0.0).length();
        let hand = inputs.first().is_some_and(|i| i.hand);

        // a terra: si torna giù dal cielo nello stesso punto, finché ci sono ricambi
        if self.players[0].hp <= 0.0 && s.down.is_none() {
            s.down = Some(DOWN);
            let c = here + Vec3::Y;
            for (m, up) in [(mat::SUIT, 0.0), (mat::ARMOR, 0.3), (mat::STRIPE, -0.3), (mat::STEEL, 0.5)] {
                let cells = (0..16).map(|k| (c + vec3((k as f32).sin() * 0.3, up, (k as f32).cos() * 0.3), m));
                out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.07, dir: Vec3::Y, force: 7.0 });
            }
            out.ev.push(Ev::Burst(c));
            out.ev.push(Ev::Sound(Snd::Glass, c, 1.0));
            out.ev.push(Ev::Label(match s.spares {
                0 => "Eri l'ultimo ricambio".into(),
                1 => "Sei a pezzi: arriva l'ultimo ricambio".into(),
                n => format!("Sei a pezzi: arriva un ricambio, ne restano {}", n - 1),
            }));
        }
        if let Some(t) = s.down.as_mut() {
            *t -= DT;
            if *t <= 0.0 {
                s.down = None;
                if s.spares == 0 {
                    s.phase = Phase::Done(End::Lost);
                    return;
                }
                s.spares -= 1;
                let p = &mut self.players[0];
                p.pos.y += HIGH;
                (p.prev, p.vel) = (p.pos, Vec3::Y * FALL);
                (p.hp, p.drop, p.grounded, p.since_hurt) = (100.0, true, false, 99.0);
                // il ricambio arriva con le scorte piene
                p.kit = Kit::default();
                p.kit.endless = false;
            }
        }

        // chi sorveglia i cantieri si sveglia quando ci si avvicina
        for k in 0..s.camps.len() {
            let (at, _, kind) = s.zone.yards[k];
            if !s.camps[k] && here.y < 12.0 && at.distance(vec2(here.x, here.z)) < WAKE {
                s.camps[k] = true;
                let at = vec3(at.x, 0.0, at.y);
                // il rigattiere sta dove c'è roba da portarsi via
                if kind == 1 {
                    self.spawn_hoarder(at + vec3(0.0, 0.0, 3.4), 0.0, Mode::Fight);
                    self.party(at, 0, 10, Mind::default());
                } else {
                    let (big, small) = [(3, 9), (4, 13), (6, 20)][(k + kind) % 3];
                    self.party(at, big, small, Mind::default());
                }
            }
        }
        // e ogni tanto arriva qualcuno da fuori
        s.next -= DT;
        let siege = matches!(s.phase, Phase::Called(_) | Phase::Here(_));
        if s.next < 0.0 && s.down.is_none() {
            let most = if siege { CROWD.1 } else { CROWD.0 };
            s.next = if siege { 9.0 } else { 35.0 + 25.0 * self.rng.f() };
            // dentro un nido ci pensano già le gole
            let busy = self.nests.iter().any(|n| n.pure.is_none() && n.inside(here) > -3.0);
            if self.alive() < most
                && !busy
                && let Some(at) = self.offstage()
            {
                // di solito è una pattuglia che non sa niente; mentre si aspetta il montacarichi sanno dove andare
                let mind = if siege { Mind::awake() } else { Mind::patrol() };
                // piccole, medie, e ogni tanto una folla vera
                let (big, small) = match self.rng.f() {
                    _ if siege => (3, 9),
                    r if r < 0.35 => (2, 6),
                    r if r < 0.70 => (3, 11),
                    _ => (6, 22),
                };
                let room = FULL.saturating_sub(self.alive());
                let small = small.min(room);
                self.party(at, big.min(room - small), small, mind);
                // dopo una folla si tira il fiato
                s.next += if siege { 0.0 } else { (big + small) as f32 };
                if siege {
                    out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
                }
            }
        }

        // il montacarichi
        match &mut s.phase {
            Phase::Work if hand && far < REACH && s.down.is_none() => {
                s.phase = Phase::Called(WAIT);
                s.next = 4.0;
                out.ev.push(Ev::Sound(Snd::Bell, lift, 1.0));
                out.ev.push(Ev::Label("Montacarichi in arrivo: resta qui e tieni la posizione".into()));
            }
            Phase::Called(t) => {
                let was = *t;
                if far < STAY {
                    *t -= DT;
                }
                if was >= 7.0 && *t < 7.0 {
                    out.ev.push(Ev::Sound(Snd::Winch, lift, 1.0));
                }
                if *t <= 0.0 {
                    s.phase = Phase::Here(0.0);
                    out.ev.push(Ev::Thud(lift, 8.0));
                    out.ev.push(Ev::Sound(Snd::Metal, lift, 1.0));
                    out.ev.push(Ev::Label("Montacarichi a terra: sali".into()));
                }
            }
            Phase::Here(t) => {
                let on = (here - lift).abs();
                let on = on.x.max(on.z) < DECK && on.y < 1.0 && s.down.is_none();
                *t = if on { *t + DT } else { 0.0 };
                if *t > HOLD {
                    s.phase = Phase::Rise(0.0);
                    self.players[0].drop = true; // da qui non lo tocca più nessuno
                    out.ev.push(Ev::Sound(Snd::Winch, lift, 1.0));
                }
            }
            Phase::Rise(t) => {
                *t += DT;
                let (done, up) = (*t >= RISE, 1.6 * *t * *t);
                for p in &mut self.players {
                    p.prev = p.pos;
                    p.pos.y = lift.y + up;
                    p.vel = Vec3::ZERO;
                }
                if done {
                    s.phase = Phase::Done(End::Left);
                }
            }
            _ => {}
        }
    }

    /// Chi scende dal cielo tocca terra: cratere, polvere, e chi c'era sotto non c'è più.
    fn arrive(&mut self, out: &mut Out) {
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if !p.drop || !p.grounded || p.hp <= 0.0 {
                continue;
            }
            let at = p.pos;
            self.blast(at + Vec3::Y * 0.3, out);
            let p = &mut self.players[i];
            (p.drop, p.vel, p.since_hurt, p.grounded) = (false, Vec3::ZERO, 99.0, true);
            out.ev.push(Ev::Landed(at));
            out.ev.push(Ev::Thud(at, 14.0));
        }
    }
}
