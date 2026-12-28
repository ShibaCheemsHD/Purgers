//! Il paesaggio lontano. Vicino a chi gioca ogni struttura è un pezzo vero, che si rompe; oltre, la mappa è divisa in
//! riquadri e ognuno è una maglia sola: terreno, campi e strutture già fusi e ridotti a poche facce, preparati quando si
//! costruisce la zona. Così si vede fino al bordo e la scheda video ha meno lavoro, non di più.
use super::mesh::{self, Buf};
use super::skin::{GROUND, ROCK};
use super::{Look, Mats, View, style};
use crate::sim::meadow::{BURNT, CUT, Crop};
use crate::sim::soil::{GRAIN, HALF, PATCHES, Soil};
use crate::sim::voxel::mat;
use crate::sim::{Body, Mode, World as Sim};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshTag, VertexAttributeValues as Values};
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// Lato di un riquadro, in metri: due zone di terreno.
pub const SIDE: f32 = 48.0;
const ROW: usize = (HALF * 2.0 / SIDE) as usize;
/// Un riquadro è vero quando il suo punto più vicino sta entro questi metri; torna finto solo un po' più in là.
const NEAR: (f32, f32) = (84.0, 96.0);
/// Oltre questi metri basta una forma ancora più semplice.
const PLAIN: f32 = 220.0;
/// Le due forme: quanto è grande una casella rispetto al pezzo, e ogni quanti metri c'è un punto di terreno.
const FORMS: [(f32, f32); 2] = [(0.27, 4.0), (0.51, 8.0)];
/// Le strutture più piccole di così, in raggio, da lontano non si noterebbero.
const SMALL: f32 = 1.5;

/// Una superficie con i numeri in chiaro, da copiare nel mondo.
#[derive(Default)]
pub struct Raw {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Raw {
    fn of(m: &Mesh) -> Option<Raw> {
        let list = |a| m.attribute(a).and_then(Values::as_float3).map(|v| v.iter().map(|p| Vec3::from(*p)).collect());
        let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
        let Some(Indices::U32(idx)) = m.indices() else { return None };
        Some(Raw { pos: list(Mesh::ATTRIBUTE_POSITION)?, nor: list(Mesh::ATTRIBUTE_NORMAL)?, col: col.clone(), idx: idx.clone() })
    }
    /// Un pezzo ridotto a poche facce: più è grande, più grosse.
    fn body(b: &Body) -> Option<[Raw; 2]> {
        Raw::of(&mesh::build(&b.grid, false)?).map(|r| {
            // quattro caselle per lato, con un confine nel mezzo: un tronco sta a cavallo e resta un tronco, un cipresso
            // resta stretto e alto
            let (lo, hi) = r.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            FORMS.map(|(part, _)| r.coarse((lo + hi) * 0.5, ((hi - lo) * part).clamp(Vec3::splat(0.4), Vec3::splat(part * 12.6))))
        })
    }
    /// Un punto solo per casella. `thin.rs` tiene divisi lati e materiali perché si guarda da vicino: qui no, vince il
    /// materiale più diffuso, e restano dieci volte meno facce.
    fn coarse(&self, mid: Vec3, cell: Vec3) -> Raw {
        struct Spot {
            pos: Vec3,
            n: f32,
            kinds: Vec<([u32; 3], [f32; 4], f32)>,
        }
        let mut at: HashMap<IVec3, u32> = HashMap::new();
        let mut spots: Vec<Spot> = vec![];
        let to: Vec<u32> = (0..self.pos.len())
            .map(|i| {
                let k = *at.entry(((self.pos[i] - mid) / cell).floor().as_ivec3()).or_insert_with(|| {
                    spots.push(Spot { pos: Vec3::ZERO, n: 0.0, kinds: vec![] });
                    spots.len() as u32 - 1
                });
                let (s, c) = (&mut spots[k as usize], self.col[i]);
                (s.pos, s.n) = (s.pos + self.pos[i], s.n + 1.0);
                let id = [0, 1, 2].map(|k| c[k].to_bits());
                match s.kinds.iter_mut().find(|x| x.0 == id) {
                    Some(x) => (x.1[3], x.2) = (x.1[3] + c[3], x.2 + 1.0),
                    None => s.kinds.push((id, c, 1.0)),
                }
                k
            })
            .collect();
        let pos: Vec<Vec3> = spots.iter().map(|s| s.pos / s.n).collect();
        let kind: Vec<([f32; 3], f32)> = spots
            .iter()
            .map(|s| {
                let k = s.kinds.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
                ([k.1[0], k.1[1], k.1[2]], k.1[3] / k.2)
            })
            .collect();
        let mut done = std::collections::HashSet::new();
        let (mut idx, mut nor) = (vec![], vec![Vec3::ZERO; pos.len()]);
        // il materiale è un numero: fra due punti diversi la scheda video passerebbe per tutti quelli in mezzo, e la
        // faccia si riempirebbe di righe colorate. Ogni faccia ne ha uno solo, e il punto sul confine si raddoppia.
        let mut ends: Vec<(u32, [f32; 3])> = vec![];
        let mut end: HashMap<(u32, [u32; 3]), u32> = HashMap::new();
        for t in self.idx.as_chunks::<3>().0 {
            let t = t.map(|i| to[i as usize]);
            let mut key = t;
            key.sort_unstable();
            if key[0] == key[1] || key[1] == key[2] || !done.insert(key) {
                continue;
            }
            let [a, b, c] = t.map(|i| pos[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|i| nor[*i as usize] += n);
            let [a, b, c] = t.map(|i| kind[i as usize].0);
            let one = if b == c { b } else { a };
            idx.extend(t.map(|i| {
                *end.entry((i, one.map(f32::to_bits))).or_insert_with(|| {
                    ends.push((i, one));
                    ends.len() as u32 - 1
                })
            }));
        }
        let at = |e: &(u32, [f32; 3])| e.0 as usize;
        Raw {
            nor: ends.iter().map(|e| nor[at(e)].normalize_or(Vec3::Y)).collect(),
            col: ends.iter().map(|e| [e.1[0], e.1[1], e.1[2], kind[at(e)].1]).collect(),
            pos: ends.iter().map(|e| pos[at(e)]).collect(),
            idx,
        }
    }
    fn add(&self, b: &mut Buf, body: &Body) {
        let k = b.pos.len() as u32;
        for ((p, n), c) in self.pos.iter().zip(&self.nor).zip(&self.col) {
            b.like(body.pose.transform_point(*p), body.pose.rotation * *n, *c);
        }
        b.idx.extend(self.idx.iter().map(|i| i + k));
    }
}
fn radius(b: &Body) -> f32 {
    b.grid.dims.as_vec3().length() * b.grid.size * 0.5
}
/// Il riquadro in cui cade un punto.
fn tile(p: Vec3) -> usize {
    let at = |v: f32| (((v + HALF) / SIDE).max(0.0) as usize).min(ROW - 1);
    at(p.x) + at(p.z) * ROW
}
fn corner(k: usize) -> Vec2 {
    vec2((k % ROW) as f32, (k / ROW) as f32) * SIDE - HALF
}

/// Le strutture di un riquadro: chi c'è adesso, in un numero solo.
type Sign = Vec<u64>;
fn signs(sim: &Sim) -> Sign {
    let mut out = vec![0; ROW * ROW];
    for b in sim.props.iter().map(|p| &p.body).filter(|b| b.grid.twin().is_some()) {
        out[tile(b.pose.translation)] ^= (b.id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    out
}

/// Ciò che si prepara insieme alla zona.
#[derive(Default)]
pub struct Afar {
    /// Ogni stampo, ridotto.
    casts: Arc<HashMap<usize, [Raw; 2]>>,
    tiles: Vec<[Option<Mesh>; 2]>,
    signs: Sign,
    /// Uno scorticato e una pulce, in una maglia sola.
    herd: [Option<Mesh>; 2],
}
impl Afar {
    pub fn bake(sim: &Sim) -> Afar {
        if sim.soil.flat() || sim.fence.is_some() {
            return Afar::default();
        }
        let begun = std::time::Instant::now();
        let mut once: HashMap<usize, &Body> = HashMap::new();
        for b in sim.props.iter().map(|p| &p.body).filter(|b| radius(b) > SMALL) {
            if let Some(t) = b.grid.twin() {
                once.entry(t).or_insert(b);
            }
        }
        let once: Vec<_> = once.into_iter().collect();
        let casts = spread(&once, |(t, b)| Raw::body(b).map(|r| (*t, r))).into_iter().flatten().collect();
        let mut per = vec![vec![]; ROW * ROW];
        sim.props.iter().map(|p| &p.body).for_each(|b| per[tile(b.pose.translation)].push(b));
        let list: Vec<usize> = (0..ROW * ROW).collect();
        let tiles = spread(&list, |k| [0, 1].map(|form| fuse(sim, &casts, &per[*k], *k, form)));
        if std::env::args().any(|a| a == "--conta") {
            let size = |k: usize| tiles.iter().filter_map(|t| t[k].as_ref()?.indices()).map(|i| i.len() / 3).sum::<usize>();
            println!("LONTANO: triangoli in tutta la mappa {} e {}, pronto in {:?}", size(0), size(1), begun.elapsed());
        }
        Afar { casts: Arc::new(casts), tiles, signs: signs(sim), herd: [beast(true, sim), beast(false, sim)] }
    }
}
/// Un nemico in piedi, tutto d'un pezzo e semplice.
fn beast(big: bool, sim: &Sim) -> Option<Mesh> {
    let mut w = Sim::new(1);
    w.clear();
    // da così lontano uno vale l'altro: basta che sia uno di quelli della zona
    w.breeds = sim.breeds.clone();
    if big {
        w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
    } else {
        w.spawn_flea(Vec3::ZERO, 0.0, Mode::Dummy);
    }
    let up = Vec3::Y * w.soil.at(Vec3::ZERO);
    let mut b = Buf::default();
    for body in w.beasts() {
        let Some(full) = mesh::build(&body.grid, false) else { continue };
        if let Some(r) = Raw::of(&full) {
            r.coarse(Vec3::splat(0.07), Vec3::splat(if big { 0.24 } else { 0.17 })).add(&mut b, body);
        }
    }
    b.pos.iter_mut().for_each(|p| *p = (Vec3::from(*p) - up).to_array());
    b.mesh().map(mesh::pressed)
}
/// Lo stesso lavoro su ogni voce, diviso fra i processori; l'ordine resta.
fn spread<T: Sync, R: Send>(list: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let work = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let run = || {
            let mut mine = vec![];
            while let Some((k, t)) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|k| Some((k, list.get(k)?))) {
                mine.push((k, f(t)));
            }
            mine
        };
        let jobs: Vec<_> = (0..work).map(|_| s.spawn(run)).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|r| r.1).collect()
}

/// Un riquadro intero in una maglia sola.
fn fuse(sim: &Sim, casts: &HashMap<usize, [Raw; 2]>, bodies: &[&Body], k: usize, form: usize) -> Option<Mesh> {
    let mut b = Buf::default();
    land(&mut b, sim, corner(k), FORMS[form].1);
    for body in bodies {
        if let Some(r) = body.grid.twin().and_then(|t| casts.get(&t)) {
            r[form].add(&mut b, body);
        }
    }
    b.mesh().map(mesh::pressed)
}
/// Il campo alto che copre il terreno attorno a un punto: di che materia è, e quanto è alto.
fn crop(sim: &Sim, at: Vec2) -> Option<(u8, f32)> {
    let p = ((at + HALF) / GRAIN).as_ivec2();
    if p.min_element() < 0 || p.max_element() >= PATCHES as i32 || sim.meadow.cells.is_empty() {
        return None;
    }
    let c = sim.meadow.cells[p.x as usize + p.y as usize * PATCHES];
    if c & (CUT | BURNT) != 0 {
        return None;
    }
    let crop = Crop::of(c);
    let m = match crop {
        Crop::Wheat => mat::WHEAT,
        Crop::Dead => mat::HAY,
        Crop::Sun => mat::PETAL,
        Crop::Corn | Crop::Reed => mat::STALK,
        _ => return None,
    };
    Some((m, crop.tall() * 0.7))
}
fn land(b: &mut Buf, sim: &Sim, from: Vec2, step: f32) {
    let n = (SIDE / step) as usize;
    let soil: &Soil = &sim.soil;
    let normal = |p: Vec3| {
        let d = |a: Vec3| (soil.at(p + a * step * 0.5) - soil.at(p - a * step * 0.5)) / step;
        vec3(d(Vec3::X), 0.0, d(Vec3::Z))
    };
    let spot = |i: usize, j: usize| {
        let p = soil.on(vec3(from.x + i as f32 * step, 0.0, from.y + j as f32 * step));
        (p, normal(p))
    };
    let spots: Vec<_> = (0..(n + 1) * (n + 1)).map(|k| spot(k % (n + 1), k / (n + 1))).collect();
    let put = |b: &mut Buf, (p, slope): (Vec3, Vec3), m: Option<(u8, f32)>| {
        let wall = ((slope.length() - 0.75) / 0.9).clamp(0.0, 1.0);
        let up = (Vec3::Y - slope).normalize();
        match m {
            Some((m, h)) => {
                // tra i girasoli si vede il verde delle foglie: tutto petali sarebbe una lastra arancione
                let leaves = if m == mat::PETAL { 0.48 } else { 0.0 };
                b.vertex(p + Vec3::Y * h, up, [m, if leaves > 0.0 { mat::STALK } else { m }, 0], [leaves, 0.0], 0.62, 0.0);
                // il grano è anche il segno del vento (vedi `put` in meadow.rs): senza questo zero volerebbe via
                b.torn.last_mut().unwrap()[1] = 0.0;
            }
            None => b.vertex(p, up, [GROUND, ROCK, 0], [wall, 0.0], 0.5, 0.0),
        }
    };
    // che campo c'è in un punto: si guarda nel tondo attorno. Chi sta in fila lascia vuoti, e in mezzo al suo campo ne
    // copre meno di metà: basta un quinto. Le viti sono così rade che da lontano resta la terra (vedi `crop`)
    let field = |at: Vec2| {
        let mut all: Vec<((u8, f32), u32)> = vec![];
        for k in 0..24 {
            let o = Vec2::from_angle(k as f32 * 2.4) * 0.45 * (k as f32).sqrt();
            let Some(m) = crop(sim, at + o) else { continue };
            match all.iter_mut().find(|a| a.0.0 == m.0) {
                Some(a) => a.1 += 1,
                None => all.push((m, 1)),
            }
        }
        all.into_iter().max_by_key(|a| a.1).filter(|a| a.1 >= if a.0.0 == mat::PETAL || a.0.0 == mat::STALK { 5 } else { 12 }).map(|a| a.0)
    };
    let fields: Vec<_> = spots.iter().map(|s| field(s.0.xz())).collect();
    for k in 0..n * n {
        let (i, j) = (k % n, k / n);
        // il bordo passa dove il campo finisce davvero e taglia la casella di traverso: a caselle intere verrebbe a scaletta
        let ring = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)].map(|c| c.0 + c.1 * (n + 1));
        for (q, m) in ring.iter().enumerate().filter_map(|(q, r)| Some((q, fields[*r]?))) {
            if ring[..q].iter().any(|r| fields[*r].is_some_and(|f| f.0 == m.0)) {
                continue;
            }
            let is = |f: Option<(u8, f32)>| f.is_some_and(|f| f.0 == m.0);
            // i punti in giro, e quali stanno sul bordo
            let mut line: Vec<((Vec3, Vec3), bool)> = vec![];
            for q in 0..4 {
                let (a, c) = (ring[q], ring[(q + 1) % 4]);
                if is(fields[a]) {
                    line.push((spots[a], false));
                }
                if is(fields[a]) != is(fields[c]) {
                    let (mut yes, mut no) = if is(fields[a]) { (spots[a].0.xz(), spots[c].0.xz()) } else { (spots[c].0.xz(), spots[a].0.xz()) };
                    for _ in 0..5 {
                        let mid = (yes + no) * 0.5;
                        if is(field(mid)) { yes = mid } else { no = mid }
                    }
                    let p = soil.on(vec3(yes.x, 0.0, yes.y));
                    line.push(((p, normal(p)), true));
                }
            }
            let first = b.pos.len() as u32;
            line.iter().for_each(|l| put(b, l.0, Some(m)));
            b.idx.extend((2..line.len() as u32).flat_map(|q| [first, first + q - 1, first + q]));
            // dove il campo finisce serve il fianco, o sotto le spighe si vedrebbe il cielo
            for q in 0..line.len() {
                let (a, c) = (line[q], line[(q + 1) % line.len()]);
                if !(a.1 && c.1) {
                    continue;
                }
                let first = b.pos.len() as u32;
                for (p, s) in [a.0, c.0] {
                    put(b, (p, s), Some(m));
                    put(b, (p - Vec3::Y * (m.1 + 0.4), s), Some(m));
                }
                b.idx.extend([0, 1, 3, 0, 3, 2].map(|i| first + i));
            }
        }
        // sotto il campo la terra c'è lo stesso: il riquadro accanto può avere caselle di un'altra misura
        let first = b.pos.len() as u32;
        ring.iter().for_each(|r| put(b, spots[*r], None));
        b.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    // un orlo che scende: chiude le fessure col terreno vero
    let edge = |b: &mut Buf, line: Vec<usize>| {
        let first = b.pos.len() as u32;
        for k in &line {
            let (p, s) = spots[*k];
            put(b, (p, s), None);
            put(b, (p - Vec3::Y * 3.0, s), None);
        }
        for k in 0..line.len() as u32 - 1 {
            let a = first + k * 2;
            b.idx.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    };
    let w = n + 1;
    edge(b, (0..w).collect());
    edge(b, (0..w).rev().map(|k| k + n * w).collect());
    edge(b, (0..w).rev().map(|k| k * w).collect());
    edge(b, (0..w).map(|k| k * w + n).collect());
}

/// Quali riquadri sono veri adesso.
#[derive(Resource, Default)]
pub struct Split {
    near: Vec<bool>,
}
impl Split {
    /// Qui le cose si disegnano una per una?
    pub fn real(&self, p: Vec3) -> bool {
        self.near.is_empty() || self.near[tile(p)]
    }
}
#[derive(Component)]
pub struct Far;
#[derive(Default)]
pub struct Shown {
    epoch: Option<u32>,
    age: u32,
    tiles: Vec<Entity>,
    /// Le due forme di ogni riquadro, e se ora c'è la più semplice.
    forms: Vec<([Handle<Mesh>; 2], bool)>,
}

pub fn update(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mut split: ResMut<Split>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Far>>,
    mut seen: Query<&mut Visibility, With<Far>>,
    mut shown: Local<Shown>,
) {
    if shown.epoch != Some(view.epoch) {
        old.iter().for_each(|e| cmd.entity(e).despawn());
        let tiles = std::mem::take(&mut view.afar.tiles);
        split.near = vec![true; tiles.len()];
        *shown = Shown { epoch: Some(view.epoch), age: view.sim.props.age, ..default() };
        for t in tiles {
            let t = t.map(|m| m.map_or(default(), |m| meshes.add(m)));
            let look = (Mesh3d(t[1].clone()), MeshMaterial3d(mats.5.clone()));
            let e = cmd.spawn((Far, style::Bare, NotShadowCaster, NotShadowReceiver, Visibility::Hidden, look)).id();
            shown.tiles.push(e);
            shown.forms.push((t, true));
        }
    }
    if shown.tiles.is_empty() {
        return;
    }
    let eye = look.eye().xz();
    for k in 0..shown.tiles.len() {
        let d = ((corner(k) + SIDE * 0.5 - eye).abs() - SIDE * 0.5).max(Vec2::ZERO).length();
        let near = d < if split.near[k] { NEAR.1 } else { NEAR.0 };
        if split.near[k] != near {
            split.near[k] = near;
        }
        let (e, plain) = (shown.tiles[k], d > PLAIN);
        if shown.forms[k].1 != plain {
            shown.forms[k].1 = plain;
            cmd.entity(e).insert(Mesh3d(shown.forms[k].0[plain as usize].clone()));
        }
        if let Ok(mut v) = seen.get_mut(e) {
            v.set_if_neq(if near { Visibility::Hidden } else { Visibility::Visible });
        }
    }
    // qualcosa è crollato laggiù, o sta per tornare finto un riquadro dove si è combattuto
    if shown.age != view.sim.props.age {
        let view = &mut *view;
        let now = signs(&view.sim);
        let old = &mut view.afar.signs;
        let far = |k: &usize| !split.near[*k];
        let Some(k) = (0..now.len()).filter(|k| now[*k] != old[*k]).find(far) else {
            // i vicini cambiati si rifanno quando ci si allontana
            if now == *old {
                shown.age = view.sim.props.age;
            }
            return;
        };
        old[k] = now[k];
        let sim = &view.sim;
        let bodies: Vec<_> = sim.props.iter().map(|p| &p.body).filter(|b| tile(b.pose.translation) == k).collect();
        let t = [0, 1].map(|form| fuse(sim, &view.afar.casts, &bodies, k, form).map_or(default(), |m| meshes.add(m)));
        cmd.entity(shown.tiles[k]).insert(Mesh3d(t[shown.forms[k].1 as usize].clone()));
        shown.forms[k].0 = t;
    }
}

/// Oltre questi metri un gruppo in marcia non si distingue più.
const HERD: f32 = 420.0;
#[derive(Component)]
pub struct Herd;
#[derive(Default)]
pub struct Drove {
    epoch: Option<u32>,
    looks: [Handle<Mesh>; 2],
    /// Scorticati e pulci già in scena; quelli che avanzano aspettano nascosti.
    all: [Vec<Entity>; 2],
}
/// Le pattuglie e le guardie che la simulazione non ha ancora creato si vedono lo stesso: ferme o in marcia dove stanno
/// davvero, disposte come compariranno. Quando ci si avvicina, o ci si spara, prendono corpo nello stesso punto.
pub fn herd(
    mut cmd: Commands,
    mut view: ResMut<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Herd>>,
    mut tr: Query<(&mut Transform, &mut Visibility), With<Herd>>,
    mut drove: Local<Drove>,
) {
    if drove.epoch != Some(view.epoch) {
        old.iter().for_each(|e| cmd.entity(e).despawn());
        let looks = std::mem::take(&mut view.afar.herd).map(|m| m.map_or(default(), |m| meshes.add(m)));
        *drove = Drove { epoch: Some(view.epoch), looks, ..default() };
        return;
    }
    let sim = &view.sim;
    let Some(s) = &sim.shift else { return };
    let eye = look.eye();
    let mut spots: [Vec<Transform>; 2] = default();
    let mut put = |big: bool, at: Vec2, to: Vec2, i: usize, walks: bool| {
        let d = to - at;
        let p = sim.soil.on(vec3(at.x, 0.0, at.y));
        let t = sim.time * 7.0 + i as f32 * 2.1;
        let (hop, roll) = if walks { (t.sin().abs() * 0.10, (t * 0.5).sin() * 0.10) } else { (0.0, 0.0) };
        let turn = Quat::from_rotation_y((-d.x).atan2(-d.y)) * Quat::from_rotation_z(roll);
        spots[!big as usize].push(Transform::from_translation(p + Vec3::Y * hop).with_rotation(turn));
    };
    for (at, to, (big, small)) in s.distant() {
        if at.distance(eye.xz()) > HERD {
            continue;
        }
        for i in 0..big + small {
            // la stessa spirale di `berth`
            let p = at + Vec2::from_angle(i as f32 * 2.4) * 1.15 * (i as f32).sqrt();
            put(i < big, p, to.unwrap_or(eye.xz()), i, to.is_some());
        }
    }
    for (p, big) in sim.coming() {
        put(big, p.xz(), eye.xz(), 0, false);
    }
    let Drove { looks, all, .. } = &mut *drove;
    for ((look, all), spots) in looks.iter().zip(all).zip(&spots) {
        for (k, t) in spots.iter().enumerate() {
            match all.get(k).map(|e| tr.get_mut(*e)) {
                Some(Ok((mut q, mut v))) => {
                    *q = *t;
                    v.set_if_neq(Visibility::Visible);
                }
                Some(Err(_)) => {}
                None => {
                    let skin = (Mesh3d(look.clone()), MeshMaterial3d(mats.0.clone()), MeshTag::new(1));
                    all.push(cmd.spawn((Herd, style::Bare, NotShadowCaster, NotShadowReceiver, skin, *t)).id());
                }
            }
        }
        for e in &all[spots.len().min(all.len())..] {
            if let Ok((_, mut v)) = tr.get_mut(*e) {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Una faccia, un materiale: mischiarne due riempie di righe colorate le strutture lontane.
#[test]
fn da_lontano_ogni_faccia_ha_un_materiale_solo() {
    let mut w = Sim::new(1);
    w.clear();
    w.spawn_flayed(Vec3::ZERO, 0.0, Mode::Dummy);
    let mut mixed = 0;
    for body in w.beasts() {
        let Some(r) = mesh::build(&body.grid, false).and_then(|m| Raw::of(&m)) else { continue };
        let r = r.coarse(Vec3::ZERO, Vec3::splat(0.24));
        let id = |i: u32| r.col[i as usize][..3].to_vec();
        mixed += r.idx.as_chunks::<3>().0.iter().filter(|t| id(t[0]) != id(t[1]) || id(t[1]) != id(t[2])).count();
    }
    assert_eq!(mixed, 0);
}
