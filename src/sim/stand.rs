//! Cosa cade quando si danneggia una struttura.
//!
//! I conti su una struttura intera costano fino a decine di millisecondi: farli nel passo del colpo dava uno scatto.
//! Qui partono su una copia, in un altro processore, e si leggono dopo un numero fisso di passi: il ritardo non si
//! vede. Su un computer molto lento il crollo può arrivare un attimo dopo, ma il gioco non si ferma ad aspettarlo.
use super::prop::Prop;
use super::voxel::mat;
use super::{DT, Ev, Out, SCRAP, Snd, World};
use bevy::math::{Vec3, vec3};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

/// Passi tra il colpo e il crollo, per le strutture normali e per quelle enormi.
const WAIT: u32 = 4;
const LONG: u32 = 12;
/// Quanto dura una botta per un edificio, in secondi, e da quanti chili addosso vale la pena di rifare i conti.
const SWING: f32 = 0.2;
const HEAVY: f32 = 1500.0;
/// Da quanti secondi un pezzo è fermo quando si guarda se regge, da quanti chili in su, e quanto si sbriciola attorno a dove cede.
const LOOKS: [f32; 6] = [0.1, 0.3, 0.6, 1.0, 1.5, 2.5];
/// Cedimenti di fila: un pilastro alto un piano ne vuole tre o quattro, un mucchio a terra non ha più dove andare.
const GIVES: u8 = 4;
const HALF: f32 = 15e3;
const CRUSH: f32 = 0.45;
const SOLE: Vec3 = vec3(0.25, 0.3, 0.25);
/// Cubetti oltre i quali una struttura è enorme.
const VAST: usize = 40_000;

/// Quante sezioni possono cedere una dopo l'altra nello stesso conto.
const ROUNDS: usize = 4;

/// Esito dei conti: i rimasugli da sbriciolare, i cubetti schiacciati, i pezzi che cadono, da che parte si ribalta.
struct Verdict {
    scraps: Vec<usize>,
    crushed: Vec<usize>,
    falls: Vec<Vec<usize>>,
    lean: Vec3,
    /// Ciò che resta in piedi va guardato di nuovo.
    more: bool,
}
/// Un conto in corso su una struttura.
pub struct Sum {
    id: u32,
    at: Vec3,
    due: u32,
    /// Colpita ancora nel frattempo: finito questo se ne fa un altro.
    again: Option<Vec3>,
    end: Mutex<Receiver<Verdict>>,
}

/// Lo stesso, per un pezzo caduto.
pub struct Poise {
    id: u32,
    due: u32,
    end: Mutex<Receiver<super::truss::Fall>>,
}

type Job = Box<dyn FnOnce() + Send>;
/// Chi fa i conti: uno o pochi processori a parte, secondo quanti ce ne sono, sempre accesi.
fn clerk() -> &'static Sender<Job> {
    static CLERK: OnceLock<Sender<Job>> = OnceLock::new();
    CLERK.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let many = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 3);
        for _ in 0..many {
            let rx = rx.clone();
            let next = move || rx.lock().unwrap().recv().ok();
            std::thread::spawn(move || std::iter::from_fn(next).for_each(|j| j()));
        }
        tx
    })
}
/// Tutto ciò che cede di fila, finché non viene giù il grosso: aspettare fra una sezione e l'altra faceva sembrare
/// il crollo in ritardo sul colpo. `whole`: niente rimasugli, li guarda qualcun altro.
fn judge(mut p: Prop, whole: bool) -> Verdict {
    let scraps = if whole { vec![] } else { p.body.grid.scraps(SCRAP) };
    scraps.iter().for_each(|&i| _ = p.body.grid.remove(i));
    let mut v = Verdict { scraps, crushed: vec![], falls: vec![], lean: Vec3::ZERO, more: false };
    for _ in 0..ROUNDS {
        let c = p.check();
        if c.lean != Vec3::ZERO {
            v.lean = c.lean;
        }
        let falls = p.pieces(&c.loose);
        let main = falls.iter().any(|f| f.len() * 3 > p.body.grid.count);
        v.falls.extend(falls);
        v.more = c.more;
        if main || !v.more {
            break;
        }
        for i in c.loose.into_iter().chain(c.crushed.iter().copied()) {
            p.body.grid.remove(i);
        }
        v.crushed.extend(c.crushed);
    }
    v
}

impl World {
    /// La struttura `w` ha perso qualcosa vicino a `at`: tra poco cadrà ciò che non si regge più.
    pub(super) fn ask(&mut self, w: usize, at: Vec3) {
        self.sync_shape(w);
        let id = self.props[w].body.id;
        if let Some(s) = self.sums.iter_mut().find(|s| s.id == id) {
            s.again = Some(at);
            return;
        }
        let (tx, end) = channel();
        let whole = self.gullet(id);
        let (copy, big) = (self.props[w].copy(), self.props[w].body.grid.count > VAST);
        // chi non c'è più ad aspettare non è un errore: il mondo può essere già cambiato
        clerk().send(Box::new(move || _ = tx.send(judge(copy, whole)))).unwrap();
        self.sums.push(Sum {
            id,
            at,
            due: self.tick + if big { LONG } else { WAIT },
            again: None,
            end: Mutex::new(end),
        });
    }
    /// Legge i conti arrivati a scadenza. Uno che non è pronto non ferma il gioco: si riguarda al passo dopo. Solo nelle prove si
    /// aspetta, così danno sempre lo stesso esito (`LIBERO=1` no: per misurare quanto costa un passo).
    pub(super) fn run_sums(&mut self, out: &mut Out) {
        for s in std::mem::take(&mut self.sums) {
            let end = s.end.lock().unwrap();
            let done = match s.due <= self.tick {
                true if cfg!(test) && std::env::var_os("LIBERO").is_none() => Some(end.recv().unwrap()),
                true => end.try_recv().ok(),
                false => None,
            };
            drop(end);
            let Some(done) = done else {
                self.sums.push(s);
                continue;
            };
            let Some(w) = self.props.iter().position(|p| p.body.id == s.id) else { continue };
            self.rule(w, s.at, done, out);
            if let Some(at) = s.again {
                self.ask(w, at);
            }
        }
    }
    /// Come `ask`, ma subito: per chi ha bisogno dei pezzi nello stesso passo.
    pub(super) fn settle(&mut self, w: usize, at: Vec3, out: &mut Out) {
        let v = judge(self.props[w].copy(), self.gullet(self.props[w].body.id));
        self.rule(w, at, v, out);
        self.sync_shape(w);
    }

    /// Una gola viva ha la sua resistenza: quando cede lo decide lei.
    fn gullet(&self, id: u32) -> bool {
        self.nests.iter().flat_map(|n| &n.throats).any(|l| l.alive && l.prop == id)
    }

    /// Fa cadere i pezzi, e segna le sezioni che scricchiolano.
    fn rule(&mut self, w: usize, at: Vec3, mut v: Verdict, out: &mut Out) {
        let prop = &mut self.props[w];
        let (g, pose) = (&mut prop.body.grid, prop.body.pose);
        v.scraps.retain(|&i| g.cells[i] != 0);
        if !v.scraps.is_empty() {
            let cells = v.scraps.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.remove(i))).collect();
            out.ev.push(Ev::Voxels { cells, size: g.size, dir: Vec3::Y, force: 0.6 });
        }
        // nel frattempo qualcosa può essere già saltato via
        v.crushed.retain(|&i| g.cells[i] != 0);
        if !v.crushed.is_empty() {
            let cells = v.crushed.iter().map(|&i| (pose.transform_point(g.center(g.cell_of(i))), g.remove(i))).collect();
            out.ev.push(Ev::Voxels { cells, size: g.size, dir: Vec3::Y, force: 2.0 });
        }
        v.falls.iter_mut().for_each(|c| c.retain(|&i| g.cells[i] != 0 && g.cells[i] != mat::EARTH));
        v.falls.retain(|c| !c.is_empty());
        let size = g.size;
        if v.lean != Vec3::ZERO {
            prop.tilt = v.lean;
        }
        let n: usize = v.falls.iter().map(|c| c.len()).sum();
        if n == 0 {
            self.sync_shape(w);
            if v.more {
                self.ask(w, at);
            }
            return;
        }
        if n as f32 * size.powi(3) > 0.2 {
            // suona la materia di cui è fatto quasi tutto ciò che cade; le foglie non contano
            let mut much = [0u32; 256];
            let all = v.falls.iter().flatten().map(|&i| self.props[w].body.grid.cells[i]);
            all.filter(|&m| super::matter::firm(m)).for_each(|m| much[m as usize] += 1);
            let main = (0..=255u8).max_by_key(|&m| much[m as usize]).unwrap_or(mat::STONE);
            out.ev.push(Ev::Sound(Snd::Fall(main), at, 1.0));
            out.ev.push(Ev::Dust(at, 8.0));
        }
        // chi si ribalta parte di lato, tanto più veloce quanto più è in alto
        let g = &self.props[w].body.grid;
        let tall = |c: &Vec<usize>| {
            let rows = c.iter().filter(|&&i| super::matter::firm(g.cells[i])).map(|&i| g.cell_of(i).y);
            let (lo, hi) = rows.fold((i32::MAX, i32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
            // una casa ha travi e solai, ma non per questo è un tronco: il muro non ha fibre che lo tengano al ceppo
            let firm = c.iter().filter(|&&i| super::matter::firm(g.cells[i]));
            let (wood, all) = firm.fold((0, 0), |n, &i| (n.0 + (super::matter::of(g.cells[i]).kind == super::Break::Splinter) as usize, n.1 + 1));
            wood * 2 > all && (hi - lo) as f32 * size > 2.0 && c.len() < 60_000
        };
        // un tronco non scivola via: si ribalta attorno al piede, un po' da dove pende e soprattutto da dove l'ultimo colpo lo
        // spingeva: chi lo taglia sceglie dove farlo cadere
        let (trunks, falls): (Vec<_>, Vec<_>) = v.falls.into_iter().partition(tall);
        let lean = (v.lean.with_y(0.0).normalize_or_zero() * 0.6 + self.props[w].blow).normalize_or_zero();
        for cells in trunks {
            let side = vec3(self.rng.s(), 0.0, self.rng.s()) * 0.2;
            out.ev.push(Ev::Sound(Snd::Wood, at, 1.0));
            self.fell(w, cells, lean + side, out);
        }
        // un pezzo di muro intero gira attorno al piede dalla parte che ha ceduto, o scende dritto; le briciole cadono e basta
        let tilt = if v.lean == Vec3::ZERO { self.props[w].tilt } else { v.lean };
        let g = &self.props[w].body.grid;
        let (walls, falls): (Vec<_>, Vec<_>) = falls.into_iter().partition(|c| c.len() as f32 * g.size.powi(3) > super::crash::SLAB);
        for cells in walls {
            self.tumble(w, cells, tilt, out);
        }
        self.drop(w, falls, out, |_, r| vec3(r.s(), 0.0, r.s()) * 0.3);
        self.sync_shape(w);
        let prop = &mut self.props[w];
        prop.flowing |= prop.body.grid.cells.contains(&mat::EARTH);
        if v.more {
            self.ask(w, at);
        }
    }

    /// Mezza casa staccata non sta in equilibrio su un pilastro: un pezzo grosso che si è fermato posando su poco si guarda come
    /// un edificio, con lo stesso conto. Se non regge si rompe lì dove cede. Uno alla volta, in sottofondo.
    pub(super) fn poise(&mut self, out: &mut Out) {
        if let Some(s) = self.poised.take() {
            let end = s.end.lock().unwrap();
            let done = match s.due <= self.tick {
                true if cfg!(test) && std::env::var_os("LIBERO").is_none() => Some(end.recv().unwrap()),
                true => end.try_recv().ok(),
                false => None,
            };
            drop(end);
            match done {
                None => self.poised = Some(s),
                Some(f) => self.give_way(s.id, f, out),
            }
            return;
        }
        let due = |c: &&super::Chunk| {
            c.given < GIVES && c.load.y > 5.0 && LOOKS.get(c.looks as usize).is_some_and(|l| c.perch.1 >= *l) && super::crash::tall_wall(c) && self.phys.bodies[c.rb].mass() > HALF
        };
        let Some(k) = (0..self.chunks.len()).filter(|k| due(&&self.chunks[*k])).max_by_key(|k| self.chunks[*k].body.grid.count) else { return };
        self.chunks[k].looks += 1;
        let c = &self.chunks[k];
        let on = self.soles(c);
        if on.is_empty() {
            return;
        }
        let (id, p) = (c.body.id, Prop::resting(&c.body, on));
        let (tx, end) = channel();
        clerk().send(Box::new(move || _ = tx.send(super::truss::Truss::new(&p, &[]).fall(&p)))).unwrap();
        self.poised = Some(Poise { id, due: self.tick + WAIT, end: Mutex::new(end) });
    }
    /// I cubetti di un pezzo fermo che toccano ciò che gli sta sotto: il motore dà solo i vertici di ogni contatto, in mezzo posa lo
    /// stesso.
    fn soles(&self, c: &super::Chunk) -> Vec<usize> {
        let mut spots: Vec<(Vec3, Vec3)> = vec![];
        for own in self.phys.bodies[c.rb].colliders() {
            for pair in self.phys.narrow_phase.contact_pairs_with(*own) {
                let sign = if pair.collider1 == *own { -1.0 } else { 1.0 };
                for m in pair.solver_manifolds().iter().filter(|m| m.data.normal.y * sign > 0.4) {
                    if m.points.iter().map(|p| p.data.impulse).sum::<f32>() <= 0.0 {
                        continue;
                    }
                    let at = |s| m.data.solver_contact_world_points(s, &self.phys.bodies).0;
                    let all = m.data.solver_contacts.iter().map(at).fold((Vec3::MAX, Vec3::MIN), |b, p| (b.0.min(p), b.1.max(p)));
                    spots.push(all);
                }
            }
        }
        let (g, pose) = (&c.body.grid, c.body.pose);
        // la sagoma fisica è più rozza del muro: se lì il muro non c'è, regge quello più vicino
        let near = |far: f32| -> Vec<usize> {
            let more = SOLE * far;
            let on = |p: Vec3| spots.iter().any(|s| p.cmpge(s.0 - more).all() && p.cmple(s.1 + more).all());
            g.solid().filter(|&i| on(pose.transform_point(g.center(g.cell_of(i))))).collect()
        };
        [1.0, 2.0, 4.0].into_iter().map(near).find(|on| !on.is_empty()).unwrap_or_default()
    }
    /// Quanta parte di un pezzo fermo dovrebbe cadere, e su quanti metri quadri posa.
    #[cfg(test)]
    pub(super) fn teeters(&self, c: &super::Chunk) -> (f32, f32, f32) {
        let on = self.soles(c);
        let area = on.len() as f32 * c.body.grid.size.powi(2);
        let f = super::truss::Truss::new(&Prop::resting(&c.body, on), &[]).fall(&Prop::resting(&c.body, vec![]));
        (f.cells.len() as f32 / c.body.grid.count as f32, f.load, area)
    }
    /// Il piede di un muro finito sotto terra si macina: il resto prosegue, più piano.
    pub(super) fn mince(&mut self, id: u32, out: &mut Out) {
        let Some(k) = self.chunks.iter().position(|c| c.body.id == id) else { return };
        let c = &self.chunks[k];
        let (pose, splits, main, given) = (c.body.pose, c.splits, c.main, c.given);
        let mut g = c.body.grid.clone();
        let at = |g: &super::voxel::Grid, i: usize| pose.transform_point(g.center(g.cell_of(i)));
        let (low, rest): (Vec<usize>, Vec<usize>) = g.solid().partition(|&i| {
            let p = at(&g, i);
            p.y < self.soil.at(p)
        });
        if low.is_empty() || rest.is_empty() {
            return;
        }
        let b = &self.phys.bodies[c.rb];
        let (com, vel, spin) = (b.center_of_mass(), b.linvel() * vec3(0.8, 0.6, 0.8), b.angvel() * 0.8);
        let mut parts = g.extract_parts(&rest);
        let stay;
        (g, stay) = self.whittle(k, &mut parts);
        let mid = low.iter().map(|&i| at(&g, i)).sum::<Vec3>() / low.len() as f32;
        out.ev.push(Ev::Fell { at: mid.with_y(self.soil.at(mid)), m: main, bulk: 0.6 });
        let first = self.chunks.len();
        for cells in parts {
            let mid = cells.iter().map(|&i| at(&g, i)).sum::<Vec3>() / cells.len() as f32;
            self.shard(&mut g, &cells, pose, (vel + spin.cross(mid - com), spin), splits, out);
        }
        low.iter().for_each(|&i| _ = g.remove(i));
        let id = stay.map(|(id, cells)| {
            let mid = cells.iter().map(|&i| at(&g, i)).sum::<Vec3>() / cells.len() as f32;
            self.resume(id, g, (vel + spin.cross(mid - com), spin), splits);
            id
        });
        let new = self.chunks.iter_mut().enumerate().filter(|(k, c)| *k >= first || Some(c.body.id) == id);
        new.for_each(|(_, c)| (c.numb, c.given) = (0.05, given));
    }
    fn give_way(&mut self, id: u32, f: super::truss::Fall, out: &mut Out) {
        let Some(k) = self.chunks.iter().position(|c| c.body.id == id) else { return };
        let c = &self.chunks[k];
        // se scende tutto intero e sotto non si schiaccia niente, rifarlo uguale scuoterebbe il mucchio e basta
        let (n, falls) = (c.body.grid.count, f.cells.len());
        if falls * 5 < n || f.crushed.is_empty() && falls * 5 > n * 4 {
            return;
        }
        let given = c.given + 1;
        let (pose, splits, main) = (c.body.pose, c.splits, c.main);
        let b = &self.phys.bodies[c.rb];
        let (com, vel, spin) = (b.center_of_mass(), b.linvel(), b.angvel());
        let mut g = c.body.grid.clone();
        let mid = |g: &super::voxel::Grid, i: usize| g.center(g.cell_of(i));
        // ciò che cede si sbriciola per tutto il suo spessore, non un filo: il resto deve poter scendere
        let weak: Vec<Vec3> = f.crushed.iter().map(|&i| mid(&g, i)).collect();
        let mut kind = vec![0u8; g.cells.len()];
        f.cells.iter().for_each(|&i| kind[i] = 1);
        for i in g.solid() {
            let p = mid(&g, i);
            if weak.iter().any(|w| w.distance_squared(p) < CRUSH * CRUSH) {
                kind[i] = 2;
            }
        }
        let [still, fall, dust] = [0, 1, 2].map(|k| g.solid().filter(|&i| kind[i] == k).collect::<Vec<_>>());
        let (mut parts, rubble) = (g.extract_parts(&still), g.grade(&dust, 2.4, |_| 0.5));
        parts.extend(g.extract_parts(&fall));
        let stay;
        (g, stay) = self.whittle(k, &mut parts);
        let at = match weak.is_empty() {
            true => com,
            false => pose.transform_point(weak.iter().sum::<Vec3>() / weak.len() as f32),
        };
        out.ev.push(Ev::Fell { at, m: main, bulk: 0.9 });
        out.ev.push(Ev::Sound(Snd::Fall(main), at, 0.9));
        for cells in rubble {
            let mid = cells.iter().map(|&i| pose.transform_point(mid(&g, i))).sum::<Vec3>() / cells.len() as f32;
            let go = (mid - com).with_y(0.0).normalize_or_zero() * (0.5 + 1.5 * self.rng.f());
            self.shard(&mut g, &cells, pose, (go, Vec3::ZERO), splits.saturating_add(1), out);
        }
        let first = self.chunks.len();
        for cells in parts {
            let mid = cells.iter().map(|&i| pose.transform_point(mid(&g, i))).sum::<Vec3>() / cells.len() as f32;
            self.shard(&mut g, &cells, pose, (vel + spin.cross(mid - com), spin), splits, out);
        }
        let id = stay.map(|(id, cells)| {
            let mid = cells.iter().map(|&i| pose.transform_point(mid(&g, i))).sum::<Vec3>() / cells.len() as f32;
            self.resume(id, g, (vel + spin.cross(mid - com), spin), splits);
            id
        });
        // appena nati si toccano ancora: non è un urto
        let new = self.chunks.iter_mut().enumerate().filter(|(k, c)| *k >= first || Some(c.body.id) == id);
        new.for_each(|(_, c)| (c.numb, c.given) = (0.1, given));
    }

    /// Il peso di ciò che cade su una struttura, o ci si appoggia, finisce nel suo conto: una torre addosso a una casa la
    /// butta giù, un mucchio di macerie sfonda un tetto. Una botta dura un istante e il muro intanto oscilla: conta la media su
    /// `SWING` secondi.
    pub(super) fn lean_on(&mut self) {
        let g0 = -self.phys.gravity.y;
        let mut new: Vec<(usize, Vec3, Vec3)> = vec![];
        for c in &self.chunks {
            let b = &self.phys.bodies[c.rb];
            let (mut on, mut all, mut over) = (vec![], 0.0, 0.0);
            for own in b.colliders() {
                for pair in self.phys.narrow_phase.contact_pairs_with(*own) {
                    let (sign, far) = if pair.collider1 == *own { (-1.0, pair.collider2) } else { (1.0, pair.collider1) };
                    let Some(co) = self.phys.colliders.get(far) else { continue };
                    if let Some(b) = co.parent() {
                        over += self.phys.bodies[b].mass();
                        continue;
                    }
                    if co.shape().as_trimesh().is_some() {
                        continue;
                    }
                    for m in pair.solver_manifolds() {
                        let push: f32 = m.points.iter().map(|p| p.data.impulse).sum();
                        let s = &m.data.solver_contacts;
                        if push <= 0.0 || s.is_empty() {
                            continue;
                        }
                        let at = s.iter().map(|s| m.data.solver_contact_world_points(s, &self.phys.bodies).0).sum::<Vec3>() / s.len() as f32;
                        let kg = push / DT / g0;
                        all += kg;
                        on.push((at, -m.data.normal * sign * kg, far));
                    }
                }
            }
            // due pezzi incastrati il motore li spinge con forze senza senso: più di quanto pesa, e di ciò che ha addosso, no
            let most = c.load.length().max(c.jolt.length()) * b.mass() / g0 + over;
            for (at, push, far) in on {
                let Some(w) = self.props.touched(at, 0.3).into_iter().find(|w| self.props[*w].collider == Some(far)) else { continue };
                new.push((w, at, push * (most / all).min(1.0)));
            }
        }
        let k = (DT / SWING).min(1.0);
        for p in self.props.iter_mut().filter(|p| !p.press.spots.is_empty()) {
            p.press.spots.values_mut().for_each(|s| s.1 *= 1.0 - k);
            p.press.spots.retain(|_, s| s.1.length() > 20.0);
        }
        for (w, at, push) in new {
            let p = &mut self.props[w];
            let (at, push) = (p.body.pose.inverse_transform_point(at), p.body.pose.rotation.inverse() * push * k);
            let s = p.press.spots.entry(at.floor().as_ivec3()).or_insert((at, Vec3::ZERO));
            let much = push.length() / (push.length() + s.1.length()).max(1e-3);
            *s = (s.0.lerp(at, much), s.1 + push);
        }
        for w in 0..self.props.len() {
            let p = &mut self.props[w].press;
            if p.spots.is_empty() {
                p.seen.clear();
                continue;
            }
            // si rifà il conto solo se il peso è cambiato, o si è spostato
            let all: f32 = p.spots.values().map(|s| s.1.length()).sum();
            let news: f32 = p.spots.iter().map(|(k, s)| (s.1.length() - p.seen.get(k).map_or(0.0, |v| v.length())).max(0.0)).sum();
            if all < HEAVY || news < 0.15 * all {
                continue;
            }
            p.seen = p.spots.iter().map(|(k, s)| (*k, s.1)).collect();
            let at = p.spots.values().max_by(|a, b| a.1.length().total_cmp(&b.1.length())).unwrap().0;
            let at = self.props[w].body.pose.transform_point(at);
            if self.props[w].built() {
                self.ask(w, at);
            }
        }
    }

    /// La sagoma fisica segue quella visibile.
    pub(super) fn sync_shape(&mut self, w: usize) {
        let prop = &mut self.props[w];
        let g = &mut prop.body.grid;
        let lost = g.lost();
        let Some(c) = prop.collider else { return };
        // si sveglia chi ci stava appoggiato, e nessun altro: un albero che brucia cambia forma di continuo, e svegliando
        // tutto ciò che ha intorno il mucchio ai suoi piedi non dormiva mai
        if !lost.is_empty() {
            let pairs = self.phys.narrow_phase.contact_pairs_with(c).filter(|p| p.has_any_active_contact());
            let on = pairs.map(|p| if p.collider1 == c { p.collider2 } else { p.collider1 });
            let on: Vec<_> = on.filter_map(|c| self.phys.colliders.get(c)?.parent()).collect();
            for b in on {
                self.phys.bodies[b].wake_up(true);
            }
        }
        if !lost.is_empty() && self.phys.colliders[c].shape().as_voxels().is_none() {
            match super::crash::planted(g) {
                Some(s) => self.phys.colliders[c].set_shape(s),
                None => _ = prop.collider.take().and_then(|c| self.phys.remove_collider(c)),
            }
            return;
        }
        if let Some(v) = prop.collider.and_then(|c| self.phys.colliders[c].shape_mut().as_voxels_mut()) {
            let wide = v.voxel_size().x > g.size * 1.5;
            for i in lost {
                if wide {
                    let c = g.cell_of(i as usize) / 2;
                    if !super::crash::stout(g, c) {
                        v.set_voxel(c, false);
                    }
                } else if g.cells[i as usize] == 0 {
                    v.set_voxel(g.cell_of(i as usize), false);
                }
            }
        }
    }
}
