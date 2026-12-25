// Superfici realistiche: tre materiali al massimo per punto, con trame proiettate dai tre lati
// nello spazio del pezzo, così restano ferme mentre il pezzo si muove.
import bevy_pbr::render::{
    mesh_view_bindings::view,
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Row {
    color: vec4<f32>,
    dirt: vec4<f32>,
    glow: vec4<f32>,
    detail: vec4<f32>,
}
struct Mood {
    // x stile, y quanto conta la trama, z durezza del passaggio luce-ombra, w soglia
    dial: vec4<f32>,
    // colore per cui si moltiplica dove è in ombra; w quanta tinta piena si aggiunge
    shade: vec4<f32>,
    // lo stesso dove è in luce; w quanto resta della luce vera
    lit: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> table: array<Row, 37>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grain: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grain_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> mood: Mood;

const STONE: u32 = 9u;
const GROUND: u32 = 20u;
const WOOD_X: u32 = 25u;
const WOOD_Z: u32 = 26u;
const EMBER: u32 = 30u;
const MUSCLE_Z: u32 = 33u;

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

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Tratto fatto a mano: spessore e forza cambiano lungo la linea.
fn stroke(d: f32, w: f32, p: vec2<f32>) -> f32 {
    let hand = 0.55 + 0.8 * noise(p * 1.7);
    let soft = max(fwidth(d), w * 0.35);
    return (1.0 - smoothstep(w * hand - soft * 0.5, w * hand + soft * 0.5, abs(d))) * smoothstep(0.15, 0.45, noise(p * 0.6 + 40.0));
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

// Smussa in piani netti, come intagliato: quante facce lo dice k.
fn facet(n: vec3<f32>, k: f32) -> vec3<f32> { return normalize(round(n * k)); }
fn vivid(c: vec3<f32>, k: f32) -> vec3<f32> { return max(mix(vec3<f32>(lum(c)), c, k), vec3<f32>(0.0)); }
// Ciò che la lacca riflette: orizzonte acceso, taglio nero, pannelli di luce in alto.
fn studio(r: vec3<f32>) -> vec3<f32> {
    let e = r.y;
    var c = mix(vec3<f32>(2.0, 1.15, 0.30), vec3<f32>(0.42, 0.16, 0.030), smoothstep(0.03, 0.30, e));
    c = mix(c, vec3<f32>(0.012, 0.008, 0.010), smoothstep(0.30, 0.34, e));
    let a = atan2(r.z, r.x) / 6.2831853 * 5.0;
    let pane = smoothstep(0.10, 0.12, fract(a)) * (1.0 - smoothstep(0.60, 0.62, fract(a))) * smoothstep(0.46, 0.48, e) * (1.0 - smoothstep(0.80, 0.82, e));
    c += vec3<f32>(3.4, 3.3, 3.0) * pane;
    let low = mix(vec3<f32>(0.10, 0.045, 0.02), vec3<f32>(0.006, 0.005, 0.008), smoothstep(0.0, -0.5, e));
    return mix(low, c, smoothstep(-0.015, 0.0, e));
}

struct Tex {
    // spinta della normale, nello spazio del pezzo
    push: vec3<f32>,
    height: f32,
    tint: f32,
}

// Una trama vista dai tre lati, pesati su dove guarda la superficie.
fn sample(p: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, w: vec3<f32>, layer: i32) -> Tex {
    var t: Tex;
    if (w.x > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.zy, layer, dx.zy, dy.zy);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(0.0, d.y, d.x) * w.x;
        t.height += s.z * w.x;
        t.tint += s.w * w.x;
    }
    if (w.y > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.xz, layer, dx.xz, dy.xz);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(d.x, 0.0, d.y) * w.y;
        t.height += s.z * w.y;
        t.tint += s.w * w.y;
    }
    if (w.z > 0.02) {
        let s = textureSampleGrad(grain, grain_sampler, p.xy, layer, dx.xy, dy.xy);
        let d = s.xy * 2.0 - 1.0;
        t.push += vec3<f32>(d.x, d.y, 0.0) * w.z;
        t.height += s.z * w.z;
        t.tint += s.w * w.z;
    }
    return t;
}

// Mattoni: 80 x 40 cm, a file sfalsate, con bordi storti. Restituisce la profondità del giunto e il numero del mattone.
fn brick(p: vec2<f32>) -> vec3<f32> {
    let q = p + (vec2<f32>(noise(p * 5.0), noise(p * 5.0 + 40.0)) - 0.5) * 0.035;
    let row = floor(q.y / 0.4);
    let x = q.x / 0.8 + 0.5 * (row - 2.0 * floor(row * 0.5));
    let col = floor(x);
    let e = min(min(x - col, col + 1.0 - x) * 0.8, min(q.y / 0.4 - row, row + 1.0 - q.y / 0.4) * 0.4);
    return vec3<f32>(smoothstep(0.006, 0.040, e), col, row);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);

    // dallo spazio del mondo a quello del pezzo
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let scale2 = dot(m[0].xyz, m[0].xyz);
    let back = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    var p = back * (in.world_position.xyz - m[3].xyz) / scale2;
    let n = normalize(back * normalize(in.world_normal));
    let look = i32(mood.dial.x + 0.5);
    let dx = dpdx(p);
    let dy = dpdy(p);
    let fluid = p;
    if (look == 7) {
        // un pixel di trama ogni 4 cm, attaccato all'oggetto
        p = (floor((p - n * 0.006 + 0.0137) * 25.0) + 0.5) / 25.0;
        pbr.world_position = m * vec4<f32>(p + n * dot(fluid - p, n), 1.0);
    }
    var w = pow(abs(n), vec3<f32>(5.0));
    w /= w.x + w.y + w.z;

    let ids = vec3<u32>(round(in.color.rgb));
    var share = vec3<f32>(1.0 - in.uv.x - in.uv.y, in.uv.x, in.uv.y);
    let occl = in.color.a;

    // da vicino si aggiunge una grana più fine; le rotture hanno in più la loro
    let near = 1.0 - smoothstep(7.0, 16.0, distance(in.world_position.xyz, view.world_position));
    let torn = in.uv_b.x;
    var crack: Tex;
    if (torn > 0.02) { crack = sample(p * 2.1 + 0.37, dx * 2.1, dy * 2.1, w, 2); }

    var tex: array<Tex, 3>;
    for (var k = 0; k < 3; k++) {
        if (share[k] < 0.01) { share[k] = 0.0; continue; }
        let d = table[ids[k]].detail;
        // la vena del legno segue il verso della trave
        if (ids[k] == WOOD_X) {
            tex[k] = sample(p.yxz * d.y, dx.yxz * d.y, dy.yxz * d.y, w.yxz, i32(d.x));
            tex[k].push = tex[k].push.yxz;
        } else if (ids[k] == WOOD_Z || ids[k] == MUSCLE_Z) {
            tex[k] = sample(p.xzy * d.y, dx.xzy * d.y, dy.xzy * d.y, w.xzy, i32(d.x));
            tex[k].push = tex[k].push.xzy;
        } else {
            tex[k] = sample(p * d.y, dx * d.y, dy * d.y, w, i32(d.x));
        }
        if (near > 0.01 && look < 5 && ids[k] != GROUND && d.x != 8.0) {
            let f = d.y * 3.3;
            let fine = sample(p.zxy * f, dx.zxy * f, dy.zxy * f, w.zxy, i32(d.x));
            tex[k].push += fine.push.yzx * 0.55 * near;
            tex[k].height += (fine.height - 0.5) * 0.45 * near;
            tex[k].tint += (fine.tint - 0.5) * 0.30 * near;
        }
        // il confine tra due materiali segue il rilievo invece della griglia
        share[k] = share[k] + (tex[k].height - 0.5) * 0.55 * smoothstep(0.0, 0.3, share[k]);
    }
    let top = max(share.x, max(share.y, share.z)) - 0.13;
    share = max(share - top, vec3<f32>(0.0));
    share /= share.x + share.y + share.z;

    var color = vec3<f32>(0.0);
    var glow = vec3<f32>(0.0);
    var push = vec3<f32>(0.0);
    var rough = 0.0;
    var metal = 0.0;
    var cavity = 0.0;
    var swell = 0.0;
    for (var k = 0; k < 3; k++) {
        if (share[k] <= 0.0) { continue; }
        let r = table[ids[k]];
        var t = tex[k];
        var c = r.color.rgb * mix(1.0, 0.62 + 0.76 * t.tint, mood.dial.y);
        var ro = r.color.a + (0.5 - t.height) * 0.25;
        var me = r.dirt.a;
        var pit = 1.0;

        if (ids[k] == STONE) {
            let b = brick(p.xy);
            let e = 0.006;
            let slope = vec2<f32>(brick(p.xy + vec2<f32>(e, 0.0)).x, brick(p.xy + vec2<f32>(0.0, e)).x) - b.x;
            t.push -= vec3<f32>(slope / e * 0.018, 0.0);
            // ogni blocco ha la sua tinta e la sua inclinazione
            let id = b.yz;
            c *= mix(vec3<f32>(0.72, 0.74, 0.78), vec3<f32>(1.18, 1.10, 0.96), hash(id + 3.0));
            t.push += (vec3<f32>(hash(id + 11.0), hash(id + 17.0), hash(id + 23.0)) - 0.5) * 0.12;
            c = mix(r.dirt.rgb * 1.6, c, b.x);
            pit = mix(0.55, 1.0, b.x);
            // colature e muschio secco
            let stain = smoothstep(0.50, 0.75, noise(vec2<f32>(p.x * 2.2 + p.z * 3.0, p.y * 0.7)));
            c = mix(c, c * vec3<f32>(0.62, 0.56, 0.44), stain * 0.7);
        }
        if (ids[k] == GROUND) {
            // macchie larghe e dune basse, per non vedere la ripetizione
            let big = noise(p.xz * 0.13) * 0.6 + noise(p.xz * 0.47 + 9.0) * 0.4;
            let far = sample(p * 0.07, dx * 0.07, dy * 0.07, w, 2);
            c *= mix(vec3<f32>(0.62, 0.60, 0.60), vec3<f32>(1.22, 1.14, 1.02), big) * (0.75 + 0.5 * far.tint);
            t.push = t.push * 0.75 + far.push * 0.8;
            let world = in.world_position.xyz;
            if (mood.dial.x == 1.0 || mood.dial.x == 4.0) {
                // pezze di terra dipinta; dove mancano restano intonaco e disegno
                let q = world.xz;
                let day = cells((q + (vec2<f32>(noise(q * 0.5), noise(q * 0.5 + 30.0)) - 0.5) * 2.2) * 0.105);
                let gone = day.y + 0.16 * (noise(q * 0.9) - 0.5) + 0.05 * (noise(q * 5.0) - 0.5);
                let laid = smoothstep(0.30, 0.325, gone);
                // giuntura tra le pezze: solco più scuro
                c *= mix(0.55, 1.0, smoothstep(0.004, 0.016, day.x));
                let bare = vec3<f32>(0.46, 0.38, 0.28) * (0.70 + 0.45 * t.tint) * (0.85 + 0.3 * noise(q * 2.3));
                let o = q + vec2<f32>(3.0, 4.0);
                let ring = length(o);
                var line = max(stroke(ring - 9.0, 0.035, q), max(stroke(ring - 9.45, 0.018, q + 5.0), stroke(ring - 19.0, 0.045, q + 9.0)));
                line = max(line, max(stroke(o.x, 0.028, q + 3.0), stroke(o.y, 0.028, q + 13.0)));
                line = max(line, max(stroke((o.x + o.y) * 0.7071, 0.020, q + 23.0), stroke((o.x - o.y) * 0.7071, 0.020, q + 33.0)));
                let grid = (fract((o + 0.5) * 0.5) - 0.5) * 2.0;
                line = max(line, 0.55 * max(stroke(grid.x, 0.012, q + 7.0), stroke(grid.y, 0.012, q + 17.0)));
                // ogni pezza ha la sua terra: ocra, bruciata, verde
                c *= mix(vec3<f32>(1.08, 0.88, 0.74), vec3<f32>(0.72, 0.86, 0.80), smoothstep(0.35, 0.95, day.y));
                c *= 0.72 + 0.55 * noise(vec2<f32>(q.x * 1.3 + q.y * 0.5, q.y * 7.0 - q.x * 2.5));
                c = mix(mix(bare, vec3<f32>(0.34, 0.065, 0.030), line * 0.85), c, laid);
                c = mix(c, c * vec3<f32>(0.70, 0.50, 0.46), line * laid * 0.45);
                if (mood.dial.x == 4.0) {
                    // secchiate d'acqua: poche pozze che riflettono i fari
                    let wet = smoothstep(0.60, 0.68, noise(q * 0.30 + 3.0) * 0.7 + noise(q * 1.1) * 0.3);
                    c *= mix(1.0, 0.45, wet);
                    ro = mix(ro, 0.13, wet);
                    t.push *= mix(1.0, 0.12, wet);
                }
            } else if (mood.dial.x == 2.0) {
                // chiazze lavate: scure e lucide, prendono la luce dei fari
                let wet = smoothstep(0.46, 0.60, noise(world.xz * 0.22 + 3.0) * 0.65 + noise(world.xz * 0.9) * 0.35);
                c *= mix(1.0, 0.42, wet);
                ro = mix(ro, 0.16, wet);
                t.push *= mix(1.0, 0.16, wet);
            } else if (look == 5) {
                // vernice colata a chiazze: opaca o a specchio
                let q = world.xz;
                let pool = smoothstep(0.49, 0.50, noise(q * 0.30 + 3.0) * 0.7 + noise(q * 1.1) * 0.3);
                c = r.color.rgb * mix(1.0, 0.5, pool) * mix(0.75, 1.0, smoothstep(0.50, 0.52, big));
                // polvere d'oro soffiata sulla lacca ancora fresca
                let cloud = noise(q * 0.45 + 60.0) * 0.65 + noise(q * 1.7 + 9.0) * 0.35;
                let many = smoothstep(0.52, 0.85, cloud);
                var g = vec2<f32>(0.0);
                var fleck = 0.0;
                for (var j = 0; j < 2; j++) {
                    // due misure di scaglia, ognuna un ritaglio storto girato a caso
                    let u = q * (9.0 + 11.0 * f32(j)) + f32(j) * 31.0;
                    let id = floor(u);
                    let turn = hash(id + 5.0) * 6.283;
                    let o = fract(u) - 0.35 - 0.3 * vec2<f32>(hash(id), hash(id + 9.0));
                    let v = vec2<f32>(o.x * cos(turn) + o.y * sin(turn), o.y * cos(turn) - o.x * sin(turn));
                    let shape = max(abs(v.x) * (1.0 + hash(id + 13.0)), abs(v.y + v.x * 0.6)) - 0.06 - 0.20 * hash(id + 21.0);
                    let on = step(shape, 0.0) * step(1.0 - 0.75 * many, hash(id + 3.0));
                    if (on > fleck) { fleck = on; g = id; }
                }
                fleck *= 1.0 - smoothstep(22.0, 40.0, distance(world, view.world_position));
                c = mix(c, vec3<f32>(0.80, 0.42, 0.08) * (0.5 + hash(g + 7.0)), fleck);
                ro = mix(0.90, 0.10, pool);
                t.push *= 1.0 - pool;
            } else if (look == 6) {
                // sporco che non si vedeva: schizzi, strisciate, impronte di chi ha pulito male
                let q = world.xz;
                let blot = noise(q * 0.55 + 7.0) * 0.6 + noise(q * 1.9) * 0.3 + noise(q * 6.0) * 0.1;
                let stain = smoothstep(0.60, 0.66, blot);
                let ring = stain * (1.0 - 0.75 * smoothstep(0.66, 0.74, blot));
                let g = floor(q * 5.0);
                let drop = 1.0 - smoothstep(0.10, 0.16 + 0.1 * hash(g + 5.0), distance(fract(q * 5.0), vec2<f32>(0.3 + 0.4 * hash(g), 0.3 + 0.4 * hash(g + 9.0))));
                let spray = drop * step(0.80, hash(g + 3.0) * 0.6 + blot * 0.75);
                let wipe = smoothstep(0.62, 0.70, noise(vec2<f32>(q.x * 0.7 + q.y * 0.5, q.y * 6.0 - q.x * 7.0))) * smoothstep(0.52, 0.60, noise(q * 0.35 + 20.0));
                let which = noise(q * 0.12 + 50.0);
                let paint = mix(vec3<f32>(0.10, 0.75, 0.32), vec3<f32>(1.0, 0.22, 0.03), smoothstep(0.45, 0.55, which));
                c = r.color.rgb * (0.6 + 0.8 * t.tint) + paint * (ring * 0.55 + spray * 0.8 + wipe * 0.16);
                ro = 0.25;
            } else if (mood.dial.x == 3.0) {
                // terreno a campitura, con poche pennellate secche
                let q = world.xz;
                let dry = noise(vec2<f32>(q.x * 0.5 + q.y * 0.25, q.y * 4.2 - q.x * 1.4));
                c = r.color.rgb * mix(1.0, 0.70, smoothstep(0.66, 0.69, dry)) * mix(1.0, 0.80, smoothstep(0.52, 0.54, big));
            }
        }

        if (ids[k] != STONE && ids[k] != GROUND) {
            // velo di polvere sulle facce rivolte in alto, macchie larghe ovunque
            let spot = noise(p.xy * 6.0 + p.z * 5.0) * 0.6 + noise(p.zy * 2.3 + p.x * 2.0 + 31.0) * 0.4;
            c *= mix(1.0, 0.62 + 0.70 * spot, mood.dial.y);
            // osso e corazza ingialliti e bruciati a chiazze
            if (r.detail.x == 0.0) {
                c = mix(c, c * vec3<f32>(0.50, 0.36, 0.27), smoothstep(0.52, 0.78, spot + (0.5 - t.height) * 0.35));
            }
        }
        // frattura fresca: più chiara e ruvida nelle materie dure, solo più mossa in quelle molli
        let hard = select(1.0, 0.0, r.detail.x == 1.0 || r.detail.x == 6.0 || r.detail.x == 8.0);
        t.push += crack.push * torn * mix(0.5, 1.7, hard);
        c *= 1.0 + torn * hard * (crack.tint - 0.32) * 0.9;
        ro = mix(ro, 0.95, torn * hard * 0.6);
        if (mood.dial.x == 4.0 && torn * hard > 0.02) {
            // rotto, il colore salta: sotto c'è l'intonaco col disegno
            let bare = vec3<f32>(0.60, 0.51, 0.39) * (0.60 + 0.65 * crack.tint);
            let hatch = stroke(fract((p.x + p.y * 0.8 + p.z * 0.6) * 7.0) - 0.5, 0.075, p.xy * 4.0 + p.z * 3.0);
            c = mix(c, mix(bare, vec3<f32>(0.40, 0.055, 0.025), hatch * 0.85), smoothstep(0.15, 0.6, torn) * hard * 0.9);
        }
        let pus = ids[k] == 35u;
        if (pus) {
            swell += share[k];
            // pustola: rosso infiammato alla base, giallo sul gonfio, testa quasi bianca
            let head = clamp((0.60 - occl) * 3.0, 0.0, 1.0);
            c = mix(vec3<f32>(0.34, 0.018, 0.008), r.color.rgb * (0.8 + 0.4 * t.tint), smoothstep(0.12, 0.50, head));
            c = mix(c, vec3<f32>(1.0, 0.80, 0.22), smoothstep(0.80, 1.0, head));
        }
        // sporco negli incavi, bordi consumati e più chiari
        let deep = clamp((occl - 0.56) * 3.2 + (0.42 - t.height) * 1.1, 0.0, 1.0);
        c = mix(c, r.dirt.rgb, deep * select(0.85, 0.35, pus));
        let edge = clamp((0.44 - occl) * 7.0, 0.0, 1.0) * smoothstep(0.35, 0.65, t.height + (0.44 - occl));
        c = mix(c, r.color.rgb * 1.45 + 0.03, edge * r.detail.w);
        ro = mix(ro, ro * 0.8, edge * r.detail.w);
        me *= 1.0 - deep * 0.7;

        color += c * share[k];
        // la carne luminosa pulsa nelle vene, gli occhi e le lampade bruciano pieni
        glow += r.glow.rgb * select(0.7, 0.08 + 1.8 * pow(t.height, 3.0), r.detail.x == 1.0) * share[k];
        push += t.push * r.detail.z * share[k];
        rough += ro * share[k];
        metal += me * share[k];
        cavity += pit * mix(0.45, 1.0, smoothstep(0.15, 0.55, t.height)) * share[k];
    }

    // la spinta agisce solo lungo la superficie
    push -= n * dot(push, n);
    var bent = normalize(n + push);
    if (look == 5) { bent = normalize(facet(n + push * 0.10, 3.2) + n * 0.25 + push * 0.22); }
    if (look == 6) { bent = normalize(n + push * 0.7); }
    if (look == 7) { bent = normalize(mix(facet(n, 2.3) + push * 0.45, n, swell)); }
    pbr.N = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * bent);
    pbr.material.base_color = vec4<f32>(color, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.06, 1.0);
    pbr.material.metallic = clamp(metal, 0.0, 1.0);
    pbr.material.emissive = vec4<f32>(0.0);
    let open = clamp(1.0 - (occl - 0.50) * 2.6, 0.12, 1.0) * cavity;
    pbr.diffuse_occlusion = vec3<f32>(open);
    pbr.specular_occlusion = open * open;

    var out: FragmentOutput;
    if (look >= 5) {
        // qui serve solo quanta luce arriva: il colore lo mette lo stile
        pbr.material.base_color = vec4<f32>(0.5, 0.5, 0.5, 1.0);
        pbr.material.metallic = 0.0;
        pbr.material.perceptual_roughness = 1.0;
    }
    let real = apply_pbr_lighting(pbr);
    var c = real.rgb;
    if (mood.dial.x == 1.0 || mood.dial.x == 3.0) {
        // si tiene quanta luce arriva, si butta come: due tinte scelte e un passaggio deciso
        let base = max(color, vec3<f32>(0.004));
        let got = lum(c) / max(lum(base), 0.012);
        let hand = (tex[0].tint - 0.5) * 0.9 * (1.0 - smoothstep(20.0, 45.0, distance(in.world_position.xyz, view.world_position))) + (noise(in.position.xy * 0.045 + p.xy * 3.0) - 0.5) * 0.35;
        let x = log2(max(got, 0.02)) + hand * mood.lit.w;
        let t = smoothstep(mood.dial.w - mood.dial.z, mood.dial.w + mood.dial.z, x);
        let dark = (base * mood.shade.rgb + mood.shade.rgb * mood.shade.w) * mix(0.55, 1.0, open);
        // dentro la luce resta un po' di modellato vero
        let bright = base * mood.lit.rgb * mix(1.0, clamp(got / 3.6, 0.45, 1.35), select(0.0, 0.7, mood.dial.x == 1.0));
        c = mix(dark, bright, t);
        // il lucido resta: è ciò che fa sembrare bagnata la carne
        c += max(real.rgb - base * 4.6, vec3<f32>(0.0)) * 0.55;
        // luci colorate vicine, fuoco e portale: si sommano a parte
        let grey = real.rgb / max(lum(real.rgb), 0.0001);
        let own = base / max(lum(base), 0.0001);
        c *= mix(vec3<f32>(1.0), clamp(grey / own, vec3<f32>(0.35), vec3<f32>(2.2)), 0.35);
    }
    if (look >= 5) {
        let eye = normalize(view.world_position - in.world_position.xyz);
        let side = max(dot(pbr.N, eye), 0.0);
        let gloss = 1.0 - smoothstep(0.12, 0.95, rough);
        let got = lum(real.rgb) * 2.0;
        let hue = real.rgb / max(lum(real.rgb), 0.0001);
        if (look == 5) {
            // LACCA: tre toni tagliati netti, ombra blu, poi la vernice sopra
            let base = vivid(color, 1.35);
            let x = log2(max(got, 0.004));
            let e = max(fwidth(x), 0.04);
            let t1 = smoothstep(-1.5 - e, -1.5 + e, x);
            let t2 = smoothstep(0.35 - e, 0.35 + e, x);
            let dark = vivid(base, 1.2) * vec3<f32>(0.13, 0.10, 0.15) + vec3<f32>(0.004, 0.003, 0.006);
            c = mix(dark, base * mix(vec3<f32>(1.0), hue, 0.45) * 0.62, t1);
            c = mix(c, base * mix(vec3<f32>(1.0), hue, 0.35) * 1.45 + 0.02, t2);
            let shiny = facet(n + push * 0.05, 3.2) * 0.75 + n * 0.5 + push * 0.10;
            let r = reflect(-eye, normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * shiny));
            let f = 0.06 + 0.94 * pow(1.0 - side, 4.0);
            let env = studio(r);
            c += env * mix(vec3<f32>(1.0), base * 2.5, metal) * mix(0.03, 1.0, gloss) * (f + 0.20 + 0.5 * metal) * mix(0.35, 1.0, t1) * open * (1.0 - step(19.5, f32(ids.x)) * step(f32(ids.x), 20.5));
        } else if (look == 6) {
            // LUCE NERA: la lampada non si vede, si vede ciò che accende
            let fire = pow(clamp(cavity * 1.15, 0.0, 1.0), 2.2);
            let uv = got / (1.0 + got * 0.35);
            c = vivid(color, 1.25) * uv * mix(0.35, 1.9, fire) * mix(1.0, 1.35, 1.0 - side);
            // velo viola della lampada stessa, più forte di taglio e sul lucido
            c += vec3<f32>(0.045, 0.040, 0.36) * uv * (0.10 + 0.9 * pow(1.0 - side, 2.0) * mix(0.4, 1.0, gloss));
            let r = reflect(-eye, pbr.N);
            c += vec3<f32>(0.42, 0.25, 1.4) * smoothstep(0.80, 0.86, r.y) * gloss * uv * 0.8;
        } else {
            // TURNO SPORCO: luce a gradini, spezzata pixel per pixel
            let key = p * 25.0;
            let grit = hash(key.xy + floor(key.z) * 17.0);
            let x = log2(max(got, 0.01)) * 1.25 + (grit - 0.5) * 0.45;
            let steps = exp2(floor(x + 0.5) / 1.25);
            c = color * steps * mix(vec3<f32>(1.0), hue, 0.8) * (0.90 + 0.2 * hash(key.zx + floor(key.y) * 31.0));
            let r = reflect(-eye, pbr.N);
            c += hue * step(0.82, r.y) * gloss * steps * 0.35;
            if (mood.shade.x > 0.0 && ids.x != GROUND) {
                // nero pieno sulle facce girate verso l'ombra, dalla stessa parte del tratto grosso
                let flat_n = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * normalize(facet(n, 2.3) * 0.5 + n));
                let seen = (view.view_from_world * vec4<f32>(flat_n, 0.0)).xyz;
                let turned = dot(seen.xy, vec2<f32>(0.62, -0.785)) + (noise((fluid.xy + fluid.z * 0.7) * 4.0) - 0.5) * 0.16 + clamp(-0.04 * log2(max(got, 0.01)), -0.10, 0.10);
                let full = 1.0 - mood.shade.x * (1.0 - 0.7 * swell);
                let e = max(fwidth(turned), 0.004);
                var ink = smoothstep(full - e, full + e, turned);
                // sul confine col nero, tratteggio: fette parallele dell'oggetto, come in un'incisione,
                // che girano attorno alla forma e si assottigliano verso la luce
                let away = distance(in.world_position.xyz, view.world_position);
                let slant = select(vec3<f32>(0.48, 0.80, 0.36), vec3<f32>(-0.80, 0.36, 0.48), abs(dot(n, vec3<f32>(0.48, 0.80, 0.36))) > 0.80);
                let level = log2(max(away, 0.4) * 0.011);
                let u = dot(fluid, slant) / exp2(floor(level));
                // allontanandosi una riga su due si assottiglia fino a sparire
                let thin = select(1.0, 1.0 - fract(level), abs(floor(u)) % 2.0 > 0.5);
                // mai sul profilo, dove farebbe i dentini contro lo sfondo
                let front = smoothstep(0.25, 0.60, dot(n, normalize(view.world_position - in.world_position.xyz)));
                let load = smoothstep(full - 0.42, full, turned) * front;
                let wide = load * 0.72 * thin;
                let soft_u = max(fwidth(u), 0.0001) * 1.4;
                let line = 1.0 - smoothstep(wide - soft_u, wide + soft_u, abs(fract(u) - 0.5) * 2.0);
                ink = max(ink, mood.shade.y * line * smoothstep(0.05, 0.22, wide) * (1.0 - swell) * (1.0 - smoothstep(0.35, 0.8, soft_u)));
                // vicino al profilo in ombra il nero arriva fino al tratto, senza un filo chiaro in mezzo
                let edge = dot(n, normalize(view.world_position - in.world_position.xyz));
                ink = max(ink, (1.0 - smoothstep(0.14, 0.26, edge)) * smoothstep(0.05, 0.25, dot(seen.xy, vec2<f32>(0.62, -0.785))));
                // muri e blocchi restano leggibili: su una parete intera il nero pieno cancella il materiale
                let built = (ids.x >= 9u && ids.x <= 11u) || (ids.x >= 21u && ids.x <= 28u);
                c *= mix(1.0, select(0.05, 0.30, built), ink);
                // la pelle tesa della pustola luccica
                c += vec3<f32>(1.6, 1.4, 0.9) * swell * step(0.955, dot(normalize(vec3<f32>(-0.45, 0.60, 0.66)), normalize((view.view_from_world * vec4<f32>(normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * n), 0.0)).xyz)));
            }
        }
    }
    c += glow * 900.0 * view.exposure;
    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(c, 1.0));
    // la distanza viaggia nell'alfa: la passata finale ci disegna i contorni
    out.color.a = 2.0 + distance(in.world_position.xyz, view.world_position);
    return out;
}
