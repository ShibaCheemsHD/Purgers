//! Il nido: sporco che copre il terreno, sacche che lo nutrono e sfornano nemici, costole attorno.
//!
//! Prima si assalta: ogni sacca rotta smette di generare. Poi si purifica: senza sacche lo sporco non ricresce
//! più, e quando ne resta poco la zona si libera da sola. Finché una sacca è viva, attorno a lei lo sporco torna.
use super::flayed::{Flayed, flat, meat, strands};
use super::model::{add, blend, cap, ell, horn};
use super::voxel::{Grid, hash3, mat};
use super::{Body, DT, Ev, Group, Mode, Out, Shot, Snd, World, prop};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::Pose;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// Lato di una casella di sporco, in metri, e quante per lato.
pub const CELL: f32 = 0.25;
pub const SIDE: usize = 80;
/// Caselle per lato di un riquadro: la grafica rifà solo i riquadri cambiati.
pub const TILE: usize = 10;
pub const TILES: usize = SIDE / TILE;
/// Sporco che può restare: sotto questa parte la zona si libera da sola.
pub const ENOUGH: f32 = 0.15;
/// Da quanto lontano il nido si accorge di chi arriva.
const EARS: f32 = 14.0;
/// Sacche, e quanto stanno lontane dal centro.
const SACS: usize = 4;
const OUT: f32 = 3.7;
/// Secondi tra un'uscita e l'altra dalla stessa sacca.
const EVERY: f32 = 6.0;
/// Vivi oltre i quali il nido aspetta. Le pulci restano sotto le sei: da solo non arriva a un rito.
const MAX_FLEAS: usize = 5;
const MAX_FLAYED: usize = 7;
const VOX: f32 = 0.05;

/// Lo strato di sporco sul terreno.
pub struct Filth {
    /// Angolo del campo.
    pub at: Vec3,
    /// Spessore di ogni casella, 0..1, e com'era all'inizio.
    now: Vec<f32>,
    full: Vec<f32>,
    total: f32,
    /// Cambia quando cambia il riquadro.
    pub revs: Vec<u32>,
}

impl Filth {
    fn new(mid: Vec3, seed: u32) -> Filth {
        let half = SIDE as f32 * CELL * 0.5;
        let at = mid - vec3(half, 0.0, half);
        let lump = |p: Vec2, s: u32| {
            // rumore liscio
            let (i, f) = (p.floor(), p - p.floor());
            let f = f * f * (3.0 - 2.0 * f);
            let h = |x: f32, y: f32| hash3(IVec3::new((i.x + x) as i32, (i.y + y) as i32, 0), seed + s);
            let (a, b) = (h(0.0, 0.0), h(1.0, 0.0));
            let (c, d) = (h(0.0, 1.0), h(1.0, 1.0));
            (a + (b - a) * f.x) * (1.0 - f.y) + (c + (d - c) * f.x) * f.y
        };
        let full: Vec<f32> = (0..SIDE * SIDE)
            .map(|i| {
                let q = (vec2((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) * CELL - half;
                let a = q.y.atan2(q.x);
                // lingue che si allungano, e qualche chiazza staccata
                let edge = 6.6 + 1.1 * (a * 3.0 + 0.5).sin() + 0.8 * (a * 7.0 + 2.0).sin();
                let edge = edge + 1.6 * (lump(q * 0.8, 1) - 0.5);
                let core = ((edge - q.length()) / 1.4).clamp(0.0, 1.0);
                let spot = if q.length() < 9.3 { ((lump(q * 0.9, 5) - 0.76) * 6.0).clamp(0.0, 0.6) } else { 0.0 };
                let v = core.max(spot) * (0.62 + 0.38 * lump(q * 1.7, 9));
                if v < 0.12 { 0.0 } else { v }
            })
            .collect();
        let total = full.iter().sum();
        Filth { at, now: full.clone(), full, total, revs: vec![1; TILES * TILES] }
    }

    pub fn cell(&self, x: i32, z: i32) -> f32 {
        let n = SIDE as i32;
        if x < 0 || z < 0 || x >= n || z >= n { 0.0 } else { self.now[(x + z * n) as usize] }
    }
    fn mid(&self, i: usize) -> Vec3 {
        self.at + vec3((i % SIDE) as f32 + 0.5, 0.0, (i / SIDE) as f32 + 0.5) * CELL
    }
    /// Spessore sotto un punto.
    pub fn under(&self, p: Vec3) -> f32 {
        let q = (p - self.at) / CELL;
        self.cell(q.x.floor() as i32, q.z.floor() as i32)
    }
    /// Quanto ne resta, 0..1.
    pub fn left(&self) -> f32 {
        self.now.iter().sum::<f32>() / self.total
    }

    /// Cambia lo spessore entro `r` da `at`: `f` dà la variazione in quel punto. Restituisce le caselle consumate.
    fn change(&mut self, at: Vec3, r: f32, f: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
        let lo = ((at - r - self.at) / CELL).floor().as_ivec3().max(IVec3::ZERO);
        let hi = ((at + r - self.at) / CELL).ceil().as_ivec3().min(IVec3::splat(SIDE as i32));
        let mut gone = vec![];
        for z in lo.z..hi.z {
            for x in lo.x..hi.x {
                let i = x as usize + z as usize * SIDE;
                let p = self.mid(i);
                if flat(p - at).length() > r {
                    continue;
                }
                let was = self.now[i];
                let mut v = (was + f(p)).clamp(0.0, self.full[i]);
                if v < was && v < 0.10 {
                    v = 0.0;
                }
                if v == was {
                    continue;
                }
                self.now[i] = v;
                if v < was {
                    gone.push(p);
                }
                // il bordo di un riquadro si vede anche da quello accanto
                for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let (a, b) = ((x + dx) / TILE as i32, (z + dz) / TILE as i32);
                    if (0..TILES as i32).contains(&a) && (0..TILES as i32).contains(&b) {
                        let r = &mut self.revs[a as usize + b as usize * TILES];
                        *r = r.wrapping_add(1);
                    }
                }
            }
        }
        gone
    }
}

pub struct Sac {
    pub body: Body,
    /// Quanto manca allo scoppio: 1 intera, 0 scoppia.
    pub pool: f32,
    pub alive: bool,
    yaw: f32,
    /// Secondi alla prossima uscita.
    next: f32,
    sent: usize,
    /// Dondolio: posizione e velocità.
    sway: Vec2,
    sway_v: Vec2,
}
impl Sac {
    pub fn at(&self) -> Vec3 {
        self.body.pose.translation
    }
    pub fn center(&self) -> Vec3 {
        self.at() + Vec3::Y * 0.62
    }
}

pub struct Nest {
    pub at: Vec3,
    pub filth: Filth,
    pub sacs: Vec<Sac>,
    pub awake: bool,
    /// Secondi da quando è stato purificato.
    pub pure: Option<f32>,
    /// Le strutture d'osso, che crollano alla fine.
    ribs: Vec<u32>,
    t: f32,
}
impl Nest {
    pub fn alive(&self) -> usize {
        self.sacs.iter().filter(|s| s.alive).count()
    }
}

// ----------------------------------------------------------------------- forme

/// Sacca di carne gonfia, tenuta giù da tendini e chiusa in cima da tre labbra d'osso.
fn sac(p: Vec3) -> (u8, f32) {
    let a = p.z.atan2(p.x);
    let c = vec3(0.0, 0.60, 0.0);
    let wave = strands(a + 0.5 * p.y + 0.25 * (p.y * 7.0 + a * 2.0).sin(), p.y * 2.3, 9.0);
    let fold = 0.028 * (a * 5.0 + p.y * 3.0).sin();
    let belly = ell(p, c, vec3(0.50, 0.58, 0.50)) - fold - wave * 0.014;
    let neck = cap(p, vec3(0.0, 1.0, 0.0), vec3(0.05, 1.28, 0.03), 0.22, 0.13);
    let mut d = blend(belly, neck, 0.10);
    // bozzi: qualcosa dentro spinge per uscire
    for k in 0..6 {
        let h = |s| hash3(IVec3::new(k, 21, 0), s);
        let b = k as f32 * TAU / 6.0 + h(1);
        let at = c + vec3(b.cos() * 0.42, (h(2) - 0.55) * 0.55, b.sin() * 0.42);
        d = blend(d, p.distance(at) - 0.12 - 0.06 * h(3), 0.09);
    }
    // è un guscio: dentro è vuota, foderata di sporco
    // lo sporco le sale addosso dal basso, e le vene lo portano su
    let climb = 0.34 + 0.10 * (a * 3.0).sin() + 0.07 * (a * 7.0 + 1.0).sin();
    let vein = (a * 3.0 + p.y * 2.0 + 0.8 * (p.y * 6.0).sin()).sin().abs() < 0.13 && p.y < 1.05;
    let skin = match meat(d, -wave, 0.035, mat::MUSCLE) {
        _ if d < -0.09 || p.y < climb => mat::FILTH,
        _ if vein => mat::VEIN,
        m => m,
    };
    d = d.max(-0.15 - d);
    let mut out = (if d < 0.0 { skin } else { mat::AIR }, d);
    // tendini che la ancorano
    for k in 0..7 {
        let b = k as f32 * TAU / 7.0 + 0.3;
        let w = vec3(b.cos(), 0.0, b.sin());
        let r = cap(p, w * 0.44 + Vec3::Y * 0.52, w * 0.74 - Vec3::Y * 0.06, 0.075, 0.05);
        if r < 0.0 && out.1 > 0.0 {
            out.0 = mat::SINEW;
        }
        out.1 = blend(out.1, r, 0.05);
        if out.1 < 0.0 && out.0 == mat::AIR {
            out.0 = mat::SINEW;
        }
    }
    for k in 0..3 {
        let b = k as f32 * TAU / 3.0 + 0.9;
        let w = vec3(b.cos(), 0.0, b.sin());
        let base = vec3(0.05, 1.18, 0.03) + w * 0.13;
        out = add(
            out,
            mat::BONE,
            horn(p, base, base + w * 0.17 + Vec3::Y * 0.14, base + w * 0.02 + Vec3::Y * 0.34, 0.055),
        );
    }
    out
}

fn shape() -> &'static Grid {
    static MODEL: OnceLock<Grid> = OnceLock::new();
    MODEL.get_or_init(|| {
        let mut g = Grid::sculpt(vec3(-0.90, -0.10, -0.90), vec3(0.90, 1.70, 0.90), VOX, sac);
        g.tidy();
        g
    })
}

/// Una costola gigante piantata a terra, che si curva verso +x. Origine nell'angolo della griglia.
fn rib(tall: f32, seed: u32) -> Grid {
    let (long, wide) = (1.9, 0.72);
    let foot = vec3(0.62, 0.0, wide * 0.5);
    let bent = 0.45 + 0.10 * hash3(IVec3::new(1, 1, 1), seed);
    Grid::sculpt(Vec3::ZERO, vec3(long, tall + 0.2, wide), prop::VOX, |p| {
        let (a, b, c) = (foot, foot + vec3(-0.30, tall * 0.62, 0.0), foot + vec3(bent, tall, 0.0));
        let mut out = (mat::AIR, 9.0);
        out = add(out, mat::BONE, horn(p, a, b, c, 0.23));
        // radice larga di carne: è ciò che la tiene in equilibrio
        let root = ell(p, foot + vec3(0.12, 0.0, 0.0), vec3(0.72, 0.36, 0.35)) - 0.02 * (p.x * 19.0).sin();
        out = add(out, if out.1 < 0.0 { out.0 } else { mat::MUSCLE }, root);
        out
    })
}

/// Il cumulo al centro: carne e vertebre attorno a una bocca vuota.
fn mound() -> Grid {
    let (w, h) = (2.8, 1.0);
    let mid = vec3(w * 0.5, 0.0, w * 0.5);
    Grid::sculpt(Vec3::ZERO, vec3(w, h, w), prop::VOX, |p| {
        let q = p - mid;
        let (r, a) = (vec2(q.x, q.z).length(), q.z.atan2(q.x));
        let c = vec3(a.cos() * 0.86, 0.12, a.sin() * 0.86);
        let wave = strands(a * 2.0 + 0.3 * (r * 9.0).sin(), r * 4.0, 5.0);
        let d = ((q - c) / vec3(1.0, 1.25, 1.0)).length() - 0.40 - 0.05 * (a * 5.0).sin() - wave * 0.02;
        let mut out = (
            if d < 0.0 {
                if q.y < 0.22 + 0.08 * (a * 4.0).sin() { mat::FILTH } else { meat(d, -wave, 0.03, mat::MUSCLE) }
            } else {
                mat::AIR
            },
            d,
        );
        let n = (a / TAU * 13.0).round() * TAU / 13.0;
        let w = vec3(n.cos(), 0.0, n.sin());
        let base = w * 0.72 + Vec3::Y * 0.46;
        out = add(
            out,
            mat::BONE,
            horn(q, base, base + Vec3::Y * 0.24 - w * 0.05, base + Vec3::Y * 0.36 - w * 0.34, 0.07),
        );
        out
    })
}

/// Toglie le punte che non toccano il resto: cadrebbero appena qualcuno guarda.
fn sound(g: Grid) -> Grid {
    let mut p = prop::Prop::new(0, Vec3::ZERO, 0.0, g);
    p.body.grid.tidy();
    for i in p.check().loose {
        p.body.grid.remove(i);
    }
    p.body.grid
}

/// Un esemplare per la grafica, che ne prepara la superficie all'avvio.
pub fn sample() -> Grid {
    shape().clone()
}

// ----------------------------------------------------------------------- mondo

impl World {
    pub fn spawn_nest(&mut self, at: Vec3) {
        let mut ribs = vec![];
        for k in 0..6u32 {
            let a = (k as f32 + 0.5) * TAU / 6.0;
            let r = 2.7;
            // l'origine della griglia è l'angolo: la giro perché la curva guardi il centro
            let q = Quat::from_rotation_y(-a + std::f32::consts::PI);
            let foot = at + vec3(a.cos(), 0.0, a.sin()) * r;
            let corner = foot - q * vec3(0.62, 0.0, 0.36);
            let i = self.add(
                corner,
                -a + std::f32::consts::PI,
                sound(rib(2.3 + 0.5 * hash3(IVec3::splat(k as i32), 3), k)),
            );
            ribs.push(self.props[i].body.id);
        }
        let i = self.add(at - vec3(1.4, 0.0, 1.4), 0.0, sound(mound()));
        ribs.push(self.props[i].body.id);
        let sacs = (0..SACS)
            .map(|k| {
                let a = (k as f32 + 0.5) * TAU / SACS as f32 + 0.25;
                let p = at + vec3(a.cos(), 0.0, a.sin()) * OUT;
                self.ids += 1;
                let g = shape().clone();
                let yaw = a * 2.3;
                Sac {
                    pool: 1.0,
                    body: Body::new(self.ids, g, Pose::from_parts(p, Quat::from_rotation_y(yaw))),
                    alive: true,
                    yaw,
                    next: 0.6 + 1.7 * k as f32,
                    sent: k,
                    sway: Vec2::ZERO,
                    sway_v: Vec2::ZERO,
                }
            })
            .collect();
        self.nest = Some(Nest { at, filth: Filth::new(at, 4), sacs, awake: false, pure: None, ribs, t: 0.0 });
    }

    /// Toglie sporco entro `r` da `at`, tanto quanto dice `f` in quel punto, e lo fa schizzare via.
    pub(super) fn scour(&mut self, at: Vec3, r: f32, dir: Vec3, force: f32, f: impl Fn(Vec3) -> f32, out: &mut Out) {
        let Some(n) = &mut self.nest else { return };
        let gone = n.filth.change(at, r, |p| -f(p).max(0.0));
        if gone.is_empty() {
            return;
        }
        let step = (gone.len() / 14).max(1);
        let cells = gone.iter().step_by(step).map(|p| (*p + Vec3::Y * 0.08, mat::FILTH)).collect();
        out.ev.push(Ev::Voxels { cells, size: 0.06, dir, force });
    }

    /// Per le prove automatiche: un colpo a una sacca, e una passata di pulizia.
    pub fn strike_sac(&mut self, k: usize, at: Vec3, out: &mut Out) {
        self.hit_sac(k, at, Vec3::NEG_X, &super::SLUG, out);
    }
    pub fn wash(&mut self, at: Vec3, r: f32, out: &mut Out) {
        self.scour(at, r, Vec3::Y, 3.0, |_| 2.0, out);
    }

    /// Quanto è spesso lo sporco sotto un punto, 0..1.
    pub fn dirt(&self, p: Vec3) -> f32 {
        self.nest.as_ref().map_or(0.0, |n| if p.y < 0.25 { n.filth.under(p) } else { 0.0 })
    }

    pub(super) fn hit_sac(&mut self, k: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let Some(n) = &mut self.nest else { return };
        let s = &mut n.sacs[k];
        if !s.alive {
            return;
        }
        n.awake = true;
        let pose = s.body.pose;
        let radius = 0.10 + shot.radius * 0.8;
        let g = &mut s.body.grid;
        let local = pose.inverse_transform_point(at + dir * radius * 0.45);
        let gone = g.strike(local, pose.rotation.inverse() * dir, radius, shot.power * 0.8, shot.pierce);
        let mut dust: Vec<(Vec3, u8)> = gone.iter().map(|(l, m)| (pose.transform_point(*l), *m)).collect();
        for cells in g.components().into_iter().skip(1) {
            dust.extend(cells.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.cells[i])));
            cells.iter().for_each(|&i| _ = g.remove(i));
        }
        out.ev.push(Ev::Voxels { cells: dust, size: VOX, dir, force: shot.force.max(1.0) });
        s.sway_v += vec2(dir.x, dir.z) * shot.force.powf(0.6) * 0.9;
        s.pool -= shot.power * 0.028 + shot.force * 0.010;
        if s.pool <= 0.0 {
            self.pop_sac(k, dir, out);
        }
    }

    fn pop_sac(&mut self, k: usize, dir: Vec3, out: &mut Out) {
        let n = self.nest.as_mut().unwrap();
        let s = &mut n.sacs[k];
        s.alive = false;
        let (pose, c) = (s.body.pose, s.center());
        // si apre a spicchi
        let g = &mut s.body.grid;
        let mut parts = vec![vec![]; 7];
        for i in g.solid() {
            let p = g.center(g.cell_of(i));
            let a = ((p.z.atan2(p.x) / TAU).rem_euclid(1.0) * 6.0) as usize % 6;
            parts[if p.y > 1.05 { 6 } else { a }].push(i);
        }
        for cells in parts.iter().filter(|c| c.len() > 20) {
            let piece = g.extract(cells);
            let mid = pose.transform_point(piece.centroid());
            let away = (flat(mid - c).normalize_or(Vec3::X) + Vec3::Y * 0.7).normalize();
            let r = &mut self.rng;
            let ang = vec3(r.s(), r.s(), r.s()) * 7.0;
            let vel = away * (3.0 + 2.0 * r.f()) + dir * 1.5;
            out.groups.push(Group { items: vec![(piece, pose)], links: vec![], vel, ang });
        }
        let r = &mut self.rng;
        let goo = (0..80).map(|k| {
            let p = c + vec3(r.s(), r.s(), r.s()) * 0.35;
            (p, if k % 4 == 0 { mat::FILTH } else { mat::FLESH })
        });
        out.ev.push(Ev::Voxels { cells: goo.collect(), size: 0.07, dir: Vec3::Y, force: 6.0 });
        out.ev.push(Ev::Died(c, false));
        out.ev.push(Ev::Sound(Snd::Splat, c, 1.0));
        out.ev.push(Ev::Sound(Snd::Groan, c, 0.9));
        out.ev.push(Ev::Dust(c, 8.0));
        let left = n.alive();
        let (at, base) = (flat(c), 1.0);
        out.ev.push(Ev::Label(match left {
            0 => "Ultima sacca scoppiata: ora ripulisci la zona".into(),
            1 => "Sacca scoppiata: ne resta una".to_string(),
            n => format!("Sacca scoppiata: ne restano {n}"),
        }));
        self.scour(at, 1.5, Vec3::Y, 4.0, |p| base - 0.5 * flat(p - at).length(), out);
    }

    /// Dove una sacca può essere colpita dal raggio.
    pub(super) fn ray_sacs(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, usize, Vec3, u8)> {
        let mut best: Option<(f32, usize, Vec3, u8)> = None;
        for (i, s) in self.nest.iter().flat_map(|n| n.sacs.iter().enumerate()).filter(|s| s.1.alive) {
            let b = &s.body;
            if let Some(h) = super::voxel::raycast_world(&b.grid, &b.pose, o, d, best.map_or(max, |b| b.0)) {
                best = Some((h.t, i, b.pose.rotation * h.normal, b.grid.get(h.cell)));
                continue;
            }
            // attraverso un buco si colpisce ciò che c'è dentro
            let to = s.center() - o;
            let t = to.dot(d);
            if t > 0.0 && t < best.map_or(max, |b| b.0) && (to - d * t).length() < 0.36 {
                best = Some((t, i, -d, mat::FILTH));
            }
        }
        best
    }

    pub(super) fn run_nest(&mut self, out: &mut Out) {
        let Some(mut n) = self.nest.take() else { return };
        n.t += DT;
        let close = self.players.iter().map(|p| flat(p.pos - n.at).length()).fold(f32::MAX, f32::min);
        if !n.awake && n.pure.is_none() && close < EARS {
            n.awake = true;
            out.ev.push(Ev::Sound(Snd::Roar, n.at, 1.0));
            out.ev.push(Ev::Label("Il nido si è svegliato: fai scoppiare le sacche".into()));
        }
        for k in 0..n.sacs.len() {
            let s = &mut n.sacs[k];
            if !s.alive {
                continue;
            }
            // chi sta per uscire la fa tremare
            s.next -= if n.awake && close < EARS * 1.6 { DT } else { 0.0 };
            let load = if n.awake { (1.0 - s.next / 0.8).clamp(0.0, 1.0) } else { 0.0 };
            s.sway_v += (-s.sway * 90.0 - s.sway_v * 7.0) * DT;
            s.sway += s.sway_v * DT;
            let t = n.t * 1.6 + k as f32 * 1.7;
            let shake = vec2((n.t * 57.0).sin(), (n.t * 49.0).cos()) * 0.035 * load;
            let l = s.sway.clamp_length_max(0.35) + vec2(t.sin(), (t * 0.8).cos()) * 0.02 + shake;
            let q = Quat::from_scaled_axis(vec3(l.y, 0.0, -l.x)) * Quat::from_rotation_y(s.yaw);
            s.body.prev = s.body.pose;
            s.body.pose = Pose::from_parts(s.body.pose.translation, q);
            let at = s.at();
            if self.tick % 20 == k as u32 * 5 {
                n.filth.change(at, 3.2, |_| 0.02 * DT * 20.0);
            }
            if n.sacs[k].next <= 0.0 {
                self.hatch(&mut n.sacs[k], n.at, out);
            }
        }
        // chi gioca non le attraversa
        for s in n.sacs.iter().filter(|s| s.alive) {
            for p in self.players.iter_mut().filter(|p| p.pos.y < 1.2) {
                let d = flat(p.pos - s.at());
                if d.length() < 0.80 {
                    p.pos += d.normalize_or(Vec3::X) * (0.80 - d.length()) * 0.6;
                }
            }
        }
        if n.pure.is_none() && n.alive() == 0 && self.tick % 10 == 0 && n.filth.left() < ENOUGH {
            n.pure = Some(0.0);
            out.ev.push(Ev::Purified(n.at));
            out.ev.push(Ev::Sound(Snd::Bell, n.at, 1.0));
            out.ev.push(Ev::Label("ZONA PURIFICATA".into()));
            self.players.iter_mut().for_each(|p| p.hp = 100.0);
        }
        if let Some(t) = &mut n.pure {
            let was = *t;
            *t += DT;
            // un'onda dal centro si porta via il resto, e quando passa le ossa cedono
            if *t < 2.0 {
                let r = *t * 7.0;
                let at = n.at;
                n.filth.change(at, r, |_| -4.0 * DT);
            } else if was < 2.0 {
                n.filth.change(n.at, 15.0, |_| -1.0);
            }
            if was < 0.5 && *t >= 0.5 {
                let old = self.chunks.len();
                for id in &n.ribs {
                    let Some(w) = self.props.iter().position(|p| p.body.id == *id) else { continue };
                    let g = &mut self.props[w].body.grid;
                    let feet: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y < 2).collect();
                    feet.into_iter().for_each(|i| _ = g.remove(i));
                    let at = self.props[w].body.pose.translation;
                    self.settle(w, at, out);
                }
                // cadono in fuori, ognuna dal suo lato
                for c in self.chunks.iter().skip(old) {
                    let b = &mut self.phys.bodies[c.rb];
                    let away = flat(b.center_of_mass() - n.at).normalize_or(Vec3::X);
                    b.set_angvel(Vec3::Y.cross(away) * 2.2, true);
                    b.set_linvel(away * 1.5 + Vec3::Y * 0.8, true);
                }
                self.wake(n.at);
            }
        }
        self.nest = Some(n);
    }

    fn hatch(&mut self, s: &mut Sac, mid: Vec3, out: &mut Out) {
        let (fleas, flayed) = (self.fleas.len(), self.pack.len());
        let big = s.sent % 3 == 1;
        let (big, small) = match (fleas < MAX_FLEAS, flayed < MAX_FLAYED) {
            (true, true) => (big, !big),
            (a, b) => (b, a),
        };
        if !big && !small {
            s.next = 1.0;
            return;
        }
        s.next = EVERY;
        s.sent += 1;
        let n = flat(s.at() - mid).normalize_or(Vec3::X);
        let yaw = (-n.x).atan2(-n.z);
        let at = flat(s.at());
        let top = s.center() + Vec3::Y * 0.7;
        out.ev.push(Ev::Sound(Snd::Splat, top, 0.8));
        out.ev.push(Ev::Voxels { cells: vec![(top, mat::FLESH); 14], size: 0.05, dir: Vec3::Y, force: 3.0 });
        if big {
            let mut f = Flayed::new(at, yaw, Mode::Fight, &mut self.ids, &mut self.rng);
            f.burst_out(1.5, n * 4.0 + Vec3::Y * 3.2);
            self.pack.push(f);
        }
        for i in 0..if small { 2.min(MAX_FLEAS - fleas) } else { 0 } {
            let side = n.cross(Vec3::Y) * (i as f32 * 2.0 - 1.0);
            let i = self.spawn_flea(at + side * 0.2, yaw, Mode::Fight);
            let v = n * (2.5 + self.rng.f() * 2.0) + side * 1.6 + Vec3::Y * (3.5 + self.rng.f());
            self.fleas[i].burst_out(1.5, v);
        }
    }
}
