//! Com'è fatta la Prima Bozza, fuori e dentro.
//!
//! Fuori è sempre la stessa bestia: un rettile tozzo, un teschio dalle orbite vuote al posto del muso, e costole piatte come le piastre di
//! un guscio che non si è mai chiuso. Dentro cambia a ogni partita, ma resta un corpo: dalla bocca la gola porta allo
//! stomaco, dallo stomaco si va nell'intestino, i polmoni stanno sotto la schiena, il cuore ha la sua corazza. Gli
//! organi si spostano, si scambiano di lato, e le gallerie che li uniscono si cercano una strada nuova.
use super::Rng;
use super::brawn::{self, worn};
use super::hulk::SIZE;
use super::model::{add, blend, cap, horn};
use super::throat::{GREAT, PLAIN, SMALL};
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

// Tutte le misure qui sotto vengono poi moltiplicate per `SIZE`. Il davanti è verso -z, la terra sta a y 0.

/// Che cos'è una sala: decide pareti, luci e che cosa ci cresce.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Organ {
    Stomach,
    Lung,
    Liver,
    Bowel,
    Womb,
    Heart,
}
/// Una sala: il centro del pavimento, il raggio, l'altezza.
#[derive(Clone, Copy, Debug)]
pub struct Hall {
    pub organ: Organ,
    pub name: &'static str,
    pub at: Vec3,
    pub r: f32,
    pub high: f32,
}
impl Hall {
    fn mid(&self) -> Vec3 {
        self.at + Vec3::Y * self.high * 0.28
    }
    fn egg(&self, q: Vec3) -> f32 {
        egg(q, self.mid(), vec3(self.r, self.high * 0.72, self.r))
    }
}
/// Di che galleria si tratta: anche questo cambia le pareti.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Duct {
    /// L'esofago: spine di carne rivolte verso il fondo, come nelle tartarughe marine.
    Gullet,
    /// Trachea e bronchi: anelli di cartilagine.
    Windpipe,
    /// Intestino: pieghe.
    Bowel,
    /// Le grandi vene, che portano al cuore.
    Vein,
    /// Uno squarcio aperto verso fuori.
    Gash,
}
/// Una galleria: i punti del pavimento, uno dopo l'altro, e mezza larghezza.
pub struct Gut {
    pub kind: Duct,
    pub line: Vec<Vec3>,
    pub r: f32,
    /// Le due sale che unisce, se sono sale.
    pub ends: (Option<usize>, Option<usize>),
    lo: Vec3,
    hi: Vec3,
}
/// L'interno di una creatura.
pub struct Anatomy {
    pub halls: Vec<Hall>,
    pub guts: Vec<Gut>,
    /// Gli sfiati: dal soffitto di un polmone al dorso.
    pub vents: Vec<(Vec3, Vec3, f32)>,
    /// Il nucleo: centro e raggio.
    pub heart: (Vec3, f32),
    /// Le vie d'entrata: la bocca, lo squarcio nel fianco, la coda.
    pub gates: [Vec3; 3],
    /// Le gole che ci crescono: sala, verso, quanto lontano dal centro, taglia.
    pub brood: Vec<(usize, f32, f32, f32)>,
    /// Colonne di carne: sala e posto.
    pub pillars: Vec<(usize, Vec2)>,
    /// Uova: centro e raggio.
    eggs: Vec<(Vec3, f32)>,
    /// La stanza del nucleo.
    pub core: usize,
    seed: u32,
}

// -------------------------------------------------------------------- strumenti

/// Rumore liscio nello spazio, da -1 a 1.
pub fn fuzz(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let i = i.as_ivec3();
    let h = |x, y, z| hash3(i + IVec3::new(x, y, z), seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let low = mix(mix(h(0, 0, 0), h(1, 0, 0), f.x), mix(h(0, 1, 0), h(1, 1, 0), f.x), f.y);
    let top = mix(mix(h(0, 0, 1), h(1, 0, 1), f.x), mix(h(0, 1, 1), h(1, 1, 1), f.x), f.y);
    mix(low, top, f.z) * 2.0 - 1.0
}
/// I cordoni sulle pareti di dentro: 1 in mezzo a uno, 0 dove non ce ne sono.
fn web(q: Vec3) -> f32 {
    (1.0 - fuzz(q / 5.5, 24).abs() * 5.5).max(0.0)
}
/// Quanto è lontana la vena più vicina, in proporzione a quanto è grossa.
fn vein(q: Vec3) -> f32 {
    (fuzz(q / 5.0, 21).abs() * 5.0).min(fuzz(q / 7.5 + 9.0, 22).abs() * 7.5)
}
/// Ellissoide con distanze quasi vere anche quando è molto allungato.
fn egg(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let a = (q / r).length();
    let b = (q / (r * r)).length();
    if b < 1e-6 { -r.min_element() } else { a * (a - 1.0) / b }
}
fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn turned(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

// ------------------------------------------------------------------------ fuori

/// Le anche, e dove il piede vorrebbe stare a terra, visti dal corpo. Le altre due sono dall'altra parte.
pub const HIPS: [(Vec3, Vec2); 2] =
    [(Vec3::new(35.0, 27.0, -33.0), Vec2::new(56.0, -47.0)), (Vec3::new(37.0, 27.0, 43.0), Vec2::new(58.0, 57.0))];

/// Il corpo senza pieghe né buchi.
pub fn hide(q: Vec3) -> f32 {
    let mut d = egg(q, vec3(0.0, 31.0, 8.0), vec3(48.0, 24.0, 61.0));
    let mut put = |e: f32, k: f32| d = blend(d, e, k);
    // le spalle e il bacino: due gobbe, una più storta dell'altra
    put(egg(q, vec3(4.0, 39.0, -23.0), vec3(31.0, 19.0, 26.0)), 8.0);
    put(egg(q, vec3(-4.0, 39.0, 30.0), vec3(32.0, 18.0, 30.0)), 8.0);
    put(egg(q, vec3(0.0, 20.0, 9.0), vec3(40.0, 13.0, 55.0)), 7.0);
    // i fianchi pendono, uno più dell'altro
    put(egg(q, vec3(30.0, 19.0, 4.0), vec3(17.0, 13.0, 29.0)), 6.0);
    put(egg(q, vec3(-31.0, 20.0, 6.0), vec3(17.0, 13.5, 30.0)), 6.0);
    // il collo, corto e grosso, col gozzo sotto
    put(cap(q, vec3(0.0, 25.0, -44.0), vec3(0.0, 18.0, -86.0), 21.0, 15.0), 8.0);
    put(egg(q, vec3(0.0, 13.0, -66.0), vec3(13.0, 9.0, 17.0)), 6.0);
    // la coda, piatta sopra: striscia a terra, e ci si sale
    put(cap(q, vec3(0.0, 25.0, 62.0), vec3(7.0, 11.0, 104.0), 18.0, 11.0), 8.0);
    put(cap(q, vec3(7.0, 11.0, 104.0), vec3(19.0, -1.0, 142.0), 11.0, 5.5), 6.0);
    put(cap(q, vec3(19.0, -1.0, 142.0), vec3(33.0, -6.0, 170.0), 5.5, 2.5), 4.0);
    // il torace si salda alle zampe: scapole davanti, cosce dietro
    for (h, _) in HIPS {
        for e in [-1.0, 1.0] {
            put(q.distance(vec3(h.x * e, h.y, h.z)) - 14.5, 8.0);
            put(cap(q, vec3(h.x * e, h.y, h.z), vec3(14.0 * e, 47.0, h.z * 0.8), 9.0, 6.0), 6.0);
        }
    }
    if q.z < -56.0 { d.min(skull(q).min(jaw(q))) } else { d }
}
/// Il cranio: largo e basso, il muso mozzo, le guance gonfie dei muscoli che chiudono le mascelle.
fn skull(q: Vec3) -> f32 {
    let mut d = egg(q, vec3(0.0, 24.0, -99.0), vec3(20.5, 12.5, 19.0));
    let a = vec3(q.x.abs(), q.y, q.z);
    d = blend(d, egg(a, vec3(14.0, 20.0, -92.0), vec3(10.0, 12.0, 12.0)), 5.0);
    let s = vec3(0.70, 1.0, 1.0);
    d = blend(d, cap(q * s, vec3(0.0, 21.5, -104.0), vec3(0.0, 20.5, -120.0), 11.5, 9.4), 5.0);
    // il muso finisce di netto, come tagliato
    d = -blend(-d, q.z + 130.0 - 0.10 * (q.y - 20.0), 3.0);
    d = blend(d, cap(q, vec3(0.0, 23.0, -92.0), vec3(0.0, 20.0, -76.0), 14.0, 14.0), 6.0);
    // la fronte è incavata tra gli occhi, e sotto le orbite la testa rientra
    -blend(-d, egg(a, vec3(0.0, 38.5, -109.0), vec3(8.0, 5.0, 14.0)), 4.0)
}
/// La mandibola: un vomere che ara la terra, largo quanto il cranio.
fn jaw(q: Vec3) -> f32 {
    let a = vec3(q.x.abs(), q.y, q.z);
    let mut d = cap(a, vec3(13.5, 3.5, -84.0), vec3(8.0, -1.0, -124.0), 7.5, 5.6);
    d = blend(d, egg(q, vec3(0.0, -2.0, -108.0), vec3(13.0, 6.0, 27.0)), 5.0);
    blend(d, egg(a, vec3(14.0, 9.0, -86.0), vec3(8.0, 9.0, 9.0)), 5.0)
}
/// L'angolo della bocca: da qui in avanti le due mascelle non si toccano.
const HINGE: f32 = -92.0;
/// Il vuoto tra le mascelle, da parte a parte: un cuneo che si apre in avanti.
fn gape(q: Vec3) -> f32 {
    let t = (HINGE - q.z) / 34.0;
    let mid = 8.0 - 1.0 * t + 1.2 * (q.z * 0.33 + q.x.abs() * 0.2).sin() * 0.5;
    ((q.y - mid).abs() - 6.2 * t.max(0.0).sqrt()).max(q.z - HINGE) * 0.9
}
/// Quota del dorso lungo l'asse.
fn crest(x: f32, z: f32) -> f32 {
    let mut y = 70.0;
    while y > 0.0 && hide(vec3(x, y, z)) > 0.0 {
        y -= 0.25;
    }
    y
}
/// Una costola: da dove parte, quanto scende lungo il fianco, dove sporge la punta.
struct Rib {
    z: f32,
    lean: f32,
    end: f32,
    wide: f32,
    tip: Vec3,
    out: Vec3,
}
/// Una vertebra: il piede della spina e quanto è alta.
struct Spine {
    foot: Vec3,
    tall: f32,
}
const RIBS: usize = 9;
/// L'asse attorno a cui si aprono le costole.
const KEEL: f32 = 17.0;
/// Cercare dove passa la pelle costa: le misure della gabbia si prendono una volta sola.
fn cage() -> &'static (Vec<Rib>, Vec<Spine>) {
    static DONE: OnceLock<(Vec<Rib>, Vec<Spine>)> = OnceLock::new();
    DONE.get_or_init(|| {
        let ribs = (0..RIBS * 2).map(|i| {
            let (k, e) = (i / 2, if i % 2 == 0 { 1.0 } else { -1.0 });
            let h = |s| hash3(IVec3::new(k as i32, i as i32 % 2, 0), s);
            let z = -33.0 + 10.4 * k as f32 + 1.0 * (h(1) - 0.5);
            let lean = (k as f32 - 3.6) * 0.055;
            // qualcuna è spezzata a metà
            let whole = h(2) > 0.22;
            let end = if whole { 1.18 + 0.30 * h(3) } else { 0.62 + 0.22 * h(3) };
            let dir = vec3(end.sin() * e, end.cos(), 0.0);
            let mut t = 60.0;
            let mut at = Vec3::ZERO;
            while t > 10.0 {
                let p = vec3(0.0, KEEL, 0.0) + dir * t;
                at = p.with_z(z + lean * p.x.abs());
                if hide(at) < 0.4 {
                    break;
                }
                t -= 0.25;
            }
            let out = (vec3(e * (0.75 + 0.3 * h(4)), -0.55 + 0.35 * h(5), 0.25 + lean * 3.0)).normalize();
            Rib { z, lean, end, wide: 4.2 + 0.7 * h(6), tip: at, out: out * if whole { 7.0 + 5.0 * h(7) } else { 0.0 } }
        });
        let spines = (0..16).map(|k| {
            let h = |s| hash3(IVec3::new(k, 9, 0), s);
            let t = k as f32 / 15.0;
            let z = -56.0 + 8.0 * k as f32 + 1.6 * (h(1) - 0.5);
            let x = 3.0 * (z * 0.045).sin();
            // le apofisi crescono verso le spalle e calano verso la coda
            let tall = 4.0 + 9.0 * (t * PI).sin() + 6.0 * h(3) * h(3);
            Spine { foot: vec3(x, crest(x, z), z), tall }
        });
        (ribs.collect(), spines.collect())
    })
}
/// Le ossa che sfondano la pelle. `smooth` è la distanza dal corpo liscio, `d` quella con le pieghe.
fn bones(q: Vec3, smooth: f32, d: f32, mut out: (u8, f32)) -> (u8, f32) {
    let (ribs, spines) = cage();
    if q.z > -60.0 && q.z < 76.0 && q.y > 8.0 {
        let a = q.x.abs().atan2(q.y - KEEL);
        for r in ribs.iter().skip(if q.x > 0.0 { 0 } else { 1 }).step_by(2) {
            let mid = r.z + r.lean * q.x.abs() + 1.1 * (a * 3.0 + r.z).sin();
            if (q.z - mid).abs() > 16.0 {
                continue;
            }
            // piastra larga in alto che si assottiglia verso la punta, coi bordi mangiati
            let left = r.end - a;
            let wide = r.wide * ease(-0.05, 0.55, left).sqrt() * (0.72 + 0.28 * ease(0.02, 0.30, a)) + 0.45 * fuzz(q / 2.6, 12);
            let side = (q.z - mid).abs() - wide;
            // una nervatura nel mezzo, e la piastra si alza dove è più larga
            let ridge = 0.8 * (1.0 - (q.z - mid).abs() / 1.3).max(0.0);
            let flat = (d.min(smooth + 0.6) - 0.2).abs() - 1.25 - ridge;
            let end = -left * 34.0;
            let box2 = vec2(side.max(end), flat);
            let e = box2.max(Vec2::ZERO).length() + box2.max_element().min(0.0) - 0.3;
            let grain = worn(q, vec3(a.cos() * q.x.signum(), -a.sin(), 0.0));
            out = add(out, mat::BONE, (e + grain) * 0.8);
            if r.out != Vec3::ZERO {
                let foot = r.tip - r.out * 0.4;
                out = add(out, mat::BONE, horn(q, foot, r.tip + r.out * 0.55 + Vec3::Y * 0.8, r.tip + r.out - Vec3::Y * 2.0, 2.6));
            }
        }
    }
    for s in spines {
        if (q.z - s.foot.z).abs() > 22.0 || (q.x - s.foot.x).abs() > 14.0 {
            continue;
        }
        // il corpo della vertebra affiora come una piastra, la spina è piegata all'indietro
        let o = q - s.foot - Vec3::Y * 0.2;
        let grain = worn(q, Vec3::Y);
        let body = egg(o, Vec3::ZERO, vec3(5.2, 2.2, 3.5)) + 0.3 * fuzz(q / 1.9, 14) + grain;
        out = add(out, mat::BONE, body);
        let e = horn(
            q,
            s.foot - Vec3::Y * 1.5,
            s.foot + vec3(0.0, s.tall * 0.65, s.tall * 0.10),
            s.foot + vec3(0.0, s.tall, s.tall * 0.55),
            1.7 + 0.10 * s.tall,
        );
        out = add(out, mat::BONE, e + grain * 0.7);
    }
    // sulla coda le creste stanno ai lati, come nei coccodrilli: in mezzo resta la strada
    if q.z > 60.0 {
        for k in 0..22 {
            let t = (k / 2) as f32 / 10.0;
            let e = if k % 2 == 0 { -1.0 } else { 1.0 };
            let line = vec3(2.0, 25.0, 74.0).lerp(vec3(9.0, 8.0, 111.0), (t * 2.0).min(1.0));
            let line = line.lerp(vec3(26.0, -5.0, 156.0), (t * 2.0 - 1.0).max(0.0));
            let wide = 15.0 - 11.0 * t;
            let foot = line + vec3(e * wide * 0.85, wide * 0.35, 0.0);
            let tall = 8.0 - 4.5 * t;
            let e = horn(q, foot, foot + vec3(e * tall * 0.3, tall * 0.6, 0.0), foot + vec3(e * tall * 0.35, tall, tall * 0.5), 2.0 - 1.1 * t);
            out = add(out, mat::BONE, e);
        }
    }
    out
}
/// Un'arcata d'osso: curva, grossa nel mezzo e sottile ai capi.
fn arch(q: Vec3, a: Vec3, b: Vec3, c: Vec3, r: f32) -> f32 {
    if q.distance(b) > a.distance(c) * 0.5 + 14.0 {
        return q.distance(b) - a.distance(c) * 0.5 - r;
    }
    let at = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
    let fat = |t: f32| r * (0.22 + 0.78 * (4.0 * t * (1.0 - t)).sqrt());
    (0..12).fold(f32::MAX, |d, k| {
        let (t, u) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
        d.min(cap(q, at(t), at(u), fat(t), fat(u)))
    })
}
/// Il bordo di una mascella visto dall'alto: da `u` = 0 all'angolo della bocca fino a 1 in mezzo al muso.
fn lip(u: f32) -> Vec2 {
    let t = u * PI * 0.5;
    vec2(15.5 * t.cos().max(0.0).powf(0.55), -94.0 - 35.0 * t.sin().powf(0.85))
}
/// Le due file di denti, metà testa: piede, punta, quanto sono grossi.
fn teeth() -> &'static [(Vec3, Vec3, f32)] {
    static DONE: OnceLock<Vec<(Vec3, Vec3, f32)>> = OnceLock::new();
    DONE.get_or_init(|| {
        let mut out = vec![];
        for (row, n) in [(0, 9), (1, 8)] {
            for k in 0..n {
                let h = |s| hash3(IVec3::new(k, row, 3), s);
                let u = 0.16 + 0.80 * (k as f32 + 0.5 + 0.35 * (h(1) - 0.5)) / n as f32;
                let at = lip(u);
                // in basso, in mezzo, manca qualche dente: di lì si entra
                if row == 1 && at.x < 6.0 {
                    continue;
                }
                // le zanne stanno dove il muso gira; uno ogni tanto è spezzato
                let fang = (1.0 - ((u - 0.62) / 0.13).abs()).max(0.0);
                let long = (3.6 + 1.6 * h(2) + 3.6 * fang) * if h(3) < 0.14 { 0.5 } else { 1.0 };
                let (y, way) = if row == 0 { (13.4, -1.0) } else { (3.2, 1.0) };
                let foot = vec3(at.x, y, at.y + if row == 0 { 0.8 } else { 2.4 });
                let lean = vec3(-0.10 * at.x / 15.0 + 0.24 * (h(4) - 0.5), way, 0.22 * (h(5) - 0.3));
                out.push((foot, foot + lean * long, 1.45 + 0.30 * h(6) + if row == 0 { 0.55 } else { 0.15 } * fang));
            }
        }
        out
    })
}
/// Le gengive d'osso, e i denti che ne escono: vengono dopo le caverne, che se no li mangerebbero.
fn bite(q: Vec3, mut out: (u8, f32)) -> (u8, f32) {
    if q.z > -86.0 || q.y < -8.0 || q.y > 24.0 {
        return out;
    }
    let a = vec3(q.x.abs(), q.y, q.z);
    let near = |y: f32, back: f32, n: i32| {
        (0..n).fold(f32::MAX, |d, k| {
            let [p, r] = [k, k + 1].map(|k| lip(k as f32 / 14.0));
            d.min(cap(a, vec3(p.x, y, p.y + back), vec3(r.x, y, r.y + back), 1.7, 1.7))
        })
    };
    let rough = 0.35 * fuzz(q / 1.7, 62) + 0.4 * (q.z * 0.9 + a.x * 0.7).sin();
    out = add(out, mat::BONE, (near(14.2, 0.8, 14) + rough) * 0.8);
    // sotto, in mezzo, la gengiva manca: è la soglia da cui si entra
    out = add(out, mat::BONE, (near(2.6, 2.4, 12) + rough) * 0.8);
    for (foot, tip, r) in teeth().iter().filter(|t| t.0.distance_squared(a) < 190.0) {
        let back = Vec3::Z * 0.10 * foot.distance(*tip);
        out = add(out, mat::BONE, horn(a, *foot, foot.lerp(*tip, 0.6) - back, *tip, *r));
    }
    out
}
/// La testa: un teschio che esce dalla carne, muso mozzo, orbite vuote. Prende la pelle già piegata.
fn head(q: Vec3, mut out: (u8, f32)) -> (u8, f32) {
    let a = vec3(q.x.abs(), q.y, q.z);
    let up = skull(q);
    let low = jaw(q);
    // osso vecchio: butterato, e crepato lungo le suture
    let crack = (1.0 - fuzz(q / 7.0, 65).abs() * 11.0).max(0.0);
    let rough = 0.8 * fuzz(q / 3.3, 61) + 0.45 * fuzz(q / 1.3, 62) + 1.7 * crack + 1.6 * worn(q, Vec3::Z);
    // l'osso nudo copre il muso e gira attorno alle orbite; dietro ricomincia la carne, col margine strappato
    let edge = -103.0 + 0.62 * (q.y - 16.0).max(0.0) + 2.6 * fuzz(q / 4.0, 63);
    let bare = (up - 1.5 + 0.4 * rough).max((q.z - edge) * 0.8).max(-up - 3.0);
    out = add(out, mat::BONE, bare);
    let below = (low - 1.6 + 0.4 * rough).max((q.z + 100.0 + 0.9 * (q.y - 2.0) + 5.0 * fuzz(q / 6.0, 64)) * 0.7).max(-low - 3.0);
    out = add(out, mat::BONE, below);
    // la corona sulla nuca, tre creste che si allungano sul collo
    for (x, s) in [(0.0, 1.0), (9.0, 0.9), (17.0, 0.8)] {
        let foot = vec3(x, 35.5 - 0.022 * x * x, -95.0);
        let e = arch(a, foot - vec3(0.0, 2.5, 12.0), foot + vec3(x * 0.12, 7.0 * s, 4.0), foot + vec3(x * 0.25, 5.5 * s, 27.0 * s), 4.6 * s);
        out = add(out, mat::BONE, e + 0.3 * rough);
    }
    // l'arcata sopra l'orbita, lo zigomo sotto, e il montante che li unisce dietro
    out = add(out, mat::BONE, arch(a, vec3(8.5, 29.0, -121.0), vec3(20.5, 39.0, -108.0), vec3(20.5, 31.0, -88.0), 3.6) + 0.3 * rough);
    out = add(out, mat::BONE, arch(a, vec3(10.5, 18.5, -120.0), vec3(23.0, 16.0, -106.0), vec3(23.5, 21.0, -87.0), 3.0) + 0.3 * rough);
    out = add(out, mat::BONE, cap(a, vec3(19.5, 32.0, -98.5), vec3(21.0, 19.5, -97.5), 2.2, 2.4) + 0.3 * rough);
    // le narici: due gocce strette e storte che in alto si toccano quasi, come in un teschio
    let nose = cap(vec3(a.x, a.y, (a.z + 129.0) * 0.3), vec3(3.3, 19.4, 0.0), vec3(1.5, 25.4, 0.0), 1.9, 0.8);
    // l'orbita: larga fuori, entra storta fin quasi a mezza testa
    let eye = vec3(17.5, 27.0, -108.5);
    let deep = vec3(7.6, 26.5, -103.5);
    let hole = cap(a, eye + vec3(5.0, 0.4, -2.0), deep, 7.4, 3.8) + 0.35 * fuzz(q / 2.2, 67);
    // dietro il montante, la finestra da cui passava il muscolo
    let gap = egg(a, vec3(22.0, 25.8, -90.5), vec3(5.0, 3.6, 5.2)) + 0.3 * fuzz(q / 2.0, 68);
    for (e, dark) in [(nose, a.z + 129.5), (hole, 18.0 - a.x), (gap, 21.0 - a.x)] {
        if -e > out.1 {
            out.1 = -e;
        }
        // in fondo è nero: ci si deve vedere il vuoto
        if e < 2.6 && out.0 != mat::AIR {
            out.0 = if up < -1.8 && dark > 0.8 * fuzz(q / 1.6, 69) { mat::TAR } else { mat::BONE };
        }
    }
    out
}
/// Ciò che pende tra le mascelle: i muscoli agli angoli e qualche filamento.
fn strands(q: Vec3, mut out: (u8, f32)) -> (u8, f32) {
    let a = vec3(q.x.abs(), q.y, q.z);
    for k in 0..5 {
        let h = |s| hash3(IVec3::new(k, 17, (q.x > 0.0) as i32), s);
        let z = HINGE - 1.5 - 3.6 * k as f32 - 1.5 * h(1);
        let x = 14.6 - 0.35 * k as f32;
        let r = 1.7 - 0.24 * k as f32;
        let up = vec3(x + 1.0 * h(2), 15.0, z);
        let down = vec3(x - 1.0, 1.5, z - 2.0 * h(3));
        let c = cap(a, up, down, r, r);
        // si strozzano a metà
        let u = ((a.y - 8.0) / 6.0).abs().min(1.0);
        out = add(out, if k % 2 == 0 { mat::SINEW } else { mat::MUSCLE }, c + 0.45 * r * (1.0 - u * u));
    }
    out
}

// ----------------------------------------------------------------------- dentro

/// Quanta carne resta tra un vuoto e la pelle, almeno.
const SKIN: f32 = 3.4;
/// La griglia su cui le gallerie cercano strada: passo in piano e in quota.
const WIDE: f32 = 3.0;
const TALL: f32 = 1.5;
const LOW: IVec3 = IVec3::new(-15, 0, -28);
const SPAN: IVec3 = IVec3::new(31, 29, 50);
fn spot(c: IVec3) -> Vec3 {
    let c = c + LOW;
    vec3(c.x as f32 * WIDE, 10.0 + c.y as f32 * TALL, c.z as f32 * WIDE)
}
fn cell(p: Vec3) -> IVec3 {
    IVec3::new((p.x / WIDE).round() as i32, ((p.y - 10.0) / TALL).round() as i32, (p.z / WIDE).round() as i32) - LOW
}
/// Dove una galleria larga `w` sta tutta sotto la pelle. La pelle è sempre la stessa: si guarda una volta per misura.
fn under(w: f32) -> &'static [bool] {
    static DONE: [OnceLock<Vec<bool>>; 2] = [OnceLock::new(), OnceLock::new()];
    let (k, w) = if w > 5.5 { (1, 7.2) } else { (0, 5.5) };
    DONE[k].get_or_init(|| {
        let many = SPAN.x * SPAN.y * SPAN.z;
        let deep = |i: i32| {
            let p = spot(IVec3::new(i % SPAN.x, i / SPAN.x % SPAN.y, i / SPAN.x / SPAN.y));
            let skin = SKIN;
            hide(p) < -SKIN
                && hide(p + Vec3::Y * w * 1.45) < -skin
                && (0..8).all(|k| {
                    let a = k as f32 * TAU / 8.0;
                    hide(p + vec3(a.cos() * w, w * 0.45, a.sin() * w)) < -skin
                })
        };
        (0..many).map(deep).collect()
    })
}
/// Il punto di una spezzata più vicino, visto quasi dall'alto: quanto dista, dov'è, e a quanti metri dall'inizio. La
/// quota è mediata coi tratti quasi altrettanto vicini, così nelle svolte in salita non nascono gradini.
fn nearest(line: &[Vec3], q: Vec3) -> (f32, Vec3, f32) {
    let each = || {
        let mut long = 0.0;
        line.windows(2).map(move |s| {
            let d = s[1] - s[0];
            let flat = vec2(d.x, d.z);
            let t = (vec2(q.x - s[0].x, q.z - s[0].z).dot(flat) / flat.length_squared()).clamp(0.0, 1.0);
            let f = s[0] + d * t;
            let l = d.length();
            long += l;
            (vec2(q.x - f.x, q.z - f.z).length() + 0.3 * (q.y - f.y).abs(), f, long - l + t * l)
        })
    };
    let mut best = (f32::MAX, Vec3::ZERO, 0.0);
    each().for_each(|n| if n.0 < best.0 { best = n });
    if best.0 < 14.0 {
        let near = each().filter(|n| n.0 < best.0 + 5.0 && (n.1.y - best.1.y).abs() < 6.0);
        let (y, w) = near.fold((0.0, 0.0), |a, n| {
            let w = (-(n.0 - best.0) / 1.3).exp();
            (a.0 + n.1.y * w, a.1 + w)
        });
        best.1.y = y / w;
    }
    best
}
fn long(line: &[Vec3]) -> f32 {
    line.windows(2).map(|s| s[0].distance(s[1])).sum()
}

impl Anatomy {
    /// L'interno che esce da un seme: si riprova finché ogni galleria trova posto.
    pub fn roll(seed: u32) -> Anatomy {
        Self::reroll(seed, 0)
    }
    /// Lo stesso, ma `skip` scarta quelle già viste: se in una non si cammina dappertutto se ne vuole un'altra.
    pub fn reroll(seed: u32, skip: u32) -> Anatomy {
        let mut why = std::collections::BTreeMap::<String, u32>::new();
        for k in skip * 4000..(skip + 1) * 4000 {
            match Self::attempt(seed, k) {
                Ok(a) => return a,
                Err(e) => *why.entry(e).or_default() += 1,
            }
        }
        panic!("nessuna anatomia possibile: {why:?}")
    }
    /// Un tentativo; se non riesce dice che cosa non ci stava.
    fn attempt(seed: u32, turn: u32) -> Result<Anatomy, String> {
        let mut r = Rng::new((seed as u64) << 20 | (turn as u64 * 7919 + 13));
        (0..5).for_each(|_| _ = r.f());
        let f = if r.f() < 0.5 { 1.0 } else { -1.0 };
        // il cuore davanti o dietro ai polmoni
        let front = r.f() < 0.5;
        let (hz, lz) = if front { (-20.0, 17.0) } else { (31.0, -12.0) };
        let hall = |organ, name, at: Vec3, r: f32, high| {
            // i pavimenti stanno sulla griglia delle gallerie
            let c = cell(at);
            Hall { organ, name, at: spot(c), r, high }
        };
        let (ground, up) = (13.0, 34.0);
        let mut j = |a: f32, b: f32| a + (b - a) * r.f();
        let side = |x: f32| if x > 0.0 { "destro" } else { "sinistro" };
        let mut halls = vec![
            hall(Organ::Stomach, "Stomaco", vec3(f * j(2.0, 9.0), ground, j(-26.0, -20.0)), j(14.5, 17.0), j(13.5, 15.5)),
            hall(Organ::Lung, "", vec3(f * j(19.5, 23.5), up, lz + j(-6.0, 6.0)), j(11.0, 13.0), j(12.0, 14.0)),
            hall(Organ::Lung, "", vec3(-f * j(19.5, 23.5), up, lz + j(-6.0, 6.0)), j(11.0, 13.0), j(12.0, 14.0)),
            hall(Organ::Liver, "Fegato", vec3(-f * j(21.0, 27.0), ground, j(-7.0, 6.0)), j(10.0, 12.0), j(11.0, 13.0)),
            hall(Organ::Bowel, "Intestino", vec3(f * j(12.0, 24.0), ground, j(5.0, 14.0)), j(10.5, 12.5), j(12.0, 14.0)),
            hall(Organ::Womb, "Covata", vec3(-f * j(-2.0, 12.0), ground, j(38.0, 45.0)), j(14.5, 17.0), j(13.0, 15.0)),
            hall(Organ::Heart, "Nucleo", vec3(j(-4.0, 4.0), up, hz + j(-4.0, 4.0)), 11.5, 14.0),
        ];
        for h in halls.iter_mut().filter(|h| h.organ == Organ::Lung) {
            h.name = if side(h.at.x) == "destro" { "Polmone destro" } else { "Polmone sinistro" };
        }
        let core = halls.len() - 1;
        // ogni sala deve stare dentro la pelle e lontana dalle altre
        for (i, h) in halls.iter().enumerate() {
            for k in 0..24 {
                let a = k as f32 * TAU / 12.0;
                let y = if k < 12 { 0.35 } else { 0.72 };
                let w = if k < 12 { 1.0 } else { 0.70 };
                if hide(h.at + vec3(a.cos() * h.r * w, h.high * y, a.sin() * h.r * w)) > -SKIN {
                    return Err(format!("{:?} contro la pelle", h.organ));
                }
            }
            if hide(h.at + Vec3::Y * h.high) > -SKIN {
                return Err(format!("{:?} contro il dorso", h.organ));
            }
            for o in &halls[i + 1..] {
                let flat = vec2(h.at.x - o.at.x, h.at.z - o.at.z).length();
                let over = (h.at.y - o.at.y).abs() > 15.0;
                // la corazza del nucleo vuole il suo spazio
                let gap = if o.organ == Organ::Heart { 9.5 } else { 3.5 };
                if !over && flat < h.r + o.r + gap {
                    return Err(format!("{:?} contro {:?}", h.organ, o.organ));
                }
            }
        }
        let heart = (halls[core].at + Vec3::Y * 6.5, 3.6);
        let mut me = Anatomy {
            halls,
            guts: vec![],
            vents: vec![],
            heart,
            gates: [vec3(0.0, -4.0, -130.0), Vec3::ZERO, vec3(20.5, 1.0, 144.0)],
            brood: vec![],
            pillars: vec![],
            eggs: vec![],
            core,
            seed,
        };
        // la gola: la lingua, poi giù fino allo stomaco
        let throat = vec3(0.0, 11.5, -72.0);
        let mouth = [vec3(0.0, -4.0, -138.0), vec3(0.0, -1.5, -122.0), vec3(0.0, 3.5, -100.0), vec3(0.0, 9.0, -82.0)];
        let line = me.seek(&mut r, (throat, None), 0, 7.2, None).ok_or("esofago")?;
        me.lay(Duct::Gullet, mouth.into_iter().chain(line).collect(), 7.2, (None, Some(0)));
        // da un punto della gola la trachea sale a un polmone
        let near = 1 + (r.f() < 0.5) as usize;
        let fork = me.guts[0].line.iter().copied().filter(|p| p.z > -70.0 && p.z < -50.0).min_by(|a, b| (a.z + 60.0).abs().total_cmp(&(b.z + 60.0).abs())).ok_or("bivio")?;
        let line = me.seek(&mut r, (fork, None), near, 4.8, Some(0)).ok_or("trachea")?;
        me.lay(Duct::Windpipe, line, 4.8, (None, Some(near)));
        let far = 3 - near;
        let mut link = |kind, a: usize, b: usize, w: f32| -> Result<(), String> {
            let line = me.seek(&mut r, (me.halls[a].at, Some(a)), b, w, None).ok_or(format!("{:?} e {:?}", me.halls[a].organ, me.halls[b].organ))?;
            me.lay(kind, line, w, (Some(a), Some(b)));
            Ok(())
        };
        // al nucleo portano due strade, ognuna col suo giro
        link(Duct::Vein, near, core, 4.6)?;
        link(Duct::Bowel, 0, 4, 5.4)?;
        link(Duct::Bowel, 4, 5, 5.4)?;
        link(Duct::Vein, 3, 0, 5.0)?;
        link(Duct::Vein, 5, far, 4.8)?;
        link(Duct::Vein, far, core, 4.6)?;
        // una fistola in più dove capita: non cresce sempre
        let more = [(3, 5), (3, 4), (3, near)][(r.f() * 3.0) as usize % 3];
        if let Some(line) = me.seek(&mut r, (me.halls[more.0].at, Some(more.0)), more.1, 4.8, None) {
            me.lay(Duct::Vein, line, 4.8, (Some(more.0), Some(more.1)));
        }
        me.rip(&mut r).ok_or("squarcio")?;
        me.breathe(&mut r).ok_or("sfiati")?;
        me.furnish(&mut r);
        Ok(me)
    }
    fn lay(&mut self, kind: Duct, line: Vec<Vec3>, r: f32, ends: (Option<usize>, Option<usize>)) {
        let lo = line.iter().fold(Vec3::MAX, |a, p| a.min(*p)) - vec3(r, 2.0, r) - 11.0;
        let hi = line.iter().fold(Vec3::MIN, |a, p| a.max(*p)) + vec3(r, r * 1.5, r) + 11.0;
        self.guts.push(Gut { kind, line, r, ends, lo, hi });
    }
    /// Cerca una strada per una galleria larga `w`, da `from` alla sala `to`. `on` è la galleria da cui si stacca.
    fn seek(&self, rng: &mut Rng, from: (Vec3, Option<usize>), to: usize, w: f32, on: Option<usize>) -> Option<Vec<Vec3>> {
        let (start, goal) = (cell(from.0), cell(self.halls[to].at));
        let many = (SPAN.x * SPAN.y * SPAN.z) as usize;
        let index = |c: IVec3| (c.x + SPAN.x * (c.y + SPAN.y * c.z)) as usize;
        // dove può passare, senza contare da dove parte
        let mut free = under(w).to_vec();
        for (i, f) in free.iter_mut().enumerate().filter(|f| *f.1) {
            let i = i as i32;
            let c = IVec3::new(i % SPAN.x, i / SPAN.x % SPAN.y, i / SPAN.x / SPAN.y);
            let p = spot(c);
            let mid = p + Vec3::Y * w * 0.45;
            let begin = p.distance(from.0);
            let clear = self.halls.iter().enumerate().all(|(k, h)| {
                let own = Some(k) == from.1 || k == to;
                let level = (p.y - h.at.y).abs() < 0.1;
                own && level || h.egg(mid) > w + if own { 0.5 } else { 2.5 }
            });
            // lontano dalle altre gallerie, tranne dove si esce dalla stessa sala
            let apart = || {
                self.guts.iter().enumerate().all(|(k, g)| {
                    if mid.cmplt(g.lo).any() || mid.cmpgt(g.hi).any() {
                        return true;
                    }
                    let (_, f, _) = nearest(&g.line, mid);
                    let o = mid - (f + Vec3::Y * g.r * 0.45);
                    let room = o.length() - g.r - w;
                    let shared = [from.1, Some(to)].iter().flatten().any(|e| {
                        (g.ends.0 == Some(*e) || g.ends.1 == Some(*e)) && vec2(p.x - self.halls[*e].at.x, p.z - self.halls[*e].at.z).length() < self.halls[*e].r + 1.0
                    });
                    // chi si stacca da un'altra galleria resta al suo livello finché non ne è fuori
                    let side = vec2(p.x - f.x, p.z - f.z).length() > g.r + w * 0.4;
                    let fork = on == Some(k) && begin < 24.0 && (side || (p.y - f.y).abs() < 0.8);
                    shared || fork || room > 2.0
                })
            };
            *f = clear && apart();
        }
        for _ in 0..4 {
            let salt = (rng.f() * 1e6) as u32;
            let mut left = vec![(f32::MAX, usize::MAX); many];
            let mut edge = BinaryHeap::from([(Reverse(0u32), index(start))]);
            left[index(start)].0 = 0.0;
            while let Some((Reverse(d), i)) = edge.pop() {
                let d = d as f32 * 1e-3;
                if i == index(goal) {
                    break;
                }
                if d > left[i].0 + 2e-3 {
                    continue;
                }
                let k = i as i32;
                let c = IVec3::new(k % SPAN.x, k / SPAN.x % SPAN.y, k / SPAN.x / SPAN.y);
                for n in 0..27 {
                    let s = IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1);
                    if s.x == 0 && s.z == 0 {
                        continue;
                    }
                    let q = c + s;
                    if q.cmplt(IVec3::ZERO).any() || q.cmpge(SPAN).any() || !free[index(q)] {
                        continue;
                    }
                    let p = spot(q);
                    // il corpo non tira dritto: qui è molle, là è duro
                    let soft = 1.0 + 1.7 * (fuzz(p / 13.0, salt) + 0.6).max(0.0);
                    let t = d + vec3(s.x as f32 * WIDE, s.y as f32 * TALL, s.z as f32 * WIDE).length() * soft;
                    if t < left[index(q)].0 - 1e-3 {
                        left[index(q)] = (t, i);
                        edge.push((Reverse((t * 1e3) as u32), index(q)));
                    }
                }
            }
            if left[index(goal)].0 == f32::MAX {
                return None;
            }
            let mut line = vec![];
            let mut i = index(goal);
            while i != usize::MAX {
                let k = i as i32;
                line.push(spot(IVec3::new(k % SPAN.x, k / SPAN.x % SPAN.y, k / SPAN.x / SPAN.y)));
                i = left[i].1;
            }
            line.reverse();
            if from.1.is_none() {
                line[0] = from.0;
            }
            let line = soften(line);
            if !folds(&line, w) {
                return Some(line);
            }
        }
        None
    }
    /// Lo squarcio: una sala bassa si apre nel fianco.
    fn rip(&mut self, rng: &mut Rng) -> Option<()> {
        let first = (rng.f() * 3.0) as usize;
        for k in 0..3 {
            let hall = [5, 4, 3][(first + k) % 3];
            let h = self.halls[hall];
            let e = if h.at.x.abs() < 3.0 { if rng.f() < 0.5 { 1.0 } else { -1.0 } } else { h.at.x.signum() };
            for _ in 0..12 {
                let a = 0.55 * rng.s();
                let d = vec3(e * a.cos(), 0.0, a.sin());
                let from = h.at + d * (h.r - 2.0);
                let out = (0..60).map(|t| from + d * t as f32).find(|p| hide(*p + Vec3::Y * 2.0) > 0.0)?;
                let line = vec![from, from.lerp(out, 0.5), out + d * 5.0];
                // non tra le zampe
                let legs = HIPS.iter().any(|(p, _)| vec2(out.x - p.x * e, out.z - p.z).length() < 21.0);
                let hits = self.guts.iter().any(|g| line.iter().any(|p| nearest(&g.line, *p).0 < g.r + 6.5))
                    || self.halls.iter().enumerate().any(|(i, o)| i != hall && line.iter().any(|p| o.egg(*p + Vec3::Y * 2.0) < 7.0));
                if legs || hits {
                    continue;
                }
                self.gates[1] = out - d * 2.0;
                self.lay(Duct::Gash, line, 5.0, (Some(hall), None));
                return Some(());
            }
        }
        None
    }
    /// Gli sfiati: ogni polmone respira dalla schiena, tra una costola e l'altra.
    fn breathe(&mut self, rng: &mut Rng) -> Option<()> {
        for h in self.halls.iter().filter(|h| h.organ == Organ::Lung) {
            let e = h.at.x.signum();
            let a = h.at + vec3(-e * (2.0 + 3.0 * rng.f()), 5.0, 4.0 * rng.s());
            let gap = cage().0.iter().map(|r| r.z + 5.2 + r.lean * 20.0).min_by(|p, q| (p - a.z).abs().total_cmp(&(q - a.z).abs()))?;
            let b = vec3(a.x - e * 4.0, 66.0, gap);
            self.vents.push((a, b, 3.6 + 0.7 * rng.f()));
        }
        Some(())
    }
    /// Gole, colonne, uova: tutto dove non sbarra la strada.
    fn furnish(&mut self, rng: &mut Rng) {
        for (k, h) in self.halls.iter().enumerate() {
            // da dove si entra
            let mut busy: Vec<f32> = vec![];
            for g in &self.guts {
                for (end, line) in [(g.ends.0, &g.line), (g.ends.1, &g.line)] {
                    if end == Some(k) {
                        let edge = line.iter().min_by(|a, b| {
                            let far = |p: &Vec3| (vec2(p.x - h.at.x, p.z - h.at.z).length() - h.r).abs() + (p.y - h.at.y).abs();
                            far(a).total_cmp(&far(b))
                        });
                        let p = edge.unwrap();
                        busy.push((p.z - h.at.z).atan2(p.x - h.at.x));
                    }
                }
            }
            let sizes: &[f32] = match h.organ {
                Organ::Stomach => &[PLAIN, SMALL],
                Organ::Womb => &[GREAT, PLAIN, SMALL],
                Organ::Bowel => &[PLAIN, SMALL],
                Organ::Liver => &[SMALL],
                Organ::Lung => &[if rng.f() < 0.5 { PLAIN } else { SMALL }],
                Organ::Heart => &[],
            };
            let clear = |busy: &[f32], a: f32| busy.iter().map(|b| turned(a - b).abs()).fold(PI, f32::min);
            let pick = |busy: &mut Vec<f32>, rng: &mut Rng| {
                let all = (0..24).map(|_| rng.f() * TAU);
                let best = all.max_by(|a, b| clear(busy, *a).total_cmp(&clear(busy, *b))).unwrap();
                busy.push(best);
                best
            };
            for s in sizes {
                let a = pick(&mut busy, rng);
                self.brood.push((k, a, if h.r > 14.0 { 0.66 } else { 0.56 }, *s));
            }
            let posts = match h.organ {
                Organ::Stomach => 2,
                Organ::Womb | Organ::Bowel => 2,
                _ => 0,
            };
            for _ in 0..posts {
                let a = pick(&mut busy, rng);
                self.pillars.push((k, vec2(h.at.x, h.at.z) + Vec2::from_angle(a) * h.r * 0.58));
            }
            if h.organ == Organ::Womb {
                // le uova si ammucchiano contro le pareti
                for _ in 0..4 {
                    let a = pick(&mut busy, rng);
                    for i in 0..4 {
                        let t = a + 0.16 * (i as f32 - 1.5);
                        let far = h.r * (0.80 + 0.08 * rng.s());
                        let size = 1.3 + 1.0 * rng.f();
                        self.eggs.push((h.at + vec3(t.cos() * far, size * 0.5, t.sin() * far), size));
                    }
                }
            }
        }
    }

    /// Quanto è vicino al nucleo ciò che sta in `q`: 1 = ci sei. Le vene si infittiscono, chi guarda le pareti lo trova.
    fn pull(&self, q: Vec3) -> f32 {
        1.0 - ease(12.0, 62.0, q.distance(self.heart.0))
    }
    /// Tutto ciò che è vuoto: distanza dalle pareti senza contare il pavimento, distanza vera, che cosa spunta dalla
    /// parete e quanto manca a toccarlo.
    fn caves(&self, q: Vec3) -> (f32, f32, (u8, f32)) {
        let (mut wall, mut hole, mut trim) = (f32::MAX, f32::MAX, (mat::BONE, 9.0f32));
        let bump = 0.45 * fuzz(q / 3.1, 5) + 0.9 * fuzz(q / 8.0, 6);
        // le pareti non sono lisce: cordoni grossi che si intrecciano, grinze in mezzo, e le vene in rilievo
        let relief = 1.1 * web(q).powi(2) + 0.45 * (1.0 - fuzz(q / 2.0, 25).abs() * 4.0).max(0.0) - 0.45 + 0.7 * (1.0 - vein(q) / 0.5).max(0.0);
        let mut put = |w: f32, floor: f32, t: (u8, f32)| {
            let w = w + relief;
            // il pavimento taglia la stanza con uno spigolo tondo, così le pareti ci scendono dentro
            let h = -blend(-w, -(floor + 0.35 * bump - q.y), 1.6);
            if w < wall {
                trim = t;
            }
            wall = blend(wall, w, 2.0);
            hole = blend(hole, h, 1.2);
        };
        for h in &self.halls {
            let c = h.mid();
            let e = h.egg(q);
            if e > 12.0 {
                continue;
            }
            let o = vec2(q.x - c.x, q.z - c.z);
            let (a, round) = (o.x.atan2(o.y), o.length());
            // a spicchi: nervature che salgono lungo la parete e si chiudono in alto
            let slice = |n: f32| {
                let off = ((a * n / TAU + 0.35 * fuzz(q / 6.0, 8)).fract() + 1.5).fract() - 0.5;
                if round > 2.5 { off.abs() * TAU / n * round } else { 9.0 }
            };
            let (w, t) = match h.organ {
                // la gabbia toracica: si è sotto la schiena
                Organ::Lung => {
                    let s = (q * 1.05).sin();
                    (e + bump * 0.6 - 0.55 * (s.x * s.y * s.z).abs().sqrt(), (mat::BONE, slice(11.0)))
                }
                Organ::Heart => (e + bump, (mat::BONE, slice(10.0))),
                // pieghe grosse, di carne
                Organ::Stomach => {
                    let s = slice(18.0);
                    (e + bump + 0.9 * (1.0 - s / 1.6).max(0.0), (mat::SINEW, s + 0.55))
                }
                Organ::Liver => (e + 1.4 * bump + 1.1 * fuzz(q / 2.2, 9).abs(), (mat::BONE, 9.0)),
                Organ::Bowel => {
                    let s = (((q.y - c.y) / 3.4 + 0.3 * bump).fract() + 1.0).fract() - 0.5;
                    (e + bump * 0.7 + 0.8 * (1.0 - s.abs() * 3.4), (mat::BONE, 9.0))
                }
                Organ::Womb => (e + bump, (mat::BONE, slice(12.0))),
            };
            put(w, h.at.y, t);
        }
        for g in &self.guts {
            if q.cmplt(g.lo).any() || q.cmpgt(g.hi).any() {
                continue;
            }
            // il tratto più vicino visto dall'alto: il pavimento segue quello, senza gradini alle svolte
            let (_, f, long) = nearest(&g.line, q);
            let first = g.kind == Duct::Gullet;
            // la gola si allarga verso la bocca
            let r = if first { g.r + 4.5 * ((-q.z - 90.0) / 30.0).clamp(0.0, 1.0) } else { g.r };
            let o = q - f;
            let side = vec2(o.x, o.z).length() * if first { 0.85 } else { 1.0 };
            let ring = |n: f32| (((long / n).fract() - 0.5) * n).abs();
            let mut w = side.hypot((o.y - r * 0.45) * 1.05) - r + bump * 0.8;
            let t = match g.kind {
                Duct::Windpipe => (mat::BONE, ring(3.9)),
                Duct::Bowel => {
                    w += 0.9 * (1.0 - ring(6.0) / 1.5).max(0.0);
                    (mat::SINEW, ring(6.0) + 0.3)
                }
                Duct::Vein => (mat::VEIN, ring(7.5) + 0.25),
                _ => (mat::BONE, 9.0),
            };
            put(w, f.y, t);
        }
        for (a, b, r) in &self.vents {
            if q.distance_squared(a.lerp(*b, 0.5)) < 32.0 * 32.0 {
                put(cap(q, *a, *b, *r, r * 1.25) + bump * 0.7, -99.0, (mat::BONE, 9.0));
            }
        }
        (wall, hole, trim)
    }
    /// Le spine molli dell'esofago, che spingono tutto verso il fondo.
    fn papillae(&self, q: Vec3, mut out: (u8, f32)) -> (u8, f32) {
        let g = &self.guts[0];
        if q.cmplt(g.lo).any() || q.cmpgt(g.hi).any() || q.z < -96.0 {
            return out;
        }
        let (far, _, at) = nearest(&g.line, q);
        if far > g.r + 3.0 {
            return out;
        }
        let row = (at / 4.2).round();
        for k in [row - 1.0, row] {
            let (c, d) = along(&g.line, k * 4.2);
            if self.halls[0].egg(c + Vec3::Y * 3.0) < 2.0 || c.z < -94.0 || at > long(&g.line) - 8.0 && k * 4.2 > at {
                continue;
            }
            let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
            let o = q - c;
            let a = o.dot(side).atan2(o.y - g.r * 0.45);
            let n = 9.0;
            let i = (a / TAU * n + 0.5 * (k.rem_euclid(2.0))).round() - 0.5 * k.rem_euclid(2.0);
            let b = i * TAU / n;
            // a terra non ce ne sono: ci si deve camminare
            if b.cos() < -0.25 {
                continue;
            }
            let w = side * b.sin() + Vec3::Y * b.cos();
            let foot = c + Vec3::Y * g.r * 0.45 + w * (g.r + 0.5);
            let tall = 2.6 + 1.3 * hash3(IVec3::new(k as i32, i as i32, 5), 3);
            out = add(out, mat::SINEW, horn(q, foot, foot - w * tall * 0.7 + d * 0.8, foot - w * tall + d * 3.0, 0.95));
        }
        out
    }
    /// Le placche di osso duro: distanza. Quasi tutto il nucleo ci sta chiuso dentro.
    fn plates(&self, q: Vec3) -> f32 {
        let o = q - self.heart.0 + Vec3::Y;
        let mut d = f32::MAX;
        if o.length() < 34.0 {
            // spicchi che si accavallano, con fessure troppo strette per passarci
            let (r, a) = (o.length(), o.x.atan2(o.z));
            let tall = (o.y / r.max(0.1)).clamp(-1.0, 1.0).asin();
            let row = ((tall / 0.62).round()).clamp(-2.0, 2.0);
            let n = [7.0, 6.0, 1.0][row.abs() as usize];
            let u = ((a * n / TAU + row * 0.37).fract() + 1.5).fract() - 0.5;
            let edge = (0.5 - u.abs()) * TAU / n * r * tall.cos().max(0.15);
            let shell = (r - 17.6 - 0.9 * u).abs() - 1.7;
            d = shell.max(0.45 - if n > 1.0 { edge } else { 9.0 });
        }
        // il piastrone sotto il ventre, a file sfalsate
        let row = ((q.z - 8.0) / 15.0).round();
        let z = q.z - 8.0 - row * 15.0;
        if row.abs() <= 3.0 && q.x.abs() < 60.0 {
            for e in [-1.0f32, 1.0] {
                let wide = 14.5 - 1.4 * row.abs();
                let o = vec3(q.x - e * (wide - 0.4) - 1.4 * (row * 1.9).sin(), q.y - 8.0 - 0.35 * row * row, z);
                // si rialza verso il fianco
                let y = o.y - 0.0045 * q.x * q.x + 0.9;
                let b = vec2(o.x.abs() - wide + 0.7, o.z.abs() - 6.8);
                let flat = b.max(Vec2::ZERO).length() + b.max_element().min(0.0);
                d = d.min(flat.max(y.abs() - 1.5));
            }
        }
        d
    }
    /// Il corpo intero, già ingrandito.
    pub fn body(&self, p: Vec3) -> (u8, f32) {
        let q = p / SIZE;
        let smooth = hide(q);
        if smooth > 26.0 {
            return (mat::AIR, smooth * SIZE * 0.8);
        }
        let mut d = smooth;
        let mut m = mat::MUSCLE;
        if smooth.abs() < 9.0 {
            // i muscoli, uno per uno, tesi sulle ossa; verso il muso si spianano sotto il teschio
            let fold = 0.9 * fuzz(q / 11.0, 1) + 0.35 * fuzz(q / 4.3, 2);
            let calm = 1.0 - if q.y > 11.0 { ease(-90.0, -99.0, q.z) } else { ease(-101.0, -108.0, q.z) };
            let (kind, dressed) = brawn::trunk().dress(q, smooth);
            // bubboni, qua e là
            let boil = 3.4 * (fuzz(q / 5.2, 15) - 0.50).max(0.0);
            d += fold * (0.4 + 0.6 * calm) + (dressed - smooth) * calm - boil;
            // brandelli di fascia rimasti attaccati
            m = match kind {
                mat::MUSCLE | mat::MUSCLE_Z if fuzz(q / vec3(3.0, 3.0, 9.0), 4) > 0.58 + 0.25 * fuzz(q / 1.3, 5) => mat::SINEW,
                _ => kind,
            };
            for (a, b, r) in &self.vents {
                // le labbra degli sfiati
                let t = ((q - *a).dot(*b - *a) / a.distance_squared(*b)).clamp(0.0, 1.0);
                let ring = q.distance(a.lerp(*b, t)) - r * 1.2 - 1.4;
                d = blend(d, ring.hypot(smooth - 0.4) - 1.7, 1.6);
            }
        }
        let mut out = (m, d);
        if q.z < -66.0 {
            // le mascelle si staccano prima che ci crescano sopra le ossa
            out.1 = out.1.max(-gape(q));
        }
        if smooth < 22.0 {
            out = bones(q, smooth, d, out);
            if q.z < -60.0 {
                out = head(q, out);
            }
        }
        let hard = self.plates(q);
        // il vuoto dentro
        let (wall, hole, trim) = self.caves(q);
        out.1 = out.1.max(-hole);
        if hole.abs() < 5.0 && out.1 < 4.0 {
            // dentro la carne cambia colore, le vene corrono sulle pareti, e a terra ristagna il marcio
            if hole > -0.5 && hole < 3.5 && smooth < 0.5 {
                let near = self.pull(q);
                out.0 = if vein(q) < 0.16 + 0.75 * near * near {
                    mat::VEIN
                } else if wall < -1.2 {
                    if fuzz(q / 4.0, 23) > 0.25 { mat::MAW } else { mat::FILTH }
                } else if web(q) > 0.93 {
                    mat::SINEW
                } else if web(q) > 0.45 {
                    mat::MUSCLE
                } else if web(q) < 0.02 && fuzz(q / 3.0, 26) > 0.42 {
                    mat::MAW
                } else {
                    mat::FLESH
                };
            }
            // cartilagini e nervature
            if q.z > -92.0 {
                out = add(out, trim.0, trim.1.hypot(wall + 0.15) - 0.75);
            }
        } else if smooth < -3.0 && out.0 != mat::AIR && out.0 != mat::BONE && out.0 != mat::TAR {
            out.0 = mat::FLESH;
        }
        out = self.papillae(q, out);
        // la placca si scava insieme alle caverne, ma niente la copre
        let hard = hard.max(-hole - 0.4);
        if hard < 0.0 {
            out.0 = mat::PLATE;
        }
        out.1 = out.1.min(hard);
        for (k, c) in &self.pillars {
            let h = &self.halls[*k];
            if c.distance(vec2(q.x, q.z)) > 9.0 || q.y < h.at.y - 2.0 || q.y > h.at.y + h.high + 3.0 {
                continue;
            }
            let u = ((q.y - h.at.y) / h.high).clamp(0.0, 1.0);
            let sway = vec2((u * 4.0 + c.x).sin(), (u * 3.0 - c.y).cos()) * 1.1;
            let r = 1.15 + 2.2 * (u * 2.0 - 1.0).powi(4) + 0.25 * fuzz(q / 1.7, 30);
            let e = (vec2(q.x, q.z) - *c - sway).length() - r;
            if e < out.1 {
                out.0 = if fuzz(q / 2.0, 31) > 0.2 { mat::SINEW } else { mat::FLESH };
            }
            out.1 = blend(out.1, e, 1.4);
        }
        for (c, r) in &self.eggs {
            if q.distance_squared(*c) < 64.0 {
                out = add(out, mat::GLUE, egg(q, *c, vec3(*r, r * 1.25, *r)));
            }
        }
        // la lingua: la strada per entrare
        if q.z < -78.0 {
            let t = ((-q.z - 80.0) / 48.0).clamp(0.0, 1.0);
            let y = 8.2 - 11.6 * t;
            let o = vec2(q.x * 0.62, (q.y - y) * 1.3 + 0.10 * q.x * q.x * 0.35);
            let tongue = o.length() - (5.2 - 1.3 * t) + 0.35 * fuzz(q / 1.6, 32);
            let tongue = tongue.max(-126.0 - q.z).max(q.y - y - 1.6);
            out = add(out, mat::MAW, tongue * 0.6);
            out = strands(q, out);
            out = bite(q, out);
        }
        // il nucleo, appeso in mezzo alla sua stanza
        let (c, big) = self.heart;
        let o = q - c;
        if o.length() < 16.0 {
            let lobes = (0..5).map(|k| {
                let a = k as f32 * 2.4;
                (o - vec3(a.cos() * 1.9, 1.5 * (k as f32 * 1.7).sin(), a.sin() * 1.9)).length() - big * (0.62 + 0.10 * (k % 3) as f32)
            });
            let e = lobes.fold(o.length() - big * 0.8, |a, b| blend(a, b, 0.8));
            for k in 0..7 {
                let a = k as f32 * TAU / 7.0 + 0.3;
                let y = if k % 2 == 0 { 7.5 } else { -5.5 };
                let t = cap(q, c, c + vec3(a.cos() * 11.5, y, a.sin() * 11.5), 0.9, 1.3) + 0.2 * fuzz(q / 0.9, 33);
                out = add(out, if k % 3 == 0 { mat::SINEW } else { mat::VEIN }, t);
            }
            out = add(out, mat::HEART, e);
        }
        // sotto la pelle le distanze vere sono un po' più corte di queste
        (out.0, out.1 * SIZE * 0.9)
    }
    pub fn seed(&self) -> u32 {
        self.seed
    }
}
/// Il punto a `t` metri dall'inizio, e verso dove si va.
pub fn along(line: &[Vec3], t: f32) -> (Vec3, Vec3) {
    let mut left = t.max(0.0);
    for s in line.windows(2) {
        let l = s[0].distance(s[1]);
        if left <= l {
            return (s[0].lerp(s[1], left / l), (s[1] - s[0]) / l);
        }
        left -= l;
    }
    let n = line.len();
    (line[n - 1], (line[n - 1] - line[n - 2]).normalize())
}
/// Toglie gli spigoli della griglia: prima si dirada, poi si smussa due volte.
fn soften(line: Vec<Vec3>) -> Vec<Vec3> {
    let end = line.len() - 1;
    let mut l: Vec<Vec3> = line.iter().enumerate().filter(|(k, _)| k % 2 == 0 && *k + 1 != end || *k == end).map(|p| *p.1).collect();
    for _ in 0..2 {
        let mut next = vec![l[0]];
        for s in l.windows(2) {
            next.extend([s[0].lerp(s[1], 0.25), s[0].lerp(s[1], 0.75)]);
        }
        next.push(*l.last().unwrap());
        l = next;
    }
    // tratti di quattro unità bastano
    let mut out = vec![l[0]];
    for p in &l[1..l.len() - 1] {
        if p.distance(*out.last().unwrap()) > 3.4 {
            out.push(*p);
        }
    }
    out.push(*l.last().unwrap());
    out
}
/// La galleria passa troppo vicina a sé stessa, o si ripiega così stretta che in salita diventa un gradino?
fn folds(line: &[Vec3], w: f32) -> bool {
    let mut at = 0.0;
    let marks: Vec<(f32, Vec3)> = line.iter().enumerate().map(|(k, p)| {
        at += if k > 0 { p.distance(line[k - 1]) } else { 0.0 };
        (at, *p)
    }).collect();
    marks.iter().enumerate().any(|(i, a)| {
        marks[i + 1..].iter().any(|b| {
            let (long, o) = (b.0 - a.0, b.1 - a.1);
            let steep = long < 16.0 && o.y.abs() > 0.72 * vec2(o.x, o.z).length() + 0.3;
            steep || long > 9.0 && o.length() < (0.62 * long).min(2.0 * w + 2.5)
        })
    })
}

// ------------------------------------------------------------------------ zampe

/// Lunghezza di coscia e stinco, in metri.
pub const THIGH: f32 = 31.0;
pub const SHIN: f32 = 53.0;
/// La coscia: scende lungo -y dall'anca al ginocchio.
pub fn thigh(p: Vec3) -> (u8, f32) {
    let u = (-p.y / THIGH).clamp(0.0, 1.0);
    let r = brawn::thick(u);
    let flat = cap(p, Vec3::ZERO, Vec3::NEG_Y * THIGH, 0.0, 0.0) - r;
    let (m, d) = if flat.abs() < 8.0 { brawn::thigh().dress(p, flat) } else { (mat::MUSCLE, flat) };
    let mut out = (m, d + 0.5 * fuzz(p / 7.0, 41));
    let grain = worn(p, Vec3::Y);
    // la rotula, larga abbastanza da starci in piedi
    let side = vec3(p.x, p.y, p.z.abs());
    let knee = blend(egg(p, vec3(4.0, -THIGH + 1.0, 0.0), vec3(10.0, 9.0, 7.0)), egg(side, vec3(0.5, -THIGH, 5.6), vec3(10.0, 9.8, 5.8)), 1.6) + 0.5 * fuzz(p / 3.5, 44) + grain;
    out = add(out, mat::BONE, knee);
    // scudi d'osso sul davanti, uno sopra l'altro come tegole
    for k in 0..4 {
        let y = -5.0 - 6.2 * k as f32;
        let c = vec3(r * 0.86, y, 0.0);
        let e = egg(p, c, vec3(2.8, 4.3, 6.5 - 0.6 * k as f32)) + 0.4 * fuzz(p / 2.4, 45) + grain;
        out = add(out, mat::BONE, e);
    }
    (out.0, out.1 * 0.9)
}
/// Lo stinco: una lama d'osso fasciata di carne, con mensole per arrampicarsi, e il piede.
pub fn shin(p: Vec3) -> (u8, f32) {
    let u = (-p.y / SHIN).clamp(0.0, 1.0);
    let q = p - vec3(brawn::bow(u), 0.0, 0.0);
    let grain = worn(p, Vec3::Y);
    let blade = cap(q * vec3(0.72, 1.0, 1.0), Vec3::ZERO, Vec3::NEG_Y * SHIN, 7.5, 6.4) + 0.35 * fuzz(p / 2.6, 51) + grain;
    let flat = cap(q, Vec3::ZERO, Vec3::NEG_Y * SHIN, 0.0, 0.0) - brawn::lean(u);
    let (m, meat) = if flat.abs() < 8.0 { brawn::shin().dress(p, flat) } else { (mat::MUSCLE, flat) };
    // davanti la tibia affiora nuda tra il tibiale e il polpaccio
    let mut out = add((mat::BONE, blade), m, meat + 0.4 * fuzz(p / 6.0, 53));
    // il piede: largo, tozzo, con cinque dita aperte in avanti
    let sole = vec3(1.5, -SHIN + 1.5, 0.0);
    let foot = egg(p, sole, vec3(12.5, 7.5, 12.0)) + 0.7 * fuzz(p / 4.0, 54);
    let mut meat = foot;
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.55;
        let w = vec3(a.cos(), 0.0, a.sin());
        let long = if k == 2 { 13.0 } else { 11.5 };
        meat = blend(meat, cap(p, sole + w * 5.0, sole + w * long - Vec3::Y * 1.0, 4.8, 3.6), 1.2);
    }
    // sul dorso del piede le corde vanno ognuna al suo dito
    let fan = (p.z).atan2(p.x - 1.0 + 6.0);
    let cord = (fan / 0.40 * PI).cos().abs().sqrt();
    let top = ease(-SHIN + 1.0, -SHIN + 5.0, p.y);
    meat += (0.9 * (0.6 - cord) + 0.25 * (0.5 - (fan / 0.13 * PI).cos().abs())) * top;
    let was = out;
    out.1 = blend(out.1, meat, 3.0);
    if meat < was.1 {
        out.0 = if cord * top > 0.90 { mat::SINEW } else if cord < 0.35 || fuzz(p / 4.0, 55) > 0.5 { mat::FLESH } else { mat::MUSCLE };
    }
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.55;
        let w = vec3(a.cos(), 0.0, a.sin());
        let long = if k == 2 { 13.0 } else { 11.5 };
        let o = sole + w * long;
        out = add(out, mat::BONE, horn(p, o - w * 1.5 + Vec3::Y * 0.8, o + w * 4.6 + Vec3::Y * 1.0, o + w * 6.2 - Vec3::Y * 5.0, 2.7));
    }
    // una scala a chiocciola di speroni: da uno al prossimo si arriva con un salto e un battito d'ali
    for k in 0..15 {
        let a = k as f32 * 1.05;
        let y = -SHIN + 6.5 + 3.0 * k as f32;
        let w = vec3(a.cos(), 0.0, a.sin());
        let c = vec3(3.0 * ((-y / SHIN).clamp(0.0, 1.0) * PI).sin(), y, 0.0);
        let o = p - c;
        let l = o.dot(w);
        // sopra sono piatti
        let side = vec2(o.dot(w.cross(Vec3::Y)), (o.y + 0.5).min(0.0) * 1.2 + (o.y - 0.1).max(0.0) * 2.5).length();
        // larghi alla radice, spezzati in punta: osso cresciuto dove non doveva
        let tip = 13.6 + 1.2 * fuzz(p / 1.6, 56);
        let e = (side - 3.0 + 0.16 * (l - 5.0).max(0.0) + 0.4 * fuzz(p / 1.8, 57) + 0.6 * grain).max(l - tip).max(-l);
        out = add(out, mat::BONE, e * 0.75);
    }
    (out.0, out.1 * 0.85)
}
