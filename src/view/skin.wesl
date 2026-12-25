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
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> table: array<Row, 37>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grain: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grain_sampler: sampler;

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
    let p = back * (in.world_position.xyz - m[3].xyz) / scale2;
    let n = normalize(back * normalize(in.world_normal));
    let dx = dpdx(p);
    let dy = dpdy(p);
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
        if (near > 0.01 && ids[k] != GROUND && d.x != 8.0) {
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
    for (var k = 0; k < 3; k++) {
        if (share[k] <= 0.0) { continue; }
        let r = table[ids[k]];
        var t = tex[k];
        var c = r.color.rgb * (0.62 + 0.76 * t.tint);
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
        }

        if (ids[k] != STONE && ids[k] != GROUND) {
            // velo di polvere sulle facce rivolte in alto, macchie larghe ovunque
            let spot = noise(p.xy * 6.0 + p.z * 5.0) * 0.6 + noise(p.zy * 2.3 + p.x * 2.0 + 31.0) * 0.4;
            c *= 0.62 + 0.70 * spot;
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
        // sporco negli incavi, bordi consumati e più chiari
        let deep = clamp((occl - 0.56) * 3.2 + (0.42 - t.height) * 1.1, 0.0, 1.0);
        c = mix(c, r.dirt.rgb, deep * 0.85);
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
    let bent = normalize(n + push);
    pbr.N = normalize(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz) * bent);
    pbr.material.base_color = vec4<f32>(color, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.06, 1.0);
    pbr.material.metallic = clamp(metal, 0.0, 1.0);
    pbr.material.emissive = vec4<f32>(glow * 900.0, 1.0);
    let open = clamp(1.0 - (occl - 0.50) * 2.6, 0.12, 1.0) * cavity;
    pbr.diffuse_occlusion = vec3<f32>(open);
    pbr.specular_occlusion = open * open;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
