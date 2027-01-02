//! Dalla griglia nascosta alla superficie che si vede.
//! Metodo "surface nets": un vertice per ogni gruppo di otto cubetti attraversato dal bordo. Poi la forma si
//! distende e la luce scorre continua da una faccia all'altra; si interrompe solo sugli spigoli veri.
use super::skin::{GROUND, ROCK};
use super::thin::{Less, thin};
use crate::sim::Body;
use crate::sim::matter::{Break, of};
use crate::sim::soil::{GRAIN, HALF, Soil, lump};
use crate::sim::voxel::{Form, Grid, RES, hash3, is_stone, mat};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, TaskPool, futures::check_ready};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// `--conta`: le mesh restano leggibili, per sapere quanti triangoli si disegnano.
pub static COUNT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--conta"));
pub fn usage() -> RenderAssetUsages {
    if *COUNT { RenderAssetUsages::default() } else { RenderAssetUsages::RENDER_WORLD }
}

/// Quanto la forma delle cose lavorate segue i cubetti: 0 = curva continua, 1 = tagli netti a 45 e 90 gradi.
const CUT: f32 = 0.55;
/// Quanto restano vivi gli spigoli delle cose lavorate dove sono rotte.
const EDGE: f32 = 0.4;
/// Passate che distendono la superficie; la sabbia ne prende una in più.
const RELAX: usize = 4;
/// Quanto la sabbia può sbordare dai suoi cubetti prima di sparire nel terreno.
const SKIRT: i32 = 4;
/// Margine delle ombre attorno a un blocco.
const SHADE: i32 = SKIRT + 3;
/// Cubetti attorno a un blocco che possono cambiarne la superficie; la sabbia sfumata ne guarda qualcuno in più.
fn reach(g: &Grid) -> i32 {
    RELAX as i32 + if g.cells.contains(&mat::EARTH) { 4 + SKIRT } else { 4 }
}
/// Lato, in cubetti, dei blocchi rifatti uno per uno.
pub const BLOCK: i32 = 20;
/// Oltre questo spessore, in metri, un pezzo conta come massiccio per il tratto nero.
const THICK: f32 = 0.6;
/// Spessore di schegge e tubi.
const SPLINTER: f32 = 0.06;

fn block(lo: i32, hi: i32) -> impl Iterator<Item = IVec3> {
    (lo..=hi).flat_map(move |z| (lo..=hi).flat_map(move |y| (lo..=hi).map(move |x| IVec3::new(x, y, z))))
}

struct Vert {
    pos: Vec3,
    /// Primo degli otto cubetti attorno.
    cell: IVec3,
    /// Quanto si distende: 0 = fermo, sta su qualcosa di intatto e squadrato.
    soft: f32,
    sand: bool,
    /// Coseno dell'angolo oltre il quale uno spigolo resta vivo.
    crease: f32,
    /// Quanto è rotto qui, 0..1: lo shader ci mette la grana della frattura.
    torn: f32,
}
pub(super) struct Paint {
    /// Pienezza attorno: 0.5 in piano, meno sugli spigoli, di più negli incavi.
    pub occl: f32,
    /// Quanto conta ogni materiale qui attorno.
    pub mats: [(u8, f32); 4],
}

/// Materie lavorate: da intere hanno spigoli vivi.
fn made(m: u8) -> bool {
    is_stone(m) || matches!(m, mat::CONCRETE..=mat::IRON)
}
fn crisp(g: &Grid, c: IVec3) -> bool {
    let m = g.get(c);
    // anche il vuoto conta: se lì c'era qualcosa, questo è un taglio
    g.hurt(c) < 0.02 && (m == 0 || made(m))
}

/// Tutta la superficie in una mesh sola.
pub fn build(g: &Grid, glass: bool) -> Option<Mesh> {
    region(g, glass, IVec3::ZERO, g.dims)
}

/// I blocchi in cui si divide una griglia: angolo e fine.
pub fn blocks(g: &Grid) -> Vec<(IVec3, IVec3)> {
    let n = (g.dims + BLOCK - 1) / BLOCK;
    (0..n.x * n.y * n.z)
        .map(|k| IVec3::new(k % n.x, k / n.x % n.y, k / (n.x * n.y)) * BLOCK)
        .map(|lo| (lo, (lo + BLOCK).min(g.dims)))
        .collect()
}

/// Quali blocchi sono cambiati rispetto a prima.
pub fn stale(g: &Grid, old: &Grid) -> Vec<bool> {
    let list = blocks(g);
    // con la sabbia i punti fitti valgono per tutto il pezzo
    let dune = g.cells.contains(&mat::EARTH) && broken(g, IVec3::ZERO, g.dims) != broken(old, IVec3::ZERO, g.dims);
    // una forma può cambiare tutta, non solo cubetti
    let form = |g: &Grid| g.form.as_ref().map(|f| Arc::as_ptr(&f.0));
    if g.dims != old.dims || dune || form(g) != form(old) {
        return vec![true; list.len()];
    }
    let mut out = vec![false; list.len()];
    let n = (g.dims + BLOCK - 1) / BLOCK;
    let reach = reach(g);
    let mut last = IVec3::MIN;
    for i in g.changes(old) {
        // cubetti cambiati in fila toccano gli stessi blocchi
        let c = g.cell_of(i) / 2;
        if c == last {
            continue;
        }
        last = c;
        let lo = (c * 2 - reach).max(IVec3::ZERO) / BLOCK;
        let hi = ((c * 2 + 1 + reach) / BLOCK).min(n - 1);
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    out[(x + n.x * (y + n.y * z)) as usize] = true;
                }
            }
        }
    }
    out
}

/// La superficie di un blocco. I vertici stanno nelle coordinate del pezzo intatto: l'entità va spostata di `-g.home`.
/// Attorno al blocco si calcola un margine, così i blocchi vicini combaciano senza giunture.
/// Il vetro si vede attraverso, quindi ha una mesh a parte (`glass`).
pub fn region(g: &Grid, glass: bool, lo: IVec3, hi: IVec3) -> Option<Mesh> {
    let fine = match &g.form {
        None => false,
        Some((f, _)) if !f.boxy() => true,
        // i blocchi squadrati e intatti sono già esatti: i punti fitti servono dove c'è una rottura
        Some(_) if g.cells.contains(&mat::EARTH) => broken(g, IVec3::ZERO, g.dims),
        Some(_) => broken(g, lo - reach(g), hi + reach(g)),
    };
    surface(g, glass, lo, hi, if fine { g.form.as_ref().map_or(RES, |f| f.0.res()) } else { 1 }, None)
}

/// Come `build` per un pezzo di `Grid::sculpt` che non si rompe mai: la distanza `f` dice dove passano davvero le facce, e
/// gli spigoli restano vivi invece di arrotondarsi sul cubetto.
pub fn forged(g: &Grid, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> Option<Mesh> {
    surface(g, false, IVec3::ZERO, g.dims, RES, Some(f))
}

/// Il punto della cella `c` dove si incontrano le superfici che la attraversano: su una faccia sta sulla faccia, su uno
/// spigolo sullo spigolo, su un angolo nell'angolo. `mean` è la media degli attraversamenti, in lati di cella.
fn keen(f: &(dyn Fn(Vec3) -> f32 + Sync), low: Vec3, step: f32, v: &[f32; 8], mean: Vec3) -> Vec3 {
    let d = |q: Vec3| f(low + q * step) / step;
    let (mut a, mut b) = (Mat3::from_diagonal(Vec3::splat(0.04)), Vec3::ZERO);
    for (i, j) in EDGES {
        if (v[i] > 0.5) == (v[j] > 0.5) {
            continue;
        }
        let (p, q) = (corner(i).as_vec3(), corner(j).as_vec3());
        // tra i due angoli si cerca dove la distanza vera cambia segno
        let (mut lo, mut hi) = if v[i] > 0.5 { (p, q) } else { (q, p) };
        for _ in 0..5 {
            let mid = (lo + hi) * 0.5;
            if d(mid) < 0.0 { lo = mid } else { hi = mid }
        }
        let at = (lo + hi) * 0.5;
        let e = 0.08;
        let n = vec3(
            d(at + Vec3::X * e) - d(at - Vec3::X * e),
            d(at + Vec3::Y * e) - d(at - Vec3::Y * e),
            d(at + Vec3::Z * e) - d(at - Vec3::Z * e),
        )
        .normalize_or_zero();
        a += Mat3::from_cols(n * n.x, n * n.y, n * n.z);
        b += n * n.dot(at - mean);
    }
    let x = a.inverse() * b;
    // mai fuori dalla sua cella: se no le facce si incrociano
    (mean + x).clamp(Vec3::splat(-0.10), Vec3::splat(1.10))
}

/// C'è qualcosa di rotto o incrinato tra `lo` e `hi`? La sabbia non conta, si muove da sola.
fn broken(g: &Grid, lo: IVec3, hi: IVec3) -> bool {
    let Some((form, start)) = &g.form else { return false };
    let (lo, hi) = (lo.max(IVec3::ZERO), hi.min(g.dims));
    (lo.z..hi.z).any(|z| {
        (lo.y..hi.y).any(|y| {
            (lo.x..hi.x).any(|x| {
                let c = IVec3::new(x, y, z);
                g.hurt(c) > 0.02 && !matches!(form.cell(c + *start), 0 | mat::EARTH)
            })
        })
    })
}

/// `s` = punti lungo il lato di un cubetto.
fn surface(
    g: &Grid,
    glass: bool,
    lo: IVec3,
    hi: IVec3,
    s: i32,
    keenly: Option<&(dyn Fn(Vec3) -> f32 + Sync)>,
) -> Option<Mesh> {
    let form = g.form.as_ref().filter(|_| s > 1);
    let reach = reach(g);
    let sand = !glass && g.cells.contains(&mat::EARTH);
    let first = IVec3::from_array([0, 1, 2].map(|a| match lo[a] {
        0 => -if sand { SKIRT * s } else { 1 },
        l => l * s,
    }));
    let last = IVec3::from_array([0, 1, 2].map(|a| hi[a] * s + if sand && hi[a] == g.dims[a] { SKIRT * s } else { 0 }));
    let (lo, hi) = (lo * s, hi * s);
    let reach = if s > 1 && sand { reach + SKIRT * s } else { reach };
    let base = lo - reach;
    let n = hi - lo + 2 * reach;
    let at = |c: IVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let mut dens = vec![0.0f32; (n.x * n.y * n.z) as usize];
    let (from, to) = (base.max(IVec3::ZERO), (base + n).min(g.dims));
    let mut any = false;
    let mut skin = vec![0u8; if s > 1 { dens.len() } else { 0 }];
    if let Some((form, start)) = form {
        any = carved(g, form, *start, glass, base, n, &mut dens, &mut skin);
    }
    let (from, to) = if form.is_some() { (IVec3::ZERO, IVec3::ZERO) } else { (from, to) };
    for z in from.z..to.z {
        for y in from.y..to.y {
            for x in from.x..to.x {
                let c = IVec3::new(x, y, z);
                let m = g.get(c);
                if m == 0 || (m == mat::GLASS) == glass {
                    // il vuoto accanto a una cosa lavorata è vuoto e basta
                    let cut = if m == 0 && !square(g, c) || m != 0 && !made(m) { 0.0 } else { CUT };
                    dens[at(c - base)] = g.density(c) * (1.0 - cut) + (m != 0) as u8 as f32 * cut;
                    any |= m != 0;
                }
            }
        }
    }
    if !any {
        return None;
    }
    if sand && s == 1 {
        heap(g, base, n, &mut dens);
    } else if sand {
        // il mucchio è morbido: basta sfumarlo dai cubetti
        let lo = base.div_euclid(IVec3::splat(s)) - 7;
        let m = (base + n).div_euclid(IVec3::splat(s)) + 8 - lo;
        let mut soft = vec![0.0; (m.x * m.y * m.z) as usize];
        heap(g, lo, m, &mut soft);
        for (i, v) in dens.iter_mut().enumerate() {
            let i = i as i32;
            let c = base + IVec3::new(i % n.x, i / n.x % n.y, i / (n.x * n.y));
            let q = (c.as_vec3() + 0.5) / s as f32 - 0.5 - lo.as_vec3();
            let w = mix(q, |c| soft[(c.x + m.x * (c.y + m.y * c.z)) as usize]);
            *v = v.max(w);
        }
    }
    let full: Vec<u8> = dens.iter().map(|v| (*v > 0.5) as u8).collect();

    let near: [usize; 8] = std::array::from_fn(|k| at(corner(k)));
    let mut ids = vec![u32::MAX; dens.len()];
    let mut verts: Vec<Vert> = vec![];
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let b = IVec3::new(x, y, z);
                let i = at(b);
                let inside: u8 = near.iter().map(|k| full[i + k]).sum();
                if inside == 0 || inside == 8 {
                    continue;
                }
                ids[i] = verts.len() as u32;
                let v = near.map(|k| dens[i + k]);
                let mut new = vert(g, b + base, s, &v, inside as usize);
                if let Some(f) = keenly {
                    let step = g.size / s as f32;
                    let low = g.origin + ((b + base).as_vec3() + 0.5) * step;
                    new.pos = low + keen(f, low, step, &v, (new.pos - low) / step) * step;
                    (new.soft, new.crease) = (0.0, 0.86);
                }
                verts.push(new);
            }
        }
    }

    // una faccia per ogni coppia di vicini divisi dal bordo; `mine` se tocca a questo blocco
    let mut quads: Vec<[u32; 4]> = vec![];
    let mut mine: Vec<bool> = vec![];
    let mut own = false;
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let c = IVec3::new(x, y, z);
                let i = at(c);
                let here = full[i];
                if [near[1], near[2], near[4]].iter().all(|k| full[i + k] == here) {
                    continue;
                }
                for (a, u, w) in
                    [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)]
                {
                    if here == full[at(c + a)] {
                        continue;
                    }
                    let q = [c - u - w, c - w, c, c - u].map(|q| ids[at(q)]);
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    quads.push(if here == 1 { q } else { [q[0], q[3], q[2], q[1]] });
                    let c = c + base;
                    mine.push(c.cmpge(first).all() && c.cmplt(last).all());
                    own |= mine[mine.len() - 1];
                }
            }
        }
    }
    if !own {
        return None;
    }

    relax(&mut verts, &quads);
    let flat: Vec<Vec3> = quads
        .iter()
        .map(|q| {
            let p = q.map(|k| verts[k as usize].pos);
            (p[2] - p[0]).cross(p[3] - p[1])
        })
        .collect();
    let fan = Fan::new(&quads, verts.len());
    let unit = |v: &[Vec3]| -> Vec<Vec3> { v.iter().map(|v| v.normalize_or_zero()).collect() };
    let side = unit(&flat);
    // servono solo le facce attorno a quelle di questo blocco
    let mut used = vec![false; verts.len()];
    quads.iter().zip(&mine).filter(|x| *x.1).for_each(|x| x.0.iter().for_each(|k| used[*k as usize] = true));
    let crease: Vec<f32> =
        quads.iter().map(|q| q.iter().map(|&k| verts[k as usize].crease).sum::<f32>() / 4.0).collect();
    // ogni faccia si allinea alle vicine che guardano quasi dove guarda lei: spariscono i gradini, restano gli spigoli
    let even: Vec<Vec3> = (0..quads.len())
        .map(|f| {
            if !quads[f].iter().any(|k| used[*k as usize]) {
                return Vec3::ZERO;
            }
            let mut sum = Vec3::ZERO;
            for k in quads[f] {
                sum += fan.blend(k, f, &flat, &side, &crease);
            }
            sum.normalize_or(flat[f].normalize_or(Vec3::Y)) * flat[f].length()
        })
        .collect();

    let side = unit(&even);
    let mut paint: Vec<Option<Paint>> = verts.iter().map(|_| None).collect();
    let span = hi.div_euclid(IVec3::splat(s)) - lo.div_euclid(IVec3::splat(s)) + 2 * SHADE;
    let mut shade = vec![f32::NAN; (span.x * span.y * span.z) as usize];
    let corner0 = lo.div_euclid(IVec3::splat(s)) - SHADE;
    // il tratto nero gonfia la forma da qui: un verso solo per vertice, anche sugli spigoli
    let hull = |k: u32| {
        let around = &fan.faces[fan.start[k as usize] as usize..fan.start[k as usize + 1] as usize];
        let n = around.iter().map(|&j| side[j as usize]).sum::<Vec3>().normalize_or(Vec3::Y);
        pack(n, thick(g, verts[k as usize].pos, n))
    };
    let mut b = Buf::default();
    // i vertici già scritti per ogni punto della superficie
    let mut done: Vec<Vec<u32>> = vec![vec![]; if glass { 0 } else { verts.len() }];
    for (f, q) in quads.iter().enumerate().filter(|(f, _)| mine[*f]) {
        let nor = q.map(|k| fan.blend(k, f, &even, &side, &crease).normalize_or(Vec3::Y));
        let v = q.map(|k| &verts[k as usize]);
        let s0 = b.pos.len() as u32;
        let mut at = [s0, s0 + 1, s0 + 2, s0 + 3];
        if glass {
            for (v, n) in v.iter().zip(nor) {
                b.pane(v.pos + g.home, n);
            }
        } else {
            for k in q {
                let c = verts[*k as usize].cell;
                paint[*k as usize].get_or_insert_with(|| Paint {
                    // tra i granelli non ci sono incavi: le ombre le fa la forma del mucchio
                    occl: if verts[*k as usize].sand {
                        0.5
                    } else {
                        if s == 1 {
                            occlusion(g, c + 1)
                        } else {
                            // sfumo tra gli angoli dei cubetti, se no si vedrebbero a chiazze
                            mix((c + 1).as_vec3() / s as f32, |q| {
                                let k = q - corner0;
                                let v = &mut shade[(k.x + span.x * (k.y + span.y * k.z)) as usize];
                                if v.is_nan() {
                                    *v = occlusion(g, q);
                                }
                                *v
                            })
                        }
                    },
                    mats: if s > 1 { fine(g, c, &skin, base, n) } else { blend(g, c) },
                });
            }
            let coat = q.map(|k| paint[k as usize].as_ref().unwrap());
            let ids = strongest(&coat);
            at = std::array::from_fn(|k| {
                // facce vicine con gli stessi materiali e la stessa luce usano lo stesso vertice
                let same = |i: &&u32| b.is(**i, nor[k], ids);
                if let Some(i) = done[q[k] as usize].iter().find(same) {
                    return *i;
                }
                let w = ids.map(|m| coat[k].mats.iter().find(|x| x.0 == m).map_or(0.0, |x| x.1));
                let sum = (w[0] + w[1] + w[2]).max(1e-4);
                let i = b.pos.len() as u32;
                b.vertex(v[k].pos + g.home, nor[k], ids, [w[1] / sum, w[2] / sum], coat[k].occl, v[k].torn);
                b.torn.last_mut().unwrap()[1] = hull(q[k]);
                done[q[k] as usize].push(i);
                i
            });
        }
        // taglio il quadrato lungo la diagonale più corta: meno denti di sega
        let p = v.map(|v| v.pos);
        if p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3]) {
            b.idx.extend([at[0], at[1], at[2], at[0], at[2], at[3]]);
        } else {
            b.idx.extend([at[1], at[2], at[3], at[1], at[3], at[0]]);
        }
    }
    b.mesh()
}

/// Verso e spessore del pezzo (metri) chiusi in un numero solo, da riaprire in `ink.wesl`:
/// ottaedro spianato, 9 bit per lato, e 6 bit di spessore.
pub fn pack(n: Vec3, thick: f32) -> f32 {
    let p = n / (n.x.abs() + n.y.abs() + n.z.abs());
    let e = if p.z < 0.0 {
        vec2((1.0 - p.y.abs()) * p.x.signum(), (1.0 - p.x.abs()) * p.y.signum())
    } else {
        vec2(p.x, p.y)
    };
    let e = ((e * 0.5 + 0.5) * 511.0).round();
    ((thick / THICK).clamp(0.0, 1.0).sqrt() * 63.0).round() * 262144.0 + e.x * 512.0 + e.y
}

/// Quanta materia c'è sotto la superficie in `p`, andando dritti verso l'interno: una zampa poca, un corpo tanta.
fn thick(g: &Grid, p: Vec3, n: Vec3) -> f32 {
    let q = (p - g.origin) / g.size - 0.5;
    let mut sum = 0.0;
    for k in 0..(THICK / g.size).ceil() as i32 {
        let d = mix(q - n * (k as f32 + 0.5), |c| g.density(c));
        sum += d;
        if k > 0 && d < 0.3 {
            break;
        }
    }
    sum * g.size
}

/// Media di `f` tra gli otto punti attorno a `q`.
fn mix(q: Vec3, mut f: impl FnMut(IVec3) -> f32) -> f32 {
    let b = q.floor();
    let t = q - b;
    let b = b.as_ivec3();
    let mut sum = 0.0;
    for k in 0..8 {
        let o = corner(k);
        let w = Vec3::select(o.cmpeq(IVec3::ONE), t, 1.0 - t);
        let w = w.x * w.y * w.z;
        if w > 0.0 {
            sum += w * f(b + o);
        }
    }
    sum
}

/// Come si rompe la materia `m`: di quanto si sposta il taglio in `p` (cubetti del pezzo intero).
fn grain(m: u8, p: Vec3) -> Vec3 {
    let long = match m {
        mat::WOOD => Vec3::Y,
        mat::WOOD_X => Vec3::X,
        mat::WOOD_Z => Vec3::Z,
        _ => {
            // spacca a scaglie: chi sta nella stessa scaglia si sposta insieme
            if !(is_stone(m) || matches!(m, mat::PLATE | mat::BONE | mat::CONCRETE | mat::SCORCH)) {
                return Vec3::ZERO;
            }
            let v = |s: u32| mix(p * 0.7, |c| crate::sim::voxel::hash3(c, s)) - 0.5;
            return vec3(v(31), v(32), v(33)) * 0.8;
        }
    };
    // il legno si strappa a schegge: ogni fibra finisce a un'altezza sua
    let q = (p * RES as f32).floor() * (1.0 - long);
    long * (crate::sim::voxel::hash3(q.as_ivec3(), 34) - 0.5) * 3.0
}

/// Riempie `dens` con la forma vera, tolto ciò che è rotto. Dove il pezzo è intatto la superficie è quella esatta;
/// dove è rotto comanda il danno dei cubetti, tagliato secondo la materia. Dice se c'è qualcosa.
fn carved(
    g: &Grid,
    form: &Form,
    start: IVec3,
    glass: bool,
    base: IVec3,
    n: IVec3,
    dens: &mut [f32],
    skin: &mut [u8],
) -> bool {
    let own = |m: u8| !matches!(m, 0 | mat::EARTH) && (m == mat::GLASS) == glass;
    let res = form.res();
    let s = IVec3::splat(res);
    // quanto resta di ogni cubetto: 1 = intatto
    const PAD: i32 = 4;
    let lo = base.div_euclid(s) - PAD;
    let m = (base + n).div_euclid(s) + PAD + 1 - lo;
    let step = [1, m.x, m.x * m.y].map(|k| k as usize);
    let cell = |i: usize| {
        let i = i as i32;
        lo + IVec3::new(i % m.x, i / m.x % m.y, i / (m.x * m.y))
    };
    let mut left: Vec<f32> = (0..(m.x * m.y * m.z) as usize)
        .map(|i| {
            let c = cell(i);
            match (own(g.get(c)), own(form.cell(c + start))) {
                (_, false) => f32::NAN,
                (false, _) => 0.0,
                _ => 1.0 - 0.5 * g.hurt(c).min(1.0),
            }
        })
        .collect();
    if !left.iter().any(|v| *v > 0.0) {
        return false;
    }
    // il vuoto originale prende il valore di chi gli sta accanto, così non rosicchia i bordi intatti
    let sides = |i: usize| step.into_iter().flat_map(move |d| [i.wrapping_sub(d), i + d]);
    for _ in 0..3 {
        let old = left.clone();
        for i in 0..left.len() {
            if old[i].is_nan() {
                let (mut sum, mut k) = (0.0, 0.0);
                for v in sides(i).filter_map(|j| old.get(j)).filter(|v| !v.is_nan()) {
                    sum += v;
                    k += 1.0;
                }
                if k > 0.0 {
                    left[i] = sum / k;
                }
            }
        }
    }
    left.iter_mut().filter(|v| v.is_nan()).for_each(|v| *v = 1.0);
    // lontano dai danni non c'è niente da calcolare
    let mut near: Vec<bool> = left.iter().map(|v| *v < 1.0).collect();
    for _ in 0..3 {
        let old = near.clone();
        for i in 0..near.len() {
            near[i] |= sides(i).any(|j| old.get(j) == Some(&true));
        }
    }
    let id = |c: IVec3| (c.x + m.x * (c.y + m.y * c.z)) as usize;
    let mut i = 0;
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let c = base + IVec3::new(x, y, z);
                let (d, k) = form.at(c + start * res);
                let whole = if d > 0.0 && !own(k) { 0.0 } else { d * 0.25 + 0.5 };
                if whole > 0.0 {
                    let b = c.div_euclid(s);
                    // bruciato o caduto: qui comanda il cubetto
                    let now = g.get(b);
                    skin[i] = match if now == form.cell(b + start) { k } else { now } {
                        m if is_stone(m) => mat::STONE,
                        m => m,
                    };
                    // fuori non c'è niente da togliere
                    dens[i] = if whole > 0.5 && near[id(b - lo)] {
                        let q = (c.as_vec3() + 0.5) / res as f32;
                        let cut =
                            grain(form.cell(b + start), q + start.as_vec3()).clamp(Vec3::splat(-1.5), Vec3::splat(1.5));
                        // una scheggia deve sembrare spessa, non di carta
                        whole.min(mix(q - 0.5 + cut - lo.as_vec3(), |c| left[id(c)]) + 0.08)
                    } else {
                        whole
                    };
                }
                i += 1;
            }
        }
    }
    true
}

/// Il vuoto `c` confina con qualcosa di lavorato.
fn square(g: &Grid, c: IVec3) -> bool {
    crate::sim::voxel::DIRS.iter().any(|d| made(g.get(c + *d)))
}

/// I cubetti di sabbia sono pieni o vuoti: un pendio sarebbe una scala. Sfumando il pieno diventa un mucchio.
fn heap(g: &Grid, base: IVec3, n: IVec3, dens: &mut [f32]) {
    let cell = |i: usize| {
        let i = i as i32;
        base + IVec3::new(i % n.x, i / n.x % n.y, i / (n.x * n.y))
    };
    // sotto la struttura c'è il terreno: la sabbia ci si appoggia senza ritirarsi
    let mut full: Vec<f32> = (0..dens.len())
        .map(|i| {
            let c = cell(i);
            (g.get(c) != 0 || c.y < 0) as i32 as f32
        })
        .collect();
    let steps = [1, n.x, n.x * n.y].map(|s| s as usize);
    for step in steps {
        for _ in 0..3 {
            let old = full.clone();
            for i in step..old.len() - step {
                full[i] = 0.25 * old[i - step] + 0.5 * old[i] + 0.25 * old[i + step];
            }
        }
    }
    // la sabbia sborda solo dove non c'è una parete di mezzo
    let mut near: Vec<bool> = (0..dens.len()).map(|i| g.get(cell(i)) == mat::EARTH).collect();
    for _ in 0..=SKIRT {
        let old = near.clone();
        for i in 0..near.len() {
            near[i] |=
                g.get(cell(i)) == 0 && steps.iter().any(|s| old.get(i + s) == Some(&true) || i >= *s && old[i - s]);
        }
    }
    for i in 0..dens.len() {
        // appena più bassa del vero: lontano dal mucchio passa sotto il terreno, e il bordo è dove lo incontra
        if near[i] {
            dens[i] = full[i] - 0.05;
        }
    }
}

/// `cell` è in punti: `s` per ogni cubetto.
fn vert(g: &Grid, cell: IVec3, s: i32, v: &[f32; 8], inside: usize) -> Vert {
    let (mut sum, mut hits) = (Vec3::ZERO, 0.0);
    // media per asse: su una scatola cade esattamente sullo spigolo
    let (mut axis, mut each) = (Vec3::ZERO, Vec3::ZERO);
    for (i, j) in EDGES {
        if (v[i] > 0.5) != (v[j] > 0.5) {
            let t = (0.5 - v[i]) / (v[j] - v[i]);
            sum += corner(i).as_vec3().lerp(corner(j).as_vec3(), t);
            hits += 1.0;
            let a = (corner(j) - corner(i)).as_vec3();
            axis += a * t;
            each += a;
        }
    }
    let mean = sum / hits;
    let edge = Vec3::from_array([0, 1, 2].map(|a| if each[a] > 0.0 { axis[a] / each[a] } else { mean[a] }));
    let around: [IVec3; 8] = std::array::from_fn(|k| (cell + corner(k)).div_euclid(IVec3::splat(s)));
    if let Some((form, start)) = g.form.as_ref().filter(|_| s > 1) {
        return exact(g, form, *start, cell, mean, edge, &around);
    }
    let whole = around.iter().all(|c| crisp(g, *c));
    let solid = around.iter().any(|c| made(g.get(*c)));
    let sand = around.iter().any(|c| g.get(*c) == mat::EARTH);
    let torn = around.iter().map(|c| (g.hurt(*c) * 3.0).min(1.0)).sum::<f32>() / 8.0;
    let sharp = if whole { 1.0 } else { EDGE * solid as i32 as f32 };
    let bend = around.iter().map(|c| g.bent(*c)).sum::<Vec3>() / inside as f32;
    // le rotture della pietra tengono qualche spigolo, la carne e la sabbia quasi nessuno
    let (soft, crease) = match (whole, solid) {
        (true, _) => (0.0, 0.80),
        (_, true) => (0.6, 0.45),
        _ => (0.55, if sand { -0.3 } else { 0.10 }),
    };
    Vert {
        pos: g.origin + (cell.as_vec3() + 0.5 + mean.lerp(edge, sharp) + bend) * g.size,
        cell,
        soft,
        sand,
        crease,
        torn,
    }
}

/// Vertice sulla forma vera: dove il pezzo è intatto resta fermo.
fn exact(g: &Grid, form: &Form, start: IVec3, cell: IVec3, mean: Vec3, edge: Vec3, around: &[IVec3; 8]) -> Vert {
    let torn = around.iter().map(|c| (g.hurt(*c) * 3.0).min(1.0)).sum::<f32>() / 8.0;
    let sand = around.iter().any(|c| g.get(*c) == mat::EARTH);
    let hard = around.iter().enumerate().any(|(k, c)| {
        let m = form.at(cell + corner(k) + start * form.res()).1;
        g.get(*c) != 0 && (made(m) || matches!(m, mat::PLATE | mat::BONE))
    });
    let whole = torn < 0.02 && !sand;
    let (soft, crease) = match (whole, hard) {
        (true, true) => (0.0, if form.boxy() { 0.80 } else { 0.70 }),
        (true, false) => (0.0, 0.10),
        (_, true) => (0.35, 0.45),
        _ => (0.55, if sand { -0.3 } else { 0.10 }),
    };
    let at = (cell.as_vec3() + 0.5 + if whole && form.boxy() { edge } else { mean }) / form.res() as f32;
    // l'ammaccatura sfuma da un cubetto all'altro
    let bend = if around.iter().any(|c| g.bent(*c) != Vec3::ZERO) {
        let part = |f: &dyn Fn(IVec3) -> f32| mix(at - 0.5, f);
        let full = part(&|c| (g.get(c) != 0) as u8 as f32).max(0.05);
        Vec3::from_array([0, 1, 2].map(|a| part(&|c| g.bent(c)[a]))) / full
    } else {
        Vec3::ZERO
    };
    // era dentro la forma intera? Allora è un taglio: sopra uno, `torn` dice quanto è aperta la carne
    let deep = (0..8).map(|k| form.at(cell + corner(k) + start * form.res()).0.max(-0.5)).sum::<f32>() / 8.0;
    let cut = ((deep - 0.45) / 1.0).clamp(0.0, 1.0);
    let raw = |m: u8| matches!(m, mat::FLESH | mat::MUSCLE | mat::MUSCLE_Z | mat::SINEW | mat::BONE | mat::MAW | mat::TUMOR);
    let torn = if around.iter().any(|c| raw(form.cell(*c + start))) {
        // attorno al buco la carne è aperta anche in superficie: conta quanto dista il cubetto perso più vicino
        let c = at.floor().as_ivec3();
        let gap = block(-2, 2)
            .filter(|o| raw(form.cell(c + *o + start)) && g.get(c + *o) == 0)
            .map(|o| at.distance((c + o).as_vec3() + 0.5) - 0.5)
            .fold(f32::MAX, f32::min);
        let open = if gap < 2.0 { cut.max(1.0 - gap.max(0.0) / 2.0) } else { 0.0 };
        if open > 0.0 { 1.0 + open } else { torn }
    } else {
        torn
    };
    Vert { pos: g.origin + (at + bend) * g.size, cell, soft, sand, crease, torn }
}

/// Distende la superficie. Le passate pari spingono in fuori quanto le dispari tirano in dentro: le punte non si ritirano.
fn relax(verts: &mut [Vert], quads: &[[u32; 4]]) {
    if verts.iter().all(|v| v.soft == 0.0) {
        return;
    }
    for pass in 0..RELAX {
        let mut near = vec![(Vec3::ZERO, 0.0f32); verts.len()];
        for q in quads {
            for k in 0..4 {
                let (a, b) = (q[k] as usize, q[(k + 1) % 4] as usize);
                for (a, b) in [(a, b), (b, a)] {
                    near[a].0 += verts[b].pos;
                    near[a].1 += 1.0;
                }
            }
        }
        for (v, (sum, n)) in verts.iter_mut().zip(near) {
            // la sabbia non ha punte da salvare: si stende e basta
            let k = if v.sand || pass % 2 == 0 { v.soft } else { -v.soft * 0.92 };
            if n > 0.0 {
                v.pos += (sum / n - v.pos) * k;
            }
        }
    }
}

/// Le facce attorno a ogni vertice.
struct Fan {
    start: Vec<u32>,
    faces: Vec<u32>,
}
impl Fan {
    fn new(quads: &[[u32; 4]], verts: usize) -> Fan {
        let mut start = vec![0u32; verts + 1];
        quads.iter().flatten().for_each(|&k| start[k as usize + 1] += 1);
        for k in 0..verts {
            start[k + 1] += start[k];
        }
        let mut next = start.clone();
        let mut faces = vec![0; quads.len() * 4];
        for (f, q) in quads.iter().enumerate() {
            for &k in q {
                faces[next[k as usize] as usize] = f as u32;
                next[k as usize] += 1;
            }
        }
        Fan { start, faces }
    }
    /// Verso medio delle facce attorno a `k` che non formano uno spigolo con la faccia `f`.
    fn blend(&self, k: u32, f: usize, nor: &[Vec3], unit: &[Vec3], crease: &[f32]) -> Vec3 {
        let me = unit[f];
        let around = &self.faces[self.start[k as usize] as usize..self.start[k as usize + 1] as usize];
        let mut sum = Vec3::ZERO;
        for &j in around {
            let n = nor[j as usize];
            let c = unit[j as usize].dot(me);
            let lim = (crease[f] + crease[j as usize]) * 0.5;
            // pesa meno chi è vicino al limite: niente scatti tra un punto e il prossimo
            sum += n * ((c - lim) / (0.25 * (1.0 - lim))).clamp(0.0, 1.0);
        }
        sum
    }
}

fn corner(k: usize) -> IVec3 {
    IVec3::new(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2)
}
pub(super) const EDGES: [(usize, usize); 12] =
    [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

/// `q` è l'angolo comune agli otto cubetti. Vicino conto tutto; lontano solo qualche punto per gli incavi larghi.
fn occlusion(g: &Grid, q: IVec3) -> f32 {
    let near = block(-2, 1).filter(|o| g.get(q + *o) != 0).count() as f32 / 64.0;
    let far = block(-1, 1).filter(|o| *o != IVec3::ZERO && g.get(q + *o * 5) != 0).count() as f32 / 26.0;
    // le crepe scuriscono la superficie prima che il blocco si stacchi
    let hurt = block(-1, 0).map(|o| g.hurt(q + o).min(1.0)).sum::<f32>() / 8.0;
    near + (far - 0.5).max(0.0) * 0.6 + hurt * 0.14
}

/// Come `blend`, ma sui punti della forma vera (`skin`): il confine tra placca e pelle è netto.
fn fine(g: &Grid, b: IVec3, skin: &[u8], base: IVec3, n: IVec3) -> [(u8, f32); 4] {
    // exp(-1.1 d²) per distanze di mezzo punto e di uno e mezzo
    const W: [f32; 4] = [0.0842, 0.7596, 0.7596, 0.0842];
    let mut out = [(0u8, 0.0f32); 4];
    let mut add = |m: u8, w: f32| {
        if w > 0.0
            && let Some(s) = out.iter_mut().find(|s| s.0 == m || s.0 == 0)
        {
            *s = (m, s.1 + w);
        }
    };
    let c = b - base - 1;
    let res = IVec3::splat(g.form.as_ref().map_or(RES, |f| f.0.res()));
    for z in 0..4 {
        for y in 0..4 {
            let row = (c.x + n.x * (c.y + y + n.y * (c.z + z))) as usize;
            for x in 0..4 {
                let m = skin[row + x as usize];
                if m == 0 {
                    continue;
                }
                let w = W[x as usize] * W[y as usize] * W[z as usize];
                let blood = if matches!(m, mat::PLATE | mat::TAR | mat::BONE) {
                    g.hurt((b - 1 + IVec3::new(x, y, z)).div_euclid(res)).min(0.75)
                } else {
                    0.0
                };
                add(m, w * (1.0 - blood));
                add(mat::FLESH, w * blood);
            }
        }
    }
    if out[0].0 == 0 { blend(g, b.div_euclid(res)) } else { out }
}

/// I quattro materiali più presenti attorno a un vertice; `b` è il primo degli otto cubetti.
fn blend(g: &Grid, b: IVec3) -> [(u8, f32); 4] {
    let mut out = [(0u8, 0.0f32); 4];
    for o in block(-1, 2) {
        let c = b + o;
        let m = match g.get(c) {
            0 => continue,
            // mattoni e malta li disegna lo shader
            m if is_stone(m) => mat::STONE,
            m => m,
        };
        let w = (-1.1 * (o.as_vec3() - 0.5).length_squared()).exp();
        // attorno alle ferite la corazza è sporca di sangue
        let blood = if matches!(m, mat::PLATE | mat::TAR | mat::BONE) { g.hurt(c).min(0.75) } else { 0.0 };
        for (m, w) in [(m, w * (1.0 - blood)), (mat::FLESH, w * blood)] {
            if w > 0.0
                && let Some(s) = out.iter_mut().find(|s| s.0 == m || s.0 == 0)
            {
                *s = (m, s.1 + w);
            }
        }
    }
    if out[0].0 == 0 && g.cells.contains(&mat::EARTH) {
        out[0] = (mat::EARTH, 1.0);
    }
    out
}

/// I tre materiali comuni a una faccia, in ordine di numero così le facce vicine concordano.
pub(super) fn strongest(v: &[&Paint; 4]) -> [u8; 3] {
    let mut sum: Vec<(u8, f32)> = vec![];
    for (m, w) in v.iter().flat_map(|v| v.mats).filter(|x| x.0 != 0) {
        match sum.iter_mut().find(|s| s.0 == m) {
            Some(s) => s.1 += w,
            None => sum.push((m, w)),
        }
    }
    sum.sort_by(|a, b| b.1.total_cmp(&a.1));
    let first = sum.first().map_or(1, |s| s.0);
    let mut ids = std::array::from_fn(|k| sum.get(k).map_or(first, |s| s.0));
    ids.sort_unstable();
    // un numero ripetuto non deve contare due volte
    if ids[1] == ids[2] {
        ids[2] = 0;
    }
    if ids[0] == ids[1] {
        ids[1] = 0;
    }
    ids
}

/// Scheggia irregolare a facce piatte, con le proporzioni della sua materia.
pub fn shard(m: u8, seed: u32) -> Mesh {
    let shape = match of(m).kind {
        Break::Splinter => vec3(3.2, 0.45, 0.35),
        Break::Shatter => vec3(1.3, 1.0, 0.10),
        Break::Bend => vec3(1.2, 0.8, 0.18),
        Break::Crumble => Vec3::splat(0.55),
        _ => vec3(1.0, 0.7, 0.5),
    };
    let round = match of(m).kind {
        Break::Crumble | Break::Pulp | Break::Tuft => 1.0,
        Break::Chunk => 0.6,
        _ => 0.0,
    };
    let r = |k: i32| crate::sim::voxel::hash3(IVec3::new(k, 3, 1), seed) - 0.5;
    let p: [Vec3; 6] = std::array::from_fn(|k| {
        let d = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z][k];
        let k = k as i32 * 3;
        d * (0.55 + 0.5 * r(k + 40)) * shape + vec3(r(k), r(k + 1), r(k + 2)) * 0.35 * shape.min(Vec3::ONE)
    });
    let mut b = Buf::default();
    // i sassi hanno anche i mezzi spigoli, spinti in fuori: con otto facce in volo sembravano rombi piatti
    let stone = matches!(of(m).kind, Break::Chunk | Break::Crumble);
    let mid = |i: usize, j: usize| {
        let (lo, hi) = (i.min(j) as i32, i.max(j) as i32);
        (p[i] + p[j]) * 0.5 * (1.32 + 0.45 * r(lo * 7 + hi + 60))
    };
    let mut faces = Vec::new();
    for (i, j, k) in [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)] {
        if stone {
            let (x, y, z) = (mid(i, j), mid(j, k), mid(k, i));
            faces.extend([[p[i], x, z], [x, p[j], y], [z, y, p[k]], [x, y, z]]);
        } else {
            faces.push([p[i], p[j], p[k]]);
        }
    }
    for f in faces {
        let n = (f[1] - f[0]).cross(f[2] - f[0]).normalize_or(Vec3::Y);
        let s = b.pos.len() as u32;
        for v in f {
            // granelli e brandelli sono tondi, i sassi smussati, schegge e lastre hanno facce
            let n = n.lerp((v / shape).normalize_or(n), round).normalize_or(n);
            b.vertex(v, n, [m, 0, 0], [0.0; 2], 0.45, 1.0);
            b.torn.last_mut().unwrap()[1] = pack((v / shape).normalize_or(n), SPLINTER);
        }
        b.idx.extend([s, s + 1, s + 2]);
    }
    b.mesh().unwrap()
}

/// Il terreno: rilievo e sabbia li fa lo shader. Dove è piatto basta un riquadro, dove ci sono buche e colline
/// segue la stessa griglia della simulazione, a zone, così si disegna solo ciò che si vede e scavando se ne rifanno
/// poche; le pareti ripide sono di roccia, e dove dice `raw` di carne viva. Prima il contorno piatto, poi le zone.
pub fn ground(size: f32, soil: &Soil) -> Vec<Option<Mesh>> {
    let mut b = Buf::default();
    let far = size * 0.5;
    if soil.flat() {
        b.slab(-far, -far, far, far);
        return vec![b.mesh()];
    }
    b.outskirts(far, soil);
    let mut all = vec![b.mesh()];
    let zones: Vec<usize> = (0..ZONES * ZONES).collect();
    all.extend(std::thread::scope(|s| {
        let jobs: Vec<_> = zones
            .chunks(zones.len().div_ceil(16))
            .map(|part| s.spawn(move || part.iter().map(|&k| rough(soil, k)).collect::<Vec<_>>()))
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect::<Vec<_>>()
    }));
    all
}
/// Una zona vista da lontano: un punto ogni due metri, e un orlo che scende a chiudere le fessure con quelle accanto.
fn rough(soil: &Soil, zone: usize) -> Option<Mesh> {
    const STEP: f32 = 2.0;
    let n = (ZONE / STEP) as i32;
    let from = corner_of(zone);
    let mut b = Buf::default();
    for k in 0..(n + 1) * (n + 1) {
        let p = soil.bare_on(vec3(from.x + (k % (n + 1)) as f32 * STEP, 0.0, from.y + (k / (n + 1)) as f32 * STEP));
        let e = STEP * 0.5;
        let d = |a: Vec3| (soil.bare(p + a * e) - soil.bare(p - a * e)) / STEP;
        let slope = vec3(d(Vec3::X), 0.0, d(Vec3::Z));
        let wall = ((slope.length() - 0.75) / 0.9).clamp(0.0, 1.0);
        b.vertex(p, (Vec3::Y - slope).normalize(), [GROUND, ROCK, mat::MUSCLE], [wall, 0.0], 0.5, 0.0);
    }
    for k in 0..n * n {
        let i = (k % n + k / n * (n + 1)) as u32;
        let w = n as u32 + 1;
        b.idx.extend([i, i + w, i + w + 1, i, i + w + 1, i + 1]);
    }
    let w = n as u32 + 1;
    let m = n as u32;
    b.skirt((0..=m).map(|k| k));
    b.skirt((0..=m).rev().map(|k| k + m * w));
    b.skirt((0..=m).rev().map(|k| k * w));
    b.skirt((0..=m).map(|k| k * w + m));
    b.mouths(soil, zone);
    b.mesh()
}
/// Un lembo di terreno fitto attorno a `mid`, un filo sotto quello vero: dove è piatto il terreno è un riquadro solo, e non
/// avrebbe punti da alzare quando passa un'onda (`heave` in skin.wesl). `keep` dice quali punti servono.
pub fn carpet(soil: &Soil, mid: Vec3, far: f32, keep: impl Fn(Vec2) -> bool) -> Option<Mesh> {
    const STEP: f32 = 0.38;
    let n = (far * 2.0 / STEP).ceil() as usize;
    let mut b = Buf::default();
    let mut ids = vec![u32::MAX; (n + 1) * (n + 1)];
    let at = |k: usize| vec2((k % (n + 1)) as f32, (k / (n + 1)) as f32) * STEP - far;
    for k in 0..n * n {
        let i = k % n + k / n * (n + 1);
        let all = [i, i + n + 1, i + n + 2, i + 1];
        if !all.iter().all(|i| keep(at(*i))) {
            continue;
        }
        let v = all.map(|i| {
            if ids[i] == u32::MAX {
                let p = soil.bare_on(mid + vec3(at(i).x, 0.0, at(i).y));
                ids[i] = b.pos.len() as u32;
                b.vertex(p - Vec3::Y * 0.05, soil.bare_normal(p), [GROUND, mat::PLOW, mat::MUSCLE], [0.0, 0.0], 0.5, 0.0);
            }
            ids[i]
        });
        b.idx.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }
    b.mesh()
}
/// L'angolo di una zona, e il suo centro.
fn corner_of(zone: usize) -> Vec2 {
    vec2((zone % ZONES) as f32, (zone / ZONES) as f32) * ZONE - HALF
}
pub fn middle(zone: usize) -> Vec2 {
    corner_of(zone) + ZONE * 0.5
}
pub const PLOTS: usize = ZONES * ZONES;
/// Le zone di terreno toccate da un rettangolo: la superficie di una zona dipende anche da poco fuori.
pub fn plots(lo: Vec2, hi: Vec2) -> impl Iterator<Item = usize> {
    let at = |v: f32| (((v + HALF) / ZONE).max(0.0) as usize).min(ZONES - 1);
    let (lo, hi) = (lo - 1.5, hi + 1.5);
    (at(lo.y)..=at(hi.y)).flat_map(move |z| (at(lo.x)..=at(hi.x)).map(move |x| x + z * ZONES))
}
/// Una zona sola.
pub fn plot(soil: &Soil, raw: impl Fn(Vec3) -> f32, zone: usize) -> Option<Mesh> {
    const N: usize = 16;
    let side = N as f32 * GRAIN;
    let mut b = Buf::default();
    let steep = |p: Vec3| ((soil.bare_slope(p).length() - 0.75) / 0.9).clamp(0.0, 1.0);
    // le pareti rientrano soltanto: chi gioca non ci si infila mai
    let carved = |x: f32, z: f32| {
        let p = soil.bare_on(vec3(x, 0.0, z));
        let wall = steep(p);
        if wall <= 0.0 {
            return (p, 0.0, 0.0, 0.0);
        }
        let flesh = raw(p) * wall;
        let r = crag(p);
        let deep = if flesh > 0.0 { r + (sinew(p) - r) * flesh } else { r };
        (p - soil.bare_normal(p) * deep * wall, wall, flesh, deep)
    };
    let from = corner_of(zone);
    let per = (ZONE / side) as usize;
    let tiles: Vec<(f32, f32)> =
        (0..per * per).map(|t| (from.x + (t % per) as f32 * side, from.y + (t / per) as f32 * side)).collect();
    let even = |&(x, z): &(f32, f32)| {
        let at = |i: usize, k: usize| soil.bare_on(vec3(x + i as f32 * GRAIN, 0.0, z + k as f32 * GRAIN));
        (0..(N + 1) * (N + 1)).all(|k| at(k % (N + 1), k / (N + 1)).y.abs() < 1e-4)
    };
    if tiles.iter().all(even) {
        b.slab(from.x, from.y, from.x + ZONE, from.y + ZONE);
        return b.mesh();
    }
    for (x, z) in tiles {
        if even(&(x, z)) {
            b.slab(x, z, x + side, z + side);
            continue;
        }
        // dove c'è una parete i punti sono più fitti; al bordo tutto torna sulla griglia
        const M: usize = N * DENSE + 1;
        let step = GRAIN / DENSE as f32;
        let hard: Vec<bool> = (0..(N + 3) * (N + 3))
            .map(|k| {
                let (i, j) = ((k % (N + 3)) as f32 - 1.0, (k / (N + 3)) as f32 - 1.0);
                steep(soil.bare_on(vec3(x + i * GRAIN, 0.0, z + j * GRAIN))) > 0.0
            })
            .collect();
        let mut ids = vec![u32::MAX; M * M];
        let mut point = |b: &mut Buf, i: usize, j: usize| {
            let id = &mut ids[i + j * M];
            if *id == u32::MAX {
                let (px, pz) = (x + i as f32 * step, z + j as f32 * step);
                let (p, wall, flesh, deep) = carved(px, pz);
                let nor = if wall > 0.0 {
                    let e = 0.07;
                    let u = carved(px + e, pz).0 - carved(px - e, pz).0;
                    let v = carved(px, pz + e).0 - carved(px, pz - e).0;
                    v.cross(u).normalize_or(Vec3::Y)
                } else {
                    soil.bare_normal(p)
                };
                let light = (0.5 - (deep - 0.12) * 0.9 * wall).clamp(0.2, 0.7);
                // la terra rivoltata è più sassosa di quella calpestata, e in ombra appena più cupa
                let new = soil.turned(p) * (1.0 - flesh);
                let light = light + 0.06 * new;
                let mix = [(wall * (1.0 - flesh)).max(new * 0.8), flesh];
                *id = b.pos.len() as u32;
                b.vertex(p, nor, [GROUND, ROCK, mat::MUSCLE], mix, light, 0.0);
            }
            *id
        };
        for k in 0..N * N {
            let (i, j) = (k % N, k / N);
            let near = (0..16).any(|c| hard[i + c % 4 + (j + c / 4) * (N + 3)]);
            let w = if near { 1 } else { DENSE };
            for c in 0..(DENSE / w) * (DENSE / w) {
                let (i, j) = (i * DENSE + c % DENSE, j * DENSE + c / DENSE);
                let v =
                    [(i, j), (i, j + w), (i + w, j + w), (i + w, j)].map(|(i, j)| point(&mut b, i, j));
                b.idx.extend([0, 1, 2, 0, 2, 3].map(|k| v[k]));
            }
        }
        // sul bordo della zona, un orlo verso quelle lontane che hanno meno punti
        let edge = |at: f32, end: f32| (at - end).abs() < 0.01;
        let mut hem = |on: bool, f: &dyn Fn(usize) -> (usize, usize)| {
            if on {
                let line: Vec<u32> = (0..M).map(f).map(|(i, j)| ids[i + j * M]).filter(|v| *v != u32::MAX).collect();
                b.skirt(line.into_iter());
            }
        };
        hem(edge(z, from.y), &|k| (k, 0));
        hem(edge(z + side, from.y + ZONE), &|k| (M - 1 - k, M - 1));
        hem(edge(x, from.x), &|k| (0, M - 1 - k));
        hem(edge(x + side, from.x + ZONE), &|k| (M - 1, k));
    }
    b.mouths(soil, zone);
    b.mesh()
}
/// Di quanto prato e pareti si sovrappongono sull'orlo di una bocca.
const LAP: f32 = 0.1;
/// Le pareti di un cubo di vuoto sotto terra, fino a dove esce all'aperto. Con `fine` i punti sono il doppio, e le pareti
/// hanno rilievo.
pub fn cave(soil: &Soil, raw: impl Fn(Vec3) -> f32, key: IVec3, fine: bool) -> Option<Mesh> {
    let s = soil.vault.shell(key)?;
    let mut b = Buf::default();
    let mut ids: bevy::platform::collections::HashMap<[i32; 3], u32> = Default::default();
    // al pavimento non si toglie niente: ci si cammina. E sull'orlo tutto torna dove la superficie finisce
    let deep = |p: Vec3, n: Vec3| {
        let wall = ((0.80 - n.y) / 0.35).clamp(0.0, 1.0);
        let lip = ((soil.bare(p) - p.y) / 0.9).clamp(0.0, 1.0);
        let flesh = raw(p) * wall;
        let (r, f) = (crag(p), sinew(p));
        ((r + (f - r) * flesh) * wall * lip, wall, flesh)
    };
    let mut point = |b: &mut Buf, p: Vec3, n: Vec3| {
        *ids.entry((p * 512.0).round().as_ivec3().to_array()).or_insert_with(|| {
            let n = n.normalize_or(Vec3::Y);
            let (d, wall, flesh) = deep(p, n);
            let nor = if fine && wall > 0.0 {
                let u = n.any_orthonormal_vector();
                let tilt = [u, n.cross(u)].map(|t| t * (deep(p + t * 0.09, n).0 - deep(p - t * 0.09, n).0) / 0.18);
                (n + tilt[0] + tilt[1]).normalize()
            } else {
                n
            };
            let light = (0.5 - (d - 0.12) * 0.9 * wall).clamp(0.2, 0.7);
            // le pareti restano di terra, con le vene di carne: la pietra la mette `skin.wesl` più in basso
            b.vertex(p - n * d, nor, [GROUND, ROCK, mat::MUSCLE], [0.0, flesh], light, 0.0);
            b.pos.len() as u32 - 1
        })
    };
    let n = if fine { 2 } else { 1 };
    for q in &s.quads {
        let p = q.map(|i| s.at[i as usize]);
        if p.iter().all(|p| p.y > soil.bare(*p) + 0.3) {
            continue;
        }
        let m = q.map(|i| s.nor[i as usize]);
        let at = |a: [Vec3; 4], u: f32, v: f32| a[0].lerp(a[1], u).lerp(a[3].lerp(a[2], u), v);
        for k in 0..n * n {
            let (i, j) = ((k % n) as f32, (k / n) as f32);
            let v = [(i, j), (i + 1.0, j), (i + 1.0, j + 1.0), (i, j + 1.0)].map(|(u, v)| {
                let (u, v) = (u / n as f32, v / n as f32);
                point(&mut b, at(p, u, v), at(m, u, v))
            });
            b.idx.extend([0, 1, 2, 0, 2, 3].map(|k| v[k]));
        }
    }
    b.trim(|p| p.y - soil.bare(p) - 0.4 * LAP);
    b.mesh()
}
/// Lato di una zona di terreno, in metri.
const ZONE: f32 = 24.0;
const ZONES: usize = (HALF * 2.0 / ZONE) as usize;
/// Quante volte più fitti sono i punti su una parete.
const DENSE: usize = 3;

/// Quanto rientra una parete di roccia: strati sporgenti, spaccature verticali, facce rotte.
fn crag(p: Vec3) -> f32 {
    let q = vec2(p.x, p.z);
    let bed = p.y * 1.5 + 1.6 * lump(q * 0.35, 91);
    let layer = hash3(IVec3::new(bed.floor() as i32, 3, 9), 92);
    let ledge = bed.fract().powi(3);
    let split = (1.0 - (lump(q * 1.1, 93) - 0.5).abs() * 14.0).max(0.0);
    0.16 * layer + 0.10 * ledge + 0.16 * split + 0.14 * lump(q * 2.6 + p.y * 1.3, 94)
}
/// Quanto rientra una parete di carne: fasci che scendono, divisi da solchi, stretti da qualche legaccio.
fn sinew(p: Vec3) -> f32 {
    let q = vec2(p.x, p.z);
    let s = lump(q * 0.8, 95) * 9.0 + 0.5 * lump(vec2(p.y * 0.8, q.x + q.y), 96);
    let bundle = 1.0 - (s * std::f32::consts::PI).sin().abs().sqrt();
    let thin = 1.0 - (s * std::f32::consts::PI * 3.0).sin().abs();
    let tie = (1.0 - ((p.y * 0.55 + 1.2 * lump(q * 0.3, 97)).fract() - 0.5).abs() * 9.0).max(0.0);
    0.30 * bundle + 0.05 * thin + 0.10 * tie + 0.08 * lump(q * 0.9 + p.y * 0.4, 98)
}

/// Lenzuolo steso a terra: `n` passi per lato. `at` dà punto, quanto conta la seconda materia e quanto è incavato;
/// l'ultimo numero è l'altezza sul terreno, e dove sta tutto sotto non si disegna.
pub fn sheet(n: usize, mats: [u8; 2], at: impl Fn(i32, i32) -> (Vec3, f32, f32, f32)) -> Option<Mesh> {
    let mut b = Buf::default();
    let w = n as i32 + 3;
    // un giro in più attorno, così le normali combaciano col riquadro accanto
    let all: Vec<_> = (0..w * w).map(|i| at(i % w - 1, i / w - 1)).collect();
    let get = |x: i32, z: i32| &all[(x + 1 + (z + 1) * w) as usize];
    let m = n as i32;
    let mut ids = vec![u32::MAX; ((m + 1) * (m + 1)) as usize];
    for z in 0..m {
        for x in 0..m {
            let q = [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)];
            if q.iter().all(|c| get(c.0, c.1).3 <= 0.0) {
                continue;
            }
            let v = q.map(|(x, z)| {
                let id = &mut ids[(x + z * (m + 1)) as usize];
                if *id == u32::MAX {
                    let (p, vein, occl, _) = *get(x, z);
                    let nor = (get(x, z + 1).0 - get(x, z - 1).0).cross(get(x + 1, z).0 - get(x - 1, z).0);
                    *id = b.pos.len() as u32;
                    b.vertex(p, nor.normalize_or(Vec3::Y), [mats[0], mats[1], 0], [vein, 0.0], occl, 0.0);
                }
                *id
            });
            b.idx.extend([0, 1, 2, 0, 2, 3].map(|i| v[i]));
        }
    }
    b.mesh()
}

/// Aste squadrate tra due punti, con materia e mezzo spessore: scenografia leggera, senza cubetti.
pub fn poles(list: &[(Vec3, Vec3, Vec2, u8)]) -> Mesh {
    let mut b = Buf::default();
    for &(from, to, half, m) in list {
        let along = (to - from).normalize();
        let side = along.cross(if along.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
        let up = side.cross(along);
        let (mid, long) = ((from + to) * 0.5, from.distance(to) * 0.5);
        let ax = [along * long, side * half.x, up * half.y];
        for k in 0..3 {
            for s in [-1.0, 1.0] {
                let (n, u, v) = (ax[k] * s, ax[(k + 1) % 3] * s, ax[(k + 2) % 3]);
                let first = b.pos.len() as u32;
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let at = n + u * x + v * y;
                    b.vertex(mid + at, n.normalize(), [m, 0, 0], [0.0; 2], 0.5, 0.0);
                    let out = n.normalize() + (u * x).normalize() + (v * y).normalize();
                    b.torn.last_mut().unwrap()[1] = pack(out.normalize(), SPLINTER);
                }
                // la terna along, side, up è sinistrorsa
                b.idx.extend([0, 2, 1, 0, 3, 2].map(|i| first + i));
            }
        }
    }
    b.mesh().unwrap()
}

/// Il numero di una materia come lo portano i vertici: sta in un byte, lo riaprono `skin.wesl` e `ink.wesl`.
pub fn id(m: u8) -> f32 {
    m as f32 / 255.0
}
/// La stessa superficie in 32 byte per vertice invece di 56, pronta per la scheda video. I punti restano interi:
/// arrotondarli aprirebbe fessure tra un blocco e l'altro.
pub fn pressed(mut m: Mesh) -> Mesh {
    use bevy::mesh::{VertexAttributeValues as Values, VertexFormat};
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let half = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    if let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) {
        let col = col.iter().map(|c| c.map(byte)).collect();
        let mut a = Mesh::ATTRIBUTE_COLOR;
        a.format = VertexFormat::Unorm8x4;
        m.insert_attribute(a, Values::Unorm8x4(col));
    }
    if let Some(Values::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) {
        let uv = uv.iter().map(|c| c.map(half)).collect();
        let mut a = Mesh::ATTRIBUTE_UV_0;
        a.format = VertexFormat::Unorm16x2;
        m.insert_attribute(a, Values::Unorm16x2(uv));
    }
    if m.count_vertices() < u16::MAX as usize
        && let Some(Indices::U32(i)) = m.indices()
    {
        let i = i.iter().map(|k| *k as u16).collect();
        m.insert_indices(Indices::U16(i));
    }
    _ = m.compress_normals();
    m
}

#[derive(Default)]
pub struct Buf {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    /// I tre materiali e la pienezza attorno.
    pub col: Vec<[f32; 4]>,
    /// Peso del secondo e del terzo materiale.
    pub uv: Vec<[f32; 2]>,
    /// x quanto è rotto, y verso in cui si gonfia il tratto nero.
    pub torn: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
}
impl Buf {
    /// Vertice di vetro: qui il colore è un colore vero.
    /// Un riquadro di terreno piatto.
    fn slab(&mut self, x0: f32, z0: f32, x1: f32, z1: f32) {
        let k = self.pos.len() as u32;
        for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
            self.vertex(vec3(x, 0.0, z), Vec3::Y, [GROUND, 0, 0], [0.0; 2], 0.5, 0.0);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| k + i));
    }
    /// Tutto ciò che sta oltre la mappa: parte dalla quota del suo bordo e digrada fino al piano.
    fn outskirts(&mut self, far: f32, soil: &Soil) {
        const STEP: i32 = 8;
        let side = (HALF * 2.0) as i32 / STEP;
        let rings = [0.0, 24.0, 70.0, 160.0, 320.0, far - HALF];
        let first = self.pos.len() as u32;
        for out in rings {
            let down = (out / 320.0).min(1.0);
            let k = 1.0 - down * down * (3.0 - 2.0 * down);
            for i in 0..4 * side {
                let t = (i % side) as f32 / side as f32 * 2.0 - 1.0;
                let q = match i / side {
                    0 => vec2(t, -1.0),
                    1 => vec2(1.0, t),
                    2 => vec2(-t, 1.0),
                    _ => vec2(-1.0, -t),
                };
                let edge = (q * HALF).clamp(Vec2::splat(-HALF + 0.01), Vec2::splat(HALF - 0.01));
                // il primo giro sta un dito più in basso e più in dentro, o fra i due resterebbe un filo di cielo
                let (into, low) = if out == 0.0 { (0.5, 0.25) } else { (0.0, 0.0) };
                let p = q * (HALF + out - into);
                self.vertex(vec3(p.x, soil.bare(vec3(edge.x, 0.0, edge.y)) * k - low, p.y), Vec3::Y, [GROUND, 0, 0], [0.0; 2], 0.5, 0.0);
            }
        }
        let n = 4 * side as u32;
        for r in 0..rings.len() as u32 - 1 {
            for i in 0..n {
                let (a, b) = (first + r * n + i, first + r * n + (i + 1) % n);
                self.idx.extend([a, b, b + n, a, b + n, a + n]);
            }
        }
    }
    /// Apre la superficie dove sotto c'è una galleria.
    fn mouths(&mut self, soil: &Soil, zone: usize) {
        let from = corner_of(zone);
        let n = (ZONE / 8.0) as i32 + 1;
        let near = |k: i32| soil.vault.near(vec3(from.x + (k % n) as f32 * 8.0, 0.0, from.y + (k / n) as f32 * 8.0));
        if (0..n * n).any(near) {
            // un velo sopra il vuoto: dove la rampa sfiora il prato le due superfici si coprono invece di lasciare fessure
            self.trim(|p| soil.vault.dist(p - Vec3::Y * LAP));
        }
    }
    /// Toglie ciò che sta dove `f` è positivo, tagliando i triangoli a metà.
    fn trim(&mut self, f: impl Fn(Vec3) -> f32) {
        let v: Vec<f32> = self.pos.iter().map(|p| f(Vec3::from_array(*p))).collect();
        if v.iter().all(|v| *v <= 0.0) {
            return;
        }
        let mut cuts: bevy::platform::collections::HashMap<(u32, u32), u32> = Default::default();
        let old = std::mem::take(&mut self.idx);
        for t in old.chunks_exact(3) {
            let out = [0, 1, 2].map(|k| v[t[k] as usize] > 0.0);
            match out.iter().filter(|o| **o).count() {
                0 => self.idx.extend(t),
                3 => {}
                n => {
                    // chi è solo dalla sua parte viene per primo, il giro resta lo stesso
                    let k = (0..3).find(|k| out[*k] == (n == 1)).unwrap();
                    let [a, b, c] = [0, 1, 2].map(|i| t[(k + i) % 3]);
                    let mut cut = |i: u32, j: u32| {
                        *cuts.entry((i.min(j), i.max(j))).or_insert_with(|| {
                            let (vi, vj) = (v[i as usize], v[j as usize]);
                            self.between(i, j, vi / (vi - vj))
                        })
                    };
                    let (ab, ca) = (cut(a, b), cut(c, a));
                    if n == 1 {
                        self.idx.extend([ab, b, c, ab, c, ca]);
                    } else {
                        self.idx.extend([a, ab, ca]);
                    }
                }
            }
        }
    }
    /// Un vertice nuovo tra due.
    fn between(&mut self, i: u32, j: u32, t: f32) -> u32 {
        let (i, j) = (i as usize, j as usize);
        fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
        }
        self.pos.push(mix(self.pos[i], self.pos[j], t));
        self.nor.push(mix(self.nor[i], self.nor[j], t));
        // i materiali sono numeri, non colori: si prendono da uno dei due
        let mut col = self.col[i];
        col[3] += (self.col[j][3] - col[3]) * t;
        self.col.push(col);
        self.uv.push(mix(self.uv[i], self.uv[j], t));
        self.torn.push(self.torn[i]);
        self.pos.len() as u32 - 1
    }
    /// Una striscia che scende dai vertici di un bordo.
    fn skirt(&mut self, line: impl Iterator<Item = u32>) {
        let mut last: Option<(u32, u32)> = None;
        for top in line {
            let i = top as usize;
            let low = self.pos.len() as u32;
            let [x, y, z] = self.pos[i];
            self.pos.push([x, y - 1.3, z]);
            self.nor.push(self.nor[i]);
            self.col.push(self.col[i]);
            self.uv.push(self.uv[i]);
            self.torn.push(self.torn[i]);
            if let Some((a, b)) = last {
                self.idx.extend([a, top, low, a, low, b]);
            }
            last = Some((top, low));
        }
    }
    fn pane(&mut self, p: Vec3, n: Vec3) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push([1.0; 4]);
        self.uv.push([0.0; 2]);
        self.torn.push([0.0; 2]);
    }
    pub fn vertex(&mut self, p: Vec3, n: Vec3, m: [u8; 3], w: [f32; 2], occl: f32, torn: f32) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        let [a, b, c] = m.map(id);
        self.col.push([a, b, c, occl]);
        self.uv.push(w);
        self.torn.push([torn, pack(n, THICK)]);
    }
    /// Un vertice copiato com'è da un'altra superficie.
    pub fn raw(&mut self, p: Vec3, n: Vec3, col: [f32; 4], uv: [f32; 2], torn: [f32; 2]) -> u32 {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push(col);
        self.uv.push(uv);
        self.torn.push(torn);
        self.pos.len() as u32 - 1
    }
    /// Un vertice con i materiali già scritti, preso da un'altra superficie.
    pub fn like(&mut self, p: Vec3, n: Vec3, col: [f32; 4]) {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.col.push(col);
        self.uv.push([0.0; 2]);
        self.torn.push([0.0, pack(n, THICK)]);
    }
    /// Il vertice `i` andrebbe bene anche qui? Stesso punto, cambiano solo luce e materiali.
    fn is(&self, i: u32, n: Vec3, m: [u8; 3]) -> bool {
        let i = i as usize;
        let [a, b, c, _] = self.col[i];
        [a, b, c] == m.map(id) && Vec3::from(self.nor[i]).dot(n) > 0.9995
    }
    /// Lo stesso vertice in un altro posto.
    pub fn again(&mut self, i: u32, at: Vec3) -> u32 {
        let i = i as usize;
        self.pos.push(at.to_array());
        self.nor.push(self.nor[i]);
        self.col.push(self.col[i]);
        self.uv.push(self.uv[i]);
        self.torn.push(self.torn[i]);
        self.pos.len() as u32 - 1
    }
    pub fn mesh(self) -> Option<Mesh> {
        (!self.idx.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, usage())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.torn)
                .with_inserted_indices(Indices::U32(self.idx))
        })
    }
}

/// Com'era un pezzo l'ultima volta che ne ho fatto la superficie.
pub struct Shape {
    grid: Arc<Grid>,
    /// Blocchi ancora da rifare.
    wait: Vec<bool>,
    /// Quante volte ogni blocco è stato rifatto: un risultato in ritardo non copre uno più nuovo.
    turn: Vec<u32>,
    /// Blocchi in lavorazione in sottofondo.
    busy: Vec<(usize, u32, Task<Vec<Fresh>>)>,
    /// Quando.
    time: f32,
    /// Quando l'ho visto la prima volta.
    born: f32,
    /// Disegnato in un pezzo solo, con la sua veste (`dress.rs`): alla prima rottura si divide in blocchi.
    joined: bool,
}
impl Shape {
    /// La superficie è quella di `g`, e non c'è altro lavoro in giro.
    pub fn still(&self, g: &Grid) -> bool {
        let same = self.grid.dims == g.dims && g.rev == self.grid.rev && g.soot == self.grid.soot;
        same && self.busy.is_empty() && !self.wait.contains(&true)
    }
    pub fn home(&self) -> Vec3 {
        self.grid.home
    }
    pub fn size(&self) -> f32 {
        self.grid.size
    }
    /// Appena staccato, e ancora senza superficie. Dopo un poco non conta più: nessuno deve aspettarlo per sempre.
    pub fn unborn(&self, time: f32) -> bool {
        // le schegge no: se mancano un istante non se ne accorge nessuno
        self.grid.count > 200 && !self.busy.is_empty() && (time - self.born).abs() < LABOR
    }
    /// Il blocco che si vede è ancora quello di prima del colpo.
    pub fn late(&self, k: usize) -> bool {
        self.wait.get(k) == Some(&true) || self.busy.iter().any(|b| b.0 == k)
    }
}
/// Una superficie nuova: pezzo, blocco, vetro, mesh (niente se il blocco è rimasto vuoto).
pub struct Fresh {
    pub id: u32,
    pub block: usize,
    pub glass: bool,
    pub mesh: Option<Mesh>,
    /// La stessa, alleggerita per quando è lontana.
    pub less: Less,
    /// Pezzo mai toccato: lo stampo da cui esce. Senza mesh, vale quella già fatta per un gemello.
    pub twin: Option<usize>,
    pub copy: bool,
    /// Le stesse, già passate alla scheda video.
    pub coat: Option<super::thin::Coat>,
}
impl Fresh {
    /// Passa le superfici alla scheda video.
    pub fn take(&mut self, meshes: &mut Assets<Mesh>) -> Option<super::thin::Coat> {
        let mut all = std::iter::once(Some(self.mesh.take()?)).chain(std::mem::take(&mut self.less));
        Some(super::thin::Coat(std::array::from_fn(|_| all.next().flatten().map(|m| meshes.add(m)))))
    }
}

/// Blocchi in sottofondo per ogni pezzo che brucia: il fuoco cambia tutto di continuo e non deve fare scatti.
const PACE: usize = 3;
/// Da quanti cubetti un pezzo appena staccato si fa in sottofondo: la cima di un abete, fatta subito, ferma il gioco.
const BULKY: usize = 1500;
/// Quanto si aspetta la superficie intera di un pezzo appena staccato: un teschio gigante sono decine di blocchi.
const LABOR: f32 = 2.0;
/// Rifà solo i blocchi cambiati, in sottofondo: arrivano uno o due fotogrammi dopo il colpo. I pezzi nuovi subito, tranne
/// quelli grossi: ciò da cui si staccano cambia anche lui in sottofondo, e fino ad allora si vede ancora intero.
pub fn refresh<'a>(
    bodies: impl Iterator<Item = &'a Body>,
    seen: &mut HashMap<u32, Shape>,
    known: &mut HashSet<usize>,
    time: f32,
    pool: &TaskPool,
) -> Vec<Fresh> {
    let mut out = vec![];
    let mut copies = vec![];
    let mut jobs = vec![];
    let mut suits = vec![];
    let mut relics = vec![];
    let begun = std::time::Instant::now();
    for b in bodies {
        let g = &b.grid;
        if seen.get(&b.id).is_some_and(|o| o.still(g)) {
            continue;
        }
        let list = blocks(g);
        let fresh = seen.get(&b.id).is_none_or(|o| o.grid.dims != g.dims);
        let o = seen.entry(b.id).or_insert_with(|| Shape {
            grid: Arc::new(g.clone()),
            wait: vec![],
            turn: vec![],
            busy: vec![],
            time,
            born: time,
            joined: false,
        });
        if fresh {
            // chi cambia taglia riparte da qui: senza, sembrerebbe nuovo a ogni fotogramma. I blocchi in più spariscono
            o.busy.clear();
            let gone = (list.len()..o.wait.len()).flat_map(|k| [(k, false), (k, true)]);
            out.extend(gone.map(|(block, glass)| Fresh {
                id: b.id,
                block,
                glass,
                mesh: None,
                less: default(),
                twin: None,
                copy: false, coat: None
            }));
            if o.grid.dims != g.dims {
                (o.grid, o.time) = (Arc::new(g.clone()), time);
            }
        }
        let turn = &o.turn;
        o.busy.retain_mut(|(k, t, task)| match check_ready(task) {
            Some(done) => {
                if turn[*k] == *t {
                    out.extend(done);
                }
                false
            }
            None => true,
        });
        // anche dove il vetro è finito: la sua vecchia superficie va tolta
        let panes = g.form.as_ref().is_some_and(|(f, _)| f.has(mat::GLASS));
        if fresh {
            o.wait = vec![true; list.len()];
            o.turn = vec![0; list.len()];
        } else if g.rev != o.grid.rev || g.soot != o.grid.soot && (time - o.time).abs() > 0.12 {
            o.wait.iter_mut().zip(stale(g, &o.grid)).for_each(|(w, s)| *w |= s);
            (o.grid, o.time) = (Arc::new(g.clone()), time);
        }
        let kinds = if panes { 2 } else { 1 };
        // i gemelli intatti condividono la superficie: un branco intero costa come uno solo
        let twin = g.twin().filter(|_| fresh);
        if twin.is_some_and(|t| !known.insert(t)) {
            o.wait.fill(false);
            o.joined = super::dress::suited(g).is_some();
            copies.extend((0..list.len()).map(|k| Fresh {
                id: b.id,
                block: k,
                glass: false,
                mesh: None,
                less: default(),
                twin,
                copy: true, coat: None
            }));
            continue;
        }
        if let Some(r) = super::relic::of(g).filter(|_| fresh) {
            // la superficie è una sola, qualunque sia la sua griglia: sta tutta nel primo blocco
            o.wait.fill(false);
            relics.push((b.id, r, g.size, twin, list.len()));
            continue;
        }
        if let Some(who) = super::dress::suited(g) {
            let id = b.id;
            let new = move |v: Vec<(usize, Option<Mesh>, Less)>, twin| -> Vec<Fresh> {
                v.into_iter().map(|(block, mesh, less)| Fresh { id, block, glass: false, mesh, less, twin, copy: false, coat: None }).collect()
            };
            if fresh && time > 0.0 && twin.is_none() {
                o.wait.fill(false);
                let (g, all) = (o.grid.clone(), vec![true; list.len()]);
                let task = async move { new(super::dress::wear(&g, who, Some(&all)), None) };
                o.busy.push((0, o.turn[0], AsyncComputeTaskPool::get_or_init(TaskPool::default).spawn(task)));
            } else if fresh {
                o.wait.fill(false);
                o.joined = twin.is_some();
                suits.push((g, who, new, twin));
            } else if o.busy.is_empty() && o.wait.contains(&true) {
                // uno alla volta: chi arriva tardi coprirebbe un risultato più nuovo
                let ask = if std::mem::take(&mut o.joined) { vec![true; list.len()] } else { o.wait.clone() };
                let g = o.grid.clone();
                let task = async move { new(super::dress::wear(&g, who, Some(&ask)), None) };
                o.busy.push((0, o.turn[0], AsyncComputeTaskPool::get_or_init(TaskPool::default).spawn(task)));
                o.wait.fill(false);
            }
            continue;
        }
        for (k, (lo, hi)) in list.into_iter().enumerate() {
            if !o.wait[k] {
                continue;
            }
            let id = b.id;
            let make = move |g: &Grid, glass| {
                let mesh = region(g, glass, lo, hi);
                let less = mesh.as_ref().filter(|_| !glass).map_or(default(), |m| thin(m, g.size));
                // compatte da subito: quelle di una zona intera aspettano tutte insieme in memoria
                let (mesh, less) = (mesh.map(pressed), less.map(|m| m.map(pressed)));
                Fresh { id, block: k, glass, mesh, less, twin, copy: false, coat: None }
            };
            if !fresh || time > 0.0 && twin.is_none() && g.count > BULKY {
                if g.burning() && o.busy.len() >= PACE || o.busy.iter().any(|x| x.0 == k) {
                    continue;
                }
                let g = o.grid.clone();
                let task = async move {
                    let late = super::prova::lazy();
                    if late > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(late));
                    }
                    (0..kinds).map(|n| make(&g, n == 1)).collect()
                };
                let task = AsyncComputeTaskPool::get_or_init(TaskPool::default).spawn(task);
                o.busy.push((k, o.turn[k] + 1, task));
            } else {
                jobs.extend((0..kinds).map(|n| (g, make, n == 1)));
            }
            o.wait[k] = false;
            o.turn[k] += 1;
        }
    }
    let mut names: Vec<String> = suits.iter().map(|(g, who, ..)| format!("{:?} {}", who.0, g.count)).collect();
    names.extend(relics.iter().map(|r| format!("reliquia {:?}", r.1)));
    let mut plain: Vec<_> = jobs.iter().map(|j| (j.0.count, j.0.dims, j.0.twin().is_some())).collect();
    plain.dedup();
    names.extend(plain.into_iter().filter(|p| p.0 > 200).map(|p| format!("{} cubi {} stampo {}", p.0, p.1, p.2)));
    out.extend(
        pool.scope(|s| {
            for (g, who, new, twin) in suits {
                let all = vec![true; blocks(g).len()];
                s.spawn(async move {
                    let mut all = new(super::dress::wear(g, who, twin.is_none().then_some(&all)), twin);
                    if twin.is_some() && who.0.own() {
                        all.iter_mut().for_each(super::fine::spare);
                    }
                    all
                });
            }
        })
        .into_iter()
        .flatten(),
    );
    out.extend(
        pool.scope(|s| {
            for (id, r, size, twin, n) in relics {
                s.spawn(async move {
                    let (mesh, less) = super::relic::ready(r, size).clone();
                    let none = (1..n).map(move |block| Fresh { id, block, glass: false, mesh: None, less: default(), twin, copy: false, coat: None });
                    std::iter::once(Fresh { id, block: 0, glass: false, mesh, less, twin, copy: false, coat: None }).chain(none).collect::<Vec<_>>()
                });
            }
        })
        .into_iter()
        .flatten(),
    );
    out.extend(pool.scope(|s| {
        for (g, make, glass) in jobs {
            s.spawn(async move { make(g, glass) });
        }
    }));
    // in gioco non deve succedere: chi si vede la prima volta va preparato dal caricamento
    let ms = begun.elapsed().as_millis();
    if time > 0.0 && ms > 25 {
        crate::diary::note(format!("LENTO pezzi: {ms} ms per {}", names.join(", ")));
    }
    out.extend(copies);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La superficie deve stare attaccata ai cubetti: quello che si vede è quello che si colpisce.
    #[test]
    fn superficie_aderente() {
        let mut parts: Vec<Grid> = crate::sim::swarm::samples().into_iter().skip(1).map(|b| b.grid).collect();
        for g in &mut parts {
            g.carve(g.centroid(), 0.25, 3.0);
        }
        for g in parts {
            let m = build(&g, false).unwrap();
            for v in m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap() {
                let c = ((Vec3::from(*v) - g.origin) / g.size).floor().as_ivec3();
                assert!(block(-1, 1).any(|o| g.get(c + o) != 0), "vertice nel vuoto: {v:?}, {c}");
            }
        }
    }

    /// I blocchi, messi insieme, devono dare la stessa superficie della mesh intera: niente giunture.
    #[test]
    fn i_blocchi_combaciano() {
        let points = |m: Option<Mesh>| -> Vec<[i32; 6]> {
            let Some(m) = m else { return vec![] };
            let get = |a| m.attribute(a).unwrap().as_float3().unwrap().to_vec();
            let (p, n) = (get(Mesh::ATTRIBUTE_POSITION), get(Mesh::ATTRIBUTE_NORMAL));
            // angolo per angolo: quali facce usano lo stesso vertice non conta
            m.indices()
                .unwrap()
                .iter()
                .map(|i| (p[i], n[i]))
                .map(|(p, n)| std::array::from_fn(|k| if k < 3 { p[k] * 2e3 } else { n[k - 3] * 50.0 }.round() as i32))
                .collect()
        };
        for mut g in
            [crate::sim::prop::shed(), crate::sim::prop::sandbox(), crate::sim::swarm::samples().swap_remove(0).grid]
        {
            g.carve(vec3(1.6, 1.7, 1.6), 0.4, 3.0);
            g.carve(vec3(1.6, 0.5, 2.6), 0.4, 3.0);
            g.carve(vec3(1.1, 1.3, 0.0), 0.25, 3.0);
            let mut whole = points(surface(&g, false, IVec3::ZERO, g.dims, RES, None));
            let mut parts: Vec<_> =
                blocks(&g).into_iter().flat_map(|(a, b)| points(surface(&g, false, a, b, RES, None))).collect();
            assert!(blocks(&g).len() > 4);
            whole.sort_unstable();
            parts.sort_unstable();
            assert_eq!(whole.len(), parts.len());
            let off = whole.iter().zip(&parts).filter(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 1)).count();
            assert!(off * 1000 < whole.len(), "{off} punti diversi su {}", whole.len());
        }
    }

    /// Un solo numero rotto in una mesh annerisce tutto lo schermo.
    #[test]
    fn niente_numeri_rotti() {
        use crate::sim::{BLAST, Input, Mode, Out, SLUG, World};
        let mut w = World::range(Mode::Dummy, 1);
        for x in [4.0, 4.4, 4.8] {
            w.strike(11, vec3(x, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
        }
        for k in 0..8 {
            w.strike(
                k,
                vec3(-9.3 + k as f32 * 2.4 + 0.6, 0.6, -2.1),
                Vec3::NEG_Z,
                if k % 2 == 0 { &SLUG } else { &BLAST },
            );
        }
        w.blast(vec3(10.0, 1.0, -9.0), &mut Out::default());
        let mut seen = std::collections::HashSet::new();
        for s in 0..6 {
            // chi non è cambiato dal giro prima, o è la copia di uno già visto, ha la stessa superficie
            let all: Vec<_> = w.bodies().filter(|b| seen.insert(b.grid.twin().map_or((b.id as usize, b.grid.rev as usize), |t| (t, usize::MAX)))).collect();
            let next = std::sync::atomic::AtomicUsize::new(0);
            let look = || {
                while let Some(b) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    for m in [build(&b.grid, false), build(&b.grid, true)].into_iter().flatten() {
                        for a in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
                            for v in m.attribute(a).unwrap().as_float3().unwrap() {
                                let v = Vec3::from(*v);
                                let ok = v.is_finite()
                                    && (a.id != Mesh::ATTRIBUTE_NORMAL.id || (v.length() - 1.0).abs() < 0.01);
                                assert!(ok, "passo {s}, pezzo {} ({:?}): {} {v}", b.id, b.grid.main(), a.name);
                            }
                        }
                    }
                }
            };
            std::thread::scope(|t| (0..4).for_each(|_| _ = t.spawn(look)));
            for _ in 0..30 {
                w.step(&[Input::default()]);
            }
        }
    }

    /// Quanto costa il fuoco a ogni fotogramma: simulazione, e superfici da rifare.
    #[test]
    fn costo_del_fuoco() {
        use crate::sim::{FLAME, Mode, World};
        let mut w = World::range(Mode::Dummy, 1);
        let mut seen: HashMap<u32, Shape> = default();
        let mut known = default();
        for s in 0..5 {
            let (mut sim, mut worst, mut draw, mut peak, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0);
            for f in 0..120 {
                if f % 3 == 0 && s < 3 {
                    w.strike(8, vec3(-8.6 + f as f32 * 0.01, 2.4, -8.15), Vec3::NEG_Z, &FLAME);
                }
                let t = std::time::Instant::now();
                w.step(&[crate::sim::Input::default()]);
                let a = t.elapsed().as_secs_f32() * 1000.0;
                let t = std::time::Instant::now();
                n += refresh(w.bodies(), &mut seen, &mut known, w.time, &TaskPool::new()).len()
                    * ((s, f) != (0, 0)) as usize;
                let b = t.elapsed().as_secs_f32() * 1000.0;
                (sim, worst, draw, peak) = (sim + a, worst.max(a), draw + b, peak.max(b));
            }
            println!(
                "FUOCO {}-{} s: simulazione {:.1} ms (picco {worst:.1}), superfici {:.1} ms (picco {peak:.1}), rifatte {n}, eventi {}",
                s * 2,
                s * 2 + 2,
                sim / 120.0,
                draw / 120.0,
                w.ev.len()
            );
            w.ev.clear();
        }
    }

    /// Quanto costa preparare all'avvio ciò che poi compare di colpo.
    #[test]
    fn costo_del_portale() {
        let t = std::time::Instant::now();
        let warm = crate::sim::swarm::samples();
        let shape = t.elapsed().as_secs_f32();
        let n = refresh(warm.iter(), &mut default(), &mut default(), 0.0, &TaskPool::new()).len();
        println!("PORTALE: forma {shape:.2} s, superfici {:.2} s, blocchi {n}", t.elapsed().as_secs_f32() - shape);
        assert!(n > 10);
        // triangoli da disegnare per ogni nemico intero
        let mut w = crate::sim::World::range(crate::sim::Mode::Dummy, 1);
        w.spawn_swarm(1, crate::sim::Mode::Dummy);
        let tris = |b: &Body| -> usize {
            let g = &b.grid;
            let m = blocks(g).into_iter().filter_map(|(lo, hi)| region(g, false, lo, hi));
            m.map(|m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3).sum()
        };
        println!("TRIANGOLI portale {}, i suoi pezzi {}", tris(&warm[0]), warm[1..11].iter().map(tris).sum::<usize>());
        w.spawn_hoarder(Vec3::ZERO, 0.0, crate::sim::Mode::Dummy);
        println!("TRIANGOLI rigattiere {}", w.hoard[0].bodies().map(tris).sum::<usize>());
        println!("TRIANGOLI scorticato {}", w.pack[0].bodies().map(tris).sum::<usize>());
        w.spawn_wheel(Vec3::ZERO, crate::sim::Mode::Dummy);
        let wheel = w.wheels[0].bodies().map(tris).sum::<usize>();
        println!("TRIANGOLI macina {wheel}, pezzi {}", w.wheels[0].bodies().count());
        let one = |k: usize| w.wheels[0].bodies().nth(k).map(tris);
        println!("TRIANGOLI vertebra {:?}, testa {:?}, costa {:?}, nodo {:?}, stomaco {:?}, macina {:?}", one(1), one(0), one(20), one(48), one(53), one(54));
        w.show_mantice(Vec3::ZERO, 0.0, default());
        let each: Vec<usize> = w.macine[0].parts.iter().map(tris).collect();
        println!("TRIANGOLI mantice {} {each:?}", each.iter().sum::<usize>());
        println!("TRIANGOLI pulce {}", w.fleas[0].bodies().map(tris).sum::<usize>());
    }

    /// Un pezzo che cambia taglia si rifà una volta sola, e dei blocchi che non ha più non resta niente.
    #[test]
    fn chi_cambia_taglia_si_rifa_una_volta() {
        let cube = |n: f32| Grid::sculpt(Vec3::splat(-n), Vec3::splat(n), 0.1, |_| (mat::FLESH, -0.1));
        let (mut seen, mut known) = (default(), default());
        let mut b = Body::new(1, cube(2.0), rapier3d::prelude::Pose::identity());
        let mut turn = |b: &Body| refresh(std::iter::once(b), &mut seen, &mut known, 0.0, &TaskPool::new());
        let many = blocks(&b.grid).len();
        turn(&b);
        assert!(turn(&b).is_empty());
        b.grid = cube(0.5);
        let gone = turn(&b).iter().filter(|f| f.mesh.is_none() && !f.glass).count();
        assert!(gone >= many - blocks(&b.grid).len(), "{gone} di {many}");
        assert!(turn(&b).is_empty(), "si rifà a ogni fotogramma");
    }
}
#[cfg(test)]
mod conti {
    use super::*;
    use crate::view::thin::LESS;

    /// Triangoli e memoria delle superfici di un nido intero, a ogni distanza.
    #[test]
    #[ignore]
    fn misura_nido() {
        let mut w = crate::sim::World::new(1);
        w.clear();
        w.spawn_nest(crate::sim::nest::Kind::Womb, Vec3::ZERO, Vec3::Z);
        let pool = bevy::tasks::ComputeTaskPool::get_or_init(TaskPool::default);
        let t = std::time::Instant::now();
        let fresh = refresh(w.bodies(), &mut default(), &mut default(), 0.0, pool);
        println!("NIDO superfici fatte in {:.1} s", t.elapsed().as_secs_f32());
        let mut tris = [0; LESS + 1];
        let mut bytes = 0;
        for f in fresh {
            let Some(m) = f.mesh else { continue };
            let mut last = 0;
            for (k, m) in std::iter::once(Some(m)).chain(f.less).enumerate() {
                if let Some(m) = m {
                    last = m.indices().unwrap().len() / 3;
                    let wide = if matches!(m.indices(), Some(Indices::U16(_))) { 2 } else { 4 };
                    bytes += m.get_vertex_buffer_size() + last * 3 * wide;
                }
                tris[k] += last;
            }
        }
        println!("NIDO triangoli per distanza {tris:?}, memoria {:.0} MB", bytes as f32 / 1e6);
    }
}

/// Triangoli di ogni nemico di carne visto da vicino.
#[test]
#[ignore]
fn misura_peso_della_carne() {
    use crate::sim::{breed, flea, hoarder};
    let n = |l: &[Grid]| l.iter().filter_map(|g| build(g, false)).map(|m| m.indices().unwrap().len() / 3).sum::<usize>();
    println!("PESO pulce {}, Rigattiere {}", n(&flea::pieces()), n(&hoarder::pieces()));
    let all: Vec<usize> = breed::pieces().iter().map(|l| n(l)).collect();
    println!("PESO scorticati: media {}, il peggiore {}", all.iter().sum::<usize>() / all.len(), all.iter().max().unwrap());
}
