//! I Telai: due ossa piantate a terra con della carne viva tesa in mezzo. Il nido ci tesse i nemici.
//!
//! La carne si ricuce, si gonfia, prende la forma di chi sta per nascere; poi quello si strappa via e lascia un
//! buco con la sua sagoma. Chi buca la carne uccide chi si sta formando, e il telaio deve ricominciare. Chi
//! spezza una delle due ossa lo fa crollare, e lì non nasce più niente.
use super::flayed::{Flayed, flat, meat, strands};
use super::model::{add, blend, both, cap, ell, horn, tube};
use super::prop::Prop;
use super::soil::lump;
use super::voxel::{DIRS, Grid, hash3, mat};
use super::{DT, Ev, Mode, Out, Snd, World, flayed, flea};
use bevy::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::sync::OnceLock;

/// Le tre taglie: che cosa ne esce lo dice la grandezza.
pub const SMALL: f32 = 0.74;
pub const PLAIN: f32 = 1.0;
pub const GREAT: f32 = 1.42;
/// Vivi oltre i quali i telai aspettano. Le pulci restano sotto le sei: da soli non arrivano a un rito.
pub const MAX_FLEAS: usize = 5;
pub const MAX_FLAYED: usize = 8;
/// Secondi di ogni passo della tessitura.
const PACE: [f32; 5] = [2.6, 2.2, 2.0, 2.0, 1.1];
/// Quanto dura lo strappo se chi si formava è stato ucciso.
const SORE: f32 = 8.0;
/// Parte della sagoma da portare via per ucciderla.
const FATAL: f32 = 0.07;
/// Da quanto vicino un telaio si mette a tessere, e quanto lontano smette.
const HEAR: f32 = 17.0;
const FORGET: f32 = 30.0;
/// Altezza sotto cui un osso è piantato e sopra cui è arrivato in cima, a taglia 1.
const FOOT: f32 = 0.30;
const HEAD: f32 = 2.05;

/// A che punto è la carne.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Weave {
    /// Strappata, col buco di chi è uscito.
    Torn,
    /// Ricucita: un velo teso.
    Knit,
    /// Si gonfia.
    Swell,
    /// Si riconosce chi sarà.
    Shape,
    /// Pronto: le vene si accendono e trema.
    Ripe,
}
const STEPS: [Weave; 5] = [Weave::Torn, Weave::Knit, Weave::Swell, Weave::Shape, Weave::Ripe];

const LOW: Vec3 = Vec3::new(-1.92, 0.0, -0.64);
const HIGH: Vec3 = Vec3::new(1.92, 3.28, 0.64);
/// Dove sta il centro della carne, e quanto è larga.
const MID: Vec3 = Vec3::new(0.0, 1.32, 0.0);
const WEB: Vec2 = Vec2::new(1.36, 1.40);

/// Il fianco di un osso, a sinistra o a destra: distanza e punto lungo l'osso.
fn post(p: Vec3, e: f32, stout: bool) -> (f32, f32) {
    let x = |v: f32| e * v;
    // uno passa davanti all'altro, in cima si incrociano
    let z = 0.07 * e;
    // i telai piccoli hanno ossa tozze: in scala sarebbero stecchi
    let r = if stout { 0.30 } else { 0.25 };
    tube(p, vec3(x(1.22), -0.05, 0.0), vec3(x(1.98), 1.75, 0.0), vec3(x(-0.10), 2.74, z), r, r * 0.64)
}

/// Le ossa: due zanne storte che si incrociano in cima, legate da tendini, con speroni in fuori.
fn frame(p: Vec3, stout: bool) -> (u8, f32) {
    let mut out = (mat::AIR, 9.0);
    for e in [-1.0f32, 1.0] {
        let (d, t) = post(p, e, stout);
        let ring = 0.012 * ((t * 38.0).sin() * 0.5 + 0.5);
        out = add(out, mat::BONE, d + ring);
        // la punta oltre l'incrocio
        let a = vec3(e * 0.12, 2.68, 0.07 * e);
        out =
            add(out, mat::BONE, horn(p, a, a + vec3(-e * 0.34, 0.16, 0.0), a + vec3(-e * 0.44, 0.50, 0.05 * e), 0.10));
        for (k, (x, y)) in [(1.47, 0.80), (1.52, 1.45), (1.22, 2.10)].into_iter().enumerate() {
            let a = vec3(e * x, y, 0.0);
            let l = 0.30 - 0.05 * k as f32;
            out =
                add(out, mat::BONE, horn(p, a, a + vec3(e * l * 0.8, 0.02, 0.0), a + vec3(e * l, l * 0.9, 0.0), 0.085));
        }
        // radice di carne
        let q = p - vec3(e * 1.24, 0.0, 0.0);
        let a = q.z.atan2(q.x);
        let wave = strands(a, q.y * 2.0, 6.0);
        let root = ell(q, Vec3::ZERO, vec3(0.46, 0.40, 0.50)) - 0.025 * wave;
        if root < 0.0 && out.1 > 0.0 {
            out.0 = if q.y < 0.12 + 0.05 * (a * 4.0).sin() { mat::FILTH } else { meat(root, -wave, 0.05, mat::MUSCLE) };
        }
        out.1 = out.1.min(root);
        // legacci
        for (y, w) in [(0.62, 0.07), (1.15, 0.045), (1.78, 0.06)] {
            let ring = both(d - 0.035, (p.y - y - 0.3 * p.z).abs() - w);
            if out.1 > 0.0 || ring < 0.0 && d > 0.0 {
                out = add(out, mat::SINEW, ring);
            }
        }
    }
    // il nodo in cima
    let q = p - vec3(0.0, 2.70, 0.0);
    let knot = ell(q, Vec3::ZERO, vec3(0.24, 0.17, 0.21)) - 0.03 * (q.y * 30.0 + q.x * 8.0).sin();
    if out.1 > 0.0 {
        out = add(out, mat::SINEW, knot);
    }
    out
}

/// Il corpo che si forma, visto dal telaio: testa in alto, schiena verso chi guarda.
fn brood(p: Vec3, fleas: bool, ripe: bool) -> (u8, f32) {
    let q = p - MID;
    if fleas {
        // due, una per lato, a testa in su
        let e = q.x.signum();
        let lean = Quat::from_rotation_z(-0.25 * e);
        let c = lean * (q - vec3(e * 0.46, 0.05, 0.17));
        let k = 2.15;
        let (m, d) = flea::body(vec3(c.x, c.z, -c.y) / k);
        let mut out = (m, d * k);
        for s in [-1.0, 1.0] {
            // le zampe da salto, ripiegate
            let (a, b) = (vec3(s * 0.20, -0.22, 0.02), vec3(s * 0.40, 0.22, 0.08));
            let d = cap(c, a, b, 0.085, 0.05).min(cap(c, b, vec3(s * 0.34, -0.62, 0.05), 0.045, 0.02));
            out = add(out, mat::MUSCLE, d);
        }
        return out;
    }
    // sporge dalla parte in cui uscirà
    let q = q - Vec3::Z * 0.17;
    let k = 1.02;
    let (m, d) = flayed::body(vec3(q.x, q.z, -(q.y + 0.02)) / k);
    let mut out = (m, d * k);
    for e in [-1.0f32, 1.0] {
        let bone = if ripe { mat::BONE } else { mat::SINEW };
        // due lame piegate sul petto e quattro zampe raccolte
        let elbow = vec3(e * 0.86, 0.62, 0.10);
        out = add(out, mat::MUSCLE, cap(q, vec3(e * 0.36, 0.34, 0.02), elbow, 0.12, 0.07));
        out = add(out, bone, horn(q, elbow, vec3(e * 0.92, 0.10, 0.20), vec3(e * 0.52, -0.52, 0.18), 0.085));
        for (y, l) in [(-0.10, 0.52), (-0.40, 0.44)] {
            let knee = vec3(e * (0.42 + l * 0.72), y + 0.10, 0.10);
            out = add(out, mat::MUSCLE, cap(q, vec3(e * 0.28, y, 0.02), knee, 0.085, 0.05));
            out = add(
                out,
                bone,
                horn(q, knee, knee + vec3(e * 0.06, -0.28, 0.05), vec3(e * 0.40, y - 0.62, 0.10), 0.055),
            );
        }
    }
    out
}

fn shape(p: Vec3, step: Weave, fleas: bool) -> (u8, f32) {
    let bones = frame(p, fleas);
    let q = p - MID;
    let e = vec2(q.x, q.y) / WEB;
    let (rr, a) = (e.length(), e.y.atan2(e.x));
    if rr > 1.5 {
        return bones;
    }
    // fili che corrono dal bordo al centro, e giri che li legano
    let warp = (a * 21.0 + 1.6 * (rr * 5.0).sin()).sin();
    let weft = (rr * 30.0 + 1.3 * (a * 5.0).sin()).sin();
    let wild = lump(vec2(q.x, q.y) * 3.1, 61);
    let swell = match step {
        Weave::Torn => 0.0,
        Weave::Knit => 0.02,
        Weave::Swell => 0.24,
        Weave::Shape => 0.13,
        Weave::Ripe => 0.05,
    };
    // la carne pende un po' in avanti
    let sag = 0.10 * (1.0 - rr * rr).max(0.0);
    let thick = 0.050 + 0.016 * warp + 0.010 * weft + swell * (1.0 - (rr / 0.85).powi(2)).max(0.0).sqrt();
    let mut d = (q.z - sag).abs() - thick;
    d = d.max((rr - 1.10) * 1.1);
    // vicino alle ossa restano solo i fili
    let gaps = (0.80 + 0.10 * wild - rr) * 0.9;
    d = d.max((-gaps).min((-0.15 - warp) * 0.10));
    let guest = if step == Weave::Knit { (mat::AIR, 9.0) } else { brood(p, fleas, step == Weave::Ripe) };
    match step {
        Weave::Torn => {
            // il buco è la sagoma di chi è uscito, con gli orli sfilacciati
            let side = brood(vec3(p.x, p.y, MID.z + 0.17), fleas, true).1;
            d = d.max(-(side - 0.07 - 0.10 * (wild - 0.4) - 0.05 * warp));
        }
        // la carne lo fascia: prima un gonfiore, poi si vede tutto
        Weave::Swell => d = blend(d, guest.1 + 0.06, 0.30),
        Weave::Shape => d = blend(d, guest.1 - 0.015, 0.16),
        Weave::Ripe => d = blend(d, guest.1, 0.05),
        Weave::Knit => {}
    }
    // non tocca terra: il peso sta tutto sulle ossa
    d = d.max(0.36 + 0.14 * wild - p.y);
    let vein = (lump(vec2(q.x, q.y) * 2.3, 62) - 0.5).abs();
    let lit = match step {
        Weave::Ripe => 0.075,
        Weave::Shape => 0.045,
        Weave::Swell => 0.025,
        _ => 0.0,
    };
    // la sagoma è tutta di carne scura: si deve riconoscere sulla tela chiara
    let m = if step == Weave::Shape && guest.1 < 0.05 {
        if guest.1 < 0.0 && guest.0 == mat::SINEW { mat::SINEW } else { mat::MUSCLE }
    } else if vein < lit && rr < 0.95 && guest.1 > 0.05 {
        mat::VEIN
    } else if step == Weave::Ripe && guest.1 < 0.012 && guest.0 != mat::AIR {
        guest.0
    } else if warp > 0.55 || weft > 0.80 || rr > 0.86 {
        mat::SINEW
    } else if d < -0.09 {
        mat::FLESH
    } else {
        mat::MUSCLE
    };
    let mut out = bones;
    if d < 0.0 && out.1 > 0.0 {
        out.0 = m;
    }
    out.1 = out.1.min(d);
    out
}

struct Cast {
    /// La forma a ogni passo.
    steps: Vec<Grid>,
    /// Cubetti delle due ossa: la carne va e viene, loro no.
    bone: Vec<bool>,
    /// Cubetti della sagoma, a ogni passo.
    body: Vec<Vec<usize>>,
}

fn model(w: Weave, fleas: bool) -> Grid {
    let mut g = Grid::sculpt(LOW, HIGH, 0.08, |p| shape(p, w, fleas));
    g.tidy();
    g
}
fn size_up(shapes: &[Grid], size: f32, fleas: bool) -> Cast {
    let steps: Vec<Grid> = shapes
        .iter()
        .map(|g| {
            // via i brandelli che già da intero non starebbero su
            let mut p = Prop::new(0, Vec3::ZERO, 0.0, g.scaled(size));
            for i in p.check().loose {
                p.body.grid.cells[i] = 0;
                p.body.grid.count -= 1;
            }
            p.body.grid
        })
        .collect();
    let g = &steps[0];
    let at = |i: usize| g.center(g.cell_of(i)) / size;
    let bone: Vec<bool> =
        (0..g.cells.len()).map(|i| steps.iter().any(|g| g.cells[i] != 0) && frame(at(i), fleas).1 < 0.0).collect();
    let body = steps.iter().map(|g| g.solid().filter(|&i| !bone[i] && brood(at(i), fleas, true).1 < 0.03).collect());
    let body = body.collect();
    Cast { steps, bone, body }
}

/// Una copia per taglia: 0 piccola, 1 normale, 2 grande.
fn casts() -> &'static [Cast; 3] {
    static DONE: OnceLock<[Cast; 3]> = OnceLock::new();
    DONE.get_or_init(|| {
        let shapes = std::thread::scope(|s| {
            [false, true]
                .map(|fleas| STEPS.map(|w| s.spawn(move || model(w, fleas))))
                .map(|jobs| jobs.map(|j| j.join().unwrap()))
        });
        let [big, tiny] = &shapes;
        std::thread::scope(|s| {
            [(tiny, SMALL, true), (big, PLAIN, false), (big, GREAT, false)]
                .map(|(g, size, fleas)| s.spawn(move || size_up(g, size, fleas)))
                .map(|j| j.join().unwrap())
        })
    })
}
fn rank(size: f32) -> usize {
    if size < 0.9 {
        0
    } else if size < 1.2 {
        1
    } else {
        2
    }
}
fn cast(size: f32) -> &'static Cast {
    &casts()[rank(size)]
}
pub fn grid(size: f32, w: Weave) -> Grid {
    cast(size).steps[w as usize].clone()
}
/// Un esemplare per ogni forma, così la grafica ne prepara la superficie all'avvio.
pub fn samples() -> Vec<Grid> {
    casts().iter().flat_map(|c| &c.steps).cloned().collect()
}

pub struct Loom {
    /// La struttura, e in quale stanza sta.
    pub prop: u32,
    pub at: Vec3,
    /// Verso in cui escono, e la taglia.
    pub out: Vec3,
    pub size: f32,
    pub alive: bool,
    pub awake: bool,
    pub weave: Weave,
    /// Secondi che mancano al prossimo passo.
    pub next: f32,
    /// Com'era la griglia all'ultima visita.
    rev: u32,
    /// Quanti ne ha già fatti.
    pub sent: usize,
}
impl Loom {
    pub fn new(prop: u32, at: Vec3, out: Vec3, size: f32, k: usize) -> Loom {
        // addormentati a metà del lavoro, ognuno a un punto diverso
        let weave = STEPS[[3, 1, 2, 0][k % 4]];
        Loom {
            prop,
            at,
            out,
            size,
            alive: true,
            awake: false,
            weave,
            next: 0.5 + 0.7 * (k % 5) as f32,
            rev: 0,
            sent: 0,
        }
    }
    pub fn center(&self) -> Vec3 {
        self.at + Vec3::Y * MID.y * self.size
    }
}

/// Le due ossa vanno ancora da terra fino in cima?
fn stands(g: &Grid, bone: &[bool], size: f32) -> bool {
    let high = |i: usize| g.center(g.cell_of(i)).y / size;
    [-1.0f32, 1.0].into_iter().all(|e| {
        let mine = |i: usize| {
            let p = g.center(g.cell_of(i)) / size;
            g.cells[i] == mat::BONE && bone[i] && post(p, e, size < 0.9).0 < 0.10
        };
        let mut seen = vec![false; g.cells.len()];
        let mut todo: Vec<usize> = g.solid().filter(|&i| high(i) < FOOT && mine(i)).collect();
        todo.iter().for_each(|&i| seen[i] = true);
        while let Some(i) = todo.pop() {
            if high(i) > HEAD {
                return true;
            }
            for d in DIRS {
                if let Some(j) = g.idx(g.cell_of(i) + d).filter(|&j| !seen[j] && mine(j)) {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        false
    })
}

impl World {
    /// Un passo di tutti i telai del nido `n`. Restituisce quelli crollati ora.
    pub(super) fn run_looms(&mut self, n: usize, out: &mut Out) -> Vec<usize> {
        let mut broken = vec![];
        for k in 0..self.nests[n].looms.len() {
            let l = &self.nests[n].looms[k];
            if !l.alive {
                continue;
            }
            let near = self.players.iter().map(|p| p.pos.distance(l.at)).fold(f32::MAX, f32::min);
            let Some(w) = self.props.iter().position(|p| p.body.id == l.prop) else {
                self.nests[n].looms[k].alive = false;
                broken.push(k);
                continue;
            };
            // danni, da qualunque parte vengano: colpi, scoppi, fuoco, un rigattiere che ci sbatte
            if l.rev != self.props[w].body.grid.rev {
                let (size, weave, rev, at) = (l.size, l.weave, self.props[w].body.grid.rev, l.center());
                let c = cast(size);
                let g = &self.props[w].body.grid;
                if !stands(g, &c.bone, size) {
                    self.fell(n, k, w, out);
                    broken.push(k);
                    continue;
                }
                let body = &c.body[weave as usize];
                let gone = body.iter().filter(|&&i| g.cells[i] == 0).count() as f32 / body.len().max(1) as f32;
                self.nests[n].looms[k].rev = rev;
                if weave >= Weave::Swell && gone > FATAL {
                    self.miscarry(n, k, w, at, out);
                }
            }
            let awake = self.nests[n].awake;
            let l = &mut self.nests[n].looms[k];
            let hears = near < if l.awake { FORGET } else { HEAR };
            l.awake = awake && hears;
            if !l.awake {
                continue;
            }
            l.next -= DT;
            if l.next > 0.0 {
                // chi sta per uscire spinge
                if l.weave == Weave::Ripe && (self.tick + k as u32).is_multiple_of(9) {
                    let c = l.center() + l.out * 0.3 * l.size;
                    let r = &mut self.rng;
                    let cells = (0..3).map(|_| (c + vec3(r.s(), r.s(), r.s()) * 0.6, mat::FLESH)).collect();
                    out.ev.push(Ev::Voxels { cells, size: 0.045, dir: l.out, force: 2.0 });
                }
                continue;
            }
            if l.weave == Weave::Ripe {
                self.birth(n, k, w, out);
                continue;
            }
            let to = STEPS[l.weave as usize + 1];
            let full = if l.size < 0.9 { self.fleas.len() >= MAX_FLEAS } else { self.pack.len() >= MAX_FLAYED };
            if to == Weave::Ripe && full {
                l.next = 0.8;
                continue;
            }
            let c = l.center();
            if to == Weave::Ripe {
                out.ev.push(Ev::Sound(Snd::Groan, c, 0.8));
            } else {
                out.ev.push(Ev::Sound(Snd::Splat, c, 0.25));
            }
            self.weave(n, k, w, to);
        }
        broken
    }

    /// Cambia la carne tesa, lasciando le ossa coi danni che hanno.
    fn weave(&mut self, n: usize, k: usize, w: usize, to: Weave) {
        let l = &mut self.nests[n].looms[k];
        let g = &mut self.props[w].body.grid;
        g.recast(&cast(l.size).steps[to as usize], &cast(l.size).bone);
        l.weave = to;
        l.next = PACE[to as usize] * (0.85 + 0.3 * self.rng.f()) * if l.size > 1.2 { 1.25 } else { 1.0 };
        l.rev = g.rev;
    }

    /// Chi si stava formando muore: la carne si affloscia e il telaio ricomincia da capo.
    fn miscarry(&mut self, n: usize, k: usize, w: usize, at: Vec3, out: &mut Out) {
        self.weave(n, k, w, Weave::Torn);
        let l = &mut self.nests[n].looms[k];
        l.next = SORE;
        let r = &mut self.rng;
        let (dir, size) = (l.out, l.size);
        let cells = (0..70).map(|k| {
            let p = at + vec3(r.s(), r.s() * 1.3, r.s() * 0.5) * 0.5 * size;
            (p, [mat::FLESH, mat::MUSCLE, mat::FLESH, mat::BONE][k % 4])
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.07, dir, force: 5.0 });
        out.ev.push(Ev::Sound(Snd::Splat, at, 1.0));
        out.ev.push(Ev::Sound(Snd::Groan, at, 0.6));
        out.ev.push(Ev::Label("Ucciso prima di nascere: il telaio ricomincia".into()));
    }

    /// Nasce: si strappa dalla carne e salta fuori, dalla parte dove c'è posto.
    fn birth(&mut self, n: usize, k: usize, w: usize, out: &mut Out) {
        let l = &self.nests[n].looms[k];
        let (at, size, c) = (l.at, l.size, l.center());
        let free = |s: &World, d: Vec3| {
            (1..=4).all(|i| {
                let p = s.soil.on(at + d * (0.5 + 0.5 * i as f32));
                (p.y - at.y).abs() < 0.9
                    && !s.props.iter().any(|q| !q.low && q.body.id != l.prop && q.probe(p, 0.4, 0.3, 1.1).is_some())
            })
        };
        let dir = if free(self, l.out) || !free(self, -l.out) { l.out } else { -l.out };
        let yaw = (-dir.x).atan2(-dir.z);
        let side = dir.cross(Vec3::Y);
        let foot = self.soil.on(at + dir * (0.55 * size + 0.35));
        let high = (c.y - foot.y - 0.2).max(0.7);
        if size < 0.9 {
            for i in 0..2.min(MAX_FLEAS.saturating_sub(self.fleas.len())) {
                let s = side * (i as f32 * 2.0 - 1.0);
                let i = self.spawn_flea(foot + s * 0.35, yaw, Mode::Fight);
                let v = dir * (3.0 + self.rng.f() * 1.5) + s * 1.4 + Vec3::Y * (1.6 + self.rng.f());
                self.fleas[i].burst_out(high, v);
            }
        } else {
            let most = if size > 1.2 { 2 } else { 1 };
            for i in 0..most.min(MAX_FLAYED.saturating_sub(self.pack.len())) {
                // dal grande escono in due, uno dietro l'altro
                let s = side * if most == 2 { i as f32 * 1.6 - 0.8 } else { 0.0 };
                let mut f = Flayed::new(foot + s, yaw, Mode::Fight, &mut self.ids, &mut self.rng);
                f.burst_out(high, dir * (4.2 - 0.8 * i as f32) + Vec3::Y * 1.2);
                self.pack.push(f);
            }
        }
        self.weave(n, k, w, Weave::Torn);
        self.nests[n].looms[k].sent += 1;
        let r = &mut self.rng;
        let cells = (0..46).map(|k| {
            let p = c + vec3(r.s() * 0.6, r.s() * 0.8, r.s() * 0.6) * size;
            (p, if k % 3 == 0 { mat::SINEW } else { mat::FLESH })
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.06, dir, force: 5.0 });
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Roar, c, 0.6));
    }

    /// Spezzato un osso, il telaio si affloscia: le ossa cadono in fuori e la carne si straccia.
    fn fell(&mut self, n: usize, k: usize, w: usize, out: &mut Out) {
        let l = &mut self.nests[n].looms[k];
        l.alive = false;
        let (at, size, c, face) = (l.at, l.size, l.center(), l.out);
        let g = &self.props[w].body.grid;
        let mut parts: Vec<Vec<usize>> = vec![vec![]; 8];
        for i in g.solid() {
            let p = g.center(g.cell_of(i)) / size;
            if p.y < 0.34 + 0.12 * hash3(g.cell_of(i) / 2, 5) {
                continue; // i monconi restano piantati
            }
            let e = (p.x > 0.0) as usize;
            let bone = post(p, p.x.signum(), size < 0.9).0 < 0.06;
            parts[match (bone, p.y > 1.7) {
                (true, high) => e + 2 * high as usize,
                (false, high) => 4 + e + 2 * high as usize,
            }]
            .push(i);
        }
        parts.retain(|p| !p.is_empty());
        self.drop(w, parts, out, |p, r| {
            let away = flat(p - at).normalize_or(face);
            away * (0.8 + 0.6 * (p.y - at.y)) + vec3(r.s(), 0.4, r.s()) * 0.6
        });
        self.settle(w, at, out);
        let r = &mut self.rng;
        let cells = (0..60).map(|k| {
            let p = c + vec3(r.s(), r.s() * 1.2, r.s()) * 0.6 * size;
            (p, if k % 4 == 0 { mat::FILTH } else { mat::FLESH })
        });
        out.ev.push(Ev::Voxels { cells: cells.collect(), size: 0.07, dir: Vec3::Y, force: 5.0 });
        out.ev.push(Ev::Died(c, false));
        out.ev.push(Ev::Sound(Snd::Crack, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Groan, c, 1.0));
        out.ev.push(Ev::Dust(at, 8.0));
        self.wake(at);
    }
}

/// Angolo attorno a y per guardare verso `dir`: la faccia davanti di un telaio è +z.
pub fn facing(dir: Vec3) -> f32 {
    dir.x.atan2(dir.z)
}
