//! Cosa cade quando si danneggia una struttura.
//!
//! I conti su una struttura intera costano fino a decine di millisecondi: farli nel passo del colpo dava uno scatto.
//! Qui partono su una copia, in un altro processore, e si leggono dopo un numero fisso di passi: il ritardo non si
//! vede, e non dipende dalla velocità del computer, quindi la stessa partita dà sempre lo stesso risultato.
use super::prop::Prop;
use super::voxel::mat;
use super::{Ev, Out, SCRAP, Snd, World};
use bevy::math::{Vec3, vec3};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};

/// Passi tra il colpo e il crollo, per le strutture normali e per quelle enormi.
const WAIT: u32 = 4;
const LONG: u32 = 12;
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

type Job = Box<dyn FnOnce() + Send>;
/// Il processore dei conti: uno solo, sempre acceso.
fn clerk() -> &'static Sender<Job> {
    static CLERK: OnceLock<Sender<Job>> = OnceLock::new();
    CLERK.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || rx.into_iter().for_each(|j| j()));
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
        v.more = !c.crushed.is_empty();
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
    /// Legge i conti arrivati a scadenza.
    pub(super) fn run_sums(&mut self, out: &mut Out) {
        while let Some(k) = self.sums.iter().position(|s| s.due <= self.tick) {
            let s = self.sums.remove(k);
            let Some(w) = self.props.iter().position(|p| p.body.id == s.id) else { continue };
            self.rule(w, s.at, s.end.into_inner().unwrap().recv().unwrap(), out);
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
