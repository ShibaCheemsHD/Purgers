// Passata finale sull'immagine: contorni dalla profondità (che i materiali scrivono nell'alfa), toni, bordo, grana.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Finish {
    // colore del contorno; w forza
    ink: vec4<f32>,
    // tinta delle ombre; w contrasto
    low: vec4<f32>,
    // tinta delle luci; w saturazione
    high: vec4<f32>,
    // x spessore del contorno in pixel a 900 righe, y bordo scuro, z grana, w stile
    dial: vec4<f32>,
    // x quanto riflette il terreno, y onde, z quanto è bagnato, w 1 = pozze come nella pelle
    wet: vec4<f32>,
    eye: vec4<f32>,
    clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    // x lato di un pixel grosso in pixel veri (0 = spento), y gradini di chiarezza a ogni raddoppio,
    // z quanto corre lo sguardo, 0..1: di corsa il ricordo conta meno, o lascerebbe strisce; w 1 = stacco
    cell: vec4<f32>,
    // da dove si guardava nel fotogramma prima
    clip_before: mat4x4<f32>,
    // ---- studio.rs: quanto valgono x ombre di nuvole, y raggi, z lontananza, w ombra di contatto
    art: vec4<f32>,
    // x poche tinte, y il male attorno ai nidi, z quante nuvole, w secondi
    air: vec4<f32>,
    // verso il sole; w 1 = notte
    sun: vec4<f32>,
    // colori del sole e della foschia; nei w, dove sta l'angelo (x e z)
    gold: vec4<f32>,
    haze: vec4<f32>,
    // xy dove, z fin dove guasta, w raggio dell'onda che lo ha guarito (0 = è vivo)
    nests: array<vec4<f32>, 8>,
}
@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> fin: Finish;
// com'erano i quadretti nel fotogramma prima: rgb colore, w gradino di chiarezza + 100, o 1 se era tratto,
// o FINE dove l'immagine non è a quadretti
@group(0) @binding(3) var past: texture_2d<f32>;
// I conti che valgono per più punti si fanno prima, una volta sola, su immagini piccole (vedi `last.rs`).
// `one` è l'unica che serve a chi le prepara: la distanza dei quadretti grandi a `small_blocks`, l'immagine a metà a `rays`
@group(1) @binding(0) var one: texture_2d<f32>;
// quadretti grandi e piccoli: colore e bordo; da ricordare; quanto è lontano ciò che si è preso, e la cosa più vicina
@group(1) @binding(1) var big_color: texture_2d<f32>;
@group(1) @binding(2) var big_keep: texture_2d<f32>;
@group(1) @binding(3) var big_away: texture_2d<f32>;
@group(1) @binding(4) var small_color: texture_2d<f32>;
@group(1) @binding(5) var small_keep: texture_2d<f32>;
@group(1) @binding(6) var small_away: texture_2d<f32>;
// un punto ogni due per lato: l'alfa dell'immagine, e quanto cielo acceso c'è verso il sole
@group(1) @binding(7) var half_far: texture_2d<f32>;
@group(1) @binding(8) var half_rays: texture_2d<f32>;
@group(1) @binding(9) var smooth_: sampler;
// la distanza esatta (rovesciata: 1 addosso, 0 lontanissimo), che nell'alfa è troppo grossolana per un bullone
@if(QUATTRO) @group(1) @binding(10) var exact4: texture_depth_multisampled_2d;
@if(!QUATTRO) @group(1) @binding(10) var exact1: texture_depth_2d;

// Distanza dalla telecamera; negativa dove non si sa (materiali senza la nostra tabella).
fn far(uv: vec2<f32>) -> f32 {
    let a = textureSampleLevel(img, smp, uv, 0.0).a;
    return select(a - 2.0, -1.0, a <= 1.001);
}
fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + vec2<i32>(100000));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn soft(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - i);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}

fn shown(p: vec3<f32>) -> vec3<f32> {
    let c = fin.clip_from_world * vec4<f32>(p, 1.0);
    return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, c.w);
}
// Il terreno riflette davvero ciò che si vede: dal punto a terra si segue il raggio rimbalzato sull'immagine.
fn mirror(uv: vec2<f32>, d: f32) -> vec4<f32> {
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let w = fin.world_from_clip * clip;
    let ray = normalize(w.xyz / w.w - fin.eye.xyz);
    let at = fin.eye.xyz + ray * d;
    if (abs(at.y) > 0.012 + d * 0.002 || ray.y > -0.01) { return vec4<f32>(0.0); }
    let q = at.xz;
    let pool = smoothstep(0.49, 0.50, soft(q * 0.30 + 3.0) * 0.7 + soft(q * 1.1) * 0.3);
    let wet = mix(1.0, pool, fin.wet.w) * fin.wet.z;
    if (wet <= 0.01) { return vec4<f32>(0.0); }
    let wave = (vec2<f32>(soft(q * 1.6), soft(q * 1.6 + 40.0)) - 0.5) * fin.wet.y;
    let n = normalize(vec3<f32>(wave.x, 1.0, wave.y));
    let r = reflect(ray, n);
    let fresnel = 0.22 + 0.78 * pow(1.0 - max(-ray.y, 0.0), 3.0);
    var hop = 0.05;
    var gone = 0.02;
    var got = vec3<f32>(0.0);
    var found = 0.0;
    for (var k = 0; k < 64; k++) {
        let last = gone;
        gone += hop;
        hop *= 1.09;
        var v = shown(at + r * gone);
        if (v.z <= 0.05 || v.x < 0.0 || v.x > 1.0 || v.y < 0.0 || v.y > 1.0) { break; }
        var here = far(v.xy);
        if (here < 0.0) { continue; }
        let deep = distance(at + r * gone, fin.eye.xyz) - here;
        let sky = k > 56 && here > 600.0;
        if (!sky && (deep < 0.0 || deep > hop * 2.0 + 0.9)) { continue; }
        if (!sky) {
            // si stringe sul punto esatto, così i bordi riflessi sono netti
            var a = last;
            var b = gone;
            for (var j = 0; j < 5; j++) {
                let h = (a + b) * 0.5;
                v = shown(at + r * h);
                here = far(v.xy);
                if (here > 0.0 && distance(at + r * h, fin.eye.xyz) > here) { b = h; } else { a = h; }
            }
            v = shown(at + r * b);
            // passato dietro a qualcosa senza toccarlo: si va avanti
            if (abs(distance(at + r * b, fin.eye.xyz) - far(v.xy)) > 0.10 + 0.02 * here) { continue; }
        }
        let edge = min(min(v.x, 1.0 - v.x), min(v.y, 1.0 - v.y));
        got = min(textureSampleLevel(img, smp, v.xy, 0.0).rgb, vec3<f32>(6.0));
        found = smoothstep(0.0, 0.06, edge);
        break;
    }
    return vec4<f32>(got, found * wet * fresnel * fin.wet.x);
}

// Un lume a un palmo dal metallo dà un numero che l'immagine non sa tenere: diventa infinito, e il bagliore ne fa un
// quadrato di tinta piena grande mezzo schermo. Qui entra solo ciò che è un numero vero.
fn sane(c: vec4<f32>) -> vec4<f32> { return vec4<f32>(min(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(600.0)), c.a); }
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Il tratto di `ink.wesl` si riconosce da qui: nell'alfa porta questo in più.
const INK: f32 = 4096.0;
// Nell'alfa c'è anche la distanza, e il cielo è la cosa più lontana (sky.wesl): fin lì non è inchiostro.
// Senza toglierla il cielo conta come un quinto di tratto, e dove è passato un contorno ne resta la scia
const SKY: f32 = 802.0;
// Quanto due colori si somigliano, 0 = uguali.
fn apart(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let d = sqrt(a) - sqrt(b);
    return dot(d, d) / (0.02 + lum(a) + lum(b));
}
struct Chunk {
    color: vec3<f32>,
    // quanto è lontano ciò di cui si è preso il colore
    away: f32,
    // da ricordare per il fotogramma dopo
    keep: vec4<f32>,
    // 1 = ci passa un bordo di colore o il tratto, 0 = dentro è tutto uguale
    edge: f32,
}
// La distanza scritta nell'alfa, anche sotto il tratto. Un punto a metà tra tratto e sfondo non dice niente: conta lontanissimo.
fn deep(a: f32) -> f32 {
    if (a > INK) { return a - INK - 2.0; }
    // il fumo di volume.wesl la scrive negativa
    if (a < -1.0) { return -a - 2.0; }
    return select(a - 2.0, 9999.0, a <= 1.001 || a > SKY + 1.0);
}
// La distanza della cosa più vicina in un quadretto. Un bordo vicino contro lo sfondo è cosa vicina: si guarda anche
// appena fuori.
fn nearest(at: vec2<f32>, k: i32) -> f32 {
    let size = vec2<i32>(textureDimensions(img));
    let base = vec2<i32>(at) / k * k;
    var away = 9999.0;
    for (var j = 0; j < 4; j++) {
        let o = vec2<i32>(select(-1, k, j % 2 == 1), select(-1, k, j > 1));
        away = min(away, deep(textureLoad(img, clamp(base + o, vec2<i32>(0), size - 1), 0).a));
    }
    for (var j = 0; j < k * k; j++) {
        away = min(away, deep(textureLoad(img, min(base + vec2<i32>(j % k, j / k), size - 1), 0).a));
    }
    return away;
}
// Un pixel grosso. Decide la maggioranza di ciò che c'è dentro, non il punto al centro; e chi c'era già resta
// finché ne rimane almeno un quarto: un bordo che gli passa vicino lo cambia una volta sola.
fn chunk(at: vec2<f32>, k: i32) -> Chunk {
    let size = vec2<i32>(textureDimensions(img));
    let base = vec2<i32>(at) / k * k;
    let old = sane(textureLoad(past, min(base, size - 1), 0));
    // dopo uno stacco (un salto della camera) il ricordo è di un altro posto
    let cut = fin.cell.w > 0.5;
    let had_ink = old.w == 1.0 && !cut;
    let had = old.w > 1.5 && !cut;
    var all: array<vec4<f32>, 36>;
    var far_of: array<f32, 36>;
    var mean = vec3<f32>(0.0);
    var much = 0.0;
    var ink = 0.0;
    var own = 9999.0;
    var front = 9999.0;
    var back = 0.0;
    var pen = vec4<f32>(0.0);
    var same = vec4<f32>(0.0);
    let n = k * k;
    for (var j = 0; j < n; j++) {
        let s = sane(textureLoad(img, min(base + vec2<i32>(j % k, j / k), size - 1), 0));
        let part = clamp((s.a - SKY) / (INK - SKY), 0.0, 1.0);
        let d = deep(s.a);
        // il bordo di una nuvola non è una sagoma
        if (s.a > -1.0) {
            front = min(front, d);
            back = max(back, d);
        }
        ink += part;
        if (part > pen.w) { pen = vec4<f32>(s.rgb, part); }
        far_of[j] = d;
        // le scintille non devono accendere un quadretto intero
        let c = clamp(s.rgb, vec3<f32>(0.0), vec3<f32>(8.0));
        let w = 1.0 - part;
        all[j] = vec4<f32>(c, w);
        mean += c * w;
        much += w;
        if (had && w > 0.6 && apart(c, old.rgb) < 0.022) { same += vec4<f32>(c, 1.0); }
    }
    let most = f32(n);
    if (ink > most * select(0.26, 0.12, had_ink)) { return Chunk(pen.rgb, nearest(at, k), vec4<f32>(pen.rgb, 1.0), 1.0); }
    mean /= max(much, 0.001);
    var c = mean;
    if (same.w >= most * mix(0.22, 0.60, fin.cell.z)) {
        c = same.rgb / same.w;
        var least = 1e9;
        for (var j = 0; j < n; j++) {
            let d = apart(all[j].rgb, c) + (1.0 - all[j].w);
            if (d < least) { least = d; own = far_of[j]; }
        }
    } else {
        // il campione più simile agli altri: sui bordi vince un colore o l'altro, mai una via di mezzo
        var least = 1e9;
        for (var j = 0; j < n; j++) {
            if (all[j].w < 0.6) { continue; }
            let d = apart(all[j].rgb, mean);
            if (d < least) { least = d; c = all[j].rgb; own = far_of[j]; }
        }
    }
    var rough = 0.0;
    for (var j = 0; j < n; j++) {
        if (all[j].w > 0.6) { rough = max(rough, apart(all[j].rgb, c)); }
    }
    // un salto di distanza è una sagoma e conta sempre; un colore solo se stacca davvero, o erba e fughe dei muri si impastano
    // con i pixel ridotti (parte decimale di `cell.x`) conta solo la sagoma
    let paint = select(smoothstep(0.022, 0.060, rough), 0.0, fract(fin.cell.x) > 0.1);
    var edge = select(paint, 1.0, ink > 0.02 || back > front * 1.06 + 0.10);
    // e coi quadretti anche sui pezzi (`Pixels::Parts`) contano i bordi di ogni pezzo del modello
    if (edge < 1.0 && fract(fin.cell.x) > 0.4 && rough > 0.012) {
        edge = smoothstep(0.012, 0.030, rough) * seam(at, k);
        // il filo nero fra un pezzo e l'altro è più sottile di un quadretto: a maggioranza sparirebbe, quindi vince lui
        var dark = vec4<f32>(0.0);
        for (var j = 0; j < n; j++) {
            if (lum(all[j].rgb) < lum(mean) * 0.35) { dark += vec4<f32>(all[j].rgb, 1.0); }
        }
        let held = had && lum(old.rgb) < lum(mean) * 0.45;
        if (edge > 0.0 && dark.w > most * select(0.26, 0.12, held)) { c = dark.rgb / dark.w; }
    }
    // anche le sfumature d'aria, fumo e trame salgono a gradini, così i loro bordi cadono sulla griglia;
    // per cambiare gradino bisogna superarlo di un po'
    let l = max(lum(c), 0.0002);
    let u = log2(l) * fin.cell.y;
    var step = round(u);
    // ma dopo un po' il ricordo cede, o nella nebbia resterebbe la sagoma di ciò che è già passato.
    // L'età sta nei decimali: sedicesimi, i più fini che la trama tiene
    let was = floor(old.w) - 100.0;
    let age = fract(old.w);
    var next = 0.0;
    if (had && abs(u - was) < mix(0.72, 0.5, smoothstep(0.5, 0.93, age))) {
        step = was;
        next = min(age + 0.0625, 0.9375);
    }
    return Chunk(c * exp2(step / fin.cell.y) / l, own, vec4<f32>(c, step + 100.0 + next), edge);
}

fn exact_at(p: vec2<i32>) -> f32 {
    @if(QUATTRO) { return textureLoad(exact4, p, 0); }
    @if(!QUATTRO) { return textureLoad(exact1, p, 0); }
}
// Dove un pezzo del modello finisce sopra un altro, o la superficie fa uno spigolo: quanto il quadretto esce dal piano che
// passa fra chi gli sta ai due lati, in parti della sua distanza. L'inverso della distanza su un piano cambia sempre di
// passo uguale, quindi un muro o una strada di striscio non contano.
// Contano solo i pezzi larghi sullo schermo (Marco, 2/1): da tutti e due i lati la superficie deve continuare per qualche
// quadretto. Così bulloni, fibbie e occhi restano nitidi, e da lontano tutto il modello.
fn seam(at: vec2<f32>, k: i32) -> f32 {
    let size = vec2<i32>(textureDimensions(img)) - 1;
    let mid = vec2<i32>(at) / k * k + k / 2;
    let c = exact_at(min(mid, size));
    // oltre 14 metri (il piano vicino sta a 5 centimetri)
    if (c < 0.05 / 14.0) { return 0.0; }
    let r = k / 2 + 1;
    let wide = i32(fin.cell.x) * 3;
    // più è lontano, più il rilievo dev'essere grosso: a otto metri due centimetri, o le fughe dei mattoni si sgranano
    let least = 0.0008 + 0.0003 * max(0.05 / c - 2.0, 0.0);
    var best = 0.0;
    var ways = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1), vec2<i32>(1, -1));
    for (var j = 0; j < 4; j++) {
        let a = exact_at(clamp(mid + ways[j] * r, vec2<i32>(0), size));
        let b = exact_at(clamp(mid - ways[j] * r, vec2<i32>(0), size));
        let off = abs((a + b) * 0.5 - c) / c;
        if (off < least) { continue; }
        let broken = max(bent(mid, ways[j], r, wide, a, size), bent(mid, -ways[j], r, wide, b, size));
        best = max(best, smoothstep(least, least * 1.7, off) * (1.0 - smoothstep(least * 2.0, least * 3.0, broken)));
    }
    return best * smoothstep(0.05 / 14.0, 0.05 / 9.0, c);
}
// Quanto si piega la superficie andando via dal bordo, a due passi larghi.
fn bent(mid: vec2<i32>, way: vec2<i32>, r: i32, wide: i32, first: f32, size: vec2<i32>) -> f32 {
    let b = exact_at(clamp(mid + way * (r + wide), vec2<i32>(0), size));
    let c = exact_at(clamp(mid + way * (r + wide * 2), vec2<i32>(0), size));
    return abs((first + c) * 0.5 - b) / first;
}

const FINE: f32 = 0.25;
// Lontano: niente quadretti, ma i fili più sottili di un punto si accenderebbero e spegnerebbero a ogni passo. Ogni punto
// cerca dov'era nel fotogramma prima e ne tiene gran parte, purché quel colore ci sia ancora lì attorno.
struct Calm {
    // da mostrare: un po' più nitido di ciò che si ricorda, perché ricordare ammorbidisce
    shown: vec3<f32>,
    kept: vec3<f32>,
}
fn calm(uv: vec2<f32>, at: vec2<i32>, raw: vec4<f32>, away: f32) -> Calm {
    let size = vec2<i32>(textureDimensions(img));
    let now = min(raw.rgb, vec3<f32>(8.0));
    if (fin.cell.w > 0.5) { return Calm(now, now); }
    let w = fin.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let own = deep(raw.a);
    let p = fin.eye.xyz + normalize(w.xyz / w.w - fin.eye.xyz) * min(select(own, away, own > 9000.0), 800.0);
    let q = fin.clip_before * vec4<f32>(p, 1.0);
    let old = vec2<f32>(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5) * vec2<f32>(size) - 0.5;
    if (q.w <= 0.0 || any(old < vec2<f32>(0.0)) || any(old > vec2<f32>(size - 2))) { return Calm(now, now); }
    let i = vec2<i32>(floor(old));
    let f = fract(old);
    let a = sane(textureLoad(past, i, 0));
    let b = sane(textureLoad(past, i + vec2<i32>(1, 0), 0));
    let c = sane(textureLoad(past, i + vec2<i32>(0, 1), 0));
    let d = sane(textureLoad(past, i + vec2<i32>(1, 1), 0));
    if (max(max(a.w, b.w), max(c.w, d.w)) != FINE) { return Calm(now, now); }
    var low = now;
    var high = now;
    var mean = vec3<f32>(0.0);
    for (var j = 0; j < 9; j++) {
        let s = min(textureLoad(img, clamp(at + vec2<i32>(j % 3 - 1, j / 3 - 1), vec2<i32>(0), size - 1), 0).rgb, vec3<f32>(8.0));
        low = min(low, s);
        high = max(high, s);
        mean += s / 9.0;
    }
    let was = clamp(mix(mix(a.rgb, b.rgb, f.x), mix(c.rgb, d.rgb, f.x), f.y), low, high);
    let kept = mix(was, now, 0.2);
    return Calm(clamp(kept + (kept - mean) * 0.45, low, high), kept);
}

// ------------------------------------------------------------------ lo studio sulla grafica (studio.rs)
// Lavora sull'immagine finita, dove di ogni punto si sa dov'è nel mondo: costa uguale con dieci nemici o con duecento.
fn ray_of(uv: vec2<f32>) -> vec3<f32> {
    let w = fin.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    return normalize(w.xyz / w.w - fin.eye.xyz);
}
fn veiled(d: f32) -> f32 { return 33.0 * d / (d + 115.0) * (1.0 + pow(d / 1050.0, 3.0)); }
fn still(px: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))); }
// Angoli e piedi delle cose: quanto il punto sta in fondo rispetto a coppie di punti opposti. 1/distanza è dritta lungo un
// piano, quindi un muro o una strada visti di striscio non si sporcano.
fn solid(a: f32) -> f32 { return select(deep(a), 9999.0, a < -1.0); }
// Quando si guarda lontano dal punto basta l'immagine a metà, che costa molto meno da leggere a salti.
fn seen_at(uv: vec2<f32>, px: f32) -> f32 {
    if (px > 8.0) { return textureSampleLevel(half_far, smp, uv, 0.0).r; }
    return textureSampleLevel(img, smp, uv, 0.0).a;
}
fn nook(uv: vec2<f32>, d: f32) -> f32 {
    let size = vec2<f32>(textureDimensions(img));
    let one = 1.0 / d;
    var sum = 0.0;
    for (var k = 0; k < 6; k++) {
        let wide = select(0.16, 0.55, k % 2 == 1);
        let px = clamp(wide / d * size.y * 0.75, 1.5, size.y * 0.09);
        let t = f32(k) * 0.5236 + 0.26;
        let o = vec2<f32>(cos(t), sin(t)) * px / size;
        let a = solid(seen_at(uv + o, px));
        let b = solid(seen_at(uv - o, px));
        // chi sta molto più avanti è un'altra cosa, e non fa ombra qui
        let ka = 1.0 - smoothstep(wide * 1.5, wide * 3.5, abs(a - d));
        let kb = 1.0 - smoothstep(wide * 1.5, wide * 3.5, abs(b - d));
        let in_deep = ((1.0 / a + 1.0 / b) * 0.5 - one) * d * d;
        sum += clamp(in_deep / (wide * 0.42) - 0.08, 0.0, 1.0) * ka * kb;
    }
    return clamp(sum / 6.0 * 1.7, 0.0, 1.0);
}
// Fasci di luce: quanto cielo acceso c'è fra qui e il sole.
fn open_sky(uv: vec2<f32>, px: vec2<f32>) -> f32 {
    let s = fin.clip_from_world * vec4<f32>(fin.eye.xyz + fin.sun.xyz * 100.0, 1.0);
    if (s.w <= 0.0) { return 0.0; }
    let to = vec2<f32>(s.x / s.w * 0.5 + 0.5, 0.5 - s.y / s.w * 0.5);
    let off = (to - uv) * 0.92;
    var sum = 0.0;
    var much = 0.0;
    let start = still(px);
    for (var k = 0; k < 20; k++) {
        let t = (f32(k) + start) / 20.0;
        let q = uv + off * t;
        let w = 1.0 - 0.55 * t;
        much += w;
        if (any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) { sum += w * 0.35; continue; }
        // solo il cielo aperto fa luce: i monti la fermano come tutto il resto
        let a = textureSampleLevel(one, smp, q, 0.0).r;
        sum += w * step(SKY - 2.0, a) * step(a, SKY + 3.0);
    }
    return pow(sum / much, 1.6);
}
fn shafts(uv: vec2<f32>, ray: vec3<f32>) -> f32 {
    let side = max(dot(ray, fin.sun.xyz), 0.0);
    return textureSampleLevel(half_rays, smooth_, uv, 0.0).r * (0.75 * pow(side, 5.0) + 0.45 * pow(side, 24.0));
}
// Metri oltre la linea del buio: la stessa formula di `gloom.rs`.
fn gloom(p: vec2<f32>) -> f32 {
    let a = abs(p) / 768.0;
    let b = a * a * a * a;
    let r = pow(dot(b, b), 0.125) * 768.0;
    return r - 698.0 + 5.0 * sin(p.x * 0.031 + 1.0) + 5.0 * sin(p.y * 0.027 + 2.0) + 3.0 * sin((p.x - p.y) * 0.06);
}
fn studio(c0: vec3<f32>, uv: vec2<f32>, a: f32, d: f32) -> vec3<f32> {
    var c = c0;
    let ray = ray_of(uv);
    let sky = d > 700.0;
    let smoke = a < -1.0;
    let at = fin.eye.xyz + ray * d;
    let air = 1.0 - exp(-pow(veiled(d) * 0.020, 2.0));
    if (!sky) {
        if (fin.art.w > 0.0 && d < 70.0 && !smoke) {
            let dark = nook(uv, d) * (1.0 - smoothstep(40.0, 70.0, d)) * fin.art.w;
            // ciò che brucia di luce sua non ha ombre
            c *= mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.31, 0.38), dark * (1.0 - smoothstep(0.7, 1.5, lum(c))));
        }
        if (fin.air.y > 0.0) {
            // il male: attorno a un nido vivo i colori marciscono; quando muore un'onda li riaccende, più vivi di prima
            var ill = 0.0;
            var well = 0.0;
            var edge = 0.0;
            let rag = (soft(at.xz * 0.045) - 0.5) * 34.0 + (soft(at.xz * 0.21) - 0.5) * 9.0;
            for (var k = 0; k < 8; k++) {
                let n = fin.nests[k];
                if (n.z <= 0.0) { continue; }
                let r = distance(at.xz, n.xy) + rag;
                let here = 1.0 - smoothstep(n.z * 0.55, n.z, r);
                if (n.w <= 0.0) { ill = max(ill, here); continue; }
                let past = 1.0 - smoothstep(n.w - 6.0, n.w, r);
                ill = max(ill, here * (1.0 - past));
                well = max(well, past * (1.0 - smoothstep(n.z * 0.9, n.z * 1.5, r)));
                edge = max(edge, (1.0 - smoothstep(0.0, 7.0, abs(r - n.w))) * step(r, n.z * 1.5));
            }
            // chi purifica porta con sé un cerchio di colore: attorno all'angelo la terra morta riprende vita
            ill *= fin.air.y * mix(0.12, 1.0, smoothstep(1.2, 6.5, distance(at.xz, vec2<f32>(fin.gold.w, fin.haze.w))));
            well *= fin.air.y;
            let l = lum(c);
            // il rosso della carne e l'oro restano: marcisce ciò che era vivo e verde, e il resto si spegne
            let red = smoothstep(0.35, 0.75, (c.r - max(c.g, c.b)) / max(c.r, 0.001));
            // appassito, non grigio: senza tinta l'erba sembrava un difetto dell'immagine
            let rot = mix(vec3<f32>(l), c, 0.34) * vec3<f32>(1.02, 0.70, 0.45);
            c = mix(c, rot, ill * 0.92 * (1.0 - red) * (1.0 - smoothstep(0.9, 2.0, l)));
            // la terra guasta è già scura di suo: nell'ombra del sole si alza, o attorno ai nidi non si legge più chi arriva
            c *= 1.0 + 1.1 * ill * (1.0 - smoothstep(0.01, 0.40, max(c.r, max(c.g, c.b))));
            c = mix(c, max(mix(vec3<f32>(l), c, 1.28), vec3<f32>(0.0)) * vec3<f32>(1.16, 1.13, 1.02), well);
            c += fin.gold.rgb * vec3<f32>(1.0, 0.85, 0.5) * edge * 0.55 * (1.0 - air);
        }
        if (fin.air.x > 0.0) {
            // poche tinte: i verdi fanno un passo verso il freddo e scendono di chiaro, così il cielo caldo stacca dalla terra;
            // l'arancio dei tetti e il giallo dei campi scendono di un passo, e il rosso acceso resta dei nemici
            let l = lum(c);
            let green = clamp((c.g - max(c.r, c.b)) / max(c.g, 0.001) * 3.2, 0.0, 1.0);
            c = mix(c, vec3<f32>(c.r * 0.62, c.g * 0.80, max(c.b * 0.90, min(c.b * 1.5, c.g * 0.36))), green * fin.air.x);
            let warm = clamp((c.r - c.b) / max(c.r, 0.001) * 1.5 - 0.55, 0.0, 1.0) * smoothstep(0.32, 0.50, c.g / max(c.r, 0.001)) * (1.0 - green);
            c = mix(c, mix(vec3<f32>(l), c, 0.90) * vec3<f32>(0.94, 0.88, 0.80), warm * fin.air.x * (1.0 - smoothstep(0.8, 1.4, l)));
        }
        if (fin.art.x > 0.0) {
            // le nuvole passano davanti al sole: grandi chiazze d'ombra che camminano sul paesaggio
            let q = at.xz - fin.sun.xz / max(fin.sun.y, 0.2) * at.y + vec2<f32>(fin.air.w * 4.5, fin.air.w * 2.0);
            let n = soft(q / 74.0 + 7.0) * 0.62 + soft(q / 31.0 + 50.0) * 0.27 + soft(q / 11.0) * 0.11;
            let shade = smoothstep(0.0, 0.13, n - 1.0 + fin.air.z + 0.10) * fin.art.x;
            let lit = smoothstep(0.012, 0.10, lum(c));
            c *= mix(vec3<f32>(1.0), vec3<f32>(0.48, 0.55, 0.68), shade * lit * (1.0 - air));
            c *= 1.0 + 0.10 * (1.0 - shade) * lit * fin.art.x * (1.0 - air);
        }
        if (fin.art.z > 0.0) {
            // la lontananza a quinte: la foschia riempie i bassi e le cime ne escono; verso il sole è d'oro, dall'altra parte fredda
            let side = dot(ray, fin.sun.xyz) * 0.5 + 0.5;
            let l = lum(fin.haze.rgb);
            let cold = mix(vec3<f32>(l), fin.haze.rgb, 0.35) * vec3<f32>(0.86, 0.95, 1.03) * 0.80;
            let mist = mix(cold, fin.haze.rgb * mix(vec3<f32>(1.0), fin.gold.rgb * 1.25, 0.6), smoothstep(0.35, 0.98, side));
            let low = exp(-max(at.y + 1.0, 0.0) / 11.0);
            let far = 1.0 - exp(-max(d - 45.0, 0.0) / 380.0);
            // sopra il muro d'ombra al confine la foschia farebbe una fascia grigia: il muro non dice a che distanza sta
            let wall = smoothstep(-6.0, 14.0, gloom(at.xz)) * exp(-pow(min(gloom(fin.eye.xz), 0.0) / 230.0, 2.0));
            let k = clamp(far * mix(0.25, 1.0, low), 0.0, 0.34) * mix(1.0, 0.45, smoothstep(10.0, 34.0, fin.eye.y - at.y)) * mix(1.0, 0.72, smoothstep(0.75, 1.0, side)) * fin.art.z * (1.0 - wall);
            c = mix(c, mist * 0.92, k);
        }
    }
    if (fin.art.y > 0.0) {
        // guardando in giù dall'alto non c'è polvere fra l'occhio e la terra
        let glow = shafts(uv, ray) * fin.art.y * smoothstep(-0.30, -0.04, ray.y);
        c += fin.gold.rgb * vec3<f32>(1.0, 0.82, 0.55) * glow * 0.55 * select(mix(0.12, 1.0, smoothstep(4.0, 60.0, d)), 0.0, sky || smoke);
    }
    return c;
}

struct Out {
    @location(0) color: vec4<f32>,
    @location(1) keep: vec4<f32>,
}

// Il quadretto già pronto in cui cade un punto.
fn block(at: vec2<i32>, big: i32, side: i32) -> Chunk {
    if (side == big) {
        let c = textureLoad(big_color, at / big, 0);
        return Chunk(c.rgb, textureLoad(big_away, at / big, 0).r, textureLoad(big_keep, at / big, 0), c.a);
    }
    let c = textureLoad(small_color, at / side, 0);
    return Chunk(c.rgb, textureLoad(small_away, at / side, 0).r, textureLoad(small_keep, at / side, 0), c.a);
}
struct Block {
    @location(0) color: vec4<f32>,
    @location(1) keep: vec4<f32>,
    @location(2) away: vec4<f32>,
}
// Fin dove i bordi sono a quadretti grandi: le proprie mani e le armi. Su nemici, angelo e mondo il contorno a quadretti
// grandi diventa una fila di blocchi neri (Marco, 2/1).
const CLOSE: f32 = 2.2;
// Il lato di un quadretto piccolo: la metà, arrotondata in su. Lo stesso conto in `last.rs`.
fn little(big: i32) -> i32 { return max((big + 1) / 2, 1); }
// Un punto per ogni quadretto grande.
@fragment
fn big_blocks(in: FullscreenVertexOutput) -> Block {
    let k = i32(fin.cell.x);
    let at = floor(in.position.xy) * f32(k) + 0.5;
    let away = nearest(at, k);
    if (away > CLOSE) { return Block(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(away, away, 0.0, 0.0)); }
    let c = chunk(at, k);
    return Block(vec4<f32>(c.color, c.edge), c.keep, vec4<f32>(c.away, away, 0.0, 0.0));
}
// E uno per ogni quadretto piccolo, solo dove servono: da lì a 60 metri.
@fragment
fn small_blocks(in: FullscreenVertexOutput) -> Block {
    let big = i32(fin.cell.x);
    let k = little(big);
    let at = vec2<i32>(in.position.xy) * k;
    let last = vec2<i32>(textureDimensions(one)) - 1;
    var on = false;
    for (var j = 0; j < 4; j++) {
        let away = textureLoad(one, min((at + vec2<i32>(j % 2, j / 2) * (k - 1)) / big, last), 0).g;
        on = on || (away > CLOSE && away < 60.0);
    }
    if (!on) { return Block(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)); }
    let c = chunk(vec2<f32>(at) + 0.5, k);
    return Block(vec4<f32>(c.color, c.edge), c.keep, vec4<f32>(c.away, 0.0, 0.0, 0.0));
}
@fragment
fn halve(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(img));
    return vec4<f32>(textureLoad(img, min(vec2<i32>(in.position.xy) * 2, size - 1), 0).a, 0.0, 0.0, 0.0);
}
@fragment
fn rays(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(open_sky(in.uv, in.position.xy), 0.0, 0.0, 0.0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> Out {
    let size = vec2<f32>(textureDimensions(img));
    let raw = sane(textureSampleLevel(img, smp, in.uv, 0.0));
    var c = raw.rgb;
    var keep = vec4<f32>(0.0);
    var dist = deep(raw.a);
    if (fin.cell.x > 0.5) {
        // vicino i bordi sono a quadretti grossi, poi più piccoli, poi niente: una cosa lontana è fatta di pochi quadretti e si perde
        let big = i32(fin.cell.x);
        let at = vec2<i32>(in.position.xy);
        let away = textureLoad(big_away, at / big, 0).g;
        let side = select(big, little(big), away > CLOSE);
        let lost = smoothstep(30.0, 60.0, away);
        var fine = min(raw.rgb, vec3<f32>(8.0));
        if (lost < 1.0) {
            let k = block(at, big, side);
            // il quadretto si vede solo dove passa un bordo: la trama delle superfici resta fine
            c = mix(fine, k.color, k.edge);
            keep = k.keep;
            // dentro una superficie si vede il punto vero, e vale la sua distanza
            dist = select(dist, k.away, k.edge > 0.5);
        } else {
            let still = calm(in.uv, at, raw, away);
            fine = still.shown;
            keep = vec4<f32>(still.kept, FINE);
        }
        // un punto a metà fra un bordo e ciò che ha dietro segue il bordo
        if (dist > away * 1.6 && dist < 780.0) { dist = away; }
        // le tinte restano a gradini anche là, col bordo del gradino morbido invece che a scaletta
        let l = max(lum(fine), 0.0002);
        let u = log2(l) * fin.cell.y;
        let e = clamp(fwidth(u), 0.02, 0.5);
        let flat_u = floor(u) + smoothstep(0.5 - e, 0.5 + e, fract(u));
        c = mix(c, fine * exp2(flat_u / fin.cell.y) / l, lost);
    }
    if (dot(fin.art + fin.air.xyxy, vec4<f32>(1.0)) > 0.0) { c = studio(c, in.uv, raw.a, dist); }
    if (fin.wet.x > 0.0 && raw.a > 2.0 && raw.a < 80.0) {
        let m = mirror(in.uv, raw.a - 2.0);
        c = mix(c, m.rgb, m.a);
    }
    if (fin.dial.x > 0.0) {
        // il tratto si gonfia e si assottiglia come fatto a pennello
        // lontano la penna è più fine, o i dettagli diventano macchie
        let thin = clamp(9.0 / max(raw.a - 2.0, 1.0), 0.40, 1.5);
        let hand = 0.55 + 0.9 * soft(in.uv * size / 46.0);
        let px = vec2<f32>(1.0) / size * (size.y / 900.0) * fin.dial.x * hand * thin;
        var d = far(in.uv);
        if (d > 0.0) {
            // sul bordo il pixel mescola vicino e lontano: conta come vicino, o resta un filo chiaro nel tratto
            let e = vec2<f32>(1.0) / size;
            let u = vec4<f32>(far(in.uv + vec2<f32>(e.x, 0.0)), far(in.uv - vec2<f32>(e.x, 0.0)), far(in.uv + vec2<f32>(0.0, e.y)), far(in.uv - vec2<f32>(0.0, e.y)));
            let least = min(min(u.x, u.y), min(u.z, u.w));
            let most = max(max(u.x, u.y), max(u.z, u.w));
            if (least > 0.0 && most - least > 0.05 * d + 0.004 * d * d) { d = min(d, least); }
            var line = 0.0;
            // otto coppie di punti opposti su due raggi: quante vedono un salto dà un bordo morbido
            for (var k = 0; k < 8; k++) {
                let t = f32(k) * 0.3927;
                let o = vec2<f32>(cos(t), sin(t)) * select(1.0, 0.5, k % 2 == 1);
                let a = far(in.uv + o * px);
                let b = far(in.uv - o * px);
                if (a < 0.0 || b < 0.0) { continue; }
                // l'inclinazione della superficie non conta, conta il salto
                let jump = (a + b - 2.0 * d) / d;
                // il nero sta fuori dalla sagoma: i pezzi piccoli tengono il loro colore
                line += smoothstep(0.018, 0.060, abs(jump)) * select(1.0, 0.45, jump > 0.0);
            }
            line = smoothstep(0.08, 0.62, line / 8.0);
            // lontano il tratto si perde
            let near = 1.0 - smoothstep(40.0, 180.0, d);
            c = mix(c, fin.ink.rgb, line * fin.ink.a * mix(0.35, 1.0, near));
        }
    }
    // contrasto attorno al grigio medio, poi ombre e luci tinte in modo diverso
    let grey = 0.18;
    let l0 = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c *= pow(l0 / grey, fin.low.w - 1.0);
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.00001);
    c = max(mix(vec3<f32>(l), c, fin.high.w), vec3<f32>(0.0));
    c *= mix(fin.low.rgb, fin.high.rgb, smoothstep(0.02, 0.9, l));
    let q = in.uv - 0.5;
    c *= 1.0 - fin.dial.y * smoothstep(0.18, 0.62, dot(q, q) * 1.6);
    c *= 1.0 + (hash(in.uv * size) - 0.5) * fin.dial.z;
    return Out(sane(vec4<f32>(c, 1.0)), sane(keep));
}
