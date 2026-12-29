//! L'armatura dell'angelo nel grado 2: un'armatura da campo vera, a piastre bombate. Ogni piastra segue il corpo che
//! copre, scivola sotto la vicina e finisce in un orlo arrotolato dello stesso metallo; l'ottone è solo un accento.
//! Stesse giunture, stessi pezzi e stessi ingombri di `suit.rs`, che resta il disegno di prima (`--reale 0`).
use super::angel::Limb::{self, *};
use super::smith::Smith;
use super::suit::{ARM, BALL, FOLD, LEG, NONE, PELVIS, Shape, TRAIN, arch, caked, cut, eye, shell, trunk};
use crate::sim::model::{add, blend, both, bx, cap, disc, ell, groove, hoop, tube};
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

fn mir(p: Vec3) -> Vec3 {
    vec3(p.x.abs(), p.y, p.z)
}
/// Una piastra spessa che sta a `lift` dalla forma `t`, dentro il contorno `edge`.
fn plate(o: Shape, m: u8, t: f32, lift: f32, edge: f32) -> Shape {
    add(o, m, cut(shell(t, lift - 0.024, lift), edge))
}
/// L'orlo arrotolato di una piastra: un tondino di raggio `r` che ne segue il contorno.
fn roll(o: Shape, m: u8, t: f32, lift: f32, edge: f32, r: f32) -> Shape {
    add(o, m, vec2(t - lift + r * 0.35, edge + r * 0.6).length() - r)
}
/// Spigolo dolce in mezzo a una piastra: la chiglia che devia i colpi.
fn keel(x: f32, w: f32) -> f32 {
    let u = (1.0 - x.abs() / w).max(0.0);
    u * u
}
/// Imbottitura trapunta sotto le piastre: losanghe morbide.
fn quilt(a: f32, y: f32, n: f32) -> f32 {
    let (u, v) = (a * n + y * 44.0, a * n - y * 44.0);
    0.005 * (u.sin().abs() * v.sin().abs()).sqrt()
}
/// Scanalature a raggiera, come nelle armature di Norimberga: `s` è l'angolo in passi.
fn flute(s: f32, deep: f32) -> f32 {
    let f = (s - s.round()).abs() * 2.0;
    deep * (1.0 - (f * 2.6).min(1.0)).powi(2)
}

/// Il busto sotto le piastre.
fn torso(p: Vec3) -> f32 {
    trunk(p) - 0.010
}
fn body(p: Vec3) -> Shape {
    let q = mir(p);
    let front = p.z < 0.0;
    let fore = (-p.z / 0.08).clamp(0.0, 1.0);
    let t = torso(p) - fore * 0.020 * keel(p.x, 0.16) * ((p.y + 0.02) / 0.10).clamp(0.0, 1.0);
    let door = if front { arch(p.x, p.y, 0.075, 0.205, 0.088) } else { 9.0 };
    // il giro della manica
    let hole = vec2(q.x - 0.425, p.y - 0.42).length() - 0.122;
    let open = cut(-hole, 0.004 - p.y);
    // il fondo di ferro, e dietro la grata il fuoco
    let mut o = if door < 0.004 {
        add(NONE, mat::VISOR, cut(t + 0.052, 0.004 - p.y))
    } else {
        add(NONE, mat::CAST, cut(cut(t, open), -door))
    };
    if front {
        // il petto: una piastra sola, bombata, che si ferma alla gola e gira sotto le braccia
        let throat = p.y - 0.440 - 0.42 * (q.x - 0.10).max(0.0).min(0.12);
        let side = cut(p.z + 0.030, -hole + 0.012);
        let breast = cut(cut(throat, side), cut(0.110 - p.y, -door - 0.004));
        o = plate(o, mat::ARMOR, t, 0.016, breast);
        o = roll(o, mat::STEEL, t, 0.018, cut(cut(throat, side), 0.110 - p.y), 0.0105);
        // la panziera sale sul petto e abbraccia lo sportello con due punte, scanalata a ventaglio dalla vita
        let ray = q.x.atan2(p.y + 0.16) * 9.5;
        let rise = p.y - 0.150 - 0.235 * (-((q.x - 0.092).max(0.0) / 0.055)).exp();
        let belly = cut(cut(rise, side), cut(0.026 - p.y, -door - 0.004));
        let lift = 0.029 - flute(ray, 0.007) * (1.0 - (door / 0.02).clamp(0.0, 1.0) * 0.0);
        o = plate(o, mat::ARMOR, t, lift, belly);
        o = roll(o, mat::STEEL, t, 0.029, rise.max(side).max(-door - 0.004).max(0.030 - p.y), 0.0065);
        // lo sportello: telaio di ghisa, un filo d'ottone, sbarre
        o = add(o, mat::CAST, cut(shell(t, -0.052, 0.037), (door - 0.012).abs() - 0.012));
        o = add(o, mat::BRASS, vec2(t - 0.037, door - 0.012).length() - 0.0065);
        if door < 0.01 {
            let u = ((p.x / 0.044).round() * 0.044 - p.x).abs();
            let v = ((p.y - 0.130) / 0.078).round() * 0.078 + 0.130 - p.y;
            let bars = vec2(u, t + 0.004).length().min(vec2(v, t - 0.002).length()) - 0.0068;
            o = add(o, mat::CAST, bars.max(door));
        }
    } else {
        // la schiena in due piastre, con le scapole
        let slab = cut(cut(0.300 - p.y, p.y - 0.510), cut(-hole + 0.012, 0.020 - p.z));
        o = plate(o, mat::ARMOR, t, 0.014 + 0.010 * (1.0 - (q.xy().distance(vec2(0.17, 0.40)) / 0.13).min(1.0)), slab);
        o = roll(o, mat::STEEL, t, 0.016, slab, 0.008);
        let low = cut(cut(0.030 - p.y, p.y - 0.310), 0.030 - p.z);
        o = plate(o, mat::STEEL, t, 0.006, low);
    }
    // l'orlo in vita, che copre le lame
    o = add(o, mat::STEEL, cut(vec2(t - 0.022, (p.y - 0.022) * 0.8).length() - 0.013, -door));
    // stola: stoffa pesante che scavalca le spalle e ricade sulle piastre
    let strip = (q.x - 0.182).abs() - 0.036;
    let low = if front { 0.070 - p.y + 0.004 * (p.x * 160.0).sin() } else { 0.335 - p.y };
    let sag = 0.0035 * (strip * 190.0 + p.y * 9.0).sin() + 0.003 * (p.y * 31.0 + q.x * 40.0).sin();
    let stole = cut(cut(shell(t, -0.004, 0.040 + sag), strip), low);
    let line = strip > -0.011 && strip < -0.005 || (front && (0.018..0.030).contains(&(p.y - 0.074)));
    o = add(o, if line { mat::TAPE } else { mat::SUIT }, stole);
    // la gorgiera: tre lame tonde che si allargano, ne esce la fiamma
    let c = vec3(p.x, p.y, p.z + 0.015);
    let r = vec2(c.x * 0.97, c.z).length();
    // il colletto largo appoggiato sulle spalle, sotto le lame
    let yoke = cut(vec2(c.x * 0.86, c.z).length() - 0.228 + 0.02 * keel(p.x, 0.10), 0.40 - p.y);
    o = plate(o, mat::ARMOR, t, 0.020, yoke);
    o = roll(o, mat::STEEL, t, 0.021, yoke, 0.0085);
    // il pozzo del collo, da cui sale il fuoco
    let pit = cut(vec2(c.x * 0.97, c.z).length() - 0.152, 0.450 - p.y);
    if pit < 0.0 {
        o = (mat::AIR, -pit);
    } else if o.1 < 0.0 && pit < 0.022 {
        o.0 = mat::CAST;
    }
    let top = 0.648 + 0.42 * c.z.clamp(-0.065, 0.170) + 0.10 * (c.x.abs() - 0.10).max(0.0);
    for (k, (y, out)) in [(0.535, 0.022), (0.568, 0.010), (0.0, 0.0)].into_iter().enumerate() {
        let wall = (r - 0.166 - out - 0.34 * (p.y - 0.47)) * 0.95;
        let high = if k == 2 { p.y - top } else { p.y - y - 0.026 - 0.35 * c.z.max(-0.06) };
        let ring = cut(shell(wall, -0.012, 0.006), cut(high, 0.41 - p.y));
        o = add(o, if k == 2 { mat::ARMOR } else { mat::STEEL }, ring);
        o = add(o, mat::STEEL, vec2(wall + 0.002, high).length() - if k == 2 { 0.0115 } else { 0.0075 });
    }
    super::suit::rear(o, p)
}

/// La vita: cinque lame d'acciaio che scorrono una sull'altra; in mezzo, quando si piega, il fuoco.
fn waist(p: Vec3) -> Shape {
    let t = trunk(p) - 0.006 * (-p.z / 0.08).clamp(0.0, 1.0) * keel(p.x, 0.12);
    let mut o = add(NONE, mat::FIRE, cut(t + 0.008, (p.y - 0.045).max(-0.150 - p.y)));
    for k in 0..5 {
        let y = 0.022 - 0.036 * k as f32 - 0.010 * keel(p.x, 0.10) * (p.z < 0.0) as i32 as f32;
        let v = (p.y - y) / 0.022;
        let lift = 0.013 - 0.006 * v;
        let edge = (p.y - y).abs() - 0.023;
        o = add(o, if k % 2 == 0 { mat::STEEL } else { mat::CAST }, cut(shell(t, -0.030, lift), edge));
        o = add(o, mat::STEEL, vec2(t - 0.018, p.y - y + 0.020).length() - 0.0060);
    }
    o
}

/// Il bacino: la falda di quattro lame che si apre sopra le cosce, la maglia sotto, il cinturone.
fn hips(p: Vec3) -> Shape {
    let q = mir(p);
    let t = trunk(p - Vec3::Y * PELVIS);
    let a = p.z.atan2(p.x);
    let mesh = ell(p, vec3(0.0, 0.010, 0.0), vec3(0.262, 0.150, 0.196));
    let mut o = add(NONE, mat::DARK, cut(mesh.min(t) - quilt(a, p.y, 9.0), p.y - 0.080));
    // ogni lama è un cono schiacciato, più larga di quella sopra; davanti si ferma al grembiule
    let gap = if p.z < 0.0 { 0.078 - q.x } else { 0.070 - q.x };
    let round = vec2(p.x / 1.24, p.z).length();
    for k in 0..4 {
        let y = 0.036 - 0.034 * k as f32;
        let cone = (round - 0.206 - 0.011 * k as f32 - (y - p.y) * 0.50) * 0.86;
        let edge = cut((p.y - y).abs() - 0.024, gap);
        o = add(o, if k == 3 { mat::ARMOR } else { mat::STEEL }, cut(shell(cone, -0.024, 0.0), edge));
        o = add(o, mat::STEEL, vec2(cone, cut(edge, y - 0.016 - p.y).max(p.y - y + 0.020)).length().max(gap) - 0.006);
    }
    // cinturone
    let belt = (p.y - 0.078).abs() - 0.028;
    o = add(o, mat::LEATHER, cut(shell(t, -0.02, 0.036 + 0.002 * (a * 23.0).sin()), belt));
    let b = vec3(0.0, 0.075, -0.232);
    o = add(o, mat::BRASS, disc(p, b, Vec3::Z, 0.056, 0.020, 0.006));
    o = add(o, mat::BRASS, hoop(p, b - Vec3::Z * 0.020, Vec3::Z, 0.052, 0.006));
    let sign = bx(p, b, vec3(0.0065, 0.038, 0.027), 0.002).min(bx(p, b + Vec3::Y * 0.010, vec3(0.025, 0.0065, 0.027), 0.002));
    o = add(o, mat::CAST, sign);
    super::suit::hung(o, p)
}

/// Lo scarsellone: tre lame in alto, poi una piastra lunga scanalata che finisce a punta. Curva attorno alla coscia.
fn tasset(p: Vec3, s: f32) -> Shape {
    let x = p.x * s;
    let bend = p.z + 0.030 - 2.0 * x * x - 0.05 * (p.y + 0.18).max(-0.1);
    let out = |low: f32, high: f32, w: f32, tip: f32| {
        let w = w - 0.10 * (p.y + 0.20).abs().min(0.2);
        cut(x.abs() - w, cut(low - p.y + tip * (x / w).powi(2), p.y - high))
    };
    let mut o = NONE;
    for k in 0..3 {
        let y = -0.040 - 0.036 * k as f32;
        let e = out(y - 0.030, y + 0.022, 0.100, 0.010);
        let z = bend + 0.008 - 0.10 * (p.y - y) + 0.002 * k as f32;
        o = add(o, mat::STEEL, cut(z.abs() - 0.0075, e));
        o = add(o, mat::STEEL, vec2(z + 0.006, (p.y - y + 0.027 - 0.010 * (x / 0.1).powi(2)).abs().max(e)).length() - 0.0058);
    }
    let long = out(-0.392, -0.118, 0.104, 0.100);
    let ray = x / (0.020 + 0.05 * (p.y + 0.40).max(0.0));
    let z = bend + 0.004 + 0.012 * keel(x, 0.06);
    let m = if caked(p, -0.345) { mat::GRIME } else { mat::ARMOR };
    o = add(o, m, cut(z.abs() - 0.0095 + if x.abs() < 0.075 { flute(ray, 0.004) } else { 0.0 }, long));
    o = add(o, mat::STEEL, vec2(z + 0.006, long + 0.004).length() - 0.0072);
    // due cinghie la tengono alla cintura
    let strap = cut(cut((x.abs() - 0.055).abs() - 0.013, (p.z + 0.030 - 0.03 * x.abs()).abs() - 0.013), (p.y + 0.012).abs() - 0.045);
    add(o, mat::LEATHER, strap)
}

/// Mezzo grembiule di cuoio: rughe vere, orlo cucito, una toppa.
fn apron(p: Vec3, s: f32, low: bool) -> Shape {
    let p = if low { p - Vec3::Y * FOLD } else { p };
    let x = p.x * s;
    let u = (-p.y / 0.44).clamp(0.0, 1.0);
    let crease = 0.0035 * (p.y * 70.0 + (x * 30.0).sin() * 2.0).sin() + 0.0025 * (x * 90.0 + p.y * 40.0).sin();
    let z = p.z - 1.9 * (x + 0.02).max(0.0).powi(2) - 0.014 * (x * 38.0 + 0.6).sin() * u - crease;
    let (a, b) = (-0.046 - 0.004 * u, 0.062 + 0.034 * u);
    let hem = -0.440 + 0.016 * (x * 21.0).sin() + 0.007 * (x * 83.0).sin() + 0.005 * (x * 190.0).sin();
    let edge = (x - b).max(a - x).max(hem - p.y).max(p.y - 0.010);
    let z = if low { z - 0.012 } else { z };
    let edge = if low { edge.max(p.y + FOLD - 0.030) } else { edge.max(-FOLD - 0.012 - p.y) };
    // la cucitura corre a un dito dal bordo
    let sheet = both((z.abs() - 0.0125 + groove(edge + 0.016, 0.004, 0.003)) * 0.85, edge);
    let m = |y: f32, m: u8| if caked(p, y) { mat::GRIME } else { m };
    let mut o = add(NONE, m(-0.335, mat::HIDE), sheet);
    if s < 0.0 && low {
        let e = Vec2::from_angle(0.14).rotate(vec2(x - 0.015, p.y + 0.268));
        o = add(o, m(-0.335, mat::LEATHER), both((z + 0.007).abs() - 0.012, both(e.x.abs() - 0.034, e.y.abs() - 0.040)));
    }
    o
}

const LONG: f32 = 0.780;
/// Il telo dietro: lana pesante che cade a pieghe, l'orlo consumato e bruciacchiato, una croce tessuta.
fn tail(p: Vec3, low: bool) -> Shape {
    let p = if low { p - Vec3::Y * TRAIN } else { p };
    let u = (-p.y / LONG).clamp(0.0, 1.0);
    let w = 0.150 + 0.070 * u;
    // cannelli: tondi fuori, stretti dentro, che nascono dalla cintura e si aprono scendendo
    let k = p.x / w;
    let pleat = (k * 8.2 + 0.5 * (p.y * 5.0).sin()).sin();
    let deep = 0.004 + 0.024 * u.sqrt();
    let z = p.z - 0.03 * u * u + 0.32 * p.x * p.x - deep * (pleat * 0.7 + 0.3 * (k * 17.0 + 1.0).sin()) - 0.003 * (p.y * 23.0 + k * 6.0).sin();
    let fray = 0.010 * (p.x * 47.0).sin() + 0.007 * (p.x * 131.0).sin() + 0.004 * (p.x * 290.0).sin();
    let edge = (p.x.abs() - w - 0.004 * (p.y * 60.0).sin()).max(-LONG + 0.022 + fray - p.y).max(p.y - 0.004);
    let edge = if low { edge.max(p.y + TRAIN - 0.004) } else { edge.max(-TRAIN - p.y) };
    let d = both((z.abs() - 0.0095) * 0.62, edge);
    // la croce sta alta, una riga sottile chiude l'orlo
    let cross = (p.x.abs() - 0.012).max((p.y + 0.235).abs() - 0.125).min((p.y + 0.185).abs().max(p.x.abs() - 0.062).max((p.y + 0.185).abs() * 5.0 - 0.012 * 4.0));
    let line = (p.y + LONG - 0.105).abs() < 0.007 || (p.y + LONG - 0.130).abs() < 0.004 || (p.x.abs() - w + 0.020).abs() < 0.004;
    let m = if caked(p, 0.055 - LONG) {
        mat::GRIME
    } else if line || cross < 0.0 {
        mat::TAPE
    } else {
        mat::SUIT
    };
    let o = add(NONE, m, d);
    if low { o } else { add(o, mat::LEATHER, bx(p, vec3(0.0, -0.004, 0.0), vec3(0.120, 0.014, 0.020), 0.006)) }
}

/// Il braccio: imbottitura, tre lame sotto la spalla e il cannone d'acciaio.
fn upper(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let a = p.z.atan2(p.x);
    let sl = blend(p.length() - 0.100, cap(p, Vec3::ZERO, vec3(0.0, -ARM.0 / 1.14, 0.0), 0.094, 0.078), 0.03);
    let mut o = add(NONE, mat::DARK, sl - quilt(a, p.y, 5.0));
    let bulge = 0.010 * (1.0 - ((p.y + 0.19) / 0.10).powi(2)).max(0.0);
    let round = (p.xz().length() - 0.094 - bulge + 0.05 * (p.y + 0.12)) * 0.97;
    for k in 0..3 {
        let y = -0.070 - 0.028 * k as f32;
        o = plate(o, mat::STEEL, round, 0.010 - 0.10 * (p.y - y), (p.y - y).abs() - 0.018);
    }
    let long = (p.y + 0.205).abs() - 0.060;
    let t = round - 0.012 * keel(q.z, 0.06) * (q.x > 0.0) as i32 as f32;
    o = plate(o, mat::ARMOR, t, 0.010, cut(long, -0.045 - q.x));
    o = plate(o, mat::STEEL, round, 0.004, long);
    roll(o, mat::STEEL, t, 0.011, long, 0.0068)
}

/// Lo spallaccio: una piastra bombata con la nervatura, che davanti gira verso il petto, e quattro lame che scorrono
/// sul braccio; verso il collo sale la buffa, che ferma i colpi di taglio.
fn pad(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let c = vec3(0.020, -0.045, 0.0);
    let e = q - c;
    // più lungo che largo, spiovente in fuori
    // un uovo tagliato da falde: la spalla spiove in fuori, davanti e dietro è quasi piana
    let soft = |a: f32, b: f32| -blend(-a, -b, 0.075);
    let egg = ell(q, c, vec3(0.212, 0.216, 0.214)) * 0.96;
    let slope = e.dot(vec3(0.72, 0.69, 0.0)) - 0.176;
    let wall = e.x - 0.183;
    let flank = vec2(e.z.abs(), e.y * 0.30 + e.x * 0.25).dot(vec2(0.96, 1.0)) - 0.188;
    let form = soft(soft(egg, slope), soft(wall, flank)) - 0.016 * keel(q.z, 0.075);
    let inner = -0.105 - q.x + 0.10 * (q.z.abs() - 0.10).max(0.0) - 0.55 * (-q.z - 0.08).max(0.0);
    let mut o = NONE;
    // dal basso in su: ognuna sta sotto quella che la precede
    for k in 0..4 {
        let y = -0.215 + 0.040 * k as f32;
        let low = y + 0.34 * (q.x - 0.10) + 0.030 * keel(q.z, 0.14) * -1.0;
        let edge = cut(cut(low - q.y, q.y - low - 0.062), inner + 0.012 * (3 - k) as f32);
        let lift = -0.026 + 0.0055 * k as f32;
        o = add(o, if k == 1 { mat::ARMOR } else { mat::STEEL }, cut(shell(form, lift - 0.013, lift), edge));
        o = add(o, mat::STEEL, vec2(form - lift, cut(low - q.y, inner + 0.012 * (3 - k) as f32) + 0.004).length() - 0.0070);
    }
    let brim = -0.055 + 0.34 * (q.x - 0.10) - 0.030 * keel(q.z, 0.14) - q.y;
    // la piastra di mezzo spunta da sotto quella alta
    let base = if s > 0.0 { mat::ARMOR } else { mat::PAINT };
    let mid = cut(brim, inner + 0.006);
    o = add(o, base, cut(shell(form, -0.024, -0.007), mid));
    o = add(o, mat::STEEL, vec2(form + 0.006, mid + 0.004).length() - 0.0085);
    let brim = brim + 0.062 - 0.05 * keel(q.z, 0.10);
    let edge = cut(brim, inner);
    // scanalature a ventaglio dalla punta della spalla
    let ray = q.z.atan2(q.y + 0.20) * 9.0;
    let far = ((-brim - 0.016) / 0.016).clamp(0.0, 1.0) * ((0.17 - e.x.hypot(e.z) * -1.0 - 0.17) / 0.10).clamp(0.0, 1.0);
    o = add(o, base, cut(shell(form + flute(ray, 0.0075) * far, -0.020, 0.0), edge));
    o = add(o, mat::STEEL, vec2(form - 0.001, edge + 0.004).length() - 0.0090);
    // la buffa: una lama curva in piedi, bassa davanti e alta dietro
    let lean = q.x + 0.072 + 0.22 * (q.y - 0.13) - 0.9 * q.z * q.z;
    let r = vec2(q.y - 0.085, q.z - 0.020).length() - 0.150;
    let stand = cut(r, 0.120 - q.y);
    o = add(o, mat::ARMOR, cut(lean.abs() - 0.0070, stand));
    o = add(o, mat::STEEL, vec2(lean, r).length().max(0.110 - q.y) - 0.0085);
    if s > 0.0 {
        let gaze = vec3(0.80, 0.16, 0.58).normalize();
        let at = c + gaze * 0.186;
        o = eye(o, q, at, gaze, 0.062);
        o = add(o, mat::BRASS, hoop(q, at - gaze * 0.004, gaze, 0.086, 0.0050));
    } else {
        // la targa del reparto, il settimo: smalto su lamiera, fermata ai quattro angoli
        let (u, v) = (q.z, e.y - 0.060);
        let sign = |w: f32, h: f32| cut(cut(u.abs() - w, v.abs() - h), 0.05 - q.x);
        o = add(o, mat::STEEL, cut(shell(form, -0.01, 0.010), sign(0.078, 0.050)));
        let m = ((u + 0.034).abs() - 0.025 * ((v + 0.030) / 0.060).clamp(0.0, 1.0)).abs() - 0.0065;
        let num = m.min((u - 0.018).abs() - 0.0065).min((u - 0.042).abs() - 0.0065).max(v.abs() - 0.030);
        o = add(o, if num < 0.0 { mat::DARK } else { mat::TAPE }, cut(shell(form, -0.01, 0.0135), sign(0.070, 0.042)));
    }
    o
}

/// La cubitiera: una coppa bombata con lo spigolo, una lama sopra e una sotto, e l'ala che copre la piega del braccio.
fn elbow(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let cup = ell(q, vec3(0.0, 0.0, 0.004), vec3(0.092, 0.086, 0.098)) - 0.014 * keel(q.x, 0.055) * (q.z > 0.0) as i32 as f32;
    let back = 0.004 - q.z - 0.10 * q.x;
    let mut o = NONE;
    for y in [-0.076, 0.076] {
        o = add(o, mat::STEEL, cut(shell(cup, -0.004, 0.006), cut((q.y - y).abs() - 0.022, back)));
    }
    let edge = cut(q.y.abs() - 0.064, back);
    o = plate(o, mat::ARMOR, cup, 0.008, edge);
    o = roll(o, mat::STEEL, cup, 0.009, edge, 0.0062);
    // l'ala: un cuore di lamiera, appena concavo
    let (u, v) = (q.y, q.z - 0.004);
    let heart = vec2(u, v).length() - 0.074 - 0.016 * (v.atan2(u.abs() + 1e-4) * 3.0).sin().max(-0.4);
    let x = q.x - 0.096 - 1.6 * (u * u + v * v);
    o = add(o, mat::STEEL, cut(x.abs() - 0.0060, heart));
    o = add(o, mat::STEEL, vec2(x, heart).length() - 0.0062);
    add(o, mat::BRASS, ell(q, vec3(0.098, 0.0, 0.004), vec3(0.012, 0.020, 0.020)))
}

fn fore(p: Vec3, s: f32) -> Shape {
    let a = p.z.atan2(p.x);
    let q = vec3(p.x * s, p.y, p.z);
    let sl = cap(p, Vec3::ZERO, vec3(0.0, -0.12, 0.0), 0.072, 0.074);
    let mut o = add(NONE, mat::DARK, sl - quilt(a, p.y, 5.0));
    // il guanto di cuoio che esce dal bracciale
    let arm = cap(p, vec3(0.0, -0.085, 0.0), vec3(0.0, -0.293, 0.0), 0.088, 0.064) - 0.003 * (p.y * 80.0 + (a * 2.0).sin()).sin();
    o = add(o, mat::HIDE, both(both(arm, p.y + 0.066), -0.290 - p.y));
    // il bracciale: due gusci incernierati, gonfi sul muscolo e stretti al polso, poi il manichino svasato del guanto
    let r = 0.094 + 0.010 * (1.0 - ((p.y + 0.115) / 0.07).powi(2)).max(0.0) - 0.16 * (-p.y - 0.115).max(0.0);
    let form = (p.xz().length() - r) * 0.96;
    let long = cut(p.y + 0.062, -0.232 - p.y);
    o = plate(o, mat::STEEL, form, 0.0, cut(long, q.x - 0.006));
    let top = form - 0.013 * keel(q.z, 0.055);
    o = plate(o, mat::ARMOR, top, 0.006, cut(long, -0.004 - q.x));
    o = roll(o, mat::STEEL, form, 0.007, long, 0.0068);
    let bell = (p.xz().length() - 0.080 - 0.30 * (p.y + 0.262).max(0.0) - 0.10 * (-0.262 - p.y).max(0.0)) * 0.94;
    let cuff = cut(p.y + 0.196, -0.284 - p.y);
    o = add(o, mat::STEEL, cut(shell(bell, -0.006, 0.0050), cuff));
    o = add(o, mat::ARMOR, cut(shell(bell, -0.004, 0.0095), cut(cuff, -0.010 - q.x)));
    add(o, mat::STEEL, vec2(bell - 0.005, p.y + 0.198).length() - 0.0070)
}

/// Lamine sopra una forma: `along` corre lungo il pezzo, `n` lamine, ognuna monta sulla seguente.
fn lames(o: Shape, m: u8, d: f32, along: f32, step: f32, lift: f32, edge: f32) -> Shape {
    let f = (along / step).rem_euclid(1.0);
    add(o, m, cut(shell(d, -0.008, lift + 0.0045 * f), edge))
}
/// Le quattro dita armate, da `a` per `b` fino a `c`: cuoio dentro, lamine sul dorso.
fn digits(mut o: Shape, q: Vec3, joints: impl Fn(usize) -> [Vec3; 3], back: impl Fn(Vec3) -> f32) -> Shape {
    for k in 0..4 {
        let [a, b, c] = joints(k);
        let (d1, d2) = (cap(q, a, b, 0.0165, 0.0155), cap(q, b, c, 0.0155, 0.0130));
        o = add(o, mat::LEATHER, d1.min(d2));
        let u1 = (q - a).dot((b - a).normalize());
        let u2 = (q - b).dot((c - b).normalize());
        o = lames(o, mat::STEEL, d1, -u1, 0.017, 0.0025, back(q - a.lerp(b, 0.5)).max(-u1 - 0.004).max(u1 - a.distance(b) + 0.004));
        o = lames(o, mat::STEEL, d2, -u2, 0.017, 0.0020, back(q - b.lerp(c, 0.5)).max(0.006 - u2).max(u2 - b.distance(c) + 0.004));
        // la nocca
        o = add(o, mat::STEEL, ell(q, a + vec3(0.012, 0.002, 0.0), vec3(0.0135, 0.0125, 0.0130)));
    }
    o
}
const BIG: f32 = 1.20;
fn hand(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.036, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, palm);
    // il dorso: quattro lame larghe che scendono dal polso alle nocche
    o = lames(o, mat::STEEL, palm, q.y, 0.021, 0.0040, cut(cut(q.y - 0.012, -0.090 - q.y), 0.020 - q.x + 0.25 * (q.z - 0.004).abs()));
    let long = [0.0, 0.004, 0.003, -0.004];
    let z = |k: usize| -0.039 + 0.028 * k as f32;
    o = digits(o, q, |k| [vec3(0.038, -0.088, z(k)), vec3(0.030, -0.140 - long[k], z(k)), vec3(-0.012, -0.126 - long[k], z(k))], |e| {
        // il dorso delle dita chiuse guarda in fuori e in basso
        0.001 - e.x.max(-e.y)
    });
    for k in 0..4 {
        o = add(o, mat::LEATHER, cap(q, vec3(-0.012, -0.122 - long[k], z(k)), vec3(-0.038, -0.082, z(k)), 0.0150, 0.0135));
    }
    let joint = vec3(-0.036, -0.058, -0.050);
    let thumb = cap(q, vec3(0.010, -0.030, -0.040), joint, 0.019, 0.0165);
    o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.038, -0.098, -0.046), 0.0165, 0.0145)));
    o = lames(o, mat::STEEL, thumb, q.x, 0.018, 0.0025, cut(q.z + 0.046, -0.030 - q.x));
    (o.0, o.1 * BIG)
}
/// Il pugno con l'indice teso e il pollice alzato: chi indica un nemico.
fn point(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let palm = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.014, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.036, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, palm);
    o = lames(o, mat::STEEL, palm, q.y, 0.021, 0.0040, cut(cut(q.y - 0.012, -0.090 - q.y), 0.020 - q.x + 0.25 * (q.z - 0.004).abs()));
    let z = |k: usize| -0.039 + 0.028 * k as f32;
    let shut = |k: usize| if k == 0 { [vec3(0.038, -0.088, z(0)), vec3(0.036, -0.150, z(0) - 0.002), vec3(0.028, -0.205, z(0) - 0.003)] } else { [vec3(0.038, -0.088, z(k)), vec3(0.030, -0.140, z(k)), vec3(-0.012, -0.126, z(k))] };
    o = digits(o, q, shut, |e| 0.001 - e.x.max(-e.y));
    for k in 1..4 {
        o = add(o, mat::LEATHER, cap(q, vec3(-0.012, -0.122, z(k)), vec3(-0.038, -0.082, z(k)), 0.0150, 0.0135));
    }
    let joint = vec3(-0.020, -0.062, -0.066);
    let thumb = cap(q, vec3(0.010, -0.030, -0.040), joint, 0.019, 0.0165);
    o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.034, -0.104, -0.060), 0.0165, 0.0145)));
    (o.0, o.1 * BIG)
}
fn palm(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z) / BIG;
    let flat = blend(
        cap(q, vec3(0.0, 0.010, 0.0), vec3(0.010, -0.030, 0.0), 0.046, 0.042),
        bx(q, vec3(0.022, -0.062, 0.004), vec3(0.021, 0.042, 0.050), 0.018),
        0.02,
    );
    let mut o = add(NONE, mat::LEATHER, flat);
    o = lames(o, mat::STEEL, flat, q.y, 0.021, 0.0040, cut(cut(q.y - 0.012, -0.090 - q.y), 0.012 - q.x + 0.25 * (q.z - 0.004).abs()));
    let long = [-0.004, 0.010, 0.006, -0.012];
    let z = |k: usize| -0.039 + 0.028 * k as f32;
    o = digits(
        o,
        q,
        |k| {
            let (l, z) = (long[k], z(k));
            [vec3(0.024, -0.092, z), vec3(0.020, -0.146 - l, 0.004 + z * 1.18), vec3(-0.004, -0.192 - l * 1.6, 0.007 + z * 1.36)]
        },
        |e| 0.001 - e.x,
    );
    let joint = vec3(-0.006, -0.066, -0.080);
    let thumb = cap(q, vec3(0.010, -0.030, -0.036), joint, 0.020, 0.0170);
    o = add(o, mat::LEATHER, thumb.min(cap(q, joint, vec3(-0.014, -0.112, -0.098), 0.0165, 0.0140)));
    o = lames(o, mat::STEEL, thumb, q.y, 0.018, 0.0025, cut(-q.x - 0.002, -0.066 - q.y));
    (o.0, o.1 * BIG)
}

/// Il cosciale: una piastra che segue il quadricipite, con lo spigolo davanti, e lo sportello di fianco.
fn thigh(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let a = p.z.atan2(p.x);
    let leg = blend(
        cap(p, Vec3::ZERO, vec3(0.0, -LEG.0, 0.0), 0.122, 0.078),
        ell(p, vec3(0.0, -0.17, 0.006), vec3(0.126, 0.23, 0.130)),
        0.03,
    );
    let mut o = add(NONE, mat::DARK, leg - quilt(a, p.y, 6.0));
    let muscle = ell(p, vec3(0.012 * s, -0.175, -0.022), vec3(0.128, 0.250, 0.128));
    let form = blend(leg - 0.006, muscle, 0.03);
    let top = p.y + 0.085 - 0.55 * q.x + 0.35 * (p.z + 0.06).max(0.0);
    let t = form - 0.022 * keel(p.x, 0.085) * (p.z < 0.0) as i32 as f32;
    // di fianco e dietro
    let side = cut(cut(top + 0.020, -0.330 - p.y), cut(p.z - 0.070, 0.020 - q.x));
    o = plate(o, mat::STEEL, form, 0.007, side);
    let face = cut(cut(top, -0.325 - p.y), cut(p.z + 0.012, -0.095 - q.x));
    let m = if caked(p, -0.330) { mat::GRIME } else { mat::ARMOR };
    o = plate(o, m, t, 0.015, face);
    o = roll(o, mat::STEEL, t, 0.016, face, 0.0075);
    // due lame verso il ginocchio
    for k in 0..2 {
        let y = -0.335 - 0.028 * k as f32;
        o = plate(o, mat::STEEL, form, 0.012 - 0.12 * (p.y - y) - 0.004 * k as f32, cut((p.y - y).abs() - 0.019, p.z - 0.020));
    }
    if s < 0.0 {
        let c = vec3(0.172, -0.205, 0.020);
        o = add(o, mat::LEATHER, cut(shell(form, -0.01, 0.018), (p.y + 0.205).abs() - 0.013));
        o = add(o, mat::GLASS, cap(q, c + Vec3::Y * 0.040, c - Vec3::Y * 0.050, 0.031, 0.031));
        for (y, r, h) in [(0.066, 0.034, 0.012), (-0.076, 0.035, 0.010), (0.0, 0.036, 0.006)] {
            o = add(o, mat::BRASS, disc(q, c + Vec3::Y * y, Vec3::Y, r, h, 0.004));
        }
    }
    o
}

/// La ginocchiera: coppa a punta dolce, due lame per parte, l'ala fuori.
fn knee(p: Vec3, s: f32) -> Shape {
    let q = vec3(p.x * s, p.y, p.z);
    let cup = ell(p, vec3(0.0, 0.0, -0.002), vec3(0.098, 0.104, 0.110)) - 0.020 * keel(p.x, 0.060) * keel(p.y, 0.14) + flute((p.y.abs() - 0.045) / 0.05, 0.003);
    let back = p.z + 0.006;
    let mut o = NONE;
    for (y, lift) in [(-0.082, 0.004), (0.082, 0.004)] {
        let cone = p.xz().length() - 0.094;
        o = add(o, mat::STEEL, cut(shell(cone, -0.010, lift), cut((p.y - y).abs() - 0.024, back)));
        o = add(o, mat::STEEL, vec2(cone - lift, (p.y - y * 1.28).abs()).length().max(back) - 0.0055);
    }
    let edge = cut(p.y.abs() - 0.072 - 0.018 * keel(p.x, 0.07), back);
    o = plate(o, mat::ARMOR, cup, 0.006, edge);
    o = roll(o, mat::STEEL, cup, 0.007, edge, 0.0068);
    let (u, v) = (p.y, p.z + 0.004);
    let heart = vec2(u, v).length() - 0.066 - 0.018 * (v.atan2(u.abs() + 1e-4) * 3.0).sin().max(-0.4);
    let x = q.x - 0.102 - 2.0 * (u * u + v * v);
    o = add(o, mat::STEEL, cut(x.abs() - 0.0060, heart));
    o = add(o, mat::STEEL, vec2(x, heart).length() - 0.0062);
    add(o, mat::BRASS, ell(q, vec3(0.105, 0.0, -0.004), vec3(0.012, 0.018, 0.018)))
}

/// Lo schiniero: due gusci sagomati sulla gamba, tibia tesa davanti, polpaccio pieno dietro, stretti alla caviglia.
fn shin(p: Vec3) -> Shape {
    let a = p.z.atan2(p.x);
    let v = -p.y;
    let mut o = add(NONE, mat::DARK, cap(p, Vec3::ZERO, vec3(0.0, -LEG.1, 0.0), 0.078, 0.062) - quilt(a, p.y, 5.0));
    let calf = 0.038 * (1.0 - ((v - 0.150) / 0.14).powi(2)).max(0.0);
    let r = 0.092 + 0.45 * calf - 0.044 * ((v - 0.12) / 0.24).clamp(0.0, 1.0) + 0.42 * (v - 0.372).max(0.0);
    let form = (p.xz() - vec2(0.0, 0.55 * calf - 0.004)).length() - r;
    let long = cut(p.y + 0.070 - 0.10 * (-p.z).max(0.0), -0.415 - p.y);
    let m = |y: f32, m: u8| if caked(p, y) { mat::GRIME } else { m };
    o = plate(o, m(-0.300, mat::STEEL), form, 0.004, cut(long, 0.002 - p.z));
    let t = form - 0.022 * keel(p.x, 0.070) * (p.z < 0.0) as i32 as f32;
    let face = cut(long, p.z + 0.004);
    o = plate(o, m(-0.310, mat::ARMOR), t, 0.011, face);
    o = roll(o, m(-0.330, mat::STEEL), t, 0.012, face, 0.0070);
    for y in [-0.150, -0.300] {
        o = add(o, mat::LEATHER, cut(shell(form, -0.004, 0.013), cut((p.y - y).abs() - 0.011, 0.006 - p.z)));
    }
    o
}

/// Quanto è largo il piede a `z`, dal tallone alla piega.
fn last(z: f32) -> f32 {
    0.068 + 0.12 * (-z + 0.02).clamp(0.0, 0.14)
}
/// La scarpa d'arme: lame strette che scorrono sul collo del piede, tallone chiuso, suola di cuoio chiodata.
fn foot(p: Vec3) -> Shape {
    let top = 0.036 - 0.50 * (-p.z - 0.030).max(0.0) - 0.60 * (p.z - 0.045).max(0.0);
    // sezione tonda sopra, dritta ai lati
    let up = ((p.y + 0.092) / (top + 0.092).max(0.02)).clamp(0.0, 1.4);
    let shoe = vec2(p.x.abs() / last(p.z), up.powi(2)).length() - 1.0;
    let form = (shoe * 0.060).max(cut(p.z - 0.092, -0.092 - p.y));
    let ends = cut(-BALL - p.z, p.z - 0.100);
    let m = |y: f32, m: u8| if caked(p, y) { mat::GRIME } else { m };
    let mut o = add(NONE, m(-0.050, mat::HIDE), cut(form, ends));
    o = add(o, mat::DARK, cut(p.length() - 0.076, -0.09 - p.y));
    for k in 0..5 {
        let z = -0.018 - 0.024 * k as f32;
        let lift = 0.0125 - 0.14 * (z - p.z) * -1.0;
        let e = cut(cut((p.z - z).abs() - 0.017, -0.080 - p.y), ends);
        o = add(o, m(-0.066, mat::STEEL), cut(shell(form, -0.006, lift.clamp(0.006, 0.015)), e));
    }
    o = add(o, m(-0.060, mat::STEEL), cut(cut(shell(form, -0.006, 0.010), 0.030 - p.z), cut(p.y + 0.012, -0.080 - p.y)));
    let sole = cut(cut(p.x.abs() - last(p.z) - 0.006, (p.y + 0.099).abs() - 0.011), cut(p.z - 0.104, -BALL - p.z));
    let heel = if p.z > 0.040 || p.z < -0.045 { 0.0 } else { 0.007 };
    add(o, mat::DARK, cut(sole, heel - 0.110 - p.y))
}
fn toe(p: Vec3) -> Shape {
    let half = 0.0848 - 7.6 * (-p.z - 0.030).max(0.0).powi(2);
    let top = -0.024 - 0.36 * (-p.z);
    let up = ((p.y + 0.092) / (top + 0.092).max(0.02)).clamp(0.0, 1.4);
    let shoe = vec2(p.x.abs() / half.max(0.02), up.powi(2)).length() - 1.0;
    let form = (shoe * 0.050).max(cut(p.z - 0.004, cut(-0.108 - p.z, -0.092 - p.y)));
    let m = |y: f32, m: u8| if caked(p, y) { mat::GRIME } else { m };
    let mut o = add(NONE, m(-0.066, mat::STEEL), form);
    o = lames(o, m(-0.066, mat::STEEL), form, -p.z, 0.026, 0.0040, cut(cut(-0.070 - p.z, p.z - 0.003), -0.080 - p.y));
    let sole = cut(cut(p.x.abs() - half - 0.006, (p.y + 0.099).abs() - 0.011), cut(p.z - 0.004, -0.116 - p.z));
    add(o, mat::DARK, sole)
}

/// Il braccio dell'ala: un osso di ferro battuto coi suoi snodi e un pistone sottile; le penne sono in `real.rs`.
fn wing(p: Vec3, s: f32) -> Shape {
    let p = vec3(p.x * s, p.y, p.z);
    let end = super::suit::WRIST.extend(0.0);
    let n = vec3(-0.42, 0.907, 0.0);
    // appena arcuato, più grosso alle due teste
    let (d, u) = tube(p, Vec3::ZERO, end * 0.5 + n * 0.030, end, 0.021, 0.018);
    let mut o = add(NONE, mat::CAST, d - 0.009 * (2.0 * u - 1.0).powi(4));
    // tre fasce che lo stringono, coi penduncoli del pistone
    for k in [0.24, 0.52, 0.78] {
        o = add(o, mat::STEEL, cut(d - 0.006, (u - k).abs() * 0.31 - 0.008));
    }
    let (a, b) = (end * 0.16 + n * 0.052, end * 0.82 + n * 0.056);
    o = add(o, mat::STEEL, cap(p, a, a.lerp(b, 0.58), 0.0125, 0.0125));
    o = add(o, mat::BRASS, cap(p, a.lerp(b, 0.5), b, 0.0065, 0.0065));
    for (q, k) in [(a, 0.16), (b, 0.82)] {
        o = add(o, mat::STEEL, cap(p, end * k, q, 0.0100, 0.0090));
        o = add(o, mat::BRASS, disc(p, q, Vec3::Z, 0.0140, 0.0170, 0.004));
    }
    // gli snodi: due dischi col perno; quello del polso è un occhio
    o = add(o, mat::STEEL, disc(p, Vec3::ZERO, Vec3::Z, 0.040, 0.030, 0.006));
    o = add(o, mat::BRASS, disc(p, Vec3::ZERO, Vec3::Z, 0.018, 0.036, 0.004));
    o = add(o, mat::STEEL, disc(p, end, Vec3::Z, 0.056, 0.030, 0.008));
    o = add(o, mat::BRASS, hoop(p, end + Vec3::Z * 0.030, Vec3::Z, 0.052, 0.0050));
    eye(o, p, end + Vec3::Z * 0.026, Vec3::Z, 0.040)
}

/// La forma di un pezzo nel grado 2; niente per quelli che restano come sono (testa, ali, fiamma, turibolo).
pub fn slim(l: Limb, p: Vec3) -> Option<Shape> {
    Some(match l {
        Body => body(p),
        Waist => waist(p),
        Hips => hips(p),
        Tail => tail(p, false),
        Train => tail(p, true),
        TassetL => tasset(p, -1.0),
        TassetR => tasset(p, 1.0),
        PadL => pad(p, -1.0),
        PadR => pad(p, 1.0),
        ElbowL => elbow(p, -1.0),
        ElbowR => elbow(p, 1.0),
        KneeL => knee(p, -1.0),
        KneeR => knee(p, 1.0),
        ToeL | ToeR => toe(p),
        ApronL => apron(p, -1.0, false),
        ApronR => apron(p, 1.0, false),
        FlapL => apron(p, -1.0, true),
        FlapR => apron(p, 1.0, true),
        ArmL => upper(p, -1.0),
        ArmR => upper(p, 1.0),
        ForeL => fore(p, -1.0),
        ForeR => fore(p, 1.0),
        HandL => hand(p, -1.0),
        HandR => hand(p, 1.0),
        PalmL => palm(p, -1.0),
        PalmR => palm(p, 1.0),
        PointL => point(p, -1.0),
        LegL => thigh(p, -1.0),
        LegR => thigh(p, 1.0),
        ShinL | ShinR => shin(p),
        FootL | FootR => foot(p),
        WingL => wing(p, -1.0),
        WingR => wing(p, 1.0),
        _ => return None,
    })
}

/// Un punto della superficie: si parte da `from` e si va lungo `way` finché non si tocca. Restituisce anche il verso.
fn land(f: &dyn Fn(Vec3) -> f32, from: Vec3, way: Vec3) -> Option<(Vec3, Vec3)> {
    let (way, mut p) = (way.normalize(), from);
    for _ in 0..90 {
        let d = f(p);
        if d < 0.0006 {
            let e = 0.004;
            let g = |a: Vec3| f(p + a * e) - f(p - a * e);
            return Some((p, vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(-way)));
        }
        p += way * (d * 0.8).clamp(0.0006, 0.05);
        if p.distance(from) > 0.6 {
            break;
        }
    }
    None
}
/// Ribattini, fibbie e cerniere: troppo piccoli per i cubetti, quindi fatti uno a uno e posati sulla superficie.
pub fn fittings(l: Limb, f: &dyn Fn(Vec3) -> f32) -> Option<Mesh> {
    let mut s = Smith::default();
    let side = if matches!(l, PadL | ElbowL | KneeL | ArmL | ForeL | HandL | PalmL | PointL | LegL | ShinL | TassetL) { -1.0 } else { 1.0 };
    let at = |x: f32, y: f32, z: f32| vec3(x * side, y, z);
    let stud = |s: &mut Smith, from: Vec3, way: Vec3, r: f32, m: u8| {
        let Some((p, n)) = land(f, from, way) else { return };
        let t = Transform::from_translation(p - n * 0.001).with_rotation(Quat::from_rotation_arc(Vec3::Y, n));
        let dome = [vec2(r, 0.0), vec2(r * 0.86, r * 0.42), vec2(r * 0.45, r * 0.68), vec2(0.0, r * 0.74)];
        s.within(t, |s| s.turn(Vec3::ZERO, &dome, (0.0, TAU), 9, true, 0.0, m));
    };
    // fibbia: telaio di filo, ardiglione, e la punta della cinghia che avanza
    let buckle = |s: &mut Smith, from: Vec3, way: Vec3, along: Vec3, w: f32| {
        let Some((p, n)) = land(f, from, way) else { return };
        let x = along.reject_from(n).normalize_or(Vec3::X);
        let t = Transform::from_translation(p + n * 0.003).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, n, x.cross(n))));
        s.within(t, |s| {
            let c = |a: f32, b: f32| vec3(a * w * 0.62, 0.002, b * w);
            s.wire(&[c(-1.0, -0.8), c(-0.8, -1.0), c(0.8, -1.0), c(1.0, -0.8), c(1.0, 0.8), c(0.8, 1.0), c(-0.8, 1.0), c(-1.0, 0.8), c(-1.0, -0.8)], w * 0.16, 6, mat::STEEL);
            s.wire(&[c(-1.0, 0.0), c(0.0, 0.0) + Vec3::Y * w * 0.2, c(1.15, 0.0)], w * 0.10, 5, mat::STEEL);
        });
    };
    match l {
        Body => {
            for x in [-1.0f32, 1.0] {
                // lungo la panziera e sul bordo del petto
                for (a, y) in [(0.150, 0.165), (0.215, 0.140), (0.290, 0.128)] {
                    stud(&mut s, vec3(a * x * 1.13, y, -0.50), Vec3::Z, 0.0075, mat::STEEL);
                }
                for (a, y) in [(0.060, 0.425), (0.115, 0.425), (0.262, 0.455)] {
                    stud(&mut s, vec3(a * x * 1.13, y, -0.50), Vec3::Z, 0.0065, mat::STEEL);
                }
                // attorno allo sportello
                for (a, y) in [(0.118, 0.100), (0.118, 0.190), (0.095, 0.290), (0.045, 0.352)] {
                    stud(&mut s, vec3(a * x * 1.13, y, -0.50), Vec3::Z, 0.0060, mat::BRASS);
                }
                // le cinghie ai fianchi, tra petto e schiena
                for y in [0.080, 0.180] {
                    buckle(&mut s, vec3(0.60 * x, y, 0.010), Vec3::NEG_X * x, Vec3::Z, 0.018);
                }
                for y in [0.335, 0.480] {
                    stud(&mut s, vec3(0.13 * x, y, 0.60), Vec3::NEG_Z, 0.0070, mat::STEEL);
                }
            }
        }
        Waist => {
            for k in 0..5 {
                for a in [0.35f32, 1.0, PI - 1.0, PI - 0.35] {
                    let d = vec3(a.cos(), 0.0, -a.sin());
                    stud(&mut s, d * 0.5 + Vec3::Y * (0.022 - 0.036 * k as f32), -d, 0.0062, mat::STEEL);
                }
            }
        }
        Hips => {
            for k in 0..4 {
                for a in [0.15f32, 0.75, PI - 0.75, PI - 0.15, -0.6, PI + 0.6] {
                    let d = vec3(a.cos(), 0.0, -a.sin());
                    stud(&mut s, d * 0.55 + Vec3::Y * (0.044 - 0.034 * k as f32), -d, 0.0065, mat::STEEL);
                }
            }
            for x in [-0.14, 0.14] {
                buckle(&mut s, vec3(x, 0.078, -0.50), Vec3::Z, Vec3::X, 0.030);
            }
        }
        TassetL | TassetR => {
            for y in [-0.040f32, -0.076, -0.112, -0.150] {
                for x in [-0.075, 0.075] {
                    stud(&mut s, at(x, y, -0.2), Vec3::Z, 0.0065, mat::STEEL);
                }
            }
            for x in [-0.055, 0.055] {
                buckle(&mut s, at(x, -0.005, -0.2), Vec3::Z, Vec3::Y, 0.017);
            }
        }
        PadL | PadR => {
            for k in 0..4 {
                for z in [-0.120f32, 0.120] {
                    stud(&mut s, at(0.42, -0.175 + 0.038 * k as f32, z), Vec3::NEG_X * side, 0.0070, mat::STEEL);
                }
            }
            for z in [-0.13f32, -0.065, 0.0, 0.065, 0.13] {
                stud(&mut s, at(-0.050, 0.42, z), Vec3::NEG_Y, 0.0070, mat::BRASS);
            }
            if l == PadL {
                for (z, y) in [(-0.074, 0.058), (0.074, 0.058), (-0.074, -0.028), (0.074, -0.028)] {
                    stud(&mut s, at(0.42, y, z), Vec3::NEG_X * side, 0.0058, mat::BRASS);
                }
            }
        }
        ArmL | ArmR => {
            for y in [-0.070, -0.098, -0.126, -0.170, -0.245] {
                for z in [-0.085f32, 0.085] {
                    stud(&mut s, at(0.25, y, z), vec3(-side, 0.0, -z * 2.0), 0.0060, mat::STEEL);
                }
            }
        }
        ForeL | ForeR => {
            // cerniere in fuori, fibbie in dentro
            for y in [-0.100f32, -0.190] {
                if let Some((p, n)) = land(f, at(0.0, y, 0.30), Vec3::NEG_Z) {
                    s.rod(p + n * 0.003 - Vec3::Y * 0.016, p + n * 0.003 + Vec3::Y * 0.016, 0.0058, 8, mat::STEEL);
                }
                buckle(&mut s, at(0.0, y, -0.30), Vec3::Z, Vec3::X, 0.013);
            }
            for z in [-0.05f32, 0.05] {
                stud(&mut s, at(0.25, -0.215, z), Vec3::NEG_X * side, 0.0056, mat::STEEL);
                stud(&mut s, at(0.25, -0.272, z), Vec3::NEG_X * side, 0.0056, mat::STEEL);
            }
        }
        LegL | LegR => {
            for y in [-0.150f32, -0.260] {
                buckle(&mut s, at(0.40, y, 0.030), Vec3::NEG_X * side, Vec3::Z, 0.016);
            }
            for (x, y) in [(-0.07, -0.300), (0.07, -0.300), (-0.07, -0.336), (0.07, -0.336), (-0.07, -0.364), (0.07, -0.364)] {
                stud(&mut s, at(x * 1.22, y, -0.40), Vec3::Z, 0.0062, mat::STEEL);
            }
        }
        ShinL | ShinR => {
            for y in [-0.150f32, -0.300] {
                for x in [-1.0f32, 1.0] {
                    buckle(&mut s, vec3(0.30 * x, y, 0.034), Vec3::NEG_X * x, Vec3::Z, 0.013);
                    stud(&mut s, vec3(0.30 * x, y - 0.045, -0.016), Vec3::NEG_X * x, 0.0055, mat::STEEL);
                }
            }
        }
        FootL | FootR => {
            for k in 0..5 {
                for x in [-1.0f32, 1.0] {
                    stud(&mut s, vec3(0.20 * x, -0.055, -0.018 - 0.024 * k as f32), Vec3::NEG_X * x, 0.0048, mat::STEEL);
                }
            }
        }
        _ => return None,
    }
    Some(s.done())
}

/// Un occhio piccolo che guarda in su: bulbo, iride accesa, pupilla, e due palpebre di metallo. Mezza larghezza `r`.
pub(super) fn peep(s: &mut Smith, r: f32) {
    let ball = |a: f32, b: f32, lift: f32| -> Vec<Vec2> {
        (0..=3).map(|k| a + (b - a) * k as f32 / 3.0).map(|w| vec2(w, (1.0 - w * w).max(0.0).sqrt() * 0.62 - 0.30 + lift) * r).collect()
    };
    s.turn(Vec3::ZERO, &[vec2(1.25, -0.5) * r, vec2(1.25, 0.02) * r, vec2(1.12, 0.12) * r, vec2(0.90, 0.08) * r], (0.0, TAU), 10, true, 0.0, mat::STEEL);
    s.turn(Vec3::ZERO, &ball(0.98, 0.50, 0.0), (0.0, TAU), 10, true, 0.0, mat::TAPE);
    s.turn(Vec3::ZERO, &ball(0.52, 0.20, 0.02), (0.0, TAU), 10, true, 0.0, mat::VISOR);
    s.turn(Vec3::ZERO, &ball(0.22, 0.0, 0.03), (0.0, TAU), 8, true, 0.0, mat::DARK);
    for side in [-1.0f32, 1.0] {
        // due file: l'orlo della palpebra e la piega dietro
        for (open, high, w) in [(0.50, 0.30, 0.13), (0.78, 0.17, 0.17)] {
            let path: Vec<Vec3> = (0..=6)
                .map(|k| k as f32 / 3.0 - 1.0)
                .map(|u| vec3(u * 1.06, 0.06 + high * (1.0 - u * u), side * open * (1.0 - u * u)) * r)
                .collect();
            s.wire(&path, w * r, 4, mat::STEEL);
        }
    }
}
/// Ruote e aureola: anelli torniti, troppo sottili per i cubetti. Le misure sono quelle di `suit.rs`.
pub fn rings(l: Limb) -> Option<Mesh> {
    use super::suit::{CROWN, HOOP};
    let mut s = Smith::default();
    let k = CROWN;
    // un profilo chiuso, percorso in senso antiorario
    let ring = |s: &mut Smith, r: f32, p: &[(f32, f32)], n: usize, m: u8| {
        let mut p: Vec<Vec2> = p.iter().map(|(x, y)| vec2(r + x, *y) * k).collect();
        p.push(p[0]);
        s.turn(Vec3::ZERO, &p, (0.0, TAU), n, true, 0.0, m);
    };
    let round = |w: f32| -> Vec<(f32, f32)> { (0..8).map(|i| Vec2::from_angle(i as f32 * TAU / 8.0) * w).map(|v| (v.x, v.y)).collect() };
    let spin = |a: f32| Quat::from_rotation_y(-a);
    let (r, n, size) = match l {
        Wheel => (0.335, 8, 0.030),
        Rim => (0.420, 10, 0.031),
        Halo => {
            ring(&mut s, HOOP, &round(0.0125), 72, mat::HALO);
            for i in 0..4 {
                let a = (i as f32 + 0.5) * TAU / 4.0;
                let t = Transform::from_rotation(spin(a)) * Transform::from_xyz(HOOP * k, 0.0, 0.0);
                s.within(t, |s| {
                    for z in [-0.034, 0.034] {
                        s.bx(vec3(0.004, 0.0, z) * k, vec3(0.032, 0.027, 0.008) * k, 0.004, mat::STEEL);
                    }
                    s.bx(vec3(-0.018, 0.0, 0.0) * k, vec3(0.009, 0.022, 0.044) * k, 0.003, mat::CAST);
                    s.rod(vec3(0.026, 0.0, -0.052) * k, vec3(0.026, 0.0, 0.052) * k, 0.018 * k, 12, mat::DARK);
                });
            }
            return Some(s.done());
        }
        _ => return None,
    };
    // il cerchione: due guance e un canale scavato fuori e dentro
    ring(&mut s, r, &[(0.004, -0.040), (0.004, 0.040), (-0.004, 0.040), (-0.004, -0.040)], 60, mat::CAST);
    for y in [-0.040, 0.040] {
        let p: Vec<(f32, f32)> = [(0.014, -0.006), (0.014, 0.004), (0.010, 0.008), (-0.010, 0.008), (-0.014, 0.004), (-0.014, -0.006), (-0.010, -0.009), (0.010, -0.009)].map(|(a, b)| (a, b + y)).to_vec();
        ring(&mut s, r, &p, 60, mat::STEEL);
    }
    for i in 0..n {
        let a = i as f32 * TAU / n as f32;
        for (side, big) in [(1.0f32, 1.0), (-1.0, 0.85)] {
            // il bulbo guarda in fuori (o verso il centro), la mandorla segue il cerchio
            let t = Transform::from_rotation(spin(a)) * Transform::from_xyz((r + side * 0.006) * k, 0.0, 0.0);
            let up = Transform::from_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::Z * side, Vec3::X * side, Vec3::Y)));
            s.within(t * up, |s| peep(s, size * big * k));
        }
        // tra un occhio e l'altro, una staffa chiodata
        let t = Transform::from_rotation(spin(a + PI / n as f32)) * Transform::from_xyz(r * k, 0.0, 0.0);
        s.within(t, |s| {
            s.bx(Vec3::ZERO, vec3(0.017, 0.052, 0.010) * k, 0.003, mat::STEEL);
            for y in [-0.022, 0.022] {
                s.rod(vec3(-0.021, y, 0.0) * k, vec3(0.021, y, 0.0) * k, 0.0055 * k, 7, mat::BRASS);
            }
        });
    }
    Some(s.done())
}

/// Quanto sono fitti i cubetti rispetto al disegno di prima: orli e lame sottili ne chiedono di più.
pub fn finer(l: Limb) -> f32 {
    match l {
        Body | PadL | PadR | Hips | Waist => 0.98,
        HandL | HandR | PalmL | PalmR | PointL => 0.90,
        Tail | Train | ApronL | ApronR | FlapL | FlapR => 0.80,
        LegL | LegR | ShinL | ShinR | ArmL | ArmR | ForeL | ForeR => 0.90,
        Head => 0.80,
        WingL | WingR => 0.65,
        _ => 0.90,
    }
}
