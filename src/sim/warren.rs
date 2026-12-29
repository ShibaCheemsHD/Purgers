//! Le gallerie che le bestie si scavano attorno ai nidi: partono dalle pareti delle stanze, si allargano in una tana e
//! risalgono fuori, lontano dall'ingresso. Ci si cammina dentro, e chi sta nel nido le usa per uscire.
//!
//! Prima si sceglie dove passano, sulla pianta (`Zone::warrens`); a nido scavato si legge la terra vera e si aprono.
use super::plan::Plan;
use super::shift::Zone;
use super::soil::Soil;
use super::vault::{Hall, Tube};
use super::voxel::hash3;
use super::{Rng, World, lair};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Mezza larghezza e altezza di una galleria, e raggio e altezza di una tana.
const HALF: f32 = 3.0;
const HIGH: f32 = 4.4;
const DEN: (f32, f32) = (8.0, 6.2);
/// Quanta salita al metro, e quanta terra deve restare sopra: più della crosta che si può togliere.
const CLIMB: f32 = 0.34;
const COVER: f32 = 3.4;
/// L'altezza dello scavo dove la galleria è una trincea: fin sopra la superficie.
const TRENCH: f32 = 11.0;
/// Quanto lontano dalla parete della stanza si riesce fuori.
const LONG: (f32, f32) = (46.0, 88.0);
/// La quota di superficie più alta e più bassa dove può aprirsi una bocca.
const OPEN: (f32, f32) = (-2.5, 1.8);
/// Sotto questa quota deve stare ogni volta: chi chiede il terreno senza sapere a che altezza sta lo chiede a zero, e
/// deve trovare la superficie.
const ROOF: f32 = 0.1;

/// Una galleria sulla pianta, in coordinate del mondo.
#[derive(Clone, Debug)]
pub struct Run {
    /// Da quale stanza esce; niente se comincia all'aperto o in un'altra tana.
    pub room: Option<usize>,
    /// Il percorso, un punto ogni due metri.
    pub line: Vec<Vec2>,
    /// A che punto del percorso sta la tana.
    pub den: Option<usize>,
    /// Finisce all'aperto?
    pub out: bool,
}
/// Le gallerie di un nido.
#[derive(Clone, Default, Debug)]
pub struct Warren {
    pub runs: Vec<Run>,
    /// Le tane, e se chi ci sta dentro è già uscito.
    pub dens: Vec<(Hall, bool)>,
    /// Le bocche all'aperto: il fondo della rampa e il verso in cui si esce.
    pub mouths: Vec<(Vec3, Vec3)>,
    pub tubes: Vec<Tube>,
}

/// Una curva morbida per tre punti, che parte nel verso `from`.
fn curve(a: Vec2, from: Vec2, mid: Vec2, b: Vec2) -> Vec<Vec2> {
    let to = (b - a).normalize_or(from);
    let long = (a.distance(mid), mid.distance(b));
    let arc = |p: Vec2, dp: Vec2, q: Vec2, dq: Vec2, long: f32| {
        let n = (long / 2.0).ceil().max(2.0) as usize;
        (0..n).map(move |k| {
            let t = k as f32 / n as f32;
            let (u, v) = (1.0 - t, t);
            p * u * u * u
                + (p + dp * long * 0.36) * 3.0 * u * u * v
                + (q - dq * long * 0.36) * 3.0 * u * v * v
                + q * v * v * v
        })
    };
    let last = (b - mid).normalize_or(to);
    arc(a, from, mid, to, long.0).chain(arc(mid, to, b, last, long.1)).chain([b]).collect()
}

impl Zone {
    /// Dove passano le gallerie di ogni nido. `ways` sono strade e acque da non tagliare: linee e mezza larghezza.
    pub fn warrens(&self, soil: &Soil, ways: &[(Vec2, Vec2, f32)]) -> Vec<Warren> {
        let mut all: Vec<Warren> = vec![];
        for (k, s) in self.nests.iter().enumerate() {
            let plan = s.kind.plan().turn(s.dir);
            // ciò che sta attorno: gli altri nidi, i posti da visitare, le gallerie già fatte
            let mut full: Vec<(Vec2, f32)> =
                self.nests.iter().enumerate().filter(|n| n.0 != k).flat_map(|n| super::shift::footprint(n.1)).collect();
            full.extend(self.yards.iter().map(|y| (y.0, y.2.room() + 3.0)));
            full.extend([(self.land, 14.0), (self.lift, 14.0)]);
            full.extend(all.iter().flat_map(|w| &w.runs).flat_map(|r| &r.line).map(|p| (*p, 6.0)));
            all.push(warren(&plan, s.at, self.seed % 9000 + 77 * k as u32, soil, &full, ways));
        }
        all
    }
}

fn warren(plan: &Plan, at: Vec2, seed: u32, soil: &Soil, full: &[(Vec2, f32)], ways: &[(Vec2, Vec2, f32)]) -> Warren {
    let mut r = Rng::new(seed as u64 + 9);
    (0..7).for_each(|_| _ = r.f());
    let mut w = Warren::default();
    let deep: Vec<usize> = (0..plan.rooms.len()).filter(|k| plan.rooms[*k].deep > 6.4).collect();
    let many = match deep.len() {
        0 => 2,
        1..=3 => 3,
        _ => 4,
    };
    let clear = |p: Vec2, room: f32| full.iter().all(|(q, r)| p.distance(*q) > r + room);
    let ground = |p: Vec2| soil.bare_on(vec3(p.x, 0.0, p.y));
    let outside = |p: Vec2| plan.inside(p - at).0;
    // una bocca: terra quasi piana, niente strade né acqua, e fuori dal nido
    let gate = |p: Vec2| {
        let g = ground(p);
        super::gloom::depth(p) < -22.0
            && (OPEN.0..OPEN.1).contains(&g.y)
            && outside(p) < -16.0
            && clear(p, 9.0)
            && (0..8).all(|i| {
                soil.bare_slope(g + Quat::from_rotation_y(i as f32 * TAU / 8.0) * Vec3::X * 5.0).length() < 0.5
            })
            && ways.iter().all(|(a, b, r)| super::traces::near(*a, *b, p) > r + 7.0)
    };
    let mut doors: Vec<(usize, f32)> = vec![];
    for _ in 0..900 {
        if w.runs.len() == many {
            break;
        }
        let a = r.f() * TAU;
        let (room, from, dir) = if deep.is_empty() {
            // in un nido di superficie si scende da un lato e si risale dall'altro
            let dir = Vec2::from_angle(a);
            (None, at + dir * (plan.reach() + 12.0), Vec2::from_angle(a + 1.2 + 0.8 * r.f()))
        } else {
            let k = deep[(r.f() * deep.len() as f32) as usize % deep.len()];
            let m = &plan.rooms[k];
            let dir = Vec2::from_angle(a);
            let turn = |b: f32| (a - b + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
            let wide = (HALF + 3.0) / m.r;
            let busy = plan.doors(k).iter().any(|(b, half)| turn(*b).abs() < half + wide)
                || plan.throats.iter().any(|t| t.0 == k && turn(t.1.to_radians()).abs() < (2.6 * t.2) / m.r + wide)
                || doors.iter().any(|(j, b)| *j == k && turn(*b).abs() < 2.4 * wide);
            if busy {
                continue;
            }
            (Some(k), at + m.at + dir * m.r * 0.90, dir)
        };
        if room.is_none() && !gate(from) {
            continue;
        }
        let long = LONG.0 + (LONG.1 - LONG.0) * r.f();
        let end = from + Vec2::from_angle(dir.to_angle() + 0.9 * r.s()) * long;
        let mid = from.lerp(end, 0.42 + 0.12 * r.f()) + (end - from).perp().normalize() * 9.0 * r.s();
        let line = curve(from, dir, mid, end);
        let skip = if room.is_some() { 5 } else { 0 };
        let ok = gate(end)
            && line.iter().enumerate().skip(skip).all(|(i, p)| {
                let far = p.distance(mid);
                let wide = if far < DEN.0 + 4.0 { DEN.0 + 3.0 } else { HALF + 3.0 };
                let mine = w.runs.iter().flat_map(|r| &r.line).all(|q| q.distance(*p) > wide + 4.0);
                mine && clear(*p, 2.0) && outside(*p) < -(wide.min(2.0 * (i - skip) as f32)) - 1.0
            });
        if !ok {
            continue;
        }
        let den = (0..line.len()).min_by(|a, b| line[*a].distance(mid).total_cmp(&line[*b].distance(mid)));
        if let Some(k) = room {
            doors.push((k, a));
        }
        w.runs.push(Run { room, line, den, out: true });
    }
    // due tane vicine finiscono sempre per toccarsi
    let dens: Vec<Vec2> = w.runs.iter().map(|r| r.line[r.den.unwrap()]).collect();
    for i in 1..dens.len() {
        for j in 0..i {
            let (a, b) = (dens[i], dens[j]);
            if !(22.0..85.0).contains(&a.distance(b)) || w.runs.iter().filter(|r| !r.out).count() > 1 {
                continue;
            }
            let bend = (b - a).perp() * 0.16 * r.s();
            let line = curve(a, (b + bend * 2.0 - a).normalize(), a.lerp(b, 0.5) + bend, b);
            let ends = |p: Vec2| p.distance(a).min(p.distance(b));
            let ok = line.iter().all(|p| {
                let mine =
                    w.runs.iter().flat_map(|r| &r.line).all(|q| ends(*p) < 14.0 || q.distance(*p) > 2.0 * HALF + 4.0);
                mine && outside(*p) < -HALF - 3.0 && clear(*p, 2.0)
            });
            if ok {
                w.runs.push(Run { room: None, line, den: None, out: false });
            }
        }
    }
    w
}

impl Warren {
    /// I punti da tenere sgombri in superficie: dove una galleria è una trincea. `soil` ha già i nidi scavati.
    pub fn open(&mut self, soil: &mut Soil) {
        let mut floors: Vec<(Vec2, f32)> = vec![];
        // prima quelle con la tana: i collegamenti si adattano alle loro quote
        for run in &self.runs {
            let top: Vec<f32> = run.line.iter().map(|p| soil.bare(vec3(p.x, 0.0, p.y))).collect();
            let far: Vec<f32> = std::iter::once(0.0)
                .chain(run.line.windows(2).scan(0.0, |s, w| {
                    *s += w[0].distance(w[1]);
                    Some(*s)
                }))
                .collect();
            let n = top.len();
            let known = |p: Vec2| floors.iter().find(|f| f.0.distance(p) < 0.1).map(|f| f.1);
            let first = match run.room {
                // il fondo della stanza, un po' dentro: sulla parete la quota è già a mezz'aria
                Some(_) => {
                    let d = (run.line[1] - run.line[0]).normalize();
                    let p = run.line[0] - d * 2.5;
                    soil.bare(vec3(p.x, 0.0, p.y)).min(top[0])
                }
                None => known(run.line[0]).unwrap_or(top[0]),
            };
            let last = if run.out { top[n - 1] } else { known(run.line[n - 1]).unwrap_or(top[n - 1] - HIGH - COVER) };
            // quanto in basso serve stare perché resti una volta, e una tana ci stia sotto
            let want: Vec<f32> = (0..n)
                .map(|i| {
                    let den = run.den.is_some_and(|d| (far[d] - far[i]).abs() < DEN.0 + 3.0);
                    (top[i] - COVER).min(ROOF) - if den { DEN.1 } else { HIGH }
                })
                .collect();
            let low: Vec<f32> = (0..n)
                .map(|i| {
                    let roof = (0..n).map(|j| want[j] + CLIMB * (far[i] - far[j]).abs()).fold(f32::MAX, f32::min);
                    let (a, b) = (CLIMB * far[i], CLIMB * (far[n - 1] - far[i]));
                    let y = roof.min(first + a).min(if run.out { f32::MAX } else { last + b });
                    y.max(first - a).max(last - b)
                })
                .collect();
            // la tana è in piano: chi le arriva attorno scende o sale fino al suo bordo
            let flat = run.den.map(|d| {
                let far = &far;
                let past = move |i: usize| ((far[i] - far[d]).abs() - DEN.0 - 1.0).max(0.0);
                let y = (0..n).filter(|i| past(*i) == 0.0).map(|i| low[i]).fold(f32::MAX, f32::min);
                let least =
                    (first - CLIMB * (far[d] - DEN.0 - 1.0)).max(last - CLIMB * (far[n - 1] - far[d] - DEN.0 - 1.0));
                (y.max(least), past)
            });
            let low: Vec<f32> = match flat {
                Some((y, past)) => (0..n).map(|i| low[i].min(y + CLIMB * past(i)).max(y - CLIMB * past(i))).collect(),
                None => low,
            };
            let line: Vec<Vec3> = run.line.iter().zip(&low).map(|(p, y)| vec3(p.x, *y, p.y)).collect();
            // coperta finché sopra c'è terra abbastanza, poi una trincea fino in superficie
            let covered = |i: usize| top[i] - low[i] > HIGH + 1.3;
            let high = |i: usize| if covered(i) { HIGH } else { TRENCH };
            self.tubes.push(Tube { line: line.iter().enumerate().map(|(i, p)| (*p, high(i))).collect(), half: HALF });
            if let Some(d) = run.den {
                let hall = Hall { at: line[d], r: DEN.0, high: DEN.1 };
                self.dens.push((hall, false));
                floors.push((run.line[d], line[d].y));
            }
            // la bocca è il punto più basso della trincea: da lì chi esce sale verso l'aperto
            let mut mouth = |end: usize, back: i32| {
                let at = |k: i32| (end as i32 + back * k) as usize;
                let deep = (1..n as i32 - 1).take_while(|k| !covered(at(*k))).last().unwrap_or(1);
                let d = (line[end] - line[at(deep)]).with_y(0.0).normalize_or(Vec3::X);
                self.mouths.push((line[at((deep - 2).max(1))], d));
            };
            if run.out {
                mouth(n - 1, -1);
            }
            if run.out && run.room.is_none() {
                mouth(0, 1);
            }
        }
        for t in &self.tubes {
            soil.vault.tube(t);
        }
        for (h, _) in &self.dens {
            soil.vault.hall(h);
        }
        // la terra tolta sta attorno alle bocche
        for p in self.trench() {
            soil.churn(p, HALF + 3.0);
        }
        // le volte troppo sottili, dove la trincea diventa galleria
        for t in &self.tubes {
            for p in t.line.windows(2).filter(|w| w[0].1 != w[1].1).map(|w| vec2(w[0].0.x, w[0].0.z)) {
                soil.cave_in(p - 9.0, p + 9.0);
            }
        }
    }
    /// I punti in cui la galleria è aperta al cielo.
    pub fn trench(&self) -> Vec<Vec2> {
        self.tubes.iter().flat_map(|t| &t.line).filter(|p| p.1 == TRENCH).map(|p| vec2(p.0.x, p.0.z)).collect()
    }
    /// Le uscite, sulla pianta: qui non si pianta niente.
    pub fn exits(&self) -> impl Iterator<Item = Vec2> {
        let ends = self.runs.iter().filter(|r| r.out);
        ends.flat_map(|r| {
            let n = r.line.len();
            let first = if r.room.is_none() { &r.line[..n.min(14)] } else { &[] };
            first.iter().chain(&r.line[n.saturating_sub(14)..]).copied()
        })
    }
}

impl World {
    /// Riempie le gallerie: luci, zanne attorno alle bocche, una cassa in ogni tana. Va fatto a nido già alzato.
    pub(super) fn furnish(&mut self, k: usize, w: &Warren) {
        let heart = super::nest::Mood::Heart.tone();
        let mut lamps = vec![];
        let mut lamp = |at: Vec3, far: f32, power: f32| {
            lamps.push(super::nest::Lamp { at, far, power, tone: heart, throats: vec![] })
        };
        for (h, _) in &w.dens {
            lamp(h.at + Vec3::Y * 3.6, 17.0, 2.4);
        }
        for t in &w.tubes {
            for (p, _) in t.line.iter().filter(|p| p.1 == HIGH).skip(3).step_by(6) {
                if w.dens.iter().all(|h| h.0.at.distance(*p) > 11.0) {
                    lamp(*p + Vec3::Y * 2.7, 11.0, 0.6);
                }
            }
        }
        if let Some(n) = self.nests.get_mut(k) {
            n.lamps.extend(lamps);
        }
        let h = |i: usize, s: i32| hash3(IVec3::new(i as i32, s, 71), k as u32 + 5);
        for (i, (at, dir)) in w.mouths.iter().enumerate() {
            let side = dir.cross(Vec3::Y);
            for j in 0..6 {
                let id = i * 10 + j;
                let s = if j % 2 == 0 { 1.0 } else { -1.0 };
                let along = 1.5 + 3.4 * (j / 2) as f32 + 1.2 * h(id, 1);
                let q = *at + *dir * along + side * s * (HALF + 1.5 + 0.8 * h(id, 2));
                let q = self.soil.bare_on(q);
                if self.soil.open(q) {
                    continue;
                }
                let (g, foot) = lair::tusk(3.0 + 2.4 * h(id, 3), id as u32 % 6);
                let lean = side * -s;
                let yaw = (-lean.z).atan2(lean.x);
                self.add(q - Quat::from_rotation_y(yaw) * foot - Vec3::Y * 0.5, yaw, g);
            }
        }
        for (i, (hall, _)) in w.dens.iter().enumerate() {
            let a = h(i, 9) * TAU;
            let q = hall.at + vec3(a.cos(), 0.0, a.sin()) * (hall.r * 0.62);
            self.leave_box(self.soil.on(q + Vec3::Y * 0.3), -a - TAU * 0.25);
        }
    }
    /// Chi dorme nelle tane si sveglia quando ci si avvicina.
    pub(super) fn wake_dens(&mut self, here: Vec3) {
        for k in 0..self.warrens.len() {
            for i in 0..self.warrens[k].dens.len() {
                let (hall, woke) = self.warrens[k].dens[i];
                if !woke && hall.at.distance(here) < 34.0 {
                    self.warrens[k].dens[i].1 = true;
                    self.gather_at(hall.at + Vec3::Y * 0.2, 2, 6, super::mind::Mind::default());
                }
            }
        }
    }
}
