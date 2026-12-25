// Il cielo di ogni stile. L'orizzonte ha sempre il colore della foschia, così il terreno ci si perde dentro.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings as view_bindings};

struct Sky {
    // colore della foschia; w stile
    haze: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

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
    // cielo a quadri grossi, come una trama povera stirata troppo
    let q = floor(vec2<f32>(a * 40.0, asin(clamp(d.y, -1.0, 1.0)) * 40.0));
    let step5 = floor((exp(-up * 3.2) + (hash(q) - 0.5) * 0.14 + 0.25 * (noise(q * 0.09) - 0.5)) * 7.0) / 7.0;
    var c = mix(vec3<f32>(0.006, 0.010, 0.010), sky.haze.rgb, clamp(step5, 0.0, 1.0));
    let e = floor(vec2<f32>(a * 200.0, d.y * 200.0)) / 200.0;
    let s = sign(normalize(vec3<f32>(cos(e.x) * sqrt(1.0 - e.y * e.y), e.y, sin(e.x) * sqrt(1.0 - e.y * e.y))));
    c += vec3<f32>(1.0, 0.62, 0.22) * (step(s, 0.012) * 2.4 + 0.10 * exp(-s * 8.0));
    return mix(c, sky.haze.rgb * 0.4, max(bars(d, a, 0.0) * 0.4, bars(d, a, 1.0) * 0.7));
}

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
    else { c = dusk(d, sun, s, up, a); }
    return vec4<f32>(c, 802.0);
}
