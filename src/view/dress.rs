//! La veste delle strutture: coppi, persiane, pietre e foglie fatte una per una (`real.rs`), appese ai cubetti che si
//! rompono (`flora.rs`). Ogni triangolo ha il cubetto che lo regge: quando quello cade, cade anche lui, e nel buco si
//! vede la superficie scavata di sempre. Dentro, dove la veste non arriva, resta quella.
use super::mesh::{self, Buf};
use super::real;
use super::thin::{self, LESS, Less};
use crate::sim::flora::Kind;
use crate::sim::home::{Cover, Cut, Design};
use crate::sim::voxel::{Form, Grid, mat};
use bevy::mesh::{Indices, VertexAttributeValues as Values};
use bevy::prelude::*;
use std::sync::{Arc, LazyLock, Mutex};

/// Fin qui, allontanandosi, si disegna anche l'interno di una casa chiusa. In una aperta da un crollo o da un buco
/// l'interno c'è sempre: senza, dei muri di fondo si vedrebbe il rovescio, nero.
const DEEP: usize = 3;
/// Oltre questo lato, in metri, un triangolo della veste si divide prima di decidere chi lo regge.
const WIDE: f32 = 0.55;
const NOBODY: u32 = u32::MAX;
/// Al posto di una materia: il muro rotto dentro è di sassi, l'intonaco sta solo fuori.
const CORE: u8 = 250;
/// Al posto di una materia: legno con la corteccia.
const RIND: u8 = 251;

/// Una superficie smontata, da cui prendere i triangoli che servono.
#[derive(Default)]
struct Raw {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    torn: Vec<[f32; 2]>,
    idx: Vec<[u32; 3]>,
    /// I triangoli prima di dividerli, e da dove a dove stanno i loro pezzi in `idx`: finché ci sono tutti si disegna
    /// quello intero.
    whole: Vec<([u32; 3], usize, usize)>,
}
impl Raw {
    fn of(m: &Mesh) -> Raw {
        let v3 = |a| m.attribute(a).and_then(Values::as_float3).unwrap().iter().map(|p| Vec3::from(*p)).collect();
        let v2 = |a| match m.attribute(a) {
            Some(Values::Float32x2(v)) => v.clone(),
            _ => vec![],
        };
        let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return default() };
        let Some(Indices::U32(idx)) = m.indices() else { return default() };
        Raw {
            pos: v3(Mesh::ATTRIBUTE_POSITION),
            nor: v3(Mesh::ATTRIBUTE_NORMAL),
            col: col.clone(),
            uv: v2(Mesh::ATTRIBUTE_UV_0),
            torn: v2(Mesh::ATTRIBUTE_UV_1),
            idx: idx.as_chunks::<3>().0.to_vec(),
            whole: vec![],
        }
    }
    fn mid(&self, t: &[u32; 3]) -> Vec3 {
        t.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / 3.0
    }
    /// Taglia a metà il lato più lungo finché ogni triangolo non sta attorno al suo cubetto.
    fn split(&mut self) {
        for whole in std::mem::take(&mut self.idx) {
            let from = self.idx.len();
            self.split_one(whole);
            self.whole.push((whole, from, self.idx.len()));
        }
    }
    /// Una casa nata crollata: la veste finisce sulla rottura dei muri, tagliata, non a cubetti interi.
    fn fallen(self, kind: Kind, early: f32) -> Raw {
        if kind.fallen(Vec3::ZERO).is_none() {
            return self;
        }
        let past = |p: Vec3| {
            // l'intonaco si stacca a lingue
            let rag = if early > 0.0 { 0.16 * (crate::sim::soil::lump(vec2(p.x + p.z, p.y) * 3.1, 17) - 0.5) + 0.10 * (crate::sim::soil::lump(vec2(p.x - p.z, p.y) * 8.0, 18) - 0.5) } else { 0.0 };
            kind.fallen(p).unwrap_or(-1.0) - 0.03 + early + rag
        };
        let mut b = Buf::default();
        let mut pick = Pick::new(&self);
        for t in &self.idx {
            let far = t.map(|i| past(self.pos[i as usize]));
            if far.iter().all(|d| *d < -0.45) {
                pick.add(&mut b, t, 0, far.iter().any(|d| *d > -0.8));
            } else if far.iter().any(|d| *d < 0.25) {
                cut(&mut b, t.map(|i| self.tip(i)), 1, &past);
            }
        }
        b.mesh().map_or(self, |m| Raw::of(&m))
    }
    fn join(&mut self, o: Raw) {
        let (v, t) = (self.pos.len() as u32, self.idx.len());
        self.pos.extend(o.pos);
        self.nor.extend(o.nor);
        self.col.extend(o.col);
        self.uv.extend(o.uv);
        self.torn.extend(o.torn);
        self.idx.extend(o.idx.iter().map(|k| k.map(|k| k + v)));
        if o.whole.is_empty() {
            self.whole.extend(o.idx.iter().enumerate().map(|(i, k)| (k.map(|k| k + v), t + i, t + i + 1)));
        }
        self.whole.extend(o.whole.iter().map(|(k, a, b)| (k.map(|k| k + v), a + t, b + t)));
    }
    fn tip(&self, i: u32) -> Tip {
        let i = i as usize;
        Tip { pos: self.pos[i], nor: self.nor[i], col: self.col[i], uv: self.uv[i], torn: self.torn[i] }
    }
    fn split_one(&mut self, whole: [u32; 3]) {
        let mut todo = vec![whole];
        while let Some(t) = todo.pop() {
            let p = t.map(|i| self.pos[i as usize]);
            let long = |k: usize| p[k].distance(p[(k + 1) % 3]);
            let k = (0..3).max_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap();
            if long(k) <= WIDE {
                self.idx.push(t);
                continue;
            }
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let (i, j) = (a as usize, b as usize);
            let n = self.pos.len() as u32;
            self.pos.push((self.pos[i] + self.pos[j]) * 0.5);
            self.nor.push((self.nor[i] + self.nor[j]).normalize_or(self.nor[i]));
            let mut col = self.col[i];
            col[3] = (col[3] + self.col[j][3]) * 0.5;
            self.col.push(col);
            self.uv.push([0, 1].map(|x| (self.uv[i][x] + self.uv[j][x]) * 0.5));
            self.torn.push(self.torn[i]);
            todo.extend([[a, n, c], [n, b, c]]);
        }
    }
}

/// Un vertice da solo, per tagliare i triangoli sull'orlo di una rottura.
#[derive(Clone, Copy)]
struct Tip {
    pos: Vec3,
    nor: Vec3,
    col: [f32; 4],
    uv: [f32; 2],
    torn: [f32; 2],
}
impl Tip {
    /// Le materie sono quelle del primo: sono numeri, e una via di mezzo sarebbe un'altra materia.
    fn mix(&self, b: &Tip, t: f32) -> Tip {
        let mut col = self.col;
        col[3] += (b.col[3] - col[3]) * t;
        Tip {
            pos: self.pos.lerp(b.pos, t),
            nor: self.nor.lerp(b.nor, t).normalize_or(self.nor),
            col,
            uv: [0, 1].map(|x| self.uv[x] + (b.uv[x] - self.uv[x]) * t),
            torn: self.torn,
        }
    }
}
/// Mette in `b` la parte di `t` dove `gone` sta sotto lo zero, dopo averlo diviso `fine` volte.
fn cut(b: &mut Buf, t: [Tip; 3], fine: u8, gone: &impl Fn(Vec3) -> f32) {
    if fine > 0 {
        let m = [0, 1, 2].map(|k| t[k].mix(&t[(k + 1) % 3], 0.5));
        for t in [[t[0], m[0], m[2]], [m[0], t[1], m[1]], [m[2], m[1], t[2]], m] {
            cut(b, t, fine - 1, gone);
        }
        return;
    }
    let g = t.map(|v| gone(v.pos));
    let mut ring: Vec<Tip> = Vec::with_capacity(4);
    for k in 0..3 {
        let j = (k + 1) % 3;
        if g[k] < 0.0 {
            ring.push(t[k]);
        }
        if (g[k] < 0.0) != (g[j] < 0.0) {
            ring.push(t[k].mix(&t[j], g[k] / (g[k] - g[j])));
        }
    }
    if ring.len() > 2 {
        let at: Vec<u32> = ring.iter().map(|v| b.raw(v.pos, v.nor, v.col, v.uv, [-1.0, v.torn[1]])).collect();
        (2..at.len()).for_each(|k| b.idx.extend([at[0], at[k - 1], at[k]]));
    }
}

/// I triangoli scelti, coi loro vertici rinumerati.
struct Pick<'a> {
    from: &'a Raw,
    to: bevy::platform::collections::HashMap<(u32, u8, bool), u32>,
}
impl<'a> Pick<'a> {
    fn new(from: &'a Raw) -> Pick<'a> {
        Pick { from, to: default() }
    }
    /// `now` = la materia di adesso, se il cubetto ha cambiato la sua (brucia, è cenere). `rim` = sta sull'orlo di un
    /// buco: lì la veste è un foglio aperto, e il tratto nero ne mostrerebbe il rovescio (`ink.wesl`).
    fn add(&mut self, b: &mut Buf, t: &[u32; 3], now: u8, rim: bool) {
        let r = self.from;
        let at = t.map(|i| {
            *self.to.entry((i, now, rim)).or_insert_with(|| {
                let i = i as usize;
                let mut col = r.col[i];
                let mut uv = r.uv[i];
                if now == CORE {
                    (col[0], col[1], col[2], uv) = (mat::STONE_B as f32 / 255.0, 0.0, real::RUBBLE as f32 / 255.0, [0.0; 2]);
                } else if now == RIND {
                    (col[2], uv) = (real::BARK as f32 / 255.0, [uv[0], 0.0]);
                } else if now != 0 {
                    let id = now as f32 / 255.0;
                    (col[0], col[1], col[2], uv) = (id, id, id, [0.0; 2]);
                }
                b.raw(r.pos[i], r.nor[i], col, uv, [if rim { -1.0 } else { r.torn[i][0] }, r.torn[i][1]])
            })
        });
        b.idx.extend(at);
    }
}

/// La veste di uno stampo, a ogni distanza, con chi regge ogni triangolo.
pub struct Dress {
    kind: Kind,
    /// Dove comincia lo stampo, in metri.
    low: Vec3,
    size: f32,
    levels: [(Raw, Vec<u32>); LESS + 1],
    home: Option<&'static Design>,
    /// I cubetti che hanno qualcosa addosso, e quelli accanto.
    worn: Vec<bool>,
    /// I cubetti che lo stampo ha ma la struttura no: non reggevano, e sono stati tolti alla nascita (`flora.rs`).
    never: Vec<u32>,
}

/// Le vesti fatte di recente: un paese usa pochi stampi, e tenerle tutte costerebbe memoria.
static HANGER: LazyLock<Mutex<Vec<((Kind, u32), Arc<Dress>)>>> = LazyLock::new(default);
const KEPT: usize = 5;

/// La veste adatta a questo pezzo, se ne esiste una.
pub fn suited(g: &Grid) -> Option<(Kind, u32)> {
    if crate::sim::model::real() == 0 {
        return None;
    }
    Kind::of(g).filter(|(k, _)| k.home().is_some() || super::trees::has(*k) || super::works::name(*k).is_some())
}
/// Una struttura vestita in cui si può guardare dentro: rotta, o nata crollata.
pub fn open(g: &Grid) -> bool {
    suited(g).is_some_and(|(k, _)| g.twin().is_none() || k.fallen(Vec3::ZERO).is_some())
}
fn dress(g: &Grid, who: (Kind, u32)) -> Arc<Dress> {
    let lock = || HANGER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, d)) = lock().iter().find(|d| d.0 == who) {
        return d.clone();
    }
    let new = Arc::new(Dress::new(g, who));
    let mut all = lock();
    if !all.iter().any(|d| d.0 == who) {
        if all.len() >= KEPT {
            all.remove(0);
        }
        all.push((who, new.clone()));
    }
    new
}

/// I pezzi della veste, e quanto ognuno si ferma prima della rottura con cui la casa è nata (`house::build`).
fn make((kind, s): (Kind, u32), less: usize) -> Vec<(Mesh, f32)> {
    match kind.home() {
        Some(d) => super::house::build(d, less),
        None => match super::works::name(kind) {
            Some(n) => {
                // chiese e fienili portano nel nome quale sono
                let s = if let Kind::Church(n) | Kind::Belfry(n) | Kind::Barn(n) = kind { n } else { s };
                vec![(super::works::make(n, s, less), 0.0)]
            }
            None => vec![(super::trees::tree(kind, s, less), 0.0)],
        },
    }
}

/// La veste intera di una struttura ancora intatta, come la si vede da molto lontano: vedi `afar.rs`.
pub fn plain(g: &Grid, less: usize) -> Option<Vec<Mesh>> {
    let who = suited(g)?;
    let parts = make(who, less).into_iter().filter_map(|(m, early)| {
        let r = Raw::of(&m).fallen(who.0, early);
        let mut b = Buf::default();
        let mut pick = Pick::new(&r);
        r.idx.iter().for_each(|t| pick.add(&mut b, t, 0, false));
        b.mesh()
    });
    Some(parts.collect())
}

/// Le ante di un portone stanno nel vuoto: le regge lo stipite alla loro altezza, tutte intere, non i cubetti che capita
/// di avere vicino. `None` = `p` non sta in un portone.
fn jamb(kind: Kind, p: Vec3) -> Option<Vec3> {
    let d = kind.home()?;
    d.holes.iter().filter(|h| h.cut == Cut::Door).find_map(|h| {
        let w = &d.wings[h.wing];
        let q = w.onto(h.side, w.into(p));
        let x = q.x - h.at.center().x;
        let hung = x.abs() < 0.84 && (-0.3..2.40).contains(&q.y) && q.z.abs() < 1.1;
        hung.then(|| w.from(w.off(h.side, vec3(h.at.center().x + 1.08 * x.signum(), q.y.max(0.1), -0.2))))
    })
}

impl Dress {
    fn new(g: &Grid, who: (Kind, u32)) -> Dress {
        let (form, start) = g.form.as_ref().unwrap();
        let low = g.origin + g.home - start.as_vec3() * g.size;
        let span = form.span();
        // dal più vicino al più lontano: il primo pieno regge
        let mut near: Vec<IVec3> = (-3..=3).flat_map(|z| (-3..=3).flat_map(move |y| (-3..=3).map(move |x| IVec3::new(x, y, z)))).collect();
        near.sort_by_key(|o| o.length_squared());
        near.retain(|o| o.length_squared() <= 11);
        // costruito da mani d'uomo, non cresciuto
        let home = who.0.home().is_some() || super::works::name(who.0).is_some();
        // il pezzo di una casa deve stare quasi a contatto, o resterebbe sospeso dove il tetto è già crollato
        let reach = near.iter().take_while(|o| o.length_squared() <= if who.0.home().is_some() { 4 } else { 11 }).count();
        let mut worn = vec![false; (span.x * span.y * span.z) as usize];
        let at = |c: IVec3| (c.x + span.x * (c.y + span.y * c.z)) as usize;
        // le briciole tolte appena scolpita la forma (`lair::sound`) non reggono niente
        let born = who.0.grid(who.1);
        let solid = |c: IVec3| form.cell(c) != 0 && born.form.as_ref().is_none_or(|(_, s)| born.get(c - *s) != 0);
        let levels = std::array::from_fn(|less| {
            let mut r = Raw::default();
            for (m, early) in make(who, less) {
                let mut part = Raw::of(&m);
                if home {
                    part.split();
                    if early > -1.0 {
                        part = part.fallen(who.0, early);
                    }
                }
                r.join(part);
            }
            let mut hold: Vec<u32> = r
                .idx
                .iter()
                .map(|t| {
                    let n = t.iter().map(|i| r.nor[*i as usize]).sum::<Vec3>().normalize_or_zero();
                    let mid = jamb(who.0, r.mid(t)).unwrap_or(r.mid(t) - n * g.size * 0.35);
                    let c = ((mid - low) / g.size).floor().as_ivec3();
                    let bark = !home && !(53..=55).contains(&id(r.col[t[0] as usize][0]));
                    let wood = || near[..reach.min(33)].iter().map(|o| c + *o).find(|c| form.cell(*c) == mat::WOOD && solid(*c));
                    let any = || near[..reach].iter().map(|o| c + *o).find(|c| solid(*c));
                    // le pietre sull'orlo di un crollo sporgono: se la testa non trova chi la regge si vede dentro la pietra, nera
                    let edge = || {
                        let brim = who.0.fallen(mid).is_some_and(|f| f > -0.85) && matches!(id(r.col[t[0] as usize][0]), mat::CONCRETE | mat::ROCK | mat::STONE_B);
                        near[reach..].iter().filter(|_| brim).map(|o| c + *o).find(|c| solid(*c))
                    };
                    let c = if bark { wood().or_else(any) } else { any().or_else(edge) };
                    c.map_or(NOBODY, |c| at(c) as u32)
                })
                .collect();
            // i due triangoli di un quadrato cadono insieme: se no il bordo di ogni buco è una sega
            let mut k = 1;
            while k < hold.len() {
                let same = r.idx[k].iter().filter(|i| r.idx[k - 1].contains(i)).count() == 2;
                if same {
                    hold[k] = hold[k - 1];
                }
                k += 1 + same as usize;
            }
            if less == 0 {
                hold.iter().filter(|h| **h != NOBODY).for_each(|h| worn[*h as usize] = true);
            }
            (r, hold)
        });
        // chi sta accanto a un cubetto vestito è coperto anche lui
        let old = worn.clone();
        for i in 0..old.len() {
            let i3 = i as i32;
            let c = IVec3::new(i3 % span.x, i3 / span.x % span.y, i3 / (span.x * span.y));
            worn[i] |= crate::sim::voxel::DIRS.iter().map(|d| c + *d).any(|c| c.cmpge(IVec3::ZERO).all() && c.cmplt(span).all() && old[at(c)]);
        }
        let never = (0..worn.len() as i32)
            .filter(|i| {
                let c = IVec3::new(i % span.x, i / span.x % span.y, i / (span.x * span.y));
                form.cell(c) != 0 && !solid(c)
            })
            .map(|i| i as u32)
            .collect();
        Dress { kind: who.0, home: who.0.home(), low, size: g.size, levels, worn, never }
    }

    /// Nella struttura intatta qui c'era un cubetto?
    fn was(&self, form: &Form, c: IVec3) -> bool {
        let s = form.span();
        form.cell(c) != 0 && self.never.binary_search(&((c.x + s.x * (c.y + s.y * c.z)) as u32)).is_err()
    }
    /// Quanto è rotto attorno a `p`: sotto zero la veste c'è ancora. Segue la stessa curva della superficie scavata,
    /// con un po' di sbriciolatura. `None` = qui attorno non c'è mai stato niente.
    fn gone(&self, g: &Grid, p: Vec3) -> Option<f32> {
        let (form, start) = g.form.as_ref().unwrap();
        let q = (p - self.low) / self.size - 0.5;
        let (lo, f) = (q.floor(), q - q.floor());
        let (mut all, mut lost) = (0.0, 0.0);
        for k in 0..8 {
            let o = IVec3::new(k & 1, k >> 1 & 1, k >> 2);
            let c = lo.as_ivec3() + o;
            if self.was(form, c) {
                let w = o.as_vec3() * f + (1.0 - o.as_vec3()) * (1.0 - f);
                let w = w.x * w.y * w.z;
                all += w;
                lost += w * (g.get(c - *start) == 0) as u8 as f32;
            }
        }
        let crumb = (p.x * 13.1 + p.y * 7.3).sin() * (p.y * 11.7 - p.z * 9.1).sin() + 0.6 * (p.x * 29.0 - p.z * 31.0 + p.y * 23.0).sin();
        (all > 0.04).then(|| lost / all - 0.5 + crumb * 0.13)
    }
    /// Dove sta nello stampo il cubetto numero `h`.
    fn spot(&self, form: &Form, h: u32) -> IVec3 {
        let (h, s) = (h as i32, form.span());
        IVec3::new(h % s.x, h / s.x % s.y, h / (s.x * s.y))
    }
    /// Quanto è vicina una rottura a ogni cubetto dello stampo: 2 = lo tocca, 1 = poco più in là. Vuoto se è intatta.
    fn hurt(&self, g: &Grid) -> Vec<u8> {
        let (form, start) = g.form.as_ref().unwrap();
        let span = form.span();
        let mut hurt = vec![0u8; if g.twin().is_some() { 0 } else { (span.x * span.y * span.z) as usize }];
        for k in 0..hurt.len() {
            let c = self.spot(form, k as u32);
            if !self.was(form, c) || g.get(c - *start) != 0 {
                continue;
            }
            for o in 0..125 {
                let o = IVec3::new(o % 5, o / 5 % 5, o / 25) - 2;
                let q = c + o;
                if q.cmpge(IVec3::ZERO).all() && q.cmplt(span).all() {
                    let h = &mut hurt[(q.x + span.x * (q.y + span.y * q.z)) as usize];
                    *h = (*h).max(if o.abs().max_element() < 2 { 2 } else { 1 });
                }
            }
        }
        hurt
    }
    /// Il cubetto `h` c'è ancora, com'era, e nessuna rottura gli è vicina.
    fn alive(&self, g: &Grid, hurt: &[u8], h: u32) -> bool {
        let (form, start) = g.form.as_ref().unwrap();
        if h == NOBODY || hurt.get(h as usize).is_some_and(|x| *x != 0) {
            return false;
        }
        let c = self.spot(form, h);
        g.get(c - *start) == form.cell(c)
    }
    /// Il blocco di `mesh::blocks` che disegna ciò che regge il cubetto `h`. Un pezzo staccato è più piccolo dello stampo:
    /// chi sta appena fuori appartiene al blocco accanto, chi sta lontano non è suo.
    fn block(&self, g: &Grid, h: u32) -> Option<usize> {
        if h == NOBODY {
            return None;
        }
        let (form, start) = g.form.as_ref().unwrap();
        let c = self.spot(form, h) - *start;
        let near = c.clamp(IVec3::ZERO, g.dims - 1);
        let (b, count) = (near / mesh::BLOCK, (g.dims + mesh::BLOCK - 1) / mesh::BLOCK);
        ((near - c).abs().max_element() < 2).then(|| (b.x + count.x * (b.y + count.y * b.z)) as usize)
    }
    /// `p` guarda una stanza? Lì la superficie di sempre è chiusa, e il tratto ci sta.
    fn inside(&self, p: Vec3) -> bool {
        self.home.is_some_and(|d| d.wings.iter().any(|w| {
            let l = w.into(p);
            l.x.abs() < w.half.x - 0.10 && l.z.abs() < w.half.y - 0.10
        }))
    }
    /// Attorno a `p` non è cambiato niente da quando la forma è nata.
    fn quiet(&self, g: &Grid, p: Vec3) -> bool {
        let (form, start) = g.form.as_ref().unwrap();
        let c = ((p - self.low) / self.size).floor().as_ivec3();
        (0..27).map(|k| c + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1).all(|c| !self.was(form, c) || g.get(c - *start) != 0)
    }
    /// Attorno a `p` mancano solo le briciole tolte alla nascita: non è una rottura.
    fn crumbs(&self, g: &Grid, p: Vec3) -> bool {
        let (form, start) = g.form.as_ref().unwrap();
        let c = ((p - self.low) / self.size).floor().as_ivec3();
        let mut some = false;
        let near = (0..27).map(|k| c + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1).filter(|c| form.cell(*c) != 0);
        !self.never.is_empty() && near.into_iter().all(|c| {
            let lost = !self.was(form, c);
            some |= lost;
            lost || g.get(c - *start) != 0
        }) && some
    }
    /// `p` stava dentro la materia, o sta dove la casa era già crollata? Allora è una rottura.
    fn deep(&self, form: &Form, p: Vec3) -> bool {
        self.kind.fallen(p).is_some_and(|d| d.abs() < 0.07) || form.at(((p - self.low) / self.size * form.res() as f32).floor().as_ivec3()).0 > 0.9
    }
    /// La superficie scavata in `p` è nascosta dalla veste?
    fn hides(&self, form: &Form, p: Vec3, n: Vec3, m: u8) -> bool {
        // la massa delle foglie non si vede mai: ci sono quelle vere
        let built = self.home.is_some() || super::works::name(self.kind).is_some_and(|n| n != "cavo");
        if !built && (53..=55).contains(&m) {
            return true;
        }
        // il tronco del patriarca ha una nicchia in cui si entra: resta il suo, con la corteccia (`wear`)
        if self.kind == Kind::Elder && p.y < 6.0 {
            return false;
        }
        let q = (p - self.low) / self.size;
        if self.deep(form, p) {
            return false;
        }
        let Some(d) = self.home else { return true };
        // dentro anche uno solo dei corpi: è una stanza, e lì resta la superficie scavata
        let room = d.wings.iter().any(|w| {
            let l = w.into(p);
            let m = w.into(p + n) - l;
            let (x, z) = (l.x.abs() - w.half.x, l.z.abs() - w.half.y);
            let run = l.y - w.roof(vec2(l.x, l.z));
            let outside = z > 0.04 || x > 0.04 || run > 0.45;
            let wall = z > -0.10 && m.z * l.z.signum() > 0.5 || x > -0.10 && m.x * l.x.signum() > 0.5;
            let top = run > if w.cover == Cover::Flat { -0.12 } else { 0.10 } && m.y > 0.3;
            !(outside || wall || top)
        });
        if room {
            return false;
        }
        let c = (q - n * 0.4).floor().as_ivec3();
        let s = form.span();
        c.cmpge(IVec3::ZERO).all() && c.cmplt(s).all() && self.worn[(c.x + s.x * (c.y + s.y * c.z)) as usize]
    }
}
/// Il numero della materia scritto in un vertice.
fn id(x: f32) -> u8 {
    (x * 255.0).round() as u8
}

/// La superficie di `g`: la veste che regge ancora, più quella scavata dove la veste non c'è. Con `apart` un pezzo per
/// blocco (`mesh::blocks`), e di questi solo quelli chiesti; se no tutto nel primo.
pub fn wear(g: &Grid, who: (Kind, u32), apart: Option<&[bool]>) -> Vec<(usize, Option<Mesh>, Less)> {
    sewn(g, who, apart).into_iter().map(|(k, m, less)| (k, m.map(mesh::pressed), less.map(|m| m.map(mesh::pressed)))).collect()
}
fn sewn(g: &Grid, who: (Kind, u32), apart: Option<&[bool]>) -> Vec<(usize, Option<Mesh>, Less)> {
    let d = dress(g, who);
    let (form, start) = g.form.as_ref().unwrap();
    let span = form.span();
    let list = if apart.is_some() { mesh::blocks(g) } else { vec![(IVec3::ZERO, g.dims)] };
    let ask = |k: usize| apart.is_none_or(|a| a[k]);
    let fresh = g.twin().is_some();
    let home = who.0.home().is_some();
    let open = open(g);
    // la parte scavata
    let mut inner: Vec<[Option<Raw>; LESS + 1]> = vec![];
    for (k, (lo, hi)) in list.iter().enumerate() {
        let made = if ask(k) { mesh::region(g, false, *lo, *hi) } else { None };
        let kept = made.and_then(|m| {
            let r = Raw::of(&m);
            let mut b = Buf::default();
            let mut pick = Pick::new(&r);
            for t in &r.idx {
                let n = t.iter().map(|i| r.nor[*i as usize]).sum::<Vec3>().normalize_or(Vec3::Y);
                let (p, m) = (r.mid(t), id(r.col[t[0] as usize][0]));
                let broken = d.deep(form, p);
                // le strutture dei luoghi sono vestite tutte: dove nessuno ha rotto niente, sotto non c'è niente da vedere
                if !home && broken && (d.crumbs(g, p) || super::works::name(who.0).is_some_and(|n| n != "cavo") && d.quiet(g, p)) {
                    continue;
                }
                // la rottura con cui la casa è nata è fatta di pietre e assi intere, finché nessuno la tocca
                let built = !matches!(m, mat::WOOD | mat::BEAM);
                if built && who.0.fallen(p).is_some_and(|f| f > -0.42) && (fresh || d.quiet(g, p)) {
                    continue;
                }
                if !d.hides(form, p, n, m) || !fresh && !(53..=55).contains(&m) && d.gone(g, p - n * g.size * 0.3).is_some_and(|x| x > -0.3) {
                    let core = crate::sim::voxel::is_plaster(m) && broken;
                    pick.add(&mut b, t, if core { CORE } else if who.0 == Kind::Elder && m == mat::WOOD { RIND } else { 0 }, broken || !fresh && !d.inside(p));
                }
            }
            b.mesh()
        });
        inner.push(match kept {
            None => [const { None }; LESS + 1],
            Some(m) => {
                let less = thin::thin(&m, g.size);
                let mut last = Raw::of(&m);
                std::array::from_fn(|k| {
                    if k >= DEEP && !open {
                        return None;
                    }
                    // le stanze si vedono dalle finestre: da dieci metri basta la forma dei muri
                    if (1..DEEP).contains(&k) && let Some(m) = &less[k + 1] {
                        last = Raw::of(m);
                    }
                    Some(Raw { pos: last.pos.clone(), nor: last.nor.clone(), col: last.col.clone(), uv: last.uv.clone(), torn: last.torn.clone(), idx: last.idx.clone(), whole: vec![] })
                })
            }
        });
    }
    let mut out: Vec<(usize, Option<Mesh>, Less)> = (0..list.len()).filter(|k| ask(*k)).map(|k| (k, None, default())).collect();
    let slot: Vec<Option<usize>> = {
        let mut n = 0;
        (0..list.len()).map(|k| ask(k).then(|| (n, n += 1).0)).collect()
    };
    let hurt = d.hurt(g);
    for level in 0..=LESS {
        let (r, hold) = &d.levels[level];
        let mut bufs: Vec<(Buf, Pick)> = out.iter().map(|_| (Buf::default(), Pick::new(r))).collect();
        let one = [([0; 3], 0, r.idx.len())];
        let groups = if r.whole.is_empty() { &one[..] } else { &r.whole[..] };
        let mut todo: Vec<(&[u32; 3], u32)> = Vec::with_capacity(r.idx.len());
        for (t, from, to) in groups {
            let all = &hold[*from..*to];
            // un triangolo grande si disegna intero finché ci sono tutti i suoi pezzi, ma mai a cavallo di due blocchi: il
            // vicino può essere rimasto quello di prima, e si aprirebbe un buco a denti
            let one = || apart.is_none() || all.iter().all(|h| d.block(g, *h) == d.block(g, all[0]));
            if !r.whole.is_empty() && all.len() > 1 && all.iter().all(|h| d.alive(g, &hurt, *h)) && one() {
                todo.push((t, hold[*from]));
            } else {
                todo.extend(r.idx[*from..*to].iter().zip(hold[*from..*to].iter().copied()));
            }
        }
        for (t, h) in &todo {
            let t = *t;
            if *h == NOBODY {
                continue;
            }
            let h3 = *h as i32;
            let whole = IVec3::new(h3 % span.x, h3 / span.x % span.y, h3 / (span.x * span.y));
            let c = whole - *start;
            let now = g.get(c);
            let Some(k) = (if apart.is_some() { d.block(g, *h) } else { Some(0) }) else { continue };
            let Some(s) = slot[k] else { continue };
            let (b, pick) = &mut bufs[s];
            // le foglie cadono intere, il resto si spezza dove passa la rottura
            let leaf = (53..=55).contains(&id(r.col[t[0] as usize][0]));
            if !leaf && !fresh && hurt[*h as usize] == 2 {
                let tips = t.map(|i| r.tip(i));
                let blank = if now == 0 { 1.0 } else { -1.0 };
                cut(b, tips, (level == 0) as u8, &|p| d.gone(g, p).unwrap_or(blank));
            } else if now != 0 {
                pick.add(b, t, if now == form.cell(whole) { 0 } else { now }, !leaf && !fresh && hurt[*h as usize] > 0);
            }
        }
        for (s, (mut b, _)) in bufs.into_iter().enumerate() {
            let k = out[s].0;
            if let Some(r) = inner[k].get(level).and_then(|r| r.as_ref()) {
                let mut pick = Pick::new(r);
                r.idx.iter().for_each(|t| pick.add(&mut b, t, 0, false));
            }
            let m = b.mesh();
            if level == 0 { out[s].1 = m } else { out[s].2[level - 1] = m }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ogni traccia di chi c'era ha la sua veste, e i cubetti sotto la reggono quasi tutta.
    #[test]
    fn le_tracce_sono_vestite() {
        for (name, many, _) in crate::sim::traces::TRACES {
            for s in 0..many {
                let g = crate::sim::traces::sample(name, s).unwrap();
                let who = suited(&g).expect(name);
                let d = dress(&g, who);
                let all = d.levels[0].1.len();
                let lost = d.levels[0].1.iter().filter(|h| **h == NOBODY).count();
                println!("TRACCIA {name} {s}: {} cubetti, {all} triangoli, {lost} senza sostegno, lontano {}", g.count, d.levels[LESS].1.len());
                assert!(lost * 7 < all, "{name} {s}: {lost} triangoli su {all} non li regge nessuno");
                assert!(wear(&g, who, None).remove(0).1.is_some(), "{name} {s} non si vede");
            }
        }
    }
    /// Intatta la veste c'è tutta; dove si spara un buco si apre anche lei, e altrove non si muove niente.
    #[test]
    fn la_veste_si_rompe_coi_cubetti() {
        for kind in [Kind::House(1), Kind::House(4), Kind::Oak, Kind::Fir, Kind::Cypress] {
            let mut g = kind.grid(0);
            let who = suited(&g).expect("senza veste");
            let (form, start) = g.form.clone().unwrap();
            let s = form.span();
            let mut odd = std::collections::BTreeMap::new();
            for k in 0..s.x * s.y * s.z {
                let c = IVec3::new(k % s.x, k / s.x % s.y, k / (s.x * s.y));
                if form.cell(c) != 0 && g.get(c - start) == 0 {
                    *odd.entry(form.cell(c)).or_insert(0) += 1;
                }
            }
            println!("VESTE mancano già {odd:?}");
            let size = |v: &[(usize, Option<Mesh>, Less)]| -> usize { v.iter().filter_map(|x| x.1.as_ref()).map(real::weight).sum() };
            let t = std::time::Instant::now();
            let whole = size(&wear(&g, who, None));
            let first = t.elapsed();
            for k in 0..kind.many() {
                let g = kind.grid(k);
                let v = wear(&g, suited(&g).unwrap(), None).remove(0);
                let n: Vec<usize> = std::iter::once(&v.1).chain(v.2.iter()).map(|m| m.as_ref().map_or(0, real::weight) / 1000).collect();
                let d = dress(&g, suited(&g).unwrap());
                println!("VESTE {kind:?} {k}: livelli {n:?}, di cui veste {:?}", d.levels.each_ref().map(|l| l.0.idx.len() / 1000));
            }
            let near = |v: &[(usize, Option<Mesh>, Less)], p: Vec3, r: f32| -> usize {
                let d = dress(&kind.grid(0), who);
                let _ = v;
                d.levels[0].0.idx.iter().filter(|t| d.levels[0].0.mid(t).distance(p) < r).count()
            };
            let p = if kind.home().is_none() { vec3(0.0, 1.2, 0.0) } else { vec3(2.0, 4.0, 3.9) };
            assert!(near(&[], p, 0.8) > 0);
            for _ in 0..12 {
                g.carve(p, 0.7, 30.0);
            }
            let all = vec![true; mesh::blocks(&g).len()];
            let t = std::time::Instant::now();
            let hurt = wear(&g, who, Some(&all));
            let every = t.elapsed();
            let mut one = vec![false; all.len()];
            one[all.len() / 2] = true;
            let t = std::time::Instant::now();
            wear(&g, who, Some(&one));
            println!("VESTE {kind:?}: intera {whole} in {first:?}, rotta {} in {every:?}, un blocco {:?}", size(&hurt), t.elapsed());
            assert!(size(&hurt) > whole / 2);
        }
    }

    /// Quanto costa una casa nuova, passo per passo, su un processore solo.
    #[test]
    #[ignore = "solo misura"]
    fn costo_di_una_casa() {
        use crate::sim::home;
        let mut sum = [0.0f32; 4];
        let n = 8;
        for k in 0..n {
            let kind = if k < 7 { home::house(991, k) } else { home::farm(991, k) };
            let mut t = std::time::Instant::now();
            let mut lap = |i: usize| {
                sum[i] += t.elapsed().as_secs_f32();
                t = std::time::Instant::now();
            };
            let raw = kind.home().unwrap().grid();
            lap(0);
            let g = kind.grid(0);
            lap(1);
            let d = dress(&g, suited(&g).unwrap());
            lap(2);
            let v = wear(&g, suited(&g).unwrap(), None);
            lap(3);
            let bytes = |m: &Mesh| m.get_vertex_buffer_size() + m.get_index_buffer_bytes().map_or(0, |b| b.len());
            let mb: Vec<f32> = v.iter().flat_map(|x| x.1.iter().chain(x.2.iter().flatten())).map(|m| bytes(m) as f32 / 1e6).collect();
            println!("CASA {kind:?}: {} cubetti, {} caselle, {}k triangoli, MB {mb:.1?}", raw.count, raw.cells.len(), d.levels[0].0.idx.len() / 1000);
        }
        println!("COSTO medio: forma {:.2} s, forma e tenuta {:.2} s, veste {:.2} s, maglie {:.2} s", sum[0] / n as f32, sum[1] / n as f32, sum[2] / n as f32, sum[3] / n as f32);
    }
    /// Colpo dopo colpo si rifanno solo i blocchi toccati: quello che si vede deve restare come a rifarli tutti.
    #[test]
    fn a_blocchi_non_restano_buchi() {
        let house = [vec3(0.5, 4.0, 0.0), vec3(1.5, 6.5, 0.0), vec3(-1.5, 2.0, 0.0)];
        let beech = [vec3(0.2, 1.0, 0.0), vec3(0.0, 2.6, 0.0), vec3(0.0, 3.5, 0.0)];
        for (kind, hits) in [(Kind::House(2), house), (Kind::Beech, beech)] {
            let mut g = kind.grid(1);
            let who = suited(&g).unwrap();
            let all = vec![true; mesh::blocks(&g).len()];
            let area = |m: &Option<Mesh>| -> f32 {
                let Some(m) = m else { return 0.0 };
                let r = Raw::of(m);
                let tri = |t: &[u32; 3]| {
                    let p = t.map(|i| r.pos[i as usize]);
                    (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5
                };
                r.idx.iter().map(tri).sum()
            };
            // sulla faccia davanti, dovunque sia
            let hits = hits.map(|p| {
                let near = g.solid().map(|i| g.center(g.cell_of(i))).filter(|c| (c.x - p.x).abs() < 0.2 && (c.y - p.y).abs() < 0.2);
                near.max_by(|a, b| a.z.total_cmp(&b.z)).unwrap_or(p)
            });
            g.carve(hits[0], 0.3, 30.0);
            let mut shown: Vec<f32> = vec![0.0; all.len()];
            sewn(&g, who, Some(&all)).iter().for_each(|x| shown[x.0] = area(&x.1));
            for p in &hits[1..] {
                let old = g.clone();
                (0..12).for_each(|_| _ = g.carve(*p, 0.8, 30.0));
                let ask = mesh::stale(&g, &old);
                sewn(&g, who, Some(&ask)).iter().for_each(|x| shown[x.0] = area(&x.1));
                let whole: f32 = sewn(&g, who, Some(&all)).iter().map(|x| area(&x.1)).sum();
                let seen: f32 = shown.iter().sum();
                println!("BLOCCHI {kind:?}: rifatti {} su {}, superficie {seen:.1} contro {whole:.1}", ask.iter().filter(|a| **a).count(), all.len());
                assert!((seen - whole).abs() < whole * 0.002, "{kind:?}: {seen} contro {whole}");
            }
        }
    }

    /// Il rovescio di una superficie si vede nero: fuori da una casa, a nessuna distanza deve capitare spesso.
    #[test]
    fn nessun_muro_nero() {
        let mut worst = 0.0f32;
        for (seed, hole) in [(0, false), (1, false), (2, false), (3, false), (4, false), (5, false), (0, true), (1, true)] {
            let kind = Kind::House(seed);
            let Some(d) = kind.home() else { continue };
            let deep = d.plot.y;
            // la faccia davanti del corpo principale
            let front = (0..4).map(|s| d.wings[0].from(d.wings[0].off(s, Vec3::ZERO))).max_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
            let mut g = kind.grid(0);
            if hole {
                for k in 0..8 {
                    (0..12).for_each(|_| _ = g.carve(front + vec3(k as f32 * 0.6 - 2.0, 4.2, -0.25), 0.9, 30.0));
                }
            }
            let fell = kind.fallen(Vec3::ZERO).is_some();
            let v = sewn(&g, suited(&g).unwrap(), None).remove(0);
            let all: Vec<&Mesh> = v.1.iter().collect();
            let mut show = vec![];
            for level in 0..=LESS {
                let m = v.2[..level].iter().rev().flatten().next().unwrap_or(all[0]);
                show.push(black(&Raw::of(m), vec3(d.plot.x * 0.5, d.wings[0].eaves(), deep * 0.5)));
            }
            println!("NERO casa {seed} crollata {fell} bucata {hole}: {}", show.iter().map(|x| format!("{:.1}% di {}k", x.0 * 100.0, x.1 / 1000)).collect::<Vec<_>>().join(", "));
            worst = show.iter().fold(worst, |a, x| a.max(x.0));
        }
        // da lontano l'interno non si disegna: negli archi aperti si vede il buio, ed è giusto
        assert!(worst < 0.035, "{worst}");
    }

    /// Quanti sguardi da fuori, fra quelli che toccano la casa, finiscono sul rovescio di qualcosa. E quanti triangoli ha.
    fn black(r: &Raw, half: Vec3) -> (f32, usize) {
        // i triangoli per caselle di mezzo metro
        const C: f32 = 0.5;
        let mut near: bevy::platform::collections::HashMap<IVec3, Vec<u32>> = default();
        for (k, t) in r.idx.iter().enumerate() {
            let p = t.map(|i| r.pos[i as usize]);
            let (lo, hi) = ((p[0].min(p[1]).min(p[2]) / C).floor().as_ivec3(), (p[0].max(p[1]).max(p[2]) / C).floor().as_ivec3());
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        near.entry(IVec3::new(x, y, z)).or_default().push(k as u32);
                    }
                }
            }
        }
        let (mut hit, mut bad) = (0, 0);
        for k in 0..4000 {
            let luck = |s: i32| crate::sim::voxel::hash3(IVec3::new(k, s, 0), 77);
            let a = luck(0) * std::f32::consts::TAU;
            let eye = vec3(a.cos() * 25.0, 1.7 + luck(1) * 3.0, a.sin() * 25.0);
            let to = vec3((luck(2) * 2.0 - 1.0) * half.x, luck(3) * half.y, (luck(4) * 2.0 - 1.0) * half.z);
            let way = (to - eye).normalize();
            let mut last = IVec3::MAX;
            let mut best: Option<(f32, bool)> = None;
            for s in 0..400 {
                let c = ((eye + way * s as f32 * 0.1) / C).floor().as_ivec3();
                if c == last {
                    continue;
                }
                last = c;
                for t in near.get(&c).into_iter().flatten() {
                    let t = r.idx[*t as usize];
                    let [p, q, w] = t.map(|i| r.pos[i as usize]);
                    let (e, f) = (q - p, w - p);
                    let h = way.cross(f);
                    let det = e.dot(h);
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    let o = eye - p;
                    let u = o.dot(h) / det;
                    let q = o.cross(e);
                    let v = way.dot(q) / det;
                    let d = f.dot(q) / det;
                    // dove il tratto non c'è, il rovescio è trasparente
                    let back = det < 0.0;
                    let clear = back && r.torn[t[0] as usize][0] < 0.0;
                    if !clear && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d > 0.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, back));
                    }
                }
                if best.is_some_and(|b| b.0 < s as f32 * 0.1 - 1.0) {
                    break;
                }
            }
            if let Some((_, back)) = best {
                hit += 1;
                bad += back as usize;
            }
        }
        (bad as f32 / hit.max(1) as f32, r.idx.len())
    }
}
