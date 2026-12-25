//! Prove automatiche con immagini: `purgers --prova gamba cartella`.
//! Un copione muove lo sguardo e spara; a tempi fissati salva lo schermo.
use super::{Look, View};
use crate::sim::demon::Mode;
use crate::sim::flayed::Bit;
use crate::sim::model::P;
use crate::sim::voxel::hash3;
use crate::sim::{Arm, BURST, FLAME, Input, Out, SLUG, World as Sim};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::WindowResolution;
use std::time::Duration;

#[derive(Resource)]
pub struct Script {
    name: String,
    dir: String,
    frame: u32,
    shots: Vec<u32>,
    end: u32,
}

/// Stile chiesto con `--stile n`, per le prove; altrimenti il primo nuovo.
pub fn style() -> super::style::Style {
    let a: Vec<String> = std::env::args().collect();
    let n = a.iter().position(|x| x == "--stile").and_then(|i| a.get(i + 1)?.parse().ok());
    super::style::Style(n.unwrap_or(7).min(super::style::NAMES.len() - 1))
}

/// Forza del tratto, `--tratto n`.
pub fn pen() -> super::style::Pen {
    let a: Vec<String> = std::env::args().collect();
    let n = a.iter().position(|x| x == "--tratto").and_then(|i| a.get(i + 1)?.parse().ok());
    super::style::Pen(n.unwrap_or(1).min(super::style::PENS.len() - 1))
}

/// Finestra; `--righe n` la rimpicciolisce per immagini di controllo più veloci.
pub fn size() -> WindowResolution {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.iter().position(|x| x == "--righe").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(900);
    WindowResolution::new(n * 16 / 9, n)
}

pub fn from_args() -> Option<Script> {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|x| x == "--prova")?;
    let name = a.get(i + 1)?.clone();
    let dir = a.get(i + 2).cloned().unwrap_or(".".into());
    let shots: Vec<u32> = match name.as_str() {
        "vista" => vec![32, 60],
        "gamba" => vec![52, 75, 110, 200, 330],
        "carica" => vec![70, 92, 110, 140, 260],
        "braccio" => vec![50, 62, 80, 110],
        "testa" => vec![70, 100, 160, 320],
        "nucleo" => vec![100, 300, 345, 480],
        "muro" => vec![60, 130, 190, 330],
        "sfonda" => vec![70, 118, 130, 190],
        "stile" => vec![48, 60, 66, 72, 78, 200, 206],
        "cede" => (40..260).step_by(10).collect(),
        // la camera gira piano: due fotogrammi vicini a tre distanze, per misurare lo sfarfallio
        "giro" => vec![60, 61, 62, 63, 90, 91, 92, 93, 120, 121, 122, 123],
        "angelo" => vec![60, 66, 72, 78],
        "campo" => vec![40, 46],
        "quadro" => vec![44, 50, 56, 62],
        // fermo, raffica addosso, esplosivo, subito dopo
        "effetti" => vec![4, 9, 21],
        // i punti deboli da vicino: scorticato, rigattiere, portale
        "pustole" => vec![6, 9, 12],
        "rotture" => vec![50, 100, 108, 114, 150],
        "crolli" => vec![60, 130, 220, 226],
        "sabbia" => vec![60, 100],
        "rogo" => vec![70, 130, 200],
        "scorticato" => vec![48, 54, 60, 66, 72],
        "corsa" => (60..150).step_by(6).collect(),
        "moncone" => (70..220).step_by(10).collect(),
        "branco" => (60..200).step_by(10).collect(),
        "pulce" => vec![48, 54, 60, 66, 72],
        "sciame" => vec![150, 180, 210, 240, 270, 296, 310, 330],
        "rito" => vec![130, 240, 300, 360, 400],
        "portale" => {
            vec![60, 80, 100, 120, 140, 160, 178, 186, 200, 262]
        }
        "scoppio" => vec![34, 60, 74, 88, 98, 108, 112, 116, 120, 126, 132, 140],
        "palo" => (70..150).step_by(7).collect(),
        "rigattiere" => vec![48, 54, 60, 66, 72, 78],
        "raccolta" => (40..300).step_by(10).collect(),
        "corazza" => vec![48, 54, 60, 66, 72, 110, 140, 160, 180, 200, 220, 240],
        _ => vec![30],
    };
    let end = shots.last().unwrap() + 8;
    Some(Script { name, dir, frame: 0, shots, end })
}

pub fn plugin(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(Startup, |s: Res<Script>, mut v: ResMut<View>, mut l: ResMut<Look>| {
            l.grabbed = true;
            l.help = s.name == "vista";
            // le prove sul demone hanno il loro mondo, senza campo prova
            if !matches!(
                s.name.as_str(),
                "campo" | "quadro" | "effetti" | "rotture" | "crolli" | "sabbia" | "raccolta" | "corazza"
            ) {
                v.sim = Sim::new(Mode::Dummy, 1);
            }
            let charge = |v: &mut Sim, from: Vec3, to: Vec3| {
                v.demon.mode = Mode::Fight;
                v.demon.pos = from;
                v.players[0].pos = to;
                v.players[0].prev = to;
            };
            match s.name.as_str() {
                "carica" => charge(&mut v.sim, vec3(-3.0, 0.0, -13.0), vec3(-3.0, 0.0, 9.0)),
                "sfonda" => charge(&mut v.sim, vec3(9.3, 0.0, -9.0), vec3(8.6, 0.0, 8.0)),
                "muro" => charge(&mut v.sim, vec3(-20.0, 0.0, -20.0), vec3(6.5, 0.0, 8.5)),
                _ => {}
            }
            match s.name.as_str() {
                "scorticato" => v.sim.spawn_flayed(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "corsa" => {
                    v.sim.players[0].pos = vec3(-2.0, 0.0, 14.0);
                    v.sim.spawn_flayed(vec3(-9.0, 0.0, -8.0), std::f32::consts::PI, Mode::Fight);
                }
                "moncone" => {
                    v.sim.players[0].pos = vec3(-9.0, 0.0, 9.0);
                    v.sim.spawn_flayed(vec3(-9.0, 0.0, -8.0), std::f32::consts::PI, Mode::Fight);
                }
                "pulce" => _ = v.sim.spawn_flea(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "sciame" | "rito" | "palo" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 9.0);
                    v.sim.spawn_swarm(if s.name != "sciame" { 9 } else { 8 }, Mode::Fight);
                    if s.name != "sciame" {
                        v.sim.calm = 0.0;
                    }
                }
                "portale" | "scoppio" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 9.0);
                    v.sim.open_portal(vec3(-10.0, 0.0, 1.0), std::f32::consts::PI);
                    if s.name == "scoppio" {
                        (0..230).for_each(|_| v.sim.step(&[Input::default()]));
                    }
                }
                "pustole" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 12.0);
                    v.sim.open_portal(vec3(-10.0, 0.0, 1.0), std::f32::consts::PI);
                    (0..230).for_each(|_| v.sim.step(&[Input::default()]));
                    v.sim.spawn_flayed(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy);
                    v.sim.spawn_hoarder(vec3(5.0, 0.0, 1.0), 0.4, Mode::Dummy);
                }
                "rigattiere" => v.sim.spawn_hoarder(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "raccolta" | "corazza" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(1.0, 0.0, 12.0);
                    v.sim.spawn_hoarder(vec3(-3.0, 0.0, -6.2), 0.0, Mode::Fight);
                    if s.name == "corazza" {
                        let mut n = 0;
                        while v.sim.hoard[0].seeking && n < 3600 {
                            v.sim.step(&[Input::default()]);
                            n += 1;
                        }
                        // in mezzo al vuoto, a vederlo bene
                        let h = &mut v.sim.hoard[0];
                        (h.mode, h.pos, h.yaw) = (Mode::Dummy, vec3(-7.0, 0.0, 6.0), 0.6 + std::f32::consts::PI);
                    }
                }
                "quadro" | "effetti" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(-0.9, 0.0, 5.6);
                    v.sim.spawn_hoarder(vec3(1.9, 0.0, 0.3), std::f32::consts::PI - 0.3, Mode::Dummy);
                    v.sim.spawn_flayed(vec3(-2.3, 0.0, 1.6), std::f32::consts::PI + 0.1, Mode::Dummy);
                    v.sim.spawn_flayed(vec3(-5.6, 0.0, 0.2), std::f32::consts::PI + 0.5, Mode::Dummy);
                    v.sim.spawn_flea(vec3(-0.3, 0.0, 2.7), std::f32::consts::PI, Mode::Dummy);
                    v.sim.spawn_flea(vec3(-3.6, 0.0, 3.0), std::f32::consts::PI + 0.6, Mode::Dummy);
                }
                "branco" => {
                    v.sim.players[0].pos = vec3(-6.0, 0.0, 9.0);
                    v.sim.spawn_pack(7, Mode::Fight);
                }
                _ => {}
            }
            if s.name == "muro" {
                v.sim.demon.mode = Mode::Dummy;
            }
        })
        .add_systems(
            PostStartup,
            |mut cmd: Commands, s: Res<Script>, ui: Query<Entity, (With<Node>, Without<ChildOf>)>| {
                if matches!(
                    s.name.as_str(),
                    "stile"
                        | "giro"
                        | "quadro"
                        | "pustole"
                        | "effetti"
                        | "angelo"
                        | "cede"
                        | "rotture"
                        | "crolli"
                        | "rogo"
                        | "sabbia"
                        | "scorticato"
                        | "corsa"
                        | "branco"
                        | "moncone"
                        | "pulce"
                        | "sciame"
                        | "rito"
                        | "palo"
                        | "portale"
                        | "scoppio"
                        | "rigattiere"
                        | "raccolta"
                        | "corazza"
                ) {
                    ui.iter().for_each(|e| cmd.entity(e).despawn()); // immagini senza scritte
                }
            },
        )
        .add_systems(PreUpdate, drive)
        .add_systems(Last, capture);
}

fn drive(mut s: ResMut<Script>, mut v: ResMut<View>, mut l: ResMut<Look>) {
    s.frame += 1;
    let f = s.frame;
    let part = |sim: &Sim, p: P, o: Vec3| sim.demon.parts[p as usize].as_ref().map(|q| q.body.pose.transform_point(o));
    let chest = part(&v.sim, P::Torso, vec3(0.0, 0.45, 0.0)).unwrap_or(v.sim.demon.waist());
    let (mut target, mut fire, mut arm, mut aim) = (chest, false, Arm::Burst, false);
    match s.name.as_str() {
        "vista" => {
            aim = f > 38;
            arm = if aim { Arm::Slug } else { Arm::Burst };
        }
        "gamba" => {
            if let Some(p) = part(&v.sim, P::ShinL, vec3(0.0, -0.22, 0.0)) {
                if v.sim.demon.works(P::ShinL) {
                    target = p;
                    fire = f > 30;
                }
            }
        }
        "carica" => {
            if f == 2 {
                let p = v.sim.players[0].pos;
                v.sim.demon.order_charge(p);
            }
            arm = Arm::Slug;
            if let Some(p) = part(&v.sim, P::ShinR, vec3(0.0, -0.1, 0.0)) {
                if v.sim.demon.works(P::ShinR) {
                    target = p;
                    fire = f > 84;
                }
            }
        }
        "braccio" => {
            arm = Arm::Slug;
            if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)) {
                if v.sim.demon.works(P::ForeR) {
                    target = p;
                    fire = f > 40;
                }
            }
        }
        "quadro" => {
            // le stesse quattro inquadrature per ogni stile
            let look =
                |from: Vec3, to: Vec3, fov: f32| Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
            l.fixed = match f {
                ..=44 => look(vec3(-2.2, 1.75, 9.5), vec3(-1.6, 2.6, -8.0), 1.0),
                45..=50 => look(vec3(-3.4, 0.75, 6.6), vec3(-1.2, 1.1, 1.5), 0.85),
                51..=56 => look(vec3(-13.0, 2.0, -3.0), vec3(-3.0, 1.8, -9.0), 1.0),
                _ => look(vec3(7.0, 1.2, 9.0), vec3(1.0, 1.4, 1.0), 0.9),
            };
        }
        "effetti" => {
            l.fixed = Some((Transform::from_xyz(-2.6, 2.0, 9.2).looking_at(vec3(-1.5, 1.2, 0.5), Vec3::Y), 0.95));
            if let Some(e) = v.sim.pack.iter().min_by(|a, b| b.pos.x.total_cmp(&a.pos.x)) {
                target = e.center();
                fire = f > 4 && f < 17;
            }
            if (5..12).contains(&f) {
                // da vicino, basso, sui nemici
                l.fixed = Some((Transform::from_xyz(-3.0, 1.15, 5.2).looking_at(vec3(-3.4, 0.55, 0.0), Vec3::Y), 0.75));
            }
            if f == 17 {
                let mut out = Out::default();
                v.sim.blast(vec3(-3.4, 0.5, 1.6), &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        "campo" => {
            l.fixed = Some(if f < 43 {
                (Transform::from_xyz(-0.9, 2.3, 7.2).looking_at(vec3(-0.9, 0.6, -2.5), Vec3::Y), 0.98)
            } else {
                (Transform::from_xyz(0.5, 4.2, 1.5).looking_at(vec3(1.2, 1.0, -10.5), Vec3::Y), 1.05)
            });
        }
        "rotture" => {
            // stesso trattamento per tutti: raffica in basso a sinistra, colpo pieno in alto a destra, poi esplosivo
            l.fixed = Some((Transform::from_xyz(-0.9, 2.3, 5.4).looking_at(vec3(-0.9, 0.5, -2.5), Vec3::Y), 1.05));
            if (102..=108).contains(&f) {
                l.fixed = Some((Transform::from_xyz(-4.6, 1.5, 0.6).looking_at(vec3(-4.6, 0.6, -2.3), Vec3::Y), 1.0));
            } else if (109..=114).contains(&f) {
                l.fixed = Some((Transform::from_xyz(2.2, 1.5, 0.6).looking_at(vec3(2.6, 0.6, -2.3), Vec3::Y), 1.0));
            }
            for k in 0..8 {
                let at = |x: f32, y: f32| vec3(-9.3 + k as f32 * 2.4 + x, y, -2.06);
                let thin = matches!(k, 4 | 5);
                let back = if thin { Vec3::Z * -0.4 } else { Vec3::ZERO };
                let j = hash3(IVec3::new(f as i32, k, 0), 3) - 0.5;
                if f > 20 && f <= 60 && f % 5 == 0 {
                    v.sim.strike(k as usize, at(0.34 + j * 0.14, 0.4 - j * 0.1) + back, Vec3::NEG_Z, &BURST);
                }
                if f == 80 {
                    v.sim.strike(k as usize, at(0.9, 0.8) + back, Vec3::NEG_Z, &SLUG);
                }
                if f == 130 {
                    let mut out = Out::default();
                    v.sim.blast(at(0.64, 0.4) + back + Vec3::Z * 0.1, &mut out);
                    v.sim.ev.append(&mut out.ev);
                }
            }
        }
        "crolli" => {
            l.fixed = Some((Transform::from_xyz(-0.8, 3.6, 0.2).looking_at(vec3(0.0, 1.0, -10.0), Vec3::Y), 1.25));
            if f > 220 {
                l.fixed = Some((Transform::from_xyz(4.6, 1.7, -5.2).looking_at(vec3(4.4, 0.4, -9.0), Vec3::Y), 0.9));
            }
            let s = &mut v.sim;
            if f > 10 && f < 50 && f % 3 == 0 {
                s.strike(8, vec3(-8.0, 2.4, -8.15), Vec3::NEG_Z, &FLAME);
            }
            if (90..100).contains(&f) && f % 3 == 0 {
                let y = 0.6 + (f - 90) as f32 * 0.05;
                for x in [8.95, 10.2] {
                    s.strike(12, vec3(x, y, -8.95), Vec3::NEG_Z, &SLUG);
                }
                s.strike(11, vec3(4.2 + (f as f32 - 93.0) * 0.18, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
                s.strike(9, vec3(-5.0 + (f % 2) as f32 * 0.05, y + 0.3, -8.7), Vec3::NEG_Z, &SLUG);
                s.strike(9, vec3(-1.8, y + 0.3, -8.7), Vec3::NEG_Z, &SLUG);
            }
            if f == 95 {
                s.strike(10, vec3(0.7, 1.5, -8.62), Vec3::NEG_Z, &SLUG);
                s.strike(13, vec3(13.2, 0.8, -8.36), Vec3::NEG_Z, &SLUG);
            }
        }
        "cede" => {
            // raffica sulla spalla finché penzola, poi nessuno spara più
            let d = &v.sim.demon;
            let (c, r) = (d.pos + Vec3::Y * 1.45, Quat::from_rotation_y(d.yaw));
            l.fixed = Some((Transform::from_translation(c + r * vec3(1.6, 0.5, -4.4)).looking_at(c, Vec3::Y), 0.7));
            if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)) {
                target = p;
                fire = f > 30 && !v.sim.demon.hanging(P::UpArmR);
            }
        }
        "sabbia" => {
            // cassa sfondata e campione scavato, due secondi dopo
            l.fixed = Some((Transform::from_xyz(4.6, 1.7, -5.2).looking_at(vec3(4.4, 0.4, -9.0), Vec3::Y), 0.9));
            if f == 2 {
                for x in [4.0, 4.4, 4.8] {
                    v.sim.strike(11, vec3(x, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
                }
                for _ in 0..180 {
                    v.sim.step(&[Input::default()]);
                }
            }
        }
        "rogo" => {
            // tre secondi di fuoco addosso, poi si guarda cosa succede
            let d = &v.sim.demon;
            let (c, r) = (d.pos + Vec3::Y * 1.3, Quat::from_rotation_y(d.yaw));
            l.fixed = Some((Transform::from_translation(c + r * vec3(1.8, 0.6, -5.0)).looking_at(c, Vec3::Y), 0.8));
            if f == 2 {
                v.sim.players[0].pos = v.sim.demon.pos + vec3(0.8, 0.0, 6.0);
            }
            arm = Arm::Flame;
            fire = f > 20 && f < 200;
        }
        "testa" => {
            aim = f < 260;
            if let Some(p) = part(&v.sim, P::Head, vec3(0.05, 0.14, -0.2)) {
                target = p;
                fire = f > 25;
                arm = if f > 60 { Arm::Slug } else { Arm::Burst };
            }
        }
        "nucleo" => {
            fire = f > 25 && v.sim.demon.alive;
            arm = if f > 70 { Arm::Slug } else { Arm::Burst };
            if let Some(p) = part(&v.sim, P::Torso, vec3(0.0, 0.52, -0.08)) {
                target = p;
            }
        }
        "muro" => {
            let k = ((f as f32 - 30.0) / 150.0).clamp(0.0, 1.0);
            target = vec3(4.2 + 8.4 * k, 0.45, 0.2);
            fire = f > 30 && f < 190;
            arm = Arm::Slug;
            if fire {
                v.sim.players[0].cd = v.sim.players[0].cd.min(0.08);
            }
            if f >= 190 {
                target = vec3(7.5, 1.4, 0.0);
            }
        }
        "stile" => {
            // braccio e fianco colpiti, poi primo piano
            arm = Arm::Slug;
            l.fixed = None;
            let look =
                |from: Vec3, to: Vec3, fov: f32| Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
            let d = &v.sim.demon;
            let (c, r) = (d.pos + Vec3::Y * 1.45, Quat::from_rotation_y(d.yaw));
            match f {
                ..=48 => {
                    // la spalla con i corni, da vicino
                    let to = d.pos + r * vec3(-1.0, 2.15, 0.0);
                    l.fixed = look(to + r * vec3(-1.2, 0.35, -2.2), to, 0.62);
                }
                52..=60 => l.fixed = look(c + r * vec3(-3.4, 0.9, -5.2), c, 0.62),
                61..=66 => l.fixed = look(c + r * vec3(0.0, 0.0, -6.0), c, 0.62),
                67..=72 => l.fixed = look(c + r * vec3(-6.0, 0.0, 0.0), c, 0.62),
                73..=78 => l.fixed = look(c + r * vec3(-0.4, 5.6, -2.6), c, 0.62),
                194..=200 => l.fixed = look(c + r * vec3(1.5, 0.5, -2.6), c + Vec3::Y * 0.3, 0.75),
                201.. => l.fixed = look(c + r * vec3(3.4, 0.9, -5.2), c, 0.62),
                _ => {}
            }
            if f > 80 && f < 120 {
                if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)).filter(|_| v.sim.demon.works(P::ForeR))
                {
                    target = p;
                    fire = true;
                }
            } else if f >= 120 && f < 150 {
                target = chest + r * vec3(0.15, 0.0, 0.0);
                fire = true;
            }
        }
        "giro" => {
            let c = v.sim.demon.pos + Vec3::Y * 1.3;
            let dist = [5.0, 9.0, 15.0][((f.max(45) - 45) / 30).min(2) as usize];
            let r = Quat::from_rotation_y(v.sim.demon.yaw - 1.2 + f as f32 * 0.4f32.to_radians());
            l.fixed = Some((Transform::from_translation(c + r * vec3(0.0, 0.6, -dist)).looking_at(c, Vec3::Y), 0.98));
        }
        "angelo" => {
            let c = v.sim.players[0].pos + Vec3::Y * 1.05;
            let o = match f {
                ..=60 => vec3(0.9, 0.5, 2.6),
                61..=66 => vec3(-1.4, 0.3, -2.4),
                67..=72 => vec3(2.8, 0.2, 0.0),
                _ => vec3(0.5, 2.4, 1.6),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.7));
        }
        "pustole" => {
            let (o, to) = match f {
                ..=6 => (vec3(0.25, 0.62, 3.1), vec3(0.0, 0.62, 1.0)),
                7..=9 => (vec3(4.4, 2.5, 4.3), vec3(5.0, 0.95, 1.2)),
                _ => (vec3(-9.2, 1.5, 5.6), vec3(-10.0, 1.55, 1.0)),
            };
            l.fixed = Some((Transform::from_translation(o).looking_at(to, Vec3::Y), 0.80));
        }
        "scorticato" => {
            let c = vec3(0.0, 0.62, 1.0);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-2.0, 0.75, 2.7), c, 0.72),
                49..=54 => (vec3(0.0, 0.10, 3.2), c, 0.72),
                55..=60 => (vec3(3.3, 0.25, 0.0), c, 0.72),
                61..=66 => (vec3(1.0, 2.9, -1.6), c, 0.72),
                _ => (vec3(0.35, 0.12, 1.55), c + vec3(0.0, -0.02, 0.4), 0.72),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "corsa" => {
            if let Some(e) = v.sim.pack.first() {
                let c = e.pos + Vec3::Y * 0.6;
                l.fixed = Some((Transform::from_translation(c + vec3(3.2, 0.7, 1.6)).looking_at(c, Vec3::Y), 0.8));
            }
        }
        "moncone" => {
            if let Some(e) = v.sim.pack.first() {
                let c = e.pos + Vec3::Y * 0.5;
                l.fixed = Some((Transform::from_translation(c + vec3(-2.6, 0.6, 2.2)).looking_at(c, Vec3::Y), 0.8));
                if let Some(b) = e.part(Bit::Low(0)).filter(|_| e.leg(0) > 0.9) {
                    target = b.pose.transform_point(vec3(0.0, -0.35, 0.0));
                    fire = f > 40;
                }
            }
        }
        "branco" => {
            let p = v.sim.players[0].pos;
            l.fixed = Some((
                Transform::from_translation(p + vec3(-2.6, 1.5, 3.0)).looking_at(p + vec3(1.6, 0.4, -4.0), Vec3::Y),
                0.95,
            ));
            if let Some(e) = v.sim.pack.iter().min_by(|a, b| a.pos.z.total_cmp(&b.pos.z).reverse()) {
                target = e.center();
                fire = f > 40;
                arm = if f % 80 < 40 { Arm::Slug } else { Arm::Burst };
            }
        }
        "pulce" => {
            let c = vec3(0.0, 0.34, 1.0);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-0.75, 0.30, 0.95), c, 0.72),
                49..=54 => (vec3(0.0, 0.02, 1.2), c, 0.72),
                55..=60 => (vec3(1.2, 0.05, 0.0), c, 0.72),
                61..=66 => (vec3(0.7, 0.55, -0.9), c, 0.72),
                _ => (vec3(-2.2, 0.9, 3.6), c + Vec3::Y * 0.5, 0.72),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "sciame" => {
            let p = v.sim.players[0].pos;
            let o = vec3(-3.2, 3.4, 5.0);
            l.fixed = Some((Transform::from_translation(p + o).looking_at(p + vec3(0.0, 0.3, -1.0), Vec3::Y), 0.95));
            if let Some(e) = v.sim.fleas.iter().min_by(|a, b| a.pos.distance(p).total_cmp(&b.pos.distance(p))) {
                target = e.center();
                fire = f > 300;
            }
        }
        "palo" => {
            if let Some(m) = v.sim.marks().next() {
                let side = (v.sim.players[0].pos - m.at).normalize_or(Vec3::Z);
                let o = side * 2.3 + side.cross(Vec3::Y) * 0.8 + Vec3::Y * 0.75;
                l.fixed = Some((Transform::from_translation(m.at + o).looking_at(m.at + Vec3::Y * 0.6, Vec3::Y), 0.9));
            }
        }
        "rito" => {
            if let Some(m) = v.sim.marks().next() {
                let p = v.sim.players[0].pos;
                let side = (p - m.at).normalize_or(Vec3::Z);
                let o = side * 5.2 + side.cross(Vec3::Y) * 1.6 + Vec3::Y * 2.7;
                l.fixed = Some((Transform::from_translation(m.at + o).looking_at(m.at + Vec3::Y * 0.7, Vec3::Y), 0.95));
            }
        }
        "portale" | "scoppio" => {
            let p = v.sim.players[0].pos;
            let to = vec3(-10.0, 1.2, 1.0);
            let o = if s.name == "portale" { vec3(-2.4, 0.4, -2.2) } else { vec3(-1.6, 0.2, -3.0) };
            l.fixed = Some((Transform::from_translation(p + o + Vec3::Y).looking_at(to, Vec3::Y), 0.95));
            if let Some(q) = v.sim.portals.first() {
                target = q.mid();
            }
            if s.name == "scoppio" && (f == 30 || f == 33) {
                let mut out = Out::default();
                v.sim.blast(vec3(-10.7, 2.3, 1.3), &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        "rigattiere" => {
            let c = vec3(0.0, 0.85, 0.6);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-2.9, 0.9, 3.6), c, 0.80),
                49..=54 => (vec3(0.0, 0.2, 4.4), c, 0.80),
                55..=60 => (vec3(4.6, 0.3, -0.4), c, 0.80),
                61..=66 => (vec3(1.7, 3.6, -2.8), c, 0.80),
                67..=72 => (vec3(-2.4, 1.6, -3.8), c, 0.80),
                _ => (vec3(0.9, 1.3, -1.6), vec3(0.0, 1.0, 0.0), 0.70),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "raccolta" => {
            if let Some(h) = v.sim.hoard.first() {
                let c = h.pos + Vec3::Y * 0.9;
                let to = c.with_x(c.x * 0.97);
                l.fixed = Some((Transform::from_translation(c + vec3(4.4, 1.5, 4.2)).looking_at(to, Vec3::Y), 0.85));
            }
        }
        "corazza" => {
            if let Some(h) = v.sim.hoard.first() {
                let c = h.pos + Vec3::Y * 0.95 - h.forward() * 0.5;
                let r = Quat::from_rotation_y(h.yaw);
                let o = match f {
                    ..=48 => vec3(-3.2, 1.0, -4.2),
                    49..=54 => vec3(0.0, 0.3, -5.6),
                    55..=60 => vec3(5.4, 0.4, 0.2),
                    61..=66 => vec3(1.6, 4.4, 3.2),
                    _ => vec3(3.6, 1.2, -4.0),
                };
                l.fixed = Some((Transform::from_translation(c + r * o).looking_at(c, Vec3::Y), 0.85));
                // prima il fuoco, poi colpi pieni, poi l'esplosivo
                if f > 76 && f % 3 == 0 {
                    let d = -(r * vec3(3.6, 1.2, -4.0)).normalize();
                    let w = f as f32 * 0.7;
                    let from = c - d * 4.0 + vec3(w.sin() * 0.5, 0.2 + w.cos() * 0.35, 0.0);
                    if f < 140 {
                        v.sim.test_shot(from, d, &FLAME);
                    } else if f % 9 == 0 && f < 210 {
                        v.sim.test_shot(from, d, &SLUG);
                    }
                }
            }
        }
        "sfonda" => {
            if f == 2 {
                v.sim.demon.order_charge(vec3(9.3, 0.0, 8.0));
            }
        }
        _ => {}
    }
    let o = l.cam.translation;
    let d = (target - o).normalize_or(Vec3::NEG_Z);
    l.yaw = (-d.x).atan2(-d.z);
    l.pitch = d.y.asin();
    l.recoil = 0.0;
    l.arm = arm;
    l.cmd = Input { aim, fire, ..default() };
}

fn capture(mut cmd: Commands, s: Res<Script>, busy: Query<(), With<Capturing>>, mut exit: MessageWriter<AppExit>) {
    if s.shots.contains(&s.frame) {
        let path = format!("{}/{}-{:03}.png", s.dir, s.name, s.frame);
        cmd.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if s.frame > s.end && busy.is_empty() {
        exit.write(AppExit::Success);
    }
}
