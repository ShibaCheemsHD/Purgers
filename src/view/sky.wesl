// Tramonto polveroso: sole basso velato, nuvole a strati, creste lontane nella foschia.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings as view_bindings};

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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view_bindings::view.world_position);
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let s = max(dot(d, sun), 0.0);
    let up = max(d.y, 0.0);
    // l'orizzonte ha lo stesso colore della foschia
    let low = mix(vec3<f32>(0.27, 0.24, 0.22), vec3<f32>(0.95, 0.58, 0.30), pow(s, 5.0));
    var c = mix(low, vec3<f32>(0.075, 0.105, 0.15), 1.0 - exp(-up * 3.6));

    let q = d.xz / (up + 0.12);
    let cloud = smoothstep(0.42, 0.78, fbm(q * vec2<f32>(0.8, 1.7) + 3.0)) * smoothstep(0.02, 0.22, up);
    let lining = fbm(q * vec2<f32>(0.8, 1.7) + 3.0 + sun.xz * 0.12);
    c = mix(c, mix(vec3<f32>(0.10, 0.095, 0.10), vec3<f32>(0.80, 0.50, 0.30), clamp(0.9 - lining, 0.0, 1.0) * (0.35 + 0.9 * pow(s, 3.0))), cloud * 0.75);
    c += vec3<f32>(1.0, 0.62, 0.32) * (pow(s, 60.0) * 0.8 + pow(s, 1800.0) * 14.0) * (1.0 - cloud * 0.7);

    // creste lontane
    let a = atan2(d.z, d.x);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let u = vec2<f32>(a * (9.0 - 3.0 * f) + 20.0 * f, f * 13.0);
        let ridge = 0.075 - 0.035 * f + 0.075 * (fbm(u) - 0.5) + 0.012 * (noise(u * 9.0) - 0.5);
        let hit = smoothstep(-0.0012, 0.0012, ridge - d.y);
        c = mix(c, low * mix(0.72, 0.52, f), hit * 0.8);
    }
    return vec4<f32>(c, 1.0);
}
