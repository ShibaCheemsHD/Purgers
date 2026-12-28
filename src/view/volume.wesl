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
    // x calore, y quanto è consumato 0..1, z quanto ha rotolato, w seme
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
fn still(px: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))); }

// Il fuoco secondo quanto scotta: rosso cupo, arancio, giallo, quasi bianco.
fn blaze(t: f32) -> vec3<f32> {
    var c = vec3<f32>(0.55, 0.030, 0.004) * smoothstep(0.02, 0.30, t);
    c = mix(c, vec3<f32>(3.4, 0.62, 0.045), smoothstep(0.22, 0.55, t));
    c = mix(c, vec3<f32>(7.5, 2.9, 0.42), smoothstep(0.50, 0.80, t));
    return mix(c, vec3<f32>(13.0, 9.0, 4.2), smoothstep(0.78, 1.0, t));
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
        var body = 1.0 - r0 - (1.0 - n.r) * mix(0.60, 0.78, worn) - worn * 0.34;
        if (body < -0.12) { return vec3<f32>(0.0, 0.0, -1.0); }
        var f = 0.5;
        if (fine) {
            f = textureSampleLevel(billow, tile, q * 1.55 + seed + vec3<f32>(0.0, -age * 0.05, 0.0), 0.0).g;
            body -= (1.0 - f) * mix(0.16, 0.34, worn);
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
        var body = e - (1.0 - n.r) * mix(0.85, 1.05, worn) - worn * 0.40 + 0.10;
        if (fine && body > -0.12) {
            body -= (1.0 - textureSampleLevel(billow, tile, curl * 1.15 + seed, 0.0).g) * 0.24;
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
        var body = e - (1.0 - n.r) * 0.85 - worn * mix(0.75, 0.35, h) + 0.16 - (1.0 - ends) * 0.45;
        if (fine && body > -0.12) {
            body -= (1.0 - textureSampleLevel(billow, tile, q * 0.90 + seed, 0.0).g) * 0.26;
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
    // x distanza di ciò che c'è dietro, y distanza del fumo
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
        if (s.y <= s.x || s.x >= wall) { continue; }
        let kind = b.half.w;
        // la misura che conta: per l'onda la sua larghezza, per la colonna il raggio
        let thick = select(select(select(b.at.w, b.way.x, kind == 1.0), b.way.y, kind == 2.0), b.half.y, kind == 3.0);
        hits[n] = vec4<f32>(s, f32(i), thick * 2.0 / smog.many.w);
        n++;
        t = min(t, s.x);
    }
    if (n == 0) { return Half(vec4<f32>(0.0), vec4<f32>(wall, wall, 0.0, 0.0)); }

    let roll = still(in.position.xy);
    let toward = max(dot(ray, smog.sun.xyz), 0.0);
    let phase = 0.72 + 0.9 * pow(toward, 6.0);
    var light = vec3<f32>(0.0);
    var clear = 1.0;
    var mid = 0.0;
    var much = 0.0;
    var fresh = true;
    for (var k = 0; k < 110; k++) {
        if (t >= wall || clear < 0.02) { break; }
        var next = 1e9;
        var hop = 1e9;
        for (var j = 0; j < n; j++) {
            if (t < hits[j].x) { next = min(next, hits[j].x); }
            else if (t < hits[j].y) { hop = min(hop, hits[j].w); }
        }
        if (hop > 1e8) {
            if (next > 1e8) { break; }
            t = next + 0.0001;
            fresh = true;
            continue;
        }
        // da lontano bastano passi più lunghi
        hop *= 1.0 + t * 0.006;
        if (fresh) { t += hop * roll; fresh = false; }
        let p = eye + ray * t;
        var thick = 0.0;
        var shine = vec3<f32>(0.0);
        // il fumo si apre davanti agli occhi, e si posa sulle cose senza tagliarsi di netto
        let near = smoothstep(0.6, 3.2, t);
        for (var j = 0; j < n; j++) {
            if (t < hits[j].x || t >= hits[j].y) { continue; }
            var b = smog.bodies[i32(hits[j].z)];
            let m = matter(&b, p, true);
            if (m.x <= 0.002) { continue; }
            let ground = smoothstep(0.0, 0.22 * min(b.at.w, 2.0), wall - t);
            let d = m.x * b.tone.w * near * ground;
            // quanto sole passa: si guarda quanto si è addentro un po' più in là verso il sole, così ogni gobba ha il suo lato
            var dark = max(m.z, 0.0) * 1.2;
            let far = select(b.at.w, min(b.way.x, b.way.y * 1.5), b.half.w == 1.0);
            if (smog.sun.w > 0.5) { dark += max(matter(&b, p + smog.sun.xyz * far * 0.16, false).z + 0.04, 0.0) * 5.5; }
            if (smog.sun.w > 1.5) { dark += max(matter(&b, p + smog.sun.xyz * far * 0.50, false).z + 0.02, 0.0) * 3.0; }
            if (smog.sun.w < 0.5) { dark += 0.9 - dot(normalize(p - b.at.xyz), smog.sun.xyz) * 1.1; }
            let sun = exp(-dark) * 0.80 + 0.20 * exp(-dark * 0.25);
            let high = clamp((p.y - b.at.y) / b.half.y * 0.5 + 0.5, 0.0, 1.0);
            var l = smog.gold.rgb * sun * phase + smog.air.rgb * mix(0.45, 1.0, high) * (0.35 + 0.65 * exp(-max(m.z, 0.0) * 5.0));
            for (var i = 0; i < i32(smog.many.y); i++) {
                let o = smog.lamps[i].at.xyz - p;
                let q = dot(o, o);
                l += smog.lamps[i].color.rgb / (1.2 + q) * smoothstep(1.0, 0.4, sqrt(q) / smog.lamps[i].at.w);
            }
            // il fuoco rischiara da dentro il suo fumo
            // e se la materia è verde, come l'acido della Colata, brucia verde
            let toxic = step(b.tone.r * 1.7, b.tone.g);
            l += mix(vec3<f32>(5.5, 1.5, 0.22), vec3<f32>(1.3, 5.0, 0.20), toxic) * b.fire.x * b.fire.x * (1.0 - 0.6 * m.x);
            let flame = smoothstep(0.02, 0.45, m.y);
            shine += (b.tone.rgb * l * (1.0 - flame) + mix(blaze(m.y), blaze(m.y).grb * vec3<f32>(1.0, 1.0, 0.8), toxic)) * d;
            thick += d;
        }
        if (thick > 0.0) {
            let keep = exp(-thick * hop);
            let k = clear * (1.0 - keep);
            light += shine / thick * k;
            mid += t * k;
            much += k;
            clear *= keep;
        }
        t += hop;
    }
    let a = 1.0 - clear;
    if (much <= 0.0) { return Half(vec4<f32>(0.0), vec4<f32>(wall, wall, 0.0, 0.0)); }
    // l'aria in mezzo
    let away = mid / much;
    let fog = (1.0 - exp(-max(away - 25.0, 0.0) / 260.0)) * 0.8;
    light = mix(light, smog.haze.rgb * a, fog);
    return Half(vec4<f32>(light, a), vec4<f32>(wall, away, 0.0, 0.0));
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
    // x distanza del fumo più due, y quanto copre
    @location(1) deep: vec4<f32>,
}
// Da metà punti a tutti: si mescolano i nove vicini, ma solo quelli che hanno dietro la stessa cosa.
@fragment
fn join(in: FullscreenVertexOutput) -> Whole {
    let wall = deep(textureLoad(img, vec2<i32>(in.position.xy), 0).a);
    let small = vec2<i32>(textureDimensions(half_color));
    let at = in.uv * vec2<f32>(small) - 0.5;
    let base = vec2<i32>(round(at));
    var c = vec4<f32>(0.0);
    var away = 0.0;
    var sum = 0.0;
    for (var j = 0; j < 9; j++) {
        let q = clamp(base + vec2<i32>(j % 3 - 1, j / 3 - 1), vec2<i32>(0), small - 1);
        let o = (vec2<f32>(q) - at) / 1.6;
        let d = textureLoad(half_deep, q, 0);
        let apart = abs(d.x - wall) / (0.04 * wall + 0.10);
        // se il fumo sta tutto davanti a entrambi, ciò che c'è dietro non conta
        let front = step(d.y + 0.5, min(d.x, wall));
        let w = max(1.0 - dot(o, o), 0.02) * max(1.0 / (1.0 + apart * apart * 4.0), front * 0.8) + 0.00001;
        c += textureLoad(half_color, q, 0) * w;
        away += d.y * w;
        sum += w;
    }
    c /= sum;
    away = min(away / sum, wall);
    var shade = 1.0;
    if (wall < 200.0 && smog.gold.w > 0.0) {
        shade = mix(1.0, shaded(smog.eye.xyz + ray_of(in.uv) * wall), smog.gold.w);
    }
    return Whole(vec4<f32>(c.rgb, 1.0 - (1.0 - c.a) * shade), vec4<f32>(away + 2.0, c.a, 0.0, 0.0));
}

// Le due stesure sull'immagine vera: prima il colore, poi la distanza dove il fumo copre davvero.
@fragment
fn lay(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return textureLoad(half_color, vec2<i32>(in.position.xy), 0);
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
