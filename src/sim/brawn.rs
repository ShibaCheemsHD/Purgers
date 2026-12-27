//! I muscoli della Prima Bozza: fasci separati, tesi da un attacco all'altro sopra la pelle liscia di `anatomy.rs`.
//!
//! Ogni muscolo è una striscia che corre sulla superficie: gonfia in mezzo, sottile dove diventa tendine. Non sono forme
//! aggiunte ma rilievi della pelle, così niente può restare staccato, e dove due muscoli si toccano resta il solco.
use super::anatomy::{SHIN, THIGH, fuzz, hide};
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec3, vec3};
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Quanto la pelle sotto i muscoli sta più in dentro della forma liscia.
const UNDER: f32 = 0.35;
/// Ogni quanto si divide l'elenco lungo l'asse.
const BIN: f32 = 4.0;

struct Muscle {
    /// Il centro della striscia, sulla superficie, e il verso in fuori.
    line: Vec<(Vec3, Vec3)>,
    long: f32,
    /// Mezza larghezza, quanto si gonfia, quanti fasci si contano.
    r: f32,
    tall: f32,
    many: f32,
    mid: Vec3,
    reach: f32,
}
impl Muscle {
    fn new(line: Vec<(Vec3, Vec3)>, r: f32, tall: f32) -> Muscle {
        let long = line.windows(2).map(|s| s[0].0.distance(s[1].0)).sum();
        let mid = line.iter().map(|p| p.0).sum::<Vec3>() / line.len() as f32;
        let reach = line.iter().map(|p| p.0.distance(mid)).fold(0.0, f32::max) + r + 6.0;
        Muscle { line, long, r, tall, many: (r * 0.9).round().max(3.0), mid, reach }
    }
    /// Quanto sporge in `q`, che materia si vede, e quanto manca al bordo.
    fn at(&self, q: Vec3, smooth: f32) -> Option<(f32, u8)> {
        if q.distance_squared(self.mid) > self.reach * self.reach {
            return None;
        }
        let (mut best, mut long) = ((f32::MAX, Vec3::ZERO, Vec3::ZERO, Vec3::Y, 0.0), 0.0);
        for s in self.line.windows(2) {
            let d = s[1].0 - s[0].0;
            let l = d.length();
            let t = ((q - s[0].0).dot(d) / (l * l)).clamp(0.0, 1.0);
            let c = s[0].0 + d * t;
            let far = q.distance_squared(c);
            if far < best.0 {
                best = (far, c, d / l, s[0].1.lerp(s[1].1, t), (long + l * t) / self.long);
            }
            long += l;
        }
        let (far, c, dir, out, k) = best;
        // la distanza lungo la pelle, senza contare quanto si è sopra o sotto
        let flat = (far - smooth * smooth).max(0.0).sqrt();
        let belly = (k * PI).sin().max(0.0);
        let wide = self.r * (0.30 + 0.70 * belly.powf(0.7));
        let e = flat / wide;
        if e >= 1.0 {
            return None;
        }
        let e = e * (q - c).dot(dir.cross(out)).signum();
        let round = (1.0 - e * e).sqrt();
        // fasci pieni e solchi stretti, che ondeggiano appena
        let s = e.asin() * self.many * 0.62 + 0.55 * fuzz(q / 6.0, 81);
        let cord = (s * PI).sin().abs().sqrt();
        let fine = (s * 3.0 * PI + 1.0).sin().abs().sqrt();
        let swell = self.tall * (0.28 + 0.72 * belly.powf(0.8));
        let up = swell * round - (0.75 * (1.0 - cord) + 0.22 * (1.0 - fine)) * belly.sqrt();
        // i capi sono tendine, e il tendine risale tra un fascio e l'altro
        let end = (2.0 * k - 1.0).abs() + 0.10 * fuzz(q / 2.6, 82) - 0.16 * cord;
        let m = if end > 0.72 {
            mat::SINEW
        } else if dir.z.abs() > dir.y.abs() {
            mat::MUSCLE_Z
        } else {
            mat::MUSCLE
        };
        Some((up, m))
    }
}
/// Tutti i muscoli di un pezzo, divisi a fette lungo un asse.
pub struct Coat {
    all: Vec<Muscle>,
    bins: Vec<Vec<u16>>,
    axis: Vec3,
    from: f32,
}
impl Coat {
    fn new(all: Vec<Muscle>, axis: Vec3) -> Coat {
        let span = |m: &Muscle| (m.mid.dot(axis) - m.reach, m.mid.dot(axis) + m.reach);
        let from = all.iter().map(|m| span(m).0).fold(f32::MAX, f32::min);
        let to = all.iter().map(|m| span(m).1).fold(f32::MIN, f32::max);
        let mut bins = vec![vec![]; ((to - from) / BIN) as usize + 1];
        for (i, m) in all.iter().enumerate() {
            let (a, b) = span(m);
            for k in ((a - from) / BIN) as usize..=((b - from) / BIN) as usize {
                bins[k].push(i as u16);
            }
        }
        Coat { all, bins, axis, from }
    }
    /// Dalla forma liscia a quella coi muscoli: materia e distanza.
    pub fn dress(&self, q: Vec3, smooth: f32) -> (u8, f32) {
        let k = ((q.dot(self.axis) - self.from) / BIN).floor();
        let none: &[u16] = &[];
        let near = if k < 0.0 { none } else { self.bins.get(k as usize).map_or(none, |b| b) };
        // sotto c'è la fascia: una pellicola di tendine tesa sulle ossa, che fa grinze
        let film = -UNDER + 0.25 * fuzz(q / 2.2, 83) + 0.45 * (fuzz(q / 4.6, 84).abs() * 7.0).min(1.0);
        let bare = if fuzz(q / 5.4, 85) > 0.12 { mat::FLESH } else { mat::SINEW };
        let (mut top, mut next, mut m) = (film, f32::MIN, bare);
        for i in near {
            let Some((up, kind)) = self.all[*i as usize].at(q, smooth) else { continue };
            if up > top {
                (next, top, m) = (top, up, kind);
            } else {
                next = next.max(up);
            }
        }
        // dove due muscoli si toccano il solco è scavato, scuro e bagnato
        let seam = (1.0 - (top - next) / 1.2).clamp(0.0, 1.0);
        if seam > 0.40 {
            m = mat::FLESH;
        }
        (m, smooth - top + 1.0 * seam)
    }
}

/// L'asse attorno a cui si contano gli angoli: il torace, il collo che scende, la coda che gira.
fn axle(z: f32) -> Vec3 {
    if z < -30.0 {
        return vec3(0.0, 17.0 + 4.0 * ((-30.0 - z) / 25.0).min(1.0), z);
    }
    let marks = [(62.0, 0.0, 17.0), (104.0, 7.0, 11.0), (142.0, 19.0, -1.0), (170.0, 33.0, -6.0)];
    if z < marks[0].0 {
        return vec3(0.0, 17.0, z);
    }
    let k = (0..2).find(|k| z < marks[k + 1].0).unwrap_or(2);
    let (a, b) = (marks[k], marks[k + 1]);
    let t = ((z - a.0) / (b.0 - a.0)).min(1.0);
    vec3(a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, z)
}
/// Il punto della pelle a quella quota lungo il corpo e a quell'angolo dal dorso, col verso in fuori.
fn on(z: f32, a: f32, e: f32) -> (Vec3, Vec3) {
    let dir = vec3(a.sin() * e, a.cos(), 0.0);
    let mut t = 62.0;
    while t > 2.0 && hide(axle(z) + dir * t) > 0.0 {
        t -= if hide(axle(z) + dir * t) > 3.0 { 1.0 } else { 0.1 };
    }
    let p = axle(z) + dir * t;
    let g = |d: Vec3| hide(p + d) - hide(p - d);
    (p, vec3(g(Vec3::X * 0.5), g(Vec3::Y * 0.5), g(Vec3::Z * 0.5)).normalize_or(dir))
}
/// Una spezzata in tanti punti, morbida ai nodi.
fn smooth(marks: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let n = marks.len() - 1;
    let many = 4 * n + 2;
    (0..=many).map(|i| {
        let t = i as f32 / many as f32 * n as f32;
        let k = (t as usize).min(n - 1);
        let f = t - k as f32;
        let get = |j: i32| marks[j.clamp(0, n as i32) as usize];
        let (a, b, c, d) = (get(k as i32 - 1), get(k as i32), get(k as i32 + 1), get(k as i32 + 2));
        let mix = |a: f32, b: f32, c: f32, d: f32| b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
        (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
    }).collect()
}

/// Il tronco, il collo e la coda. Ogni punto: dove lungo il corpo, e quanto giù dal dorso (0 in cima, 1,6 sul fianco).
pub fn trunk() -> &'static Coat {
    static DONE: OnceLock<Coat> = OnceLock::new();
    DONE.get_or_init(|| {
        let mut all: Vec<(Vec<(f32, f32)>, f32, f32)> = vec![
            // collo: gli splenii in alto, i due capi che girano la testa, gli scaleni, i nastri sotto la gola
            (vec![(-46.0, 0.16), (-66.0, 0.16), (-86.0, 0.16)], 3.4, 1.7),
            (vec![(-40.0, 0.62), (-62.0, 0.58), (-87.0, 0.52)], 5.6, 2.5),
            (vec![(-42.0, 1.42), (-62.0, 1.15), (-88.0, 0.92)], 4.8, 2.8),
            (vec![(-44.0, 1.95), (-62.0, 1.62), (-86.0, 1.38)], 4.6, 2.5),
            (vec![(-44.0, 2.45), (-62.0, 2.15), (-83.0, 1.90)], 4.2, 2.0),
            (vec![(-46.0, 2.90), (-64.0, 2.80), (-84.0, 2.70)], 4.0, 1.8),
            // il massetere, che chiude le mascelle
            (vec![(-93.0, 1.12), (-91.0, 1.60), (-84.0, 2.15)], 6.6, 2.8),
            (vec![(-82.0, 1.02), (-83.0, 1.55), (-78.0, 2.10)], 5.4, 2.2),
            // e i due nastri che tengono su la mandibola
            (vec![(-72.0, 2.15), (-88.0, 2.12), (-107.0, 2.10)], 5.2, 1.8),
            (vec![(-72.0, 2.62), (-88.0, 2.55), (-108.0, 2.45)], 5.2, 1.7),
            // la fossa tra collo e spalla, e quella tra coscia e fianco
            (vec![(-54.0, 0.90), (-47.0, 1.22), (-42.0, 1.62)], 4.6, 2.2),
            (vec![(24.0, 1.55), (33.0, 1.85), (44.0, 2.20)], 6.0, 2.2),
            (vec![(20.0, 1.95), (31.0, 2.20), (44.0, 2.50)], 5.4, 1.9),
            (vec![(64.0, 1.95), (55.0, 2.10), (45.0, 2.30)], 5.6, 2.2),
            // lunghi del dorso, che dal bacino corrono sulla coda: bassi, ci si cammina
            (vec![(52.0, 0.30), (84.0, 0.36), (124.0, 0.40)], 5.0, 1.1),
            (vec![(58.0, 0.02), (92.0, 0.02), (138.0, 0.02)], 3.4, 0.8),
            // trapezio, in tre fasci verso la scapola
            (vec![(-46.0, 0.14), (-40.0, 0.55), (-34.0, 0.96)], 5.4, 2.0),
            (vec![(-20.0, 0.12), (-26.0, 0.52), (-31.0, 0.94)], 6.0, 2.2),
            (vec![(4.0, 0.12), (-10.0, 0.52), (-27.0, 0.92)], 5.6, 1.9),
            // deltoide: tre capi che coprono la spalla
            (vec![(-39.0, 0.86), (-46.0, 1.22), (-43.0, 1.72)], 5.6, 3.0),
            (vec![(-32.0, 0.82), (-33.0, 1.22), (-34.0, 1.78)], 6.4, 3.4),
            (vec![(-23.0, 0.86), (-20.0, 1.24), (-26.0, 1.72)], 5.6, 3.0),
            // gran dorsale, a ventaglio sotto le costole
            (vec![(12.0, 0.40), (-2.0, 1.00), (-18.0, 1.55)], 7.0, 2.0),
            (vec![(28.0, 0.45), (8.0, 1.12), (-15.0, 1.72)], 7.4, 2.2),
            (vec![(44.0, 0.55), (18.0, 1.28), (-11.0, 1.88)], 6.8, 2.2),
            // pettorali
            (vec![(-46.0, 2.75), (-42.0, 2.25), (-37.0, 1.82)], 6.0, 2.4),
            (vec![(-31.0, 2.85), (-31.0, 2.35), (-33.0, 1.88)], 6.4, 2.6),
            (vec![(-15.0, 2.85), (-21.0, 2.40), (-28.0, 1.92)], 6.0, 2.3),
            // glutei
            (vec![(33.0, 0.30), (37.0, 0.80), (41.0, 1.50)], 6.6, 2.8),
            (vec![(50.0, 0.22), (48.0, 0.78), (45.0, 1.50)], 7.0, 3.2),
            (vec![(68.0, 0.42), (60.0, 0.92), (50.0, 1.55)], 6.2, 2.9),
            // il grosso motore della coda, che tira indietro la coscia
            (vec![(114.0, 1.55), (86.0, 1.55), (62.0, 1.62), (49.0, 1.75)], 7.4, 3.0),
            (vec![(108.0, 2.35), (82.0, 2.35), (56.0, 2.25)], 5.8, 2.2),
        ];
        // le dita del dentato, aggrappate alle costole
        for k in 0..5 {
            let z = -12.0 + 8.4 * k as f32;
            all.push((vec![(z, 1.50), (z - 3.0, 1.78), (z - 7.0, 2.12)], 3.7, 2.0));
        }
        // obliqui, a fasce che scendono verso l'anca
        for k in 0..6 {
            let z = -8.0 + 8.6 * k as f32;
            all.push((vec![(z, 1.88), (z + 7.0, 2.22), (z + 16.0, 2.60)], 4.4, 1.7));
        }
        // il retto, a mattoni
        for k in 0..5 {
            let z = -14.0 + 13.0 * k as f32;
            all.push((vec![(z, 2.93), (z + 12.6, 2.93)], 6.4, 1.6));
        }
        // sulla coda i muscoli sono spine di pesce, sempre più piccole. In cima resta la strada
        for k in 0..10 {
            let (z, s) = (66.0 + 7.6 * k as f32, 1.0 - 0.062 * k as f32);
            all.push((vec![(z, 0.62), (z + 4.0 * s, 0.98), (z + 9.0 * s, 1.40)], 3.9 * s, 1.5 * s));
            if k > 5 {
                all.push((vec![(z, 1.75), (z + 4.0 * s, 2.15), (z + 9.0 * s, 2.60)], 3.9 * s, 1.4 * s));
            }
        }
        let made = all.iter().enumerate().flat_map(|(i, (line, r, tall))| {
            [-1.0f32, 1.0].map(|e| {
                // i due lati non sono mai uguali
                let h = |s| hash3(IVec3::new(i as i32, e as i32, 7), s) - 0.5;
                let line: Vec<_> = line.iter().map(|(z, a)| (z + 1.6 * h(1), a + 0.05 * h(2))).collect();
                Muscle::new(smooth(&line).into_iter().map(|(z, a)| on(z, a, e)).collect(), r * (1.0 + 0.16 * h(3)), tall * (1.25 + 0.3 * h(4)))
            })
        });
        Coat::new(made.collect(), Vec3::Z)
    })
}
/// Muscoli lungo una zampa: `at` dice dov'è la pelle a una certa altezza e a un certo angolo dal davanti.
fn limb(list: &[(&[(f32, f32)], f32, f32)], at: impl Fn(f32, f32) -> Vec3) -> Coat {
    let made = list.iter().map(|(line, r, tall)| {
        let line = smooth(line).into_iter().map(|(y, a)| (at(y, a), vec3(a.cos(), 0.0, a.sin())));
        Muscle::new(line.collect(), *r, *tall)
    });
    Coat::new(made.collect(), Vec3::Y)
}
/// La coscia liscia: raggio a quell'altezza.
pub fn thick(u: f32) -> f32 {
    12.6 - 4.2 * u + 2.0 * (u * PI).sin()
}
/// La coscia: quadricipite davanti, bicipite e semitendinoso dietro, adduttori in mezzo.
pub fn thigh() -> &'static Coat {
    static DONE: OnceLock<Coat> = OnceLock::new();
    DONE.get_or_init(|| {
        let l = |t: f32| -THIGH * t;
        let list: [(&[(f32, f32)], f32, f32); 9] = [
            (&[(l(-0.10), 0.0), (l(0.45), 0.0), (l(0.98), 0.0)], 5.6, 3.0),
            (&[(l(-0.02), 0.85), (l(0.50), 0.80), (l(1.00), 0.35)], 6.0, 3.6),
            (&[(l(0.05), -0.85), (l(0.55), -0.82), (l(1.00), -0.35)], 6.0, 3.4),
            (&[(l(-0.12), 1.60), (l(0.42), 1.62), (l(1.02), 1.40)], 5.2, 2.8),
            (&[(l(-0.12), -1.60), (l(0.42), -1.62), (l(1.02), -1.40)], 5.2, 2.8),
            (&[(l(-0.15), 2.35), (l(0.45), 2.30), (l(1.05), 2.05)], 5.6, 3.4),
            (&[(l(-0.15), -2.35), (l(0.45), -2.30), (l(1.05), -2.05)], 5.4, 3.2),
            (&[(l(-0.15), PI), (l(0.40), PI), (l(0.95), PI)], 5.2, 2.8),
            (&[(l(-0.30), 0.45), (l(0.05), 0.42), (l(0.40), 0.40)], 5.0, 2.6),
        ];
        limb(&list, |y, a| {
            let u = (-y / THIGH).clamp(0.0, 1.0);
            let r = thick(u);
            // sopra l'anca la capsula si chiude a palla
            let r = if y > 0.0 { (r * r - y * y).max(1.0).sqrt() } else { r };
            vec3(a.cos() * r, y, a.sin() * r)
        })
    })
}
/// Lo stinco liscio sotto i muscoli.
pub fn lean(u: f32) -> f32 {
    8.6 - 2.4 * u
}
/// Dove passa l'osso dello stinco, che è un po' arcuato.
pub fn bow(u: f32) -> f32 {
    3.0 * (u * PI).sin()
}
/// Il polpaccio dietro coi suoi due capi, il tibiale davanti, e i lunghi che diventano corde fino alle dita.
pub fn shin() -> &'static Coat {
    static DONE: OnceLock<Coat> = OnceLock::new();
    DONE.get_or_init(|| {
        let l = |t: f32| -SHIN * t;
        let list: [(&[(f32, f32)], f32, f32); 9] = [
            (&[(l(-0.06), 2.60), (l(0.24), 2.55), (l(0.62), 2.95)], 5.4, 4.0),
            (&[(l(-0.06), -2.60), (l(0.28), -2.55), (l(0.66), -2.95)], 5.4, 3.8),
            (&[(l(0.02), 0.55), (l(0.32), 0.55), (l(0.80), 0.20)], 4.6, 2.8),
            (&[(l(0.02), 1.25), (l(0.36), 1.25), (l(0.86), 0.90)], 4.2, 2.6),
            (&[(l(0.02), -0.80), (l(0.34), -0.80), (l(0.84), -0.60)], 4.4, 2.6),
            (&[(l(0.04), -1.60), (l(0.40), -1.62), (l(0.88), -1.50)], 4.4, 2.6),
            (&[(l(0.04), 1.90), (l(0.42), 1.92), (l(0.90), 1.70)], 4.2, 2.4),
            // il tendine d'Achille e le corde del collo del piede
            (&[(l(0.50), PI), (l(0.75), PI), (l(1.00), PI)], 2.8, 2.6),
            (&[(l(0.62), 0.0), (l(0.82), 0.0), (l(1.00), 0.0)], 2.4, 1.6),
        ];
        limb(&list, |y, a| {
            let u = (-y / SHIN).clamp(0.0, 1.0);
            let r = lean(u);
            vec3(a.cos() * r + bow(u), y, a.sin() * r)
        })
    })
}
/// Un osso vecchio da vicino: striato nel verso `along`, butterato, con crepe lunghe.
pub fn worn(q: Vec3, along: Vec3) -> f32 {
    let s = q - along * q.dot(along) * 0.86;
    let crack = (1.0 - fuzz(s / 2.1, 91).abs() * 9.0).max(0.0);
    let pit = (fuzz(q / 0.95, 92) - 0.42).max(0.0);
    0.16 * fuzz(s / 0.8, 93) + 0.55 * crack + 0.9 * pit
}
