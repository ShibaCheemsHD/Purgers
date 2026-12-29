// Il cielo di ogni stile. L'orizzonte ha sempre il colore della foschia, così il terreno ci si perde dentro.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings as view_bindings, mesh_view_bindings::globals};

// I campi sono spiegati in day.rs; gli stili di prima usano solo `haze`, colore della foschia e numero di stile.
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
    low: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Dome;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var smooth_edge: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var clouds_next: texture_2d<f32>;
// Le montagne viste in pianta (`ranges.rs`): da che parte guardano, cavità, acqua che ci scorre; e dove arriva il sole.
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var relief: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var sunlit: texture_2d<f32>;

const PI: f32 = 3.14159265;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x);
    return mix(a, b, f.y);
}
fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.1 + 7.0) * 0.26 + noise(p * 4.3 + 3.0) * 0.15 + noise(p * 8.9) * 0.09;
}
// Celle irregolari: distanza dal confine e numero della cella.
fn cells(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    var a = 9.0;
    var b = 9.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i + vec2<f32>(f32(x), f32(y));
            let d = distance(p, c + vec2<f32>(hash(c), hash(c + 57.0)));
            if (d < a) { b = a; a = d; id = hash(c + 91.0); } else if (d < b) { b = d; }
        }
    }
    return vec2<f32>(b - a, id);
}
// Tratto fatto a mano: spessore e forza cambiano lungo la linea.
fn stroke(d: f32, w: f32, p: vec2<f32>) -> f32 {
    let hand = 0.55 + 0.8 * noise(p * 3.0);
    return (1.0 - smoothstep(w * hand * 0.5, w * hand, abs(d))) * smoothstep(0.12, 0.45, noise(p * 1.7 + 40.0));
}

fn dusk(d: vec3<f32>, sun: vec3<f32>, s: f32, up: f32, a: f32) -> vec3<f32> {
    let low = mix(sky.haze.rgb, vec3<f32>(0.95, 0.58, 0.30), pow(s, 5.0));
    var c = mix(low, vec3<f32>(0.075, 0.105, 0.15), 1.0 - exp(-up * 3.6));
    let q = d.xz / (up + 0.12);
    let cloud = smoothstep(0.42, 0.78, fbm(q * vec2<f32>(0.8, 1.7) + 3.0)) * smoothstep(0.02, 0.22, up);
    let lining = fbm(q * vec2<f32>(0.8, 1.7) + 3.0 + sun.xz * 0.12);
    c = mix(c, mix(vec3<f32>(0.10, 0.095, 0.10), vec3<f32>(0.80, 0.50, 0.30), clamp(0.9 - lining, 0.0, 1.0) * (0.35 + 0.9 * pow(s, 3.0))), cloud * 0.75);
    c += vec3<f32>(1.0, 0.62, 0.32) * (pow(s, 60.0) * 0.8 + pow(s, 1800.0) * 14.0) * (1.0 - cloud * 0.7);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let u = vec2<f32>(a * (9.0 - 3.0 * f) + 20.0 * f, f * 13.0);
        let ridge = 0.075 - 0.035 * f + 0.075 * (fbm(u) - 0.5) + 0.012 * (noise(u * 9.0) - 0.5);
        c = mix(c, low * mix(0.72, 0.52, f), smoothstep(-0.0012, 0.0012, ridge - d.y) * 0.8);
    }
    return c;
}

// Creazione a metà: volta affrescata a giornate. Dove il colore non è arrivato restano intonaco e disegno preparatorio.
fn vault(d: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let h = asin(clamp(d.y, -1.0, 1.0));
    // proiezione che non strizza allo zenit
    let q = d.xz / (1.0 + max(d.y, 0.0)) * 2.6;
    let wall = fbm(q * 9.0) * 0.6 + fbm(q * 31.0) * 0.4;
    let plaster = vec3<f32>(0.66, 0.54, 0.39) * (0.72 + 0.5 * wall);
    let red = vec3<f32>(0.36, 0.075, 0.035);

    // disegno: cerchi di compasso attorno al sole, raggi, un secondo centro
    let to = acos(clamp(dot(d, sun), -1.0, 1.0));
    let sx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), sun));
    let sy = cross(sun, sx);
    let turn = atan2(dot(d, sy), dot(d, sx));
    var draft = 0.0;
    for (var k = 1; k < 7; k++) {
        draft = max(draft, stroke(to - 0.19 * f32(k) - 0.012 * noise(vec2<f32>(turn * 2.0, f32(k))), 0.0042, q * 2.0 + f32(k)));
    }
    let ray = (fract(turn / PI * 8.0) - 0.5) / 8.0 * PI * sin(to);
    draft = max(draft, stroke(ray, 0.0032, q * 2.0 + 9.0) * step(0.19, to) * (1.0 - smoothstep(1.0, 1.15, to)));

    // azzurro steso a giornate: ogni pezza ha la sua dose di colore, i bordi si vedono
    let bent = q + (vec2<f32>(fbm(q * 3.0), fbm(q * 3.0 + 20.0)) - 0.5) * 0.5;
    let day = cells(bent * 2.1);
    let brush = fbm(vec2<f32>(q.x * 5.0 + q.y * 2.0, q.y * 34.0 - q.x * 12.0));
    let deep = mix(vec3<f32>(0.020, 0.085, 0.36), vec3<f32>(0.012, 0.035, 0.20), smoothstep(0.15, 1.2, h));
    var blue = deep * (0.55 + 0.75 * day.y) * (0.62 + 0.80 * brush);
    blue = mix(blue, vec3<f32>(0.10, 0.19, 0.34) * (0.7 + 0.6 * brush), (1.0 - smoothstep(0.0, 0.42, h)) * 0.80);
    // le pezze mancanti: più numerose verso l'orizzonte, mai proprio dietro la testa
    let gone = day.y - 0.30 * (1.0 - smoothstep(0.05, 0.75, h)) + 0.10 * (fbm(q * 5.0) - 0.5);
    let laid = smoothstep(0.045, 0.075, gone + 0.05 * (brush - 0.5));
    // giuntura tra due giornate: un taglio scuro e sottile, non una riga chiara
    blue *= mix(0.42, 1.0, smoothstep(0.004, 0.020, day.x + 0.010 * (wall - 0.5)));
    // scrostature dove l'azzurro si è staccato
    let flake = smoothstep(0.665, 0.685, fbm(q * 6.0 + 60.0));
    var c = mix(mix(plaster, red, draft * 0.85), blue, laid * (1.0 - flake) * (0.90 + 0.10 * brush));
    // sotto il colore il disegno traspare appena
    c = mix(c, c * vec3<f32>(0.62, 0.55, 0.70), draft * laid * 0.5);

    // stelle d'oro in fila, come su una volta: otto punte, una diversa dall'altra
    let g = q * 7.0;
    let row = floor(g.y);
    let gx = g.x + 0.5 * (row - 2.0 * floor(row * 0.5));
    let cell = vec2<f32>(floor(gx), row);
    let o = vec2<f32>(fract(gx), fract(g.y)) - 0.5 - (vec2<f32>(hash(cell), hash(cell + 5.0)) - 0.5) * 0.22;
    let r = length(o);
    let spike = 0.030 + 0.085 * pow(abs(cos(atan2(o.y, o.x) * 4.0 + hash(cell + 3.0))), 5.0) * (0.7 + 0.6 * hash(cell + 8.0));
    let gold = vec3<f32>(1.35, 0.78, 0.20);
    let star = (1.0 - smoothstep(spike - 0.012, spike, r)) * laid * smoothstep(0.30, 0.55, h) * step(0.14, hash(cell + 13.0));
    c = mix(c, gold * (0.55 + 0.7 * hash(cell + 21.0)), star);

    return c;
}

fn fresco(d: vec3<f32>, sun: vec3<f32>, a: f32) -> vec3<f32> {
    let h = asin(clamp(d.y, -1.0, 1.0));
    let q = d.xz / (1.0 + max(d.y, 0.0)) * 2.6;
    let wall = fbm(q * 9.0) * 0.6 + fbm(q * 31.0) * 0.4;
    let plaster = vec3<f32>(0.66, 0.54, 0.39) * (0.72 + 0.5 * wall);
    let red = vec3<f32>(0.36, 0.075, 0.035);
    let gold = vec3<f32>(1.35, 0.78, 0.20);
    let to = acos(clamp(dot(d, sun), -1.0, 1.0));
    let sx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), sun));
    let sy = cross(sun, sx);
    let turn = atan2(dot(d, sy), dot(d, sx));
    var c = vault(d, sun);

    // sole in foglia d'oro: nimbo con i punzoni in cerchio e raggi sottili incisi
    let leaf = 0.75 + 0.5 * hash(floor(vec2<f32>(dot(d, sx), dot(d, sy)) * 34.0));
    let spoke = floor(turn / PI * 36.0);
    let along = abs(fract(turn / PI * 36.0) - 0.5) / 36.0 * PI * to;
    let reach = 0.27 + 0.16 * (spoke - 2.0 * floor(spoke * 0.5)) + 0.07 * hash(vec2<f32>(spoke, 2.0));
    let thin = (1.0 - smoothstep(0.0010, 0.0022, along - 0.0025 * (1.0 - to / reach))) * step(to, reach) * step(0.17, to);
    c = mix(c, gold * (0.5 + 0.6 * hash(vec2<f32>(spoke, 5.0))), thin * 0.9);
    let disc = 1.0 - smoothstep(0.166, 0.169, to + 0.004 * (wall - 0.5));
    let punch = vec2<f32>(fract(turn / PI * 30.0) - 0.5, (to - 0.148) * 9.55 * 0.148 * 7.0);
    let dent = smoothstep(0.20, 0.28, length(punch));
    c = mix(c, gold * leaf * 1.15 * mix(0.35, 1.0, dent) * mix(0.4, 1.0, smoothstep(0.0015, 0.004, abs(to - 0.128))), disc);
    c = mix(c, vec3<f32>(5.0, 3.5, 1.7), 1.0 - smoothstep(0.098, 0.103, to));

    // rocce a gradoni: dipinte le vicine, solo disegnate le lontane
    for (var k = 0; k < 3; k++) {
        let f = f32(k);
        let u = a * (5.0 + 2.0 * (2.0 - f)) + 17.0 * f;
        let stepn = floor(fbm(vec2<f32>(u, f * 9.0)) * 11.0) / 11.0;
        let lean = (noise(vec2<f32>(u * 7.0, 3.0 + f)) - 0.5) * 0.022;
        let ridge = 0.02 + (0.34 - 0.10 * f) * max(stepn - 0.26, 0.0) + lean;
        let hit = smoothstep(-0.001, 0.001, ridge - d.y);
        let shelf = fract((ridge - d.y) * (30.0 + 9.0 * f) + noise(vec2<f32>(u * 5.0, f)) * 0.7);
        let side = smoothstep(0.42, 0.58, noise(vec2<f32>(u * 9.0, floor((ridge - d.y) * (30.0 + 9.0 * f)))));
        var rock = mix(vec3<f32>(0.13, 0.17, 0.33), vec3<f32>(0.78, 0.56, 0.36), side) * (0.75 + 0.35 * shelf) * (0.8 + 0.4 * wall);
        rock = mix(rock, sky.haze.rgb, 0.45 - 0.17 * f);
        // la fila di fondo è rimasta al disegno
        let bare = mix(plaster * 1.05, red, stroke(shelf - 0.5, 0.10, vec2<f32>(u * 2.0, d.y * 40.0)) * 0.55);
        if (k == 0) { rock = bare; }
        c = mix(c, rock, hit);
        c = mix(c, red, stroke(ridge - d.y, 0.0030, vec2<f32>(u * 3.0, f)) * 0.9);
    }
    return mix(sky.haze.rgb, c, smoothstep(-0.005, 0.035, d.y));
}

// Ponteggio lontano: quanto è piena la sagoma in quel punto (u lungo l'orizzonte, y quota).
fn frame(u: f32, y: f32, wide: f32, floors: f32) -> f32 {
    let x = fract(u) * wide;
    let v = y * floors;
    let e = max(fwidth(y * floors), 0.02);
    let post = 1.0 - smoothstep(0.045, 0.045 + e, abs(fract(x) - 0.5));
    let deck = 1.0 - smoothstep(0.055, 0.055 + e, abs(fract(v) - 0.5));
    let cell = floor(x + 0.5) + floor(v + 0.5);
    let diag = select(fract(x + 0.5), 1.0 - fract(x + 0.5), cell - 2.0 * floor(cell * 0.5) > 0.5);
    let brace = 1.0 - smoothstep(0.035, 0.035 + e, abs(fract(v + 0.5) - diag));
    return max(max(post, deck), brace * 0.8);
}

// Cantiere: la volta è al buio e si vede solo dove arrivano i fari puntati in su.
fn site(d: vec3<f32>, a: f32) -> vec3<f32> {
    let heart = normalize(vec3<f32>(-0.28, 0.50, -0.82));
    let q = d.xz / (1.0 + max(d.y, 0.0)) * 2.6;
    var paint = vault(d, heart);
    // il sole d'oro è dipinto: brilla solo se illuminato
    let to = acos(clamp(dot(d, heart), -1.0, 1.0));
    let sx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), heart));
    let turn = atan2(dot(d, cross(heart, sx)), dot(d, sx));
    let gold = vec3<f32>(1.25, 0.70, 0.17);
    let spoke = floor(turn / PI * 30.0);
    let along = abs(fract(turn / PI * 30.0) - 0.5) / 30.0 * PI * to;
    let reach = 0.36 + 0.17 * (spoke - 2.0 * floor(spoke * 0.5)) + 0.08 * hash(vec2<f32>(spoke, 2.0));
    let ray = (1.0 - smoothstep(0.0015, 0.0035, along - 0.004 * (1.0 - to / reach))) * step(to, reach) * step(0.215, to);
    let worn = smoothstep(0.36, 0.42, fbm(q * 7.0 + 80.0));
    let leaf = 0.6 + 0.6 * hash(floor(vec2<f32>(dot(d, sx), dot(d, cross(heart, sx))) * 30.0));
    let ring = (1.0 - smoothstep(0.195, 0.199, to)) * smoothstep(0.128, 0.132, to);
    let punch = smoothstep(0.24, 0.32, length(vec2<f32>(fract(turn / PI * 26.0) - 0.5, (to - 0.164) * 42.0)));
    paint = mix(paint, gold * leaf, max(ray * 0.9, ring * mix(0.35, 1.0, punch)) * worn);

    var light = vec3<f32>(0.030, 0.042, 0.075);
    let warm = vec3<f32>(1.0, 0.66, 0.34);
    let cold = vec3<f32>(0.50, 0.85, 1.0);
    light += warm * 1.25 * exp(-pow(distance(d, heart) / 0.42, 2.0));
    light += warm * 0.60 * exp(-pow(distance(d, normalize(vec3<f32>(0.72, 0.38, -0.55))) / 0.30, 2.0));
    light += cold * 0.42 * exp(-pow(distance(d, normalize(vec3<f32>(-0.95, 0.34, -0.10))) / 0.34, 2.0));
    light += cold * 0.40 * exp(-pow(distance(d, normalize(vec3<f32>(0.55, 0.45, 0.75))) / 0.36, 2.0));
    light += warm * 0.65 * exp(-pow(distance(d, normalize(vec3<f32>(-0.45, 0.40, 0.80))) / 0.32, 2.0));
    var c = paint * light;
    // polvere in basso
    c = mix(sky.haze.rgb, c, smoothstep(0.0, 0.30, d.y) * 0.85 + 0.15 * step(0.0, d.y));

    // ponteggi in fondo, due file
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let n = 15.0 - 5.0 * f;
        let u = a / PI * n + 3.7 * f;
        let id = hash(vec2<f32>(floor(u), 40.0 + f));
        let tall = 0.05 + (0.20 + 0.16 * f) * id * id;
        let x = fract(u);
        let inside = step(0.10, x) * step(x, 0.90) * step(d.y, tall) * step(0.0, d.y);
        let bars = frame(u, d.y, 5.0 - f, 34.0 - 10.0 * f);
        c = mix(c, sky.haze.rgb * mix(0.55, 0.22, f), bars * inside * 0.95);
        // lampade appese qua e là
        let g = vec2<f32>(x * (5.0 - f), d.y * (34.0 - 10.0 * f));
        let on = step(0.86, hash(floor(g) + vec2<f32>(floor(u) * 7.0, f * 31.0)));
        c += warm * 2.6 * on * inside * (1.0 - smoothstep(0.03, 0.10, length(fract(g) - 0.5)));
    }
    return mix(sky.haze.rgb, c, smoothstep(-0.005, 0.012, d.y));
}

// Turno di notte: soffitto di nubi basse sporcato dai fari, cattedrali spente con qualche finestra accesa.
fn night(d: vec3<f32>, a: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    let q = d.xz / (up + 0.10);
    let cloud = fbm(q * 0.55 + 2.0);
    let torn = fbm(q * vec2<f32>(1.3, 0.8) + 11.0);
    var c = mix(sky.haze.rgb, vec3<f32>(0.004, 0.010, 0.016), 1.0 - exp(-up * 5.0));
    let lit = smoothstep(0.44, 0.80, cloud * 0.7 + torn * 0.3);
    c += vec3<f32>(0.20, 0.105, 0.034) * lit * exp(-up * 1.6) * smoothstep(0.03, 0.2, up);
    c += vec3<f32>(0.004, 0.018, 0.022) * smoothstep(0.5, 0.75, torn);
    for (var k = 0; k < 3; k++) {
        let f = f32(k);
        let n = 34.0 - 8.0 * f;
        let u = a / PI * n + 5.0 * f;
        let id = vec2<f32>(floor(u), f * 7.0);
        let x = fract(u) - 0.5;
        let tall = hash(id);
        // corpo con guglia: più stretto salendo
        let body = 0.030 + 0.085 * tall * tall;
        let spire = body + (0.5 - abs(x) * 5.0) * 0.16 * step(0.45, tall);
        let ridge = max(max(body * step(abs(x), 0.42), 0.016), spire * step(abs(x), 0.1)) * (0.72 + 0.28 * f);
        let hit = smoothstep(-0.0008, 0.0008, ridge - d.y);
        let shade = mix(sky.haze.rgb * 0.75, vec3<f32>(0.003, 0.006, 0.009), 0.35 + 0.3 * f);
        c = mix(c, shade, hit);
        let w = vec2<f32>(floor(x * 16.0), floor(d.y * 210.0));
        let cellx = abs(fract(x * 16.0) - 0.5);
        let celly = abs(fract(d.y * 210.0) - 0.5);
        let on = step(0.965, hash(w + id * 17.0)) * step(cellx, 0.24) * step(celly, 0.36) * hit;
        c += vec3<f32>(1.6, 0.75, 0.18) * on * (0.4 + 0.6 * hash(w + 3.0)) * step(d.y, body * (0.70 + 0.28 * f));
    }
    return c;
}

// Inchiostro: campiture piatte, un sole enorme, nuvole nere a pennellate.
fn ink(d: vec3<f32>, sun: vec3<f32>, a: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    let flat_sun = normalize(vec3<f32>(sun.x, 0.24, sun.z));
    let to = acos(clamp(dot(d, flat_sun), -1.0, 1.0));
    let edge = 0.012 * (fbm(vec2<f32>(a * 14.0, d.y * 20.0)) - 0.5);
    // tre fasce nette di colore
    var c = sky.haze.rgb;
    c = mix(c, vec3<f32>(0.62, 0.30, 0.050), smoothstep(-0.003, 0.003, up - 0.17 + edge * 3.0));
    c = mix(c, vec3<f32>(0.34, 0.075, 0.030), smoothstep(-0.003, 0.003, up - 0.42 + edge * 5.0));
    c = mix(c, vec3<f32>(1.6, 1.25, 0.70), 1.0 - smoothstep(0.330, 0.334, to + edge));
    let dark = vec3<f32>(0.012, 0.008, 0.014);
    let q = d.xz / (up + 0.16);
    let brush = fbm(vec2<f32>(q.x * 0.7 + q.y * 0.3, q.y * 5.5 - q.x * 2.2));
    let mass = fbm(q * 0.6 + 4.0);
    c = mix(c, dark, smoothstep(0.565, 0.578, mass * 0.55 + brush * 0.45) * smoothstep(0.10, 0.16, up));
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let u = a * (7.0 - 2.0 * f) + 11.0 * f;
        let mesa = floor(fbm(vec2<f32>(u, 4.0 + f * 6.0)) * 7.0) / 7.0;
        let ridge = 0.015 + 0.22 * max(mesa - 0.28, 0.0) + 0.016 * noise(vec2<f32>(u * 11.0, 2.0)) + 0.008 * noise(vec2<f32>(u * 31.0, 2.0));
        let hit = smoothstep(-0.0008, 0.0008, ridge - d.y);
        let scratch = smoothstep(0.62, 0.66, noise(vec2<f32>(u * 26.0, d.y * 14.0)));
        c = mix(c, mix(mix(vec3<f32>(0.28, 0.085, 0.030), dark, f), sky.haze.rgb, scratch * 0.55), hit);
    }
    return c;
}

// Una sola aureola enorme appesa dietro i ponteggi: l'insegna del cantiere.
fn sign(d: vec3<f32>) -> f32 {
    let heart = normalize(vec3<f32>(-0.10, 0.30, -0.95));
    let to = acos(clamp(dot(d, heart), -1.0, 1.0));
    return abs(to - 0.27);
}
fn bars(d: vec3<f32>, a: f32, k: f32) -> f32 {
    let n = 15.0 - 5.0 * k;
    let u = a / PI * n + 3.7 * k;
    let id = hash(vec2<f32>(floor(u), 40.0 + k));
    let x = fract(u);
    let inside = step(0.10, x) * step(x, 0.90) * step(d.y, 0.05 + (0.20 + 0.16 * k) * id * id) * step(0.0, d.y);
    return frame(u, d.y, 5.0 - k, 34.0 - 10.0 * k) * inside;
}
fn lacquer(d: vec3<f32>, a: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    // foglia d'oro a quadri, stesa a mano: ogni foglio prende la luce a modo suo
    let q = vec2<f32>(a * 7.0, asin(clamp(d.y, -1.0, 1.0)) * 7.0);
    let bent = q + (vec2<f32>(noise(q * 1.3), noise(q * 1.3 + 9.0)) - 0.5) * 0.10;
    let leaf = floor(bent);
    let rim = min(min(fract(bent.x), 1.0 - fract(bent.x)), min(fract(bent.y), 1.0 - fract(bent.y)));
    let crease = noise(vec2<f32>(q.x * 9.0 + q.y * 3.0, q.y * 2.0 + hash(leaf) * 40.0));
    var gold = mix(vec3<f32>(0.62, 0.24, 0.035), vec3<f32>(1.25, 0.66, 0.13), hash(leaf + 3.0) * 0.55 + crease * 0.45);
    gold *= mix(1.35, 1.0, smoothstep(0.02, 0.05, rim));
    // dove il foglio si è strappato si vede la lacca sotto
    let worn = fbm(q * 0.55 + 3.0) * 0.6 + fbm(q * 3.0) * 0.25 + up * 0.62 - 0.12 * hash(leaf + 11.0);
    let under = mix(vec3<f32>(0.22, 0.012, 0.010), vec3<f32>(0.008, 0.005, 0.008), smoothstep(0.62, 0.72, worn));
    var c = mix(gold, under, smoothstep(0.555, 0.570, worn));
    c = mix(vec3<f32>(1.30, 0.70, 0.15), c, smoothstep(0.0, 0.05, up));
    let s = sign(d);
    c = mix(c, vec3<f32>(6.5, 5.6, 4.0), 1.0 - smoothstep(0.016, 0.018, s));
    c = mix(c, vec3<f32>(0.002, 0.002, 0.008), max(bars(d, a, 0.0) * 0.75, bars(d, a, 1.0)));
    return c;
}
fn blacklight(d: vec3<f32>, a: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    var c = mix(sky.haze.rgb, vec3<f32>(0.001, 0.0012, 0.006), 1.0 - exp(-up * 5.0));
    // schizzi fluorescenti sulla volta: nessuno l'ha mai pulita
    let q = d.xz / (1.0 + up) * 2.6;
    let blot = fbm(q * 2.3 + 5.0);
    let ring = smoothstep(0.60, 0.63, blot) * (1.0 - 0.8 * smoothstep(0.63, 0.70, blot));
    let g = floor(q * 16.0);
    let r = distance(fract(q * 16.0), vec2<f32>(0.3 + 0.4 * hash(g), 0.3 + 0.4 * hash(g + 9.0)));
    let drop = (1.0 - smoothstep(0.05, 0.05 + 0.13 * hash(g + 4.0), r)) * step(0.78, hash(g + 2.0) * 0.6 + blot * 0.7);
    let tone = mix(vec3<f32>(0.05, 0.40, 0.20), vec3<f32>(0.60, 0.10, 0.02), smoothstep(0.45, 0.55, fbm(q * 0.7 + 30.0)));
    c += tone * (ring * 0.22 + drop * 0.7) * smoothstep(0.05, 0.3, up);
    let s = sign(d);
    c += vec3<f32>(0.62, 0.55, 2.4) * (1.0 - smoothstep(0.010, 0.014, s)) * 2.2 + vec3<f32>(0.012, 0.012, 0.10) * exp(-s * 9.0);
    c = mix(c, vec3<f32>(0.002, 0.001, 0.008), max(bars(d, a, 0.0) * 0.7, bars(d, a, 1.0)));
    return c;
}
fn smog(d: vec3<f32>, a: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    // cielo sporco a fasce larghe che sfumano, come vernice tirata male
    let q = vec2<f32>(a * 5.0, asin(clamp(d.y, -1.0, 1.0)) * 8.0);
    let x = (exp(-up * 3.2) + 0.34 * (fbm(q) - 0.5)) * 6.0;
    let tone = (floor(x) + smoothstep(0.15, 0.85, fract(x))) / 6.0;
    var c = mix(vec3<f32>(0.006, 0.010, 0.010), sky.haze.rgb, clamp(tone, 0.0, 1.0));
    let s = sign(d) + 0.0025 * (noise(q * 9.0) - 0.5);
    c += vec3<f32>(1.0, 0.62, 0.22) * ((1.0 - smoothstep(0.0105, 0.0130, s)) * 2.4 + 0.10 * exp(-s * 8.0));
    return mix(c, sky.haze.rgb * 0.4, max(bars(d, a, 0.0) * 0.4, bars(d, a, 1.0) * 0.7));
}

// ---------------------------------------------------------------- il cielo di giornata

fn clear_sky(d: vec3<f32>, to: f32) -> vec3<f32> {
    let up = max(d.y, 0.0);
    var c = mix(sky.zenith.rgb, sky.middle.rgb, exp(-up * 2.3));
    c = mix(c, sky.haze.rgb, exp(-up * 8.0) * 0.97);
    // verso il sole basso l'orizzonte si accende
    let low = 1.0 - smoothstep(0.15, 0.55, sky.sun.y);
    c += sky.beam.rgb * (0.50 * exp(-to * 7.0) + (0.13 + 0.25 * low) * exp(-to * 2.2)) * sky.beam.w * mix(1.0, 0.25, sky.sun.w);
    return c;
}
fn stars(d: vec3<f32>) -> vec3<f32> {
    let q = d.xz / (1.0 + max(d.y, 0.0)) * 90.0;
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let g = q * (1.0 + 1.3 * f32(k)) + 31.0 * f32(k);
        let i = floor(g);
        let o = fract(g) - vec2<f32>(0.2 + 0.6 * hash(i), 0.2 + 0.6 * hash(i + 9.0));
        let big = pow(hash(i + 4.0), 14.0);
        let blink = 0.8 + 0.2 * sin(globals.time * (1.0 + 3.0 * hash(i + 2.0)) + 40.0 * hash(i));
        c += mix(vec3<f32>(1.0, 0.80, 0.60), vec3<f32>(0.85, 1.0, 0.70), hash(i + 7.0)) * big * blink * (1.0 - smoothstep(0.02, 0.05 + 0.10 * big, length(o)));
    }
    // la fascia della galassia
    let tilt = normalize(vec3<f32>(0.5, 0.45, -0.7));
    let band = exp(-pow(dot(d, tilt) / 0.20, 2.0));
    let dust = fbm(q * 0.10 + 5.0);
    return c * 2.4 * (0.6 + band) + vec3<f32>(0.040, 0.050, 0.030) * band * smoothstep(0.25, 0.75, dust);
}
// Sbuffi tondi che si fondono fra loro: quanto è fitto, e in yz da che parte cresce. `half` è mezza larghezza della
// colonna nelle stesse misure.
fn puffs(p: vec2<f32>, seed: f32, half: f32) -> vec3<f32> {
    let i = floor(p);
    var all = vec3<f32>(0.0);
    for (var b = -1; b <= 1; b++) {
        for (var a = -1; a <= 1; a++) {
            let g = i + vec2<f32>(f32(a), f32(b));
            let at = g + 0.15 + 0.7 * vec2<f32>(hash(g + seed), hash(g + seed + 17.0));
            // ai lati della colonna gli sbuffi si fanno più piccoli e poi finiscono
            let r = (0.75 + 0.45 * hash(g + seed + 31.0)) * (1.0 - smoothstep(0.75, 1.5, abs(at.x) / half));
            let o = p - at;
            let k = 1.0 - dot(o, o) / max(r * r, 0.0001);
            if (k > 0.0) { all += vec3<f32>(k * k, -4.0 * k * o / (r * r)); }
        }
    }
    return all;
}
// Il fumo di un nido: una colonna che sale, si gonfia e piega col vento. Colore e quanto copre.
fn plume(d: vec3<f32>, nest: vec4<f32>) -> vec4<f32> {
    let side = max(length(d.xz), 0.001);
    let ahead = d.xz / side;
    let eye = view_bindings::view.world_position;
    // il fumo di un incendio: più sottile e chiaro, piegato dal vento, e non sale fino alle nuvole
    let wood = nest.w > 1.5;
    let bend = select(vec2<f32>(0.80, 0.60), normalize(sky.turn.zw + 1e-4) * (0.7 + 0.8 * length(sky.turn.zw)), wood);
    var o = nest.xz - eye.xz;
    var t = 0.0;
    var y = 0.0;
    // il vento la sposta con la quota, e la quota dipende da dove passa: due giri bastano
    for (var k = 0; k < 3; k++) {
        o = nest.xz - eye.xz + bend * (y * 0.22 + y * y * 0.0011);
        t = dot(o, ahead);
        y = eye.y + d.y / side * t - nest.y;
    }
    if (t <= 1.0 || y < -30.0) { return vec4<f32>(0.0); }
    let wide = select(12.0 + 0.125 * max(y, 0.0), 4.0 + 0.17 * max(y, 0.0), wood);
    let x = (o.x * ahead.y - o.y * ahead.x) / wide;
    if (abs(x) > 2.2) { return vec4<f32>(0.0); }
    // gli sbuffi crescono con la colonna e rotolano in su; larghi quanto alti a ogni quota
    let sunny = clamp((sky.sun.z * ahead.x - sky.sun.x * ahead.y) * -1.6, -1.0, 1.0);
    var p = vec2<f32>(x * 1.1, log(1.0 + max(y, -20.0) / select(85.0, 26.0, wood)) * 5.5 - globals.time * select(0.05, 0.16, wood));
    p += 0.35 * (vec2<f32>(noise(p * 2.2 + nest.x), noise(p * 2.2 + nest.x + 40.0)) - 0.5);
    let big = puffs(p, floor(nest.x), 1.1);
    let small = puffs(p * 2.3, floor(nest.x) + 5.0, 2.5);
    let body = big.x + small.x * 0.35 - 0.5 * smoothstep(0.8, 1.35, abs(x));
    let mild = sky.live.x;
    let ragged = body + mild * 0.45 * (fbm(p * 5.0 + nest.x) - 0.5);
    let solid = smoothstep(mix(0.28, 0.12, mild), mix(0.32, 0.62, mild), ragged) * (1.0 - smoothstep(select(170.0, 45.0, wood), select(460.0, 210.0, wood), y));
    // luce di lato: ogni sbuffo ha la sua parte accesa e la sua ombra
    let out = -(big.yz + small.yz * 0.45);
    let tone = clamp(0.42 + 0.62 * dot(out, vec2<f32>(0.8 * sunny, 0.55)) / sqrt(dot(out, out) + 2.2) + 0.16 * x * sunny, 0.0, 1.0);
    let step3 = mix(floor(tone * 3.99) / 3.0, clamp(tone + 0.35 * (fbm(p * 4.0 + 20.0) - 0.5), 0.0, 1.0), mild);
    let dark = vec3<f32>(0.070, 0.018, 0.016) + sky.haze.rgb * vec3<f32>(0.10, 0.05, 0.05);
    let fair = (sky.beam.rgb * 0.4 + sky.haze.rgb * 0.3 + 0.18) * vec3<f32>(0.62, 0.38, 0.27);
    var c = mix(dark, fair, step3);
    if (wood) { c = mix(vec3<f32>(0.020, 0.019, 0.022), sky.beam.rgb * 0.06 + sky.haze.rgb * 0.26 + 0.02, step3); }
    c = mix(c, sky.haze.rgb, 1.0 - exp(-t / select(800.0, 1500.0, wood)));
    // in basso si dirada: tinta di foschia, davanti alle montagne sarebbe un muro chiaro
    let root = smoothstep(-10.0, select(70.0, 8.0, wood), y);
    return vec4<f32>(c, solid * root * smoothstep(select(50.0, 20.0, wood), select(260.0, 75.0, wood), t) * select(nest.w * mix(0.85, 0.5, smoothstep(200.0, 600.0, t)), (nest.w - 2.0) * 0.86, wood));
}
// SOLE MARCIO: un tuorlo andato a male. Gonfio, il cuore nero, e cola piano verso l'orizzonte.
fn yolk(d: vec3<f32>, c0: vec3<f32>) -> vec3<f32> {
    let s = sky.sun.xyz;
    let ahead = dot(d, s);
    if (ahead < 0.2) { return c0; }
    let side = normalize(vec3<f32>(-s.z, 0.0, s.x));
    let over = cross(s, side);
    let p = vec2<f32>(dot(d, side), dot(d, over) * select(-1.0, 1.0, over.y > 0.0)) / ahead;
    let r = length(p);
    let a = atan2(p.y, p.x);
    let night = sky.sun.w;
    // l'aria attorno è bruciata, a cerchi come una macchia che si asciuga
    let edge = r + 0.05 * (fbm(p * 6.0 + 3.0) - 0.5);
    let mild = sky.live.x;
    var burn = 0.0;
    burn += 0.10 * (1.0 - smoothstep(mix(1.30, 1.05, mild), mix(1.31, 1.55, mild), edge));
    burn += 0.14 * (1.0 - smoothstep(mix(0.80, 0.6, mild), mix(0.81, 1.0, mild), edge));
    burn += 0.20 * (1.0 - smoothstep(mix(0.52, 0.36, mild), mix(0.53, 0.68, mild), edge));
    burn += 0.24 * (1.0 - smoothstep(mix(0.31, 0.2, mild), mix(0.32, 0.42, mild), edge));
    var c = c0 * mix(vec3<f32>(1.0), vec3<f32>(0.42, 0.16, 0.08), burn);
    // la sagoma: il disco e le colature, fuse
    let size = 0.180 * (1.0 + 0.05 * sin(a * 3.0 + globals.time * 0.2) + 0.04 * sin(a * 5.0 - 1.0));
    var body = size - r;
    for (var k = 0; k < 6; k++) {
        let h = hash(vec2<f32>(f32(k), 5.0 + sky.live.w));
        let x = (f32(k) - 2.5) * 0.056 + 0.020 * (h - 0.5);
        let long = 0.05 + 0.42 * h * h + 0.012 * sin(globals.time * 0.25 + f32(k) * 2.0);
        let top = -sqrt(max(0.0324 - x * x, 0.0)) * 0.75;
        let y = clamp(p.y, top - long, top);
        // il filo si stringe e finisce in una goccia
        let down = (top - y) / long;
        let wide = mix(0.040, 0.013, smoothstep(0.0, 0.55, down)) + 0.012 * smoothstep(0.80, 1.0, down) * (0.6 + h);
        var one = wide - length(p - vec2<f32>(x + 0.004 * sin(y * 40.0 + f32(k)), y));
        // ogni tanto una goccia si stacca e cade
        let fall = fract(globals.time / (11.0 + 9.0 * h) + h * 7.0);
        let drop = 0.017 * (1.0 - 0.6 * fall) - length((p - vec2<f32>(x, top - long - 0.60 * fall * fall)) * vec2<f32>(1.0, mix(1.0, 0.7, fall)));
        one = max(one, drop);
        // si fondono dove si toccano
        let m = clamp(0.5 + 0.5 * (one - body) / 0.040, 0.0, 1.0);
        body = mix(body, one, m) + 0.040 * m * (1.0 - m);
    }
    let rim = mix(vec3<f32>(3.0, 2.3, 1.0), vec3<f32>(0.75, 0.85, 0.42), night);
    let flesh = mix(vec3<f32>(2.0, 0.82, 0.14), vec3<f32>(0.36, 0.42, 0.16), night);
    let sore = mix(vec3<f32>(0.80, 0.14, 0.04), vec3<f32>(0.14, 0.12, 0.05), night);
    let gone = vec3<f32>(0.030, 0.006, 0.008);
    let bare = c;
    if (body > -0.010) { c = mix(c, sore * 0.45, 0.75); }
    if (body > 0.0) {
        c = rim;
        if (body > 0.006) { c = flesh; }
        // il cuore è spostato in alto e sbocconcellato
        let q = p - vec2<f32>(0.012, 0.020);
        let core = length(q) + 0.075 * (fbm(q * 11.0 + 1.0 + globals.time * 0.01) - 0.5);
        if (core < 0.132) { c = sore; }
        if (core < 0.108) { c = gone; }
        if (mild > 0.5) {
            // il tuorlo vero è più chiaro dove è sottile, e il marcio ci si allarga dentro
            c = mix(rim * 0.85, flesh, smoothstep(0.0, 0.040, body)) * (0.86 + 0.28 * fbm(p * 26.0 + 5.0));
            c = mix(c, sore, 1.0 - smoothstep(0.112, 0.158, core));
            c = mix(c, gone, 1.0 - smoothstep(0.082, 0.124, core));
        }
    }
    if (mild > 0.5) {
        // niente filo disegnato attorno: solo un alone, e il bordo che si fonde con l'aria
        let glow = bare + flesh * 0.42 * exp(-max(-body, 0.0) * 16.0);
        c = mix(glow, c, smoothstep(-0.003, 0.008, body));
    }
    // dietro la pioggia è una brace
    return mix(c, mix(bare, c * mix(vec3<f32>(0.42, 0.26, 0.20), vec3<f32>(1.0, 0.72, 0.45), night), 0.85), sky.middle.w * step(-0.010, body));
}
// Rumore largo `size` metri che, quando un pixel lo copre, diventa la sua media.
fn speck(q: vec2<f32>, size: f32, wide: f32) -> f32 {
    return mix(0.5, noise(q / size), smoothstep(2.0, 5.0, size / wide));
}
// Lo stesso sulle pareti, guardate di fronte da due lati: non si stira mai. `face` dice quale lato conta.
fn wall_speck(p: vec3<f32>, face: f32, size: vec2<f32>, wide: f32) -> f32 {
    let seen = smoothstep(2.0, 5.0, min(size.x, size.y) / wide);
    if (seen <= 0.0) { return 0.5; }
    return mix(0.5, mix(noise(vec2<f32>(p.z, p.y) / size), noise(vec2<f32>(p.x, p.y) / size + 19.0), face), seen);
}
// Le montagne oltre la zona (`ranges.rs`). Colore dei vertici: con alfa 0 è terreno (genere in y, ferita in z), con 1 una
// cosa costruita, con 2 una finestra. In `uv.y` quanto è fitto il bosco. La forma fine viene dalla pianta `relief`: la maglia
// serve solo alla sagoma.
const RANGE: f32 = 5300.0;
fn mountain(p: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, tint: vec4<f32>, d: vec3<f32>) -> vec3<f32> {
    let eye = view_bindings::view.world_position;
    let far = distance(p, eye);
    let thick = sky.turn.y;
    let night = sky.sun.w;
    let at = p.xz / (2.0 * RANGE) + 0.5;
    var open = textureSampleLevel(sunlit, smooth_edge, at, 0.0).r;
    // ombre di nuvole che passano sui monti
    let drift = noise(p.xz / 780.0 + globals.time * vec2<f32>(0.011, 0.006)) * 0.65 + noise(p.xz / 310.0 + globals.time * vec2<f32>(0.020, 0.012)) * 0.35;
    open *= 1.0 - 0.62 * smoothstep(0.50, 0.66, drift + 0.25 * (sky.shade.w - 0.27)) * (1.0 - night);
    var n = normalize(normal);
    var c = tint.rgb;
    var glow = vec3<f32>(0.0);
    var hollow = 0.5;
    if (tint.a < 0.5) {
        // quanto terreno copre un pixel, di traverso e in profondità
        let wide = max(far * 0.0013, 0.5);
        let flat = wide / clamp(abs(dot(n, d)), 0.30, 1.0);
        let map = textureSampleLevel(relief, smooth_edge, at, max(log2(flat / 5.18) - 0.4, 0.0));
        let bent = map.xy * 2.0 - 1.0;
        n = normalize(vec3<f32>(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.02)), bent.y));
        hollow = map.z;
        let water = map.w;
        let kind = tint.g;
        let mesa = smoothstep(0.55, 0.95, kind);
        let pale = smoothstep(0.1, 0.45, kind) * (1.0 - mesa);
        let steep = 1.0 - n.y;
        let near = 1.0 - smoothstep(1500.0, 2100.0, length(p.xz));
        let blot = noise(p.xz / 190.0 + 3.0) * 0.55 + noise(p.xz / 61.0) * 0.45;
        let fine = speck(p.xz, 23.0, wide) * 0.6 + speck(p.xz, 9.0, wide) * 0.4;
        let lean = steep + 0.09 * (blot - 0.5) + 0.10 * (fine - 0.5) - 0.04 * near;

        // roccia: masse chiare e scure, strati appena inclinati, crepe che scendono
        let face = smoothstep(0.25, 0.75, n.z * n.z / max(n.x * n.x + n.z * n.z, 0.0001));
        let mass = wall_speck(p, face, vec2<f32>(85.0, 120.0), wide) * 0.6 + wall_speck(p, face, vec2<f32>(24.0, 46.0), wide) * 0.4;
        let crack = wall_speck(p, face, vec2<f32>(7.0, 38.0), wide * 0.6);
        let bed = p.y + dot(p.xz, vec2<f32>(0.11, -0.07)) + 16.0 * noise(p.xz / 330.0) + 3.0 * noise(p.xz / 70.0);
        let layer = speck(vec2<f32>(bed, 3.0), 30.0, wide) * 0.55 + speck(vec2<f32>(bed, 90.0), 11.0, wide) * 0.45;
        let band = mix(mass, smoothstep(0.32, 0.64, layer), max(mesa * 0.85, 0.35 * pale + 0.20));
        var rock = mix(vec3<f32>(0.150, 0.145, 0.150), vec3<f32>(0.330, 0.305, 0.275), band);
        rock = mix(rock, mix(vec3<f32>(0.290, 0.245, 0.200), vec3<f32>(0.560, 0.490, 0.390), band), pale);
        rock = mix(rock, mix(vec3<f32>(0.300, 0.120, 0.070), vec3<f32>(0.640, 0.360, 0.190), band), mesa);
        rock *= (0.72 + 0.56 * crack) * (0.80 + 0.40 * mass);

        // in piano: prati, campi a pezze, più in alto erba secca
        var grass = mix(vec3<f32>(0.150, 0.190, 0.070), vec3<f32>(0.300, 0.290, 0.120), blot * 0.6 + fine * 0.4);
        grass = mix(grass, vec3<f32>(0.34, 0.28, 0.16), smoothstep(230.0, 480.0, p.y) * 0.75 + mesa * 0.4);
        let plots = cells(p.xz / 74.0 + 0.25 * noise(p.xz / 60.0));
        let tilled = near * smoothstep(0.42, 0.52, noise(p.xz / 330.0 + 50.0)) * (1.0 - smoothstep(0.05, 0.11, steep));
        let row = 0.90 + 0.20 * step(0.5, fract(dot(p.xz, vec2<f32>(cos(plots.y * 6.0), sin(plots.y * 6.0))) / 9.0)) * smoothstep(3.0, 1.2, wide);
        var crop = vec3<f32>(0.58, 0.44, 0.16);
        if (plots.y > 0.40) { crop = vec3<f32>(0.25, 0.30, 0.10); }
        if (plots.y > 0.66) { crop = vec3<f32>(0.31, 0.21, 0.13); }
        if (plots.y > 0.84) { crop = vec3<f32>(0.40, 0.40, 0.16); }
        // fra un campo e l'altro una siepe
        crop = mix(vec3<f32>(0.070, 0.095, 0.036), crop * row, smoothstep(0.02, 0.06, plots.x));
        c = mix(grass, crop, tilled);
        // ghiaioni che scendono dai canaloni e si allargano ai piedi delle pareti
        let scree = mix(rock, vec3<f32>(lum3(rock)) * 1.2, 0.5) * (0.88 + 0.24 * fine);
        c = mix(c, scree, smoothstep(0.12, 0.19, lean + 0.10 * (water - 0.35)) * smoothstep(110.0, 260.0, p.y + 200.0 * mesa + 160.0 * pale));
        // bosco: scende nelle valli e si dirada salendo
        let wood = smoothstep(0.30, 0.62, uv.y + 0.55 * (fine - 0.5)) * (1.0 - smoothstep(0.30, 0.40, lean));
        if (wood > 0.0) {
            let q = vec2<f32>(p.x, p.z + p.y * 0.9);
            let puff = speck(q, 9.0, wide) * 0.6 + speck(q + 40.0, 4.3, wide) * 0.4;
            let leaf = mix(vec3<f32>(0.044, 0.072, 0.032), vec3<f32>(0.145, 0.165, 0.055), clamp(0.40 + 0.9 * (blot - 0.5) + 0.5 * (speck(q, 26.0, wide) - 0.5), 0.0, 1.0));
            c = mix(c, leaf * (0.45 + 1.10 * smoothstep(0.15, 0.80, puff)), wood);
        }
        c = mix(c, rock, smoothstep(0.23, 0.34, lean));
        // neve: sulle cime, dove non è troppo ripido, e giù per i canaloni in ombra
        // rotta dalle rocce che spuntano: a macchie nette, mai a colate lisce
        let patchy = speck(vec2<f32>(p.x + p.y * 0.4, p.z - p.y * 0.4), 42.0, wide) * 0.5 + speck(vec2<f32>(p.x - p.y, p.z + p.y), 15.0, wide) * 0.5;
        let line = 560.0 + 190.0 * (blot - 0.5) + 260.0 * (patchy - 0.5) - 250.0 * (hollow - 0.5) - 90.0 * (water - 0.3) + 700.0 * mesa + 90.0 * pale;
        let ledge = lean - 0.12 * smoothstep(line, line + 420.0, p.y) - 0.16 * (hollow - 0.5) + 0.26 * (patchy - 0.5) + 0.10 * (layer - 0.5);
        let snow = smoothstep(-10.0, 70.0, p.y - line) * (1.0 - smoothstep(0.36, 0.46, ledge));
        // sotto la neve la roccia è bagnata, più scura
        c *= 1.0 - 0.30 * smoothstep(-220.0, 60.0, p.y - line) * (1.0 - snow);
        c = mix(c, vec3<f32>(0.70, 0.75, 0.84) * (0.86 + 0.14 * fine) * mix(0.82, 1.0, smoothstep(0.30, 0.55, 1.0 - hollow * 0.6)), snow);
        // la ferita: roccia bruciata, e in fondo brace che respira
        if (tint.b > 0.01) {
            c = mix(c, vec3<f32>(0.060, 0.022, 0.022), smoothstep(0.10, 0.45, tint.b));
            let vein = 1.0 - abs(wall_speck(p, face, vec2<f32>(34.0, 48.0), wide) * 2.0 - 1.0);
            let hot = smoothstep(0.55, 0.95, tint.b + 0.25 * (vein - 0.5)) + smoothstep(0.86, 0.97, vein) * smoothstep(0.15, 0.4, tint.b) * 0.6;
            glow = vec3<f32>(1.9, 0.30, 0.055) * hot * (0.8 + 0.2 * sin(globals.time * 0.7 + p.y * 0.02)) * (0.45 + 0.8 * mass);
        }
    }
    if (tint.a > 1.5) {
        c = mix(vec3<f32>(0.05, 0.05, 0.06), vec3<f32>(0.0), night);
        glow = tint.rgb * 2.2 * max(night, 0.7 * sky.middle.w);
    }
    // sole di taglio, cielo dall'alto, un po' di riverbero dal basso
    let sun = max(dot(n, sky.sun.xyz), 0.0) * open;
    let hue = mix(vec3<f32>(lum3(sky.haze.rgb)), sky.haze.rgb, 0.45);
    let cool = mix(vec3<f32>(lum3(sky.middle.rgb)) * vec3<f32>(0.86, 0.98, 1.16), sky.middle.rgb, 0.35);
    let fill = (cool * (0.55 + 0.45 * n.y) * 0.28 + hue * 0.05) * mix(1.25, 0.35, smoothstep(0.38, 0.72, hollow));
    c = c * (sky.beam.rgb * sun * mix(2.0, 0.9, sky.middle.w) + fill) + glow;
    // l'aria: cresce con la distanza, verso il sole si accende, e in basso fra una catena e l'altra resta la nebbia
    let toward = max(dot(normalize(d.xz), normalize(sky.sun.xz + vec2<f32>(0.0001, 0.0))), 0.0);
    let reach = mix(14000.0, 5200.0, thick);
    let foot = 0.50 * exp(-max(p.y + 6.0, 0.0) / mix(9.0, 20.0, thick)) * smoothstep(500.0, 1500.0, far);
    let vale = 0.14 * exp(-max(p.y - 20.0, 0.0) / 42.0) * smoothstep(1600.0, 3000.0, far) * (0.5 + noise(p.xz / 420.0 + globals.time * 0.01));
    let veil = 1.0 - exp(-far / reach * (1.0 + 0.25 * toward)) * (1.0 - 0.92 * foot) * (1.0 - clamp(vale, 0.0, 0.8));
    let mist = mix(sky.haze.rgb, mix(sky.haze.rgb, sky.middle.rgb, 0.45), smoothstep(0.0, 0.16, d.y));
    return mix(c, mist, veil);
}
fn lum3(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn day(d: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let to = acos(clamp(dot(d, sky.sun.xyz), -1.0, 1.0));
    let turn = sky.live.y;
    let r = vec3<f32>(d.x * cos(turn) - d.z * sin(turn), d.y, d.x * sin(turn) + d.z * cos(turn));
    let uv = vec2<f32>(atan2(r.z, r.x) / (2.0 * PI) + 0.5, 1.0 - asin(clamp(r.y, 0.0, 1.0)) / (PI * 0.5));
    let night = sky.sun.w;
    var c = clear_sky(d, to);
    if (sky.zenith.w > 0.0) { c += stars(d) * sky.zenith.w * smoothstep(0.15, 0.5, d.y); }
    // la volta è macchiata come un soffitto dove è passata l'acqua: aloni larghi, più scuri sull'orlo
    let q = r.xz / (0.35 + max(r.y, 0.0)) * 1.15 + sky.live.w;
    let damp = fbm(q) * 0.75 + fbm(q * 2.7 + 9.0) * 0.25;
    let mild = sky.live.x;
    let inside = smoothstep(mix(0.50, 0.40, mild), mix(0.515, 0.62, mild), damp);
    let brim = inside * (1.0 - smoothstep(0.515, mix(0.575, 0.70, mild), damp));
    let old = smoothstep(mix(0.60, 0.52, mild), mix(0.612, 0.72, mild), damp);
    let grime = inside * 0.10 + brim * 0.16 + old * 0.10;
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.42, 0.26, 0.20), grime);
    c = yolk(d, c);

    // due fogli: quello di adesso e quello del tempo che arriva
    var k = mix(textureSampleLevel(clouds, smooth_edge, uv, 0.0), textureSampleLevel(clouds_next, smooth_edge, uv, 0.0), sky.turn.x);
    // il lampo accende le nuvole da dentro, un pezzo di cielo per volta
    if (sky.live.z > 0.001) {
        let at = floor(globals.time / 3.0);
        let spot = vec2<f32>(hash(vec2<f32>(at, 1.0)), 0.55 + 0.35 * hash(vec2<f32>(at, 2.0)));
        let off = vec2<f32>(fract(uv.x - spot.x + 0.5) - 0.5, (uv.y - spot.y) * 0.25);
        k += vec4<f32>(vec3<f32>(1.0, 0.92, 0.70) * sky.live.z * (0.25 + 2.2 * exp(-dot(off, off) * 160.0)) * k.a * (0.4 + dot(k.rgb, vec3<f32>(1.2))), 0.0);
    }
    // la nebbia si mangia le nuvole basse e vela le altre
    k *= smoothstep(0.02, 0.34, d.y) * 0.92;
    // le nuvole attorno al sole sono bruciate via; nel temporale ne resta un velo che gli passa davanti
    k *= max(smoothstep(0.28, 0.46, to), 0.55 * sky.middle.w);
    c = c * (1.0 - k.a) + k.rgb;
    let low = mix(sky.haze.rgb, c, smoothstep(-0.02, 0.36, d.y));
    c = mix(low, c, 0.25 * smoothstep(0.0, 0.1, d.y));

    // sotto la linea più bassa resta solo l'aria
    c = mix(sky.haze.rgb, c, smoothstep(-0.02, 0.055, d.y));
    // il terreno ci si perde dentro
    return smokes(d, mix(sky.haze.rgb, c, smoothstep(-0.02, 0.022, d.y)));
}
// Davanti a tutto, montagne comprese, i fumi dei nidi.
fn smokes(d: vec3<f32>, c0: vec3<f32>) -> vec3<f32> {
    var c = c0;
    for (var n = 0; n < 8; n++) {
        if (sky.nests[n].w <= 0.0) { continue; }
        let smoke = plume(d, sky.nests[n]);
        c = mix(c, smoke.rgb, smoke.a * smoothstep(-0.02, 0.022, d.y));
    }
    return c;
}

// Metri oltre la linea del buio al bordo della zona: la stessa formula di `gloom.rs`.
fn gloom(p: vec2<f32>) -> f32 {
    let a = abs(p) / 768.0;
    let b = a * a * a * a;
    let r = pow(dot(b, b), 0.125) * 768.0;
    return r - 698.0 + 5.0 * sin(p.x * 0.031 + 1.0) + 5.0 * sin(p.y * 0.027 + 2.0) + 3.0 * sin((p.x - p.y) * 0.06);
}

// Il cielo, o le montagne: hanno lo stesso materiale e si distinguono dai colori nei vertici.
@if(VERTEX_COLORS)
fn air(in: VertexOutput, d: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    return smokes(d, mountain(in.world_position.xyz, in.world_normal, in.uv, in.color, d));
}
@if(!VERTEX_COLORS)
fn air(in: VertexOutput, d: vec3<f32>, sun: vec3<f32>) -> vec3<f32> { return day(d, sun); }
// La distanza scritta per la passata finale: i monti si distinguono dal cielo, perché la loro foschia l'hanno già.
@if(VERTEX_COLORS)
const AWAY: f32 = 812.0;
@if(VERTEX_COLORS)
const THIN: f32 = 0.16;
@if(!VERTEX_COLORS)
const AWAY: f32 = 802.0;
@if(!VERTEX_COLORS)
const THIN: f32 = 0.75;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view_bindings::view.world_position);
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let s = max(dot(d, sun), 0.0);
    let up = max(d.y, 0.0);
    let a = atan2(d.z, d.x);
    let kind = i32(sky.haze.w + 0.5);
    var c: vec3<f32>;
    if (kind == 1) { c = fresco(d, sun, a); }
    else if (kind == 2) { c = night(d, a); }
    else if (kind == 3) { c = ink(d, sun, a); }
    else if (kind == 4) { c = site(d, a); }
    else if (kind == 5) { c = lacquer(d, a); }
    else if (kind == 6) { c = blacklight(d, a); }
    else if (kind == 7) { c = smog(d, a); }
    else if (kind == 8) { c = air(in, d, sun); }
    else { c = dusk(d, sun, s, up, a); }
    // da dentro il buio al bordo il cielo si chiude
    c = mix(c, vec3<f32>(0.007, 0.003, 0.008), smoothstep(2.0, 24.0, gloom(view_bindings::view.world_position.xz)));
    if (sky.low.w > 0.0) {
        // la foschia che riempie i bassi in lontananza (finish.wesl) continua sul cielo, o le quinte finirebbero contro un'altra
        // tinta. Sta qui e non nella passata finale perché lì copriva anche ciò che vola davanti: corvi, trombe, fiamme
        let side = dot(d, sky.sun.xyz) * 0.5 + 0.5;
        let l = dot(sky.haze.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let cold = mix(vec3<f32>(l), sky.haze.rgb, 0.35) * vec3<f32>(0.86, 0.95, 1.03) * 0.80;
        let mist = mix(cold, sky.haze.rgb * mix(vec3<f32>(1.0), sky.low.rgb * 1.25, 0.6), smoothstep(0.35, 0.98, side));
        c = mix(c, mist * 0.95, (1.0 - smoothstep(-0.01, 0.13, d.y)) * THIN * sky.low.w);
    }
    return vec4<f32>(c, AWAY);
}
