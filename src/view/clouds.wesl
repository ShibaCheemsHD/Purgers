// Le nuvole di un cielo, dipinte una volta sola su un foglio: gradi in orizzontale, altezza in verticale.
// Colore già moltiplicato per la copertura, che sta nell'alfa. I campi di Dome sono spiegati in day.rs.
struct Dome {
    haze: vec4<f32>,
    sun: vec4<f32>,
    beam: vec4<f32>,
    zenith: vec4<f32>,
    middle: vec4<f32>,
    shade: vec4<f32>,
    mother: vec4<f32>,
    live: vec4<f32>,
}
@group(0) @binding(0) var sheet: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var<uniform> dome: Dome;
@group(0) @binding(2) var<uniform> spot: vec4<u32>;

const PI: f32 = 3.14159265;
// quota della base e della cima delle nuvole comuni; della madre
const LOW: f32 = 1500.0;
const TOP: f32 = 3900.0;
const BELLY: f32 = 2700.0;
const CROWN: f32 = 9300.0;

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
    // davanti alla madre il cielo si apre
    let clear = 0.10 * smoothstep(0.72, 0.95, dot(normalize(p.xz), dome.mother.xz)) * (1.0 - smoothstep(0.7, 1.0, dome.shade.w));
    let edge = mix(0.66, 0.24, dome.shade.w) + clear;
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

// La nuvola madre: una torre che sale dove le altre non arrivano, carne sotto, e tronchi che scendono a terra.
fn mother(p: vec3<f32>, fine: bool) -> f32 {
    let q = p - dome.mother.xyz * dome.mother.w;
    let bend = vec2<f32>(noise(vec3<f32>(p.y / 2600.0, 1.0, dome.live.w)), noise(vec3<f32>(p.y / 2600.0, 9.0, dome.live.w))) - 0.5;
    let o = q.xz - bend * 1500.0;
    let r = length(o);
    let t = (p.y - BELLY) / (CROWN - BELLY);
    if (t < 0.0) {
        // sacche gonfie sotto la pancia
        let sack = drop(p.xz / 900.0);
        let low = -0.13 * smoothstep(0.15, 0.85, sack) * (1.0 - smoothstep(1800.0, 2900.0, r));
        if (t > low) { return 1.0; }
        // tronchi e tentacoli
        for (var k = 0; k < 9; k++) {
            let id = vec3<i32>(k, 5, i32(dome.live.w));
            let turn = f32(k) * 2.399 + hash(id);
            let ring = 2300.0 * sqrt((f32(k) + 0.5) / 9.0);
            let down = 1.0 - p.y / BELLY;
            // chi arriva a terra vi si pianta, gli altri finiscono a punta
            let whole = hash(id + vec3<i32>(0, 1, 0)) < 0.55;
            let tip = select(0.35 + 0.5 * hash(id + vec3<i32>(0, 2, 0)), 1.2, whole);
            if (down > tip) { continue; }
            let sway = vec2<f32>(noise(vec3<f32>(p.y / 700.0, f32(k) * 7.0, 1.0)), noise(vec3<f32>(p.y / 700.0, f32(k) * 7.0, 5.0))) - 0.5;
            let c = vec2<f32>(cos(turn), sin(turn)) * ring * (1.0 + 0.35 * down) + sway * 900.0 * smoothstep(0.0, 0.3, down);
            let thick = mix(130.0, 270.0, hash(id + vec3<i32>(0, 3, 0))) * select(sqrt(max(1.0 - down / tip, 0.0)), 1.0 + 1.2 * smoothstep(0.80, 1.0, down), whole)
                * (1.0 + 2.0 * exp(-down * 9.0)) * (0.85 + 0.3 * noise(vec3<f32>(p.y / 160.0, f32(k), 0.0)));
            if (distance(q.xz, c) < thick) { return 1.0; }
        }
        return 0.0;
    }
    if (t > 1.0) { return 0.0; }
    // tozza alla base, stretta a mezza altezza, aperta in cima come un'incudine
    // e sotto l'incudine pendono altre sacche
    let hang = t + 0.10 * drop(p.xz / 760.0) * smoothstep(0.45, 0.62, t);
    let wide = mix(3000.0, 2100.0, smoothstep(0.0, 0.55, t)) + 2300.0 * smoothstep(0.66, 0.88, hang);
    let body = (1.0 - r / wide) * smoothstep(1.0, 0.88, t);
    if (body < -0.35) { return 0.0; }
    let lump = balls(p / 1500.0) * 0.60 + balls(p / 640.0) * 0.40;
    var d = body * 1.5 + lump * 0.95 - 0.62;
    if (fine && d > -0.15) {
        d -= 0.22 * (1.0 - balls(p / 300.0)) + 0.10 * (1.0 - balls(p / 135.0)) - 0.14;
    }
    return clamp(d * 5.0, 0.0, 1.0);
}

// Una passata lungo lo sguardo. xyz colore, w luce che resta; `first` è dove si è toccato qualcosa.
struct Haul { c: vec3<f32>, left: f32, first: f32 }
fn march(d: vec3<f32>, a: f32, b: f32, n: i32, jig: f32, big: bool, sore: f32) -> Haul {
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
        var den = 0.0;
        if (big) { den = mother(p, true); } else { den = cloud(p, true); }
        if (den <= 0.0) { continue; }
        got.first = min(got.first, t);
        var thick = 0.0;
        var s = 55.0;
        var q = p;
        for (var j = 0; j < 7; j++) {
            q += sun * s;
            if (big) { thick += mother(q, s < 200.0) * s; } else { thick += cloud(q, s < 200.0) * s; }
            s *= 1.55;
        }
        let lit = (0.75 * exp(-thick * 0.0052) + 0.25 * exp(-thick * 0.0012)) * phase;
        var h = (p.y - LOW) / (TOP - LOW);
        var top = 0.10 + 0.30 * sore;
        var ill = 0.45 + 0.55 * sore;
        if (big) {
            h = (p.y - BELLY) / (CROWN - BELLY);
            top = 0.52 + 0.50 * (fbm(p / 1700.0) - 0.5);
            ill = 1.0;
        }
        // sotto un temporale la pancia prende luce dal terreno, o sarebbe un soffitto piatto
        let sky = dome.shade.rgb * (0.45 + 0.55 * dome.middle.w * (0.4 + 0.6 * noise(p / 900.0)) + 0.85 * smoothstep(-0.05, 0.6, h));
        var c = dome.beam.rgb * (1.95 * lit) + sky;
        if (big) {
            // all'ombra dell'incudine il sole non arriva: il rilievo lo danno le pieghe, più scure e già rosate
            let fold = clamp(1.5 * (0.6 * balls(p / 700.0) + 0.4 * balls(p / 290.0)), 0.0, 1.0);
            c = dome.beam.rgb * (1.95 * lit) + sky * mix(vec3<f32>(0.52, 0.34, 0.40), vec3<f32>(1.08), fold);
        }
        // la malattia sale dalla base: carne sotto, bianco sopra
        let grain = noise(p / 420.0) - 0.5;
        let sick = (1.0 - smoothstep(-0.06, top, h + 0.12 * grain)) * ill;
        let cord = 1.0 - smoothstep(0.0, 0.11, abs(noise(p / 330.0 + 40.0) - 0.5));
        let meat = mix(vec3<f32>(0.60, 0.10, 0.10), vec3<f32>(0.95, 0.34, 0.24), clamp(lit, 0.0, 1.0)) * (1.0 - 0.55 * cord);
        var flesh = meat * (dome.beam.rgb * 1.25 * lit + dome.shade.rgb * 1.15 + vec3<f32>(0.03, 0.006, 0.012));
        if (big) {
            // le sacche sono piene di brace, e si vede in trasparenza
            let ember = smoothstep(0.10, -0.12, h) * smoothstep(0.45, 0.95, drop(p.xz / 900.0)) * step(-0.14, h);
            flesh += vec3<f32>(1.5, 0.36, 0.07) * ember * 0.55 * (1.0 - 0.7 * cord);
        }
        c = mix(c, flesh, sick);
        let hide = 1.0 - exp(-den * go * 0.0085);
        got.c += c * got.left * hide;
        got.left *= 1.0 - hide;
        if (got.left < 0.01) { got.left = 0.0; break; }
    }
    // lontano si perde nella foschia
    if (got.left < 1.0) {
        let fog = 1.0 - exp(-pow(got.first / select(26000.0, 30000.0, big), 1.4));
        got.c = mix(got.c, dome.haze.rgb * (1.0 - got.left), fog);
    }
    return got;
}
// Il punto più vicino alla madre lungo lo sguardo, e quanto ci passa lontano.
fn reach(d: vec3<f32>) -> vec2<f32> {
    let m = dome.mother.xyz * dome.mother.w;
    let side = max(dot(d.xz, d.xz), 1e-4);
    let t = dot(d.xz, m.xz) / side;
    return vec2<f32>(t, distance(d.xz * t, m.xz));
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
        let sore = smoothstep(0.55, 1.0, dot(normalize(d.xz), dome.mother.xz));
        near = march(d, low / d.y, min(TOP / d.y, low / d.y + 16000.0), 128, jig, false, sore);
        let fade = smoothstep(0.012, 0.05, d.y);
        near.c *= fade;
        near.left = mix(1.0, near.left, fade);
    }
    let m = reach(d);
    var deep = Haul(vec3<f32>(0.0), 1.0, 1e9);
    if (m.x > 0.0 && m.y < 5600.0) {
        // si entra ed esce dal cilindro che la contiene
        let half = sqrt(5600.0 * 5600.0 - m.y * m.y) / max(length(d.xz), 0.01);
        let far = min(m.x + half, CROWN / max(d.y, 0.001));
        if (far > m.x - half) { deep = march(d, max(m.x - half, 0.0), far, 150, jig, true, 1.0); }
    }
    var front = near;
    var back = deep;
    if (deep.first < near.first) { front = deep; back = near; }
    let c = front.c + back.c * front.left;
    textureStore(sheet, vec2<i32>(px), vec4<f32>(c, 1.0 - front.left * back.left));
}
