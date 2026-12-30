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
    let throat = near(&mut nest.throats.iter().filter(|s| s.alive).map(|s| s.center()));
    let goal = w.paths.way(&w.soil, p, spot, w.players.len());
    // un po' ai nemici, un po' alle gole, un po' dove capita: terreno, volta, costole
    let any = p + vec3(h(4, 20) * 8.0 - 4.0, h(14, 20) * 4.0 - 0.5, h(5, 20) * 8.0 - 4.0);
    let to = match h(3, 40) {
        r if r < 0.35 => foe,
        r if r < 0.7 => throat,
        _ => None,
    };
    let ray_d = (to.unwrap_or(any) - eye).normalize_or(Vec3::NEG_Z);
    let yaw = (-ray_d.x).atan2(-ray_d.z);
    let d = vec3(goal.x - p.x, 0.0, goal.z - p.z).normalize_or_zero();
    let (s, c) = yaw.sin_cos();
    let arm = Arm::KIT[(h(6, 150) * 2.99) as usize];
    let blade = arm == Arm::Scraper;
    // ogni tanto un miracolo: si entra nel lancio, se ne sceglie uno dei quattro e poco dopo si clicca
    let (beat, wonder) = (t % 60, h(15, 60) < 0.2);
    let ring = wonder && beat < 50;
    let cast = ring && beat == 28 + (h(17, 60) * 14.0) as u32;
    // mal ridotto si ferma a bendarsi, e finché avvolge non fa altro
    let me = &w.players[0];
    let sore = me.hp < 45.0 && me.hurt.gauze > 0;
    let still = me.hurt.mend.is_some();
    Input {
        mv: Vec2::new(d.x * c - d.z * s, -d.x * s - d.z * c),
        yaw,
        pitch: ray_d.y.asin(),
        jump: h(8, 1) < 0.02,
        sprint: h(7, 60) < 0.5,
        aim: !ring && !blade && h(13, 80) < 0.3,
        fire: !still && if ring { cast } else { h(11, 30) < 0.85 },
        mend: sore && h(21, 1) < 0.05,
        right: !ring && h(16, 90) < 0.1,
        heavy: !still && blade && h(12, 60) < 0.4,
        reload: h(10, 1) < 0.004,
        dash: !still && h(9, 1) < 0.01,
        up: h(22, 40) < 0.2,
        wings: false,
        hand: h(19, 1) < 0.02,
        call: h(20, 1) < 0.002,
        halo: !still && wonder && beat == 0,
        digit: if beat == 5 { 1 + (h(18, 60) * 3.99) as u8 } else { 0 },
        turn: (beat == 12 && h(14, 60) < 0.3) as i8,
        arm,
        ray_o: eye,
        ray_d,
    }
}
