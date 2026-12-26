//! La carne colpita rientra, rimbalza e l'onda si allarga. La forma vera non cambia: a spostare la superficie
//! sono `skin.wesl` e `ink.wesl`, che ricevono da qui dove e quanto. Osso, pietra e metallo restano fermi.
use super::skin::{Ink, Skin};
use super::style::Nib;
use super::{Mats, View};
use crate::sim::Ev;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use std::collections::HashMap;

/// Quante botte si vedono insieme; oltre, la più vecchia lascia il posto.
pub const MAX: usize = 12;
/// Dopo quanti secondi l'onda è spenta.
const LIFE: f32 = 0.75;

#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct Dents {
    /// x quante sono.
    count: Vec4,
    /// Punto nel mondo; w secondi passati.
    at: [Vec4; MAX],
    /// Verso della botta; w profondità in metri.
    dir: [Vec4; MAX],
}

pub struct Dent {
    body: u32,
    /// Nello spazio del pezzo, così segue chi si muove.
    at: Vec3,
    dir: Vec3,
    deep: f32,
    age: f32,
}

pub fn update(
    time: Res<Time>,
    view: Res<View>,
    mats: Res<Mats>,
    nib: Res<Nib>,
    mut skins: ResMut<Assets<Skin>>,
    mut inks: ResMut<Assets<Ink>>,
    mut list: Local<Vec<Dent>>,
) {
    let had = !list.is_empty();
    for d in list.iter_mut() {
        d.age += time.delta_secs();
    }
    list.retain(|d| d.age < LIFE);
    let fresh = view.pending.iter().filter_map(|e| match e {
        Ev::Dent { body, at, dir, deep } => Some((*body, *at, *dir, *deep)),
        _ => None,
    });
    let fresh: Vec<_> = fresh.collect();
    if !had && fresh.is_empty() {
        return;
    }
    let poses: HashMap<u32, _> = view.sim.bodies().map(|b| (b.id, (b.prev, b.pose))).collect();
    for (body, at, dir, deep) in fresh {
        let Some((_, pose)) = poses.get(&body) else { continue };
        if list.len() == MAX {
            list.remove(0);
        }
        list.push(Dent {
            body,
            at: pose.inverse_transform_point(at),
            dir: pose.rotation.inverse() * dir,
            deep,
            age: 0.0,
        });
    }
    list.retain(|d| poses.contains_key(&d.body));
    let mut all = Dents { count: vec4(list.len() as f32, 0.0, 0.0, 0.0), ..default() };
    for (k, d) in list.iter().enumerate() {
        let (a, b) = &poses[&d.body];
        let at = a.transform_point(d.at).lerp(b.transform_point(d.at), view.alpha);
        all.at[k] = at.extend(d.age);
        all.dir[k] = (b.rotation * d.dir).extend(d.deep);
    }
    // le statue di sale non hanno carne che rientra
    if let Some(mut m) = skins.get_mut(&mats.0) {
        m.extension.dents = all;
    }
    if let Some(mut m) = inks.get_mut(&nib.0) {
        m.dents = all;
    }
}
