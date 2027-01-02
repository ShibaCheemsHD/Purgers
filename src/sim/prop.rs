//! Strutture ferme, di una o più materie: reggono il proprio peso finché possono.
//!
//! Due domande a ogni danno. Appoggio: ogni cubetto deve arrivare a terra senza sporgere più di quanto
//! la sua materia consenta. Carico: ogni sezione deve reggere il peso che ha sopra. Chi non arriva a terra
//! cade subito; chi è sovraccarico scricchiola per un attimo e poi cede.
use super::Body;
use super::matter::{self, Break};
use super::model::groove;
use super::outpost::shelf;
use super::soil::lump;
use super::voxel::{DIRS, Grid, hash3, mat};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::{ColliderHandle, Pose};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Mutex;

pub const VOX: f32 = 0.08;
/// Quanto dello sbalzo si riprende un filare di muro posando su quello di sotto.
const ARCH: f32 = 0.35;
/// Quanto regge di più un filare quando il conto guarda la sua fibra peggiore e non la media.
pub const SOUND: f32 = 1.15;
/// Metri cubi e metri di altezza da cui un pezzo che si stacca resta intero: si sbriciola quando batte, non in aria.
const WHOLE: (f32, f32) = (1.2, 1.6);

pub struct Prop {
    pub body: Body,
    pub collider: Option<ColliderHandle>,
    #[cfg(test)]
    pub n0: usize,
    /// Verso dell'ultimo colpo, in piano: da quella parte cade ciò che è alto e stretto.
    pub blow: Vec3,
    /// Verso dove si piega ciò che stava sopra la sezione che ha appena ceduto.
    pub tilt: Vec3,
    /// C'è sabbia che scorre.
    pub flowing: bool,
    /// Cubetti piantati nel terreno più in alto della base: il bordo di una volta sopra una buca.
    roots: Vec<usize>,
    /// Cubetti della base rimasti per aria: sotto la terra è stata scavata. In ordine.
    hung: Vec<usize>,
    /// Roba bassa del nido: chi ci è nato la scavalca invece di girarci attorno.
    pub low: bool,
    /// Brandelli appesi: ci si passa attraverso, ma si possono colpire.
    pub soft: bool,
    /// Dove si era assestata nell'ultimo conto degli sforzi, blocco per blocco.
    pub(super) memo: Memo,
    /// Quante volte più del solito regge: `flora::firm`.
    pub(super) firm: f32,
    /// Ciò che le sta addosso.
    pub(super) press: Press,
}
/// Il peso di macerie e pezzi che posano su una struttura o ci battono contro.
#[derive(Default, Clone)]
pub struct Press {
    /// Dove e quanto, in chili, metro per metro: nello spazio della struttura.
    pub spots: bevy::platform::collections::HashMap<IVec3, (Vec3, Vec3)>,
    /// Com'era quando si è guardato se regge.
    pub seen: bevy::platform::collections::HashMap<IVec3, Vec3>,
}
/// Comune fra una struttura e la copia su cui si fanno i conti.
pub type Memo = std::sync::Arc<Mutex<std::collections::HashMap<usize, super::truss::Two>>>;

/// Esito del controllo di stabilità.
#[derive(Default)]
pub struct Check {
    /// Cubetti senza più appoggio.
    pub loose: Vec<usize>,
    /// Cubetti delle sezioni che cedono: troppo peso, o peso tutto da una parte.
    pub crushed: Vec<usize>,
    /// Verso cui la struttura si ribalta, se si ribalta.
    pub lean: Vec3,
    /// Quanto è carico il filare di muro messo peggio: da 1 in su cede.
    pub load: f32,
    /// Ciò che resta va riguardato: può cedere ancora.
    pub more: bool,
}

impl Prop {
    pub fn new(id: u32, at: Vec3, yaw: f32, grid: Grid) -> Prop {
        #[cfg(test)]
        let n0 = grid.count;
        let firm = super::flora::firm(&grid);
        let body = Body::new(id, grid, Pose::new(at, Vec3::Y * yaw));
        Prop {
            firm,
            press: Press::default(),
            #[cfg(test)]
            n0,
            body,
            collider: None,
            blow: Vec3::ZERO,
            tilt: Vec3::ZERO,
            flowing: false,
            roots: vec![],
            hung: vec![],
            low: false,
            soft: false,
            memo: Memo::default(),
        }
    }
    /// Segna i cubetti che stanno sotto la quota del terreno: reggono quanto quelli della base.
    pub fn root(&mut self, ground: impl Fn(Vec3) -> f32, flat: bool) {
        if flat {
            return;
        }
        let (g, pose) = (&self.body.grid, self.body.pose);
        let deep = |i: usize| {
            let p = pose.transform_point(g.center(g.cell_of(i)));
            p.y < ground(p)
        };
        // sopra il punto più alto del terreno lì sotto non può esserci niente di piantato
        let (lo, side) = (g.origin, g.dims.as_vec3() * g.size);
        let high = (0..49).map(|k| {
            let q = lo + vec3(side.x * (k % 7) as f32 / 6.0, 0.0, side.z * (k / 7) as f32 / 6.0);
            ground(pose.transform_point(q))
        });
        let high = high.fold(f32::MIN, f32::max) + side.with_y(0.0).max_element() / 6.0 * 0.8;
        let top = (((high - pose.translation.y - lo.y) / g.size).ceil() as i32).clamp(0, g.dims.y);
        let cells = (0..g.dims.z).flat_map(|z| {
            (1..top).flat_map(move |y| (0..g.dims.x).map(move |x| (x + g.dims.x * (y + g.dims.y * z)) as usize))
        });
        self.roots = cells.filter(|&i| g.cells[i] != 0 && deep(i)).collect();
    }

    /// La terra sotto è cambiata: chi tocca ancora? `dug` dice dove è stata portata via. Vero se ha perso appoggio.
    pub fn unseat(&mut self, ground: impl Fn(Vec3) -> f32, dug: impl Fn(Vec3) -> bool) -> bool {
        let had = (self.roots.len(), self.hung.len());
        // chi non era piantato non si pianta perché gli si toglie la terra: la torre minata sarebbe diventata più salda
        if had.0 > 0 {
            self.root(&ground, false);
        }
        let (g, pose) = (&self.body.grid, self.body.pose);
        let foot = |i: usize| pose.transform_point(g.center(g.cell_of(i)) - Vec3::Y * g.size * 0.5);
        let base = (0..g.dims.z).flat_map(|z| (0..g.dims.x).map(move |x| (x + g.dims.x * g.dims.y * z) as usize));
        self.hung = base
            .filter(|&i| g.cells[i] != 0)
            .filter(|&i| {
                let p = foot(i);
                p.y > ground(p) + 0.22 && dug(p)
            })
            .collect();
        self.roots.len() < had.0 || self.hung.len() > had.1
    }
    /// I cubetti della base che toccano terra.
    fn low(&self) -> impl Iterator<Item = usize> {
        let g = &self.body.grid;
        g.solid().filter(|&i| g.cell_of(i).y == 0 && self.hung.binary_search(&i).is_err())
    }

    /// Quanto e verso dove spingere un cilindro fuori dalla struttura, e quanti cubetti tocca.
    pub fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        if self.soft {
            return None;
        }
        let g = &self.body.grid;
        let p = self.body.pose.inverse_transform_point(pos);
        let a = ((p - g.origin - r) / g.size).floor().as_ivec3();
        let b = ((p - g.origin + r) / g.size).ceil().as_ivec3();
        // la forma può cominciare sotto terra: senza contarlo, le fondamenta chiudevano le porte
        let y = p.y - g.origin.y;
        let (y0, y1) = (((y + lo) / g.size).floor() as i32, ((y + hi) / g.size).floor() as i32);
        let (mut n, mut deep, mut push) = (0, 0.0_f32, Vec3::ZERO);
        for x in a.x.max(0)..b.x.min(g.dims.x) {
            for z in a.z.max(0)..b.z.min(g.dims.z) {
                let c = g.center(IVec3::new(x, 0, z));
                let d = vec3(p.x - c.x, 0.0, p.z - c.z);
                let dist = d.length();
                if dist > r {
                    continue;
                }
                let col = (y0.max(0)..y1.min(g.dims.y)).filter(|&y| matter::firm(g.get(IVec3::new(x, y, z)))).count();
                if col > 0 {
                    n += col;
                    push += d.normalize_or(Vec3::Z) * (r - dist);
                    deep = deep.max(r - dist);
                }
            }
        }
        (n > 0).then(|| (self.body.pose.rotation * push.normalize_or(Vec3::Z) * deep, n))
    }

    /// Quanto è alto ciò su cui poggiano i piedi, tra `lo` e `hi` sopra `pos` (coordinate del mondo).
    pub fn floor(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<f32> {
        if self.soft {
            return None;
        }
        let g = &self.body.grid;
        // coi cubetti grossi un piede in mezzo a quattro non ne toccava nessuno, e ci passava attraverso
        let r = r.max(g.size * 0.72);
        let p = self.body.pose.inverse_transform_point(pos) - g.origin;
        let (a, b) = (((p - r) / g.size).floor().as_ivec3(), ((p + r) / g.size).ceil().as_ivec3());
        let (y0, y1) = (((p.y + lo) / g.size).floor() as i32, ((p.y + hi) / g.size).floor() as i32);
        let mut top = None;
        for x in a.x.max(0)..b.x.min(g.dims.x) {
            for z in a.z.max(0)..b.z.min(g.dims.z) {
                let c = (IVec3::new(x, 0, z).as_vec3() + 0.5) * g.size;
                if vec3(p.x - c.x, 0.0, p.z - c.z).length() < r {
                    let high = (y0.max(0)..y1.min(g.dims.y)).rev().find(|&y| matter::firm(g.get(IVec3::new(x, y, z))));
                    top = top.max(high);
                }
            }
        }
        top.map(|y| pos.y - p.y + (y + 1) as f32 * g.size)
    }

    /// Dove tocca terra: da lì in su lavora come una mensola.
    pub fn feet(&self) -> Vec<usize> {
        let g = &self.body.grid;
        let roots = self.roots.iter().copied().filter(|&i| g.cells[i] != 0);
        self.low().chain(roots).filter(|&i| matter::firm(g.cells[i])).collect()
    }

    /// Un pezzo caduto che si è fermato, come se fosse una struttura che posa solo su quei cubetti.
    pub(super) fn resting(body: &Body, on: Vec<usize>) -> Prop {
        let mut p = Prop::new(body.id, Vec3::ZERO, 0.0, body.grid.bones());
        p.hung = p.body.grid.solid().filter(|&i| p.body.grid.cell_of(i).y == 0).collect();
        (p.body.pose, p.roots, p.firm) = (body.pose, on, 1.0);
        p
    }

    /// Una copia leggera, per fare i conti altrove mentre il gioco va avanti.
    pub fn copy(&self) -> Prop {
        let mut p = Prop::new(self.body.id, Vec3::ZERO, 0.0, self.body.grid.bones());
        (p.body.pose, p.roots, p.hung) = (self.body.pose, self.roots.clone(), self.hung.clone());
        (p.memo, p.firm, p.press) = (self.memo.clone(), self.firm, self.press.clone());
        p
    }

    /// È costruita, in muratura, legno o ferro? Gli alberi hanno il loro scheletro, e la carne dei nidi si regge a modo suo.
    pub(super) fn built(&self) -> bool {
        let g = &self.body.grid;
        let hard = |m: u8| {
            !matches!(m, mat::CRUST | mat::BONE | mat::PLATE | mat::SCORCH | mat::SALT)
                && matches!(matter::of(m).kind, Break::Chunk | Break::Shatter | Break::Splinter | Break::Bend)
        };
        let mut many = [0u32; 256];
        g.cells.iter().for_each(|&m| many[m as usize] += 1);
        let sum = |ok: &dyn Fn(u8) -> bool| (1..=255u8).filter(|&m| ok(m)).map(|m| many[m as usize]).sum::<u32>();
        sum(&|m| !matter::firm(m)) == 0 && sum(&hard) * 2 > sum(&|m| m != mat::EARTH)
    }

    pub fn check(&self) -> Check {
        if self.built() {
            let mut loose = self.loose();
            let f = super::truss::Truss::new(self, &loose).fall(self);
            let mut gone = vec![false; if f.crushed.is_empty() { 0 } else { self.body.grid.cells.len() }];
            f.crushed.iter().for_each(|&i| gone[i] = true);
            loose.extend(f.cells.into_iter().filter(|&i| gone.is_empty() || !gone[i]));
            return Check { loose, crushed: f.crushed, lean: f.lean, load: f.load, more: f.more };
        }
        let (mut crushed, lean, load) = self.tipping();
        crushed.extend(self.crushed());
        crushed.sort_unstable();
        crushed.dedup();
        let more = !crushed.is_empty();
        Check { loose: self.loose(), crushed, lean, load, more }
    }

    /// Appoggio che si propaga da terra: salire è gratis, sporgere costa secondo la materia.
    /// Il ferro dentro il cemento lo fa sporgere di più, senza regole apposta.
    /// Un muro sopra un buco si regge ad arco: a ogni filare in su si riprende una parte di ciò che ha sporto, e di sotto
    /// cade solo la punta, non tutta la striscia fino al tetto.
    pub(super) fn loose(&self) -> Vec<usize> {
        let g = &self.body.grid;
        let mut cost = vec![u32::MAX; g.cells.len()];
        let roots = self.roots.iter().copied().filter(|&i| g.cells[i] != 0);
        for i in self.low().chain(roots) {
            cost[i] = 0;
        }
        const FULL: u32 = 10_000;
        let step: Vec<u32> = (0..=255).map(|m| (g.size / matter::of(m).span * FULL as f32) as u32).collect();
        let back: Vec<u32> = (0..=255u8)
            .map(|m| if matter::of(m).kind == Break::Chunk { (step[m as usize] as f32 * ARCH) as u32 } else { 0 })
            .collect();
        // filare per filare dal basso: ciò che arriva da sotto, poi di lato
        let mut rows = vec![vec![]; g.dims.y as usize];
        g.solid().for_each(|i| rows[g.cell_of(i).y as usize].push(i));
        let mut heap = BinaryHeap::new();
        for row in &rows {
            for &i in row {
                let c = g.cell_of(i);
                if let Some(j) = g.idx(c - IVec3::Y).filter(|&j| g.cells[j] != 0 && cost[j] != u32::MAX) {
                    cost[i] = cost[i].min(cost[j].saturating_sub(back[g.cells[i] as usize]));
                }
                if cost[i] != u32::MAX {
                    heap.push(Reverse((cost[i], i)));
                }
            }
            while let Some(Reverse((k, i))) = heap.pop() {
                if k > cost[i] {
                    continue;
                }
                let c = g.cell_of(i);
                for d in DIRS.iter().filter(|d| d.y == 0) {
                    let Some(j) = g.idx(c + *d).filter(|&j| g.cells[j] != 0) else { continue };
                    let k = k + step[g.cells[i] as usize].max(step[g.cells[j] as usize]);
                    if k < cost[j] && k <= FULL {
                        cost[j] = k;
                        heap.push(Reverse((k, j)));
                    }
                }
            }
        }
        // infine ciò che pende, e ciò che si regge a lui
        heap.extend(g.solid().filter(|&i| cost[i] != u32::MAX).map(|i| Reverse((cost[i], i))));
        while let Some(Reverse((k, i))) = heap.pop() {
            if k > cost[i] {
                continue;
            }
            let c = g.cell_of(i);
            for d in DIRS {
                let Some(j) = g.idx(c + d).filter(|&j| g.cells[j] != 0) else { continue };
                // tra due materie conta la più debole
                let w = if d.y == 1 { 0 } else { step[g.cells[i] as usize].max(step[g.cells[j] as usize]) };
                if k + w < cost[j] && k + w <= FULL {
                    cost[j] = k + w;
                    heap.push(Reverse((k + w, j)));
                }
            }
        }
        // la sabbia non cade a blocchi: scorre
        g.solid().filter(|&i| cost[i] == u32::MAX && g.cells[i] != mat::EARTH).collect()
    }

    /// Equilibrio: a ogni altezza ciò che sta sopra deve posare su ciò che resta sotto. Col peso fuori dal mezzo un lato si
    /// carica più dell'altro: cede la sezione messa peggio, e tutto si piega da quella parte.
    fn tipping(&self) -> (Vec<usize>, Vec3, f32) {
        let g = &self.body.grid;
        // la sabbia che posa a terra si regge da sola: non pesa sulla struttura
        let mut skip: Vec<bool> = g.cells.iter().map(|&m| m == 0).collect();
        let sandy = g.cells.contains(&mat::EARTH);
        for x in 0..if sandy { g.dims.x } else { 0 } {
            for z in 0..g.dims.z {
                for i in (0..g.dims.y).map_while(|y| g.idx(IVec3::new(x, y, z)).filter(|&i| g.cells[i] == mat::EARTH)) {
                    skip[i] = true;
                }
            }
        }
        let mut load = 0.0f32;
        let mut held = vec![false; if self.roots.is_empty() { 0 } else { g.cells.len() }];
        self.roots.iter().for_each(|&i| held[i] = true);
        #[derive(Clone, Copy)]
        struct Row {
            mass: f32,
            moment: Vec3,
            lo: Vec3,
            hi: Vec3,
        }
        for s in 0..g.cells.len() {
            if std::mem::replace(&mut skip[s], true) {
                continue;
            }
            let (mut comp, mut k) = (vec![s], 0);
            while k < comp.len() {
                let c = g.cell_of(comp[k]);
                k += 1;
                for d in DIRS {
                    if let Some(j) = g.idx(c + d).filter(|&j| !skip[j]) {
                        skip[j] = true;
                        comp.push(j);
                    }
                }
            }
            // chi è piantato di lato nel terreno non si ribalta
            if !held.is_empty() && comp.iter().any(|&i| held[i]) {
                continue;
            }
            let empty = Row { mass: 0.0, moment: Vec3::ZERO, lo: Vec3::MAX, hi: Vec3::MIN };
            let mut rows = vec![empty; g.dims.y as usize];
            let mut lines: Vec<Vec<usize>> = vec![vec![]; g.dims.y as usize];
            for &i in &comp {
                lines[g.cell_of(i).y as usize].push(i);
                let (p, r) = (g.center(g.cell_of(i)), &mut rows[g.cell_of(i).y as usize]);
                let m = g.matter(i).density;
                r.mass += m;
                r.moment += p * m;
                if g.cells[i] != mat::EARTH && self.hung.binary_search(&i).is_err() {
                    (r.lo, r.hi) = (r.lo.min(p), r.hi.max(p));
                }
            }
            let (mut mass, mut moment) = (0.0, Vec3::ZERO);
            let mut worst = (1.0, vec![], Vec3::ZERO);
            for y in (0..rows.len()).rev() {
                let r = rows[y];
                if mass > 0.0 && r.lo.x <= r.hi.x {
                    let mid = moment / mass;
                    let out = mid - mid.clamp(r.lo - g.size, r.hi + g.size);
                    let out = vec3(out.x, 0.0, out.z);
                    if out.length() > 0.02 {
                        let cells = comp.iter().copied().filter(|&i| g.cell_of(i).y == y as i32).collect();
                        return (cells, self.body.pose.rotation * out.normalize(), load.max(1.0));
                    }
                    if y > 0 && let Some((k, gone, way)) = self.press(&lines[y], mid, mass) {
                        load = load.max(k);
                        if k > worst.0 {
                            worst = (k, gone, way);
                        }
                    }
                }
                mass += r.mass;
                moment += r.moment;
            }
            if !worst.1.is_empty() {
                return (worst.1, self.body.pose.rotation * worst.2, load);
            }
        }
        (vec![], Vec3::ZERO, load)
    }

    /// Quante volte ciò che regge è caricata la fibra peggiore di un filare con `mass` (in cubetti per densità) centrata
    /// in `mid`, quali cubetti non reggono, e da che parte stanno. Solo muratura: il legno e il ferro si piegano a modo loro.
    fn press(&self, line: &[usize], mid: Vec3, mass: f32) -> Option<(f32, Vec<usize>, Vec3)> {
        let g = &self.body.grid;
        let at = |i: usize| g.center(g.cell_of(i));
        // un muro crepato regge meno
        let bears_at = |i: usize| g.matter(i).load * (1.0 - 0.7 * g.wear[i].min(1.0)) * SOUND;
        let (mut bears, mut c, mut stone) = (0.0, Vec3::ZERO, 0);
        for &i in line {
            let l = bears_at(i);
            (bears, c) = (bears + l, c + at(i) * l);
            stone += (g.matter(i).kind == Break::Chunk) as usize;
        }
        if stone * 2 < line.len() || bears == 0.0 {
            return None;
        }
        c /= bears;
        let (mut xx, mut zz, mut xz) = (g.size * g.size * 0.08, g.size * g.size * 0.08, 0.0);
        for &i in line {
            let (d, l) = (at(i) - c, bears_at(i) / bears);
            (xx, zz, xz) = (xx + d.x * d.x * l, zz + d.z * d.z * l, xz + d.x * d.z * l);
        }
        let e = mid - c;
        let det = (xx * zz - xz * xz).max(1e-6);
        // quanto in fretta cresce lo sforzo, e verso dove
        let slope = vec3(zz * e.x - xz * e.z, 0.0, xx * e.z - xz * e.x) / det;
        let even = mass * g.size / bears;
        let on = |i: usize| even * (1.0 + (at(i) - c).dot(slope));
        let k = line.iter().map(|&i| on(i)).fold(0.0, f32::max);
        // cede il lato troppo carico, l'altro resta: ciò che ci posava si piega da quella parte
        let gone = if k > 1.0 { line.iter().copied().filter(|&i| on(i) > 0.9).collect() } else { vec![] };
        Some((k, gone, e.with_y(0.0).normalize_or_zero()))
    }

    /// Strato per strato, dall'alto: ogni sezione passa il suo peso a quelle che tocca sotto.
    fn crushed(&self) -> Vec<usize> {
        let g = &self.body.grid;
        let mut held = vec![false; if self.roots.is_empty() { 0 } else { g.cells.len() }];
        self.roots.iter().for_each(|&i| held[i] = true);
        let mut label = vec![u32::MAX; g.cells.len()];
        let mut parts: Vec<Vec<usize>> = vec![];
        let mut carried: Vec<f32> = vec![];
        let mut below: Vec<Vec<usize>> = vec![];
        let mut weak = vec![];
        let mut prev = 0;
        let mut rows = vec![vec![]; g.dims.y as usize];
        g.solid().for_each(|i| rows[g.cell_of(i).y as usize].push(i));
        for y in (0..g.dims.y).rev() {
            let first = parts.len();
            for &i in &rows[y as usize] {
                if label[i] != u32::MAX {
                    continue;
                }
                let id = parts.len() as u32;
                label[i] = id;
                let (mut part, mut k) = (vec![i], 0);
                while k < part.len() {
                    let c = g.cell_of(part[k]);
                    k += 1;
                    for d in DIRS.iter().filter(|d| d.y == 0) {
                        if let Some(j) = g.idx(c + *d).filter(|&j| g.cells[j] != 0 && label[j] == u32::MAX) {
                            label[j] = id;
                            part.push(j);
                        }
                    }
                }
                parts.push(part);
                carried.push(0.0);
            }
            // il peso di sopra scende dove c'è contatto
            for p in std::mem::replace(&mut prev, first)..first {
                let under: Vec<usize> = parts[p]
                    .iter()
                    .filter_map(|&i| g.idx(g.cell_of(i) - IVec3::Y))
                    .filter(|&j| g.cells[j] != 0)
                    .map(|j| label[j] as usize)
                    .collect();
                let own = parts[p].iter().map(|&i| g.matter(i).density).sum::<f32>() * g.size.powi(3);
                for u in &under {
                    carried[*u] += (carried[p] + own) / under.len() as f32;
                }
                below.push(under);
            }
            for p in first..parts.len() {
                let bears = parts[p].iter().map(|&i| g.matter(i).load).sum::<f32>() * g.size * g.size;
                let sand = g.cells[parts[p][0]] == mat::EARTH;
                let sunk = !held.is_empty() && parts[p].iter().any(|&i| held[i]);
                if sunk {
                    // il terreno si prende il peso
                    carried[p] = 0.0;
                } else if carried[p] > bears && !sand {
                    weak.push(p);
                }
            }
        }
        // ciò che pende non schiaccia niente: se regge lo dice `loose`
        let mut firm = vec![false; parts.len()];
        for p in (0..parts.len()).rev() {
            firm[p] = p >= prev || below[p].iter().any(|&u| firm[u]);
        }
        weak.into_iter().filter(|&p| firm[p]).flat_map(|p| parts[p].iter().copied()).collect()
    }

    /// I pezzi in cui si divide ciò che cade: le materie tenaci restano intere e si spezzano a terra.
    pub fn pieces(&self, cells: &[usize]) -> Vec<Vec<usize>> {
        let g = &self.body.grid;
        let mut inside = vec![false; g.cells.len()];
        cells.iter().for_each(|&i| inside[i] = true);
        let mut out = vec![];
        for &s in cells {
            if !std::mem::take(&mut inside[s]) {
                continue;
            }
            let (mut comp, mut k) = (vec![s], 0);
            while k < comp.len() {
                let c = g.cell_of(comp[k]);
                k += 1;
                for d in DIRS {
                    if let Some(j) = g.idx(c + d).filter(|&j| inside[j]) {
                        inside[j] = false;
                        comp.push(j);
                    }
                }
            }
            // un muro intero scende intero: a farlo a pezzi in aria sembrava ghiaia versata
            let rows = comp.iter().map(|&i| g.cell_of(i).y);
            let (lo, hi) = rows.fold((i32::MAX, i32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
            if comp.len() as f32 * g.size.powi(3) > WHOLE.0 && (hi - lo) as f32 * g.size > WHOLE.1 {
                out.push(comp);
                continue;
            }
            let frail =
                comp.iter().filter(|&&i| matches!(g.matter(i).kind, Break::Shatter) || g.matter(i).jolt < 4.0).count();
            if frail * 2 > comp.len() { out.extend(g.fracture(&comp, false)) } else { out.push(comp) }
        }
        out
    }
}

// ------------------------------------------------------------------ costruzioni

/// Com'è lavorata la superficie di ogni materia: conci sbozzati, casseri, assi, lamiera. Solo per l'occhio.
fn finish(p: Vec3, m: u8) -> (f32, u8) {
    let flat = vec2(p.x + p.z * 0.83, p.y);
    let rough = lump(flat * 9.0, 11);
    match m {
        mat::STONE | mat::STONE_B | mat::MORTAR => {
            let row = (p.y / 0.4).floor();
            let y = p.y - row * 0.4;
            let x = p.x + row.rem_euclid(2.0) * 0.4;
            let k = (x / 0.8).floor();
            let u = x - k * 0.8;
            // distanza dal bordo del concio: negativa nella malta
            let e = u.min(0.72 - u).min(y).min(0.32 - y);
            let h = |s| hash3(IVec3::new(k as i32, row as i32, 0), s);
            let sunk = 0.016 * h(31) + if h(32) < 0.14 { 0.014 } else { 0.0 };
            let round = 0.030 * (1.0 - (e / 0.055).clamp(0.0, 1.0)).powi(2);
            let chip = (rough - 0.58).max(0.0) * 0.20 * (1.0 - e / 0.13).clamp(0.0, 1.0);
            (if e < 0.0 { 0.037 } else { (sunk + round + chip).min(0.037) }, 0)
        }
        mat::CONCRETE => {
            // segni delle tavole del cassero, fori dei tiranti, qualche sbreccatura
            let board = groove((p.y + 0.2).rem_euclid(0.4) - 0.2, 0.035, 0.016);
            let tie = vec2((p.x + 0.4).rem_euclid(0.8) - 0.4, (p.y - 0.2 + 0.4).rem_euclid(0.8) - 0.4).length();
            let tie = 0.030 * (1.0 - tie / 0.055).max(0.0).sqrt();
            let lost = (lump(flat * 3.1, 12) - 0.70).max(0.0) * 0.16;
            (board.max(tie).max(lost).min(0.036) + rough * 0.004, 0)
        }
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z => {
            let (l, a, b) = match m {
                mat::WOOD => (p.y, p.x, p.z),
                mat::WOOD_X => (p.x, p.y, p.z),
                _ => (p.z, p.x, p.y),
            };
            let plank = IVec3::new((a / 0.24).floor() as i32, (b / 0.24).floor() as i32, 0);
            let sway = 0.9 * (l * 5.0 + 6.0 * hash3(plank, 21)).sin();
            let grain = (((a + b) * 70.0 + sway).sin() * 0.5 + 0.5).powi(2);
            // l'usura mangia le teste e qualche nodo
            let gouge = (lump(vec2(l * 2.2, (a + b) * 9.0), 22) - 0.68).max(0.0) * 0.14;
            (0.010 * hash3(plank, 23) + 0.010 * grain + gouge.min(0.022), 0)
        }
        mat::IRON => (0.003 * rough, 0),
        mat::BONE => (0.012 * ((p.x * 22.0 + (p.y * 7.0).sin()).sin() * 0.5 + 0.5) + 0.006 * rough, 0),
        mat::FLESH => (0.020 * (1.0 - (p.x * 14.0 + (p.y * 6.0).sin() * 1.4).cos().abs()) + 0.006 * rough, 0),
        _ => (0.0, 0),
    }
}
/// Fascetta di ferro coi bulloni, avvitata attorno a un palo di legno: `s` = distanza dal suo mezzo lungo il palo.
fn strap(base: (f32, u8), p: Vec3, s: f32) -> (f32, u8) {
    if s.abs() > 0.055 {
        return base;
    }
    let bolt = vec2((p.x + p.z).rem_euclid(0.12) - 0.06, s).length();
    (if bolt < 0.028 { -0.034 } else { -0.012 }, mat::STEEL)
}

/// Vero se `p` sta nella scatola.
fn within(p: Vec3, lo: Vec3, hi: Vec3) -> bool {
    p.cmpgt(lo).all() && p.cmplt(hi).all()
}

/// Le misure di un muro in rovina: le stesse per i cubetti e per la veste.
#[derive(Clone, PartialEq)]
pub struct Wall {
    pub long: f32,
    pub height: f32,
    /// Porte e finestre: (x0, x1, y0, y1).
    pub holes: Vec<(f32, f32, f32, f32)>,
    pub seed: u32,
}
impl Wall {
    /// In `p` (lungo il muro, in alto) non c'è niente: un vano, o la cima rotta.
    pub fn gone(&self, p: Vec2) -> bool {
        let ragged = self.height
            - 0.15
            - 0.75 * hash3(IVec3::new((p.x / VOX) as i32 / 6, 0, 0), self.seed).powi(2)
            - 0.9 * ((p.x / self.long - 0.9).max(0.0) * 10.0);
        p.y > ragged || self.holes.iter().any(|(x0, x1, y0, y1)| p.x > *x0 && p.x < *x1 && p.y > *y0 && p.y < *y1)
    }
}
static WALLS: Mutex<Vec<Wall>> = Mutex::new(vec![]);
/// Il muro numero `k` tra quelli fatti finora.
pub fn wall(k: u32) -> Wall {
    WALLS.lock().unwrap_or_else(|e| e.into_inner())[k as usize].clone()
}
/// Muro di mattoni in rovina lungo x. `holes` = (x0, x1, y0, y1).
pub fn brick_wall(long: f32, height: f32, holes: &[(f32, f32, f32, f32)], seed: u32) -> Grid {
    let it = Wall { long, height, holes: holes.to_vec(), seed };
    let k = {
        let mut all = WALLS.lock().unwrap_or_else(|e| e.into_inner());
        all.iter().position(|w| *w == it).unwrap_or_else(|| {
            all.push(it.clone());
            all.len() - 1
        })
    };
    shelf("muro", k as u32, || {
        Grid::build(Vec3::ZERO, vec3(long, height, 0.40), VOX, |p, c| if it.gone(vec2(p.x, p.y)) { mat::AIR } else { brick(c, seed) }).relief(finish)
    })
}
fn brick(c: IVec3, seed: u32) -> u8 {
    let row = c.y / 5;
    let x = c.x + (row % 2) * 5;
    if c.y % 5 == 4 || x % 10 == 9 {
        mat::MORTAR
    } else if hash3(IVec3::new(x / 10, row, 3), seed) < 0.35 {
        mat::STONE_B
    } else {
        mat::STONE
    }
}

pub const SAMPLES: [u8; 8] =
    [mat::EARTH, mat::STONE, mat::CONCRETE, mat::WOOD, mat::GLASS, mat::IRON, mat::BONE, mat::FLESH];

/// Blocco campione di una materia sola, 1,28 x 1,2 m. Il primo numero è il margine vuoto attorno.
pub fn sample(m: u8) -> (f32, Grid) {
    let (size, thick) = match m {
        mat::GLASS => (0.04, 0.04),
        mat::IRON => (0.04, 0.08),
        _ => (VOX, 0.48),
    };
    // la sabbia ha bisogno di spazio per spargersi
    let edge = if m == mat::EARTH { 0.96 } else { 0.0 };
    let dims = vec3(1.28 + 2.0 * edge, 1.2, thick + 2.0 * edge);
    let g = Grid::build(Vec3::ZERO, dims, size, |p, c| {
        if !within(p, vec3(edge, -1.0, edge), vec3(edge + 1.28, 9.0, edge + thick)) {
            return mat::AIR;
        }
        match m {
            mat::STONE => brick(c, 4),
            // armatura: tondini di ferro ogni 32 cm
            mat::CONCRETE if c.z == 3 && (c.x % 4 == 2 || c.y % 5 == 2) => mat::IRON,
            _ => m,
        }
    });
    let g = if matches!(m, mat::EARTH | mat::GLASS | mat::IRON) { g } else { g.relief(finish) };
    (edge, g)
}

/// Tettoia di legno: quattro pali, travi, assi. Brucia.
pub fn shed() -> Grid {
    shelf("tettoia", 0, || {
        let d = vec3(3.2, 2.56, 2.4);
        Grid::build(Vec3::ZERO, d, VOX, |p, c| {
            let side = |v: f32, max: f32| v < 0.16 || v > max - 0.16;
            if p.y > 2.48 {
                return if c.z % 4 == 3 && hash3(IVec3::new(c.x / 5, 0, c.z / 4), 2) < 0.6 {
                    mat::AIR
                } else {
                    mat::WOOD_X
                };
            }
            if p.y > 2.32 {
                return if side(p.z, d.z) {
                    mat::WOOD_X
                } else if side(p.x, d.x) || (p.x - d.x * 0.5).abs() < 0.08 {
                    mat::WOOD_Z
                } else {
                    mat::AIR
                };
            }
            if side(p.x, d.x) && side(p.z, d.z) {
                return mat::WOOD;
            }
            // parete di fondo ad assi verticali, mezza rotta
            let plank = hash3(IVec3::new(c.x / 3, 0, 0), 6);
            if p.z < 0.08 && c.x % 3 != 2 && p.y < 2.3 * (0.35 + plank) { mat::WOOD } else { mat::AIR }
        })
        .relief(|p, m| {
            let skin = finish(p, m);
            let post = |v: f32, max: f32| v < 0.2 || v > max - 0.2;
            if m == mat::WOOD && post(p.x, 3.2) && post(p.z, 2.4) {
                return strap(strap(skin, p, p.y - 0.22), p, p.y - 2.12);
            }
            skin
        })
    })
}

/// Portale di cemento armato: quattro pilastri e una soletta con i ferri dentro.
pub fn portal() -> Grid {
    shelf("portale", 0, || {
        let d = vec3(4.0, 2.72, 1.92);
        Grid::build(Vec3::ZERO, d, VOX, |p, c| {
            if p.y > 2.4 {
                return if c.y == 31 && (c.x % 4 == 1 || c.z % 4 == 1) { mat::IRON } else { mat::CONCRETE };
            }
            // posizione dentro il pilastro, 32 cm di lato
            let near = |v: f32, max: f32| if v < 0.56 { v - 0.24 } else { v - (max - 0.56) };
            let (x, z) = ((near(p.x, d.x) / VOX).floor() as i32, (near(p.z, d.z) / VOX).floor() as i32);
            if !(0..4).contains(&x) || !(0..4).contains(&z) {
                mat::AIR
            } else if (x == 1 || x == 2) && (z == 1 || z == 2) && (x + z) % 2 == 1 {
                mat::IRON
            } else {
                mat::CONCRETE
            }
        })
        .relief(|p, m| {
            let (inset, look) = finish(p, m);
            // zoccolo e capitello che sporgono, scanalature lungo i pilastri, un gocciolatoio sotto la soletta
            if p.y < 0.24 || (2.20..2.40).contains(&p.y) {
                return (-0.030, look);
            }
            if p.y < 2.2 {
                let along = |v: f32, max: f32| if v < max * 0.5 { v - 0.40 } else { v - (max - 0.40) };
                let (x, z) = (along(p.x, 4.0), along(p.z, 1.92));
                let flute =
                    if (0.40..2.05).contains(&p.y) { 0.030 * (1.0 - x.abs().min(z.abs()) / 0.05).max(0.0) } else { 0.0 };
                return (inset.max(flute), look);
            }
            (inset.max(groove(p.y - 2.52, 0.035, 0.030)), look)
        })
    })
}

/// Serra: telaio di ferro e lastre di vetro.
pub fn greenhouse() -> Grid {
    shelf("serra", 0, || {
        let d = vec3(2.64, 2.24, 1.6);
        Grid::build(Vec3::ZERO, d, 0.04, |p, c| {
            let face = c.x == 1 || c.x == 64 || c.z == 1 || c.z == 38 || c.y == 54;
            // il telaio segue gli spigoli e i montanti, il vetro riempie; davanti c'è la porta
            let shell = [c.x < 2 || c.x > 63, c.y > 53, c.z < 2 || c.z > 37];
            let bar = [c.x % 32 < 2, c.y % 27 < 2, c.z % 19 < 2];
            let frame = (0..3).any(|a| shell[a] && (0..3).any(|b| b != a && (bar[b] || shell[b])));
            if frame {
                mat::IRON
            } else if face && !(c.z > 36 && p.x > 1.36 && p.y < 1.08) {
                mat::GLASS
            } else {
                mat::AIR
            }
        })
        .relief(finish)
    })
}

/// Cassone di assi pieno di sabbia: rotte le assi, la sabbia esce.
pub fn sandbox() -> Grid {
    shelf("cassone", 0, || {
        let (a, b) = (vec3(1.28, -1.0, 1.28), vec3(3.36, 1.28, 2.72));
        let g = Grid::build(Vec3::ZERO, vec3(4.64, 1.36, 4.0), VOX, |p, _| {
            if !within(p, a, b) {
                return mat::AIR;
            }
            let q = (p - a).min(b - p);
            if q.x < 0.16 && q.z < 0.16 {
                mat::WOOD
            } else if q.z < 0.08 {
                mat::WOOD_X
            } else if q.x < 0.08 {
                mat::WOOD_Z
            } else if p.y < 1.14 {
                mat::EARTH
            } else {
                mat::AIR
            }
        });
        let mut g = g.relief(move |p, m| {
            let q = (p - a).min(b - p);
            let skin = finish(p, m);
            if m == mat::EARTH {
                (0.0, 0)
            } else if q.x < 0.2 && q.z < 0.2 {
                strap(strap(skin, p, p.y - 0.20), p, p.y - 1.06)
            } else {
                // un corso di assi ogni 32 cm
                (skin.0 + groove((p.y + 0.16).rem_euclid(0.32) - 0.16, 0.035, 0.026), skin.1)
            }
        });
        g.loosen(Vec3::ZERO, 99.0);
        g
    })
}

/// Serbatoio di ferro pieno di sabbia su quattro gambe di legno.
pub fn tower() -> Grid {
    shelf("serbatoio", 0, || {
        let e = 1.28;
        let g = Grid::build(Vec3::ZERO, vec3(1.44 + 2.0 * e, 3.84, 1.44 + 2.0 * e), VOX, |p, c| {
            let p = p - vec3(e, 0.0, e);
            if p.x < 0.0 || p.x > 1.44 || p.z < 0.0 || p.z > 1.44 {
                return mat::AIR;
            }
            let q = vec3(p.x.min(1.44 - p.x), 0.0, p.z.min(1.44 - p.z));
            if p.y > 2.4 {
                let wall = q.x < 0.08 || q.z < 0.08 || c.y == 30 || c.y == 47;
                return if wall {
                    mat::IRON
                } else if p.y < 3.5 {
                    mat::EARTH
                } else {
                    mat::AIR
                };
            }
            if q.x < 0.24 && q.z < 0.24 {
                return mat::WOOD;
            }
            // traverse
            if (14..16).contains(&c.y) || c.y > 27 {
                if q.z < 0.08 {
                    return mat::WOOD_X;
                }
                if q.x < 0.08 {
                    return mat::WOOD_Z;
                }
            }
            mat::AIR
        });
        let mut g = g.relief(move |p, m| {
            let p = p - vec3(e, 0.0, e);
            let q = vec3(p.x.min(1.44 - p.x), 0.0, p.z.min(1.44 - p.z));
            match m {
                mat::EARTH => (0.0, 0),
                mat::IRON => {
                    // tre cerchi rivettati e una fascia dipinta
                    let hoop = [2.50, 3.10, 3.74].iter().map(|y| (p.y - y).abs()).fold(9.0, f32::min);
                    let rivet = (p.x + p.z).rem_euclid(0.16) - 0.08;
                    if hoop < 0.055 {
                        return (if rivet.hypot(hoop) < 0.030 { -0.036 } else { -0.018 }, mat::STEEL);
                    }
                    let seam = groove(p.x.rem_euclid(0.48) - 0.24, 0.03, 0.014).max(groove(
                        p.z.rem_euclid(0.48) - 0.24,
                        0.03,
                        0.014,
                    ));
                    (seam, if (3.30..3.52).contains(&p.y) { mat::STRIPE } else { 0 })
                }
                _ if q.x < 0.28 && q.z < 0.28 => strap(strap(finish(p, m), p, p.y - 0.22), p, p.y - 1.40),
                _ => finish(p, m),
            }
        });
        g.loosen(Vec3::ZERO, 99.0);
        g
    })
}

/// Cassa di lamiera vuota.
pub fn container() -> Grid {
    shelf("cassa", 0, || {
        let d = vec3(2.08, 1.52, 1.28);
        Grid::build(Vec3::ZERO, d, 0.04, |p, c| {
            let q = p.min(d - p);
            // lamiera grecata sui lati lunghi e sul tetto
            let wave = if c.x % 6 < 3 { 0.04 } else { 0.0 };
            let top = if p.y > d.y * 0.5 { wave } else { 0.0 };
            // in testa due ante rientrate, con le aste di chiusura e le maniglie
            let door = p.x > d.x * 0.5;
            let leaf = if door { 0.04 } else { 0.0 };
            let seam = (p.z - d.z * 0.5).abs() < 0.03;
            let bar = door && q.x < 0.04 && {
                let z = (p.z - d.z * 0.5).abs();
                (0.12..0.16).contains(&z) || (0.40..0.44).contains(&z) || (0.12..0.32).contains(&z) && c.y == 17
            };
            // i blocchi d'angolo per agganciarla
            let lug = q.x < 0.16 && q.y < 0.12 && q.z < 0.16;
            let skin = (q.y >= top && q.y < top + 0.04)
                || (q.x >= leaf && q.x < leaf + 0.04 && !(door && seam && q.y > 0.12))
                || (q.z > wave && q.z < wave + 0.04)
                || bar
                || lug;
            let edge = (q.x < 0.08) as u8 + (q.y < 0.08) as u8 + (q.z < 0.08) as u8 >= 2;
            if skin || edge { mat::IRON } else { mat::AIR }
        })
        .relief(finish)
    })
}
