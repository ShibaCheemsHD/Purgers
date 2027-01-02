//! Le prove delle classi dell'aureola (`aureole.rs`) e dei tasti che le portano.
use super::aureole::{Crest, DRAW, Knot, LOAD, REST, TIE};
use super::tests::empty;
use super::*;
use std::f32::consts::TAU;

fn field(arm: Arm) -> (World, Input) {
    let mut w = empty();
    (w.pack, w.fleas) = (vec![], vec![]);
    w.players[0].pos = Vec3::ZERO;
    w.players[0].kit.load[3] = arm;
    let inp = Input { arm, ray_o: vec3(0.0, 1.62, 0.0), ray_d: Vec3::NEG_Z, ..Default::default() };
    go(&mut w, inp, 45);
    (w, inp)
}
fn go(w: &mut World, inp: Input, n: usize) {
    for _ in 0..n {
        w.step(&[inp]);
        w.players[0].hp = 100.0;
        assert!(w.bodies().all(|b| b.pose.is_finite()), "posa non valida");
    }
}
/// Dodici attorno, a distanze diverse: il primo a tre metri, l'ultimo a nove.
fn round(w: &mut World) {
    for k in 0..12 {
        let (a, r) = (k as f32 / 12.0 * TAU, 3.0 + 0.55 * k as f32);
        let p = vec3(a.sin() * r, 0.0, a.cos() * r);
        if k % 2 == 0 {
            w.spawn_flayed(p, 0.0, Mode::Dummy);
        } else {
            w.spawn_flea(p, 0.0, Mode::Dummy);
        }
    }
}
fn all(w: &World) -> Vec<(u32, Vec3)> {
    w.pack.iter().map(|f| (f.id, f.pos)).chain(w.fleas.iter().map(|f| (f.id, f.pos))).collect()
}

/// Le tre Onde buttano via tutti, prima i vicini e poi i lontani, e poi si ricaricano da sole.
#[test]
fn onda_li_fa_volare_uno_dopo_l_altro() {
    for crest in [Crest::Blade, Crest::Carpet] {
        let (mut w, inp) = field(Arm::Surge);
        w.players[0].kit.ring.crest = crest;
        round(&mut w);
        go(&mut w, inp, 5);
        let from: std::collections::BTreeMap<u32, Vec3> = all(&w).into_iter().collect();
        go(&mut w, Input { fire: true, ..inp }, (LOAD / DT) as usize);
        assert!(w.yard.waves.is_empty(), "{crest:?}: parte solo quando si lascia");
        let mut hit: Vec<(f32, usize)> = vec![];
        let mut gone = std::collections::BTreeSet::new();
        for n in 0..90 {
            go(&mut w, inp, 1);
            let now: std::collections::BTreeMap<u32, Vec3> = all(&w).into_iter().collect();
            for (id, p) in &from {
                if !gone.contains(id) && now.get(id).is_none_or(|q| q.distance(*p) > 0.5) {
                    gone.insert(*id);
                    hit.push((p.length(), n));
                }
            }
        }
        println!("ONDA {crest:?}: presi {} su 12, in ordine {:?}", hit.len(), hit);
        assert!(hit.len() == 12, "{crest:?}");
        hit.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(hit[10].1 > hit[1].1 + 8, "{crest:?}: i lontani partono dopo");
        assert!(w.players[0].kit.ring.wait > REST.0 - 2.5);
        // subito dopo non parte niente, poi torna da sola
        go(&mut w, Input { fire: true, ..inp }, 40);
        go(&mut w, inp, 3);
        assert!(w.yard.waves.is_empty());
        go(&mut w, inp, (REST.0 / DT) as usize);
        assert!(w.players[0].kit.ring.ready());
    }
}

/// Il Fronte va da una parte sola, e più lontano.
#[test]
fn onda_il_fronte_colpisce_solo_davanti() {
    let (mut w, inp) = field(Arm::Surge);
    w.players[0].kit.ring.crest = Crest::Front;
    for z in [-6.0, -12.0, -18.0, 6.0] {
        w.spawn_flayed(vec3(0.0, 0.0, z), 0.0, Mode::Dummy);
    }
    go(&mut w, inp, 5);
    go(&mut w, Input { fire: true, ..inp }, 30);
    go(&mut w, inp, 100);
    let back = w.pack.iter().find(|f| f.pos.z > 0.0).expect("chi sta dietro resta");
    assert!((back.pos.z - 6.0).abs() < 0.5, "{}", back.pos);
    let near = w.pack.iter().filter(|f| f.pos.z < 0.0 && f.pos.z > -19.0).count();
    println!("FRONTE: davanti ne restano {near} su 3 dov'erano");
    assert!(near == 0);
}

/// Un muro la ferma, e ripara chi gli sta dietro.
#[test]
fn onda_si_schianta_sui_muri() {
    let (mut w, inp) = field(Arm::Surge);
    w.add(vec3(-3.0, 0.0, -5.0), 0.0, prop::brick_wall(6.0, 3.2, &[], 8));
    w.spawn_flayed(vec3(0.0, 0.0, -7.0), 0.0, Mode::Dummy);
    w.spawn_flayed(vec3(0.0, 0.0, 7.0), 0.0, Mode::Dummy);
    go(&mut w, inp, 5);
    go(&mut w, Input { fire: true, ..inp }, 30);
    let mut stopped = 0;
    for _ in 0..90 {
        go(&mut w, inp, 1);
        stopped = stopped.max(w.yard.waves.iter().map(|w| w.stop.iter().filter(|r| r.is_finite()).count()).max().unwrap_or(0));
    }
    let safe = w.pack.iter().find(|f| f.pos.z < 0.0).expect("dietro il muro è vivo");
    println!("ONDA: {stopped} spicchi fermi sul muro, chi è dietro sta a {}", safe.pos);
    assert!(stopped >= 4 && safe.pos.distance(vec3(0.0, 0.0, -7.0)) < 0.6);
    assert!(!w.pack.iter().any(|f| f.pos.distance(vec3(0.0, 0.0, 7.0)) < 0.6), "dall'altra parte passa");
}

/// Il Cappio raduna una folla sparsa in un fascio, e più ne ha presi più fa male.
#[test]
fn cappio_li_raduna_e_li_stritola() {
    let mut left = vec![];
    for many in [3, 16] {
        let (mut w, inp) = field(Arm::Snare);
        let mid = vec3(0.0, 0.0, -14.0);
        for k in 0..many {
            let (a, r) = (k as f32 * 2.4, 1.5 + 5.5 * (k as f32 / many as f32));
            w.spawn_flayed(mid + vec3(a.cos() * r, 0.0, a.sin() * r), 0.0, Mode::Dummy);
        }
        go(&mut w, inp, 5);
        let life: f32 = w.pack.iter().map(|f| f.pool.max(0.0)).sum::<f32>() / many as f32;
        let d = (mid - inp.ray_o).normalize();
        let inp = Input { ray_d: d, ..inp };
        go(&mut w, Input { fire: true, ..inp }, 90);
        assert!(w.yard.nooses[0].knot == Knot::Open && w.players[0].kit.ring.away);
        let wide = w.yard.nooses[0].wide;
        go(&mut w, inp, ((DRAW + 0.9) / DT) as usize);
        let n = &w.yard.nooses[0];
        let far = w.pack.iter().map(|f| (f.pos - n.at).with_y(0.0).length()).fold(0.0f32, f32::max);
        println!("CAPPIO: aperto {wide:.1} m, presi {} su {many}, il più lontano dal centro a {far:.1} m", n.caught.len());
        assert!(n.caught.len() == many && far < 2.6, "li tiene tutti in un fascio");
        go(&mut w, inp, ((TIE - 0.9 + 0.3) / DT) as usize);
        assert!(w.yard.nooses.is_empty() && !w.players[0].kit.ring.away, "l'aureola torna");
        let now: f32 = w.pack.iter().map(|f| f.pool.max(0.0)).sum::<f32>() / many as f32;
        println!("  vita media da {life:.2} a {now:.2}, vivi {}", w.pack.len());
        left.push(now / life);
    }
    assert!(left[1] < left[0] - 0.1, "{left:?}");
}

/// Chi cambia arma a metà della carica la perde, e la mischia risponde subito qualunque cosa si abbia in mano.
#[test]
fn mischia_sempre_pronta() {
    let (mut w, inp) = field(Arm::Surge);
    go(&mut w, Input { fire: true, ..inp }, 10);
    assert!(w.players[0].kit.ring.load.is_some());
    let cut = Input { arm: Arm::Scraper, fire: true, ..inp };
    let mut wait = 0;
    while w.players[0].kit.swing.is_none() {
        go(&mut w, cut, 1);
        wait += 1;
        assert!(wait < 30, "la lama non parte");
    }
    println!("MISCHIA: il colpo parte dopo {wait} passi");
    assert!(wait <= 12 && w.players[0].kit.ring.load.is_none() && w.yard.waves.is_empty());
}
