//! Il turno: la zona estratta a sorte, la discesa, i nidi da purificare e il montacarichi per andarsene.
//!
//! `Zone` è solo una pianta e costa niente: la mostra anche il tavolo del deposito. `World::shift` la costruisce
//! davvero, e può volerci qualche secondo.
use super::arms::Kit;
use super::mind::Mind;
use super::nest::Kind;
use super::outpost::{MIX, Spot};
use super::voxel::mat;
use super::{ARENA, DT, Ev, Input, Mode, Out, Rng, Snd, World, lair};
use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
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
const WAKE: f32 = 46.0;
/// Quanto terreno resta in piano attorno a un punto di interesse.
const FLAT: f32 = 10.0;
/// Da quanto vicino un punto di interesse conta come visitato.
const SEEN: f32 = 11.0;
/// La fonte di un sacello: quanta vita ha da dare, quanta al secondo, e da che distanza.
const FONT: (f32, f32, f32) = (140.0, 30.0, 2.9);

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
    /// I punti di interesse tra un nido e l'altro: dove, girati di quanto, che cosa.
    pub yards: Vec<(Vec2, f32, Spot)>,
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
        // il Grembo, che è il più grande, e gli altri due attorno
        let mut nests: Vec<Site> = vec![];
        let mut full: Vec<(Vec2, f32)> = vec![];
        for kind in [Kind::Womb, Kind::Crypt, Kind::Ossuary] {
            let mut best: Option<(f32, Site, Vec<(Vec2, f32)>)> = None;
            for _ in 0..160 {
                let s = Site { kind, at: spot(&mut r), dir: Vec2::from_angle(r.f() * TAU) };
                let f = footprint(&s);
                if !inside(&f, ARENA - 6.0) {
                    continue;
                }
                let free = gap(&f, &full).min(90.0);
                // lontani, ma non sempre il più lontano possibile: se no le zone si somigliano
                let score = free + 26.0 * r.f();
                if free > 34.0 && best.as_ref().is_none_or(|(b, ..)| score > *b) {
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
            let ok = away(a, 24.0, &full) && away(b, 18.0, &full) && a.distance(b) > 260.0;
            let far = a.distance(b) + 40.0 * r.f();
            if ok && ends.as_ref().is_none_or(|(d, ..)| far > *d) {
                ends = Some((far, a, b));
            }
        }
        let (_, land, lift) = ends?;
        full.extend([(land, 9.0), (lift, 9.0)]);
        // i punti di interesse: ognuno nel posto più isolato fra qualche tentativo, così riempiono i vuoti
        let mut yards: Vec<(Vec2, f32, Spot)> = vec![];
        let list =
            MIX.iter().flat_map(|(s, n)| (0..*n).map(move |k| if let Spot::Yard(_) = s { Spot::Yard(k) } else { *s }));
        // uno vicino a dove si atterra, con dentro il primo pezzo da trovare
        let mut near = Some(land);
        for (k, s) in list.enumerate() {
            let mut best: Option<(f32, Vec2)> = None;
            for _ in 0..120 {
                let p = match near.filter(|_| s == Spot::Pod) {
                    Some(c) => c + Vec2::from_angle(r.f() * TAU) * (28.0 + 26.0 * r.f()),
                    None => spot(&mut r) * 0.97,
                };
                let free = gap(&[(p, 0.0)], &full).min(60.0);
                if free > FLAT + 4.0 && p.abs().max_element() < ARENA - 16.0 && best.is_none_or(|(b, _)| free > b) {
                    best = Some((free, p));
                }
            }
            let Some((_, p)) = best else {
                // senza il primo pezzo vicino la pianta non vale
                if near.is_some() && s == Spot::Pod {
                    return None;
                }
                continue;
            };
            if s == Spot::Pod {
                near = None;
            }
            full.push((p, FLAT));
            yards.push((p, r.f() * TAU + k as f32, s));
        }
        let mut hills = vec![];
        for _ in 0..900 {
            let (p, wide) = (spot(&mut r), 9.0 + 16.0 * r.f());
            if hills.len() < 34 && away(p, wide + 3.0, &full) {
                full.push((p, wide));
                hills.push((p, wide, 0.9 + 0.17 * wide * (0.6 + 0.7 * r.f())));
            }
        }
        (yards.len() > 14).then_some(Zone { seed, nests, yards, hills, land, lift })
    }
    /// Quanto il terreno deve restare in piano in un punto, 0..1: nidi, punti di interesse, atterraggio e montacarichi.
    fn calm(&self) -> impl Fn(Vec2) -> f32 {
        let mut round: Vec<(Vec2, f32, f32)> = vec![(self.land, 7.0, 10.0), (self.lift, 9.0, 12.0)];
        round.extend(self.nests.iter().flat_map(footprint).map(|(p, r)| (p, r + 7.0, 22.0)));
        round.extend(self.yards.iter().map(|y| (y.0, FLAT, 9.0)));
        // una griglia rada dice quali cerchi contano dove: sono centinaia, e i punti più di un milione
        const S: f32 = 24.0;
        let near = move |c: (i32, i32)| -> Vec<(Vec2, f32, f32)> {
            let m = vec2(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * S;
            round.iter().copied().filter(|(p, r, f)| p.distance(m) < r + f + S * 0.71).collect()
        };
        let n = (super::soil::HALF / S).ceil() as i32 + 1;
        let cells: Vec<_> = (0..4 * n * n).map(|i| near((i % (2 * n) - n, i / (2 * n) - n))).collect();
        move |p| {
            let c = (p / S).floor().as_ivec2() + n;
            let list = &cells[(c.x + c.y * 2 * n) as usize];
            list.iter().map(|(q, r, f)| 1.0 - (p.distance(*q) - r) / f).fold(0.0, f32::max).min(1.0)
        }
    }
    /// Quanti nidi di un tipo.
    pub fn count(&self, kind: Kind) -> usize {
        self.nests.iter().filter(|n| n.kind == kind).count()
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
    /// Quali punti di interesse hanno già svegliato i loro nemici, e quali sono stati visitati.
    pub camps: Vec<bool>,
    pub seen: Vec<bool>,
    /// Quanta vita resta da dare alla fonte di ogni sacello; zero per tutto il resto.
    pub wells: Vec<f32>,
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
        w.soil.roll(zone.seed % 5000 + 40, zone.calm());
        for (at, wide, high) in &zone.hills {
            w.soil.raise(*at, *wide, *high);
        }
        for n in &zone.nests {
            if quit() {
                return None;
            }
            w.spawn_nest(n.kind, vec3(n.at.x, 0.0, n.at.y), vec3(n.dir.x, 0.0, n.dir.y));
        }
        for (at, turn, spot) in &zone.yards {
            let (mid, q) = (vec3(at.x, 0.0, at.y), Quat::from_rotation_y(*turn));
            if *spot == Spot::Gorge {
                w.lone_throat(mid, q * Vec3::Z, super::throat::PLAIN);
            }
            for (off, yaw, g) in spot.build(zone.seed % 1000) {
                let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                let yaw = turn + yaw;
                let foot = (g.origin + half).with_y(0.0);
                w.add(mid + q * vec3(off.x, 0.0, off.y) - Quat::from_rotation_y(yaw) * foot, yaw, g);
            }
        }
        w.lay();
        w.stash(&zone);
        super::supply::warm();
        w.stock(&zone);
        // il montacarichi si difende per un minuto intero: due casse, da una parte e dall'altra
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = zone.lift + Vec2::new(7.0 * side, 2.0);
            w.leave_box(w.soil.on(vec3(at.x, 0.0, at.y)), k as f32 * 2.6 + 0.3);
        }
        let (to, zone_land) = (zone.lift - zone.land, zone.land);
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = w.soil.on(vec3(zone.land.x + 1.6 * i as f32, 0.0, zone.land.y)) + Vec3::Y * HIGH;
            (p.prev, p.vel, p.drop, p.grounded) = (p.pos, Vec3::Y * FALL, true, false);
            p.yaw = (-to.x).atan2(-to.y);
            p.kit.endless = false;
        }
        w.shift = Some(Shift {
            camps: vec![false; zone.yards.len()],
            seen: vec![false; zone.yards.len()],
            wells: zone.yards.iter().map(|y| if y.2 == Spot::Shrine { FONT.0 } else { 0.0 }).collect(),
            zone,
            phase: Phase::Work,
            next: 40.0,
            spares: SPARES,
            down: None,
            time: 0.0,
        });
        // la prima ricerca delle strade guarda tutta la zona: meglio qui che al primo passo
        let start = w.soil.on(vec3(zone_land.x, 0.0, zone_land.y));
        w.paths.update([start].into_iter(), &w.props, 0);
        (!quit()).then_some(w)
    }

    /// Toglie le strutture con cui nasce un mondo.
    pub fn clear(&mut self) {
        for p in std::mem::take(&mut self.props) {
            self.phys.remove_collider(p.collider.unwrap());
        }
    }

    pub fn cleansed(&self) -> usize {
        self.nests.iter().filter(|n| n.pure.is_some() && !n.lone()).count()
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
            let p = self.soil.on(c + vec3(a.cos(), 0.0, a.sin()) * (50.0 + 14.0 * self.rng.f()));
            let ok = p.x.abs().max(p.z.abs()) < ARENA - 4.0
                && self.nests.iter().all(|n| n.pure.is_some() || n.inside(p) < -5.0)
                && self.soil.slope(p).length() < 0.45
                && self.props.probe(p, 2.5, 0.1, 1.2).is_none();
            ok.then_some(p)
        })
    }
    /// Un gruppo che nasce attorno a un punto, con in testa `mind`: di guardia, di pattuglia, o già a caccia.
    pub(super) fn party(&mut self, at: Vec3, flayed: usize, fleas: usize, mind: Mind) {
        let d = self.players[0].pos - at;
        let yaw = (-d.x).atan2(-d.z);
        for i in 0..flayed + fleas {
            let a = i as f32 * 2.4;
            let mut p = self.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * 1.15 * (i as f32).sqrt());
            for _ in 0..8 {
                let Some((push, _)) = self.probe_props(p) else { break };
                p = self.soil.on(p + push * 1.2);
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
        self.props.probe(p, 0.8, 0.1, 1.2)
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
                self.unlimb(0);
                self.players[0].limp = None;
                let p = &mut self.players[0];
                p.pos.y += HIGH;
                (p.prev, p.vel) = (p.pos, Vec3::Y * FALL);
                (p.hp, p.drop, p.grounded, p.since_hurt) = (100.0, true, false, 99.0);
                // il ricambio arriva con le scorte piene
                p.kit = Kit::default();
                p.kit.endless = false;
            }
        }

        // chi sta in un punto di interesse compare quando ci si avvicina, e la prima visita si annuncia
        for k in 0..s.camps.len() {
            let (at, turn, spot) = s.zone.yards[k];
            let near = at.distance(vec2(here.x, here.z));
            let at = self.soil.on(vec3(at.x, 0.0, at.y));
            if !s.camps[k] && near < WAKE && here.y - at.y < 14.0 {
                s.camps[k] = true;
                let (flayed, fleas, junk) = spot.guards(k);
                let front = Quat::from_rotation_y(turn) * Vec3::Z;
                // il rigattiere sta dove c'è roba da portarsi via
                for _ in 0..junk {
                    let p = self.clear_spot(self.soil.on(at + front * 4.4));
                    self.spawn_hoarder(p, turn, Mode::Fight);
                }
                if flayed + fleas > 0 {
                    self.party(
                        at + front * if spot == Spot::Gorge { 7.0 } else { 3.0 },
                        flayed,
                        fleas,
                        Mind::default(),
                    );
                }
            }
            if near > SEEN || s.down.is_some() || (here.y - at.y).abs() > 6.0 {
                continue;
            }
            if !s.seen[k] {
                s.seen[k] = true;
                out.ev.push(Ev::Label(spot.name().into()));
            }
            // la fonte cura solo finché ne ha
            let p = &mut self.players[0];
            if s.wells[k] > 0.0 && near < FONT.2 && p.hp > 0.0 && p.hp < 100.0 {
                let give = (FONT.1 * DT).min(100.0 - p.hp).min(s.wells[k]);
                p.hp += give;
                s.wells[k] -= give;
                if s.wells[k] <= 0.0 {
                    out.ev.push(Ev::Label("La fonte si è esaurita".into()));
                    out.ev.push(Ev::Sound(Snd::Steam, at, 0.6));
                } else if self.tick % 30 == 0 {
                    out.ev.push(Ev::Sound(Snd::Bell, at, 0.15));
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
            let busy = self.nests.iter().any(|n| n.pure.is_none() && !n.lone() && n.inside(here) > -3.0);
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
