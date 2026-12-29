//! Le versioni più fini di case, chiese e fienili pesano due terzi del totale e servono solo a pochi metri: ora che ogni
//! edificio è diverso, tenerle tutte riempirebbe la scheda video. Si fanno in sottofondo quando ci si avvicina, e si
//! buttano quando ci si è allontanati da un po'. Intanto si vede la versione subito più leggera.
use super::mesh::Fresh;
use super::thin::{self, Coat};
use super::{Mats, View, dress};
use crate::sim::Body;
use crate::sim::flora::Kind;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, TaskPool, futures::check_ready};

/// Quante versioni, dalla più fine, si fanno solo da vicino.
const SPUN: usize = 2;
/// Da quanto lontano, in metri dal bordo, si comincia a prepararle: la seconda serve a undici.
const NEAR: f32 = 28.0;
/// Per quanti secondi restano dopo che ci si è allontanati, e quante alla volta si preparano.
const STAY: f32 = 20.0;
const AT_ONCE: usize = 2;

type Made = [Option<Mesh>; SPUN];
pub enum Fine {
    Busy(Task<Made>),
    /// La vecchia, da rimettere, e quando è servita l'ultima volta.
    Ready(Coat, f32),
}

/// Toglie le versioni che si faranno da vicino. Quella che resta fa da più fine.
pub fn spare(f: &mut Fresh) {
    if f.mesh.is_some() && f.less[SPUN - 1].is_some() {
        f.mesh = f.less[SPUN - 1].take();
        f.less[..SPUN - 1].iter_mut().for_each(|m| *m = None);
    }
}

/// Prepara, mette e toglie le versioni fini attorno a `eye`. `zoom` come in `sync`: chi mira vede da più vicino.
pub fn tend(cmd: &mut Commands, view: &mut View, mats: &Mats, meshes: &mut Assets<Mesh>, eye: Vec3, zoom: f32, now: f32) {
    let mut want: Vec<(f32, usize, &Body)> = vec![];
    for b in view.sim.props.iter().map(|p| &p.body) {
        let g = &b.grid;
        let half = g.dims.as_vec3() * g.size * 0.5;
        let mid = b.pose.transform_point(g.origin + half);
        // dal bordo del rettangolo a terra, non dal centro: una chiesa è lunga venti metri
        let away = (mid.distance(eye) - half.xz().length()) * zoom;
        let Some(t) = g.twin().filter(|_| away < NEAR) else { continue };
        if view.twins.contains_key(&(t, 0)) && Kind::of(g).is_some_and(|k| k.0.own()) {
            want.push((away, t, b));
        }
    }
    want.sort_by(|a, b| a.0.total_cmp(&b.0));
    let close: HashSet<usize> = want.iter().map(|w| w.1).collect();
    let mut busy = view.fine.values().filter(|f| matches!(f, Fine::Busy(_))).count();
    for (_, t, b) in &want {
        if busy >= AT_ONCE || view.fine.contains_key(t) {
            continue;
        }
        let Some(who) = dress::suited(&b.grid) else { continue };
        let g = b.grid.clone();
        let task = async move {
            let (_, first, mut less) = dress::wear(&g, who, None).swap_remove(0);
            let mut first = Some(first);
            std::array::from_fn(|k| first.take().unwrap_or_else(|| less[k - 1].take()))
        };
        view.fine.insert(*t, Fine::Busy(AsyncComputeTaskPool::get_or_init(TaskPool::default).spawn(task)));
        busy += 1;
    }
    let mut turned: Vec<(usize, Coat)> = vec![];
    view.fine.retain(|t, f| match f {
        Fine::Busy(task) => {
            let Some(made) = check_ready(task) else { return true };
            let Some(old) = view.twins.get(&(*t, 0)).cloned() else { return false };
            let mut new = old.clone();
            new.0[SPUN] = old.0[0].clone();
            for (k, m) in made.into_iter().enumerate() {
                new.0[k] = m.map(|m| meshes.add(m));
            }
            // la più fine non può mancare: è quella su cui ripiegano le altre
            if new.0[0].is_none() {
                return false;
            }
            turned.push((*t, new));
            *f = Fine::Ready(old, now);
            true
        }
        Fine::Ready(old, last) => {
            if close.contains(t) {
                *last = now;
            }
            let keep = now - *last < STAY;
            if !keep {
                turned.push((*t, old.clone()));
            }
            keep
        }
    });
    if turned.is_empty() {
        return;
    }
    for b in view.sim.props.iter().map(|p| &p.body) {
        let Some((_, coat)) = b.grid.twin().and_then(|t| turned.iter().find(|x| x.0 == t)) else { continue };
        let Some(s) = view.shown.get_mut(&b.id) else { continue };
        if let Some(p) = s.parts.get_mut(&(0, false)) {
            p.coat = coat.clone();
            p.wear(cmd, thin::small(b.grid.size), false, s.root, &mats.3);
        }
    }
    for (t, coat) in turned {
        view.twins.insert((t, 0), coat);
    }
}
