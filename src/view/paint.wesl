// Pixel art dipinta: niente luce sfumata. Ogni cubetto ha una riga della tavolozza e un tono già dipinto;
// sole e ombra spostano il tono di un gradino intero.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings as view_bindings,
    shadows::fetch_directional_shadow,
};

struct Paint {
    ramps: array<vec4<f32>, 144>,
    sky: vec4<f32>,
    // xyz posizione del lampo, w raggio
    flash: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> paint: Paint;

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var row = in.color.r;
    var level = in.color.g;
    let kind = in.color.b;
    let p = in.world_position.xyz;
    let dist = distance(p, view_bindings::view.world_position);
    let n = normalize(in.world_normal);

    if (kind > 1.5) {
        // terreno: granelli grandi quanto un pixel dello schermo, anche lontano
        let cell = 0.045 * exp2(max(0.0, floor(log2(max(dist, 0.1) / 9.0))));
        let c = floor(p.xz / cell) * cell;
        let big = noise(c * 0.35) * 0.6 + noise(c * 1.3 + 7.0) * 0.4;
        let g = hash(c / cell);
        level = 3.1 + (big - 0.5) * 1.7 + (g - 0.5) * 1.1;
        // sassi: chiari verso il sole, scuri dall'altra parte
        let sc = 0.55;
        let id = floor(c / sc);
        let ctr = (id + 0.25 + 0.5 * vec2<f32>(hash(id + 31.0), hash(id + 77.0))) * sc;
        let r = 0.03 + 0.12 * pow(hash(id + 5.0), 3.0);
        let d = c - ctr;
        if (hash(id + 11.0) > 0.45) {
            if (length(d) < r) { level = select(1.6, 4.6, d.x + d.y > 0.0) + (g - 0.5); }
            else if (length(d + vec2<f32>(0.06, 0.07)) < r) { level = 0.9; }
        }
    }

    if (level < 8.0) {
        let view_z = dot(vec4<f32>(
            view_bindings::view.view_from_world[0].z,
            view_bindings::view.view_from_world[1].z,
            view_bindings::view.view_from_world[2].z,
            view_bindings::view.view_from_world[3].z), in.world_position);
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        // il punto si sposta fuori dalla superficie: le fette non devono farsi ombra tra loro
        let lift = vec4<f32>((n * 1.5 + sun) * in.color.a, 0.0);
        let shade = fetch_directional_shadow(0u, in.world_position + lift, n, view_z, in.position.xy);
        let ndl = dot(n, sun);
        if (kind < 1.5) {
            level += select(-1.2, 0.8, ndl > 0.12) + select(0.0, 0.8, ndl > 0.74) - select(0.0, 0.7, n.y < -0.35);
        }
        if (shade < 0.5 && ndl > 0.0) { level -= select(1.5, 1.35, kind > 1.5); }
        let f = distance(p, paint.flash.xyz);
        if (f < paint.flash.w) { level += select(1.0, 2.0, f < paint.flash.w * 0.5); }
    } else {
        level -= 10.0; // brilla: il tono non dipende dalla luce
    }
    let l = u32(clamp(floor(level), 0.0, 5.0));
    var col = paint.ramps[u32(row + 0.5) * 6u + l].rgb;

    // foschia a gradini, con retino
    let b = vec2<u32>(in.position.xy) % 4u;
    var bayer = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
    let haze = clamp((dist - 16.0) / 38.0, 0.0, 1.0) * 5.0;
    let step = floor(haze + (bayer[b.y * 4u + b.x] + 0.5) / 16.0) / 5.0;
    col = mix(col, paint.sky.rgb, step);
    return vec4<f32>(col, 1.0);
}
