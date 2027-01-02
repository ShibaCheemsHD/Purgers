//! Le prove delle classi dell'aureola (`aureole.rs`) e dei tasti che le portano.
use super::aureole::{DRAW, HOME, Knot, LOAD, REST, TIE};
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

/// L'Onda parte da sola appena scelta, prende tutti, prima i vicini e poi i lontani, e li butta lontano. Poi si ricarica.
#[test]
fn onda_li_scaglia_lontano() {
    let (mut w, inp) = field(Arm::Boiler);
    round(&mut w);
    go(&mut w, inp, 5);
    let from: std::collections::BTreeMap<u32, Vec3> = all(&w).into_iter().collect();
    let inp = Input { arm: Arm::Surge, ..inp };
    go(&mut w, inp, (LOAD / DT) as usize - 2);
    assert!(w.players[0].kit.ring.load.is_some() && w.yard.waves.is_empty(), "prima si accende");
    let mut hit: Vec<(f32, usize)> = vec![];
    let mut gone = std::collections::BTreeMap::new();
    for n in 0..150 {
        go(&mut w, inp, 1);
        let now: std::collections::BTreeMap<u32, Vec3> = all(&w).into_iter().collect();
        for (id, p) in &from {
            let Some(q) = now.get(id) else { continue };
            let d = q.distance(*p);
            if d > 0.5 && !gone.contains_key(id) {
                hit.push((p.length(), n));
            }
            if d > 0.5 {
                let far = gone.entry(*id).or_insert(0.0f32);
                *far = far.max(d);
            }
        }
    }
    let mut far: Vec<f32> = gone.values().copied().collect();
    far.sort_by(f32::total_cmp);
    println!("ONDA: presi {} su 12, volano da {:.0} a {:.0} m, metà oltre {:.0}", hit.len(), far[0], far[far.len() - 1], far[far.len() / 2]);
    // chi muore sul colpo non lascia una posizione da misurare
    assert!(hit.len() >= 10 && far[far.len() / 2] > 14.0, "molto lontano");
    hit.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(hit[hit.len() - 2].1 > hit[1].1 + 8, "i lontani partono dopo");
    // tenuta in mano non riparte da sola; rimessa via e richiamata sì
    go(&mut w, inp, (REST.0 / DT) as usize);
    assert!(w.players[0].kit.ring.ready() && w.yard.waves.is_empty() && w.players[0].kit.ring.load.is_none());
    go(&mut w, Input { arm: Arm::Boiler, ..inp }, 5);
    go(&mut w, inp, 30);
    assert!(w.players[0].kit.ring.load.is_some());
}

/// I grandi si feriscono ma restano dove sono.
#[test]
fn onda_non_sposta_i_grandi() {
    let (mut w, inp) = field(Arm::Boiler);
    w.spawn_hoarder(vec3(0.0, 0.0, -8.0), 0.0, Mode::Dummy);
    go(&mut w, inp, 30);
    let (at, pool) = (w.hoard[0].center(), w.hoard[0].pool);
    go(&mut w, Input { arm: Arm::Surge, ..inp }, 150);
    let (now, left) = (w.hoard[0].center(), w.hoard[0].pool);
    println!("ONDA: il grande si sposta di {:.2} m, la vita da {pool:.2} a {left:.2}", now.distance(at));
    assert!(now.distance(at) < 1.0 && left < pool - 0.05);
}

/// Un muro la ferma, e ripara chi gli sta dietro.
#[test]
fn onda_si_schianta_sui_muri() {
    let (mut w, inp) = field(Arm::Surge);
    w.add(vec3(-3.0, 0.0, -5.0), 0.0, prop::brick_wall(6.0, 3.2, &[], 8));
    w.spawn_flayed(vec3(0.0, 0.0, -7.0), 0.0, Mode::Dummy);
    w.spawn_flayed(vec3(0.0, 0.0, 7.0), 0.0, Mode::Dummy);
    go(&mut w, inp, 5);
    go(&mut w, inp, (LOAD / DT) as usize - 10);
    let mut stopped = 0;
    for _ in 0..100 {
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
        go(&mut w, Input { fire: true, ..inp }, 70);
        let mut wide = 0.0f32;
        for _ in 0..180 {
            go(&mut w, inp, 1);
            if w.yard.nooses.first().is_some_and(|n| n.knot == Knot::Draw) {
                break;
            }
            wide = wide.max(w.yard.nooses.first().map_or(0.0, |n| n.wide));
        }
        assert!(wide > 9.0 && w.yard.nooses[0].knot == Knot::Draw && w.players[0].kit.ring.away, "si apre, cade e comincia a stringere");
        go(&mut w, inp, ((DRAW + 0.9) / DT) as usize);
        let n = &w.yard.nooses[0];
        let far = w.pack.iter().map(|f| (f.pos - n.at).with_y(0.0).length()).fold(0.0f32, f32::max);
        println!("CAPPIO: aperto {wide:.1} m, presi {} su {many}, il più lontano dal centro a {far:.1} m", n.caught.len());
        assert!(n.caught.len() * 10 >= many * 9 && far < 2.6, "li tiene in un fascio solo");
        go(&mut w, inp, ((TIE - 0.9 + 0.3 + HOME) / DT) as usize);
        assert!(w.yard.nooses.is_empty() && !w.players[0].kit.ring.away, "l'aureola torna");
        let now: f32 = w.pack.iter().map(|f| f.pool.max(0.0)).sum::<f32>() / many as f32;
        println!("  vita media da {life:.2} a {now:.2}, vivi {}", w.pack.len());
        left.push(now / life);
    }
    assert!(left[1] < left[0] - 0.1, "{left:?}");
}

/// Un tocco la lancia subito ma stretta; fatta girare a lungo si apre molto di più.
#[test]
fn cappio_piu_gira_piu_si_apre() {
    let open = |hold: usize| {
        let (mut w, inp) = field(Arm::Snare);
        let inp = Input { ray_d: (vec3(0.0, 0.0, -16.0) - inp.ray_o).normalize(), ..inp };
        go(&mut w, inp, 5);
        go(&mut w, Input { fire: true, ..inp }, hold);
        let mut wide = 0.0f32;
        for _ in 0..200 {
            go(&mut w, inp, 1);
            wide = wide.max(w.yard.nooses.first().map_or(0.0, |n| n.wide));
        }
        wide
    };
    let (tap, spun) = (open(2), open(75));
    println!("CAPPIO: un tocco apre {tap:.1} m, girata al massimo {spun:.1}");
    assert!(tap > 6.0 && spun > tap + 3.0);
}

/// Chi cambia arma a metà della carica la perde, e la mischia risponde subito qualunque cosa si abbia in mano.
#[test]
fn mischia_sempre_pronta() {
    let (mut w, inp) = field(Arm::Boiler);
    go(&mut w, Input { arm: Arm::Surge, ..inp }, 20);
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
