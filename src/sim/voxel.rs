//! Griglie di cubetti: scavo, raggi, pezzi che si staccano. Nessuna dipendenza dalla grafica.
use super::matter::{self, Break, Matter};
use bevy::math::{IVec3, Vec3};
use rapier3d::prelude::Pose;
use std::collections::HashSet;
use std::sync::Arc;

/// Materiali. 0 = vuoto.
pub mod mat {
    pub const AIR: u8 = 0;
    pub const PLATE: u8 = 1; // placca d'osso esterna
    pub const TAR: u8 = 2; // pelle nera
    pub const FLESH: u8 = 3; // interno
    pub const BONE: u8 = 4; // osso portante
    pub const EYE: u8 = 6;
    pub const MAW: u8 = 8;
    pub const STONE: u8 = 9;
    pub const STONE_B: u8 = 10;
    pub const MORTAR: u8 = 11;
    pub const SUIT: u8 = 12;
    pub const ARMOR: u8 = 13;
    pub const STRIPE: u8 = 14;
    pub const LEATHER: u8 = 15;
    pub const STEEL: u8 = 16;
    pub const HALO: u8 = 17;
    pub const VISOR: u8 = 18;
    pub const DARK: u8 = 19;
    // 20 è il terreno, solo grafica
    pub const ROCK: u8 = 21; // roccia viva: massi e spuntoni
    pub const EARTH: u8 = 22; // sabbia: scorre
    pub const CONCRETE: u8 = 23;
    pub const WOOD: u8 = 24; // vena verticale
    pub const WOOD_X: u8 = 25; // vena lungo x
    pub const WOOD_Z: u8 = 26; // vena lungo z
    pub const GLASS: u8 = 27;
    pub const IRON: u8 = 28;
    pub const COAL: u8 = 29;
    pub const EMBER: u8 = 30; // qualcosa che sta bruciando
    pub const SCORCH: u8 = 31; // corazza cotta: fragile
    pub const MUSCLE: u8 = 32; // muscolo scoperto, fibra lungo y
    pub const MUSCLE_Z: u8 = 33; // muscolo scoperto, fibra lungo z
    pub const SINEW: u8 = 34; // tendini
    pub const HEART: u8 = 35; // nucleo scoperto dei nemici comuni
    pub const GLUE: u8 = 36; // colla del rigattiere
    pub const FILTH: u8 = 37; // sporco dei nidi
    pub const VEIN: u8 = 38; // crepe accese dentro lo sporco
    pub const CRUST: u8 = 39; // volta dei nidi scavati
    pub const SALT: u8 = 40; // sale: cristalli, e nemici pietrificati
    pub const TAPE: u8 = 41; // nastro riflettente
    pub const FIRE: u8 = 42; // la luce dentro l'angelo
    pub const CAST: u8 = 43; // ghisa della caldaia
    pub const BRASS: u8 = 44; // ottone da sacrestia
    pub const HIDE: u8 = 45; // cuoio grasso di grembiule, guanti e gambali
    pub const GRIME: u8 = 46; // sozzura rappresa sulla tenuta
    pub const WASHED: u8 = 47; // pavimento appena pulito
    pub const BLISTER: u8 = 48; // membrana dell'otre: accesa da dentro
    pub const PLASTER: u8 = 49; // intonaco: ocra, rosa, calce
    pub const PLASTER_B: u8 = 50;
    pub const PLASTER_C: u8 = 51;
    pub const TILE: u8 = 52; // coppi
    pub const LEAF: u8 = 53; // chiome: larghe, scure e appuntite, secche
    pub const LEAF_B: u8 = 54;
    pub const LEAF_C: u8 = 55;
    pub const HAY: u8 = 56;
    // coltivazioni, solo grafica
    pub const WHEAT: u8 = 57;
    pub const STALK: u8 = 58;
    pub const PETAL: u8 = 59;
    // superfici del terreno, solo grafica
    pub const TRACK: u8 = 60;
    pub const PLOW: u8 = 61;
    pub const LITTER: u8 = 62;
    pub const COBBLE: u8 = 63;
    pub const GRASS: u8 = 64;
    pub const WATER: u8 = 65;
    pub const ASH: u8 = 66;
    pub const PAINT: u8 = 67; // lamiera verniciata d'arancio
    pub const BEAM: u8 = 68; // travi e assi lunghe: si vedono come legno, ma attraversano una stanza
    pub const ASHLAR: u8 = 69; // conci squadrati: archi e pilastri di pietra
    pub const PLASTER_D: u8 = 70; // altri intonaci: verde grigio, rosso, crema
    pub const PLASTER_E: u8 = 71;
    pub const PLASTER_F: u8 = 72;
    pub const GREEN: u8 = 73; // legno dipinto: persiane verdi e azzurre
    pub const BLUE: u8 = 74;
    pub const SAIL: u8 = 75; // pelle tesa dell'aquilone: pergamena, non carne viva
    pub const TUMOR: u8 = 76; // pelle tesa e malata sopra le masse
    pub const BILE: u8 = 77; // acido
    pub const PHLEGM: u8 = 78; // muco che appiccica
    // la cattedrale, solo grafica
    pub const MARBLE: u8 = 79; // marmo bianco, verde di Prato, rosa di Maremma
    pub const VERDE: u8 = 80;
    pub const ROSA: u8 = 81;
    pub const GILT: u8 = 82; // oro in foglia: mosaici, costoloni, bronzi dorati
    pub const PANE: u8 = 83; // alabastro delle finestre, acceso dal giorno
    pub const FRESCO: u8 = 84; // l'azzurro delle volte
}

/// Deformazione, in metri, oltre la quale il metallo si strappa.
const TEAR: f32 = 0.16;

/// Verso della vena del legno.
fn grain(m: u8) -> Vec3 {
    match m {
        mat::WOOD_X => Vec3::X,
        mat::WOOD_Z => Vec3::Z,
        _ => Vec3::Y,
    }
}

pub fn is_plaster(m: u8) -> bool {
    matches!(m, mat::PLASTER | mat::PLASTER_B | mat::PLASTER_C | mat::PLASTER_D | mat::PLASTER_E | mat::PLASTER_F)
}
pub fn is_stone(m: u8) -> bool {
    matches!(m, mat::STONE | mat::STONE_B | mat::MORTAR)
}

/// Rumore deterministico 0..1 per cella.
pub fn hash3(p: IVec3, seed: u32) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(0x8da6_b343)
        ^ (p.y as u32).wrapping_mul(0xd816_3841)
        ^ (p.z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

fn cell_at(dims: IVec3, i: usize) -> IVec3 {
    let i = i as i32;
    IVec3::new(i % dims.x, (i / dims.x) % dims.y, i / (dims.x * dims.y))
}

/// Cella irregolare che contiene il punto.
pub fn voronoi(p: Vec3, seed: u32) -> IVec3 {
    let b = p.floor().as_ivec3();
    let mut best = (f32::MAX, b);
    for k in 0..27 {
        let q = b + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
        let j = Vec3::new(hash3(q, seed), hash3(q, seed + 1), hash3(q, seed + 2));
        let d = p.distance_squared(q.as_vec3() + j);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

/// Quanti punti della forma vera ci sono lungo il lato di un cubetto.
pub const RES: i32 = 2;

/// Un elenco che le copie condividono finché nessuno ci scrive: chi scrive si fa la sua. Mille strutture uscite da pochi
/// stampi, e le copie che servono al disegno e ai conti in sottofondo, altrimenti riempiono la memoria.
#[derive(Clone, Debug)]
pub struct Shared<T>(Arc<Vec<T>>);
impl<T> From<Vec<T>> for Shared<T> {
    fn from(v: Vec<T>) -> Self {
        Shared(Arc::new(v))
    }
}
impl<T> std::ops::Deref for Shared<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}
impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        Arc::make_mut(&mut self.0)
    }
}

/// Quanto vale un passo di `Form::dist`.
const FINE: f32 = 2.0 / i16::MAX as f32;
fn short(d: f32) -> i16 {
    (d.clamp(-2.0, 2.0) / FINE).round() as i16
}

/// La forma vera di un pezzo, più fine dei cubetti: i cubetti dicono cosa è rotto, questa com'era fatto.
#[derive(Clone)]
pub struct Form {
    dims: IVec3,
    /// Quanti punti ha lungo il lato di un cubetto: di solito `RES`, di più per chi ha dettagli sottili.
    res: i32,
    /// Distanza dalla superficie, in punti: positiva dentro, tra -2 e 2. Vuota se il pezzo è fatto di blocchi squadrati.
    /// Sono la parte più grossa di una zona: a numeri corti (`short`) ne occupano la metà.
    dist: Shared<i16>,
    mats: Shared<u8>,
    /// I cubetti com'erano da interi.
    cells: Shared<u8>,
}
impl Form {
    pub fn res(&self) -> i32 {
        self.res
    }
    /// Fatto di blocchi squadrati: la forma vera sono i cubetti stessi.
    pub fn boxy(&self) -> bool {
        self.dist.is_empty()
    }
    pub fn has(&self, m: u8) -> bool {
        self.cells.contains(&m)
    }
    /// `c` in punti, dall'angolo del pezzo intero.
    pub fn at(&self, c: IVec3) -> (f32, u8) {
        if c.cmplt(IVec3::ZERO).any() || c.cmpge(self.dims).any() {
            return (-2.0, 0);
        }
        if self.boxy() {
            let m = self.cell(c / self.res);
            return (if m == 0 { -0.5 } else { 0.5 }, m);
        }
        let i = (c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize;
        (self.dist[i] as f32 * FINE, self.mats[i])
    }
    /// Quanti cubetti per lato aveva il pezzo intero.
    pub fn span(&self) -> IVec3 {
        self.dims / self.res
    }
    /// Il cubetto `c` quando il pezzo era intero.
    pub fn cell(&self, c: IVec3) -> u8 {
        let d = self.dims / self.res;
        if c.cmplt(IVec3::ZERO).any() || c.cmpge(d).any() {
            return 0;
        }
        self.cells[(c.x + d.x * (c.y + d.y * c.z)) as usize]
    }
}

#[derive(Clone)]
pub struct Grid {
    pub dims: IVec3,
    /// Lato di un cubetto in metri.
    pub size: f32,
    /// Angolo della griglia nel sistema locale del pezzo.
    pub origin: Vec3,
    /// Spostamento verso il pezzo intatto da cui viene: le venature non scivolano quando un pezzo si stacca.
    pub home: Vec3,
    pub cells: Shared<u8>,
    /// Quanto di ogni cubetto è davvero pieno, 0..1. La fisica usa `cells`; da qui esce la superficie liscia.
    dens: Shared<f32>,
    /// Danno accumulato, 0..1 della durezza.
    pub wear: Shared<f32>,
    /// Ammaccature, in cubetti. Vuoto finché niente si piega.
    dent: Vec<Vec3>,
    /// Calore accumulato. Vuoto finché niente si scalda.
    heat: Vec<f32>,
    /// Cubetti che bruciano e secondi che restano loro.
    fire: Vec<(usize, f32)>,
    /// Forma vera, se c'è, e dove comincia questo pezzo dentro di lei (in cubetti).
    pub form: Option<(Arc<Form>, IVec3)>,
    /// Uscito dallo stampo e mai toccato: la sua superficie è uguale a quella dei suoi gemelli.
    mint: bool,
    /// I cubetti tolti da quando qualcuno li conta: servono alla sagoma fisica delle strutture.
    lost: Option<Vec<u32>>,
    /// Viene da una struttura, non da un nemico: la sua carne è viola, anche quando se ne stacca un pezzo.
    pub lair: bool,
    pub count: usize,
    /// Cambia a ogni modifica: la grafica ricostruisce la mesh solo se serve.
    pub rev: u32,
    /// Come `rev`, ma per braci e cenere: cambiano di continuo e possono aspettare.
    pub soot: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub cell: IVec3,
    pub t: f32,
    pub normal: Vec3,
}

/// Scatole con cui la fisica vede al massimo un pezzo sciolto.
const BOXES: usize = 40;
pub const DIRS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

impl Grid {
    /// Riempie il volume min..max (metri, locali) chiedendo il materiale al centro di ogni cubetto.
    pub fn build(min: Vec3, max: Vec3, size: f32, f: impl Fn(Vec3, IVec3) -> u8) -> Grid {
        Grid::filled(min, max, size, |p, c| (f(p, c), 0.0), false)
    }
    /// `quick`: quanto è pieno un cubetto sul bordo si ricava dalla distanza che dà `f`, invece che da ventisette assaggi.
    fn filled(min: Vec3, max: Vec3, size: f32, f: impl Fn(Vec3, IVec3) -> (u8, f32), quick: bool) -> Grid {
        let dims = ((max - min) / size).ceil().as_ivec3().max(IVec3::ONE);
        let n = (dims.x * dims.y * dims.z) as usize;
        let mut g = Grid {
            dims,
            size,
            origin: min,
            home: Vec3::ZERO,
            cells: vec![0; n].into(),
            dens: vec![0.0; n].into(),
            wear: vec![0.0; n].into(),
            dent: vec![],
            heat: vec![],
            fire: vec![],
            form: None,
            mint: false,
            lost: None,
            lair: false,
            count: 0,
            rev: 1,
            soot: 0,
        };
        let (cells, away): (Vec<u8>, Vec<f32>) = (0..n).map(|i| f(g.center(g.cell_of(i)), g.cell_of(i))).unzip();
        g.count = cells.iter().filter(|m| **m != 0).count();
        g.cells = cells.into();
        // Dove passa il bordo conto quanti punti attorno sono pieni: la superficie cade tra un cubetto e l'altro.
        let step = |k: i32| (k % 3 - 1) as f32 * 0.6;
        let edge = |i: usize| {
            let c = g.cell_of(i);
            let solid = g.cells[i] != 0;
            let mixed = (0..27).any(|k| (g.get(c + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1)) != 0) != solid);
            let v = if mixed && quick {
                (0.5 - away[i] / (size * 1.6)).clamp(0.0, 1.0)
            } else if mixed {
                let full = (0..27)
                    .filter(|&k| {
                        let p = g.center(c) + Vec3::new(step(k), step(k / 3), step(k / 9)) * size;
                        f(p, ((p - min) / size).floor().as_ivec3()).0 != 0
                    })
                    .count();
                full as f32 / 27.0
            } else {
                solid as i32 as f32
            };
            if solid { v.max(0.54) } else { v.min(0.46) }
        };
        g.dens = (0..n).map(edge).collect::<Vec<_>>().into();
        g.form = Some((
            Arc::new(Form { dims: g.dims * RES, res: RES, dist: vec![].into(), mats: vec![].into(), cells: g.cells.clone() }),
            IVec3::ZERO,
        ));
        g
    }

    /// Come `build`, ma `f` dà anche la distanza dalla superficie (negativa dentro): la forma vera resta con il pezzo.
    pub fn sculpt(min: Vec3, max: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
        Grid::sculpt_fine(min, max, size, RES, f)
    }
    /// Come `sculpt`, in metà tempo: per le forme che nascono a decine a ogni zona, con distanze che non mentono.
    pub fn sculpt_quick(min: Vec3, max: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
        Grid::sculpt_on(Grid::filled(min, max, size, |p, _| f(p), true), RES, f)
    }
    /// Come `sculpt`, con `res` punti per lato di cubetto: i cubetti, e quindi peso e danni, non cambiano.
    pub fn sculpt_fine(min: Vec3, max: Vec3, size: f32, res: i32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
        Grid::sculpt_on(Grid::build(min, max, size, |p, _| f(p).0), res, f)
    }
    fn sculpt_on(mut g: Grid, res: i32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
        let (min, size) = (g.origin, g.size);
        let dims = g.dims * res;
        let step = size / res as f32;
        let n = (dims.x * dims.y * dims.z) as usize;
        let (mut dist, mut mats) = (Vec::with_capacity(n), Vec::with_capacity(n));
        // a strati su più processori; un cubetto vuoto e lontano da tutto non si guarda da vicino
        let flat = (dims.x * dims.y) as usize;
        let work = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let tall = (dims.z as usize).div_ceil(work).next_multiple_of(res as usize);
        let parts: Vec<(Vec<i16>, Vec<u8>)> = std::thread::scope(|s| {
            let (g, f) = (&g, &f);
            let jobs: Vec<_> = (0..n)
                .step_by((tall * flat).max(1))
                .map(|from| {
                    s.spawn(move || {
                        let cells = (g.dims.x * g.dims.y) as usize;
                        let mut far = vec![false; cells];
                        let to = (from + tall * flat).min(n);
                        let (mut dist, mut mats) = (Vec::with_capacity(to - from), Vec::with_capacity(to - from));
                        for i in from..to {
                            let c = cell_at(dims, i);
                            if i % flat == 0 && c.z % res == 0 {
                                for (k, e) in far.iter_mut().enumerate() {
                                    let c = IVec3::new(k as i32 % g.dims.x, k as i32 / g.dims.x, c.z / res);
                                    *e = g.get(c) == 0 && f(min + (c.as_vec3() + 0.5) * size).1 > size * 2.5;
                                }
                            }
                            if far[(c.x / res + c.y / res * g.dims.x) as usize] {
                                dist.push(short(-2.0));
                                mats.push(0);
                                continue;
                            }
                            let (m, d) = f(min + (c.as_vec3() + 0.5) * step);
                            dist.push(short(-d / step));
                            mats.push(m);
                        }
                        (dist, mats)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (d, m) in parts {
            dist.extend(d);
            mats.extend(m);
        }
        // le punte più sottili di un cubetto non passano per nessun centro, ma si devono poter colpire
        for i in 0..g.cells.len() {
            if g.cells[i] == 0 {
                let c = g.cell_of(i) * res;
                let mut tips = (0..res.pow(3)).map(|k| {
                    let q = c + cell_at(IVec3::splat(res), k as usize);
                    mats[(q.x + dims.x * (q.y + dims.y * q.z)) as usize]
                });
                if tips.any(|m| m == mat::BONE) {
                    g.cells[i] = mat::BONE;
                    g.count += 1;
                }
            }
        }
        // le scaglie lontane da ogni cubetto si vedrebbero senza poterle colpire
        for i in 0..n {
            let c = cell_at(dims, i) / res;
            if mats[i] != 0 && (0..27).all(|k| g.get(c + cell_at(IVec3::splat(3), k) - 1) == 0) {
                (dist[i], mats[i]) = (short(-2.0), 0);
            }
        }
        g.form = Some((Arc::new(Form { dims, res, dist: dist.into(), mats: mats.into(), cells: g.cells.clone() }), IVec3::ZERO));
        g.mint = true;
        g
    }

    /// Un pezzo di nemico: i cubetti di `old`, che decidono peso e danni, e da vedere la forma `new`, con `res` punti
    /// per lato di cubetto. Col vecchio aspetto (`--reale 0`) solo la prima.
    pub fn creature(
        (lo, hi, size): (Vec3, Vec3, f32),
        res: i32,
        old: impl Fn(Vec3) -> (u8, f32) + Sync,
        new: impl Fn(Vec3) -> (u8, f32) + Sync,
    ) -> Grid {
        let mut g = Grid::sculpt(lo, hi, size, old);
        g.tidy();
        if super::model::real() == 0 {
            return g;
        }
        let mut g = Grid::sculpt_fine(lo, hi, size, res, new).weighing(&g);
        g.tidy();
        g.shed();
        g
    }
    /// Toglie dalla forma le briciole rimaste senza cubetti attorno, che si vedrebbero senza poterle colpire.
    pub fn shed(&mut self) {
        let Some((f, off)) = self.form.take() else { return };
        let mut f = Arc::unwrap_or_clone(f);
        let (mut dist, mut mats) = (f.dist.to_vec(), f.mats.to_vec());
        for i in 0..mats.len() {
            let p = cell_at(f.dims, i);
            // la superficie passa fino a un punto più in là: anche lì ci dev'essere un cubetto vicino
            let bare = |o: IVec3| {
                let c = (p + o).div_euclid(IVec3::splat(f.res));
                (0..27).all(|k| self.get(c + cell_at(IVec3::splat(3), k) - 1) == 0)
            };
            if mats[i] != 0 && [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].into_iter().any(bare) {
                (dist[i], mats[i]) = (short(-2.0), 0);
            }
        }
        (f.dist, f.mats) = (dist.into(), mats.into());
        // ciò che `tidy` ha tolto non c'è mai stato: se no lì si vedrebbe una ferita fresca
        f.cells = self.cells.clone().into();
        self.form = Some((Arc::new(f), off));
    }
    /// Stessa forma da vedere, ma i cubetti sono quelli di `sim`: peso, resistenza e danni restano i suoi. Dove la forma
    /// sporge da lui restano i cubetti propri, se no lì ci sarebbe un buco.
    pub fn weighing(mut self, sim: &Grid) -> Grid {
        assert_eq!(self.dims, sim.dims);
        for i in 0..self.cells.len() {
            if sim.cells[i] != 0 {
                self.cells[i] = sim.cells[i];
                self.dens[i] = sim.dens[i];
            }
        }
        self.count = self.cells.iter().filter(|c| **c != 0).count();
        if let Some((f, _)) = &mut self.form {
            Arc::make_mut(f).cells = self.cells.clone();
        }
        self
    }

    /// Rifinisce la superficie di un pezzo fatto a cubetti, senza cambiare un solo cubetto: peso, urti e rotture restano
    /// gli stessi. `f` riceve punto e materia e dice quanto la superficie rientra lì, in metri (negativo = sporge), e
    /// con che materia si vede (0 = la sua).
    pub fn relief(mut self, f: impl Fn(Vec3, u8) -> (f32, u8)) -> Grid {
        let dims = self.dims * RES;
        let step = self.size / RES as f32;
        let n = (dims.x * dims.y * dims.z) as usize;
        let (mut dist, mut mats) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let c = cell_at(dims, i);
            let cell = c / RES;
            // quanto è piena la zona attorno al punto: mezzo pieno è la superficie, e gli spigoli vengono smussati
            let near = (c - cell * RES) * 2 - 1;
            let (mut full, mut best, mut m) = (0.0f32, 0.0f32, 0u8);
            for k in 0..8 {
                let away = IVec3::new(k & 1, k >> 1 & 1, k >> 2);
                let w = 0.75f32.powi(3 - away.element_sum()) * 0.25f32.powi(away.element_sum());
                let v = self.get(cell + near * away);
                if v != 0 {
                    full += w;
                    if w > best {
                        (best, m) = (w, v);
                    }
                }
            }
            if m == 0 {
                dist.push(short(-2.0));
                mats.push(0);
                continue;
            }
            let (inset, look) = f(self.origin + (c.as_vec3() + 0.5) * step, m);
            let deep = if full > 0.999 { 1.5 } else { full * 2.0 - 1.0 };
            let d = (deep - inset / step).clamp(-2.0, 2.0);
            dist.push(short(d));
            mats.push(if d <= 0.0 {
                0
            } else if look != 0 && full < 0.999 {
                look
            } else {
                m
            });
        }
        self.form = Some((Arc::new(Form { dims, res: RES, dist: dist.into(), mats: mats.into(), cells: self.cells.clone() }), IVec3::ZERO));
        self
    }

    /// Toglie dallo stampo i frammenti che non toccano il pezzo più grande.
    pub fn tidy(&mut self) {
        for i in self.components().into_iter().skip(1).flatten() {
            self.remove(i);
        }
        self.rev = 1;
    }
    /// Da quale stampo esce, se è ancora identico all'originale.
    pub fn twin(&self) -> Option<usize> {
        let (f, at) = self.form.as_ref()?;
        // due fette dello stesso stampo sono diverse: conta anche da dove vengono
        let from = (at.x + 509 * (at.y + 509 * at.z)) as usize;
        (self.mint && self.rev == 1 && self.soot == 0).then_some(Arc::as_ptr(f) as usize ^ from << 44)
    }
    /// La stessa forma, più grande o più piccola: i cubetti crescono con lei.
    pub fn scaled(&self, k: f32) -> Grid {
        let mut g = self.clone();
        (g.size, g.origin, g.home) = (g.size * k, g.origin * k, g.home * k);
        // uno stampo suo: la superficie non è quella dell'originale
        g.form = g.form.map(|(f, at)| {
            (Arc::new(Form { dims: f.dims, res: f.res, dist: f.dist.clone(), mats: f.mats.clone(), cells: f.cells.clone() }), at)
        });
        g
    }
    /// Diventa `to`, che ha la stessa griglia, tranne i cubetti `keep`: quelli restano com'erano, coi loro danni.
    pub fn recast(&mut self, to: &Grid, keep: &[bool]) {
        debug_assert_eq!(self.dims, to.dims);
        for (i, _) in keep.iter().enumerate().filter(|k| !k.1) {
            (self.cells[i], self.dens[i], self.wear[i]) = (to.cells[i], to.dens[i], to.wear[i]);
            if !self.heat.is_empty() {
                self.heat[i] = 0.0;
            }
        }
        self.fire.retain(|f| keep[f.0]);
        self.count = self.cells.iter().filter(|m| **m != 0).count();
        self.form = to.form.clone();
        self.rev += 1;
    }
    /// Diventa tutto di sale, conservando i danni che ha.
    pub fn petrify(&mut self) {
        self.cells.iter_mut().filter(|m| **m != 0).for_each(|m| *m = mat::SALT);
        self.fire.clear();
        self.rev += 1;
        self.soot += 1;
    }
    /// Fa di questo pezzo uno stampo a sé: le sue copie intatte condivideranno la superficie.
    pub fn stamp(mut self) -> Grid {
        (self.mint, self.rev, self.soot) = (true, 1, 0);
        self
    }

    /// Pienezza con i danni: sopra 0.5 è dentro. L'usura è continua, quindi i crateri non sono a gradini.
    pub fn density(&self, c: IVec3) -> f32 {
        self.idx(c).map_or(0.0, |i| self.dens[i].min(1.0 - 0.5 * self.wear[i].min(2.0)))
    }

    pub fn idx(&self, c: IVec3) -> Option<usize> {
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all())
            .then(|| (c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize)
    }
    /// Danno accumulato da un cubetto ancora attaccato.
    pub fn hurt(&self, c: IVec3) -> f32 {
        self.idx(c).map_or(0.0, |i| self.wear[i])
    }
    /// Spostamento della superficie dove il metallo è ammaccato, in cubetti.
    pub fn bent(&self, c: IVec3) -> Vec3 {
        if self.dent.is_empty() { Vec3::ZERO } else { self.idx(c).map_or(Vec3::ZERO, |i| self.dent[i]) }
    }
    /// Cubetti diversi da `old`, che deve avere la stessa misura.
    pub fn changes(&self, old: &Grid) -> Vec<usize> {
        let dents = self.dent.len() == old.dent.len();
        (0..self.cells.len())
            .filter(|&i| {
                self.cells[i] != old.cells[i]
                    || self.wear[i] != old.wear[i]
                    || if dents { !self.dent.is_empty() && self.dent[i] != old.dent[i] } else { self.cells[i] != 0 }
            })
            .collect()
    }
    /// Quanti cubetti stanno bruciando.
    pub fn embers(&self) -> usize {
        self.fire.len()
    }
    pub fn burning(&self) -> bool {
        !self.fire.is_empty()
    }
    pub fn matter(&self, i: usize) -> Matter {
        matter::of(self.cells[i])
    }
    /// La materia più presente; un albero è di legno, anche se ha più foglie.
    pub fn main(&self) -> u8 {
        let mut n = [0usize; 256];
        self.solid().for_each(|i| n[self.cells[i] as usize] += 1);
        if (1..=255u8).any(|m| n[m as usize] > 0 && matter::firm(m)) {
            (1..=255u8).filter(|&m| !matter::firm(m)).for_each(|m| n[m as usize] = 0);
        }
        (1..256).max_by_key(|&m| n[m]).unwrap() as u8
    }
    pub fn matter_of_main(&self) -> Matter {
        matter::of(self.main())
    }
    /// Peso in kg.
    pub fn mass(&self) -> f32 {
        self.solid().map(|i| self.matter(i).density).sum::<f32>() * self.size.powi(3)
    }
    pub fn cell_of(&self, i: usize) -> IVec3 {
        cell_at(self.dims, i)
    }
    pub fn get(&self, c: IVec3) -> u8 {
        self.idx(c).map_or(0, |i| self.cells[i])
    }
    pub fn center(&self, c: IVec3) -> Vec3 {
        self.origin + (c.as_vec3() + 0.5) * self.size
    }
    pub fn solid(&self) -> impl Iterator<Item = usize> + '_ {
        self.cells.iter().enumerate().filter(|(_, m)| **m != 0).map(|(i, _)| i)
    }
    /// I cubetti pieni dentro un cubo di mezzo lato `r` attorno a `p` (coordinate locali).
    pub fn around(&self, p: Vec3, r: f32) -> impl Iterator<Item = usize> + '_ {
        let lo = ((p - r - self.origin) / self.size).floor().as_ivec3().clamp(IVec3::ZERO, self.dims);
        let hi = ((p + r - self.origin) / self.size).ceil().as_ivec3().clamp(IVec3::ZERO, self.dims);
        let row = move |y, z| (lo.x..hi.x).map(move |x| IVec3::new(x, y, z));
        (lo.z..hi.z)
            .flat_map(move |z| (lo.y..hi.y).flat_map(move |y| row(y, z)))
            .map(|c| (c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize)
            .filter(|&i| self.cells[i] != 0)
    }
    pub fn count_of(&self, f: impl Fn(u8, Vec3) -> bool) -> usize {
        self.solid().filter(|&i| f(self.cells[i], self.center(self.cell_of(i)))).count()
    }
    pub fn remove(&mut self, i: usize) -> u8 {
        let m = std::mem::take(&mut self.cells[i]);
        if m != 0 {
            self.count -= 1;
            if let Some(l) = &mut self.lost {
                l.push(i as u32);
            }
            self.wear[i] = self.wear[i].max(1.5);
            self.rev += 1;
        }
        m
    }
    pub fn centroid(&self) -> Vec3 {
        // si sommano gli indici, fila per fila: rifare le coordinate di ogni cubetto costava dieci volte tanto
        let (nx, ny) = (self.dims.x as usize, self.dims.y as usize);
        let (mut sum, mut n) = ([0u64; 3], 0u64);
        for (r, row) in self.cells.chunks_exact(nx.max(1)).enumerate() {
            let (mut here, mut xs) = (0u64, 0u64);
            for (x, _) in row.iter().enumerate().filter(|c| *c.1 != 0) {
                here += 1;
                xs += x as u64;
            }
            sum[0] += xs;
            sum[1] += here * (r % ny) as u64;
            sum[2] += here * (r / ny) as u64;
            n += here;
        }
        if n == 0 {
            return Vec3::ZERO;
        }
        let mean = Vec3::from(sum.map(|s| (s as f64 / n as f64) as f32));
        self.origin + (mean + 0.5) * self.size
    }

    /// Primo cubetto pieno lungo il raggio (coordinate locali, direzione normalizzata).
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<RayHit> {
        let hi = self.origin + self.dims.as_vec3() * self.size;
        let inv = d.map(|v| if v.abs() < 1e-7 { 1e7_f32.copysign(v) } else { 1.0 / v });
        let (a, b) = ((self.origin - o) * inv, (hi - o) * inv);
        let (near, far) = (a.min(b), a.max(b));
        let enter = near.max_element().max(0.0);
        if enter > far.min_element().min(max) {
            return None;
        }
        let mut normal = if near.x >= near.y && near.x >= near.z {
            Vec3::X * -d.x.signum()
        } else if near.y >= near.z {
            Vec3::Y * -d.y.signum()
        } else {
            Vec3::Z * -d.z.signum()
        };
        let p = (o + d * (enter + 1e-4) - self.origin) / self.size;
        let mut c = p.floor().as_ivec3().clamp(IVec3::ZERO, self.dims - 1);
        let step = d.signum().as_ivec3();
        let delta = (inv * self.size).abs();
        let bound = self.origin + (c + step.max(IVec3::ZERO)).as_vec3() * self.size;
        let mut tm = (bound - o) * inv;
        let mut t = enter;
        loop {
            match self.idx(c) {
                None => return None,
                Some(i) if self.cells[i] != 0 => return Some(RayHit { cell: c, t, normal }),
                _ => {}
            }
            let ax = if tm.x < tm.y && tm.x < tm.z {
                0
            } else if tm.y < tm.z {
                1
            } else {
                2
            };
            t = tm[ax];
            if t > max {
                return None;
            }
            c[ax] += step[ax];
            tm[ax] += delta[ax];
            normal = Vec3::ZERO;
            normal[ax] = -(step[ax] as f32);
        }
    }

    /// Scava una sfera, qualunque sia la durezza. Restituisce i cubetti saltati (posizione locale, materia).
    pub fn carve(&mut self, center: Vec3, radius: f32, power: f32) -> Vec<(Vec3, u8)> {
        self.strike(center, Vec3::ZERO, radius, power, 99.0)
    }

    /// Un colpo, in coordinate locali; `push` è la spinta. Ogni materia lo prende a modo suo: vedi `matter::Break`.
    pub fn strike(&mut self, center: Vec3, push: Vec3, radius: f32, power: f32, pierce: f32) -> Vec<(Vec3, u8)> {
        let reach = radius * 2.6;
        let lo = ((center - reach - self.origin) / self.size).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((center + reach - self.origin) / self.size).ceil().as_ivec3().min(self.dims);
        let mut out = Vec::new();
        let mut any = false;
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let c = IVec3::new(x, y, z);
                    let i = self.idx(c).unwrap();
                    let m = self.cells[i];
                    if m == 0 {
                        continue;
                    }
                    let mt = matter::of(m);
                    let p = self.center(c);
                    let d = p - center;
                    let far = match mt.kind {
                        Break::Splinter => {
                            // lungo la vena il danno corre, di traverso si ferma
                            let g = grain(m);
                            let along = d.dot(g);
                            ((d - g * along) * 1.25 + g * along * 0.42).length()
                        }
                        Break::Shatter => d.length() * 0.7,
                        _ => d.length(),
                    };
                    let mut gone = false;
                    if mt.kind == Break::Bend && push != Vec3::ZERO {
                        let k = d.length() / (radius * 1.7);
                        if k < 1.0 {
                            if self.dent.is_empty() {
                                self.dent = vec![Vec3::ZERO; self.cells.len()];
                            }
                            any = true;
                            // spinta larga e morbida: la lamiera si imbarca attorno al punto colpito
                            self.dent[i] += push * (0.006 * power / self.size) * (1.0 - k * k).powi(2);
                            gone = self.dent[i].length() * self.size > TEAR * (0.85 + 0.3 * hash3(c, 9));
                        }
                    }
                    let k = far / radius + (hash3(c, 7) - 0.5) * 0.35;
                    if k < 1.0 {
                        any = true;
                        self.wear[i] += power * (1.0 - k * k) * matter::bite(pierce, mt.hard) / mt.tough;
                        gone |= self.wear[i] >= 1.0;
                    }
                    if gone {
                        self.remove(i);
                        out.push((p, m));
                    }
                }
            }
        }
        // un colpo che non tocca niente non deve far rifare né i conti né la superficie
        self.rev += any as u32;
        out
    }

    /// Un colpo su una placca passa a ciò che la regge: ogni cubetto che la tocca si logora secondo la sua tenacia, e
    /// quando ha ceduto tutto la placca resta sciolta e viene via intera. Restituisce i cubetti che cedono.
    pub fn unpeg(&mut self, at: Vec3, reach: f32, blow: f32) -> Vec<(Vec3, u8)> {
        const SIDES: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
        let far = |g: &Self, i: usize| g.center(g.cell_of(i)).distance(at);
        let hit = self.around(at, reach).filter(|&i| self.cells[i] == mat::PLATE).min_by(|&a, &b| far(self, a).total_cmp(&far(self, b)));
        let Some(hit) = hit.filter(|&i| far(self, i) < reach) else { return vec![] };
        let (mut plate, mut pegs) = (HashSet::from([hit]), HashSet::new());
        let mut todo = vec![hit];
        while let Some(i) = todo.pop() {
            let c = self.cell_of(i);
            for j in SIDES.iter().filter_map(|d| self.idx(c + *d)) {
                match self.cells[j] {
                    0 => {}
                    mat::PLATE => {
                        if plate.insert(j) {
                            todo.push(j);
                        }
                    }
                    _ => _ = pegs.insert(j),
                }
            }
        }
        let mut out = vec![];
        for i in pegs {
            self.wear[i] += blow / matter::of(self.cells[i]).tough;
            if self.wear[i] >= 1.0 {
                out.push((self.center(self.cell_of(i)), self.cells[i]));
                self.remove(i);
            }
        }
        self.rev += 1;
        // l'ordine non deve dipendere dalla tabella: chi gioca insieme deve vedere le stesse cose
        out.sort_by(|a, b| a.0.to_array().partial_cmp(&b.0.to_array()).unwrap());
        out
    }

    /// Crepe attorno a un colpo: indeboliscono i blocchi vicini e restituiscono quelli che si staccano interi.
    /// I confini dei blocchi sono sempre gli stessi, quindi i colpi si sommano.
    pub fn cracks(&mut self, center: Vec3, reach: f32, power: f32, pierce: f32) -> Vec<Vec<usize>> {
        let wide = reach * 2.2 + 0.4;
        let lo = ((center - wide - self.origin) / self.size).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((center + wide - self.origin) / self.size).ceil().as_ivec3().min(self.dims);
        let mut map: std::collections::BTreeMap<[i32; 4], Vec<usize>> = Default::default();
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let i = self.idx(IVec3::new(x, y, z)).unwrap();
                    if self.cells[i] != 0
                        && matches!(self.matter(i).kind, Break::Chunk | Break::Shatter | Break::Splinter)
                    {
                        map.entry(self.block(i, true)).or_default().push(i);
                    }
                }
            }
        }
        if map.is_empty() {
            return vec![];
        }
        let mut out = vec![];
        for cells in map.into_values() {
            let mt = self.matter(cells[0]);
            let n = cells.len() as f32;
            let mid = cells.iter().map(|&i| self.center(self.cell_of(i))).sum::<Vec3>() / n;
            // il vetro si crepa molto più lontano
            let far = reach
                * match mt.kind {
                    Break::Shatter => 2.2,
                    Break::Splinter => 0.75,
                    _ => 1.0,
                };
            let fall = 1.0 - mid.distance(center) / far;
            if fall <= 0.0 {
                continue;
            }
            let hurt = 0.35 * power * fall * matter::bite(pierce, mt.hard) / mt.tough;
            let mut sum = 0.0;
            for &i in &cells {
                self.wear[i] = (self.wear[i] + hurt).min(0.95).max(self.wear[i]);
                sum += self.wear[i];
            }
            if sum / n > 0.6 {
                out.push(cells);
            }
        }
        self.rev += 1;
        out
    }

    /// A quale blocco appartiene un cubetto quando la materia si spacca. `fine` = i mattoni uno per uno.
    fn block(&self, i: usize, fine: bool) -> [i32; 4] {
        let (m, c) = (self.cells[i], self.cell_of(i));
        if fine && is_stone(m) {
            let row = c.y.div_euclid(5);
            return [(c.x + (row & 1) * 5).div_euclid(10), row, c.z.div_euclid(12), 1];
        }
        let mt = matter::of(m);
        let mut p = self.center(c) + self.home;
        if mt.kind == Break::Splinter {
            // schegge lunghe cinque volte la larghezza
            let g = grain(m);
            p -= g * p.dot(g) * 0.8;
        }
        let b = voronoi(p / mt.block, 77);
        [b.x, b.y, b.z, 2 + mt.kind as i32]
    }

    /// Spacca i cubetti indicati secondo la loro materia.
    pub fn fracture(&self, cells: &[usize], fine: bool) -> Vec<Vec<usize>> {
        let mut map: std::collections::BTreeMap<[i32; 4], Vec<usize>> = Default::default();
        for &i in cells {
            map.entry(self.block(i, fine)).or_default().push(i);
        }
        map.into_values().collect()
    }

    /// Divide i cubetti indicati in blocchi grossi circa `side` metri, dalle facce storte; ognuno è tutto attaccato.
    pub fn split_by(&self, cells: &[usize], side: f32) -> Vec<Vec<usize>> {
        let mut map: std::collections::BTreeMap<[i32; 3], Vec<usize>> = Default::default();
        for &i in cells {
            let b = voronoi((self.center(self.cell_of(i)) + self.home) / side, 78);
            map.entry(b.to_array()).or_default().push(i);
        }
        map.into_values().flat_map(|c| self.extract_parts(&c)).collect()
    }
    /// Come `split_by`, ma in pezzi di misure diverse: un blocco grosso circa `side` può spaccarsi ancora a metà, e la metà
    /// in quarti. `fine` dice con che probabilità, punto per punto: alta dove è arrivata la botta, bassa lontano.
    pub fn shatter(&self, cells: &[usize], side: f32, fine: impl Fn(Vec3) -> f32) -> Vec<Vec<usize>> {
        let mut map: std::collections::BTreeMap<[i32; 4], Vec<usize>> = Default::default();
        for &i in cells {
            let p = self.center(self.cell_of(i));
            let (mut key, mut size) = ([0; 4], side);
            for level in 0..3 {
                let b = voronoi((p + self.home) / size, 78 + level * 5);
                key = [level as i32, b.x, b.y, b.z];
                let mid = (b.as_vec3() + 0.5) * size - self.home;
                if level == 2 || hash3(b, 91 + level) > fine(mid) {
                    break;
                }
                size *= 0.45;
            }
            map.entry(key).or_default().push(i);
        }
        map.into_values().flat_map(|c| self.extract_parts(&c)).collect()
    }
    /// In pezzi della misura che `want` chiede punto per punto, mai più grandi di `top`: un blocco troppo grosso per dov'è si
    /// divide ancora.
    pub fn grade(&self, cells: &[usize], top: f32, want: impl Fn(Vec3) -> f32) -> Vec<Vec<usize>> {
        let mut map: std::collections::BTreeMap<[i32; 4], Vec<usize>> = Default::default();
        for &i in cells {
            let p = self.center(self.cell_of(i));
            let (mut key, mut size) = ([0; 4], top);
            for level in 0..6 {
                let b = voronoi((p + self.home) / size, 78 + level * 5);
                key = [level as i32, b.x, b.y, b.z];
                let mid = (b.as_vec3() + 0.5) * size - self.home;
                // il muro vero non è uguale dappertutto: un blocco regge più di quello accanto
                if size <= want(mid) * (0.7 + 0.9 * hash3(b, 91 + level)) {
                    break;
                }
                size *= 0.62;
            }
            map.entry(key).or_default().push(i);
        }
        map.into_values().flat_map(|c| self.extract_parts(&c)).collect()
    }
    /// I gruppi attaccati per una faccia fra i soli cubetti indicati.
    pub fn extract_parts(&self, cells: &[usize]) -> Vec<Vec<usize>> {
        // un segno per casella: con un insieme, un muro intero costava dieci volte tanto
        let mut inside = vec![false; self.cells.len()];
        cells.iter().for_each(|&i| inside[i] = true);
        let mut out = vec![];
        for &s in cells {
            if !std::mem::take(&mut inside[s]) {
                continue;
            }
            let (mut comp, mut k) = (vec![s], 0);
            while k < comp.len() {
                let c = self.cell_of(comp[k]);
                k += 1;
                comp.extend(DIRS.iter().filter_map(|d| self.idx(c + *d).filter(|j| std::mem::take(&mut inside[*j]))));
            }
            out.push(comp);
        }
        out
    }

    // ------------------------------------------------------------- scorrere

    /// La sabbia scende di un cubetto. Restituisce gli spostamenti (da, a): vuoto quando si è fermata.
    pub fn flow(&mut self) -> Vec<(IVec3, IVec3)> {
        let mut out = vec![];
        if !self.cells.contains(&mat::EARTH) {
            return out;
        }
        for y in 1..self.dims.y {
            for z in 0..self.dims.z {
                for x in 0..self.dims.x {
                    let c = IVec3::new(x, y, z);
                    let i = self.idx(c).unwrap();
                    if self.cells[i] != mat::EARTH {
                        continue;
                    }
                    let free = |c: IVec3| self.idx(c).is_some_and(|i| self.cells[i] == 0);
                    let down = c - IVec3::Y;
                    let to = if free(down) {
                        Some(down)
                    } else if self.wear[i] > 0.05 {
                        // smossa: frana di lato se il pendio è troppo ripido
                        let turn = (hash3(c, self.rev) * 4.0) as usize;
                        let side = [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z];
                        (0..4)
                            .map(|k| side[(k + turn) % 4])
                            .find_map(|s| (free(c + s) && free(down + s)).then_some(down + s))
                    } else {
                        None
                    };
                    if let Some(t) = to {
                        let j = self.idx(t).unwrap();
                        self.cells.swap(i, j);
                        (self.dens[i], self.dens[j]) = (0.0, 1.0);
                        (self.wear[i], self.wear[j]) = (0.0, 0.1);
                        out.push((c, t));
                    }
                }
            }
        }
        self.rev += !out.is_empty() as u32;
        out
    }
    /// Smuove la sabbia attorno a un punto: da lì in poi può franare.
    /// Vero se ce n'era.
    pub fn loosen(&mut self, center: Vec3, radius: f32) -> bool {
        let lo = ((center - radius - self.origin) / self.size).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((center + radius - self.origin) / self.size).ceil().as_ivec3().min(self.dims);
        let mut any = false;
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let i = self.idx(IVec3::new(x, y, z)).unwrap();
                    if self.cells[i] == mat::EARTH && self.center(IVec3::new(x, y, z)).distance(center) < radius {
                        self.wear[i] = self.wear[i].max(0.1);
                        any = true;
                    }
                }
            }
        }
        any
    }

    // --------------------------------------------------------------- fuoco

    /// Scalda attorno a un punto. Vero se qualcosa ha preso fuoco.
    pub fn warm(&mut self, center: Vec3, radius: f32, heat: f32) -> bool {
        let before = self.fire.len();
        let lo = ((center - radius - self.origin) / self.size).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((center + radius - self.origin) / self.size).ceil().as_ivec3().min(self.dims);
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let c = IVec3::new(x, y, z);
                    // quasi tutto è vuoto o non brucia: lo si scarta prima di fare i conti
                    if !self.idx(c).is_some_and(|i| self.cells[i] != 0 && self.matter(i).ignite != 0.0) {
                        continue;
                    }
                    let k = 1.0 - self.center(c).distance(center) / radius;
                    if k > 0.0 {
                        self.scald(c, heat * k);
                    }
                }
            }
        }
        self.fire.len() > before
    }
    fn scald(&mut self, c: IVec3, q: f32) {
        let Some(i) = self.idx(c) else { return };
        let mt = self.matter(i);
        if self.cells[i] == 0 || mt.ignite == 0.0 {
            return;
        }
        if self.heat.is_empty() {
            self.heat = vec![0.0; self.cells.len()];
        }
        self.heat[i] += q;
        if self.heat[i] >= mt.ignite {
            self.soot += 1;
            if mt.burn == 0.0 {
                self.cells[i] = mat::SCORCH;
                return;
            }
            self.cells[i] = mat::EMBER;
            self.fire.push((i, mt.burn * (0.6 + 0.8 * hash3(c, 31))));
        }
    }
    /// Fa avanzare il fuoco: si propaga, soprattutto in su, e lascia carbone o niente.
    /// Restituisce dove far vedere le fiamme e se si è consumato qualcosa.
    /// `spread`: quanto in fretta passa ai cubetti vicini.
    pub fn burn(&mut self, dt: f32, spread: f32) -> (Vec<Vec3>, bool) {
        let mut flames = vec![];
        let mut eaten = false;
        let every = self.fire.len() / 10 + 1;
        for (k, (i, t)) in std::mem::take(&mut self.fire).into_iter().enumerate() {
            if self.cells[i] != mat::EMBER {
                continue; // un colpo l'ha già tolto
            }
            let c = self.cell_of(i);
            for d in DIRS {
                let rate = [0.2, 0.55, 2.0][(d.y + 1) as usize];
                self.scald(c + d, rate * spread * dt);
            }
            if (k + self.soot as usize) % every == 0 {
                flames.push(self.center(c));
            }
            if t > dt {
                self.fire.push((i, t - dt));
            } else {
                eaten = true;
                self.soot += 1;
                if hash3(c, 33) < 0.35 {
                    self.cells[i] = mat::COAL;
                    self.wear[i] = 0.4;
                } else {
                    self.remove(i);
                    self.rev -= 1;
                }
            }
        }
        (flames, eaten)
    }

    /// I cubetti tolti dall'ultima volta che è stato chiesto. La prima volta comincia a contarli.
    pub fn lost(&mut self) -> Vec<u32> {
        self.lost.replace(vec![]).unwrap_or_default()
    }
    /// Solo i cubetti e la loro usura, senza forma vera: quanto basta ai conti sulla stabilità, e costa poco copiarlo.
    pub fn bones(&self) -> Grid {
        Grid {
            cells: self.cells.clone(),
            dens: vec![].into(),
            wear: self.wear.clone(),
            dent: vec![],
            heat: vec![],
            fire: vec![],
            form: None,
            lost: None,
            lair: false,
            origin: self.origin,
            home: self.home,
            dims: self.dims,
            size: self.size,
            mint: false,
            count: self.count,
            rev: self.rev,
            soot: self.soot,
        }
    }

    /// Come `components`, ma contando solo ciò che regge: le foglie non tengono insieme due rami.
    pub fn limbs(&self) -> Vec<Vec<usize>> {
        if self.solid().all(|i| matter::firm(self.cells[i])) {
            return self.components();
        }
        let mut g = self.bones();
        g.solid().filter(|&i| !matter::firm(g.cells[i])).collect::<Vec<_>>().into_iter().for_each(|i| _ = g.remove(i));
        g.components()
    }

    /// Gruppi di cubetti attaccati per una faccia, dal più grande.
    pub fn components(&self) -> Vec<Vec<usize>> {
        // si uniscono file intere di cubetti pieni, non un cubetto per volta: è il conto che ogni colpo rifà
        let (nx, ny) = (self.dims.x as usize, self.dims.y as usize);
        let mut runs: Vec<(usize, usize)> = vec![];
        let mut up: Vec<u32> = vec![];
        // dove cominciano i tratti di ogni fila
        let mut rows: Vec<usize> = Vec::with_capacity(ny * self.dims.z as usize + 1);
        fn root(up: &mut [u32], mut k: u32) -> u32 {
            while up[k as usize] != k {
                up[k as usize] = up[up[k as usize] as usize];
                k = up[k as usize];
            }
            k
        }
        for (r, row) in self.cells.chunks_exact(nx.max(1)).enumerate() {
            let first = runs.len();
            rows.push(first);
            let mut x = 0;
            while let Some(k) = row[x..].iter().position(|m| *m != 0) {
                let lo = x + k;
                x = row[lo..].iter().position(|m| *m == 0).map_or(nx, |k| lo + k);
                up.push(runs.len() as u32);
                runs.push((lo, x));
            }
            for (by, ok) in [(1, r % ny > 0), (ny, r >= ny)] {
                if !ok {
                    continue;
                }
                let (mut i, end) = (rows[r - by], rows[r - by + 1]);
                for j in first..runs.len() {
                    let (lo, hi) = runs[j];
                    while i < end && runs[i].1 <= lo {
                        i += 1;
                    }
                    let mut k = i;
                    while k < end && runs[k].0 < hi {
                        // comanda sempre il tratto più vecchio, così i pezzi escono nell'ordine in cui si incontrano
                        let (a, b) = (root(&mut up, k as u32), root(&mut up, j as u32));
                        up[a.max(b) as usize] = a.min(b);
                        k += 1;
                    }
                }
            }
        }
        rows.push(runs.len());
        let mut out: Vec<Vec<usize>> = Vec::new();
        let mut place = vec![usize::MAX; runs.len()];
        for r in 0..rows.len() - 1 {
            for j in rows[r]..rows[r + 1] {
                let a = root(&mut up, j as u32) as usize;
                if place[a] == usize::MAX {
                    place[a] = out.len();
                    out.push(vec![]);
                }
                out[place[a]].extend(r * nx + runs[j].0..r * nx + runs[j].1);
            }
        }
        out.sort_by_key(|c| std::cmp::Reverse(c.len()));
        out
    }

    /// I rimasugli che un danno lascia attaccati: lame sottili e punte dove prima c'era spessore, e isolotti più
    /// piccoli di `least` metri cubi. Ciò che era sottile da intero (lastre, fili, assi) non conta.
    pub fn scraps(&self, least: f32) -> Vec<usize> {
        // chi se n'è andato lascia l'usura al massimo: da lì si sa com'era il pezzo
        const GONE: f32 = 1.5;
        let was = |c: IVec3| self.idx(c).is_some_and(|i| self.cells[i] != 0 || self.wear[i] >= GONE);
        let lost = |c: IVec3| self.idx(c).is_some_and(|i| self.cells[i] == 0 && self.wear[i] >= GONE);
        let mut left: Vec<bool> = self.cells.iter().map(|&m| m != 0).collect();
        // vero se `c` sta in almeno un cubo pieno di due per lato
        let thick = |c: IVec3, on: &dyn Fn(IVec3) -> bool| {
            (0..8).any(|k| {
                let low = c - IVec3::new(k & 1, k >> 1 & 1, k >> 2);
                (0..8).all(|j| on(low + IVec3::new(j & 1, j >> 1 & 1, j >> 2)))
            })
        };
        // solo attorno ai buchi: il resto è com'era
        let edge: Vec<usize> = self
            .solid()
            .filter(|&i| {
                let c = self.cell_of(i);
                let near = (0..27).any(|k| lost(c + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1));
                // il ferro strappato resta fuori apposta, la sabbia si sistema da sola
                near && self.matter(i).kind != Break::Bend && self.cells[i] != mat::EARTH
            })
            .collect();
        let mut out = vec![];
        for &i in &edge {
            let c = self.cell_of(i);
            if thick(c, &was) && !thick(c, &|q| self.get(q) != 0) {
                out.push(i);
            }
        }
        out.iter().for_each(|&i| left[i] = false);
        // le punte: un cubetto appeso a uno solo, dove prima ne aveva attorno almeno tre
        for _ in 0..3 {
            for &i in &edge {
                let c = self.cell_of(i);
                let on = DIRS.iter().filter(|d| self.idx(c + **d).is_some_and(|j| left[j])).count();
                if left[i] && on <= 1 && DIRS.iter().filter(|d| was(c + **d)).count() >= 3 {
                    left[i] = false;
                    out.push(i);
                }
            }
        }
        let few = (least / self.size.powi(3)) as usize;
        let mut seen = left.iter().map(|on| !on).collect::<Vec<_>>();
        for s in 0..seen.len() {
            if std::mem::replace(&mut seen[s], true) {
                continue;
            }
            let (mut comp, mut k, mut cut) = (vec![s], 0, false);
            while k < comp.len() {
                let c = self.cell_of(comp[k]);
                k += 1;
                for d in DIRS {
                    let Some(j) = self.idx(c + d) else { continue };
                    cut |= !left[j] && was(c + d);
                    if !std::mem::replace(&mut seen[j], true) {
                        comp.push(j);
                    }
                }
            }
            if cut && comp.len() <= few {
                out.extend(comp);
            }
        }
        out
    }

    /// Toglie i cubetti indicati e li restituisce come griglia a sé, nello stesso sistema locale.
    pub fn extract(&mut self, cells: &[usize]) -> Grid {
        let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
        for &i in cells {
            let c = self.cell_of(i);
            lo = lo.min(c);
            hi = hi.max(c);
        }
        let dims = hi - lo + 1;
        let n = (dims.x * dims.y * dims.z) as usize;
        let mut g = Grid {
            dims,
            size: self.size,
            origin: self.origin + lo.as_vec3() * self.size,
            home: self.home,
            form: self.form.as_ref().map(|(f, at)| (f.clone(), *at + lo)),
            cells: vec![].into(),
            dens: vec![].into(),
            wear: vec![].into(),
            dent: vec![],
            heat: vec![],
            fire: vec![],
            mint: false,
            lost: None,
            lair: self.lair,
            count: 0,
            rev: 1,
            soot: 0,
        };
        // si riempiono qui e si consegnano alla fine: un nemico che muore passa di qui dieci volte in un istante
        let (mut full, mut dens, mut wear) = (vec![0u8; n], Vec::with_capacity(n), Vec::with_capacity(n));
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let row = (self.dims.x * (y + self.dims.y * z)) as usize;
                for i in row + lo.x as usize..=row + hi.x as usize {
                    // il vuoto attorno tiene la sua sfumatura; ciò che resta di là dal taglio no
                    let (d, w) = if self.cells[i] == 0 {
                        (self.dens[i].min(1.0 - 0.5 * self.wear[i].min(2.0)).min(0.46), self.wear[i])
                    } else {
                        (0.0, 1.5)
                    };
                    dens.push(d);
                    wear.push(w);
                }
            }
        }
        for &i in cells {
            let j = g.idx(self.cell_of(i) - lo).unwrap();
            dens[j] = self.dens[i];
            wear[j] = self.wear[i];
            if !self.dent.is_empty() {
                g.dent.resize(n, Vec3::ZERO);
                g.dent[j] = self.dent[i];
            }
            if !self.heat.is_empty() {
                g.heat.resize(n, 0.0);
                g.heat[j] = self.heat[i];
            }
            full[j] = self.cells[i];
        }
        g.count = cells.len();
        (g.cells, g.dens, g.wear) = (full.into(), dens.into(), wear.into());
        for &i in cells {
            self.remove(i);
        }
        // il fuoco segue il pezzo
        self.fire.retain(|&(i, t)| {
            let j = g.idx(cell_at(self.dims, i) - lo).filter(|&j| g.cells[j] == mat::EMBER && self.cells[i] == 0);
            j.map(|j| g.fire.push((j, t))).is_none()
        });
        g
    }

    /// Come `boxes`, ma ogni parallelepipedo si stringe attorno a ciò che contiene, e se il pezzo è troppo sottile per
    /// quella misura se ne usa una più fine. Un pezzo più largo di come si vede nasce dentro i vicini e schizza via.
    /// Un pezzo tutto buchi ne vorrebbe centinaia: bastano le più grosse, prese un po' dappertutto.
    pub fn tight(&self, fine: i32) -> Vec<(Vec3, Vec3)> {
        let firm = |c: IVec3| matter::firm(self.get(c));
        let all = self.solid().filter(|&i| matter::firm(self.cells[i])).count();
        let mut s = ((self.dims.max_element() + fine - 1) / fine).max(1);
        loop {
            let d = (self.dims + s - 1) / s;
            let id = |c: IVec3| (c.x + d.x * (c.y + d.y * c.z)) as usize;
            let n = (d.x * d.y * d.z) as usize;
            // di ogni casella: quanti cubetti ha e fin dove arrivano
            let mut fill = vec![(0i32, IVec3::MAX, IVec3::MIN); n];
            for i in self.solid() {
                let c = self.cell_of(i);
                if firm(c) {
                    let f = &mut fill[id(c / s)];
                    *f = (f.0 + 1, f.1.min(c), f.2.max(c + 1));
                }
            }
            let mut out = vec![];
            let mut held = 0;
            for f in &fill {
                let room = (f.2.saturating_sub(f.1)).max(IVec3::ZERO).element_product();
                if f.0 > 0 && f.0 * 100 >= room * 40 && f.0 * 25 >= s * s {
                    held += f.0 as usize;
                    out.push((f.1, f.2));
                }
            }
            if held * 10 >= all * 7 || s == 1 {
                if out.is_empty() {
                    out.extend(fill.iter().filter(|f| f.0 > 0).map(|f| (f.1, f.2)));
                }
                self.merge(&mut out);
                if out.len() > BOXES {
                    out.sort_by_key(|(a, b)| -(*b - *a).element_product());
                    // prima la più grossa di ognuna delle ventisette zone del pezzo, poi le altre: così non resta un lato scoperto
                    let mut seen = [false; 27];
                    out.sort_by_cached_key(|(a, b)| {
                        let z = ((*a + *b) * 3 / (self.dims * 2)).min(IVec3::splat(2));
                        std::mem::replace(&mut seen[(z.x + 3 * (z.y + 3 * z.z)) as usize], true)
                    });
                    out.truncate(BOXES);
                }
                let place = |(a, b): (IVec3, IVec3)| {
                    let (a, b) = (a.as_vec3() * self.size, b.as_vec3() * self.size);
                    (self.origin + (a + b) * 0.5, (b - a) * 0.5)
                };
                return out.into_iter().map(place).collect();
            }
            s = (s / 2).max(1);
        }
    }
    /// Unisce le scatole che combaciano faccia contro faccia.
    fn merge(&self, all: &mut Vec<(IVec3, IVec3)>) {
        for ax in [0, 1, 2] {
            let (u, v) = ((ax + 1) % 3, (ax + 2) % 3);
            all.sort_by_key(|(a, b)| (a[u], b[u], a[v], b[v], a[ax]));
            let mut out: Vec<(IVec3, IVec3)> = Vec::with_capacity(all.len());
            for (a, b) in all.drain(..) {
                match out.last_mut() {
                    Some(l) if l.1[ax] == a[ax] && [u, v].iter().all(|&k| l.0[k] == a[k] && l.1[k] == b[k]) => l.1[ax] = b[ax],
                    _ => out.push((a, b)),
                }
            }
            *all = out;
        }
    }

    /// Pochi parallelepipedi che approssimano la forma, per la fisica: al massimo `fine` per lato.
    pub fn boxes(&self, fine: i32) -> Vec<(Vec3, Vec3)> {
        let s = ((self.dims.max_element() + fine - 1) / fine).max(1);
        let d = (self.dims + s - 1) / s;
        let id = |c: IVec3| (c.x + d.x * (c.y + d.y * c.z)) as usize;
        let mut fill = vec![0i32; (d.x * d.y * d.z) as usize];
        for i in self.solid() {
            fill[id(self.cell_of(i) / s)] += 1;
        }
        let need = (s * s * s * 35 / 100).max(1);
        let mut full: Vec<bool> = fill.iter().map(|&f| f >= need).collect();
        let mut out = Vec::new();
        for z in 0..d.z {
            for y in 0..d.y {
                for x in 0..d.x {
                    let a = IVec3::new(x, y, z);
                    if !full[id(a)] {
                        continue;
                    }
                    let mut e = IVec3::ONE;
                    for ax in [0usize, 1, 2] {
                        loop {
                            let mut e2 = e;
                            e2[ax] += 1;
                            if (a + e2).cmpgt(d).any() {
                                break;
                            }
                            let mut ok = true;
                            for k in 0..e2.x * e2.y * e2.z {
                                let q = IVec3::new(k % e2.x, (k / e2.x) % e2.y, k / (e2.x * e2.y));
                                ok &= full[id(a + q)];
                            }
                            if !ok {
                                break;
                            }
                            e = e2;
                        }
                    }
                    for k in 0..e.x * e.y * e.z {
                        let q = IVec3::new(k % e.x, (k / e.x) % e.y, k / (e.x * e.y));
                        full[id(a + q)] = false;
                    }
                    let lo = (a * s).as_vec3() * self.size;
                    let hi = ((a + e) * s).min(self.dims).as_vec3() * self.size;
                    out.push((self.origin + (lo + hi) * 0.5, (hi - lo) * 0.5));
                }
            }
        }
        if out.is_empty() {
            let h = self.dims.as_vec3() * self.size * 0.5;
            out.push((self.origin + h, h * 0.8));
        }
        out
    }
}

/// Raggio in coordinate mondo contro una griglia con una certa posa.
pub fn raycast_world(g: &Grid, pose: &Pose, o: Vec3, d: Vec3, max: f32) -> Option<RayHit> {
    let inv = pose.rotation.inverse();
    g.raycast(inv * (o - pose.translation), inv * d, max)
}
