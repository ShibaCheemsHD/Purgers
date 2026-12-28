// Fumo, fuoco e polvere con un volume vero: il raggio li attraversa a passi e di ogni passo si sa quanta materia c'è,
// quanto è calda e quanto sole le arriva. Si disegna a metà dei punti e poi si riporta sull'immagine.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Body {
    // centro della scatola; w raggio di riferimento
    at: vec4<f32>,
    // mezzi lati della scatola; w che forma: 0 palla, 1 onda a terra, 2 colonna, 3 getto di terra
    half: vec4<f32>,
    // da dove nasce; w quanta ombra fa a terra
    root: vec4<f32>,
    // colore; w densità per metro
    tone: vec4<f32>,
    // x calore, y quanto è consumato 0..1, z quanto ha rotolato, w seme (oltre 5: brucia d'oro, è un miracolo)
    fire: vec4<f32>,
    // palla: xyz schiacciamento; onda: x larga, y alta; colonna: xz pendenza, y raggio in cima; getto: x velocità, y apertura. w età
    way: vec4<f32>,
}
struct Lamp {
    // dove; w = quanto arriva lontano
    at: vec4<f32>,
    color: vec4<f32>,
}
struct Wave {
    // centro; w raggio
    at: vec4<f32>,
    // x spessore, y forza, z 1 = aria calda che trema invece di un'onda, w luce
    how: vec4<f32>,
}
struct Smog {
    eye: vec4<f32>,
    clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    // verso il sole; w quante prese verso il sole
    sun: vec4<f32>,
    gold: vec4<f32>,
    air: vec4<f32>,
    haze: vec4<f32>,
    // x corpi, y luci, z onde, w passi per attraversare un corpo
    many: vec4<f32>,
    // x secondi
    clock: vec4<f32>,
    bodies: array<Body, 24>,
    lamps: array<Lamp, 6>,
    waves: array<Wave, 8>,
}
@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> smog: Smog;
@group(0) @binding(3) var billow: texture_3d<f32>;
@group(0) @binding(4) var tile: sampler;
@group(0) @binding(5) var half_color: texture_2d<f32>;
@group(0) @binding(6) var half_deep: texture_2d<f32>;

// Come in finish.wesl: la distanza sta nell'alfa, il tratto d'inchiostro ci somma INK.
const INK: f32 = 4096.0;
const SKY: f32 = 802.0;
fn deep(a: f32) -> f32 {
    if (a > INK) { return a - INK - 2.0; }
    if (a < -1.0) { return -a - 2.0; }
    return select(a - 2.0, 800.0, a <= 1.001 || a > SKY + 1.0);
}
fn ray_of(uv: vec2<f32>) -> vec3<f32> {
    let w = smog.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    return normalize(w.xyz / w.w - smog.eye.xyz);
}
// Quanta materia (x), quanto calda (y), quanto è addentro (z, sotto zero è fuori) in un punto. `fine` spento = solo la forma grossa, per l'ombra che si fa da sé.
fn matter(b: ptr<function, Body>, p: vec3<f32>, fine: bool) -> vec3<f32> {
    let kind = i32((*b).half.w + 0.5);
    let worn = (*b).fire.y;
    let seed = (*b).fire.w * vec3<f32>(7.1, 3.7, 5.3);
    let big = (*b).at.w;
    let age = (*b).way.w;
    if (kind == 0) {
        // la palla rotola su sé stessa come un anello di fumo: fuori scende, dentro sale
        let q0 = (p - (*b).at.xyz) / (big * (*b).way.xyz);
        let r0 = length(q0);
        if (r0 > 1.0) { return vec3<f32>(0.0, 0.0, -1.0); }
        let rho = max(length(q0.xz), 0.0001);
        let v = vec2<f32>(rho - 0.52, q0.y);
        let a = (*b).fire.z * exp(-dot(v, v) * 3.2);
        let w = vec2<f32>(v.x * cos(a) - v.y * sin(a), v.x * sin(a) + v.y * cos(a));
        let q = vec3<f32>(q0.x / rho * (0.52 + w.x), w.y, q0.z / rho * (0.52 + w.x));
        let n = textureSampleLevel(billow, tile, q * 0.46 + seed, 0.0);
        // la polvere è un gruppo di sbuffi e non un masso
        let loose = step((*b).way.y, 0.8) * 0.42;
        var body = 1.0 - r0 - (1.0 - n.r) * (mix(0.60, 0.78, worn) + loose) - worn * 0.85;
        if (body < -0.12) { return vec3<f32>(0.0, 0.0, -1.0); }
        var f = 0.5;
        if (fine) {
            f = textureSampleLevel(billow, tile, q * 1.55 + seed + vec3<f32>(0.0, -age * 0.05, 0.0), 0.0).g;
            body -= (1.0 - f) * mix(0.16, 0.34, worn) * 0.4;
        }
        let hot = (*b).fire.x;
        // il fuoco si vede nelle pieghe fra una gobba e l'altra, e per ultimo nel cuore
        let t = hot * 1.32 - 0.46 + (0.60 - n.r) * 1.05 * smoothstep(0.0, 0.5, hot) + (0.5 - f) * 0.55 + body * 0.35;
        return vec3<f32>(smoothstep(0.0, mix(0.07, 0.34, worn), body), t * step(0.02, hot), body);
    }
    let l = p - (*b).root.xyz;
    if (kind == 1) {
        // l'onda di polvere che corre raso terra: davanti ripida, dietro una coda lunga
        let rho = max(length(l.xz), 0.001);
        var x = (rho - big) / (*b).way.x;
        if (x < 0.0) { x *= 0.42; }
        let y = l.y / (*b).way.y;
        let e = 1.0 - length(vec2<f32>(x, max(y, -y * 1.5)));
        if (e <= 0.0) { return vec3<f32>(0.0, 0.0, -1.0); }
        // la trama si allarga con l'onda, e le gobbe rotolano in avanti
        let k = 1.9 / (0.6 + sqrt(big));
        let curl = vec3<f32>(l.x, l.y - (rho - big) * 0.22, l.z) * k;
        let n = textureSampleLevel(billow, tile, curl * 0.36 + seed, 0.0);
        var body = e - (1.0 - n.r) * mix(0.85, 1.05, worn) - worn * 1.35 + 0.10;
        if (fine && body > -0.12) {
            body -= (1.0 - textureSampleLevel(billow, tile, curl * 1.15 + seed, 0.0).g) * 0.24 * 0.4;
        }
        return vec3<f32>(smoothstep(0.0, 0.32, body), 0.0, body);
    }
    if (kind == 2) {
        let tall = (*b).half.y * 2.0;
        let h = l.y / tall;
        if (h < 0.0 || h > 1.0) { return vec3<f32>(0.0, 0.0, -1.0); }
        let bend = (*b).way.xz * pow(h, 1.5);
        let r = mix(big, (*b).way.y, pow(h, 0.75));
        let sway = vec2<f32>(sin(h * 5.0 - age * 0.9 + seed.x), cos(h * 4.3 - age * 0.8 + seed.y)) * r * 0.22 * h;
        let e = 1.0 - length(l.xz - bend - sway) / r;
        if (e <= 0.0) { return vec3<f32>(0.0, 0.0, -1.0); }
        // sale: la trama scorre verso l'alto, più lenta in cima
        let q = vec3<f32>(l.x - bend.x, l.y - age * (*b).fire.z, l.z - bend.y) / (0.55 * (*b).way.y + 0.45 * r);
        let n = textureSampleLevel(billow, tile, q * 0.25 + seed, 0.0);
        let ends = smoothstep(1.0, 0.55, h);
        var body = e - (1.0 - n.r) * 0.85 - worn + 0.16 - (1.0 - ends) * 0.45;
        if (fine && body > -0.12) {
            body -= (1.0 - textureSampleLevel(billow, tile, q * 0.90 + seed, 0.0).g) * 0.26 * 0.4;
        }
        let hot = (*b).fire.x;
        let t = hot * (1.35 - h * 1.7) + (0.55 - n.r) * 0.7;
        return vec3<f32>(smoothstep(0.0, 0.26, body) * mix(1.0, 0.45, h), t * step(0.02, hot), body);
    }
    // il getto di terra: ogni granello è partito dal centro con la sua velocità, e da dove sta adesso si ritrova quale.
    // Così le punte salgono, si piegano e ricadono da sole.
    let run = (1.0 - exp(-1.1 * age)) / 1.1;
    let v = (l + vec3<f32>(0.0, 4.4 * age * age, 0.0)) / max(run, 0.02);
    let fast = length(v);
    let s = fast / (*b).way.x;
    if (s > 1.0 || fast < 0.001) { return vec3<f32>(0.0, 0.0, -1.0); }
    let d = v / fast;
    let up = smoothstep((*b).way.y, (*b).way.y + 0.30, d.y);
    if (up <= 0.0) { return vec3<f32>(0.0, 0.0, -1.0); }
    let n = textureSampleLevel(billow, tile, d * 0.62 + seed, 0.0);
    // ogni verso arriva più o meno lontano: è questo che fa le punte
    let reach = 0.34 + 0.80 * smoothstep(0.25, 0.80, n.r);
    var body = (reach - s) * 1.9;
    if (body <= 0.0) { return vec3<f32>(0.0, 0.0, -1.0); }
    body = min(body, 0.75);
    if (fine) { body -= (1.0 - textureSampleLevel(billow, tile, d * 1.9 + seed + vec3<f32>(0.0, s * 0.8, 0.0), 0.0).g) * (0.45 + 0.35 * s); }
    body -= worn * 0.75;
    return vec3<f32>(smoothstep(0.0, 0.20, body) * up, 0.0, body);
}

// Entrata e uscita dalla scatola di un corpo.
fn crossing(b: ptr<function, Body>, eye: vec3<f32>, one: vec3<f32>) -> vec2<f32> {
    let m = ((*b).at.xyz - eye) * one;
    let k = abs(one) * (*b).half.xyz;
    let a = m - k;
    let c = m + k;
    return vec2<f32>(max(max(a.x, a.y), max(a.z, 0.0)), min(min(c.x, c.y), c.z));
}

struct Half {
    @location(0) color: vec4<f32>,
    // x distanza di ciò che c'è dietro, y distanza del fumo, z quanto sole prende, w quanto scotta: sotto zero è acido, sopra 4 è oro
    @location(1) deep: vec4<f32>,
}
@fragment
fn march(in: FullscreenVertexOutput) -> Half {
    // dei quattro punti veri sotto a questo si tiene il più lontano: i bordi li ritrova chi riporta tutto in grande
    let size = vec2<i32>(textureDimensions(img));
    let px = clamp(vec2<i32>(in.uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
    let wall = deep(textureLoad(img, px, 0).a);
    let eye = smog.eye.xyz;
    let ray = ray_of((vec2<f32>(px) + 0.5) / vec2<f32>(size));
    let one = 1.0 / select(ray, vec3<f32>(0.00001), abs(ray) < vec3<f32>(0.00001));

    var hits: array<vec4<f32>, 8>;
    var n = 0;
    var t = 1e9;
    for (var i = 0; i < i32(smog.many.x) && n < 8; i++) {
        var b = smog.bodies[i];
        let s = crossing(&b, eye, one);
        if (s.y > s.x && s.x < wall) {
            let kind = b.half.w;
            // la misura che conta: per l'onda la sua larghezza, per la colonna il raggio
            let thick = select(select(select(b.at.w, b.way.x, kind == 1.0), b.way.y, kind == 2.0), b.half.y, kind == 3.0);
            hits[n] = vec4<f32>(s, f32(i), thick * 2.0 / smog.many.w);
            n++;
            t = min(t, s.x);
        }
    }
    if (n == 0) { return Half(vec4<f32>(0.0), vec4<f32>(wall, wall, 0.0, 0.0)); }

    return carve(eye, ray, wall, hits, n, t);
}

// Il fumo è scolpito, da fumetto: si cerca la prima gobba e di quella si guardano la luce e il calore.
// Esce la luce del cielo sulla materia, e a parte quanto sole prende e quanto scotta: le tinte piatte le fa `join`, a punti interi.
fn carve(eye: vec3<f32>, ray: vec3<f32>, wall: f32, hits: array<vec4<f32>, 8>, n: i32, start: f32) -> Half {
    var spans = hits;
    var t = start;
    var best = -1.0;
    var here = -1;
    var last = t;
    var dot_ = 1.0 / f32(textureDimensions(img).y);
    for (var k = 0; k < 72; k++) {
        if (t >= wall) { break; }
        var next = 1e9;
        var hop = 1e9;
        for (var j = 0; j < n; j++) {
            // niente `continue` in questi giri: col disegno senza scheda video restavano fermi per sempre
            if (t < spans[j].x) {
                next = min(next, spans[j].x);
            } else if (t < spans[j].y && here < 0) {
                var b = smog.bodies[i32(spans[j].z)];
                let m = inside(&b, eye + ray * t, t, true).z;
                let wide = scale(&b);
                // quanto manca alla superficie, contato in punti dello schermo
                best = max(best, m * wide / (t * dot_ * 3.0));
                if (m > 0.0) { here = i32(spans[j].z); }
                hop = min(hop, select(clamp(-m * wide * 0.7, spans[j].w * 0.16, spans[j].w), spans[j].w * 0.6, m <= -0.9));
            }
        }
        if (here >= 0 || (hop > 1e8 && next > 1e8)) { break; }
        if (hop > 1e8) {
            t = next + 0.0001;
            last = t;
        } else {
            last = t;
            t += min(hop * (1.0 + t * 0.004), max(next - t, 0.001));
        }
    }
    if (here < 0) { return Half(vec4<f32>(0.0, 0.0, 0.0, clamp(0.5 + best, 0.0, 0.5)), vec4<f32>(wall, wall, 0.0, 0.0)); }
    var b = smog.bodies[here];
    for (var k = 0; k < 4; k++) {
        let half = (last + t) * 0.5;
        if (inside(&b, eye + ray * half, half, true).z > 0.0) { t = half; } else { last = half; }
    }
    let p = eye + ray * t;
    let wide = scale(&b);
    // la faccia della gobba, senza le grinze
    let e = wide * 0.07;
    let o = matter(&b, p, false).z;
    let up = vec3<f32>(matter(&b, p + vec3<f32>(e, 0.0, 0.0), false).z, matter(&b, p + vec3<f32>(0.0, e, 0.0), false).z, matter(&b, p + vec3<f32>(0.0, 0.0, e), false).z) - o;
    let face = normalize(clamp(-up, vec3<f32>(-0.3), vec3<f32>(0.3)) + vec3<f32>(0.00001));
    var sun = dot(face, smog.sun.xyz) * 0.5 + 0.5;
    // la gobba davanti fa ombra a quella dietro
    if (smog.sun.w > 0.5) { sun *= 1.0 - 0.60 * smoothstep(0.0, 0.16, matter(&b, p + smog.sun.xyz * wide * 0.42, false).z); }
    var l = smog.air.rgb * (0.62 + 0.38 * face.y);
    for (var i = 0; i < i32(smog.many.y); i++) {
        let away = smog.lamps[i].at.xyz - p;
        let q = dot(away, away);
        let toward = dot(away / sqrt(q + 0.01), face) * 0.5 + 0.5;
        l += smog.lamps[i].color.rgb / (1.2 + q) * smoothstep(1.0, 0.4, sqrt(q) / smog.lamps[i].at.w) * step(0.45, toward) * 0.7;
    }
    let toxic = step(b.tone.r * 1.7, b.tone.g);
    let hot = matter(&b, p + ray * wide * 0.06, false).y - 0.06 + (dot(face, -ray) - 0.55) * 0.45 * step(0.05, b.fire.x);
    // la polvere resta trasparente e senza tratto: piena sembrava un mucchio di sassi. Oltre uno, l'alfa dice quanto è rada
    let dusty = b.half.w == 1.0 || b.half.w == 2.0 || (b.half.w == 0.0 && b.way.y < 0.8);
    let thin = select(0.0, 0.36 + 0.56 * b.fire.y, dusty);
    return Half(vec4<f32>(b.tone.rgb * l, 1.0 + thin), vec4<f32>(wall, t, sun, select(clamp(hot, 0.0, 1.2) * mix(1.0, -1.0, toxic), 4.5 + clamp(hot, 0.0, 1.2), b.fire.w > 5.0)));
}
// Quanti metri vale un'unità di "quanto si è addentro".
fn scale(b: ptr<function, Body>) -> f32 {
    let kind = (*b).half.w;
    if (kind == 0.0) { return (*b).at.w; }
    if (kind == 1.0) { return min((*b).way.x, (*b).way.y); }
    if (kind == 2.0) { return mix((*b).at.w, (*b).way.y, 0.5); }
    return (*b).at.w * 0.5;
}
// Come `matter`, ma il fumo si apre davanti agli occhi e la polvere rada è fatta di gobbe più piccole.
fn inside(b: ptr<function, Body>, p: vec3<f32>, t: f32, fine: bool) -> vec3<f32> {
    var m = matter(b, p, fine);
    if (m.z > -0.9) { m.z -= (1.0 - smoothstep(1.2, 5.0, t)) * 0.9 + (1.0 - min((*b).tone.w * (*b).half.y * 0.2, 1.0)) * 0.10; }
    return m;
}

// Le tinte piatte. `step_` ammorbidisce di un niente il salto, che la scala non si veda.
fn band(x: f32, at: f32) -> f32 { return smoothstep(at - 0.018, at + 0.018, x); }
fn flat_fire(t: f32, gold: bool) -> vec4<f32> {
    if (gold) {
        var c = vec3<f32>(1.1, 0.26, 0.03);
        c = mix(c, vec3<f32>(2.3, 0.85, 0.07), band(t, 0.32));
        c = mix(c, vec3<f32>(3.8, 2.2, 0.35), band(t, 0.56));
        c = mix(c, vec3<f32>(6.5, 5.4, 2.6), band(t, 0.84));
        return vec4<f32>(c, band(t, 0.16));
    }
    var c = vec3<f32>(0.60, 0.085, 0.014);
    c = mix(c, vec3<f32>(1.9, 0.33, 0.02), band(t, 0.28));
    c = mix(c, vec3<f32>(3.2, 1.25, 0.06), band(t, 0.52));
    c = mix(c, vec3<f32>(6.0, 4.4, 1.5), band(t, 0.84));
    return vec4<f32>(c, band(t, 0.16));
}
fn cut_out(uv: vec2<f32>, wall: f32) -> Whole {
    let small = vec2<i32>(textureDimensions(half_color));
    let at = uv * vec2<f32>(small) - 0.5;
    let base = vec2<i32>(round(at));
    var c = vec3<f32>(0.0);
    // distanza, sole, calore; l'acido e l'oro si contano a parte, o fra una nuvola d'oro e una no spuntava un filo bianco
    var deep_ = vec3<f32>(0.0);
    var kin = vec2<f32>(0.0);
    var cover = 0.0;
    var sum = 0.0;
    var full = 0.0;
    var thin = 0.0;
    for (var j = 0; j < 9; j++) {
        let q = clamp(base + vec2<i32>(j % 3 - 1, j / 3 - 1), vec2<i32>(0), small - 1);
        let o = (vec2<f32>(q) - at) / 1.6;
        let d = textureLoad(half_deep, q, 0);
        let v = textureLoad(half_color, q, 0);
        let apart = abs(d.x - wall) / (0.04 * wall + 0.10);
        let front = step(d.y + 0.2, min(d.x, wall));
        let w = max(1.0 - dot(o, o), 0.02) * max(1.0 / (1.0 + apart * apart * 4.0), front * 0.8) + 0.00001;
        let k = w * step(0.75, v.a);
        cover += min(v.a, 1.0) * w;
        thin += max(v.a - 1.0, 0.0) * k;
        sum += w;
        c += v.rgb * k;
        let own = vec2<f32>(step(d.w, -0.0001), step(2.0, d.w));
        deep_ += vec3<f32>(d.yz, select(abs(d.w), max(d.w - 4.5, 0.0), own.y > 0.5)) * k;
        kin += own * k;
        full += k;
    }
    cover /= sum;
    if (full <= 0.0) { return Whole(vec4<f32>(0.0), vec4<f32>(wall + 2.0, 0.0, 0.0, 0.0)); }
    c /= full;
    deep_ /= full;
    thin /= full;
    let away = min(deep_.x, wall);
    let sun = deep_.y;
    let toxic = kin.x > 0.5 * full;
    let gold = kin.y > 0.5 * full;
    let hot = deep_.z;
    var a = smoothstep(0.56, 0.68, cover);
    // l'ombra non è mai nera, e la luce piena è solo una falce: se no sembrano macchie su un lenzuolo
    var lit = 0.13 + 0.25 * band(sun, 0.34) + 0.52 * band(sun, 0.72);
    if (gold) { lit = 0.16 + 0.34 * band(sun, 0.40) + 0.50 * band(sun, 0.70); }
    lit *= 1.0 - 0.35 * step(0.18, thin);
    let sky = max(smog.air.rgb, vec3<f32>(0.02));
    c *= vec3<f32>(0.85, 0.80, 1.0) * mix(1.0, 0.7, lit) + smog.gold.rgb / sky * lit;
    var f = flat_fire(hot, gold);
    if (toxic) { f = vec4<f32>(f.grb * vec3<f32>(1.0, 1.0, 0.8), f.a); }
    c = mix(c, f.rgb, f.a);
    let fog = (1.0 - exp(-max(away - 25.0, 0.0) / 260.0)) * 0.8;
    c = mix(c, smog.haze.rgb, fog);
    a *= 1.0 - thin;
    return Whole(vec4<f32>(c * a, a), vec4<f32>(away + 2.0, select(a * (1.0 - 2.0 * step(0.18, thin)), a + 2.0, gold && thin < 0.18 && a > 0.0), 0.0, 0.0));
}
// Quanto copre, senza la polvere (sotto zero) e tolto il segno dell'oro (più due).
fn firm(y: f32) -> f32 { return max(select(y, y - 2.0, y > 1.5), 0.0); }
// Il tratto: dove il fumo finisce e dove una gobba ne copre un'altra. Più grosso dal lato in ombra, come sul resto.
fn inked(at: vec2<i32>, c: vec4<f32>) -> vec4<f32> {
    let me = textureLoad(half_deep, at, 0);
    let mine = firm(me.y);
    if (mine < 0.5) { return c; }
    let size = vec2<i32>(textureDimensions(half_deep));
    let tall = f32(size.y);
    var line = 0.0;
    let far = me.x - 2.0;
    let r = clamp(tall * 0.0026 * (22.0 / (far + 10.0) + 0.35), 0.9, tall * 0.0042);
    let to = smog.clip_from_world * vec4<f32>(smog.sun.xyz, 0.0);
    let tilt = vec2<f32>(to.x, -to.y) / max(length(to.xy), 0.001);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 0.5236;
        let d = vec2<f32>(cos(a), sin(a));
        let o = d * r * (1.0 - 0.55 * dot(d, tilt));
        let q = textureLoad(half_deep, clamp(at + vec2<i32>(round(o)), vec2<i32>(0), size - 1), 0);
        line = max(line, 1.0 - firm(q.y));
        // davanti a me c'è un'altra gobba
        line = max(line, 0.85 * smoothstep(0.035, 0.055, (me.x - q.x) / (far + 3.0)) * step(0.5, firm(q.y)));
    }
    // l'inchiostro prende la tinta di ciò che contorna: attorno alla polvere chiara il nero la faceva sembrare sasso
    let much = dot(c.rgb, vec3<f32>(0.33));
    var ink = mix(c.rgb * 0.30, vec3<f32>(0.010, 0.007, 0.012), smoothstep(0.9, 1.6, max(c.r, much)));
    // l'oro dei miracoli ha un tratto bruno, più leggero
    if (me.y > 1.5) { ink = mix(c.rgb * 0.45, vec3<f32>(0.16, 0.055, 0.008), smoothstep(0.9, 1.6, max(c.r, much))); }
    return vec4<f32>(mix(c.rgb, ink * mine, line), c.a);
}

// Quanto le nuvole di fumo tolgono il sole a un punto della scena.
fn shaded(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    for (var i = 0; i < i32(smog.many.x); i++) {
        let b = smog.bodies[i];
        if (b.root.w <= 0.0) { continue; }
        let l = b.at.xyz - p;
        let along = dot(l, smog.sun.xyz);
        if (along < -b.at.w) { continue; }
        let off = l - smog.sun.xyz * max(along, 0.0);
        let r = off / (b.half.xyz * 0.80);
        sum += b.root.w * exp(-dot(r, r) * 2.0);
    }
    return exp(-sum);
}
struct Whole {
    @location(0) color: vec4<f32>,
    // x distanza del fumo più due, y quanto copre (vedi `firm`)
    @location(1) deep: vec4<f32>,
}
// Da metà punti a tutti: si mescolano i nove vicini, ma solo quelli che hanno dietro la stessa cosa.
@fragment
fn join(in: FullscreenVertexOutput) -> Whole {
    let wall = deep(textureLoad(img, vec2<i32>(in.position.xy), 0).a);
    var shade = 1.0;
    if (wall < 200.0 && smog.gold.w > 0.0) {
        shade = mix(1.0, shaded(smog.eye.xyz + ray_of(in.uv) * wall), smog.gold.w);
    }
    let o = cut_out(in.uv, wall);
    return Whole(vec4<f32>(o.color.rgb, 1.0 - (1.0 - o.color.a) * shade), o.deep);
}

// Le due stesure sull'immagine vera: prima il colore, poi la distanza dove il fumo copre davvero.
@fragment
fn lay(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let c = textureLoad(half_color, vec2<i32>(in.position.xy), 0);
    return inked(vec2<i32>(in.position.xy), c);
}
@fragment
fn mark(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let d = textureLoad(half_deep, vec2<i32>(in.position.xy), 0);
    if (d.y < 0.70) { discard; }
    // Negativa: così finish.wesl sa che è fumo e non ci cerca angoli in ombra né contorni a quadretti
    return vec4<f32>(0.0, 0.0, 0.0, -d.x);
}

// L'aria che si piega: l'onda d'urto è una lente che si allarga, sopra il fuoco l'aria trema.
@fragment
fn bend(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let raw = textureSampleLevel(img, smp, in.uv, 0.0);
    let wall = deep(raw.a);
    let ray = ray_of(in.uv);
    var push = vec2<f32>(0.0);
    var white = 0.0;
    for (var i = 0; i < i32(smog.many.z); i++) {
        let w = smog.waves[i];
        let l = w.at.xyz - smog.eye.xyz;
        let along = dot(l, ray);
        if (along <= 0.2) { continue; }
        let off = l - ray * along;
        let r = length(off);
        let c = smog.clip_from_world * vec4<f32>(w.at.xyz, 1.0);
        if (c.w <= 0.1) { continue; }
        let mid = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
        if (w.how.z > 0.5) {
            // aria calda
            let k = smoothstep(1.0, 0.2, r / w.at.w) * smoothstep(-0.5, 0.5, wall - along);
            if (k <= 0.0) { continue; }
            let p = smog.eye.xyz + ray * along;
            let n = textureSampleLevel(billow, tile, p * 0.16 - vec3<f32>(0.0, smog.clock.x * 0.55, 0.0), 0.0);
            push += (n.bg - 0.5) * k * w.how.y / (1.0 + along * 0.10);
            continue;
        }
        // il guscio visto di taglio è più spesso sul bordo
        let x = (r - w.at.w) / w.how.x;
        if (abs(x) > 1.0) { continue; }
        let front = along - sqrt(max(w.at.w * w.at.w - r * r, 0.0));
        if (front > wall) { continue; }
        let k = (1.0 - x * x) * (1.0 - x * x);
        let out = in.uv - mid;
        push -= normalize(out + vec2<f32>(0.00001)) * k * x * w.how.y;
        push -= normalize(out + vec2<f32>(0.00001)) * k * w.how.y * 0.7;
        white += k * w.how.w;
    }
    if (dot(push, push) < 1e-9 && white <= 0.0) { return raw; }
    let uv = clamp(in.uv + push, vec2<f32>(0.001), vec2<f32>(0.999));
    let there = textureSampleLevel(img, smp, uv, 0.0);
    return vec4<f32>(there.rgb * (1.0 + white) + smog.air.rgb * white * 0.10, there.a);
}
