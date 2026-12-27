//! `--prova pesi [--bioma campagna|foresta|borgo] [--nemici n] [--campioni n] [--dettaglio 0..2]
//! [--voci 9,14] [--immagini cartella]`: quanto pesa ogni singola
//! cosa disegnata. Il mondo sta fermo, sempre la stessa inquadratura con l'orda davanti; a ogni voce si spegne o si cambia
//! una cosa sola, e si scrive quanto dura un fotogramma. Il confronto finisce in `purgers-pesi.txt`, accanto al gioco.
use super::crowd::{asked, biome};
use super::meadow::Tuft;
use super::opts::Opts;
use super::pace::Pace;
use super::skin::{Ink, Ways};
use super::style::Lamp;
use super::tier::{Rows, Trial, tier};
use super::{Cam, Look, View};
use crate::sim::Mode;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::renderer::RenderAdapterInfo;
use std::f32::consts::TAU;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Nothing,
    /// Dettaglio, e risoluzione come nelle opzioni.
    Set(i32, i32),
    Shader(u8),
    NoInk,
    NoSun,
    NoSpots,
    NoSmooth,
    NoAngel,
    NoGrass,
    NoGlow,
    NoFoes,
    /// Solo il lavoro del processore: la camera non guarda.
    Blind,
}
const LEGS: [(Act, &str); 22] = [
    (Act::Nothing, "com'è"),
    (Act::NoInk, "senza contorni neri"),
    (Act::NoSun, "senza ombre del sole"),
    (Act::NoSpots, "senza ombre dei fari"),
    (Act::NoSmooth, "senza bordi morbidi"),
    (Act::NoAngel, "senza angelo"),
    (Act::NoGrass, "senza erba"),
    (Act::NoGlow, "senza alone"),
    (Act::NoFoes, "senza nemici"),
    (Act::Shader(Ways::LEAN), "materiali semplici"),
    (Act::Shader(Ways::DARK), "senza calcolo della luce"),
    (Act::Shader(Ways::BARE), "un colore solo"),
    (Act::Nothing, "com'è, di nuovo"),
    (Act::Set(2, 2), "alto, risoluzione piena"),
    (Act::Set(1, 2), "medio, risoluzione piena"),
    (Act::Set(1, 1), "medio, metà"),
    (Act::Set(0, 2), "basso, risoluzione piena"),
    (Act::Set(0, 1), "basso, metà"),
    (Act::Set(0, 0), "basso, un terzo"),
    (Act::Shader(Ways::BARE), "un colore solo, di nuovo"),
    (Act::Nothing, "com'è, alla fine"),
    (Act::Blind, "senza disegnare il mondo"),
];

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, super::crowd::start)
        .add_systems(PreUpdate, drive.after(bevy::input::InputSystems).before(super::flow::run));
}

#[derive(Default)]
struct Run {
    leg: usize,
    n: usize,
    times: Vec<f32>,
    busy: Vec<f32>,
    text: String,
    first: f32,
}

fn drive(
    mut cmd: Commands,
    (mut v, mut l, mut pace, mut opts, mut trial): (ResMut<View>, ResMut<Look>, ResMut<Pace>, ResMut<Opts>, ResMut<Trial>),
    (time, rows, card): (Res<Time<Real>>, Res<Rows>, Option<Res<RenderAdapterInfo>>),
    cam: Single<(Entity, &mut Bloom, &mut Camera), With<Cam>>,
    mut suns: Query<(&mut DirectionalLight, &Lamp)>,
    mut seen: ParamSet<(
        Query<&mut Visibility, With<MeshMaterial3d<Ink>>>,
        Query<&mut Visibility, With<Tuft>>,
    )>,
    mut exit: MessageWriter<AppExit>,
    mut run: Local<Run>,
) {
    let run = &mut *run;
    let lead = asked("--avvio", 200.0) as usize;
    let count = asked("--campioni", 60.0) as usize;
    let base = asked("--dettaglio", 1.0) as i32;
    run.n += 1;
    if run.leg == 0 && run.n <= lead {
        if run.n == 1 {
            place(&mut v, &mut l);
        }
        // erba, strade e superfici si finiscono prima di misurare
        pace.stop.0 = run.n > 4;
        return;
    }
    let act = LEGS[run.leg].0;
    // senza disegno i fotogrammi volano: se ne guardano di più
    let count = if act == Act::Blind { count * 10 } else { count };
    // chi si vede lo decidono altri a ogni fotogramma: qui si ripete
    let hide = |on: bool| if on { Visibility::Hidden } else { Visibility::Inherited };
    seen.p0().iter_mut().for_each(|mut v| _ = v.set_if_neq(hide(act == Act::NoInk)));
    seen.p1().iter_mut().for_each(|mut v| _ = v.set_if_neq(hide(act == Act::NoGrass)));
    if run.n == lead * (run.leg == 0) as usize + 1 {
        let (detail, dots) = if let Act::Set(d, p) = act { (d, p) } else { (base, 2) };
        opts.put("dettaglio", detail);
        opts.put("punti", dots);
        opts.put("ombre", (act != Act::NoSpots) as i32);
        trial.0 = if let Act::Shader(b) = act { b } else { 0 };
        for (mut s, _) in suns.iter_mut().filter(|s| s.1.0 == 0) {
            s.shadow_maps_enabled = act != Act::NoSun;
        }
        let (cam, mut bloom, mut eye) = cam.into_inner();
        eye.is_active = act != Act::Blind;
        bloom.intensity = if act == Act::NoGlow { 0.0 } else { 0.1 };
        cmd.entity(cam).insert(if act == Act::NoSmooth { Msaa::Off } else { tier(&opts).msaa });
        // da morto l'angelo non si disegna
        v.sim.players[0].hp = if act == Act::NoAngel { 0.0 } else { 100.0 };
        v.hidden = act == Act::NoFoes;
        run.times.clear();
        run.busy.clear();
        return;
    }
    let rest = if count < 20 { 3 } else { 20 };
    let n = run.n - lead * (run.leg == 0) as usize;
    if n <= rest + 1 {
        return;
    }
    run.times.push(time.delta_secs() * 1e3);
    run.busy.push(pace.last * 1e3);
    if run.times.len() < count {
        return;
    }
    run.times.sort_by(f32::total_cmp);
    run.busy.sort_by(f32::total_cmp);
    let (mid, busy) = (run.times[count / 2], run.busy[count / 2]);
    if run.leg == 0 {
        run.first = mid;
        let card = card.map_or(String::new(), |c| c.name.clone());
        _ = writeln!(run.text, "{} | {card} | {}\n", super::NAMED, biome().unwrap_or("nido".into()));
    }
    let row = format!("{:>8.2} ms  {:>6.0}%  processore {:>5.1} ms  {:>4.0} righe  {}", mid, mid / run.first * 100.0, busy, rows.count, LEGS[run.leg].1);
    println!("PESO {row}");
    _ = writeln!(run.text, "{row}");
    if let Some(f) = std::env::current_exe().ok().map(|p| p.with_file_name(format!("purgers-pesi-{}.txt", biome().unwrap_or("nido".into())))) {
        _ = std::fs::write(f, &run.text);
    }
    if let Some(dir) = given("--immagini") {
        cmd.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/pesi-{:02}.png", run.leg)));
    }
    (run.leg, run.n) = (run.leg + 1, 0);
    while run.leg < LEGS.len() && !wanted(run.leg) {
        run.leg += 1;
    }
    if run.leg == LEGS.len() {
        exit.write(AppExit::Success);
        run.leg = 0;
    }
}

fn given(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}
/// Con `--voci 9,14` si guardano solo quelle, dopo la prima.
fn wanted(leg: usize) -> bool {
    given("--voci").is_none_or(|v| v.split(',').any(|n| n.parse() == Ok(leg)))
}

/// Chi gioca in un posto fitto della zona, con l'orda davanti su più file.
fn place(v: &mut View, l: &mut Look) {
    let dir = if biome().is_some() {
        let (eye, dir) = super::prova::stops(&v.sim, &super::prova::zone())[0];
        let p = v.sim.soil.on(eye);
        let me = &mut v.sim.players[0];
        (me.pos, me.prev, me.drop, me.vel) = (p, p, false, Vec3::ZERO);
        dir
    } else {
        Vec3::NEG_Z
    };
    (l.yaw, l.pitch) = ((-dir.x).atan2(-dir.z), -0.12);
    let (sim, side) = (&mut v.sim, dir.cross(Vec3::Y));
    let here = sim.players[0].pos;
    for k in 0..asked("--nemici", 100.0) as usize {
        let (row, a) = ((k as f32).sqrt(), k as f32 * 0.618 % 1.0 - 0.5);
        let p = sim.soil.on(here + dir * (4.5 + row * 2.6) + side * a * (5.0 + row * 3.0));
        let turn = a * TAU;
        match k % 15 {
            0 => sim.spawn_hoarder(p, turn, Mode::Dummy),
            1..=4 => sim.spawn_flayed(p, turn, Mode::Dummy),
            _ => _ = sim.spawn_flea(p, turn, Mode::Dummy),
        }
    }
}
