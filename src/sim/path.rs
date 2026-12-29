//! Strade: come arrivare a chi si insegue passando per stanze, gallerie e rampe.
//!
//! Dalla preda si allarga un'onda su una griglia larga; ogni casella sa quanto manca. Chi insegue scende lungo i
//! numeri. L'onda gira su un altro processore e si legge dopo un numero fisso di passi: il gioco non la aspetta mai, e
//! la stessa partita dà sempre lo stesso risultato. Se né la preda né le strutture si sono mosse, non si rifà.
use super::flayed::flat;
use super::prop::Prop;
use super::site::Props;
use super::soil::{HALF, STEEP, Soil};
use bevy::math::{IVec2, Vec2, Vec3, vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

/// Lato di una casella e caselle per lato.
const CELL: f32 = 1.0;
const SIDE: usize = (HALF * 2.0 / CELL) as usize;
/// Passi tra quando un'onda parte e quando si legge.
const WAIT: u32 = 24;
/// Oltre questa strada, in metri, non si cerca.
const FAR: f32 = 320.0;
/// Quanto pesa passare dove c'è una struttura, e buttarsi giù da una parete.
const CROWD: f32 = 5.0;
const JUMP: f32 = 3.0;
/// Quanto costa ogni metro di parete da scalare, e decidersi a farlo: con una rampa vicina si preferisce la rampa.
const CLIMB: f32 = 2.4;
const HOLD: f32 = 2.0;
/// Quanto lontano punta chi segue una strada: se la tappa fosse vicina, morderebbe l'aria.
const AHEAD: f32 = 7.0;

const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
/// Le quattro caselle che vengono dopo una: con le loro opposte sono tutte e otto.
const NEXT: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (-1, 1)];

/// Com'è fatta la zona, casella per casella.
#[derive(Default, Clone)]
struct Land {
    high: Vec<f32>,
    steep: Vec<bool>,
    /// Verso quali delle caselle `NEXT` c'è in mezzo una parete.
    bars: Vec<u8>,
    /// Quante strutture coprono ogni casella.
    crowd: Vec<u8>,
    /// Le gallerie: un pezzo di pavimento per casella e per piano. Il loro numero viene dopo quello di tutte le caselle.
    decks: Vec<Deck>,
    /// Quali pavimenti stanno sotto una casella.
    under: HashMap<u32, Vec<u32>>,
}
/// Un metro quadro di pavimento sotto terra. Con `cell` a zero non c'è più.
#[derive(Clone, Copy)]
struct Deck {
    cell: u32,
    low: f32,
    roof: f32,
}
/// Quanto spazio serve in altezza per passare, e quanto manca al soffitto dove non c'è.
const HEAD: f32 = 1.6;
const SKY: f32 = 999.0;

#[derive(Default)]
struct Field {
    /// Metri di strada fino alla preda, dall'ultima onda finita.
    left: Vec<f32>,
    /// Da dove è partita l'ultima onda, e com'era allora la zona.
    from: Option<(usize, u32)>,
    /// Ci si può arrampicare per arrivarci.
    climb: bool,
    /// L'onda in corso: a che passo si legge.
    wave: Option<(u32, Mutex<Receiver<Vec<f32>>>)>,
}

#[derive(Default)]
pub struct Paths {
    land: Arc<Land>,
    /// Cambia a ogni modifica di `land`.
    age: u32,
    /// Le caselle di ogni struttura, e com'era quando le ho contate.
    held: HashMap<u32, (u32, Vec<u32>)>,
    /// Com'era l'elenco delle strutture l'ultima volta che ho tolto chi non c'è più.
    seen: u32,
    fields: Vec<Field>,
    turn: usize,
}

fn cell(p: Vec3) -> Option<usize> {
    let q = ((p + HALF) / CELL).floor();
    let ok = |v: f32| v >= 1.0 && v < (SIDE - 1) as f32;
    (ok(q.x) && ok(q.z)).then(|| q.x as usize + q.z as usize * SIDE)
}
fn center(i: usize) -> Vec3 {
    vec3((i % SIDE) as f32 + 0.5, 0.0, (i / SIDE) as f32 + 0.5) * CELL - vec3(HALF, 0.0, HALF)
}
fn beside(i: usize, d: (i32, i32)) -> Option<usize> {
    let c = IVec2::new((i % SIDE) as i32 + d.0, (i / SIDE) as i32 + d.1);
    let n = SIDE as i32;
    (c.x > 0 && c.y > 0 && c.x < n - 1 && c.y < n - 1).then(|| (c.x + c.y * n) as usize)
}

pub(super) type Job = Box<dyn FnOnce() + Send>;
/// Chi fa correre le onde: uno solo, sempre acceso.
pub(super) fn post() -> &'static Sender<Job> {
    static POST: OnceLock<Sender<Job>> = OnceLock::new();
    POST.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || rx.into_iter().for_each(|j| j()));
        tx
    })
}

#[cfg(test)]
impl Paths {
    /// Da quali punti si arriva a `goal`, senza limite di strada.
    pub fn reach(&self, goal: Vec3) -> impl Fn(Vec3) -> bool {
        let from = self.land.spot(goal).unwrap();
        let mut seen = vec![false; self.land.size()];
        let mut edge = vec![from];
        seen[from] = true;
        while let Some(i) = edge.pop() {
            for d in AROUND {
                let long = Vec2::new(d.0 as f32, d.1 as f32).length() * CELL;
                for b in self.land.beside(i, d) {
                    if !seen[b] && self.land.step(b, i, long, false).is_some() {
                        seen[b] = true;
                        edge.push(b);
                    }
                }
            }
        }
        move |p| self.land.spot(p).is_some_and(|i| seen[i])
    }
}

impl Land {
    /// Rilegge una casella e il terreno tra lei e le quattro che la seguono.
    fn read(&mut self, i: usize, soil: &Soil) {
        // la quota vera di ciò su cui si cammina: dove c'è una bocca è il fondo della galleria
        let top = soil.bare_on(center(i));
        let c = top.with_y(soil.earth(top));
        let wall = |p: Vec3| soil.earth_slope(p).length() > STEEP * 0.95;
        self.high[i] = c.y;
        self.steep[i] = wall(c);
        if let Some(old) = self.under.remove(&(i as u32)) {
            old.into_iter().for_each(|k| self.decks[k as usize].cell = 0);
        }
        if soil.vault.near(top) {
            let gaps = soil.vault.gaps(Vec2::new(top.x, top.z));
            let new: Vec<u32> = gaps
                .into_iter()
                .filter(|g| g.1 < top.y && g.1 - g.0 > HEAD)
                .map(|(low, roof)| {
                    self.decks.push(Deck { cell: i as u32, low, roof });
                    self.decks.len() as u32 - 1
                })
                .collect();
            if !new.is_empty() {
                self.under.insert(i as u32, new);
            }
        }
        // una parete bassa può stare tutta tra due centri: a guardare solo quelli sembra una salita
        self.bars[i] = (0..4).fold(0, |b, k| {
            let d = vec3(NEXT[k].0 as f32, 0.0, NEXT[k].1 as f32) * CELL;
            b | (([0.25, 0.5, 0.75].iter().any(|t| wall(c + d * t)) as u8) << k)
        });
    }
    /// Quanti posti ci sono in tutto, sopra e sotto terra.
    fn size(&self) -> usize {
        self.high.len() + self.decks.len()
    }
    /// La casella di un posto, vista dall'alto.
    fn over(&self, i: usize) -> usize {
        if i < SIDE * SIDE { i } else { self.decks[i - SIDE * SIDE].cell as usize }
    }
    /// Pavimento e soffitto.
    fn room(&self, i: usize) -> (f32, f32) {
        if i < SIDE * SIDE {
            return (self.high[i], SKY);
        }
        let d = &self.decks[i - SIDE * SIDE];
        (d.low, d.roof)
    }
    fn mid(&self, i: usize) -> Vec3 {
        center(self.over(i)).with_y(self.room(i).0)
    }
    /// I posti di una casella: la superficie e ciò che le sta sotto.
    fn floors(&self, c: usize) -> impl Iterator<Item = usize> + '_ {
        let under = if self.under.is_empty() { None } else { self.under.get(&(c as u32)) };
        [c].into_iter().chain(under.into_iter().flatten().map(|k| *k as usize + SIDE * SIDE))
    }
    fn beside(&self, i: usize, d: (i32, i32)) -> impl Iterator<Item = usize> + '_ {
        beside(self.over(i), d).into_iter().flat_map(|c| self.floors(c))
    }
    /// Il posto in cui sta chi ha i piedi in `p`.
    fn spot(&self, p: Vec3) -> Option<usize> {
        let c = cell(p)?;
        if self.under.is_empty() || !self.under.contains_key(&(c as u32)) || p.y > self.high[c] - 1.5 {
            return Some(c);
        }
        let off = |i: &usize| {
            let (low, roof) = self.room(*i);
            (low - p.y).max(p.y - roof).max(0.0)
        };
        self.floors(c).skip(1).filter(|i| off(i) < 2.5).min_by(|a, b| off(a).total_cmp(&off(b))).or(Some(c))
    }
    fn barred(&self, a: usize, b: usize) -> bool {
        let (lo, hi) = (a.min(b), a.max(b));
        let k = match hi - lo {
            1 => 0,
            SIDE => 1,
            d if d == SIDE + 1 => 2,
            _ => 3,
        };
        self.bars[lo] & 1 << k != 0
    }
    /// Si passa da `a` alla casella accanto `b`? Quanto costa in più. Giù da una parete ci si butta, su ci va solo chi
    /// si arrampica.
    fn step(&self, a: usize, b: usize, long: f32, climb: bool) -> Option<f32> {
        if a.max(b) >= SIDE * SIDE {
            // sotto terra: si passa dove l'aria delle due caselle si tocca per tutta l'altezza di chi cammina
            let ((low, roof), (to, top)) = (self.room(a), self.room(b));
            let rise = to - low;
            return if roof.min(top) - low.max(to) < HEAD {
                None
            } else if rise.abs() < STEEP * 0.95 * long {
                Some(0.0)
            } else if rise < 0.0 {
                Some(JUMP * long)
            } else {
                climb.then_some(HOLD * long + CLIMB * rise)
            };
        }
        let rise = self.high[b] - self.high[a];
        let walk = rise.abs() < STEEP * 0.95 * long && !self.steep[b] && !self.steep[a] && !self.barred(a, b);
        let base = if walk {
            0.0
        } else if rise < -0.02 {
            JUMP * long
        } else if rise < 0.22 && !self.steep[b] {
            // ai piedi di una parete
            0.2
        } else if climb {
            HOLD * long + CLIMB * rise.max(0.0)
        } else {
            return None;
        };
        Some(base + if self.crowd[b] > 0 { CROWD * long } else { 0.0 })
    }
    /// Metri di strada da ogni casella fino a `goal`.
    fn spread(&self, goal: usize, climb: bool) -> Vec<f32> {
        let mut left = vec![f32::MAX; self.size()];
        let mut edge = BinaryHeap::from([Reverse((0, goal as u32))]);
        left[goal] = 0.0;
        while let Some(Reverse((d, i))) = edge.pop() {
            let (d, i) = (d as f32 * 1e-3, i as usize);
            if d > left[i] + 2e-3 {
                continue;
            }
            for a in AROUND {
                // chi insegue va da `j` a `i`
                let long = if a.0 != 0 && a.1 != 0 { CELL * 1.414 } else { CELL };
                for j in self.beside(i, a) {
                    let Some(more) = self.step(j, i, long, climb) else { continue };
                    let t = d + long + more;
                    if t < left[j] - 1e-3 && t < FAR {
                        left[j] = t;
                        edge.push(Reverse(((t * 1e3) as u32, j as u32)));
                    }
                }
            }
        }
        left
    }
}

impl Paths {
    /// Rilegge il terreno.
    pub fn lay(&mut self, soil: &Soil) {
        self.fields.clear();
        self.held.clear();
        self.age += 1;
        self.land = Arc::default();
        if soil.flat() {
            return;
        }
        let mut land = Land {
            high: vec![0.0; SIDE * SIDE],
            steep: vec![false; SIDE * SIDE],
            bars: vec![0; SIDE * SIDE],
            crowd: vec![0; SIDE * SIDE],
            ..Default::default()
        };
        (0..SIDE * SIDE).for_each(|i| land.read(i, soil));
        self.land = Arc::new(land);
    }
    /// Il terreno è cambiato in questo rettangolo mentre si gioca.
    pub fn dig(&mut self, lo: Vec2, hi: Vec2, soil: &Soil) {
        if self.land.high.is_empty() {
            return;
        }
        let land = Arc::make_mut(&mut self.land);
        let at = |v: f32| (((v + HALF) / CELL).max(0.0) as usize).min(SIDE - 1);
        // una casella in più in basso: ognuna guarda anche il terreno fino a quelle che la seguono
        for z in at(lo.y - 2.0 * CELL)..=at(hi.y + CELL) {
            for x in at(lo.x - 2.0 * CELL)..=at(hi.x + CELL) {
                land.read(x + z * SIDE, soil);
            }
        }
        self.age += 1;
    }
    fn count(&mut self, p: &Prop) -> Vec<u32> {
        let g = &p.body.grid;
        let half = g.dims.as_vec3() * g.size * 0.5;
        let mid = p.body.pose.transform_point(g.origin + half);
        let r = half.with_y(0.0).length();
        let n = (r / CELL).ceil() as i32;
        let Some(c) = cell(mid).filter(|_| !p.low && !p.soft && g.count > 0) else { return vec![] };
        let all = (-n..=n).flat_map(|z| (-n..=n).filter_map(move |x| beside(c, (x, z))));
        // conta solo ciò che sbarra la strada a chi cammina, non le volte sopra la testa
        let hits = |i: &usize| p.probe(center(*i).with_y(self.land.high[*i]), 0.52, 0.35, 1.1).is_some_and(|h| h.1 > 3);
        all.filter(hits).map(|i| i as u32).collect()
    }
    /// Una struttura per volta: chi è cambiato, chi è nuovo, chi non c'è più.
    fn watch(&mut self, props: &Props, all: bool) {
        if self.seen != props.age {
            self.seen = props.age;
            let here: HashSet<u32> = props.iter().map(|p| p.body.id).collect();
            self.held.retain(|id, h| {
                let keep = here.contains(id);
                if !keep && !h.1.is_empty() {
                    let land = Arc::make_mut(&mut self.land);
                    h.1.iter().for_each(|&i| land.crowd[i as usize] -= 1);
                    self.age += 1;
                }
                keep
            });
        }
        // se ne guardano tante, ma quelle cambiate da ricontare una per volta: contare costa, guardare no
        let mut redone = 0;
        for _ in 0..if all { props.len() } else { 300.min(props.len()) } {
            self.turn += 1;
            let p = &props[self.turn % props.len()];
            let (id, rev) = (p.body.id, p.body.grid.rev);
            if self.held.get(&id).is_some_and(|h| h.0 == rev) {
                continue;
            }
            redone += 1;
            if !all && redone > 1 {
                self.turn -= 1;
                break;
            }
            let now = self.count(p);
            // quasi sempre un buco in una struttura non cambia da che parte si passa
            if self.held.get(&id).map_or(&[][..], |h| &h.1) != now {
                let old = self.held.get(&id).map_or(&[][..], |h| &h.1);
                let land = Arc::make_mut(&mut self.land);
                now.iter().for_each(|&i| land.crowd[i as usize] = land.crowd[i as usize].saturating_add(1));
                old.iter().for_each(|&i| land.crowd[i as usize] -= 1);
                self.age += 1;
            }
            self.held.insert(id, (rev, now));
        }
    }

    /// Le prime `hunted` mete sono prede: verso di loro ci si può anche arrampicare.
    pub fn update(&mut self, goals: impl Iterator<Item = Vec3>, hunted: usize, props: &Props, tick: u32) {
        if self.land.high.is_empty() {
            return;
        }
        if self.held.is_empty() {
            self.watch(props, true);
        } else if tick.is_multiple_of(2) {
            self.watch(props, false);
        }
        for (k, p) in goals.enumerate() {
            if self.fields.len() <= k {
                self.fields.push(Field::default());
            }
            let f = &mut self.fields[k];
            f.climb = k < hunted;
            if let Some((_, end)) = f.wave.take_if(|w| w.0 <= tick) {
                f.left = end.into_inner().unwrap().recv().unwrap();
            }
            let now = self.land.spot(p).map(|c| (c, self.age));
            if f.wave.is_some() || now.is_none() || f.from == now {
                continue;
            }
            f.from = now;
            let (land, goal) = (self.land.clone(), now.unwrap().0);
            if f.left.is_empty() {
                // la prima volta si aspetta: senza numeri nessuno sa dove andare
                f.left = land.spread(goal, k < hunted);
                continue;
            }
            let (tx, end) = channel();
            post().send(Box::new(move || _ = tx.send(land.spread(goal, k < hunted)))).unwrap();
            f.wave = Some((tick + WAIT, Mutex::new(end)));
        }
    }
    fn step(&self, a: usize, b: usize, long: f32, climb: bool) -> Option<f32> {
        self.land.step(a, b, long, climb)
    }

    /// Ci si va dritti, camminando, senza niente in mezzo?
    pub fn clear(&self, soil: &Soil, from: Vec3, to: Vec3) -> bool {
        if let Some(h) = soil.hulk.as_ref().filter(|h| h.holds(from, soil.bare(from))) {
            return h.nav.clear(h.local(from), h.local(to));
        }
        self.open(from, to)
    }
    fn open(&self, from: Vec3, to: Vec3) -> bool {
        if self.land.high.is_empty() {
            return true;
        }
        let d = flat(to - from);
        let n = (d.length() / 0.35).ceil();
        let land = &self.land;
        let Some(mut last) = land.spot(from) else { return true };
        let all = (1..=n as usize).all(|k| {
            let Some(c) = cell(from + d * (k as f32 / n)) else { return true };
            let was = land.over(last);
            if c == was {
                return true;
            }
            let slant = c % SIDE != was % SIDE && c / SIDE != was / SIDE;
            let long = if slant { CELL * 1.414 } else { CELL };
            let next = land.floors(c).find(|b| self.step(last, *b, long, false).is_some_and(|m| m == 0.0));
            last = next.unwrap_or(last);
            next.is_some()
        });
        // la preda può stare un piano più su, o più giù
        all && (land.under.is_empty() || land.spot(to).is_none_or(|b| b == last))
    }
    /// Metri di strada fino alla preda `who`, se la si può raggiungere.
    pub fn left(&self, soil: &Soil, from: Vec3, who: usize) -> Option<f32> {
        if let Some(h) = soil.hulk.as_ref().filter(|h| h.holds(from, soil.bare(from))) {
            return h.nav.left(h.local(from), Some(who));
        }
        let f = self.fields.get(who)?;
        f.left.get(self.land.spot(from)?).copied().filter(|d| *d < f32::MAX)
    }
    /// Dove puntare per andare da `from` alla preda `who`, che sta in `to`.
    pub fn way(&self, soil: &Soil, from: Vec3, to: Vec3, who: usize) -> Vec3 {
        if let Some(aim) = soil.hulk.as_ref().and_then(|h| h.way(from, to, who, |p| soil.bare(p))) {
            return aim;
        }
        self.plain(from, to, who)
    }
    /// La stessa cosa quando si resta per terra.
    fn plain(&self, from: Vec3, to: Vec3, who: usize) -> Vec3 {
        if self.land.high.is_empty() || flat(to - from).length() < 15.0 && self.open(from, to) {
            return to;
        }
        let Some(f) = self.fields.get(who).filter(|f| !f.left.is_empty()) else { return to };
        let land = &self.land;
        let Some(start) = land.spot(from) else { return to };
        // un pavimento appena scavato l'ultima onda non lo conosce ancora
        let left = |i: usize| f.left.get(i).copied().unwrap_or(f32::MAX);
        let (mut at, mut aim) = (start, None);
        for k in 0..12 {
            let next = AROUND
                .iter()
                .flat_map(|&a| {
                    let long = if a.0 != 0 && a.1 != 0 { CELL * 1.414 } else { CELL };
                    land.beside(at, a).filter_map(move |j| {
                        // spinto contro una parete, riparte dalla casella buona più vicina
                        let more = if left(at) == f32::MAX { 0.0 } else { self.step(at, j, long, f.climb)? };
                        Some((left(j) + long + more, j))
                    })
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((d, j)) = next.filter(|n| n.0 < f32::MAX) else { break };
            if left(at) < f32::MAX && left(j) >= left(at) || d == f32::MAX {
                break;
            }
            if k > 1 && !self.open(from, land.mid(j)) {
                break;
            }
            (at, aim) = (j, Some(land.mid(j)));
        }
        match aim {
            Some(p) => {
                let d = flat(p - from);
                let q = from + d.normalize_or(Vec3::X) * d.length().max(AHEAD);
                vec3(q.x, to.y, q.z)
            }
            None => to,
        }
    }
}
