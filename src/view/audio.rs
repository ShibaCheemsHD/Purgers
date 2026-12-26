//! Suoni generati dal codice, segnaposto: nessun file esterno e nessuna licenza da gestire.
use super::opts::Opts;
use super::{Look, View};
use crate::sim::{Ev, Snd};
use bevy::audio::Volume;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;

const RATE: u32 = 32_000;

#[derive(Resource)]
pub struct Bank(HashMap<u8, Vec<Handle<AudioSource>>>);

struct Noise(u32, f32, f32);
impl Noise {
    fn white(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
    /// Rumore filtrato: `k` vicino a 0 = cupo, 1 = aspro.
    fn low(&mut self, k: f32) -> f32 {
        let w = self.white();
        self.1 += (w - self.1) * k;
        self.2 += (self.1 - self.2) * k;
        self.2
    }
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    let peak = samples.iter().fold(0.01_f32, |a, s| a.max(s.abs()));
    for s in samples {
        b.extend(((s / peak * 0.9 * 32767.0) as i16).to_le_bytes());
    }
    b
}

fn synth(s: Snd, seed: u32) -> Vec<f32> {
    let mut n = Noise(seed.wrapping_mul(7919) + 13, 0.0, 0.0);
    let var = 0.9 + 0.2 * (seed as f32 * 0.37).fract();
    let len = match s {
        Snd::Shot => 0.28,
        Snd::Slug => 0.75,
        Snd::Plate => 0.16,
        Snd::Flesh => 0.18,
        Snd::Stone => 0.22,
        Snd::Crack => 0.45,
        Snd::Roar => 1.15,
        Snd::Grunt => 0.45,
        Snd::Groan => 1.0,
        Snd::Whoosh => 0.40,
        Snd::Thud => 0.45,
        Snd::Splat => 0.6,
        Snd::Boom => 1.6,
        Snd::Crumble => 1.3,
        Snd::Glass => 0.55,
        Snd::Wood => 0.28,
        Snd::Metal => 0.6,
        Snd::Flame => 0.45,
        Snd::Steam => 1.1,
        Snd::Trill => 0.75,
        Snd::Call => 1.0,
        Snd::Bell => 3.2,
        Snd::Winch => 4.0,
    };
    let count = (len * RATE as f32) as usize;
    let mut ph = 0.0_f32;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let u = t / len;
        let decay = |k: f32| (-t * k).exp();
        // tono che scende da a verso b
        let mut tone = |a: f32, b: f32, k: f32| {
            ph += (b + (a - b) * (-t * k).exp()) * var / RATE as f32;
            (ph * TAU).sin()
        };
        let v = match s {
            Snd::Shot => {
                // sotto lo schiocco c'è la botta del pistone
                let thump = (t * 62.0 * var * TAU).sin() * decay(15.0) * 1.3;
                thump + tone(420.0, 90.0, 38.0) * decay(24.0) * 0.8 + n.low(0.5) * decay(26.0) * 1.7
            }
            Snd::Slug => {
                tone(190.0, 34.0, 13.0) * decay(6.0) * 1.5 + n.low(0.35) * decay(9.0) * 1.8 + n.white() * decay(70.0)
            }
            Snd::Plate => tone(1500.0, 620.0, 30.0) * decay(34.0) * 0.5 + n.low(0.8) * decay(40.0) * 1.2,
            Snd::Flesh => tone(180.0, 70.0, 20.0) * decay(20.0) * 0.6 + n.low(0.18) * decay(18.0) * 3.0,
            Snd::Stone => n.low(0.5) * decay(22.0) * 1.6 + tone(320.0, 120.0, 30.0) * decay(28.0) * 0.4,
            Snd::Crack => {
                let burst = [0.0, 0.05, 0.085, 0.16]
                    .iter()
                    .map(|s| if t > *s { (-(t - s) * 60.0).exp() } else { 0.0 })
                    .sum::<f32>();
                n.low(0.7) * burst * 1.7 + n.low(0.12) * decay(8.0) * 2.0 + tone(140.0, 50.0, 9.0) * decay(9.0) * 0.8
            }
            Snd::Roar | Snd::Grunt | Snd::Groan => {
                let f = match s {
                    Snd::Roar => 74.0 + 34.0 * (u * 3.0).sin(),
                    Snd::Grunt => 92.0 - 40.0 * u,
                    _ => 78.0 - 42.0 * u,
                };
                ph += f * var * (1.0 + 0.10 * n.low(0.02) * 8.0) / RATE as f32;
                // dente di sega saturato con raschio: una gola grande
                let saw = (ph.fract() * 2.0 - 1.0) + ((ph * 1.51).fract() * 2.0 - 1.0) * 0.6;
                let rasp = 1.0 + 0.7 * (t * TAU * 27.0).sin();
                let env = (u * 12.0).min(1.0) * (1.0 - u).powf(0.8);
                ((saw * rasp * 1.4).tanh() * 0.7 + n.low(0.25) * 1.8 * rasp) * env
            }
            Snd::Whoosh => n.low(0.08 + 0.25 * (u * 3.14).sin()) * (u * 3.14).sin().powi(2) * 3.0,
            Snd::Thud => tone(120.0, 32.0, 16.0) * decay(9.0) * 1.5 + n.low(0.10) * decay(13.0) * 3.0,
            Snd::Splat => {
                n.low(0.22) * decay(9.0) * 3.0 * (1.0 + 0.6 * (t * 170.0).sin()) + tone(260.0, 60.0, 12.0) * decay(12.0)
            }
            Snd::Boom => {
                tone(150.0, 26.0, 6.0) * decay(2.9) * 1.6 + n.low(0.09) * decay(3.4) * 5.0 + n.white() * decay(45.0)
            }
            Snd::Glass => {
                // tanti tintinnii acuti che si spargono
                let ring = [2100.0, 3150.0, 4400.0, 5200.0]
                    .iter()
                    .enumerate()
                    .map(|(k, f)| {
                        let s = t - k as f32 * 0.045 * var;
                        if s > 0.0 { (s * f * var * TAU).sin() * (-s * 16.0).exp() } else { 0.0 }
                    })
                    .sum::<f32>();
                ring * 0.35 + n.white() * decay(30.0) * 0.9
            }
            Snd::Wood => tone(420.0, 170.0, 40.0) * decay(26.0) * 0.9 + n.low(0.6) * decay(38.0) * 1.8,
            Snd::Metal => {
                let ring = [310.0, 742.0, 1190.0, 1873.0].iter().map(|f| (t * f * var * TAU).sin()).sum::<f32>();
                ring * 0.3 * decay(7.0) + n.low(0.8) * decay(50.0) * 1.5
            }
            Snd::Steam => {
                // colpo secco, poi un soffio che si spegne
                let hiss = n.white() * 0.5 + n.low(0.7) * 1.2;
                hiss * ((-t * 3.2).exp() * (t * 60.0).min(1.0)) + n.low(0.08) * decay(14.0) * 4.0
            }
            Snd::Trill => {
                // tacche d'osso sfregate in fretta, sempre più acute
                let f = 900.0 + 700.0 * u;
                let click = (-((t * 34.0 * var).fract()) * 7.0).exp();
                ph += f * var / RATE as f32;
                ((ph * TAU).sin() * 0.8 + n.low(0.8) * 0.9) * click * (1.0 - u).sqrt()
            }
            Snd::Call => {
                // un verso che sale, si spezza e resta in alto: si riconosce tra i ruggiti
                let f = 120.0 + 260.0 * (u * 2.2).min(1.0) - 40.0 * u + 16.0 * (t * TAU * 13.0).sin();
                ph += f * var / RATE as f32;
                let saw = (ph.fract() * 2.0 - 1.0) + ((ph * 2.02).fract() * 2.0 - 1.0) * 0.5;
                let env = (u * 9.0).min(1.0) * (1.0 - u).powf(0.6);
                ((saw * 1.6).tanh() * 0.7 + n.low(0.4) * 1.1) * env
            }
            Snd::Bell => {
                // rintocco pieno: le parziali alte muoiono prima
                [
                    (98.0, 1.0, 0.9),
                    (196.0, 0.8, 1.2),
                    (235.0, 0.6, 1.5),
                    (294.0, 0.5, 1.9),
                    (392.0, 0.5, 2.4),
                    (784.0, 0.25, 4.5),
                ]
                .iter()
                .map(|(f, a, k): &(f32, f32, f32)| (t * f * TAU).sin() * a * (-t * k).exp())
                .sum::<f32>()
            }
            Snd::Winch => {
                // argano: motore basso, e i denti che scattano sempre più radi
                let click = (-((t * (11.0 - 5.0 * u)).fract()) * 16.0).exp();
                let motor = ((t * 46.0 * TAU).sin() * 2.5).tanh() * 0.5 + (t * 92.6 * TAU).sin() * 0.2;
                (motor + click * (n.low(0.7) * 1.5 + (t * 640.0 * TAU).sin() * 0.35)) * (1.0 - u).sqrt()
            }
            Snd::Flame => n.low(0.16 + 0.05 * (t * 40.0).sin()) * (u * 3.14).sin() * 2.6 + n.white() * 0.10 * (1.0 - u),
            Snd::Crumble => {
                let grit = if n.white() > 0.985 - 0.02 * (1.0 - u) { 1.4 } else { 0.0 };
                n.low(0.11) * 3.4 * decay(2.6) * (1.0 + 0.7 * n.low(0.01) * 9.0) + grit * n.white() * decay(2.5)
            }
        };
        // attacco e coda senza schiocchi
        out.push(v * (t * 900.0).min(1.0) * ((1.0 - u) * 14.0).min(1.0));
    }
    out
}

const ALL: [Snd; 23] = [
    Snd::Shot,
    Snd::Slug,
    Snd::Plate,
    Snd::Flesh,
    Snd::Stone,
    Snd::Crack,
    Snd::Roar,
    Snd::Grunt,
    Snd::Groan,
    Snd::Whoosh,
    Snd::Thud,
    Snd::Splat,
    Snd::Boom,
    Snd::Crumble,
    Snd::Glass,
    Snd::Wood,
    Snd::Metal,
    Snd::Flame,
    Snd::Steam,
    Snd::Trill,
    Snd::Call,
    Snd::Bell,
    Snd::Winch,
];

pub fn setup(mut cmd: Commands, mut src: ResMut<Assets<AudioSource>>) {
    let mut bank = HashMap::new();
    for s in ALL {
        let v = (0..3).map(|k| src.add(AudioSource { bytes: wav(&synth(s, k + s as u32 * 5)).into() })).collect();
        bank.insert(s as u8, v);
    }
    cmd.insert_resource(Bank(bank));
}

pub fn play(
    mut cmd: Commands,
    view: Res<View>,
    look: Res<Look>,
    opts: Res<Opts>,
    bank: Res<Bank>,
    mut n: Local<usize>,
) {
    let mut played = [0u8; ALL.len()];
    for e in &view.pending {
        let Ev::Sound(s, at, vol) = e else { continue };
        let k = &mut played[*s as usize];
        *k += 1;
        if *k > 2 {
            continue; // non più di due uguali nello stesso istante
        }
        let base = match s {
            Snd::Shot => 0.42,
            Snd::Steam | Snd::Bell | Snd::Winch | Snd::Call => 0.8,
            Snd::Flame => 0.22,
            Snd::Slug | Snd::Boom => 0.85,
            Snd::Crack | Snd::Crumble | Snd::Roar => 0.75,
            _ => 0.5,
        };
        let far = 1.0 / (1.0 + (at.distance(look.cam.translation) / 9.0).powi(2));
        *n += 1;
        let list = &bank.0[&(*s as u8)];
        cmd.spawn((
            AudioPlayer::new(list[*n % list.len()].clone()),
            PlaybackSettings {
                volume: Volume::Linear(base * vol * far * opts.volume()),
                speed: 0.94 + 0.03 * (*n % 5) as f32,
                ..PlaybackSettings::DESPAWN
            },
        ));
    }
}

#[test]
fn i_suoni_non_sono_vuoti_o_rotti() {
    for s in ALL {
        let v = synth(s, 1);
        let peak = v.iter().fold(0.0_f32, |a, x| a.max(x.abs()));
        assert!(v.iter().all(|x| x.is_finite()) && peak > 0.1 && peak < 20.0, "{s:?} {peak}");
        assert_eq!(&wav(&v)[..4], b"RIFF");
    }
}
