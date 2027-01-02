//! Quanto peso passa da un pezzo all'altro di una struttura, e dove è troppo.
//!
//! La struttura diventa un traliccio: blocchi di circa mezzo metro, uniti dove i cubetti si toccano. Ogni unione tira, preme, scorre e si
//! piega come farebbe una sezione di muro con quella forma, e si cerca l'equilibrio di tutto col suo peso (è il conto che fanno i
//! programmi per ingegneri, a maglie grosse). Un solaio appeso a un mattone solo scarica tutto lì: quel mattone cede, e si rifà il conto
//! con ciò che resta. Gira in un altro processore, vedi `stand.rs`.
use super::matter::{self, Break};
use super::prop::Prop;
use super::voxel::{Grid, mat};
use bevy::math::{DVec3, IVec3, Vec3, dvec3};

/// Lato dei blocchi, in metri.
const BLOCK: f32 = 0.65;
/// Quanto scorre una sezione rispetto a quanto si accorcia, a parità di peso.
const SHEAR: f64 = 0.4;
/// Di quanto cresce con la radice dei metri cubi.
const WIDE: f32 = 0.044;
/// In quante zone si divide la struttura per il conto a grandi linee, al massimo.
const ZONES: usize = 30;
const NONE: u32 = u32::MAX;
const GONE: u32 = u32::MAX - 1;
pub type Two = [DVec3; 2];
const ZERO: Two = [DVec3::ZERO; 2];

/// Un blocco: i suoi chili e dove stanno.
struct Node {
    mass: f64,
    mid: DVec3,
}
/// Una sezione fra due blocchi, o fra un blocco e la terra (`a` = `NONE`).
pub struct Bond {
    a: u32,
    b: u32,
    /// Verso da `a` a `b`: 0, 1, 2 per x, y, z.
    axis: usize,
    /// Cubetti dalla parte di `b`, o piantati.
    pub cells: Vec<u32>,
    area: f64,
    at: DVec3,
    /// Bracci dal centro dei due blocchi.
    arm: [DVec3; 2],
    push: DVec3,
    turn: DVec3,
    /// Quanto cresce lo sforzo sul bordo per ogni chilo per metro di momento attorno ai tre assi.
    edge: DVec3,
    /// Chili che regge in tutto: premuta, tirata, di taglio.
    hold: [f64; 3],
    /// Quanto è rimasto della sua rigidezza, a premere e a piegarsi.
    give: [f64; 2],
    pub broken: bool,
    /// Sforzi dell'ultimo conto, in kg al metro quadro: premuta, tirata, di taglio, e verso dove si piega.
    pub now: [f64; 3],
}
pub struct Truss {
    nodes: Vec<Node>,
    /// Il blocco di ogni cubetto.
    label: Vec<u32>,
    /// Il primo cubetto di ogni blocco: il suo nome da un conto all'altro.
    spot: Vec<usize>,
    pub bonds: Vec<Bond>,
    /// Lo spostamento dell'ultimo conto: il prossimo parte da qui.
    at: Vec<[DVec3; 2]>,
    /// Peso di ogni blocco, e ciò che gli preme addosso.
    load: Vec<Two>,
    pub rounds: usize,
}

/// Cosa cede sotto il peso.
#[derive(Default)]
pub struct Fall {
    /// Cubetti che perdono l'appoggio.
    pub cells: Vec<usize>,
    /// Cubetti schiacciati, lì dove ha ceduto.
    pub crushed: Vec<usize>,
    pub lean: Vec3,
    /// Quanto è carica l'unione messa peggio, prima che ceda qualcosa: 1 è il limite.
    pub load: f32,
    /// Il conto non è finito: ciò che resta va riguardato.
    pub more: bool,
}
/// Cedimenti uno dopo l'altro in un conto solo.
const ROUNDS: usize = 30;
/// Attrito fra muro e muro.
const RUB: f64 = 0.5;
/// Quanto deve restare di un'unione crepata perché tenga ancora qualcosa.
const SPENT: f64 = 0.08;
/// Entro quanto dal limite ci si accontenta.
const NEAR: f64 = 1.1;

/// Regge qualcosa? Le foglie no, e la sabbia scorre.
fn bears(m: u8) -> bool {
    matter::firm(m) && m != mat::EARTH
}

impl Truss {
    /// `skip`: i cubetti che cadono comunque, e non pesano più su niente.
    pub fn new(p: &Prop, skip: &[usize]) -> Truss {
        let g = &p.body.grid;
        // quanti blocchi di muro: un edificio grande si guarda a maglie più larghe, se no il conto non finisce in tempo
        let bulk = g.count as f32 * g.size.powi(3);
        let side = BLOCK.max(bulk.sqrt() * WIDE);
        let side = ((side / g.size).round() as i32).max(1);
        let step = [1usize, g.dims.x as usize, (g.dims.x * g.dims.y) as usize];
        let kinds: Vec<matter::Matter> = (0..=255u8).map(matter::of).collect();
        let hold: Vec<[f64; 3]> = (0..=255u8).map(|m| strength(m).map(|v| v * p.firm as f64)).collect();
        let of = |i: usize| &kinds[g.cells[i] as usize];
        let mut label = vec![NONE; g.cells.len()];
        skip.iter().for_each(|&i| label[i] = GONE);
        let (mut nodes, mut spot): (Vec<Node>, Vec<usize>) = (vec![], vec![]);
        let mut pile = vec![];
        for s in 0..g.cells.len() {
            if label[s] != NONE || !bears(g.cells[s]) {
                continue;
            }
            let id = nodes.len() as u32;
            spot.push(s);
            let block = g.cell_of(s) / side;
            let (lo, hi) = (block * side, ((block + 1) * side).min(g.dims));
            label[s] = id;
            pile.push((s, g.cell_of(s)));
            let (mut mass, mut mid) = (0.0, DVec3::ZERO);
            while let Some((i, c)) = pile.pop() {
                let m = of(i).density as f64;
                (mass, mid) = (mass + m, mid + g.center(c).as_dvec3() * m);
                for (k, d) in step.iter().enumerate() {
                    if c[k] + 1 < hi[k] && label[i + d] == NONE && bears(g.cells[i + d]) {
                        label[i + d] = id;
                        pile.push((i + d, c + IVec3::AXES[k]));
                    }
                    if c[k] > lo[k] && label[i - d] == NONE && bears(g.cells[i - d]) {
                        label[i - d] = id;
                        pile.push((i - d, c - IVec3::AXES[k]));
                    }
                }
            }
            nodes.push(Node { mass: mass * (g.size as f64).powi(3), mid: mid / mass });
        }
        // le facce fra un blocco e l'altro, raccolte per coppia
        let mut bonds: Vec<(Bond, [DVec3; 3], DVec3, DVec3)> = vec![];
        let mut near: Vec<Vec<u32>> = vec![vec![]; nodes.len()];
        let mut face = |a: u32, b: u32, axis: usize, p: DVec3, i: usize, hold: [f64; 3]| {
            let k = near[b as usize].iter().copied().find(|&k| bonds[k as usize].0.a == a);
            let k = k.unwrap_or_else(|| {
                let bond = Bond { a, b, axis, cells: vec![], area: 0.0, at: DVec3::ZERO, arm: [DVec3::ZERO; 2], push: DVec3::ZERO, turn: DVec3::ZERO, edge: DVec3::ZERO, hold: [0.0; 3], give: [1.0; 2], broken: false, now: [0.0; 3] };
                bonds.push((bond, [DVec3::ZERO; 3], DVec3::MAX, DVec3::MIN));
                near[b as usize].push(bonds.len() as u32 - 1);
                bonds.len() as u32 - 1
            });
            let (bond, sum, lo, hi) = &mut bonds[k as usize];
            bond.cells.push(i as u32);
            (sum[0], sum[1]) = (sum[0] + p, sum[1] + p * p);
            (*lo, *hi) = (lo.min(p), hi.max(p));
            (0..3).for_each(|k| bond.hold[k] += hold[k]);
        };
        let sound = |i: usize| {
            let w = 1.0 - 0.7 * g.wear[i].min(1.0) as f64;
            let [c, t, s] = hold[g.cells[i] as usize];
            [c * w, t * w, s * w]
        };
        let size = g.size as f64;
        for i in 0..g.cells.len() {
            let a = label[i];
            if a >= GONE {
                continue;
            }
            let c = g.cell_of(i);
            for k in 0..3 {
                if c[k] + 1 < g.dims[k] && label[i + step[k]] < GONE && label[i + step[k]] != a {
                    let j = i + step[k];
                    let (p, q) = (sound(i), sound(j));
                    let at = g.center(c).as_dvec3() + DVec3::AXES[k] * size * 0.5;
                    face(a, label[j], k, at, j, [p[0].min(q[0]), p[1].min(q[1]), p[2].min(q[2])]);
                }
            }
        }
        // un pezzo caduto può posare anche coricato: il giù è quello del mondo
        let down = (p.body.pose.rotation.inverse() * bevy::math::Vec3::NEG_Y).as_dvec3();
        let under = (0..3).max_by(|a, b| down[*a].abs().total_cmp(&down[*b].abs())).unwrap();
        let sole = DVec3::AXES[under] * down[under].signum();
        for i in p.feet() {
            if label[i] < GONE {
                face(NONE, label[i], under, g.center(g.cell_of(i)).as_dvec3() + sole * size * 0.5, i, sound(i));
            }
        }
        let bonds = bonds.into_iter().map(|(mut b, sum, lo, hi)| {
            let (n, one) = (b.cells.len() as f64, size * size);
            b.at = sum[0] / n;
            b.area = n * one;
            // momenti della sezione: quanto è lontano dal centro ciò che la tiene insieme
            let wide = (sum[1] - b.at * b.at * n).max(DVec3::ZERO) * one + DVec3::splat(b.area * one / 12.0);
            let (u, v) = ((b.axis + 1) % 3, (b.axis + 2) % 3);
            let reach = (hi - b.at).max(b.at - lo) + size * 0.5;
            let long = match b.a {
                NONE => size * side as f64 * 0.5,
                a => (nodes[b.b as usize].mid - nodes[a as usize].mid)[b.axis].abs().max(size),
            };
            (b.push, b.turn) = (DVec3::splat(SHEAR * b.area / long), DVec3::ZERO);
            b.push[b.axis] = b.area / long;
            // girare attorno a u allontana lungo v
            (b.turn[u], b.turn[v], b.turn[b.axis]) = (wide[v] / long, wide[u] / long, SHEAR * (wide[u] + wide[v]) / long);
            (b.edge[u], b.edge[v]) = (reach[v] / wide[v], reach[u] / wide[u]);
            b.hold.iter_mut().for_each(|h| *h /= n);
            b.arm = [b.a, b.b].map(|e| if e == NONE { DVec3::ZERO } else { b.at - nodes[e as usize].mid });
            b
        });
        let bonds: Vec<Bond> = bonds.collect();
        // si riparte da dove era arrivato il conto di prima: cambia poco, e ci mette meno giri
        let was = p.memo.lock().unwrap();
        let at = spot.iter().map(|k| was.get(k).copied().unwrap_or(ZERO)).collect();
        drop(was);
        let mut load: Vec<Two> = nodes.iter().map(|n| [down * n.mass, DVec3::ZERO]).collect();
        for &(p, push) in p.press.spots.values() {
            // il punto sta sulla pelle del muro: il blocco è quello appena dentro, o il più vicino se lì è già caduto
            let d = push.normalize_or(-bevy::math::Vec3::Y) * g.size * 0.7;
            let cell = |k: i32| g.idx(((p + d * k as f32 - g.origin) / g.size).floor().as_ivec3()).map(|i| label[i]).filter(|l| *l < GONE);
            let (p, push) = (p.as_dvec3(), push.as_dvec3());
            let near = || (0..nodes.len()).map(|n| (nodes[n].mid.distance(p), n as u32)).filter(|n| n.0 < 1.5).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
            if let Some(n) = (-1..5).find_map(cell).or_else(near) {
                let l = &mut load[n as usize];
                *l = [l[0] + push, l[1] + (p - nodes[n as usize].mid).cross(push)];
            }
        }
        Truss { label, spot, at, load, nodes, bonds, rounds: 0 }
    }

    /// Quante volte ciò che regge è caricata un'unione: da 1 in su cede.
    pub fn strain(&self, k: usize) -> f64 {
        let b = &self.bonds[k];
        let press = ((b.now[0] - b.now[1]) * 0.5).max(0.0);
        (b.now[0] / b.hold[0]).max(b.now[1] / b.hold[1]).max(b.now[2] / (b.hold[2] + RUB * press))
    }

    /// Chi arriva a terra attraverso unioni ancora buone.
    fn held(&self) -> Vec<bool> {
        let mut near: Vec<Vec<u32>> = vec![vec![]; self.nodes.len()];
        let mut up = vec![false; self.nodes.len()];
        let mut pile = vec![];
        for b in self.bonds.iter().filter(|b| !b.broken) {
            if b.a == NONE {
                if !std::mem::replace(&mut up[b.b as usize], true) {
                    pile.push(b.b);
                }
            } else {
                near[b.a as usize].push(b.b);
                near[b.b as usize].push(b.a);
            }
        }
        while let Some(i) = pile.pop() {
            for &j in &near[i as usize] {
                if !std::mem::replace(&mut up[j as usize], true) {
                    pile.push(j);
                }
            }
        }
        up
    }

    /// Un'unione troppo carica non sparisce di colpo: si crepa, gira di più e tiene di meno, e il peso passa a chi ha attorno. Se
    /// nessuno lo prende cede del tutto.
    fn yields(&mut self, k: usize, hurry: bool) {
        let b = &mut self.bonds[k];
        let [_, _, slide] = b.now;
        let [c, t, s] = b.hold;
        let (press, bent) = ((b.now[0] - b.now[1]) * 0.5, (b.now[0] + b.now[1]) * 0.5);
        // dopo qualche giro senza pace si cede più in fretta: di solito sta venendo giù tutto, e farlo a passettini costa solo tempo
        let soft = |now: f64, most: f64| (most.max(0.0) / now).powi(1 + 2 * hurry as i32).clamp(0.2, 1.0);
        // il peso che ci posa sopra tiene chiusa la crepa, e non lascia scivolare
        if bent > 0.0 {
            b.give[1] *= soft(bent, (c - press).min(t + press));
        }
        if press.abs() > 0.0 {
            b.give[0] *= soft(press.abs(), if press > 0.0 { c } else { t });
        }
        if slide > 0.0 {
            b.give[0] *= soft(slide, s + RUB * press.max(0.0));
        }
        b.broken = b.give[0] < SPENT || b.give[1] < SPENT * 0.2 && press < 0.0;
    }
    /// Cosa viene giù, unione dopo unione. Si ferma appena si stacca qualcosa di grosso: il resto si riguarda quando il pezzo non
    /// c'è più.
    pub fn fall(mut self, p: &Prop) -> Fall {
        let mut f = Fall::default();
        let mut up = self.held();
        let first = up.clone();
        let whole: f64 = self.nodes.iter().map(|n| n.mass).sum();
        for round in 0..ROUNDS {
            self.solve();
            let worst = (0..self.bonds.len()).map(|k| self.strain(k)).fold(0.0, f64::max);
            if round == 0 {
                f.load = worst as f32;
                *p.memo.lock().unwrap() = self.spot.iter().copied().zip(self.at.iter().copied()).collect();
            }
            f.more = worst > NEAR;
            if !f.more {
                break;
            }
            for k in 0..self.bonds.len() {
                if self.strain(k) > 1.0 {
                    self.yields(k, round >= 5);
                }
            }
            up = self.held();
            let gone: f64 = self.nodes.iter().zip(&first).zip(&up).filter(|((_, a), b)| **a && !**b).map(|((n, _), _)| n.mass).sum();
            if gone > whole * 0.05 {
                break;
            }
        }
        let fell = |e: u32| e != NONE && first[e as usize] && !up[e as usize];
        if !(0..self.nodes.len() as u32).any(fell) {
            // qualche spigolo è troppo carico, ma ciò che ha attorno basta: rifare lo stesso conto darebbe lo stesso esito
            f.more = false;
            return f;
        }
        let g = &p.body.grid;
        f.cells = (0..g.cells.len()).filter(|&i| self.label[i] < GONE && fell(self.label[i])).collect();
        // pende verso dove sta il peso, rispetto a ciò che lo reggeva
        let (mut mid, mut mass, mut foot, mut area) = (DVec3::ZERO, 0.0, DVec3::ZERO, 0.0);
        for (_, n) in self.nodes.iter().enumerate().filter(|(i, _)| fell(*i as u32)) {
            (mid, mass) = (mid + n.mid * n.mass, mass + n.mass);
        }
        for b in self.bonds.iter().filter(|b| b.broken && fell(b.a) != fell(b.b)) {
            (foot, area) = (foot + b.at * b.area, area + b.area);
            // ciò che era premuto si sbriciola, ciò che era tirato si apre e basta
            if b.now[0] > b.now[1] {
                f.crushed.extend(b.cells.iter().map(|&i| i as usize));
            }
        }
        let out = (mid / mass - foot / area.max(1e-6)).as_vec3().with_y(0.0);
        if area > 0.0 && out.length() > 0.05 {
            f.lean = p.body.pose.rotation * out.normalize();
        }
        f
    }

    /// Cerca l'equilibrio (gradiente coniugato) e scrive gli sforzi di ogni unione.
    pub fn solve(&mut self) {
        let up = self.held();
        let n = self.nodes.len();
        let links: Vec<Link> = self.bonds.iter().filter(|b| !b.broken && up[b.b as usize]).map(Bond::link).collect();
        // ogni blocco da solo, coi vicini fermi: quanto si sposterebbe
        let mut own = vec![[[0.0f64; 6]; 6]; n];
        for l in &links {
            for (e, r) in [(l.a, l.arm[0]), (l.b, l.arm[1])] {
                if e != NONE {
                    let m = moves(r);
                    let own = &mut own[e as usize];
                    stiff(l, &m, &m, 1.0, |i, j, v| own[i][j] += v);
                }
            }
        }
        let own: Vec<[[f64; 6]; 6]> = own.iter().zip(&up).map(|(m, up)| if *up { inverse(m) } else { [[0.0; 6]; 6] }).collect();
        // e a grandi linee: zone rigide intere, se no il peso del tetto ci metterebbe centinaia di giri ad arrivare a terra
        let far = Coarse::new(&self.nodes, &links, &up);
        let ease = |r: &[Two], z: &mut [Two]| {
            for ((m, r), z) in own.iter().zip(r).zip(z.iter_mut()) {
                let v = flat(r);
                let w = m.map(|row| row.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>());
                *z = [dvec3(w[0], w[1], w[2]), dvec3(w[3], w[4], w[5])];
            }
            far.ease(r, z);
        };
        let dot = |a: &[Two], b: &[Two]| a.iter().zip(b).map(|(a, b)| a[0].dot(b[0]) + a[1].dot(b[1])).sum::<f64>();
        let mut x = std::mem::take(&mut self.at);
        x.iter_mut().zip(&up).filter(|(_, up)| !**up).for_each(|(x, _)| *x = ZERO);
        let mut y = vec![ZERO; n];
        apply(&links, &x, &mut y);
        let load: Vec<Two> = self.load.iter().zip(&up).map(|(l, up)| if *up { *l } else { ZERO }).collect();
        let mut r: Vec<Two> = load.iter().zip(&y).map(|(l, y)| [l[0] - y[0], l[1] - y[1]]).collect();
        let mut z = vec![ZERO; n];
        ease(&load, &mut z);
        let goal = dot(&load, &z) * TIGHT * TIGHT;
        ease(&r, &mut z);
        let (mut p, mut rz) = (z.clone(), dot(&r, &z));
        self.rounds = 0;
        while rz > goal && self.rounds < MOST {
            self.rounds += 1;
            apply(&links, &p, &mut y);
            let a = rz / dot(&p, &y);
            for i in 0..n {
                for k in 0..2 {
                    x[i][k] += p[i][k] * a;
                    r[i][k] -= y[i][k] * a;
                }
            }
            ease(&r, &mut z);
            let next = dot(&r, &z);
            let b = next / rz;
            rz = next;
            p.iter_mut().zip(&z).for_each(|(p, z)| *p = [z[0] + p[0] * b, z[1] + p[1] * b]);
        }
        for b in &mut self.bonds {
            if b.broken || !up[b.b as usize] {
                b.now = [0.0; 3];
                continue;
            }
            let (f, m) = b.link().pull(&x);
            let even = f[b.axis] / b.area;
            let bent = m.abs().dot(b.edge);
            let slide = (f - DVec3::AXES[b.axis] * f[b.axis]).length() / b.area;
            b.now = [bent - even, bent + even, slide];
        }
        self.at = x;
    }
}
/// Ciò che serve di un'unione mentre si cerca l'equilibrio.
#[derive(Clone, Copy)]
struct Link {
    a: u32,
    b: u32,
    arm: [DVec3; 2],
    push: DVec3,
    turn: DVec3,
}
impl Bond {
    fn link(&self) -> Link {
        Link { a: self.a, b: self.b, arm: self.arm, push: self.push * self.give[0], turn: self.turn * self.give[1] }
    }
}
impl Link {
    /// Forza e momento che l'unione oppone, se i blocchi si sono spostati così.
    fn pull(&self, x: &[Two]) -> (DVec3, DVec3) {
        let q = x[self.b as usize];
        let (mut d, mut t) = (q[0] + q[1].cross(self.arm[1]), q[1]);
        if self.a != NONE {
            let p = x[self.a as usize];
            (d, t) = (d - p[0] - p[1].cross(self.arm[0]), t - p[1]);
        }
        (d * self.push, t * self.turn)
    }
}
fn apply(links: &[Link], x: &[Two], y: &mut [Two]) {
    y.fill(ZERO);
    for l in links {
        let (f, m) = l.pull(x);
        let q = &mut y[l.b as usize];
        *q = [q[0] + f, q[1] + l.arm[1].cross(f) + m];
        if l.a != NONE {
            let p = &mut y[l.a as usize];
            *p = [p[0] - f, p[1] - l.arm[0].cross(f) - m];
        }
    }
}
fn flat(v: &Two) -> [f64; 6] {
    [v[0].x, v[0].y, v[0].z, v[1].x, v[1].y, v[1].z]
}
/// Di quanto si sposta un punto a distanza `r` per ognuno dei sei moti di un corpo rigido.
fn moves(r: DVec3) -> [DVec3; 6] {
    [DVec3::X, DVec3::Y, DVec3::Z, DVec3::X.cross(r), DVec3::Y.cross(r), DVec3::Z.cross(r)]
}
/// La rigidezza dell'unione fra i moti `m` di un capo e i moti `n` dell'altro.
fn stiff(l: &Link, m: &[DVec3; 6], n: &[DVec3; 6], sign: f64, mut add: impl FnMut(usize, usize, f64)) {
    for i in 0..6 {
        let f = m[i] * l.push * sign;
        for j in 0..6 {
            add(i, j, f.dot(n[j]));
        }
    }
    for k in 0..3 {
        add(3 + k, 3 + k, l.turn[k] * sign);
    }
}

/// La struttura a grandi linee: poche zone rigide, e il conto esatto di come si appoggiano l'una all'altra.
struct Coarse {
    zone: Vec<u32>,
    mid: Vec<DVec3>,
    arm: Vec<DVec3>,
    /// Triangolo inferiore di Cholesky, per righe.
    low: Vec<f64>,
}
impl Coarse {
    fn new(nodes: &[Node], links: &[Link], up: &[bool]) -> Coarse {
        let all = || nodes.iter().zip(up).filter(|(_, up)| **up).map(|(n, _)| n.mid);
        let lo = all().fold(DVec3::MAX, DVec3::min);
        // maglie più larghe finché le zone sono poche
        let mut wide = 2.0;
        let (mut zone, mut seen);
        loop {
            (zone, seen) = (vec![NONE; nodes.len()], std::collections::HashMap::new());
            for (i, n) in nodes.iter().enumerate().filter(|(i, _)| up[*i]) {
                let c = ((n.mid - lo) / wide).floor().as_ivec3();
                let next = seen.len() as u32;
                zone[i] = *seen.entry(c).or_insert(next);
            }
            if seen.len() <= ZONES {
                break;
            }
            wide *= 1.25;
        }
        let many = seen.len();
        let mut mid = vec![(DVec3::ZERO, 0.0); many];
        for (i, n) in nodes.iter().enumerate().filter(|(i, _)| up[*i]) {
            let m = &mut mid[zone[i] as usize];
            *m = (m.0 + n.mid, m.1 + 1.0);
        }
        let mid: Vec<DVec3> = mid.into_iter().map(|m| m.0 / m.1).collect();
        let size = many * 6;
        let mut low = vec![0.0; size * size];
        for l in links {
            let (a, b) = (if l.a == NONE { NONE } else { zone[l.a as usize] }, zone[l.b as usize]);
            // due blocchi della stessa zona si muovono insieme
            if a == b {
                continue;
            }
            let at = nodes[l.b as usize].mid + l.arm[1];
            let mb = moves(at - mid[b as usize]);
            stiff(l, &mb, &mb, 1.0, |i, j, v| low[(b as usize * 6 + i) * size + b as usize * 6 + j] += v);
            if a != NONE {
                let ma = moves(at - mid[a as usize]);
                stiff(l, &ma, &ma, 1.0, |i, j, v| low[(a as usize * 6 + i) * size + a as usize * 6 + j] += v);
                let (hi, lo, mh, ml) = if a > b { (a, b, &ma, &mb) } else { (b, a, &mb, &ma) };
                stiff(l, mh, ml, -1.0, |i, j, v| low[(hi as usize * 6 + i) * size + lo as usize * 6 + j] += v);
            }
        }
        for i in 0..size {
            let (done, rest) = low.split_at_mut(i * size);
            let row = &mut rest[..size];
            for j in 0..i {
                let other = &done[j * size..j * size + j + 1];
                let s: f64 = row[..j].iter().zip(&other[..j]).map(|(a, b)| a * b).sum();
                row[j] = (row[j] - s) / other[j];
            }
            let s: f64 = row[..i].iter().map(|v| v * v).sum();
            row[i] = (row[i] - s).max(1e-9).sqrt();
        }
        let arm = nodes.iter().zip(&zone).map(|(n, z)| if *z == NONE { DVec3::ZERO } else { n.mid - mid[*z as usize] }).collect();
        Coarse { zone, mid, arm, low }
    }
    /// Aggiunge a `z` lo spostamento delle zone sotto le forze `r`.
    fn ease(&self, r: &[Two], z: &mut [Two]) {
        let size = self.mid.len() * 6;
        let mut v = vec![0.0; size];
        for ((r, k), arm) in r.iter().zip(&self.zone).zip(&self.arm).filter(|((_, k), _)| **k != NONE) {
            let f = flat(&[r[0], arm.cross(r[0]) + r[1]]);
            let at = *k as usize * 6;
            v[at..at + 6].iter_mut().zip(f).for_each(|(v, f)| *v += f);
        }
        for i in 0..size {
            let row = &self.low[i * size..];
            let s: f64 = row[..i].iter().zip(&v[..i]).map(|(a, b)| a * b).sum();
            v[i] = (v[i] - s) / row[i];
        }
        for i in (0..size).rev() {
            let row = &self.low[i * size..];
            v[i] /= row[i];
            let x = v[i];
            v[..i].iter_mut().zip(&row[..i]).for_each(|(v, a)| *v -= a * x);
        }
        for ((z, k), arm) in z.iter_mut().zip(&self.zone).zip(&self.arm).filter(|((_, k), _)| **k != NONE) {
            let v = &v[*k as usize * 6..];
            let t = dvec3(v[3], v[4], v[5]);
            *z = [z[0] + dvec3(v[0], v[1], v[2]) + t.cross(*arm), z[1] + t];
        }
    }
}
/// Quanto deve essere preciso il conto, e quanti giri può fare al massimo.
const TIGHT: f64 = 0.02;
const MOST: usize = 200;

/// Tonnellate al metro quadro che una materia regge premuta, tirata, di taglio: meno del vero, ma nelle stesse proporzioni. Il muro
/// non ama essere tirato, il legno sì.
fn strength(m: u8) -> [f64; 3] {
    let [c, t, s] = match m {
        mat::STONE | mat::STONE_B | mat::MORTAR => [65.0, 40.0, 18.0],
        mat::ROCK | mat::ASHLAR => [125.0, 55.0, 31.0],
        mat::CONCRETE => [63.0, 32.0, 16.0],
        mat::TILE => [125.0, 75.0, 28.0],
        // la trave scelta per portare: se cede, di solito cede prima il muro in cui è infilata
        mat::BEAM => [1500.0, 1500.0, 200.0],
        mat::PAINT => [360.0, 360.0, 90.0],
        mat::IRON => [4000.0, 4000.0, 1200.0],
        mat::DARK | mat::BRASS | mat::LEATHER => [180.0, 180.0, 45.0],
        _ => match matter::of(m).kind {
            Break::Chunk => [45.0, 27.0, 13.0],
            Break::Shatter => [40.0, 22.0, 11.0],
            Break::Splinter => [110.0, 110.0, 26.0],
            Break::Crumble => [5.0, 1.0, 1.0],
            _ => [27.0, 27.0, 13.0],
        },
    };
    [c * 1e3, t * 1e3, s * 1e3]
}

/// L'inversa di una matrice simmetrica e positiva.
fn inverse(m: &[[f64; 6]; 6]) -> [[f64; 6]; 6] {
    let mut l = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..=i {
            let s: f64 = m[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            l[i][j] = if i == j { s.max(1e-12).sqrt() } else { s / l[j][j] };
        }
    }
    let mut out = [[0.0; 6]; 6];
    for c in 0..6 {
        let mut v = [0.0; 6];
        for i in 0..6 {
            v[i] = ((i == c) as u32 as f64 - (0..i).map(|k| l[i][k] * v[k]).sum::<f64>()) / l[i][i];
        }
        for i in (0..6).rev() {
            v[i] = (v[i] - (i + 1..6).map(|k| l[k][i] * v[k]).sum::<f64>()) / l[i][i];
        }
        (0..6).for_each(|i| out[i][c] = v[i]);
    }
    out
}
