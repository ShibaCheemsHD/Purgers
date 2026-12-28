// Le nuvole di un cielo, dipinte una volta sola su un foglio: gradi in orizzontale, altezza in verticale.
// Colore già moltiplicato per la copertura, che sta nell'alfa. I campi di Dome sono spiegati in day.rs.
struct Dome {
    haze: vec4<f32>,
    sun: vec4<f32>,
    beam: vec4<f32>,
    zenith: vec4<f32>,
    middle: vec4<f32>,
    shade: vec4<f32>,
    nests: array<vec4<f32>, 8>,
    live: vec4<f32>,
    turn: vec4<f32>,
}
@group(0) @binding(0) var sheet: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var<uniform> dome: Dome;
@group(0) @binding(2) var<uniform> spot: vec4<u32>;

const PI: f32 = 3.14159265;
// quota della base e della cima delle nuvole
const LOW: f32 = 1500.0;
const TOP: f32 = 3900.0;

fn mixed(q: vec3<i32>) -> u32 {
    let u = vec3<u32>(q);
    var h = (u.x * 374761393u) ^ (u.y * 668265263u) ^ (u.z * 2147483647u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    return h ^ (h >> 16u);
}
fn hash(q: vec3<i32>) -> f32 {
    return f32(mixed(q) & 65535u) / 65535.0;
}
fn noise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let t = fract(p);
    let f = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let a = mix(hash(i), hash(i + vec3<i32>(1, 0, 0)), f.x);
    let b = mix(hash(i + vec3<i32>(0, 1, 0)), hash(i + vec3<i32>(1, 1, 0)), f.x);
    let c = mix(hash(i + vec3<i32>(0, 0, 1)), hash(i + vec3<i32>(1, 0, 1)), f.x);
    let d = mix(hash(i + vec3<i32>(0, 1, 1)), hash(i + vec3<i32>(1, 1, 1)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}
fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.571 + noise(p * 2.03 + vec3<f32>(11.3, 5.7, 3.1)) * 0.286 + noise(p * 4.12 + vec3<f32>(34.2, 17.3, 9.4)) * 0.143;
}
// Palle una accanto all'altra: 1 al centro, 0 tra l'una e l'altra.
fn balls(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    var best = 9.0;
    for (var a = -1; a <= 1; a++) {
        for (var b = -1; b <= 1; b++) {
            for (var c = -1; c <= 1; c++) {
                let o = vec3<i32>(a, b, c);
                let h = mixed(i + o);
                let q = vec3<f32>(o) + vec3<f32>(f32(h & 1023u), f32((h >> 10u) & 1023u), f32((h >> 20u) & 1023u)) / 1023.0 - f;
                best = min(best, dot(q, q));
            }
        }
    }
    return max(1.0 - sqrt(best), 0.0);
}

// Sacche tonde che pendono: 1 in fondo alla goccia.
fn drop(q: vec2<f32>) -> f32 {
    let b = 1.0 - balls(vec3<f32>(q.x, 0.5, q.y));
    return 1.0 - b * b;
}

// Quanto è fitta la nuvola in un punto; `fine` aggiunge i riccioli.
fn cloud(p: vec3<f32>, fine: bool) -> f32 {
    let h = (p.y - LOW) / (TOP - LOW);
    if (h < -0.16 || h > 1.0) { return 0.0; }
    let q = vec3<f32>(p.x, 0.0, p.z);
    let edge = mix(0.66, 0.24, dome.shade.w);
    let mass = smoothstep(edge, edge + 0.20, fbm(q / 5200.0 + vec3<f32>(dome.live.w * 1.7, 0.0, 8.1)));
    if (mass <= 0.0) { return 0.0; }
    if (h < 0.0) {
        // sotto la base piatta pendono sacche
        let sack = drop(p.xz / 520.0);
        return select(0.0, 0.9 * mass, h > -0.16 * smoothstep(0.25, 0.9, sack) * smoothstep(0.25, 0.8, mass));
    }
    // più c'è massa, più la torre sale
    let tall = 0.22 + 0.78 * mass * (0.45 + 0.75 * noise(q / 2100.0));
    let body = 1.0 - pow(clamp(h / tall, 0.0, 1.0), 2.2);
    let lump = balls(p / 1150.0) * 0.60 + balls(p / 520.0) * 0.40;
    var d = mass * 0.95 * body + lump * 0.95 * smoothstep(0.0, 0.25, body) - 0.72;
    if (fine && d > -0.12) {
        d -= 0.20 * (1.0 - balls(p / 230.0)) + 0.10 * (1.0 - balls(p / 105.0)) - 0.13;
    }
    return clamp(d * 5.0, 0.0, 1.0);
}

// Una passata lungo lo sguardo. xyz colore, w luce che resta; `first` è dove si è toccato qualcosa.
struct Haul { c: vec3<f32>, left: f32, first: f32 }
fn march(d: vec3<f32>, a: f32, b: f32, n: i32, jig: f32) -> Haul {
    var got = Haul(vec3<f32>(0.0), 1.0, 1e9);
    let go = (b - a) / f32(n);
    let sun = dome.sun.xyz;
    let facing = dot(d, sun);
    // bordo d'argento verso il sole
    let ahead = min((1.0 - 0.5625) / pow(1.5625 - 1.5 * facing, 1.5), 9.0);
    let behind = (1.0 - 0.0625) / pow(1.0625 + 0.5 * facing, 1.5);
    let phase = 0.62 + 0.10 * ahead + 0.16 * behind;
    for (var k = 0; k < n; k++) {
        let t = a + (f32(k) + jig) * go;
        let p = d * t;
        let den = cloud(p, true);
        if (den <= 0.0) { continue; }
        got.first = min(got.first, t);
        var thick = 0.0;
        var s = 55.0;
        var q = p;
        for (var j = 0; j < 7; j++) {
            q += sun * s;
            thick += cloud(q, s < 200.0) * s;
            s *= 1.55;
        }
        let lit = (0.75 * exp(-thick * 0.0052) + 0.25 * exp(-thick * 0.0012)) * phase;
        let h = (p.y - LOW) / (TOP - LOW);
        // sotto un temporale la pancia prende luce dal terreno, o sarebbe un soffitto piatto
        let sky = dome.shade.rgb * (0.45 + 0.55 * dome.middle.w * (0.4 + 0.6 * noise(p / 900.0)) + 0.85 * smoothstep(-0.05, 0.6, h));
        var c = dome.beam.rgb * (1.95 * lit) + sky;
        // nuvole d'estate insudiciate: la base è zuppa di marcio, e lo sporco cola lungo i fianchi
        let soak = 1.0 - smoothstep(-0.10, 0.36, h + 0.34 * (noise(p / 520.0) - 0.5));
        let run = smoothstep(0.52, 0.72, noise(vec3<f32>(p.x / 150.0, p.y / 1500.0, p.z / 150.0))) * smoothstep(0.95, 0.35, h);
        c *= mix(vec3<f32>(1.0), vec3<f32>(0.46, 0.30, 0.22), clamp(soak + 0.42 * run, 0.0, 1.0));
        let hide = 1.0 - exp(-den * go * 0.0085);
        got.c += c * got.left * hide;
        got.left *= 1.0 - hide;
        if (got.left < 0.01) { got.left = 0.0; break; }
    }
    // lontano si perde nella foschia
    if (got.left < 1.0) {
        let fog = 1.0 - exp(-pow(got.first / 20000.0, 1.4));
        got.c = mix(got.c, dome.haze.rgb * (1.0 - got.left), fog);
    }
    return got;
}
@compute @workgroup_size(8, 8, 1)
fn paint(@builtin(global_invocation_id) id: vec3<u32>) {
    let px = id.xy + spot.xy;
    let a = ((f32(px.x) + 0.5) / f32(spot.z) - 0.5) * 2.0 * PI;
    let e = (1.0 - (f32(px.y) + 0.5) / f32(spot.w)) * PI * 0.5;
    let d = vec3<f32>(cos(a) * cos(e), sin(e), sin(a) * cos(e));
    let jig = 0.25 + 0.5 * hash(vec3<i32>(vec2<i32>(px), 5));
    var near = Haul(vec3<f32>(0.0), 1.0, 1e9);
    if (d.y > 0.012) {
        let low = LOW - 0.16 * (TOP - LOW);
        near = march(d, low / d.y, min(TOP / d.y, low / d.y + 16000.0), 128, jig);
        let fade = smoothstep(0.012, 0.05, d.y);
        near.c *= fade;
        near.left = mix(1.0, near.left, fade);
    }
    textureStore(sheet, vec2<i32>(px), vec4<f32>(near.c, 1.0 - near.left));
}
