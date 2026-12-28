//! Urti: che cosa si rompe quando due cose si scontrano.
//!
//! Il motore fisico dice dove si toccano e con che spinta; qui si decide il resto, con le stesse regole per ogni materia.
//!
//! - Chi è lungo si piega. Un pezzo è uno scheletro di sezioni (`Frame`): l'urto fa leva su ognuna, e cede quella in cui
//!   lo sforzo supera ciò che la materia regge. Un ramo sottile si spezza dove uno grosso tiene, senza regole apposta.
//! - Chi è fragile si frantuma se la botta è abbastanza secca: contro la terra lo è meno che contro la pietra.
//! - Chi viene colpito si scava secondo l'energia dell'urto e secondo chi dei due è più duro.
//!
//! Le chiome non si urtano con niente: nella fisica un albero è fatto solo del suo legno, e le foglie si strappano.
use super::matter::{self, Break};
use super::voxel::{DIRS, Grid, hash3, mat, voronoi};
use super::{Chunk, DT, Ev, MAX_CHUNKS, Out, Shot, Snd, Way, World, min_cells};
use bevy::math::{IVec3, Mat3, Quat, Vec3};
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis, MassProperties, Pose,
    RigidBodyBuilder, RigidBodyHandle, SharedShape,
};

/// Urti risolti in un passo: gli altri, più deboli, fanno solo rumore.
const MOST: usize = 5;
/// Sezioni che possono cedere nello stesso urto.
const CUTS: usize = 3;
/// Quante volte può spezzarsi ciò che si piega, e ciò che si frantuma.
const SNAPS: u8 = 4;
const SPLITS: u8 = 2;
/// Joule sotto i quali chi viene colpito non se ne accorge.
const DENT: f32 = 350.0;
/// Chi è piantato oscilla invece di prendere tutta la botta: quante volte la fa durare di più.
const SWAY: f32 = 2.0;
/// Joule per metro quadro che ci vogliono a strappare una sezione piantata: un albero che cade ne spende, e il bosco non
/// viene giù come un domino.
const TEAR: f32 = 6.0e4;
/// Oltre questi cubetti una struttura non è più una trave: le restano crateri e crepe.
const BEAM: usize = 12_000;
/// Metri cubi sotto i quali un pezzo di legno bruciato non è più un pezzo.
const CINDER: f32 = 0.2;
/// Capsule con cui la fisica vede un pezzo di legno.
const CAPS: usize = 10;
/// Metri cubi da cui un pezzo di muro è una lastra: a ogni botta si sbriciola dove tocca, e il resto continua a scendere.
pub const SLAB: f32 = 1.2;
/// Quanto della corsa resta a una lastra dopo aver sbriciolato il bordo che ha toccato.
const KEEP: f32 = 0.90;
/// Lato, in metri, dei blocchi in cui si spacca una lastra che batte forte.
const BLOCK: f32 = 3.4;
/// Fin dove, in metri sopra il bordo sbriciolato, una botta forte apre la lastra in blocchi.
const SHOCK: f32 = 2.4;
/// Lato delle pareti in cui si apre una scatola di muri che perde il piede.
const WALL: f32 = 5.0;
/// Metri del pezzo più grande che resta intero quando mezzo edificio tocca terra.
const LUMP: f32 = 6.0;
/// Metri cubi sotto i quali un pezzo del bordo che si schiaccia è solo calcinaccio.
const CRUMB: f32 = 0.14;
/// Metri di altezza oltre i quali un muro staccato non resta in piedi.
const STAND: f32 = 2.2;
/// Da quanti metri cubi un pezzo di edificio pesa troppo per restare appoggiato a qualcosa.
const HOUSE: f32 = 12.0;
/// Quante volte è più alto che largo ciò che va giù come una torre, tutto d'un pezzo.
const SLIM: f32 = 1.8;
/// Quanto una torre accelera mentre si piega, in rad/s² per ogni radiante, oltre a ciò che farebbe da sola: una torre
/// vera di venti metri ci mette quattro secondi, e sembrava al rallentatore.
const TOPPLE: f32 = 1.6;
/// Metri sotto i quali un pezzo non si piega: cade intero.
const LONG: f32 = 4.0;
/// Metri al secondo, contando anche la punta, sotto i quali un pezzo è fermo e non si piega.
const STIR: f32 = 1.0;
/// Quanto della resistenza della materia tengono i giunti: un muro si apre nella malta, un assito nei chiodi.
pub const JOINT: f32 = 0.05;
const NAILS: f32 = 0.25;
/// Secondi che ci mette una crepa ad aprirsi, e la velocità massima, in rad/s, che dà ai due monconi.
const TEAR_TIME: f32 = 0.12;
const FLING: f32 = 0.5;
/// Chili da cui un legno è un tronco: ciò che colpisce non lo ferma, lo sfonda se ci arriva abbastanza forte.
pub const LOG: f32 = 300.0;
/// Joule, per unità di resistenza, sotto i quali un tronco si ferma contro un muro invece di passarci.
const HOLD: f32 = 0.7e4;
/// Quanto è più larga la breccia di un tronco rispetto a quella di un sasso con la stessa forza: preme per tutta la lunghezza.
const BRUNT: f32 = 8.0;
/// Quanto si piegano due monconi, in radianti, prima che si strappi il lato rimasto chiuso; e un tronco sul suo ceppo, dove
/// la tacca si chiude a metà caduta e la fibra non regge oltre.
const FOLD: f32 = 0.42;
const FIBRE: f32 = 0.9;
/// Quanto la piega si frena da sola, in 1/s: il muro che si schiaccia sul lato chiuso assorbe la corsa.
const STIFF: f32 = 1.2;
/// Secondi dopo i quali una cerniera si strappa comunque.
const HOLDS: f32 = 2.5;
/// Quanta parte della spinta di `TOPPLE` arriva a chi sta sopra una crepa: resta indietro, e la torre si vede piegare.
const LAG: f32 = 0.45;
/// Quanta parte dell'altezza di una torre si schiaccia al piede appena cede: ci si siede sopra mentre si inclina.
const SQUAT: f32 = 0.09;
const NONE: u32 = u32::MAX;

/// Ciò che si è rotto ma non ancora staccato: due monconi, o un tronco e il suo ceppo, uniti dal lato che non si è aperto.
pub struct Hinge {
    joint: ImpulseJointHandle,
    /// I due pezzi; il ceppo è un corpo fermo, e non un pezzo.
    ends: [u32; 2],
    stump: Option<RigidBodyHandle>,
    /// Chi dei due sta sopra.
    top: usize,
    /// Dov'è adesso, com'è girata la cerniera rispetto a ognuno, e com'era girato l'uno rispetto all'altro.
    at: Vec3,
    frame: [Quat; 2],
    rest: Quat,
    give: f32,
    age: f32,
}

/// Una sezione del pezzo.
struct Knot {
    mid: Vec3,
    /// Metri quadri, e come sono sparsi attorno al mezzo.
    area: f32,
    spread: Mat3,
    /// Sforzo che regge, in Pa.
    flex: f32,
    /// Peso, chiome comprese, e il suo centro.
    mass: f32,
    com: Vec3,
    /// La sezione da cui viene; `tied` se ci si arriva anche per un'altra strada, e tagliare lì non stacca niente.
    up: u32,
    tied: bool,
}
/// Una spinta su un pezzo, in newton, nel suo sistema di riferimento.
pub struct Load {
    at: Vec3,
    push: Vec3,
}

/// Lo scheletro di un pezzo.
pub struct Frame {
    knots: Vec<Knot>,
    /// Di quale sezione è ogni cubetto; le foglie seguono il ramo più vicino.
    of: Vec<u32>,
}

/// Distanza in passi da `seeds`, solo attraverso ciò che è solido, e l'ordine in cui ci si arriva.
fn sweep(g: &Grid, seeds: Vec<usize>, far: &mut [u32]) -> Vec<usize> {
    let mut line = seeds;
    line.iter().for_each(|&i| far[i] = 0);
    let mut k = 0;
    while k < line.len() {
        let i = line[k];
        k += 1;
        let c = g.cell_of(i);
        for d in DIRS {
            if let Some(j) = g.idx(c + d).filter(|&j| far[j] == NONE && matter::firm(g.cells[j])) {
                far[j] = far[i] + 1;
                line.push(j);
            }
        }
    }
    line
}

impl Frame {
    /// `roots`: dove è piantato; vuoto per un pezzo sciolto, che si legge da una punta all'altra.
    pub fn new(g: &Grid, roots: Vec<usize>) -> Frame {
        let mut far = vec![NONE; g.cells.len()];
        let mut order = vec![];
        let mut seeds = roots;
        let mut from = 0;
        loop {
            if seeds.is_empty() {
                let Some(s) = (from..g.cells.len()).find(|&i| far[i] == NONE && matter::firm(g.cells[i])) else { break };
                from = s;
                // la punta più lontana da un punto qualsiasi, e attorno a lei quanto basta a coprire tutta la sezione
                let mut test = far.clone();
                let line = sweep(g, vec![s], &mut test);
                let tip = *line.last().unwrap();
                let long = test[tip].max(1) as f32 / 1.4;
                let r = (line.len() as f32 / long / std::f32::consts::PI).sqrt() * g.size * 1.1;
                let end = g.center(g.cell_of(tip));
                seeds = line.into_iter().filter(|&i| g.center(g.cell_of(i)).distance(end) <= r).collect();
            }
            order.extend(sweep(g, std::mem::take(&mut seeds), &mut far));
        }
        let mut f = Frame { knots: vec![], of: vec![NONE; g.cells.len()] };
        let band = (0.2 / g.size).round().max(1.0) as u32;
        for &s in &order {
            if f.of[s] == NONE {
                f.grow(g, s, &far, band);
            }
        }
        f.dress(g, order);
        f
    }

    /// Una sezione nuova: i cubetti alla stessa distanza che si toccano.
    fn grow(&mut self, g: &Grid, s: usize, far: &[u32], band: u32) {
        let id = self.knots.len() as u32;
        let level = far[s] / band;
        self.of[s] = id;
        let (mut part, mut k, mut up, mut tied) = (vec![s], 0, NONE, false);
        while k < part.len() {
            let c = g.cell_of(part[k]);
            k += 1;
            for n in 0..27 {
                let d = IVec3::new(n % 3, n / 3 % 3, n / 9) - 1;
                let Some(j) = g.idx(c + d).filter(|&j| far[j] != NONE) else { continue };
                if far[j] / band == level && self.of[j] == NONE {
                    self.of[j] = id;
                    part.push(j);
                } else if d.abs().element_sum() == 1 && far[j] / band + 1 == level && self.of[j] != up {
                    let other = self.of[j];
                    if up == NONE {
                        up = other;
                    } else {
                        tied = true;
                        self.tie(up, other);
                    }
                }
            }
        }
        let n = part.len() as f32;
        let mid = part.iter().map(|&i| g.center(g.cell_of(i))).sum::<Vec3>() / n;
        let mut spread = Mat3::from_diagonal(Vec3::splat(g.size * g.size / 12.0));
        for &i in &part {
            let d = g.center(g.cell_of(i)) - mid;
            spread += Mat3::from_cols(d * d.x, d * d.y, d * d.z) * (1.0 / n);
        }
        // un ramo in diagonale ha più cubetti per sezione di quanti ne conti davvero: vale la distanza tra due sezioni
        let step = band as f32 * g.size;
        let long = self.knots.get(up as usize).map_or(step, |u| u.mid.distance(mid)).clamp(step * 0.58, step);
        // niente si spezza due volte allo stesso modo
        let luck = 0.8 + 0.4 * hash3(g.cell_of(s), 51);
        let flex = part.iter().map(|&i| g.matter(i).flex * (1.0 - 0.6 * g.wear[i].min(1.0))).sum::<f32>() / n * luck;
        let area = n * g.size.powi(3) / long;
        self.knots.push(Knot { mid, area, spread, flex, mass: 0.0, com: Vec3::ZERO, up, tied });
    }
    /// Due sezioni si ricongiungono: in mezzo c'è un anello, e nessun taglio solo lo apre.
    fn tie(&mut self, mut a: u32, mut b: u32) {
        while a != b && a != NONE && b != NONE {
            let k = if a > b { &mut a } else { &mut b };
            let knot = &mut self.knots[*k as usize];
            knot.tied = true;
            *k = knot.up;
        }
    }
    /// Le foglie seguono il ramo più vicino, e ogni sezione prende il suo peso.
    fn dress(&mut self, g: &Grid, mut line: Vec<usize>) {
        let mut k = 0;
        while k < line.len() {
            let i = line[k];
            k += 1;
            let c = g.cell_of(i);
            for d in DIRS {
                if let Some(j) = g.idx(c + d).filter(|&j| g.cells[j] != 0 && self.of[j] == NONE) {
                    self.of[j] = self.of[i];
                    line.push(j);
                }
            }
        }
        let vol = g.size.powi(3);
        for i in line {
            let (m, n) = (g.matter(i).density * vol, &mut self.knots[self.of[i] as usize]);
            n.mass += m;
            n.com += g.center(g.cell_of(i)) * m;
        }
        self.knots.iter_mut().for_each(|n| n.com /= n.mass.max(1e-6));
    }

    fn at(&self, p: Vec3) -> usize {
        let d = |k: &usize| self.knots[*k].mid.distance_squared(p);
        (0..self.knots.len()).min_by(|a, b| d(a).total_cmp(&d(b))).unwrap()
    }

    /// Dove cede sotto queste spinte: le sezioni più sforzate, la peggiore per prima. `free` = niente lo tiene fermo.
    pub fn yields(&self, loads: &[Load], free: bool) -> Vec<usize> {
        let n = self.knots.len();
        if n < 2 {
            return vec![];
        }
        // come accelera ogni punto di un corpo rigido spinto così: da lì viene lo sforzo che passa in ogni sezione
        let mass: f32 = self.knots.iter().map(|k| k.mass).sum();
        let com = self.knots.iter().map(|k| k.com * k.mass).sum::<Vec3>() / mass;
        let mut lag = Mat3::ZERO;
        for k in &self.knots {
            let r = k.com - com;
            let own = 2.0 * k.mass * k.area / std::f32::consts::TAU;
            lag += (Mat3::from_diagonal(Vec3::splat(r.length_squared())) - Mat3::from_cols(r * r.x, r * r.y, r * r.z)) * k.mass
                + Mat3::from_diagonal(Vec3::splat(own));
        }
        let push: Vec3 = loads.iter().map(|l| l.push).sum();
        let turn: Vec3 = loads.iter().map(|l| (l.at - com).cross(l.push)).sum();
        let (line, spin) = if free { (push / mass, lag.inverse() * turn) } else { (Vec3::ZERO, Vec3::ZERO) };
        let mut sum: Vec<(Vec3, Vec3)> = self
            .knots
            .iter()
            .map(|k| {
                let p = (line + spin.cross(k.com - com)) * k.mass;
                (p, k.com.cross(p))
            })
            .collect();
        for l in loads {
            let s = &mut sum[self.at(l.at)];
            s.0 -= l.push;
            s.1 -= l.at.cross(l.push);
        }
        let mut worst: Vec<(f32, usize)> = vec![];
        for i in (0..n).rev() {
            let (k, (p, l)) = (&self.knots[i], sum[i]);
            let Some(u) = self.knots.get(k.up as usize) else { continue };
            let up = &mut sum[k.up as usize];
            (up.0, up.1) = (up.0 + p, up.1 + l);
            if k.tied {
                continue;
            }
            let along = (u.mid - k.mid).normalize_or(Vec3::Y);
            let bend = l - ((k.mid + u.mid) * 0.5).cross(p);
            let bend = bend - along * bend.dot(along);
            let side = bend.cross(along).normalize_or(Vec3::X);
            let thin = if k.area < u.area { k } else { u };
            // 1,9 volte lo scarto è la fibra più lontana dal mezzo, per una sezione tonda come per una rettangolare
            let deep = (thin.spread * side).dot(side).max(1e-6).sqrt();
            let stress = 1.9 * bend.length() / (thin.area * deep) + p.dot(along).abs() / thin.area;
            let ratio = stress / k.flex.max(1.0);
            if ratio > 1.0 {
                worst.push((ratio, i));
            }
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut cuts: Vec<usize> = vec![];
        for (_, i) in worst {
            let k = &self.knots[i];
            // lì vicino si è già rotto: lo sforzo si è scaricato
            let apart = |c: &usize| self.knots[*c].mid.distance(k.mid) > (3.0 * k.area.sqrt()).max(0.8);
            if cuts.iter().all(apart) {
                cuts.push(i);
                if cuts.len() == CUTS {
                    break;
                }
            }
        }
        cuts
    }

    /// I pezzi in cui lo dividono questi tagli; il primo è quello della radice.
    pub fn split(&self, g: &Grid, cuts: &[usize]) -> Vec<Vec<usize>> {
        let mut part = vec![0usize; self.knots.len()];
        // sezioni appena oltre un taglio: lì il legno si strappa a schegge
        let mut edge = vec![(0u32, 0usize); self.knots.len()];
        for i in 0..self.knots.len() {
            let up = self.knots[i].up as usize;
            if let Some(c) = cuts.iter().position(|c| *c == i) {
                part[i] = c + 1;
                edge[i] = (2, part[up]);
            } else if up < i {
                part[i] = part[up];
                edge[i] = (edge[up].0.saturating_sub(1), edge[up].1);
            }
        }
        let mut out = vec![vec![]; cuts.len() + 1];
        for i in g.solid().filter(|&i| self.of[i] != NONE) {
            let k = self.of[i] as usize;
            let (near, back) = edge[k];
            let torn = near > 0 && g.matter(i).kind == Break::Splinter && {
                let up = &self.knots[self.knots[k].up as usize % self.knots.len()];
                let along = (self.knots[k].mid - up.mid).normalize_or(Vec3::Y);
                let off = g.center(g.cell_of(i)) - self.knots[k].mid;
                let fibre = ((off - along * off.dot(along)) / g.size).round().as_ivec3();
                hash3(fibre, 52) * 2.0 > 2.4 - near as f32 * 0.7
            };
            out[if torn { back } else { part[k] }].push(i);
        }
        out.retain(|p| !p.is_empty());
        out
    }

    /// Capsule lungo tronco e rami; vuoto se il pezzo non è fatto di rami ma di lastre.
    fn caps(&self) -> Vec<(Vec3, Vec3, f32)> {
        let r = |k: &Knot| (k.area / std::f32::consts::PI).sqrt();
        // una sezione tonda è raccolta attorno al suo mezzo, quella di una lastra no
        let round = |k: &&Knot| {
            let s = k.spread;
            s.x_axis.x + s.y_axis.y + s.z_axis.z < 3.0 * k.area / std::f32::consts::TAU
        };
        let all: f32 = self.knots.iter().map(|k| k.area).sum();
        if self.knots.iter().filter(round).map(|k| k.area).sum::<f32>() < 0.6 * all {
            return vec![];
        }
        let mut seen = vec![false; self.knots.len()];
        let mut out: Vec<(Vec3, Vec3, f32)> = vec![];
        for i in (0..self.knots.len()).rev() {
            let (mut path, mut k) = (vec![], i);
            while !std::mem::replace(&mut seen[k], true) {
                path.push(k);
                match self.knots[k].up {
                    NONE => break,
                    u => k = u as usize,
                }
            }
            let joint = !path.is_empty() && *path.last().unwrap() != k;
            if joint {
                path.push(k);
            }
            if path.len() < 2 && !(self.knots.len() == 1) {
                continue;
            }
            let wide = path.iter().map(|&k| r(&self.knots[k])).sum::<f32>() / path.len().max(1) as f32;
            let long = self.knots[path[0]].mid.distance(self.knots[*path.last().unwrap()].mid);
            // un bozzo, non un ramo
            if joint && long < wide * 1.5 {
                continue;
            }
            let mut todo = vec![(0, path.len() - 1)];
            while let Some((a, b)) = todo.pop() {
                let (p, q) = (self.knots[path[a]].mid, self.knots[path[b]].mid);
                let d = (q - p).normalize_or(Vec3::Y);
                let off = |k: usize| (self.knots[path[k]].mid - p).reject_from(d).length();
                let bow = (a + 1..b).max_by(|x, y| off(*x).total_cmp(&off(*y)));
                if let Some(m) = bow.filter(|&m| off(m) > wide * 0.6) {
                    todo.extend([(a, m), (m, b)]);
                    continue;
                }
                let r = path[a..=b].iter().map(|&k| r(&self.knots[k])).sum::<f32>() / (b + 1 - a) as f32 * 0.92;
                // la punta tonda non deve uscire dal pezzo: al nascere si troverebbe dentro il ceppo da cui si è staccato
                let trim = |end: bool| if end { r.min(p.distance(q) * 0.45) } else { 0.0 };
                out.push((p + d * trim(a == 0), q - d * trim(b == path.len() - 1 && !joint), r));
            }
        }
        out.sort_by(|a, b| {
            let v = |c: &(Vec3, Vec3, f32)| c.2 * c.2 * (c.0.distance(c.1) + c.2);
            v(b).total_cmp(&v(a))
        });
        out.truncate(CAPS);
        out
    }
}

/// Peso, baricentro e inerzia veri: la sagoma con cui si urta è solo un'approssimazione. Le foglie contano solo se non
/// c'è altro: un ramo che posa a terra le ha anche sottoterra, e il suo mezzo deve restare nel legno.
pub fn heft(g: &Grid) -> MassProperties {
    let (vol, mut mass, mut com) = (g.size.powi(3), 0.0, Vec3::ZERO);
    let mut dens = [0.0f32; 256];
    (0..=255u8).for_each(|m| dens[m as usize] = matter::of(m).density * vol);
    let bare = !g.solid().any(|i| matter::firm(g.cells[i]));
    let all = g.solid().filter(|&i| bare || matter::firm(g.cells[i]));
    let all: Vec<(Vec3, f32)> = all.map(|i| (g.center(g.cell_of(i)), dens[g.cells[i] as usize])).collect();
    for (p, m) in &all {
        mass += m;
        com += *p * *m;
    }
    com /= mass.max(1e-6);
    let mut lag = Mat3::from_diagonal(Vec3::splat(mass * g.size * g.size / 6.0));
    for (p, m) in &all {
        let r = *p - com;
        lag += (Mat3::from_diagonal(Vec3::splat(r.length_squared())) - Mat3::from_cols(r * r.x, r * r.y, r * r.z)) * *m;
    }
    MassProperties::with_inertia_matrix(com, mass, lag)
}

/// Le capsule raccontano il pezzo, o ne lasciano fuori troppo: un ramo bruciato e contorto, visto solo in parte, col peso
/// da un'altra parte affondava nel terreno e ne saltava fuori di continuo.
fn tells(g: &Grid, caps: &[(Vec3, Vec3, f32)]) -> bool {
    let firm: Vec<usize> = g.solid().filter(|&i| matter::firm(g.cells[i])).collect();
    let some = firm.iter().step_by(firm.len() / 200 + 1).map(|&i| g.center(g.cell_of(i)));
    let held = |p: &Vec3| {
        caps.iter().any(|&(a, b, r)| {
            let d = b - a;
            let t = ((*p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a + d * t) < r + g.size * 1.5
        })
    };
    // e arrivano da un capo all'altro: una punta scoperta affonda, e il peso ci va dietro
    let ends = |v: Vec3| {
        let far = firm.iter().map(|&i| g.center(g.cell_of(i)).dot(v)).fold(f32::MIN, f32::max);
        let cap = caps.iter().map(|&(a, b, r)| a.dot(v).max(b.dot(v)) + r).fold(f32::MIN, f32::max);
        cap > far - g.size * 2.0
    };
    let all = firm.len().div_ceil(firm.len() / 200 + 1);
    some.filter(held).count() * 4 >= all * 3
        && [Vec3::X, Vec3::Y, Vec3::Z].into_iter().all(|v| ends(v) && ends(-v))
}

/// Con che forma la fisica vede un pezzo duro, e quanti metri cubi ha senza le foglie. Niente se è fatto solo di quelle.
pub fn shape(g: &Grid) -> Option<(ColliderBuilder, f32)> {
    let vol = g.solid().filter(|&i| matter::firm(g.cells[i])).count() as f32 * g.size.powi(3);
    if vol == 0.0 {
        return None;
    }
    let mut parts = vec![];
    // il carbone di un tronco è ancora un tronco
    if g.matter_of_main().kind == Break::Splinter || g.main() == mat::COAL {
        let caps = Frame::new(g, vec![]).caps();
        if tells(g, &caps) {
            parts.extend(caps.into_iter().map(|(a, b, r)| (Pose::IDENTITY, SharedShape::capsule(a, b, r))));
        }
    }
    if parts.is_empty() {
        let fit = |(c, h): (Vec3, Vec3)| {
            let h = h * 0.94;
            (Pose::from_translation(c), SharedShape::cuboid(h.x, h.y, h.z))
        };
        parts.extend(g.tight(6).into_iter().map(fit));
    }
    Some((ColliderBuilder::compound(parts).mass_properties(heft(g)), vol))
}

/// Mezzo edificio.
fn huge(c: &Chunk) -> bool {
    c.body.grid.count as f32 * c.body.grid.size.powi(3) > HOUSE
}
/// Un pezzo lungo batte per tutta la lunghezza: la polvere si alza da ogni parte, non da un punto solo.
fn slam(g: &Grid, pose: Pose, com: Vec3, y: f32, m: u8) -> [Ev; 4] {
    let long = g.dims.max_element();
    let axis = if g.dims.y == long { Vec3::Y } else if g.dims.x == long { Vec3::X } else { Vec3::Z };
    let line = (pose.rotation * axis).with_y(0.0) * long as f32 * g.size;
    [-0.45, -0.15, 0.15, 0.45].map(|k| Ev::Fell { at: (com + line * k).with_y(y), m, bulk: 2.3 })
}
/// Quanto è alto da terra a cima, per come è messo adesso.
fn height(c: &Chunk) -> f32 {
    (c.body.grid.dims.as_vec3() * c.body.grid.size).dot((c.body.pose.rotation.inverse() * Vec3::Y).abs())
}
/// Mezzo edificio ancora in piedi: viene giù mangiandosi il piede. Coricato o ormai basso si crepa come ogni lastra: a
/// sbriciolarlo dal basso fino in fondo sembrava che si sciogliesse.
fn upright(c: &Chunk) -> bool {
    wall(c) && huge(c) && height(c) > LUMP
}
/// Un pezzo grosso, alto e stretto: una torre che va giù intera.
fn slim(c: &Chunk) -> bool {
    let g = &c.body.grid;
    g.dims.y as f32 > SLIM * g.dims.x.max(g.dims.z) as f32 && huge(c)
}

/// Un pezzo di muro abbastanza grosso da essere una lastra.
fn wall(c: &Chunk) -> bool {
    let g = &c.body.grid;
    g.count as f32 * g.size.powi(3) >= SLAB && matches!(matter::of(c.main).kind, Break::Chunk | Break::Shatter)
}
fn branchy(g: &Grid) -> bool {
    g.matter_of_main().kind == Break::Splinter && g.solid().filter(|&i| matter::firm(g.cells[i])).count() <= BEAM
}
/// Con che forma la fisica vede una struttura ferma. Un albero sono poche capsule: contro i suoi cubetti uno per uno, un
/// tronco che gli rotola addosso costava decine di contatti. Il resto è fatto dei suoi cubetti.
pub fn planted(g: &Grid) -> Option<SharedShape> {
    let caps = if branchy(g) { Frame::new(g, vec![]).caps() } else { vec![] };
    if !caps.is_empty() {
        let part = |(a, b, r)| (Pose::IDENTITY, SharedShape::capsule(a - g.origin, b - g.origin, r));
        return Some(SharedShape::compound(caps.into_iter().map(part).collect()));
    }
    let cells: Vec<IVec3> = g.solid().filter(|&i| matter::firm(g.cells[i])).map(|i| g.cell_of(i)).collect();
    (!cells.is_empty()).then(|| SharedShape::voxels(Vec3::splat(g.size), &cells))
}

/// Che cosa c'è dall'altra parte di un contatto.
#[derive(Clone, Copy, PartialEq)]
enum Other {
    Ground,
    Prop(usize),
    Chunk,
}
struct Touch {
    at: Vec3,
    /// Verso dove è spinto il pezzo, con quanta forza per secondo, e a che velocità ci è arrivato.
    n: Vec3,
    push: f32,
    speed: f32,
    other: Other,
    /// Le due materie che si toccano.
    own: u8,
    with: u8,
}

/// Dove un pezzo si spezza, nel suo sistema di riferimento.
struct Crack {
    mid: Vec3,
    along: Vec3,
    /// Verso il lato che si apre, e quanto dista il bordo.
    open: Vec3,
    reach: f32,
    /// Quanto dista l'altro bordo, quello che resta chiuso.
    back: f32,
    wide: f32,
    /// Sforzo diviso per quello che regge: oltre 1 cede.
    over: f32,
    /// Quanto girano in più i due monconi appena si lasciano.
    kick: [Vec3; 2],
}

/// La sezione più affaticata di un pezzo che si muove libero con le spinte `loads` addosso. Le spinte dicono come accelera;
/// a ogni taglio, ciò che manca perché la parte oltre il taglio acceleri così glielo deve dare il muro. Conta la trazione.
fn bend(g: &Grid, loads: &[Load], spin: Vec3) -> Option<Crack> {
    /// Una fetta di cubetti: peso, primo e secondo momento; poi area, bordo e resistenza della sezione.
    #[derive(Clone, Copy)]
    struct Slice {
        m: f32,
        s: Vec3,
        t: Mat3,
        n: f32,
        c: Vec3,
        q: Mat3,
        lo: Vec3,
        hi: Vec3,
        flex: f32,
    }
    let none = Slice { m: 0.0, s: Vec3::ZERO, t: Mat3::ZERO, n: 0.0, c: Vec3::ZERO, q: Mat3::ZERO, lo: Vec3::MAX, hi: Vec3::MIN, flex: 0.0 };
    let outer = |a: Vec3, b: Vec3| Mat3::from_cols(a * b.x, a * b.y, a * b.z);
    let mut rows = [0, 1, 2].map(|k| vec![none; g.dims[k] as usize]);
    // un campione basta: il passo non divide i lati, se no conta sempre le stesse file
    let step = [1usize, 7, 13, 19, 29, 37, 53].into_iter().rfind(|&s| {
        s == 1 || g.count / s > 5000 && g.dims.x % s as i32 != 0 && g.dims.y % s as i32 != 0
    });
    let mid = g.centroid();
    let cube = g.size.powi(3) * step? as f32;
    for i in g.solid().step_by(step?) {
        let at = g.cell_of(i);
        let r = g.center(at) - mid;
        let mt = matter::of(g.cells[i]);
        let (m, rr) = (mt.density * cube, outer(r, r));
        let hold = mt.flex * if mt.kind == Break::Splinter { NAILS } else { JOINT };
        for k in 0..3 {
            let w = &mut rows[k][at[k] as usize];
            (w.m, w.s, w.t) = (w.m + m, w.s + r * m, w.t + rr * m);
            (w.n, w.c, w.q) = (w.n + 1.0, w.c + r, w.q + rr);
            (w.lo, w.hi, w.flex) = (w.lo.min(r), w.hi.max(r), w.flex + hold);
        }
    }
    let sum = rows[0].iter().fold(none, |a, b| Slice { m: a.m + b.m, s: a.s + b.s, t: a.t + b.t, ..none });
    let com = sum.s / sum.m;
    let heavy = |s: Vec3, t: Mat3, m: f32, about: Vec3| {
        // momento d'inerzia attorno a un punto, dai momenti presi dallo zero
        let t = t - outer(s, about) - outer(about, s) + outer(about, about) * m;
        Mat3::from_diagonal(Vec3::splat(t.x_axis.x + t.y_axis.y + t.z_axis.z)) - t
    };
    let inert = heavy(sum.s, sum.t, sum.m, com);
    let push: Vec3 = loads.iter().map(|l| l.push).sum();
    let turn: Vec3 = loads.iter().map(|l| (l.at - mid - com).cross(l.push)).sum();
    let twist = inert.inverse() * (turn - spin.cross(inert * spin));
    // la gravità accelera tutti allo stesso modo e non piega niente: ogni punto accelera di `rest + b * r`
    let skew = |w: Vec3| Mat3::from_cols(w.cross(Vec3::X), w.cross(Vec3::Y), w.cross(Vec3::Z));
    let b = skew(twist) + skew(spin) * skew(spin);
    let rest = push / sum.m - b * com;

    let mut best: Option<Crack> = None;
    for (k, rows) in rows.iter().enumerate() {
        let along = Vec3::AXES[k];
        let (mut m, mut s, mut t) = (0.0, Vec3::ZERO, Mat3::ZERO);
        let edge = (1.0 / g.size) as usize;
        let rows_at = |j: usize| (g.origin - mid).dot(along) + j as f32 * g.size;
        for j in (1..rows.len()).rev() {
            let w = &rows[j];
            (m, s, t) = (m + w.m, s + w.s, t + w.t);
            if j < edge || j + edge > rows.len() || !(0.06..0.94).contains(&(m / sum.m)) {
                continue;
            }
            // la sezione si legge su mezzo metro: una fila sola ha troppo pochi campioni, e vincerebbe sempre la peggio contata
            let near = &rows[j - edge / 4..=j + edge / 4];
            let w = near.iter().fold(none, |a, b| Slice {
                n: a.n + b.n,
                c: a.c + b.c,
                q: a.q + b.q,
                lo: a.lo.min(b.lo),
                hi: a.hi.max(b.hi),
                flex: a.flex + b.flex,
                ..none
            });
            if w.n < 12.0 {
                continue;
            }
            let c = w.c / w.n;
            let c = c + along * (rows_at(j) - c.dot(along));
            // ciò che serve alla parte oltre il taglio, meno ciò che le danno già gli appoggi
            let p = t * b.transpose();
            let own = Vec3::new(p.z_axis.y - p.y_axis.z, p.x_axis.z - p.z_axis.x, p.y_axis.x - p.x_axis.y);
            let mut force = rest * m + b * s;
            let mut moment = (s - c * m).cross(rest) + own - c.cross(b * s);
            let line = c.dot(along);
            for l in loads.iter().filter(|l| (l.at - mid).dot(along) > line) {
                force -= l.push;
                moment -= (l.at - mid - c).cross(l.push);
            }
            // sezione piana: lo sforzo cresce dritto da un bordo all'altro
            let cell = (g.size * g.size) * step? as f32 / near.len() as f32;
            let j2 = w.q - outer(w.c, c) + Mat3::from_diagonal(Vec3::splat(w.n * g.size * g.size / 12.0));
            let j2 = j2 * cell;
            let flat = moment - along * moment.dot(along);
            let (x, y) = (Vec3::AXES[(k + 1) % 3], Vec3::AXES[(k + 2) % 3]);
            let (xx, yy, xy) = (x.dot(j2 * x), y.dot(j2 * y), x.dot(j2 * y));
            let want = along.cross(flat);
            let (wx, wy) = (want.dot(x), want.dot(y));
            let slope = (x * (yy * wx - xy * wy) + y * (xx * wy - xy * wx)) / (xx * yy - xy * xy).max(1e-9);
            let open = -slope.normalize_or_zero();
            let reach = open.dot(Vec3::select(open.cmpgt(Vec3::ZERO), w.hi, w.lo) - c).max(g.size);
            let pull = slope.length() * reach - force.dot(along) / (w.n * cell);
            let over = pull / (w.flex / w.n);
            if open != Vec3::ZERO && best.as_ref().is_none_or(|b| over > b.over) {
                // il momento che la crepa smette di passare resta ai due monconi
                let kick = |s: Vec3, t: Mat3, m: f32, f: Vec3| (heavy(s, t, m, s / m).inverse() * f * TEAR_TIME).clamp_length_max(FLING);
                let kick = [kick(sum.s - s, sum.t - t, sum.m - m, flat), kick(s, t, m, -flat)];
                let size = w.hi - w.lo;
                let back = (-open).dot(Vec3::select(open.cmplt(Vec3::ZERO), w.hi, w.lo) - c).max(0.0);
                best = Some(Crack { mid: mid + c, along, open, reach, back, wide: size.dot(x).max(size.dot(y)), over, kick });
            }
        }
    }
    best
}

/// Un pezzo che ha appena preso una botta, e come andava un passo prima.
pub struct Knock {
    pub id: u32,
    pub vel: Vec3,
    pub spin: Vec3,
    pub jerk: f32,
    pub weight: f32,
}

/// Quanto scava un urto di `e` joule: un colpo come gli altri, largo quanto la materia permette.
fn ram(e: f32, speed: f32, with: u8, by: u8) -> Shot {
    let (a, b) = (matter::of(with), matter::of(by));
    // il legno si strappa a fibre e la lamiera si piega: costano molto più che sbriciolare
    let stiff = match a.kind {
        Break::Splinter => 6.0,
        Break::Bend => 8.0,
        _ => 1.0,
    };
    let wide = (e / (a.tough * stiff * 2.2e5) * 0.24).cbrt().clamp(0.05, 1.3);
    Shot {
        way: Way::Pierce,
        radius: wide * 0.8,
        wide,
        power: 2.2 * a.tough,
        force: (speed * 0.6).min(8.0),
        // chi è più tenero entra lo stesso, se pesa abbastanza
        pierce: b.hard * (1.0 + (e / 2.0e4).sqrt()).min(3.0),
        crack: wide * 2.4,
        heat: 0.0,
    }
}

impl World {
    /// Gli urti di questo passo, dal più forte.
    pub(super) fn run_crash(&mut self, mut hits: Vec<Knock>, out: &mut Out) {
        hits.sort_by(|a, b| (b.weight * b.jerk).total_cmp(&(a.weight * a.jerk)));
        for h in hits.into_iter().take(MOST) {
            self.crash(h, out);
        }
    }

    /// Una torre che si piega prende velocità, girando attorno al piede. Se è già crepata, ogni troncone segue quello sotto.
    pub(super) fn hasten(&mut self) {
        let mut go = vec![];
        for c in self.chunks.iter().filter(|c| wall(c)) {
            // il troncone che sta in fondo alla fila
            let (mut root, mut lag) = (c, 1.0);
            while let Some(h) = self.hinges.iter().find(|h| h.stump.is_none() && h.ends[h.top] == root.body.id) {
                let Some(k) = self.chunk(h.ends[1 - h.top]) else { break };
                (root, lag) = (&self.chunks[k], lag * LAG);
                if lag < 0.01 {
                    break;
                }
            }
            let up = c.body.pose.rotation * Vec3::Y;
            let alone = lag == 1.0 && !self.hinges.iter().any(|h| h.stump.is_none() && h.ends.contains(&c.body.id));
            if !(0.3..0.9998).contains(&up.y) || alone && !slim(c) || !alone && height(c) < 1.0 {
                continue;
            }
            let tall = root.body.grid.dims.y as f32 * root.body.grid.size;
            let foot = self.phys.bodies[root.rb].center_of_mass() - root.body.pose.rotation * Vec3::Y * tall * 0.5;
            let dw = Vec3::Y.cross(up) * TOPPLE * lag * DT;
            go.push((c.body.id, dw.cross(self.phys.bodies[c.rb].center_of_mass() - foot), dw));
        }
        for (id, dv, dw) in go {
            let k = self.chunk(id).unwrap();
            let c = &mut self.chunks[k];
            let b = &mut self.phys.bodies[c.rb];
            let (v, w) = (b.linvel() + dv, b.angvel() + dw);
            b.set_linvel(v, true);
            b.set_angvel(w, true);
            // non è una spinta degli appoggi: non deve contare né come botta né come peso che piega
            (c.vel, c.spin) = (c.vel + dv, c.spin + dw);
        }
    }

    /// Unisce due pezzi in un punto: possono solo piegarsi attorno ad `axis`, e si strappano oltre `give` radianti.
    fn hinge(&mut self, ends: [u32; 2], stump: Option<RigidBodyHandle>, top: usize, at: Vec3, axis: Vec3, give: f32) {
        let Some(h) = self.bodies_of(&ends, stump) else { return };
        let turn = h.map(|b| self.phys.bodies[b].position().rotation);
        let to = Quat::from_rotation_arc(Vec3::X, axis);
        let frame = turn.map(|r| r.inverse() * to);
        let hinge = Hinge { joint: ImpulseJointHandle::invalid(), ends, stump, top, at, frame, rest: turn[0].inverse() * turn[1], give, age: 0.0 };
        self.hinges.push(hinge);
        self.fasten(self.hinges.len() - 1);
    }
    fn bodies_of(&self, ends: &[u32; 2], stump: Option<RigidBodyHandle>) -> Option<[RigidBodyHandle; 2]> {
        let get = |id: u32| self.chunk(id).map(|k| self.chunks[k].rb);
        Some([stump.or_else(|| get(ends[0]))?, get(ends[1])?])
    }
    fn fasten(&mut self, k: usize) {
        let h = &self.hinges[k];
        let Some(ends) = self.bodies_of(&h.ends, h.stump) else { return };
        let frame = [0, 1].map(|e| {
            let at = self.phys.bodies[ends[e]].position().inverse_transform_point(h.at);
            Pose::from_parts(at, h.frame[e])
        });
        let joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES)
            .contacts_enabled(false)
            .local_frame1(frame[0])
            .local_frame2(frame[1])
            .motor_velocity(JointAxis::AngX, 0.0, STIFF);
        self.hinges[k].joint = self.phys.insert_impulse_joint(ends[0], ends[1], joint.build());
    }

    /// Le cerniere si strappano quando si sono piegate abbastanza. Se uno dei due pezzi ha perso un bordo ed è un pezzo nuovo,
    /// passano a lui.
    pub(super) fn mend(&mut self, out: &mut Out) {
        for k in (0..self.hinges.len()).rev() {
            self.hinges[k].age += DT;
            let h = &self.hinges[k];
            let mut ends = h.ends;
            for e in 0..2 {
                if e == 0 && h.stump.is_some() || self.chunk(ends[e]).is_some() {
                    continue;
                }
                let near = |c: &&Chunk| {
                    let g = &c.body.grid;
                    let p = c.body.pose.inverse_transform_point(h.at);
                    let (lo, hi) = (g.origin, g.origin + g.dims.as_vec3() * g.size);
                    c.age < DT && c.body.id != ends[1 - e] && p.distance(p.clamp(lo, hi)) < 0.6
                };
                let new = self.chunks.iter().filter(near).max_by_key(|c| c.body.grid.count);
                ends[e] = new.map_or(0, |c| c.body.id);
            }
            let bodies = self.bodies_of(&ends, h.stump);
            let moved = ends != h.ends;
            let bent = bodies.map(|b| {
                let t = b.map(|b| self.phys.bodies[b].position().rotation);
                (h.rest.inverse() * (t[0].inverse() * t[1])).angle_between(Quat::IDENTITY)
            });
            if bent.is_none_or(|b| b > h.give) || h.age > HOLDS {
                let h = self.hinges.swap_remove(k);
                if !moved {
                    self.phys.remove_impulse_joint(h.joint);
                }
                if let Some(b) = h.stump {
                    self.phys.remove_body(b);
                }
                if bent.is_some() {
                    self.rip(&h, out);
                }
            } else if moved {
                self.hinges[k].ends = ends;
                self.fasten(k);
            } else {
                let at = self.phys.impulse_joints.get(h.joint).map(|j| j.data.local_anchor1());
                if let (Some(at), Some(b)) = (at, bodies) {
                    self.hinges[k].at = self.phys.bodies[b[0]].position().transform_point(at);
                }
            }
        }
    }
    /// L'ultima fibra, o l'ultimo spigolo di muro, che cede.
    fn rip(&mut self, h: &Hinge, out: &mut Out) {
        let Some(k) = self.chunk(h.ends[h.top]) else { return };
        let m = self.chunks[k].main;
        if h.stump.is_some() {
            out.ev.push(Ev::Sound(Snd::Wood, h.at, 0.8));
            let cells = (0..26).map(|_| (h.at + Vec3::new(self.rng.s(), self.rng.s(), self.rng.s()) * 0.2, m)).collect();
            out.ev.push(Ev::Voxels { cells, size: 0.07, dir: Vec3::Y, force: 3.0 });
        } else {
            // sotto di lui il resto corre più della gravità (`TOPPLE`): lasciato solo, sembrerebbe appeso in aria
            self.phys.bodies[self.chunks[k].rb].set_gravity_scale(1.4, true);
            out.ev.push(Ev::Fell { at: h.at, m, bulk: 0.35 });
            out.ev.push(Ev::Sound(Snd::Fall(m), h.at, 0.5));
        }
    }
    /// Quanto un pezzo pesa sulla cerniera che ha sotto, con tutto ciò che a sua volta porta.
    fn bears(&self, id: u32) -> Vec3 {
        let Some(k) = self.chunk(id) else { return Vec3::ZERO };
        let c = &self.chunks[k];
        let own = c.load * self.phys.bodies[c.rb].mass();
        own + self.hinges.iter().filter(|h| h.stump.is_none() && h.ends[1 - h.top] == id).map(|h| self.bears(h.ends[h.top])).sum::<Vec3>()
    }

    /// Ciò che cade non è un blocco d'acciaio: il muro non regge la trazione. Pesi, rotazione e appoggi di ogni pezzo grosso
    /// si confrontano con quanto tiene ogni sua sezione: dove la flessione vince si apre una crepa, da quel lato si staccano
    /// calcinacci, e le due metà proseguono ognuna per conto suo. Un pezzo per passo.
    pub(super) fn snap(&mut self, out: &mut Out) {
        let due = |c: &&Chunk| {
            let g = &c.body.grid;
            let firm = matches!(matter::of(c.main).kind, Break::Chunk | Break::Shatter | Break::Splinter);
            firm && !c.leafy
                && (c.body.id + self.tick as u32).is_multiple_of(3)
                && c.age > 0.2
                && g.count as f32 * g.size.powi(3) >= 2.0 * SLAB
                && g.dims.max_element() as f32 * g.size > LONG
                && !self.phys.bodies[c.rb].is_sleeping()
                && !branchy(g)
        };
        let mut worst: Option<(u32, Crack)> = None;
        for c in self.chunks.iter().filter(due) {
            let h = Knock { id: c.body.id, vel: c.vel, spin: c.spin, jerk: 0.0, weight: 0.0 };
            let b = &self.phys.bodies[c.rb];
            // chi è fermo posa su tutto ciò che tocca, e i pochi punti che dà il motore non bastano a dirlo
            let long = c.body.grid.dims.max_element() as f32 * c.body.grid.size;
            if b.linvel().length() + b.angvel().length() * long * 0.5 < STIR {
                continue;
            }
            let turn = c.body.pose.rotation.inverse();
            // gli appoggi si dividono la spinta che tiene su il pezzo; in volo libero non c'è, e non si piega niente
            let mut hold = c.load * b.mass();
            let mut loads = vec![];
            let mut on = |at: Vec3, push: Vec3| loads.push(Load { at: c.body.pose.inverse_transform_point(at), push: turn * push });
            // ciò che porta per una cerniera, e la cerniera che porta lui
            for h in self.hinges.iter().filter(|h| h.stump.is_none() && h.ends[1 - h.top] == c.body.id) {
                let over = self.bears(h.ends[h.top]);
                on(h.at, -over);
                hold += over;
            }
            if let Some(h) = self.hinges.iter().find(|h| h.ends[h.top] == c.body.id) {
                on(h.at, hold);
            } else {
                let touches = self.touches(c, &h);
                let all: f32 = touches.iter().map(|t| t.push).sum();
                touches.iter().filter(|_| all > 0.0).for_each(|t| on(t.at, hold * (t.push / all)));
            }
            let Some(k) = bend(&c.body.grid, &loads, turn * b.angvel()) else { continue };
            if k.over > 1.0 && worst.as_ref().is_none_or(|w| k.over > w.1.over) {
                worst = Some((c.body.id, k));
            }
        }
        let Some((id, crack)) = worst else { return };
        self.part(id, crack, out);
    }

    /// Quanto posto c'è per altri pezzi, da 1 a 0: quando sono già tanti ci si rompe in pezzi più grossi, se no i piccoli in
    /// eccesso spariscono e dell'edificio resta poco.
    fn room(&self) -> f32 {
        ((MAX_CHUNKS as f32 * 0.8 - self.chunks.len() as f32) / (MAX_CHUNKS as f32 * 0.6)).clamp(0.0, 1.0)
    }

    /// Apre la crepa: il pezzo diventa due monconi, e il muro che stava in mezzo cade a pezzi.
    fn part(&mut self, id: u32, crack: Crack, out: &mut Out) {
        let k = self.chunk(id).unwrap();
        let c = &self.chunks[k];
        let (pose, splits, main, load) = (c.body.pose, c.splits, c.main, c.load);
        let b = &self.phys.bodies[c.rb];
        let (com, vel, spin) = (b.center_of_mass(), b.linvel(), b.angvel());
        let mut grid = c.body.grid.clone();
        let room = self.room();
        let side = (crack.wide * 0.28).clamp(0.4, 1.4);
        // nel muro spesso corre di sbieco, come le crepe vere
        let across = crack.along.cross(crack.open);
        let slant = across * if crack.wide > 3.0 { self.rng.s() * 0.5 } else { 0.0 };
        let (mut open, mut ends) = (vec![], [vec![], vec![]]);
        for i in grid.solid() {
            let p = grid.center(grid.cell_of(i)) - crack.mid;
            // la crepa segue i blocchi del muro, non un piano
            let block = voronoi((p + crack.mid + grid.home) / side, 97);
            let edge = (hash3(block, 98) - 0.5) * 1.7 * side + p.dot(slant);
            let ahead = (p.dot(crack.open) / crack.reach * 0.5 + 0.5).clamp(0.0, 1.0);
            let x = p.dot(crack.along);
            if (x - edge).abs() < 1.2 * side * ahead * ahead {
                open.push(i);
            } else {
                let x = (block.as_vec3() + 0.5) * side - crack.mid - grid.home;
                ends[(x.dot(crack.along) > edge) as usize].push(i);
            }
        }
        if ends.iter().any(|e| e.is_empty()) {
            return;
        }
        self.remove_chunk(k);
        let at = pose.transform_point(crack.mid);
        let bulk = (crack.wide / 6.0).clamp(0.25, 0.9);
        out.ev.push(Ev::Fell { at, m: main, bulk });
        out.ev.push(Ev::Sound(Snd::Fall(main), at, bulk));
        let bits = grid.shatter(&open, side * 1.6, |_| 0.25 * room);
        let halves = ends.map(|e| grid.extract_parts(&e));
        let mut go = |w: &mut World, cells: Vec<usize>, kick: Vec3, loose: f32| {
            let mid = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let any = Vec3::new(w.rng.s(), w.rng.s(), w.rng.s());
            let v = vel + spin.cross(mid - com) + (pose.rotation * crack.open * 1.4 + any * 0.6) * loose;
            let first = w.chunks.len();
            // un moncone di torre si creperà ancora battendo a terra, un pezzo più piccolo una volta di meno
            let small = (cells.len() as f32 * grid.size.powi(3)) < HOUSE;
            w.shard(&mut grid, &cells, pose, (v, spin + kick + any * 1.2 * loose), splits + small as u8, out);
            // appena nati si toccano ancora: non è un urto
            w.chunks[first..].iter_mut().for_each(|c| (c.numb, c.load) = (0.25, load));
            w.chunks[first..].iter().max_by_key(|c| c.body.grid.count).map(|c| (c.body.id, c.body.grid.count, mid.y))
        };
        for bit in bits {
            go(self, bit, Vec3::ZERO, 1.0);
        }
        // ciò che la crepa teneva insieme si allenta: la parte alta resta indietro, il piede corre avanti
        let stubs = [0, 1].map(|k| {
            let new: Vec<_> = halves[k].iter().filter_map(|p| go(self, p.clone(), pose.rotation * crack.kick[k], 0.0)).collect();
            new.into_iter().max_by_key(|c| c.1)
        });
        // il lato opposto alla crepa tiene ancora un momento: prima si piegano, poi si staccano
        if let [Some(a), Some(b)] = stubs {
            let at = pose.transform_point(crack.mid - crack.open * crack.back);
            self.hinge([a.0, b.0], None, (b.2 > a.2) as usize, at, pose.rotation * across.normalize_or(Vec3::X), FOLD);
        }
    }

    /// Un muro staccato non sta in piedi da solo: se si è fermato ancora alto, il peso gli mangia il piede finché non è a terra.
    pub(super) fn sag(&mut self, out: &mut Out) {
        // un pezzo di casa intero pesa troppo per appoggiarsi, anche a ciò che resta dei suoi muri: schiaccia subito ciò che tocca
        let slow = |c: &&Chunk| {
            let (wait, fast) = if huge(c) { (0.1, 4.0) } else { (0.4, 1.2) };
            c.age > c.numb.max(wait) && c.vel.length() < fast && wall(c) && height(c) > STAND
        };
        // uno per passo: gli altri aspettano il loro turno
        let Some(c) = self.chunks.iter().filter(slow).max_by_key(|c| c.body.grid.count) else { return };
        let h = Knock { id: c.body.id, vel: c.vel, spin: c.spin, jerk: 0.0, weight: 0.0 };
        let touches = self.touches(c, &h);
        let k = self.chunk(h.id).unwrap();
        self.chunks[k].numb = self.chunks[k].age + if huge(&self.chunks[k]) { 0.05 } else { 0.2 };
        let c = &self.chunks[k];
        if touches.is_empty() {
        } else if upright(c) || c.splits < SPLITS {
            self.crumple(k, &h, &touches, out);
        } else {
            // più di così non si spacca: perde l'equilibrio e si corica
            let pose = c.body.pose;
            let d = c.body.grid.dims;
            let thin = pose.rotation * if d.x < d.z { Vec3::X } else { Vec3::Z };
            let b = &mut self.phys.bodies[c.rb];
            let side = if thin.dot(b.center_of_mass() - touches[0].at) < 0.0 { -1.0 } else { 1.0 };
            b.set_angvel(Vec3::Y.cross(thin * side) * 1.2, true);
            self.chunks[k].numb = self.chunks[k].age + 1.0;
        }
    }

    fn touches(&self, c: &Chunk, h: &Knock) -> Vec<Touch> {
        let b = &self.phys.bodies[c.rb];
        let com = b.center_of_mass();
        let mut all = vec![];
        for own in b.colliders() {
            for pair in self.phys.narrow_phase.contact_pairs_with(*own) {
                let (sign, far) =
                    if pair.collider1 == *own { (-1.0, pair.collider2) } else { (1.0, pair.collider1) };
                for m in pair.solver_manifolds() {
                    let push: f32 = m.points.iter().map(|p| p.data.impulse).sum();
                    let s = &m.data.solver_contacts;
                    if push <= 0.0 || s.is_empty() {
                        continue;
                    }
                    let spots = s.iter().map(|s| {
                        let (a, b) = m.data.solver_contact_world_points(s, &self.phys.bodies);
                        (a + b) * 0.5
                    });
                    let at = spots.sum::<Vec3>() / s.len() as f32;
                    all.push((at, m.data.normal * sign, push, far));
                }
            }
        }
        all.sort_by(|a, b| b.2.total_cmp(&a.2));
        all.truncate(6);
        let face = |b: &super::Body, at: Vec3, d: Vec3| {
            let g = &b.grid;
            let p = b.pose.inverse_transform_point(at);
            let d = b.pose.rotation.inverse() * d;
            (0..5).map(|k| g.get(((p + d * g.size * k as f32 * 0.7 - g.origin) / g.size).floor().as_ivec3())).find(|m| matter::firm(*m))
        };
        let sort = |(at, n, push, far): (Vec3, Vec3, f32, ColliderHandle)| {
            // può essersi già spezzato in questo stesso passo
            let co = self.phys.colliders.get(far)?;
            let (other, with) = if co.parent().is_some() {
                let c = self.chunks.iter().find(|c| Some(c.rb) == co.parent());
                (Other::Chunk, c.map_or(mat::FLESH, |c| face(&c.body, at, -n).unwrap_or(c.main)))
            } else if let Some(w) = self.props.touched(at, 0.3).into_iter().find(|w| self.props[*w].collider == Some(far)) {
                (Other::Prop(w), face(&self.props[w].body, at, -n).unwrap_or(mat::STONE))
            } else {
                (Other::Ground, mat::EARTH)
            };
            // un calcinaccio che cade insieme alla torre non è un urto: conta quanto si vengono incontro
            let away = co.parent().filter(|_| upright(c)).map_or(Vec3::ZERO, |b| self.phys.bodies[b].velocity_at_point(at));
            let speed = -(h.vel + h.spin.cross(at - com) - away).dot(n);
            Some(Touch { at, n, push, speed: speed.max(0.0), other, own: face(&c.body, at, n).unwrap_or(c.main), with })
        };
        let mut all: Vec<Touch> = all.into_iter().filter_map(sort).collect();
        // la frenata (`brake`) e i passi del motore si mangiano parte della spinta, a seconda di quanto mancava al contatto:
        // la riporto a quella che ha cambiato davvero la corsa, se no lo stesso ramo dalla stessa altezza a volte si spezza e a volte no
        let push: Vec3 = all.iter().map(|t| t.n * t.push).sum();
        let (dir, len) = push.normalize_and_length();
        let real = b.mass() * (b.linvel() - h.vel).dot(dir);
        if len > 0.0 && real > len {
            all.iter_mut().for_each(|t| t.push *= real / len);
        }
        all
    }

    fn crash(&mut self, h: Knock, out: &mut Out) {
        let Some(k) = self.chunk(h.id) else { return };
        let touches = self.touches(&self.chunks[k], &h);
        if touches.is_empty() || upright(&self.chunks[k]) && touches.iter().all(|t| t.speed < 1.0) {
            return;
        }
        self.chunks[k].numb = self.chunks[k].age + 3.5 * DT;
        let c = &self.chunks[k];
        let b = &self.phys.bodies[c.rb];
        let (pose, com, vel, spin) = (c.body.pose, b.center_of_mass(), b.linvel(), b.angvel());
        let (splits, mt) = (c.splits, matter::of(c.main));
        // quanto dura l'urto: la terra e le chiome lo ammorbidiscono, la pietra no
        let soft = c.leafy;
        let time = |t: &Touch| matter::of(t.own).give + matter::of(t.with).give + if soft { 0.008 } else { 0.0 };

        // un tronco preme per il lungo: di traverso alla faccia che tocca e a come sta girando
        let log = mt.kind == Break::Splinter && b.mass() > LOG;
        let line = |t: &Touch| t.n.cross(h.spin).normalize_or_zero();
        // quanto della corsa gli resta dopo aver sfondato
        let mut keep = 0.0f32;

        // chi è stato colpito: si sente la sua materia, non solo quella che gli cade addosso
        let mut heard = vec![];
        for t in touches.iter().filter(|t| t.push * t.speed * 0.5 > DENT) {
            let Other::Prop(w) = t.other else { continue };
            let e = t.push * t.speed * 0.5;
            if !heard.contains(&t.with) {
                heard.push(t.with);
                out.ev.push(Ev::Sound(Snd::Fall(t.with), t.at, (e / 5000.0).cbrt().clamp(0.2, 0.94)));
            }
            let mut shot = ram(e, t.speed, t.with, t.own);
            if self.beam(w) {
                // un tronco vivo si sbuccia: se cede lo decide la leva, non lo scavo
                (shot.wide, shot.crack) = (shot.wide * 0.6, 0.0);
            }
            self.strain(w, t.at, -t.n * t.push / (time(t) * SWAY), e, out);
            if log && !self.beam(w) {
                let hold = HOLD * matter::of(t.with).tough;
                if e > hold {
                    let big = ram(e * BRUNT, t.speed, t.with, t.own);
                    let reach = 1.0 + 1.2 * (e / hold / 6.0).min(1.0);
                    for d in [-1.0, -0.5, 0.5, 1.0] {
                        let at = t.at + line(t) * d * reach;
                        if self.props[w].body.grid.count > 0 {
                            self.hit_prop(w, at - t.n * 0.25, -t.n, &big, out);
                        }
                    }
                    shot = big;
                    keep = keep.max((1.0 - hold / e).sqrt() * 0.93);
                    out.ev.push(Ev::Fell { at: t.at, m: t.with, bulk: (0.3 + 0.05 * t.speed).min(0.9) });
                }
            }
            self.hit_prop(w, t.at - t.n * 0.05, -t.n, &shot, out);
        }
        if log {
            // a terra batte per tutta la lunghezza, e la polvere si alza lungo il tronco
            if let Some(t) = touches.iter().find(|t| matches!(t.other, Other::Ground) && t.speed > 4.0) {
                let bulk = (0.09 * t.speed * (h.weight / 900.0).cbrt()).clamp(0.3, 1.0);
                for d in [-2.6, 0.0, 2.6] {
                    out.ev.push(Ev::Fell { at: t.at + line(t) * d, m: mat::EARTH, bulk });
                }
            }
            if keep > 0.0 {
                let rb = self.chunks[self.chunk(h.id).unwrap()].rb;
                let b = &mut self.phys.bodies[rb];
                b.set_linvel(vel.lerp(h.vel, keep), true);
                b.set_angvel(spin.lerp(h.spin, keep), true);
            }
        }

        // e chi ha colpito
        let k = self.chunk(h.id).unwrap();
        if self.crumple(k, &h, &touches, out) {
            return;
        }
        let inv = pose.rotation.inverse();
        let hard = touches.iter().map(|t| 0.012 / time(t)).fold(0.0, f32::max).clamp(0.4, 1.3);
        let g = &self.chunks[k].body.grid;
        let tied = self.links.iter().any(|l| l.ends.iter().any(|e| e.0 == h.id));
        let mut parts = vec![];
        // un sasso resta un sasso: a furia di spaccarsi in due un crollo finiva tutto in ghiaia
        let stone = mt.kind == Break::Chunk || self.chunks[k].main == mat::TILE;
        let pebble = stone && (g.count as f32) * g.size.powi(3) < 0.4;
        if !tied && !pebble && splits < SPLITS && h.jerk * hard > mt.jolt && mt.kind != Break::Splinter {
            let all: Vec<usize> = g.solid().collect();
            parts = if stone {
                g.shatter(&all, 0.7 * g.dims.max_element() as f32 * g.size, |_| 0.25)
            } else {
                g.fracture(&all, true)
            };
        } else if !tied && splits < SNAPS && g.count < 4 * BEAM && keep < 0.5 {
            // chi sta sfondando resta intero: a spezzarsi è ciò che ha davanti
            let loads = touches
                .iter()
                .map(|t| Load { at: pose.inverse_transform_point(t.at), push: inv * t.n * t.push / time(t) })
                .collect::<Vec<_>>();
            let f = Frame::new(g, vec![]);
            let cuts = f.yields(&loads, true);
            if !cuts.is_empty() {
                parts = f.split(g, &cuts);
            }
        }
        if parts.len() < 2 {
            self.pluck(k, &touches, h.jerk, out);
            return;
        }
        let mut grid = self.chunks[k].body.grid.clone();
        self.remove_chunk(k);
        let at = touches[0].at;
        if mt.kind == Break::Splinter {
            out.ev.push(Ev::Sound(Snd::Wood, at, (h.weight / 400.0).clamp(0.3, 1.0)));
        }
        for cells in parts {
            // chi non ha toccato niente va avanti com'era; chi ha preso la botta segue il rimbalzo
            let p = |i: usize| pose.transform_point(grid.center(grid.cell_of(i)));
            let mid = cells.iter().map(|&i| p(i)).sum::<Vec3>() / cells.len() as f32;
            let near = cells.iter().any(|&i| p(i).distance(at) < grid.size * 2.0);
            let (v, w) = if near { (vel, spin) } else { (h.vel * 0.92, h.spin * 0.92) };
            let v = v + w.cross(mid - com);
            let burst = if mt.kind == Break::Splinter { 0.0 } else { 0.8 };
            let v = v + (mid - com) * burst;
            self.shard(&mut grid, &cells, pose, (v, w), splits + 1, out);
        }
    }

    /// Un pezzo di muro batte. Se è mezzo edificio si rompe il bordo che ha toccato e il resto prosegue quasi com'era: è così
    /// che viene giù, dal basso, e non tutto insieme. Se è una lastra si crepa in pochi pezzi. Falso se non è un muro.
    fn crumple(&mut self, k: usize, h: &Knock, touches: &[Touch], out: &mut Out) -> bool {
        let c = &self.chunks[k];
        let g = &c.body.grid;
        let mt = matter::of(c.main);
        if !wall(c) {
            return false;
        }
        if !upright(c) {
            self.crack(k, h, touches, out);
            return true;
        }
        let still = h.jerk == 0.0;
        // la rompe ciò contro cui batte e ciò su cui posa, non i pezzi di muro che le cadono di fianco
        let (whole, room) = (slim(c), self.room());
        let real = |t: &&Touch| if still { t.n.y > 0.3 } else { t.speed > 1.0 };
        let touches: Vec<&Touch> = touches.iter().filter(real).collect();
        let speed = touches.iter().map(|t| t.speed).fold(if still { 2.5 } else { 0.0 }, f32::max);
        if touches.is_empty() || speed < 1.0 {
            return true;
        }
        let (pose, splits, main) = (c.body.pose, c.splits, c.main);
        let com = self.phys.bodies[c.rb].center_of_mass();
        // quanto ne mangia: più va forte, più ne mangia
        let deep = if whole { (0.30 + 0.13 * speed).min(1.3) } else { (0.45 + 0.16 * speed).min(2.2) };
        let broken = |p: Vec3| {
            touches.iter().any(|t| {
                let d = p - t.at;
                let up = d.dot(t.n);
                // contro la terra cede tutto il bordo, contro uno spigolo solo lì attorno
                let wide = if t.other == Other::Ground { 3.5 } else { 0.8 + deep };
                up < deep && (d - t.n * up).length() < wide
            })
        };
        let (gone, rest): (Vec<usize>, Vec<usize>) =
            g.solid().partition(|&i| broken(pose.transform_point(g.center(g.cell_of(i)))));
        if gone.is_empty() {
            return true;
        }
        let mut grid = g.clone();
        self.remove_chunk(k);
        let at = touches[0].at;
        if whole && (pose.rotation * Vec3::Y).y < 0.5 && speed > 5.0 {
            out.ev.extend(slam(&grid, pose, com, at.y, main));
        }
        out.ev.push(Ev::Fell { at, m: main, bulk: (0.35 + 0.09 * speed).min(1.0) });
        out.ev.push(Ev::Sound(Snd::Fall(main), at, (0.5 + 0.08 * speed).min(1.0)));
        // il bordo esce di lato, spinto dal peso che gli sta sopra: pezzi di ogni misura, i più piccoli in calcinacci
        for cells in grid.shatter(&gone, 3.0, |_| 0.30 * room) {
            let mid = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let away = (mid - com).with_y(0.0).normalize_or_zero();
            let bulk = cells.len() as f32 * grid.size.powi(3);
            if bulk < CRUMB {
                let cells = cells.iter().map(|&i| (pose.transform_point(grid.center(grid.cell_of(i))), grid.remove(i))).collect();
                out.ev.push(Ev::Voxels { cells, size: grid.size, dir: (away + Vec3::Y * 0.5).normalize(), force: 1.0 + speed * 0.4 });
                continue;
            }
            // un sasso schizza, una lastra si sposta appena
            let light = (0.3 / bulk).cbrt().min(1.0);
            let go = away * speed * (0.15 + 0.4 * self.rng.f()) * light + Vec3::Y * speed * 0.12 * self.rng.f() * light;
            let ang = Vec3::new(self.rng.s(), self.rng.s(), self.rng.s()) * 2.0 * light;
            self.shard(&mut grid, &cells, pose, (go, ang), splits.max(1), out);
        }
        // se cede sotto il peso e non per una botta, non frena
        let keep = if still { 1.0 } else { KEEP };
        // una botta forte spacca anche ciò che resta, ma in pezzi grossi che continuano insieme
        let hard = speed > 1.5 * mt.jolt;
        // solo vicino alla botta: la cima arriva giù ancora in piedi, e si rompe quando tocca a lei
        let near = |i: &usize| {
            let p = pose.transform_point(grid.center(grid.cell_of(*i)));
            touches.iter().any(|t| {
                let (d, far) = (p - t.at, deep + SHOCK);
                // le macerie sotto la pancia di una torre ne rompono un tratto, non la mandano in pezzi fino in cima
                d.dot(t.n) < far && d.length() < if t.other == Other::Ground { far + 3.5 } else { far }
            })
        };
        let (shaken, sound): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|i| hard && near(i));
        let mut parts = grid.extract_parts(&sound);
        parts.extend(grid.shatter(&shaken, BLOCK, |_| 0.25 * room));
        for cells in parts {
            let mid = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let mut v = h.vel * keep + (h.spin * keep).cross(mid - com);
            // il piede di una torre che batte non parte per aria come da una fionda
            v.y = v.y.min(1.0);
            if still {
                // il piede non regge più: il resto parte subito, senza sedersi un momento sui propri pezzi
                v.y = v.y.min(-3.5);
            }
            self.shard(&mut grid, &cells, pose, (v, h.spin * keep), splits, out);
        }
        true
    }

    /// Una lastra che batte forte si crepa in pochi pezzi di misura diversa, più fitti dove ha toccato; poi resta a terra così.
    fn crack(&mut self, k: usize, h: &Knock, touches: &[Touch], out: &mut Out) {
        let c = &self.chunks[k];
        let (pose, splits, main) = (c.body.pose, c.splits, c.main);
        let speed = touches.iter().map(|t| t.speed).fold(0.0, f32::max);
        let still = h.jerk == 0.0;
        if splits >= SPLITS || !still && speed < matter::of(main).jolt * (1.5 + splits as f32) {
            return;
        }
        let (com, room) = (self.phys.bodies[c.rb].center_of_mass(), self.room());
        let mut grid = c.body.grid.clone();
        let long = grid.dims.max_element() as f32 * grid.size;
        let spots: Vec<Vec3> = touches.iter().map(|t| pose.inverse_transform_point(t.at)).collect();
        let all: Vec<usize> = grid.solid().collect();
        let parts = grid.shatter(&all, (0.6 * long).min(LUMP), |p| if spots.iter().any(|s| s.distance(p) < 0.4 * long) { 0.35 * room } else { 0.05 });
        self.remove_chunk(k);
        let at = touches[0].at;
        // un pezzo pesante che batte alza polvere per tutta la sua lunghezza
        if long > LUMP || grid.count as f32 * grid.size.powi(3) > HOUSE * 0.6 && speed > 4.0 {
            out.ev.extend(slam(&grid, pose, com, at.y, main));
        } else {
            out.ev.push(Ev::Fell { at, m: main, bulk: (0.25 + 0.06 * speed).min(0.8) });
        }
        out.ev.push(Ev::Sound(Snd::Fall(main), at, (0.4 + 0.06 * speed).min(0.9)));
        for cells in parts {
            let mid = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let mut v = h.vel * KEEP + (h.spin * KEEP).cross(mid - com) + (mid - com).normalize_or_zero() * 0.6;
            v.y = v.y.min(1.0);
            let ang = h.spin * KEEP + Vec3::new(self.rng.s(), self.rng.s(), self.rng.s()) * 0.5;
            self.shard(&mut grid, &cells, pose, (v, ang), splits + 1, out);
        }
    }

    /// Stacca una lastra di muro: gira attorno al piede verso `tilt`, o scende dritta se nessun lato cede prima.
    pub(super) fn tumble(&mut self, w: usize, cells: Vec<usize>, tilt: Vec3, out: &mut Out) {
        let pose = self.props[w].body.pose;
        let g = &self.props[w].body.grid;
        let at = |i: usize| pose.transform_point(g.center(g.cell_of(i)));
        let mid = cells.iter().map(|&i| at(i)).sum::<Vec3>() / cells.len() as f32;
        let low = cells.iter().map(|&i| at(i).y).fold(f32::MAX, f32::min);
        let edge = cells.iter().map(|&i| (at(i) - mid).dot(tilt)).fold(0.0, f32::max);
        let foot = (mid + tilt * edge).with_y(low);
        out.ev.push(Ev::Dust(foot, 9.0));
        let turn = Vec3::Y.cross(tilt);
        let sway = Vec3::new(self.rng.s(), 0.0, self.rng.s()) * 0.03;
        let mut grid = std::mem::replace(&mut self.props[w].body.grid, Grid::build(Vec3::ZERO, Vec3::ONE, 1.0, |_, _| 0));
        // una torre va giù intera; una casa è una scatola vuota, e si apre in pareti
        let span = |f: fn(Vec3) -> f32| {
            let (lo, hi) = cells.iter().map(|&i| f(grid.center(grid.cell_of(i)))).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            hi - lo
        };
        let slim = span(|p| p.y) > SLIM * span(|p| p.x).max(span(|p| p.z));
        let ang = turn * if slim { 0.45 } else { 0.30 } + sway;
        // il piede di una torre non regge il peso di tutto il resto: si sbriciola, e lei ci si siede sopra
        let (squat, cells): (Vec<usize>, Vec<usize>) = if slim {
            let tall = span(|p| p.y);
            cells.into_iter().partition(|&i| pose.transform_point(grid.center(grid.cell_of(i))).y < low + SQUAT * tall)
        } else {
            (vec![], cells)
        };
        for cells in grid.shatter(&squat, 1.5, |_| 0.3) {
            let at = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let away = (at - mid).with_y(0.0).normalize_or_zero() * (1.0 + 2.0 * self.rng.f());
            let roll = turn * self.rng.f();
            self.shard(&mut grid, &cells, pose, (away, roll), 1, out);
        }
        for cells in if slim { vec![cells] } else { grid.shatter(&cells, WALL, |_| 0.2) } {
            let mid = cells.iter().map(|&i| pose.transform_point(grid.center(grid.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
            let down = Vec3::Y * if slim { -1.5 } else { 0.0 };
            self.shard(&mut grid, &cells, pose, (ang.cross(mid - foot) + down, ang), 0, out);
        }
        self.props[w].body.grid = grid;
    }

    /// È fatta di travi o di rami, e non troppo grande per leggerne lo scheletro.
    fn beam(&self, w: usize) -> bool {
        branchy(&self.props[w].body.grid)
    }

    /// Una struttura fatta di travi o di rami, spinta in un punto: cede la sezione che non regge la leva.
    fn strain(&mut self, w: usize, at: Vec3, push: Vec3, e: f32, out: &mut Out) {
        if !self.beam(w) {
            return;
        }
        let p = &self.props[w];
        let g = &p.body.grid;
        let f = Frame::new(g, p.feet());
        let pose = p.body.pose;
        let load = Load { at: pose.inverse_transform_point(at), push: pose.rotation.inverse() * push };
        let mut cuts = f.yields(&[load], false);
        cuts.retain(|&c| f.knots[c].area * TEAR < e);
        if cuts.is_empty() {
            return;
        }
        let parts = f.split(g, &cuts[..1]);
        out.ev.push(Ev::Sound(Snd::Wood, at, 0.9));
        let v = push.normalize_or_zero();
        self.props[w].blow = v.with_y(0.0).normalize_or_zero();
        for cells in parts.into_iter().skip(1) {
            self.fell(w, cells, v.with_y(0.0) * 1.2, out);
        }
        self.ask(w, at);
    }

    /// Stacca da una struttura un pezzo lungo: non scivola via dritto, si ribalta attorno al piede.
    pub(super) fn fell(&mut self, w: usize, cells: Vec<usize>, lean: Vec3, out: &mut Out) {
        let pose = self.props[w].body.pose;
        let g = &self.props[w].body.grid;
        let low = cells.iter().filter(|&&i| matter::firm(g.cells[i])).min_by_key(|&&i| g.cell_of(i).y);
        let foot = low.map_or(pose.translation, |&i| pose.transform_point(g.center(g.cell_of(i))));
        let mid = cells.iter().map(|&i| pose.transform_point(g.center(g.cell_of(i)))).sum::<Vec3>() / cells.len() as f32;
        let ang = Vec3::Y.cross(lean) * 0.4;
        // sul ceppo tiene ancora la fibra dal lato verso cui cade
        let way = lean.with_y(0.0).normalize_or(Vec3::X);
        let near = |i: &&usize| pose.transform_point(g.center(g.cell_of(**i))).y < foot.y + 0.3;
        let ring = || cells.iter().filter(near).map(|&i| pose.transform_point(g.center(g.cell_of(i))));
        let root = ring().sum::<Vec3>() / ring().count().max(1) as f32;
        let rim = ring().map(|p| (p - root).dot(way)).fold(0.0, f32::max);
        let edge = (root + way * rim * 0.8).with_y(foot.y);
        let held: std::collections::HashSet<usize> = cells.iter().copied().collect();
        let stump = g.solid().any(|i| {
            !held.contains(&i) && matter::firm(g.cells[i]) && pose.transform_point(g.center(g.cell_of(i))).distance(edge) < 0.5
        });
        let first = self.ids;
        let mut grid = std::mem::replace(&mut self.props[w].body.grid, Grid::build(Vec3::ZERO, Vec3::ONE, 1.0, |_, _| 0));
        self.shard(&mut grid, &cells, pose, (ang.cross(mid - foot), ang), 0, out);
        self.props[w].body.grid = grid;
        let trunk = self.chunks.iter().filter(|c| c.body.id > first).max_by_key(|c| c.body.grid.count);
        if let Some(id) = trunk.filter(|c| stump && self.phys.bodies[c.rb].mass() > LOG).map(|c| c.body.id) {
            let post = self.phys.insert_body(RigidBodyBuilder::fixed().translation(edge).build());
            self.hinge([0, id], Some(post), 1, edge, Vec3::Y.cross(way), FIBRE);
        }
    }

    /// Un gruppo di cubetti diventa un pezzo a sé: solido, ciuffo che plana, o briciole.
    pub(super) fn shard(
        &mut self,
        grid: &mut Grid,
        cells: &[usize],
        pose: Pose,
        (vel, ang): (Vec3, Vec3),
        splits: u8,
        out: &mut Out,
    ) {
        let mut sub = grid.extract(cells);
        // legni tenuti insieme solo dalle foglie, o che il fuoco ha separato: ognuno cade per conto suo, se no il mezzo del
        // pezzo sta nel vuoto fra l'uno e l'altro, finisce sotto terra e lui saltella per sempre
        let loose: Vec<Grid> = sub.limbs().iter().skip(1).map(|c| sub.extract(c)).collect();
        let firm = sub.solid().filter(|&i| matter::firm(sub.cells[i])).count();
        // un tizzone piccolo va in briciole: un albero bruciato ne lasciava più di cento, tutti da far rotolare
        let few = match sub.main() {
            _ if firm == 0 => 0.10 / sub.size.powi(3),
            mat::COAL | mat::EMBER => CINDER / sub.size.powi(3),
            _ => min_cells(sub.size, sub.matter_of_main().kind) as f32,
        };
        if (if firm == 0 { sub.count } else { firm }) as f32 >= few {
            self.spawn_chunk(sub, pose, vel, ang.clamp_length_max(12.0), splits);
        } else if sub.count > 0 {
            out.ev.push(Ev::Voxels {
                cells: sub.solid().map(|i| (pose.transform_point(sub.center(sub.cell_of(i))), sub.cells[i])).collect(),
                size: sub.size,
                dir: vel.normalize_or(Vec3::Y),
                force: 1.0,
            });
        }
        for mut g in loose {
            let all: Vec<usize> = g.solid().collect();
            self.shard(&mut g, &all, pose, (vel, ang), splits, out);
        }
    }

    /// Un pezzo che ha finito di bruciare non è più quello di prima: torna in gioco con la forma e il peso di ciò che resta.
    pub(super) fn burnt(&mut self, id: u32, out: &mut Out) {
        let Some(k) = self.chunk(id) else { return };
        let c = &self.chunks[k];
        if !c.tips.is_empty() || self.links.iter().any(|l| l.ends.iter().any(|e| e.0 == id)) {
            return;
        }
        let (pose, splits, mut grid) = (c.body.pose, c.splits, c.body.grid.clone());
        let b = &self.phys.bodies[c.rb];
        let go = (b.linvel(), b.angvel());
        self.remove_chunk(k);
        let all: Vec<usize> = grid.solid().collect();
        self.shard(&mut grid, &all, pose, go, splits, out);
    }

    /// Strappa le foglie attorno a dove ha toccato, e quelle finite dentro qualcosa.
    fn pluck(&mut self, k: usize, touches: &[Touch], jerk: f32, out: &mut Out) {
        let c = &self.chunks[k];
        if !c.leafy || c.age < c.plucked + 0.35 {
            return;
        }
        let (pose, g) = (c.body.pose, &c.body.grid);
        let r = (0.5 + 0.12 * jerk).min(1.8);
        let gone: Vec<(usize, Vec3)> = g
            .solid()
            .filter(|&i| !matter::firm(g.cells[i]))
            .filter_map(|i| {
                let cell = g.cell_of(i);
                let p = pose.transform_point(g.center(cell));
                let near = touches.iter().map(|t| t.at.distance(p)).fold(f32::MAX, f32::min);
                let luck = hash3(cell, 53);
                (near < r * (0.6 + 0.6 * luck) || p.y < self.soil.at(p) - 0.15).then_some((i, p))
            })
            .collect();
        let c = &mut self.chunks[k];
        c.plucked = c.age;
        if gone.is_empty() {
            return;
        }
        let g = &mut c.body.grid;
        let cells = gone.into_iter().map(|(i, p)| (p, g.remove(i))).collect();
        c.leafy = g.solid().any(|i| !matter::firm(g.cells[i]));
        out.ev.push(Ev::Voxels { cells, size: g.size, dir: Vec3::Y, force: 3.2 });
    }
}

// ------------------------------------------------------------------ per le prove

/// Un blocco pieno, con lo zero nell'angolo.
pub fn block(m: u8, size: Vec3) -> Grid {
    Grid::build(Vec3::ZERO, size, 0.08, |_, _| m)
}
/// Una lastra di `m` su due spalle di cemento.
pub fn table(m: u8) -> Grid {
    Grid::build(Vec3::ZERO, bevy::math::vec3(2.2, 1.28, 1.6), 0.08, |p, _| {
        let slab = p.y > 1.12;
        if slab { m } else if p.x < 0.32 || p.x > 1.88 { mat::CONCRETE } else { mat::AIR }
    })
}
impl World {
    /// Lascia cadere un pezzo da fermo, col suo mezzo in `at`.
    pub fn release(&mut self, grid: Grid, at: Vec3, ang: Vec3) {
        let pose = Pose::from_translation(at - grid.centroid());
        self.spawn_chunk(grid, pose, Vec3::ZERO, ang, 0);
    }
}

/// Una colonna piena, alta `tall` e larga `wide`, che cade girando attorno al piede ed è piegata di `lean`: a che altezza
/// cede prima, da che lato si apre, e quante volte lo sforzo supera la resistenza.
#[cfg(test)]
pub fn falling(tall: f32, wide: f32, lean: f32) -> (f32, f32, f32) {
    let g = block(mat::STONE, Vec3::new(wide, tall, wide));
    // una sbarra incernierata al piede: la cerniera le dà 3/4 del peso di traverso, e il resto per il lungo
    let weight = 1800.0 * wide * wide * tall * 9.81;
    let push = Vec3::new(-0.25 * weight * lean.sin(), weight * (lean.cos() - 1.5 * (1.0 - lean.cos())), 0.0);
    let at = g.centroid().with_y(0.0);
    let k = bend(&g, &[Load { at, push }], Vec3::ZERO).unwrap();
    (k.mid.y / tall, k.open.x, k.over)
}
