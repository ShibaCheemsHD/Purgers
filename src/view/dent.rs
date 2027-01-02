//! La carne colpita rientra, rimbalza e l'onda si allarga. La forma vera non cambia: a spostare la superficie
//! sono `skin.wesl` e `ink.wesl`, che ricevono da qui dove e quanto. Osso, pietra e metallo restano fermi.
use super::View;
use crate::sim::Ev;
use bevy::prelude::*;
use bevy::asset::uuid_handle;
use bevy::render::storage::ShaderBuffer;
use std::collections::HashMap;

/// Quante botte si vedono insieme; oltre, la più vecchia lascia il posto.
pub const MAX: usize = 12;
/// Dopo quanti secondi l'onda è spenta.
const LIFE: f32 = 0.75;

/// Quante sono, dove (w secondi passati), e il verso della botta (w metri di profondità): vedi `Dents` in `skin.wesl`.
type Dents = [Vec4; 1 + 2 * MAX];
/// Le botte di adesso, e nessuna. Stanno in un posto a parte e non nel materiale: cambiare il materiale fa rimandare alla
/// scheda video ogni cosa che lo porta, cioè tutta la scena, a ogni fotogramma.
pub const LIVE: Handle<ShaderBuffer> = uuid_handle!("7c1f3a52-6a0e-4d7b-9a57-0d1f6be0a120");
pub const NONE: Handle<ShaderBuffer> = uuid_handle!("7c1f3a52-6a0e-4d7b-9a57-0d1f6be0a121");
fn sheet(all: &Dents) -> ShaderBuffer {
    ShaderBuffer::new(all.map(|v| v.to_array()).to_vec(), default())
}
pub fn start(mut buffers: ResMut<Assets<ShaderBuffer>>) {
    for h in [LIVE, NONE] {
        _ = buffers.insert(&h, sheet(&[Vec4::ZERO; 1 + 2 * MAX]));
    }
    _ = buffers.insert(&super::skin::MOOD, super::skin::Mood::default().sheet());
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
    mut buffers: ResMut<Assets<ShaderBuffer>>,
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
    let hurt: Vec<u32> = list.iter().map(|d| d.body).chain(fresh.iter().map(|f| f.0)).collect();
    let poses: HashMap<u32, _> = view.sim.bodies().filter(|b| hurt.contains(&b.id)).map(|b| (b.id, (b.prev, b.pose))).collect();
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
    let mut all = [Vec4::ZERO; 1 + 2 * MAX];
    all[0].x = list.len() as f32;
    for (k, d) in list.iter().enumerate() {
        let (a, b) = &poses[&d.body];
        let at = a.transform_point(d.at).lerp(b.transform_point(d.at), view.alpha);
        all[1 + k] = at.extend(d.age);
        all[1 + MAX + k] = (b.rotation * d.dir).extend(d.deep);
    }
    // le statue di sale non hanno carne che rientra: il loro materiale legge `NONE`
    _ = buffers.insert(&LIVE, sheet(&all));
}
