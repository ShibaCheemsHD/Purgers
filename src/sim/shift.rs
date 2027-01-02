//! Il turno: la zona estratta a sorte, la discesa, i nidi da purificare e il montacarichi per andarsene.
//!
//! `Zone` è solo una pianta e costa niente: la mostra anche il tavolo del deposito. `World::shift` la costruisce
//! davvero, e può volerci qualche secondo.
use super::arms::Kit;
use super::otre;
use super::mind::Mind;
use super::nest::Kind;
use super::flora;
use super::meadow::Meadow;
use super::outpost::{MIX, Spot};
use super::places::Place;
use super::scape::{Biome, Cover, Plan, Ring};
use super::voxel::mat;
use super::war::Work;
use super::gloom::{LINE, depth, hold};
use super::{DT, Ev, Input, Mode, Out, Rng, Snd, World, lair};
use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

/// Il giro della creatura attorno alla zona, e quanto spazio le serve da ogni parte: lì non cresce nessun nido, e non si
/// atterra né si riparte.
pub const TRACK: (f32, f32) = (230.0, 94.0);
/// Quanto lontano da chi atterra comincia il suo giro, in radianti: se ne vede la sagoma appena giù.
const LEAD: f32 = 0.75;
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
/// L'Aquilone aspetta il sì di Marco: finché è falso non accompagna le pattuglie.
const KITES: bool = false;
/// Secondi a terra prima di essere rimandati giù.
pub const DOWN: f32 = 2.8;
/// Mentre si aspetta il montacarichi: svegli oltre i quali non ne arrivano altri, e secondi tra un branco e l'altro.
pub(super) const SIEGE: (usize, f32) = (50, 5.8);
pub(super) const SQUAD: (usize, usize) = (9, 6);
/// Le pattuglie: quante girano per la mappa, a che passo, e da che distanza prendono corpo, oltre la foschia.
const BANDS: usize = 130;
const MARCH: f32 = 1.5;
/// Fin dove uno sparo dà corpo a una pattuglia o alle guardie di un posto.
const RANGE: f32 = 170.0;
const MEET: f32 = 74.0;
/// Si scende e si riparte almeno così dentro la linea del buio.
const SHORE: f32 = -120.0;
/// Chi sente sparare arriva: da quanto lontano, a che passo, ogni quanti secondi una pattuglia, e svegli oltre i quali basta così.
const EARSHOT: f32 = 230.0;
const RUSH: f32 = 7.0;
/// Più vicina di così una pattuglia senza corpo non viene: da qui in poi si vedrebbe che è una sagoma.
const BAY: f32 = 48.0;
const RALLY: (f32, usize) = (11.0, 45);
/// Ogni quanti secondi un nido ancora vivo manda fuori una pattuglia al posto di quelle cadute.
const BROOD: f32 = 16.0;
/// Da quanti scorticati e pulci è fatta una pattuglia: piccola, media, grande.
const SIZES: [(usize, usize); 3] = [(5, 7), (10, 9), (15, 13)];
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
    /// Quale paese pesa di più: ci sono tutti e tre in ogni zona.
    pub biome: Biome,
    /// Il centro del borgo.
    pub town: Vec2,
    /// Dove sta il bosco.
    pub cover: Cover,
    pub nests: Vec<Site>,
    /// I punti di interesse tra un nido e l'altro: dove, girati di quanto, che cosa.
    pub yards: Vec<(Vec2, f32, Spot)>,
    pub hills: Vec<(Vec2, f32, f32)>,
    /// Il giro che fa la creatura, da dove comincia. Vuoto se in questa zona non c'è.
    pub route: Vec<Vec2>,
    /// Dove si atterra e dove arriva il montacarichi.
    pub land: Vec2,
    pub lift: Vec2,
    /// Quanto è dura, da 1 in su: vedi `quest::RANKS`.
    pub rank: u32,
    /// Che missione ci si fa.
    pub brief: super::quest::Brief,
}

/// I nidi di una zona, dal più grande: dove c'è la creatura solo i primi tre. E quante volte si ripete l'elenco dei punti di interesse.
const NESTS: [Kind; 5] = [Kind::Womb, Kind::Crypt, Kind::Ossuary, Kind::Crypt, Kind::Ossuary];
/// Un cerchio di raggio `r` in `p` resta fuori da dove passa la creatura?
fn aside(p: Vec2, r: f32) -> bool {
    (p.length() - TRACK.0).abs() > TRACK.1 + r
}
const MORE: usize = 3;

/// Il punto più vicino in cui si può atterrare: fuori dai nidi (sotto è scavato) e dentro la mappa.
pub fn clear(p: Vec2, nests: impl Iterator<Item = (Vec2, f32)> + Clone) -> Vec2 {
    let mut p = p;
    for k in 0..12 {
        for (at, r) in nests.clone() {
            let d = p - at;
            if d.length() < r + 10.0 {
                // fra un nido e l'orlo non c'è posto: a ogni giro si scivola un po' di più verso il centro
                let d = d.normalize_or(-at.normalize_or(Vec2::X)) - p.normalize_or(Vec2::ZERO) * 0.12 * k as f32;
                p = at + d.normalize_or(Vec2::X) * (r + 10.5);
            }
        }
        let q = super::gloom::hold(vec3(p.x, 0.0, p.y), 14.0);
        p = vec2(q.x, q.z);
    }
    p
}
/// I cerchi che un nido occupa, per tenergli lontano il resto.
pub(super) fn footprint(s: &Site) -> Vec<(Vec2, f32)> {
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
fn inside(a: &[(Vec2, f32)]) -> bool {
    a.iter().all(|(p, r)| depth(*p) + r < -6.0)
}

impl Zone {
    /// Dove si finisce scegliendo `p` sulla mappa.
    pub fn landing(&self, p: Vec2) -> Vec2 {
        clear(p, self.nests.iter().map(|n| (n.at, n.kind.plan().reach())))
    }
    pub fn roll(seed: u32) -> Zone {
        // qualche pianta non riesce: si riprova, sempre nello stesso modo per lo stesso seme
        Zone::of(seed, Biome::ALL[seed as usize % 3])
    }
    /// La zona di un turno: una su tre ha la creatura enorme.
    pub fn next(seed: u32) -> Zone {
        if seed % 3 == 0 { Zone::hunt(seed, Biome::ALL[seed as usize / 3 % 3]) } else { Zone::roll(seed) }
    }
    pub fn of(seed: u32, biome: Biome) -> Zone {
        (0..50).find_map(|k| Zone::attempt(seed, biome, seed as u64 * 64 + k, false)).expect("nessuna pianta possibile")
    }
    /// Una zona con la creatura enorme: il turno è ucciderla, i nidi sono in più.
    pub fn hunt(seed: u32, biome: Biome) -> Zone {
        (0..200).find_map(|k| Zone::attempt(seed, biome, seed as u64 * 256 + k, true)).expect("nessuna pianta possibile")
    }
    fn attempt(seed: u32, biome: Biome, luck: u64, hunt: bool) -> Option<Zone> {
        let mut r = Rng::new(luck + 1);
        (0..8).for_each(|_| _ = r.f());
        // tutto quello che serve a giocare sta prima del buio
        let spot = |r: &mut Rng| {
            let mut p = Vec2::ZERO;
            for _ in 0..12 {
                p = vec2(r.s(), r.s()) * LINE;
                if depth(p) < -14.0 {
                    break;
                }
            }
            p
        };
        // dove passa la creatura non può stare niente di fisso
        let aside = |p: Vec2, r: f32| !hunt || aside(p, r);
        // il Grembo, che è il più grande, e gli altri attorno
        let mut nests: Vec<Site> = vec![];
        let mut full: Vec<(Vec2, f32)> = vec![];
        // il borgo sta verso il mezzo, e i nidi gli crescono attorno
        let town = vec2(r.s(), r.s()) * 150.0;
        full.push((town, biome.core()));
        for kind in NESTS.into_iter().take(if hunt { 3 } else { 5 }) {
            let mut best: Option<(f32, Site, Vec<(Vec2, f32)>)> = None;
            for _ in 0..if hunt { 600 } else { 160 } {
                let s = Site { kind, at: spot(&mut r), dir: Vec2::from_angle(r.f() * TAU) };
                let f = footprint(&s);
                if !inside(&f) || !f.iter().all(|(p, r)| aside(*p, *r)) {
                    continue;
                }
                let free = gap(&f, &full).min(200.0);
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
            // lontano dal buio: appena arrivati si guarda la zona, non il suo confine
            let ok = depth(a) < SHORE && depth(b) < SHORE && aside(a, 12.0) && aside(b, 12.0) && away(a, 24.0, &full) && away(b, 18.0, &full) && a.distance(b) > 620.0;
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
            MIX.iter().flat_map(|(s, n)| (0..if *s == Spot::Pod { *n } else { n * MORE }).map(move |k| if let Spot::Yard(_) = s { Spot::Yard(k) } else { *s }));
        // uno vicino a dove si atterra, con dentro il primo pezzo da trovare
        let mut near = Some(land);
        for (k, s) in list.enumerate() {
            let mut best: Option<(f32, Vec2)> = None;
            for _ in 0..120 {
                let p = match near.filter(|_| s == Spot::Pod) {
                    Some(c) => c + Vec2::from_angle(r.f() * TAU) * (28.0 + 26.0 * r.f()),
                    None => spot(&mut r) * 0.97,
                };
                let free = gap(&[(p, 0.0)], &full).min(80.0);
                if free > FLAT + 4.0 && depth(p) < -14.0 && best.is_none_or(|(b, _)| free > b) {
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
        // sette luoghi unici: i tre del paese che pesa di più, due di ognuno degli altri
        let cover = Cover::new(biome, town, seed);
        for (k, p) in Place::pick(biome, seed).into_iter().enumerate() {
            let (near, far) = p.off(biome.span());
            let mut best: Option<(f32, Vec2)> = None;
            for _ in 0..400 {
                let at = if far < f32::MAX { town + Vec2::from_angle(r.f() * TAU) * (near + (far - near) * r.f()) } else { spot(&mut r) * 0.92 };
                // il mercato sta fra le case: del cerchio che tiene libero il borgo non gli importa
                let skip = (p == Place::Market) as usize;
                let free = (gap(&[(at, 0.0)], &full[skip..]) - p.room()).min(50.0);
                let wood = cover.wood(at);
                let fits = if p.home() == Biome::Wood { wood > 0.55 } else { wood < 0.35 };
                if free > 5.0 && fits && depth(at) + p.room() < -14.0 && best.is_none_or(|(b, _)| free > b) {
                    best = Some((free, at));
                }
            }
            let (_, at) = best?;
            full.push((at, p.room() + 3.0));
            // il mercato guarda la piazza, il cimitero ha il cancello verso il borgo
            let to = town - at;
            let turn = if far < f32::MAX { to.x.atan2(to.y) } else { r.f() * TAU + k as f32 };
            yards.push((at, turn, Spot::Only(p)));
        }
        let mut hills = vec![];
        let (many, steep) = biome.hills();
        for _ in 0..2400 {
            let (p, wide) = (spot(&mut r), 9.0 + 16.0 * r.f());
            // nel bosco la terra è più mossa
            let rare = cover.wood(p) < 0.5 && hills.iter().filter(|h: &&(Vec2, f32, f32)| cover.wood(h.0) < 0.5).count() > 26;
            if hills.len() < many && !rare && away(p, wide + 3.0, &full) {
                full.push((p, wide));
                hills.push((p, wide, steep * (0.9 + 0.17 * wide * (0.6 + 0.7 * r.f()))));
            }
        }
        // comincia di fianco a chi atterra, e gli viene incontro
        let route = if hunt {
            let turn = if r.f() < 0.5 { 1.0 } else { -1.0 };
            super::hulk::ring(land.to_angle() + LEAD * turn, -turn, TRACK.0, seed)
        } else {
            vec![]
        };
        let brief = super::quest::Brief::plain(if hunt { super::quest::Goal::Hunt } else { super::quest::Goal::of(seed) });
        (yards.len() > 36).then_some(Zone { seed, biome, town, cover, nests, yards, hills, route, land, lift, rank: 3, brief })
    }
    /// I posti che il paesaggio lascia liberi.
    pub fn rings(&self) -> Vec<Ring> {
        let foul = self.nests.iter().flat_map(footprint).map(|(at, r)| Ring { at, r, foul: true });
        let rest = self.yards.iter().map(|y| (y.0, y.2.room())).chain([(self.land, 7.0), (self.lift, 8.0)]);
        foul.chain(rest.map(|(at, r)| Ring { at, r, foul: false })).collect()
    }
    /// Strade, campi, boschi e case. Costa qualche centesimo di secondo: la disegna anche la mappa.
    pub fn plan(&self) -> Plan {
        let stops = [self.land, self.lift].into_iter().chain(self.yards.iter().map(|y| y.0));
        let gates = self.nests.iter().map(|n| n.at + n.dir * (n.kind.plan().reach() + 16.0));
        let stops: Vec<Vec2> = stops.chain(gates).filter(|p| depth(*p) < -4.0).collect();
        let mut plan = Plan::new(self.biome, self.seed, &self.rings(), &stops, self.town, self.cover.clone());
        for (at, _, s) in &self.yards {
            if let Spot::Only(p) = s
                && let Some((skin, r)) = p.floor()
            {
                plan.roads.push(super::scape::Road { line: vec![*at - Vec2::X * 0.1, *at + Vec2::X * 0.1], wide: 2.0 * r, skin });
            }
        }
        // chi c'era prima ha lasciato tracce lungo le strade
        let nests: Vec<Vec2> = self.nests.iter().map(|n| n.at).collect();
        let mut doors: Vec<(Vec2, f32)> = self.yards.iter().map(|y| (y.0, y.2.room())).chain([(self.land, 7.0), (self.lift, 8.0)]).collect();
        doors.push((self.town, self.biome.span() - 6.0));
        doors.extend(self.nests.iter().map(|n| (n.at + n.dir * (n.kind.plan().reach() + 16.0), 6.0)));
        let rings = self.rings();
        let water: Vec<(Vec2, Vec2, f32)> = plan.water.iter().flat_map(|w| w.line.windows(2).map(|s| (s[0], s[1], w.wide * 0.5 + 0.5))).collect();
        let free = |p: Vec2| {
            let ring = rings.iter().map(|r| r.at.distance(p) - r.r).fold(f32::MAX, f32::min);
            water.iter().map(|(a, b, r)| super::traces::near(*a, *b, p) - r).fold(ring, f32::min)
        };
        super::traces::lay(&mut plan, self.seed, &nests, &doors, free);
        for (_, at) in self.burning() {
            plan.items.retain(|i| i.kind.solid() || i.at.distance(at) > 3.4);
            plan.items.push(super::scape::Item { at, turn: 0.0, kind: flora::Kind::Trace("rogo", 0) });
            super::traces::trodden(&mut plan, at, 4.4);
        }
        plan
    }
    /// I cerchi in piano: centro, raggio, sfumatura, e se stanno alla quota del posto invece che a zero.
    /// Nidi e gole scavano da quota zero; tutto il resto può stare anche su una collina.
    fn round(&self, all: bool) -> Vec<(Vec2, f32, f32, bool)> {
        let mut out: Vec<_> = self.nests.iter().flat_map(footprint).map(|(p, r)| (p, r + 7.0, 40.0, false)).collect();
        out.extend(self.yards.iter().map(|y| (y.0, FLAT.max(y.2.room() + 2.0), 9.0, y.2 != Spot::Gorge)));
        out.extend([(self.land, 7.0, 10.0, true), (self.lift, 9.0, 12.0, true)]);
        out.retain(|c| all || !c.3);
        out
    }
    /// Quanto il terreno deve restare in piano in un punto, 0..1: nidi e gole, e con `all` anche il resto.
    fn calm(&self, all: bool) -> impl Fn(Vec2) -> f32 + use<> {
        let round: Vec<(Vec2, f32, f32)> = self.round(all).into_iter().map(|c| (c.0, c.1, c.2)).collect();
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
    /// Dà forma alla terra e la semina. Restituisce che cosa posarci sopra e che cosa cresce in ogni casella.
    pub fn shape(&self, soil: &mut super::soil::Soil) -> (Plan, Vec<u8>) {
        let (plan, lay) = (self.plan(), self.biome.lay());
        soil.roll(self.seed % 5000 + 40, lay, self.calm(false));
        let low: Vec<_> = self.round(true).into_iter().filter(|c| !c.3).map(|c| (c.0, c.1)).collect();
        soil.hills(&plan, lay.hills, &low, (self.town, self.biome.span()), (!self.route.is_empty()).then_some((TRACK.0, 64.0)), self.seed % 5000 + 40);
        for (at, wide, high) in &self.hills {
            soil.mound(*at, *wide, *high);
        }
        soil.benches(&self.round(true).into_iter().filter(|c| c.3).map(|c| (c.0, c.1)).collect::<Vec<_>>(), 26.0);
        let rings = self.rings();
        soil.erode(&plan, self.seed, self.calm(true));
        let mut crop = plan.paint(soil, self.seed, &rings);
        soil.explain(&plan, self.seed, self.calm(true));
        soil.suit(&mut crop, self.seed);
        (plan, crop)
    }
    /// Le pattuglie: ognuna fa la spola tra due punti di interesse, e nessuna comincia addosso a chi atterra.
    fn bands(&self) -> Vec<Band> {
        let mut r = Rng::new(self.seed as u64 * 31 + 5);
        (0..9).for_each(|_| _ = r.f());
        let pick = |r: &mut Rng| self.yards[(r.f() * self.yards.len() as f32) as usize % self.yards.len()].0;
        let mut all = vec![];
        for _ in 0..4000 {
            let (from, to, t) = (pick(&mut r), pick(&mut r), r.f());
            let at = from.lerp(to, t);
            if (50.0..260.0).contains(&from.distance(to)) && at.distance(self.land) > MEET + 20.0 {
                let many = SIZES[(all.len() % 5).min(4) / 2];
                // uno ogni tre
                all.push(Band { at, from, to, many, otre: all.len() % 3 == 2, kite: all.len() % 3 == 1, called: false });
            }
            if all.len() == BANDS {
                break;
            }
        }
        all
    }
    /// I posti sotto attacco: il loro fumo si vede da tutta la zona. Quale punto di interesse, e dove sta il rogo.
    pub fn burning(&self) -> Vec<(usize, Vec2)> {
        let h = |k: usize, n: i32| super::voxel::hash3(bevy::math::IVec3::new(k as i32, n, 12), self.seed % 9000 + 31);
        let mut all: Vec<usize> = (0..self.yards.len()).collect();
        all.sort_by(|a, b| h(*a, 1).total_cmp(&h(*b, 1)));
        let mut out: Vec<(usize, Vec2)> = vec![];
        for k in all {
            let (at, _, spot) = self.yards[k];
            let calm = matches!(spot, Spot::Pod | Spot::Gorge | Spot::Carcass) || spot.guards(k).0 < 3;
            let far = at.distance(self.land) > 130.0 && out.iter().all(|o| o.1.distance(at) > 230.0);
            if calm || !far || depth(at) > -40.0 {
                continue;
            }
            // il rogo sta appena fuori, dalla parte opposta al nido più vicino
            let nest = self.nests.iter().map(|n| n.at).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or_default();
            let d = (at - nest).normalize_or(Vec2::X);
            out.push((k, at + d * (spot.room() + 4.5)));
            if out.len() == 3 {
                break;
            }
        }
        out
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
    /// L'obiettivo è sfumato, e l'hanno tirato su.
    Failed,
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

/// Una pattuglia lontana: dov'è, da dove a dove va, e quanti sono.
#[derive(Clone, Debug)]
pub struct Band {
    pub at: Vec2,
    pub from: Vec2,
    pub to: Vec2,
    pub many: (usize, usize),
    /// Se sopra ci galleggia un otre.
    pub otre: bool,
    /// Se ci vola sopra un aquilone.
    pub kite: bool,
    /// Ha sentito gli spari e corre lì.
    pub called: bool,
}
pub struct Shift {
    /// Per quanto si sentono ancora gli ultimi spari, secondi al prossimo richiamo e alla prossima pattuglia dai nidi.
    pub noise: f32,
    pub rally: f32,
    pub brood: f32,
    pub zone: Zone,
    pub phase: Phase,
    /// Quali punti di interesse hanno già svegliato i loro nemici, e quali sono stati visitati.
    pub camps: Vec<bool>,
    pub seen: Vec<bool>,
    /// Quanta vita resta da dare alla fonte di ogni sacello; zero per tutto il resto.
    pub wells: Vec<f32>,
    /// Ciò che offrono i luoghi unici, e da dove si è già guardata la zona.
    pub boons: Vec<super::boon::Boon>,
    /// Le case del borgo che servono a qualcosa.
    pub town: Vec<super::town::House>,
    pub scouted: Vec<Vec2>,
    /// Le pattuglie che non si sono ancora incontrate.
    pub bands: Vec<Band>,
    /// Secondi al prossimo gruppo che arriva da fuori.
    pub next: f32,
    pub spares: u32,
    /// Secondi prima di essere rimandati giù.
    pub down: Option<f32>,
    pub time: f32,
    /// I posti che bruciano: quale punto di interesse, dove sta il fuoco, e quanto fumo fa ancora, 1..0.
    pub smokes: Vec<(usize, Vec3, f32)>,
    /// Come cambiano ora e tempo da qui in avanti.
    pub clime: super::clime::Clime,
    /// La Macina arriva una volta sola per zona, quando il primo nido è ripulito e se ne va verso il prossimo.
    pub ground: bool,
    /// Il lavoro da fare.
    pub quest: super::quest::Quest,
    /// La gabbia delle colombe, e quante ne porta con sé chi gioca.
    pub cote: Option<super::quest::Cote>,
    pub eyes: u32,
}
impl Shift {
    /// Qui il tasto per usare le cose chiama il montacarichi.
    pub fn lift_near(&self, p: Vec3) -> bool {
        matches!(self.phase, Phase::Work) && self.down.is_none() && vec2(p.x, p.z).distance(self.zone.lift) < REACH
    }
    /// Chi c'è laggiù ma non ha ancora un corpo: il centro del gruppo, dove va, quanti grossi e quanti piccoli.
    pub fn distant(&self) -> impl Iterator<Item = (Vec2, Option<Vec2>, (usize, usize))> {
        let camps = self.zone.yards.iter().enumerate().filter(|(k, _)| !self.camps[*k]).map(|(k, (at, turn, spot))| {
            let (big, small, _) = spot.guards(k);
            let yard = spot.yard();
            let d = Quat::from_rotation_y(*turn) * vec3(yard.x, 0.0, yard.y);
            (*at + vec2(d.x, d.z), None, (big, small))
        });
        self.bands.iter().map(|b| (b.at, Some(b.to), b.many)).chain(camps)
    }
    /// Quota della piattaforma sopra il terreno.
    pub fn deck(&self) -> f32 {
        match self.phase {
            Phase::Work => 200.0,
            // gli ultimi secondi si vede scendere, e frena arrivando
            Phase::Called(t) => 60.0 * (t / 7.0).min(1.0).powi(2) + if t > 7.0 { 200.0 } else { 0.0 },
            Phase::Here(_) => 0.0,
            Phase::Rise(t) => 1.6 * t * t,
            Phase::Done(End::Left) => 1.6 * RISE * RISE,
            Phase::Done(_) => 200.0,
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
        let mut clock = crate::diary::Laps::new("ZONA");
        // la creatura si scolpisce mentre nasce il resto
        let (seed, hunt) = (zone.seed, !zone.route.is_empty());
        if hunt {
            std::thread::spawn(move || super::hulk::warm(seed));
        }
        lair::warm(zone.nests.iter().flat_map(|n| n.kind.plan().turn(n.dir).lids()).map(|l| l.2).collect());
        clock.lap("nidi");
        let (mut plan, mut crop) = zone.shape(&mut w.soil);
        clock.lap("terreno");
        let roads = plan.roads.iter().flat_map(|r| r.line.windows(2).map(|s| (s[0], s[1], r.wide * 0.5)));
        let water = plan.water.iter().flat_map(|r| r.line.windows(2).map(|s| (s[0], s[1], r.wide * 0.5 + 2.0)));
        let mut warrens = zone.warrens(&w.soil, &roads.chain(water).collect::<Vec<_>>());
        // sulle bocche non cresce niente
        let exits: Vec<Vec2> = warrens.iter().flat_map(|w| w.exits().collect::<Vec<_>>()).collect();
        plan.items.retain(|i| exits.iter().all(|e| i.at.distance(*e) > 7.5));
        for e in &exits {
            for (x, z) in (-10..=10).flat_map(|z| (-10..=10).map(move |x| (x, z))) {
                let d = vec2(x as f32, z as f32) * super::soil::GRAIN;
                if let Some(c) = super::soil::Soil::patch(*e + d).filter(|_| d.length() < 5.2).and_then(|i| crop.get_mut(i)) {
                    *c = 0;
                }
            }
        }
        w.meadow = Meadow::new(crop);
        flora::warm(plan.items.iter().map(|i| i.kind).collect::<std::collections::HashSet<_>>().into_iter());
        clock.lap("piante e case");
        // i corpi di ogni nido si scolpiscono mentre si costruisce il resto
        let (seed, n) = (zone.seed.wrapping_mul(97), zone.nests.len() as u32);
        // il Gozzo: tutti hanno di che sputare
        let spit = zone.brief.has(Work::Gullet);
        let breeds = std::thread::spawn(move || (0..n).map(|k| super::breed::litter(seed.wrapping_add(k), spit)).collect());
        for (n, run) in zone.nests.iter().zip(&mut warrens) {
            if quit() {
                return None;
            }
            let mut plan = n.kind.plan().turn(n.dir);
            plan.bores = run.runs.iter().filter(|r| r.room.is_some()).map(|r| r.line[0] - n.at).collect();
            w.build_nest(n.kind, plan, vec3(n.at.x, 0.0, n.at.y), n.dir);
            run.open(&mut w.soil);
            w.furnish(w.nests.len() - 1, run);
        }
        w.warrens = warrens;
        clock.lap("costruire i nidi");
        for (at, turn, spot) in zone.yards.iter() {
            let (mid, q) = (w.soil.on(vec3(at.x, 0.0, at.y)), Quat::from_rotation_y(*turn));
            if *spot == Spot::Gorge {
                w.raise_throat(mid, q * Vec3::Z, super::throat::PLAIN);
            }
            for (off, yaw, g) in spot.build(zone.seed % 1000) {
                let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                let yaw = turn + yaw;
                let foot = (g.origin + half).with_y(0.0);
                w.add(mid + q * vec3(off.x, 0.0, off.y) - Quat::from_rotation_y(yaw) * foot, yaw, g);
            }
        }
        clock.lap("posti");
        for (k, i) in plan.items.iter().enumerate() {
            if quit() {
                return None;
            }
            let g = i.kind.grid(k as u32 % 60);
            let foot = i.kind.sunk() - 0.05;
            // le forme fatte altrove hanno lo zero alla base, queste a terra: qui conta solo dove tocca
            let at = w.soil.on(vec3(i.at.x, 0.0, i.at.y));
            let at = if g.origin.y < -0.01 { at } else { at - Vec3::Y * foot };
            // chi sta in fila poggia sulle altezze ai due estremi, le stesse del vicino: niente gradini fra un tratto e l'altro
            let long = match i.kind {
                flora::Kind::Drywall => 1.5,
                flora::Kind::Hedge => 1.15,
                _ => 0.0,
            };
            let (at, lean) = if long > 0.0 {
                let d = Vec2::from_angle(-i.turn) * long;
                let [a, b] = [i.at - d, i.at + d].map(|q| w.soil.at(vec3(q.x, 0.0, q.y)));
                (at + Vec3::Y * ((a + b) * 0.5 - w.soil.at(at)), ((b - a) / (2.0 * long)).atan().clamp(-0.6, 0.6))
            } else {
                (at, 0.0)
            };
            let n = w.add_leaning(at, i.turn, lean, g);
            let p = &mut w.props[n];
            (p.low, p.soft) = (i.kind.low(), i.kind.soft());
        }
        clock.lap("posare");
        w.lay();
        clock.lap("lastre");
        if hunt {
            w.rouse_hulk(zone.route.clone(), zone.seed);
            w.supply_hulk();
        }
        if zone.brief.has(Work::Thorns) {
            // le Spine sbarrano le strade, lontano da dove si atterra
            let mut last = zone.land;
            let line: Vec<(Vec2, Vec2)> = plan.roads.iter().flat_map(|r| r.line.windows(2).map(|s| (s[0], s[1]))).collect();
            let mut many = 0;
            for (a, b) in line {
                let (at, d) = ((a + b) * 0.5, b - a);
                if many < 22 && at.distance(last) > 48.0 && at.distance(zone.land) > 45.0 && at.distance(zone.lift) > 30.0 && depth(at) < -10.0 {
                    let p = w.soil.on(vec3(at.x, 0.0, at.y));
                    if w.props.probe(p, 2.0, 0.2, 1.5).is_none() {
                        w.add(p, -d.y.atan2(d.x) + TAU / 4.0, super::bastion::briar().clone());
                        (last, many) = (at, many + 1);
                    }
                }
            }
        }
        if zone.brief.has(Work::Broodpit) {
            // l'Ovaia: gole nuove attorno a dove si deve lavorare
            let near = zone.stations().first().map_or(zone.lift, |k| zone.yards[*k].0);
            // tre: se il posto è occupato, o è dentro un nido, si prova via via più in là. Rinunciare voleva dire una struttura che non fa niente
            let mut made: Vec<Vec2> = vec![];
            for k in 0..72 {
                if made.len() == 3 {
                    break;
                }
                let turn = k as f32 * TAU / 3.0 + (k / 3) as f32 * 0.31 + (zone.seed % 628) as f32 * 0.01;
                let at = near + Vec2::from_angle(turn) * (34.0 + (k / 6) as f32 * 9.0);
                if made.iter().any(|m| m.distance(at) < 20.0) {
                    continue;
                }
                let p = w.soil.on(vec3(at.x, 0.0, at.y));
                if depth(at) < -12.0 && w.soil.slope(p).length() < 0.4 && w.props.probe(p, 3.0, 0.2, 2.0).is_none() && w.nests.iter().all(|n| n.inside(p) < -12.0) {
                    let d = (near - at).normalize();
                    w.raise_throat(p, vec3(d.x, 0.0, d.y), super::throat::PLAIN);
                    made.push(at);
                }
            }
        }
        // il Fittone nutre tutti, la Fornace li corazza
        w.curse = (zone.brief.has(Work::Taproot), zone.brief.has(Work::Furnace));
        if zone.brief.ambush == Some(super::war::Ambush::Late) {
            w.station.wait = 200.0;
        }
        if zone.brief.helped(super::war::Mission::Breakthrough) {
            w.station.wait = 0.0;
        }
        super::supply::warm();
        w.stock(&zone);
        // il montacarichi si difende per un minuto intero: due casse, da una parte e dall'altra
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = zone.lift + Vec2::new(7.0 * side, 2.0);
            w.leave_box(w.soil.on(vec3(at.x, 0.0, at.y)), k as f32 * 2.6 + 0.3);
        }
        w.soil.feet(&w.props);
        w.populate(&zone);
        w.watchers();
        let (to, zone_land) = (zone.lift - zone.land, zone.land);
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = w.soil.on(vec3(zone.land.x + 1.6 * i as f32, 0.0, zone.land.y)) + Vec3::Y * HIGH;
            (p.prev, p.vel, p.drop, p.grounded) = (p.pos, Vec3::Y * FALL, true, false);
            p.yaw = (-to.x).atan2(-to.y);
            p.kit.endless = false;
        }
        clock.lap("gente");
        w.breeds = breeds.join().unwrap();
        clock.lap("attesa delle razze");
        let bands = zone.bands();
        let smokes = zone.burning().into_iter().map(|(k, at)| (k, w.soil.on(vec3(at.x, 0.0, at.y)), 1.0)).collect::<Vec<_>>();
        for (k, at, _) in &smokes {
            // chi legge il fumo e ci va trova qualcosa
            w.leave_box(w.soil.on(*at + vec3(2.6, 0.0, 1.4)), *k as f32);
        }
        let quest = w.assign(&zone);
        let cote = w.perch(&zone);
        let boons = w.endow(&zone);
        let town = w.settle_town(&zone, &plan);
        let spares = zone.brief.spares + zone.brief.helped(super::war::Mission::Evacuation) as u32;
        w.shift = Some(Shift {
            camps: vec![false; zone.yards.len()],
            seen: vec![false; zone.yards.len()],
            wells: zone.yards.iter().map(|y| if y.2 == Spot::Shrine { FONT.0 } else { 0.0 }).collect(),
            clime: super::clime::Clime::over(zone.seed),
            zone,
            phase: Phase::Work,
            bands,
            smokes,
            boons,
            town,
            scouted: vec![],
            ground: false,
            noise: 0.0,
            rally: 0.0,
            brood: BROOD,
            quest,
            cote,
            eyes: 0,
            next: 0.0,
            spares,
            down: None,
            time: 0.0,
        });
        // la prima ricerca delle strade guarda tutta la zona: meglio qui che al primo passo
        let start = w.soil.on(vec3(zone_land.x, 0.0, zone_land.y));
        w.paths.update([start].into_iter(), 1, &w.props, 0);
        clock.lap("resto");
        (!quit()).then_some(w)
    }

    /// Toglie le strutture con cui nasce un mondo.
    pub fn clear(&mut self) {
        self.fauna = Default::default();
        for p in std::mem::take(&mut self.props) {
            self.phys.remove_collider(p.collider.unwrap());
        }
    }

    /// La creatura enorme è morta? Niente se in questa zona non c'è.
    pub fn hunted(&self) -> Option<bool> {
        self.soil.hulk.as_ref().map(|h| h.dying.is_some())
    }
    pub fn cleansed(&self) -> usize {
        self.nests.iter().filter(|n| n.pure.is_some() && !n.lone()).count()
    }
    pub(super) fn alive(&self) -> usize {
        // chi non sa niente non conta: non sta dando fastidio a nessuno
        let busy = |m: &Mind| m.aware();
        self.pack.iter().filter(|f| busy(&f.mind)).count()
            + self.hoard.iter().filter(|h| busy(&h.mind)).count() * 3
            + self.fleas.iter().filter(|f| busy(&f.mind)).count()
    }

    /// Un punto fuori dalla vista di chi gioca, in piano, libero e lontano dai nidi.
    /// Un posto libero fuori vista: dalla parte `side`, o da una qualsiasi.
    pub(super) fn offstage(&mut self, side: Option<f32>) -> Option<Vec3> {
        let c = self.players[0].pos;
        (0..30).find_map(|_| {
            let a = side.map_or(self.rng.f() * TAU, |a| a + 0.5 * self.rng.s());
            let p = self.soil.on(c + vec3(a.cos(), 0.0, a.sin()) * (50.0 + 14.0 * self.rng.f()));
            let ok = depth(vec2(p.x, p.z)) < -4.0
                && self.nests.iter().all(|n| n.pure.is_some() || n.inside(p) < -5.0)
                && self.soil.slope(p).length() < 0.45
                && self.props.probe(p, 2.5, 0.1, 1.2).is_none();
            ok.then_some(p)
        })
    }
    /// Il posto dell'`i`-esimo di un gruppo attorno ad `at`, fuori da muri e arredi.
    pub(super) fn berth(&self, at: Vec3, i: usize) -> Vec3 {
        let a = i as f32 * 2.4;
        let mut p = self.soil.on(at + vec3(a.cos(), 0.0, a.sin()) * 1.15 * (i as f32).sqrt());
        for _ in 0..8 {
            let wall = |p: Vec3| self.soil.wall(p, 0.9, 0.3, 1.4).map(|s| (s, 0));
            let Some((push, _)) = self.probe_props(p).or_else(|| wall(p)) else { break };
            p = self.soil.on(p + push * 1.2);
        }
        p
    }
    fn probe_props(&self, p: Vec3) -> Option<(Vec3, usize)> {
        self.props.probe(p, 0.8, 0.1, 1.2)
    }

    /// Dentro un nido ancora vivo, o sulla sua porta.
    pub(super) fn in_nest(&self, p: Vec3) -> bool {
        self.nests.iter().any(|n| n.pure.is_none() && n.inside(p) >= -5.0)
    }

    pub(super) fn run_shift(&mut self, inputs: &[Input], out: &mut Out) {
        let Some(mut s) = self.shift.take() else { return };
        self.manage(&mut s, inputs, out);
        self.shift = Some(s);
    }

    /// Gli spari si sentono lontano: le pattuglie attorno accorrono, una alla volta. I nidi vivi ne mandano fuori di nuove.
    fn rally(&mut self, s: &mut Shift, inputs: &[Input], here: Vec3, out: &mut Out) {
        let me = vec2(here.x, here.z);
        s.noise = if inputs.iter().any(|i| i.fire && i.arm != super::Arm::Scraper) { 2.5 } else { (s.noise - DT).max(0.0) };
        s.rally -= DT;
        if s.noise > 0.0 && s.rally < 0.0 && s.down.is_none() && self.alive() + self.due.len() < RALLY.1 {
            s.rally = 1.0;
            let far = |b: &Band| b.at.distance(me);
            // chi sta già correndo qui basta finché non arriva
            if !s.bands.iter().any(|b| b.called)
                && let Some(b) = s.bands.iter_mut().filter(|b| far(b) < EARSHOT).min_by(|a, b| far(a).total_cmp(&far(b)))
            {
                b.called = true;
                s.rally = RALLY.0;
                let at = self.soil.on(vec3(b.at.x, 0.0, b.at.y));
                out.ev.push(Ev::Sound(Snd::Roar, here + (at - here).clamp_length_max(70.0), 1.2));
            }
        }
        s.brood -= DT;
        if s.brood < 0.0 {
            s.brood = BROOD;
            let live: Vec<Vec2> = self.nests.iter().filter(|n| n.pure.is_none() && !n.lone() && n.aboard.is_none()).map(|n| vec2(n.at.x, n.at.z)).filter(|p| p.distance(me) > MEET + 25.0).collect();
            if s.bands.len() < BANDS && !live.is_empty() {
                let from = live[(self.rng.f() * live.len() as f32) as usize % live.len()];
                // verso il posto di interesse più vicino a chi gioca: è lì che serve gente
                let to = s.zone.yards.iter().map(|y| y.0).filter(|p| p.distance(from) > 30.0).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(s.zone.land);
                let many = SIZES[(self.rng.f() * 2.99) as usize];
                s.bands.push(Band { at: from, from, to, many, otre: false, kite: false, called: false });
            }
        }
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
        // da lontano si vedono già: chi spara verso di loro deve trovarli veri
        let gun = inputs.first().filter(|i| i.fire).map(|i| vec3(-i.yaw.sin(), 0.0, -i.yaw.cos()));
        let shot = |at: Vec3| {
            let to = (at - here).with_y(0.0);
            gun.is_some_and(|d| (0.0..RANGE).contains(&to.dot(d)) && (to - d * to.dot(d)).length() < 9.0)
        };

        // a terra: finché ha luce, l'aureola lo rialza dov'è caduto
        if self.players[0].hp <= 0.0 && s.down.is_none() {
            s.down = Some(DOWN);
            let c = here + Vec3::Y;
            let gulped = self.players[0].gloom >= 1.0;
            for (m, up) in [(mat::SUIT, 0.0), (mat::ARMOR, 0.3), (mat::STRIPE, -0.3), (mat::STEEL, 0.5)].into_iter().filter(|_| !gulped) {
                let cells = (0..16).map(|k| (c + vec3((k as f32).sin() * 0.3, up, (k as f32).cos() * 0.3), m));
                out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.07, dir: Vec3::Y, force: 7.0 });
            }
            if !gulped {
                out.ev.push(Ev::Burst(c));
                out.ev.push(Ev::Sound(Snd::Glass, c, 1.0));
            }
            out.ev.push(Ev::Label(match s.spares {
                0 => "You are down, and your halo is spent".into(),
                _ if gulped => "The shadows have you. Your halo is pulling you out".to_string(),
                _ => "You are down. Your halo is calling you back".into(),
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
                let gulped = p.gloom > 0.0 || p.limp.is_none();
                (p.hp, p.bark, p.since_hurt, p.fly) = (100.0, 40.0, 99.0, None);
                p.hurt.risen();
                if gulped {
                    // chi è finito nel buio ricade da questa parte
                    self.unlimb(0);
                    let p = &mut self.players[0];
                    p.limp = None;
                    p.pos = self.soil.on(hold(p.pos, 24.0));
                    p.gloom = 0.0;
                    p.pos = self.soil.on(p.pos.with_y(p.pos.y + if self.soil.aboard(p.pos) { 200.0 } else { 0.0 }));
                    p.pos.y += HIGH;
                    (p.prev, p.vel) = (p.pos, Vec3::Y * FALL);
                    (p.drop, p.grounded) = (true, false);
                } else {
                    // si rialza da solo, e la luce si fa largo attorno
                    let at = p.pos;
                    for f in self.foes().into_iter().filter(|f| f.at.distance(at) < 9.0) {
                        let d = (f.at - at).with_y(0.0).normalize_or(Vec3::X);
                        self.fling(f, d * 9.0 + Vec3::Y * 5.0, out);
                    }
                    out.ev.push(Ev::Purified(at));
                    out.ev.push(Ev::Sound(Snd::Bell, at + Vec3::Y, 1.4));
                    out.ev.push(Ev::Thud(at, 10.0));
                }
            }
        }

        // chi sta in un punto di interesse compare quando ci si avvicina, e la prima visita si annuncia
        for k in 0..s.camps.len() {
            let (at, turn, spot) = s.zone.yards[k];
            let near = at.distance(vec2(here.x, here.z));
            let at = self.soil.on(vec3(at.x, 0.0, at.y));
            if !s.camps[k] && (near < WAKE + spot.room() - 6.5 && here.y - at.y < 14.0 || shot(at)) {
                s.camps[k] = true;
                let (flayed, fleas, junk) = spot.guards(k);
                let (flayed, fleas) = s.swell((flayed, fleas));
                let yard = spot.yard();
                let front = Quat::from_rotation_y(turn) * Vec3::Z;
                let meet = at + Quat::from_rotation_y(turn) * vec3(yard.x, 0.0, yard.y);
                // il rigattiere sta dove c'è roba da portarsi via
                for _ in 0..junk {
                    let p = self.clear_spot(self.soil.on(meet + front * 1.4));
                    self.spawn_hoarder(p, turn, Mode::Fight);
                }
                if flayed + fleas > 0 {
                    self.gather_at(
                        meet,
                        flayed,
                        fleas,
                        Mind::default(),
                    );
                }
            }
            if near > SEEN.max(spot.room()) || s.down.is_some() || (here.y - at.y).abs() > 6.0 {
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
                    out.ev.push(Ev::Label("The spring has run dry".into()));
                    out.ev.push(Ev::Sound(Snd::Steam, at, 0.6));
                } else if self.tick % 30 == 0 {
                    out.ev.push(Ev::Sound(Snd::Bell, at, 0.15));
                }
            }
        }
        self.wake_dens(here);
        // i posti che bruciano: ripuliti di chi li teneva, il fumo si dirada
        for (k, at, much) in &mut s.smokes {
            let d = at.distance(here);
            if *much > 0.35 && d < 95.0 && self.tick % 5 == 0 {
                let mut r = |s: f32| self.rng.s() * s;
                out.ev.push(Ev::Fire((0..4).map(|_| *at + vec3(r(1.1), 0.9 + r(0.6), r(1.1))).collect()));
            }
            let held = |s: &World| {
                let near = |p: Vec3| p.distance(*at) < 42.0;
                s.pack.iter().any(|x| near(x.pos)) || s.hoard.iter().any(|x| near(x.pos)) || s.due.iter().any(|x| near(x.0))
            };
            if *much == 1.0 && s.camps[*k] && s.seen[*k] && self.tick % 30 == 0 && !held(self) {
                *much = 0.99;
                out.ev.push(Ev::Label("Place cleared: the smoke is thinning".into()));
            }
            if *much < 1.0 {
                *much = (*much - DT / 40.0).max(0.0);
            }
        }
        // le pattuglie girano per la mappa fin dall'inizio: qui prendono corpo quando si incontrano
        self.rally(s, inputs, here, out);
        let me = vec2(here.x, here.z);
        for b in &mut s.bands {
            let to = if b.called { me } else { b.to };
            let next = b.at + (to - b.at).normalize_or_zero() * if b.called { RUSH } else { MARCH } * DT;
            // finché non può prendere corpo aspetta: una sagoma non arriva addosso a chi gioca, e chi accorre non entra nei nidi
            let close = next.distance(me) < BAY && next.distance(me) < b.at.distance(me);
            if close || b.called && self.in_nest(vec3(next.x, here.y, next.y)) && !self.in_nest(vec3(b.at.x, here.y, b.at.y)) {
                continue;
            }
            b.at = next;
            if !b.called && b.to.distance(b.at) < 2.0 {
                std::mem::swap(&mut b.to, &mut b.from);
            }
        }
        // chi è dentro la creatura non le incontra: passano di sotto, e la strada fin lì non c'è
        let inside = self.soil.aboard(here) && self.soil.roofed(here);
        // una che non può comparire non deve fermare le altre
        let met = s.bands.iter().position(|b| {
            let at = self.soil.on(vec3(b.at.x, 0.0, b.at.y));
            let many = s.swell(b.many);
            (b.at.distance(me) < MEET || shot(at.with_y(here.y)))
                && !self.in_nest(at)
                && (self.soil.slope(at).length() < 0.6 || b.at.distance(me) < BAY + 5.0)
                && self.alive() + many.0 + many.1 <= otre::FULL
        });
        if let Some(k) = met
            && !inside
            && self.due.is_empty()
        {
            let b = &s.bands[k];
            let [at, from, to] = [b.at, b.from, b.to].map(|p| self.soil.on(vec3(p.x, 0.0, p.y)));
            let many = s.swell(b.many);
            let b = s.bands.swap_remove(k);
            self.gather_at(at, many.0, many.1, if b.called { Mind::sent() } else { Mind::patrol(from, to) });
            if b.otre {
                self.spawn_otre(at, Mode::Fight);
            }
            // uno alla volta: due che tirano da parti opposte non si potrebbero schivare
            if KITES && b.kite && self.kites.is_empty() {
                self.spawn_kite(at, Mode::Fight);
            }
        }
        // da fuori arriva solo chi viene chiamato: da un otre che avvisa un nido, o da chi gioca col montacarichi
        let siege = matches!(s.phase, Phase::Called(_) | Phase::Here(_));
        // chi è già alle strette ha qualche secondo in più prima del prossimo gruppo
        s.next -= DT * if self.players.iter().any(|p| p.strain.easing()) { 0.4 } else { 1.0 };
        if siege && s.next < 0.0 && s.down.is_none() {
            s.next = SIEGE.1;
            if self.alive() + self.due.len() < SIEGE.0
                && let Some(at) = self.offstage(None)
            {
                let (a, b) = s.swell(SQUAD);
                self.gather_at(at, a, b, Mind::awake());
                out.ev.push(Ev::Sound(Snd::Roar, at, 1.0));
            }
        }

        if !s.ground
            && matches!(s.phase, Phase::Work)
            && s.down.is_none()
            && self.tick % 120 == 0
            && self.nests.iter().any(|n| !n.lone() && n.pure.is_some())
            && self.nests.iter().any(|n| !n.lone() && n.pure.is_none())
            && self.nests.iter().all(|n| n.inside(here) < -20.0)
            && let Some(at) = self.offstage(None)
        {
            s.ground = true;
            self.spawn_wheel(at, Mode::Fight);
            out.ev.push(Ev::Sound(Snd::Roar, at, 1.6));
            out.ev.push(Ev::Label("The Grinder".into()));
        }

        self.run_quest(s, out);

        // il montacarichi
        match &mut s.phase {
            Phase::Work if hand && far < REACH && s.down.is_none() => {
                s.phase = Phase::Called(s.wait());
                s.next = 4.0;
                out.ev.push(Ev::Sound(Snd::Bell, lift, 1.0));
                out.ev.push(Ev::Label("Lift on its way: stay here and hold your ground".into()));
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
                    out.ev.push(Ev::Label("The lift has landed: get on".into()));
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
            if let Some((at, open)) = self.crashed(i) {
                let hard = super::miracle::impact(open);
                // più si è aspettato ad aprire le ali, più larga è la buca e più lontano vola chi stava attorno
                let n = (hard * 7.0).round() as usize;
                for k in 0..n {
                    let a = k as f32 * std::f32::consts::TAU / n as f32;
                    self.blast(at + vec3(a.cos(), 0.15, a.sin()) * (0.6 + 2.4 * hard), out);
                }
                for f in self.foes().into_iter().filter(|f| f.at.distance(at) < 20.0 * hard) {
                    let d = (f.at - at).with_y(0.0).normalize_or(Vec3::X);
                    self.fling(f, (d * 14.0 + Vec3::Y * 8.0) * hard, out);
                }
                let at = self.clear_spot(at);
                let p = &mut self.players[i];
                (p.pos, p.prev, p.leap, p.drop, p.grounded) = (at, at, None, n > 0, true);
                if n == 0 {
                    // in punta di piedi: nessuno ha sentito niente
                    out.ev.push(Ev::Wing(at));
                }
                if open.is_none() {
                    // faccia a terra, e una capriola fuori dalla buca
                    p.drop = false;
                    out.ev.push(Ev::Landed(at));
                    let ahead = vec3(-p.yaw.sin(), 0.0, -p.yaw.cos());
                    p.vel = ahead * 6.0 + Vec3::Y * 5.0;
                    self.floor_him(i, ahead * 8.0);
                }
            }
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
