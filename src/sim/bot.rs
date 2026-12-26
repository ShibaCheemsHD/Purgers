//! Un giocatore automatico per le prove: corre dentro un nido, salta, scatta e usa tutte le armi, sempre in modo ripetibile.
use super::{Arm, Input, World, voxel::hash3};
use bevy::math::{IVec3, Vec2, Vec3, vec3};

/// Cosa preme al passo `t` chi assalta il nido `k`.
pub fn play(w: &mut World, k: usize, t: u32, seed: i32) -> Input {
    // un numero fra 0 e 1 che cambia ogni `every` passi
    let h = |s: i32, every: u32| hash3(IVec3::new((t / every) as i32, k as i32, 1), (seed * 31 + s) as u32);
    let p = w.players[0].pos;
    let eye = p + Vec3::Y * 1.62;
    let near = |v: &mut dyn Iterator<Item = Vec3>| v.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
    // gira di stanza in stanza, un quarto di minuto per una
    let plan = &w.nests[k].plan;
    let stop = plan.rooms[(t / 900 + seed as u32) as usize % plan.rooms.len()].at;
    let spot = w.nests[k].at + vec3(stop.x, 0.0, stop.y);
    w.beacon = Some(spot);
    let nest = &w.nests[k];
    let foe = near(&mut w.pack.iter().map(|f| f.center()).chain(w.hoard.iter().map(|h| h.center())));
    let loom = near(&mut nest.looms.iter().filter(|s| s.alive).map(|s| s.center()));
    let goal = w.paths.way(p, spot, w.players.len());
    // un po' ai nemici, un po' ai telai, un po' dove capita: terreno, volta, costole
    let any = p + vec3(h(4, 20) * 8.0 - 4.0, h(14, 20) * 4.0 - 0.5, h(5, 20) * 8.0 - 4.0);
    let to = match h(3, 40) {
        r if r < 0.35 => foe,
        r if r < 0.7 => loom,
        _ => None,
    };
    let ray_d = (to.unwrap_or(any) - eye).normalize_or(Vec3::NEG_Z);
    let yaw = (-ray_d.x).atan2(-ray_d.z);
    let d = vec3(goal.x - p.x, 0.0, goal.z - p.z).normalize_or_zero();
    let (s, c) = yaw.sin_cos();
    let arm = Arm::KIT[(h(6, 150) * 2.99) as usize];
    let blade = arm == Arm::Scraper;
    // ogni tanto un miracolo: si tiene la Chiodatrice per mezzo secondo e a metà si preme
    let nail = h(15, 30) < 0.12;
    Input {
        mv: Vec2::new(d.x * c - d.z * s, -d.x * s - d.z * c),
        yaw,
        pitch: ray_d.y.asin(),
        jump: h(8, 1) < 0.02,
        sprint: h(7, 60) < 0.5,
        aim: !blade && h(13, 80) < 0.3,
        fire: if nail { t % 30 == 15 } else { h(11, 30) < 0.85 },
        heavy: blade && h(12, 60) < 0.4,
        reload: h(10, 1) < 0.004,
        dash: h(9, 1) < 0.01,
        hand: false,
        nail,
        digit: if t % 30 == 5 { 1 + (h(16, 30) * 3.99) as u8 } else { 0 },
        arm,
        ray_o: eye,
        ray_d,
    }
}
