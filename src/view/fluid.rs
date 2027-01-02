//! Le forme che cambiano a ogni fotogramma: i foglietti degli effetti e i corvi.
//!
//! Rimettere una mesh in `Assets<Mesh>` costa molto più dei suoi vertici: il motore libera e ricrea lo spazio sulla scheda
//! (1,5-2 ms a fotogramma sulla 4070) e ogni materiale ripassa tutte le cose in scena per vedere a chi è cambiata la forma.
//! Qui la mesh resta quella, e si riscrivono solo i vertici nel posto che ha già. Si rimette solo quando cambia misura.
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems, mesh::allocator::MeshAllocator, renderer::RenderQueue};

#[derive(Resource, Default)]
pub struct Fluid {
    /// Quanti vertici ha la mesh che sta sulla scheda.
    size: HashMap<AssetId<Mesh>, usize>,
    /// I vertici di questo fotogramma, e quanti sono.
    fresh: HashMap<AssetId<Mesh>, (usize, Vec<u8>)>,
}
impl Fluid {
    /// Dà a `h` la forma `m`. A pari numero di vertici gli indici devono essere sempre gli stessi.
    pub fn pour(&mut self, meshes: &mut Assets<Mesh>, h: &Handle<Mesh>, m: Mesh) {
        let n = m.count_vertices();
        if self.size.insert(h.id(), n) == Some(n) {
            self.fresh.insert(h.id(), (n, m.create_packed_vertex_buffer_data()));
        } else {
            self.fresh.remove(&h.id());
            _ = meshes.insert(h, m);
        }
    }
}

/// Quello che si porta dall'altra parte.
#[derive(Resource, Default)]
struct Poured(HashMap<AssetId<Mesh>, (usize, Vec<u8>)>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Fluid>();
    if super::prova::tally() {
        app.add_systems(Last, count);
    }
    let Some(app) = app.get_sub_app_mut(RenderApp) else { return };
    app.init_resource::<Poured>()
        .add_systems(ExtractSchedule, carry)
        // dopo che le mesh nuove hanno trovato posto
        .add_systems(Render, write.in_set(RenderSystems::PrepareResources));
}

fn carry(mut main: ResMut<MainWorld>, mut to: ResMut<Poured>) {
    // ciò che non si è potuto scrivere è già vecchio
    to.0 = std::mem::take(&mut main.resource_mut::<Fluid>().fresh);
}

fn write(mut from: ResMut<Poured>, all: Res<MeshAllocator>, queue: Res<RenderQueue>) {
    for (id, (n, data)) in from.0.drain() {
        let Some(s) = all.mesh_vertex_slice(&id) else { continue };
        if s.range.len() == n {
            queue.write_buffer(s.buffer, s.range.start as u64 * (data.len() / n) as u64, &data);
        }
    }
}

/// Quante mesh si toccano a ogni fotogramma: in quiete devono essere zero.
fn count(mut all: MessageReader<AssetEvent<Mesh>>) {
    let (mut new, mut old, mut gone) = (0, 0, 0);
    for e in all.read() {
        match e {
            AssetEvent::Added { .. } => new += 1,
            AssetEvent::Modified { .. } => old += 1,
            AssetEvent::Removed { .. } => gone += 1,
            _ => {}
        }
    }
    if new + old + gone > 0 {
        eprintln!("mesh: nuove {new}, toccate {old}, tolte {gone}");
    }
}
