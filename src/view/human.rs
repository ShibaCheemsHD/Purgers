//! Come si muove un corpo umano vero: curve misurate su persone riprese in laboratorio, usate in `motion.rs` come base di ogni
//! passo. Il passo lento viene da un uomo massiccio che cammina, corsetta e corsa da due atleti.
//! Dati: mocap.cs.cmu.edu, liberi anche per uso commerciale ("The data used in this project was obtained from
//! mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217"). Riprese 17_08, 37_01, 35_17, 09_01.
//!
//! La fase 0 è il tallone destro che tocca terra. Lunghezze in gambe (anca-caviglia), angoli in gradi.
use std::f32::consts::TAU;

/// Coefficienti di Fourier: media, poi coseno e seno di ogni armonica.
type Wave = [f32; 9];
/// Passo di un uomo massiccio.
const STRIDE: [Wave; 9] = [
    [0.000, -0.037, -0.016, 0.001, 0.000, -0.001, -0.003, 0.000, 0.000], // bacino: di lato
    [0.000, -0.001, 0.001, -0.006, -0.021, 0.000, 0.000, -0.000, -0.001], // in su
    [0.000, 0.002, -0.001, -0.014, 0.011, 0.000, 0.000, -0.000, -0.001], // in avanti
    [0.000, -0.352, -2.778, 0.117, 0.243, -0.250, 0.353, 0.032, 0.089], // giro
    [-0.231, 0.023, -0.319, 0.363, -0.353, -0.010, -0.083, -0.189, -0.068], // inclinazione avanti
    [0.000, 4.654, -0.605, 0.043, 0.003, 0.350, 0.437, 0.050, 0.042], // inclinazione a destra
    [-0.000, 3.583, -2.623, 0.012, 0.217, -0.690, 0.661, 0.048, 0.072], // petto: giro
    [-2.091, -0.549, -0.388, 0.641, -1.030, -0.012, -0.170, 0.102, -0.012], // inclinazione avanti
    [-0.000, 7.350, 1.343, -0.033, -0.126, 0.096, 0.001, -0.018, -0.057], // inclinazione a destra
];
/// Corsetta.
const JOG: [Wave; 9] = [
    [0.000, -0.006, 0.002, -0.001, -0.003, -0.001, 0.001, -0.001, -0.000], // bacino: di lato
    [0.000, 0.001, -0.000, -0.004, -0.051, 0.000, 0.001, 0.002, 0.001], // in su
    [-0.001, 0.011, -0.003, 0.013, -0.014, 0.000, 0.001, 0.001, 0.003], // in avanti
    [0.000, 5.730, -0.091, 0.313, 0.036, -0.033, 0.595, -0.227, -0.152], // giro
    [3.323, 0.238, 0.807, -1.221, -0.578, 0.136, 0.387, -0.450, -0.225], // inclinazione avanti
    [-0.000, 1.783, -3.791, -0.256, -0.173, 0.651, -1.118, 0.165, -0.052], // inclinazione a destra
    [-0.000, 10.048, -4.437, 0.387, 0.433, 0.152, 0.532, 0.085, 0.043], // petto: giro
    [8.277, -0.777, 1.476, -0.606, 2.398, 0.290, 0.688, 0.104, 0.009], // inclinazione avanti
    [0.000, 2.909, 0.209, 0.156, 0.158, -0.136, 0.302, -0.134, -0.027], // inclinazione a destra
];
/// Corsa.
const SPRINT: [Wave; 9] = [
    [-0.000, -0.000, -0.000, 0.001, 0.001, -0.002, 0.002, 0.000, 0.000], // bacino: di lato
    [0.000, 0.008, -0.019, -0.018, -0.043, 0.002, 0.000, 0.000, -0.002], // in su
    [-0.000, -0.011, -0.002, 0.009, -0.016, 0.001, 0.000, 0.003, 0.002], // in avanti
    [0.000, 3.307, 1.282, 0.068, -0.199, -0.288, -0.973, -0.288, -0.217], // giro
    [3.384, 0.473, -0.053, -1.330, -0.827, -0.106, 0.318, -0.256, -0.008], // inclinazione avanti
    [-0.000, 1.463, -4.886, 0.327, -0.039, 0.440, -1.375, -0.087, 0.029], // inclinazione a destra
    [0.000, 7.446, -5.825, 0.075, 0.564, 0.059, 1.068, 0.055, -0.041], // petto: giro
    [11.237, -0.028, 1.184, 0.496, 2.349, 0.323, 0.285, -0.355, -0.049], // inclinazione avanti
    [0.000, 3.945, 0.797, -0.114, 0.617, 0.068, 0.664, 0.253, 0.092], // inclinazione a destra
];
/// Piede in volo: quanta strada ha fatto; passo, corsetta, corsa.
const GLIDE: [[f32; 13]; 3] = [
    [0.000, 0.054, 0.125, 0.205, 0.293, 0.392, 0.503, 0.624, 0.747, 0.856, 0.935, 0.979, 1.000],
    [0.000, 0.045, 0.095, 0.163, 0.248, 0.348, 0.457, 0.568, 0.688, 0.811, 0.912, 0.973, 1.000],
    [0.000, 0.039, 0.085, 0.153, 0.246, 0.356, 0.462, 0.572, 0.698, 0.826, 0.931, 0.986, 1.000],
];
/// Piede in volo: altezza della caviglia sopra quella a piede piatto.
const LIFT: [[f32; 13]; 3] = [
    [0.099, 0.136, 0.177, 0.205, 0.208, 0.174, 0.120, 0.065, 0.025, 0.010, 0.007, -0.002, -0.015],
    [0.132, 0.183, 0.236, 0.273, 0.297, 0.290, 0.253, 0.194, 0.130, 0.081, 0.060, 0.036, -0.003],
    [0.114, 0.191, 0.289, 0.381, 0.445, 0.440, 0.387, 0.289, 0.186, 0.117, 0.088, 0.046, -0.012],
];
/// Piede in volo: inclinazione, positiva con la punta in su.
const TILT: [[f32; 13]; 3] = [
    [-32.474, -51.831, -72.667, -74.407, -58.324, -42.476, -26.285, -12.355, 0.559, 12.625, 22.720, 26.701, 19.338],
    [-51.282, -71.918, -81.524, -89.483, -85.078, -75.776, -58.851, -39.042, -18.785, -3.680, 7.205, 7.506, 5.638],
    [-38.708, -63.504, -75.802, -93.380, -104.350, -107.298, -88.567, -61.434, -31.584, -6.422, 10.941, 7.674, 6.403],
];
/// Piede a terra: inclinazione, dal tallone alla punta.
const ROLL: [[f32; 13]; 3] = [
    [16.872, 7.100, 2.257, 1.036, 0.315, 0.000, -0.354, -0.834, -2.018, -4.265, -8.089, -15.676, -32.474],
    [8.533, 7.199, 5.117, 3.817, 2.533, 0.000, -2.961, -7.138, -12.790, -20.362, -29.625, -39.014, -51.282],
    [8.577, 6.976, 4.564, 3.412, 1.990, 0.000, -2.024, -4.555, -8.528, -13.909, -20.153, -27.680, -38.708],
];
/// La mano destra rispetto alla spalla, in braccia: di lato, in su, in avanti.
const ARM: [[Wave; 3]; 2] = [
    [[0.049, -0.007, 0.008, -0.009, -0.006, -0.001, 0.002, 0.000, 0.001], [-0.973, -0.009, 0.002, 0.006, -0.008, -0.002, 0.002, 0.000, -0.001], [0.015, -0.114, 0.051, 0.026, -0.035, -0.007, 0.004, 0.006, 0.000]],
    [[-0.058, 0.009, -0.020, 0.005, -0.021, 0.002, -0.002, -0.002, -0.000], [-0.534, -0.029, 0.097, -0.024, -0.034, 0.000, -0.010, 0.003, -0.008], [0.208, -0.109, 0.138, -0.013, 0.045, -0.013, 0.004, -0.005, -0.001]],
];

fn wave(w: &Wave, phase: f32) -> f32 {
    (1..5).fold(w[0], |s, k| {
        let (b, a) = (phase * TAU * k as f32).sin_cos();
        s + w[k * 2 - 1] * a + w[k * 2] * b
    })
}
/// Tra passo (0), corsetta (1) e corsa (2).
fn mix3(v: [f32; 3], pace: f32) -> f32 {
    let p = pace.clamp(0.0, 2.0);
    if p < 1.0 { v[0] + (v[1] - v[0]) * p } else { v[1] + (v[2] - v[1]) * (p - 1.0) }
}
/// Una curva di tredici punti, passando morbida per ognuno.
fn along(c: &[f32; 13], t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0) * 12.0;
    let k = (x as usize).min(11);
    let u = x - k as f32;
    let at = |i: i32| c[i.clamp(0, 12) as usize];
    let k = k as i32;
    let (p, a, b, n) = (at(k - 1), at(k), at(k + 1), at(k + 2));
    a + 0.5 * u * (b - p + u * (2.0 * p - 5.0 * a + 4.0 * b - n + u * (3.0 * (a - b) + n - p)))
}

/// Dove sta il corpo rispetto a un punto che avanza regolare: bacino (di lato, in su, in avanti), giro, inclinazione in avanti
/// e a destra del bacino, poi gli stessi tre angoli del petto. Radianti.
pub struct Trunk {
    pub at: [f32; 3],
    pub hips: [f32; 3],
    pub chest: [f32; 3],
}
pub fn trunk(phase: f32, pace: f32) -> Trunk {
    let v = |k: usize| mix3([&STRIDE, &JOG, &SPRINT].map(|t| wave(&t[k], phase)), pace);
    let a = |k: usize| v(k).to_radians();
    Trunk { at: [v(0), v(1), v(2)], hips: [a(3), a(4), a(5)], chest: [a(6), a(7), a(8)] }
}
/// Piede in volo a `t` 0..1: strada fatta, alzata della caviglia, inclinazione.
pub fn swing(t: f32, pace: f32) -> (f32, f32, f32) {
    let v = |c: &[[f32; 13]; 3]| mix3([0, 1, 2].map(|k| along(&c[k], t)), pace);
    (v(&GLIDE), v(&LIFT), v(&TILT).to_radians())
}
/// Inclinazione del piede a terra a `t` 0..1.
pub fn roll(t: f32, pace: f32) -> f32 {
    mix3([0, 1, 2].map(|k| along(&ROLL[k], t)), pace).to_radians()
}
/// Mano destra rispetto alla spalla: di lato (in fuori), in su, in avanti. Per la sinistra, mezzo giro dopo.
pub fn hand(phase: f32, pace: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| mix3([wave(&ARM[0][k], phase), wave(&ARM[1][k], phase), wave(&ARM[1][k], phase)], pace))
}
