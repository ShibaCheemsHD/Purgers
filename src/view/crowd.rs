//! `--prova folla [--bioma campagna|foresta|borgo] [--nemici n] [--tappa secondi] [--dettaglio 0..2]`: misura quanto corre il gioco con tanti nemici addosso, in tempo vero e senza salvare immagini.
//!
//! Va a tappe: prima cresce il numero dei nemici, poi, con lo stesso numero, si spegne una cosa alla volta. La differenza
//! tra due tappe dice quanto pesa quella cosa. I numeri finiscono in `purgers-prestazioni.txt`, accanto al gioco.
//! Senza bioma si sta in un nido solo; col bioma in una zona intera (`--seme`), e il file prende anche il suo nome.
use super::opts::Opts;
use super::pace::Pace;
use super::skin::Ink;
use super::{Cam, Look, View, warm};
use crate::sim::nest::Kind;
use crate::sim::{Arm, Input, Mode, World as Sim};
use bevy::camera::visibility::Visibility;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
enum Off {
    Nothing,
    Suns,
    Pen,
    Smooth,
    World,
    Skins,
    Rough,
}
/// Quanti nemici rispetto a quelli chiesti, cosa si spegne, e come si chiama la tappa nel registro.
const LEGS: [(f32, Off, &str); 11] = [
    (0.0, Off::Nothing, "nessun nemico"),
    (0.33, Off::Nothing, "un terzo"),
    (1.0, Off::Nothing, "tutti"),
    (2.0, Off::Nothing, "il doppio"),
    (1.0, Off::Nothing, "tutti, di nuovo"),
    (1.0, Off::Suns, "senza ombre"),
    (1.0, Off::Pen, "senza contorni neri"),
    (1.0, Off::Smooth, "senza bordi morbidi (MSAA)"),
    (1.0, Off::Rough, "dettaglio basso"),
    (1.0, Off::World, "mondo fermo"),
    (1.0, Off::Skins, "mondo fermo e superfici ferme"),
];
/// Con `--alterna`: quanti nemici, con che quota delle righe (`tier::SHARE`), e se la pelle ha ancora tutti i rami
/// (`tier::WHOLE`). A turno nello stesso combattimento, perché da un giro all'altro i numeri ballano anche del 30 per cento secondo
/// cosa fanno gli altri programmi.
const TURNS: [(f32, u32, bool, &str); 16] = [
    (1.0, 85, false, "tutti, 85% 1"),
    (1.0, 85, true, "tutti, 85% colore prima 1"),
    (1.0, 85, false, "tutti, 85% 2"),
    (1.0, 85, true, "tutti, 85% colore prima 2"),
    (1.0, 85, false, "tutti, 85% 3"),
    (1.0, 85, true, "tutti, 85% colore prima 3"),
    (1.0, 100, false, "tutti, intero 1"),
    (1.0, 100, true, "tutti, intero colore prima 1"),
    (1.0, 100, false, "tutti, intero 2"),
    (2.0, 85, false, "doppio, 85% 1"),
    (2.0, 85, true, "doppio, 85% colore prima 1"),
    (2.0, 85, false, "doppio, 85% 2"),
    (2.0, 85, true, "doppio, 85% colore prima 2"),
    (0.0, 85, false, "quiete, 85%"),
    (0.0, 85, true, "quiete, 85% colore prima"),
    (0.0, 100, false, "quiete, intero"),
];
/// Il bioma chiesto, se c'è.
pub(super) fn biome() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--bioma").and_then(|i| a.get(i + 1).cloned())
}
/// Un numero scritto dopo il suo nome, all'avvio.
pub(super) fn asked(name: &str, usual: f32) -> f32 {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(usual)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, start)
        .add_systems(PreUpdate, drive.after(bevy::input::InputSystems).before(super::flow::run));
}

pub(super) fn start(mut v: ResMut<View>, mut l: ResMut<Look>, mut opts: ResMut<Opts>) {
    l.grabbed = true;
    l.help = false;
    // il monitor non deve frenare la misura
    opts.put("sincronia", 0);
    opts.put("dettaglio", asked("--dettaglio", 1.0) as i32);
    if biome().is_some() {
        let stop = std::sync::atomic::AtomicBool::new(false);
        let sim = Sim::shift(super::prova::zone(), 1, &stop).unwrap();
        v.enter_baked(super::load::bake(sim, default(), &stop).unwrap());
        return;
    }
    let mut sim = Sim::new(1);
    sim.clear();
    sim.spawn_nest(Kind::Womb, Vec3::ZERO, Vec3::Z);
    let p = sim.nests[0].plan.rooms[4].at;
    sim.players[0].pos = sim.soil.on(vec3(p.x, 0.0, p.y));
    sim.players[0].prev = sim.players[0].pos;
    v.enter(sim);
    v.warm = warm();
}

fn drive(
    mut cmd: Commands,
    mut v: ResMut<View>,
    mut l: ResMut<Look>,
    mut pace: ResMut<Pace>,
    mut opts: ResMut<Opts>,
    time: Res<Time<Real>>,
    cam: Single<Entity, With<Cam>>,
    mut suns: Query<&mut DirectionalLight>,
    mut lines: Query<&mut Visibility, With<MeshMaterial3d<Ink>>>,
    mut exit: MessageWriter<AppExit>,
    mut clock: Local<(f32, usize, u32)>,
) {
    let (now, leg, n) = &mut *clock;
    // il primo caricamento non conta
    if *n < asked("--avvio", if biome().is_some() { 240.0 } else { 30.0 }) as u32 {
        if *n == 0 && biome().is_some() {
            // un posto fitto della zona, ad altezza d'occhio
            let (eye, dir) = super::prova::stops(&v.sim, &super::prova::zone())[0];
            let p = v.sim.soil.on(eye);
            let me = &mut v.sim.players[0];
            (me.pos, me.prev, me.drop, me.vel) = (p, p, false, Vec3::ZERO);
            (l.yaw, l.pitch) = ((-dir.x).atan2(-dir.z), -0.12);
        }
        *n += 1;
        return;
    }
    *now += time.delta_secs().min(0.25);
    let next = (*now / asked("--tappa", 9.0)) as usize;
    let turns = std::env::args().any(|a| a == "--alterna");
    if next >= if turns { TURNS.len() } else { LEGS.len() } {
        #[cfg(feature = "misura")]
        crate::trace::turn(&pace.leg);
        exit.write(AppExit::Success);
        return;
    }
    let (share, off, name) = if turns {
        let (share, rows, whole, name) = TURNS[next];
        super::tier::WHOLE.store(whole, std::sync::atomic::Ordering::Relaxed);
        super::tier::SHARE.store(rows, std::sync::atomic::Ordering::Relaxed);
        (share, Off::Nothing, name)
    } else {
        LEGS[next]
    };
    let many = (share * asked("--nemici", 30.0)).round() as usize;
    if next != *leg || pace.leg.is_empty() {
        #[cfg(feature = "misura")]
        crate::trace::turn(if pace.leg.is_empty() { "caricamento" } else { pace.leg });
        *leg = next;
        pace.leg = name;
        pace.stop = (off == Off::World || off == Off::Skins, off == Off::Skins);
        opts.put("dettaglio", if off == Off::Rough { 0 } else { asked("--dettaglio", 1.0) as i32 });
        opts.put("ombre", (off != Off::Suns) as i32);
        for mut s in &mut suns {
            // il controluce non ne ha mai
            if s.illuminance > 0.0 && s.shadow_depth_bias == super::BIAS {
                s.shadow_maps_enabled = off != Off::Suns;
            }
        }
        cmd.entity(*cam).insert(if off == Off::Smooth { Msaa::Off } else { super::tier::tier(&opts).msaa });
    }
    let show = if off == Off::Pen { Visibility::Hidden } else { Visibility::Inherited };
    lines.iter_mut().for_each(|mut v| _ = v.set_if_neq(show));

    let sim = &mut v.sim;
    let here = sim.players[0].pos;
    sim.players[0].hp = 100.0;
    while !pace.stop.0 && sim.foes_alive() < many {
        let k = sim.foes_alive();
        let a = (k as f32 * 0.618 + *now).fract() * TAU;
        let p = sim.soil.on(here + vec3(a.cos(), 0.0, a.sin()) * (6.0 + (k % 6) as f32 * 1.5 + k as f32 * 0.06));
        match k % 15 {
            0 => sim.spawn_hoarder(p, a, Mode::Fight),
            1..=4 => sim.spawn_flayed(p, a, Mode::Fight),
            _ => _ = sim.spawn_flea(p, a, Mode::Fight),
        }
    }
    while sim.foes_alive() > many && sim.fleas.pop().is_some() || sim.foes_alive() > many && sim.pack.pop().is_some() {}
    // guarda chi ha addosso e spara a raffiche, girando piano
    let c = sim.fleas.iter().map(|f| f.pos).chain(sim.pack.iter().map(|f| f.pos));
    let to = c.min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))).unwrap_or(here - Vec3::Z) - here;
    let want = (-to.x).atan2(-to.z);
    l.yaw += ((want - l.yaw + PI).rem_euclid(TAU) - PI) * (time.delta_secs() * 3.0).min(1.0);
    l.pitch = -0.12;
    l.arm = Arm::Boiler;
    let fire = many > 0 && *now % 1.6 < 0.9;
    l.cmd = Input { fire, mv: Vec2::new((*now * 0.7).sin(), 0.0) * 0.6, ..default() };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{scape::Biome, shift::Zone};

    /// Lo stesso combattimento della prova `folla`, senza disegnarlo: quali passi sono lenti, e di chi è la colpa.
    /// `cargo test --release passi_lenti -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn passi_lenti() {
        let z = Zone::of(3, Biome::Fields);
        let mut w = Sim::shift(z.clone(), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        let (eye, dir) = super::super::prova::stops(&w, &z)[0];
        let p = w.soil.on(eye);
        let me = &mut w.players[0];
        (me.pos, me.prev, me.drop, me.vel) = (p, p, false, Vec3::ZERO);
        let (mut yaw, dt): (f32, f32) = ((-dir.x).atan2(-dir.z), 1.0 / 60.0);
        // le superfici, come le prepara il caricamento e come le rifà il gioco
        let pool = bevy::tasks::ComputeTaskPool::get_or_init(Default::default);
        let (mut shapes, mut known) = default();
        let far = rapier3d::prelude::Pose::from_translation(Vec3::Y * -20.0);
        let kinds = w.breeds.iter().flatten().flat_map(|k| k.grids()).chain(crate::sim::flea::shapes()).cloned().zip(500..);
        let extra: Vec<_> = kinds.map(|(g, k)| crate::sim::Body::new(u32::MAX - k, g, far)).collect();
        super::super::mesh::refresh(super::super::warm().iter().chain(&extra).chain(w.movers()), &mut shapes, &mut known, 0.0, pool);
        let (t, mut n) = (std::time::Instant::now(), 0);
        for _ in 0..200 {
            n += w.props.iter().filter(|p| {
                let b = &p.body;
                let r = b.grid.dims.as_vec3().length() * b.grid.size * 0.5;
                b.grid.twin().is_none() || b.pose.translation.distance(eye) - r < (35.0 + r * 90.0).min(400.0)
            }).count();
        }
        println!("passi: strutture {}, vicine {}, {:.3} ms a giro", w.props.len(), n / 200, t.elapsed().as_secs_f32() * 5.0);
        let (mut slow, mut spent, mut skins) = (0, vec![], vec![]);
        let begun = std::time::Instant::now();
        for k in 0..2400 {
            // al passo del gioco: chi calcola in sottofondo ha lo stesso tempo che avrebbe lì
            std::thread::sleep((std::time::Duration::from_secs_f32(k as f32 * dt)).saturating_sub(begun.elapsed()));
            let now = k as f32 * dt;
            let many = [0, 10, 30, 60, 30][(k / 480) as usize];
            let here = w.players[0].pos;
            w.players[0].hp = 100.0;
            while w.foes_alive() < many {
                let k = w.foes_alive();
                let a = (k as f32 * 0.618 + now).fract() * TAU;
                let p = w.soil.on(here + vec3(a.cos(), 0.0, a.sin()) * (6.0 + (k % 6) as f32 * 1.5 + k as f32 * 0.06));
                match k % 15 {
                    0 => w.spawn_hoarder(p, a, Mode::Fight),
                    1..=4 => w.spawn_flayed(p, a, Mode::Fight),
                    _ => _ = w.spawn_flea(p, a, Mode::Fight),
                }
            }
            while w.foes_alive() > many && w.fleas.pop().is_some() || w.foes_alive() > many && w.pack.pop().is_some() {}
            let c = w.fleas.iter().map(|f| f.pos).chain(w.pack.iter().map(|f| f.pos));
            let to = c.min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))).unwrap_or(here - Vec3::Z) - here;
            yaw += (((-to.x).atan2(-to.z) - yaw + PI).rem_euclid(TAU) - PI) * (dt * 3.0).min(1.0);
            let fire = many > 0 && now % 1.6 < 0.9;
            let ray_o = here + Vec3::Y * 1.6;
            let ray_d = (to + here + Vec3::Y * 0.7 - ray_o).normalize_or(Vec3::NEG_Z);
            let from = std::time::Instant::now();
            w.step(&[Input { fire, arm: Arm::Boiler, ray_o, ray_d, mv: Vec2::new((now * 0.7).sin(), 0.0) * 0.6, yaw, pitch: -0.12, ..default() }]);
            spent.push(from.elapsed().as_secs_f32() * 1e3);
            let from = std::time::Instant::now();
            super::super::mesh::refresh(w.movers(), &mut shapes, &mut known, w.time, pool);
            skins.push(from.elapsed().as_secs_f32() * 1e3);
            if from.elapsed().as_millis() > 12 {
                crate::diary::note(format!("LENTE superfici: {} ms", from.elapsed().as_millis()));
            }
            for n in crate::diary::notes() {
                slow += 1;
                println!("{now:5.2} s, {} nemici, {} pezzi: {n}", w.foes_alive(), w.chunks.len());
            }
        }
        for (name, all) in [("passo", &spent), ("superfici", &skins)] {
            for (leg, n) in all.chunks(480).zip([0, 10, 30, 60, 30]) {
                let mut leg = leg.to_vec();
                leg.sort_by(f32::total_cmp);
                let mean = leg.iter().sum::<f32>() / leg.len() as f32;
                println!("{name}, {n} nemici: media {mean:.2} ms, metà sotto {:.2}, uno su cento sopra {:.2}", leg[240], leg[475]);
            }
        }
        println!("{slow} passi lenti");
    }
}
