// Il bordo della zona: cortine di buio che salgono a lingue, con dentro occhi che guardano, e braccia d'ombra.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view, mesh_view_bindings::globals};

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

// Due occhi per casella, che si aprono ogni tanto e poi si richiudono.
fn eyes(q: vec2<f32>) -> f32 {
    let size = vec2<f32>(3.4, 1.5);
    let c = floor(q / size);
    let luck = hash(c + 7.0);
    if (luck < 0.72 || c.y > 2.0 || c.y < 0.0) { return 0.0; }
    let t = fract(globals.time * (0.05 + 0.06 * hash(c + 3.0)) + luck * 31.0);
    let open = smoothstep(0.30, 0.33, t) * (1.0 - smoothstep(0.80, 0.83, t)) * (1.0 - step(0.55, t) * (1.0 - step(0.565, t)));
    let k = 0.10 + 0.07 * hash(c + 5.0);
    let p = (fract(q / size) - 0.5 - (vec2<f32>(hash(c), hash(c + 1.0)) - 0.5) * 0.4) * size;
    let e = vec2<f32>(abs(p.x) - k * 1.9, p.y + abs(p.x) * -0.25);
    return open * (1.0 - step(k, length(e * vec2<f32>(1.0, 1.9 / max(open, 0.05)))));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    let away = distance(world, view.world_position);
    // si vede da lontano: è un banco scuro fra la zona e i monti, e avvisa prima di arrivarci
    let seen = exp(-pow(away / 230.0, 2.0));
    if (in.uv.y < -90.0) {
        // un braccio: nero, col filo di luce livida di taglio
        let v = normalize(view.world_position - world);
        let edge = 1.0 - abs(dot(normalize(in.world_normal), v));
        let rim = smoothstep(0.42, 0.50, edge) * 0.35 + smoothstep(0.72, 0.78, edge) * 0.65;
        return vec4<f32>(mix(vec3<f32>(0.004, 0.002, 0.005), vec3<f32>(0.62, 0.09, 0.30), rim), seen);
    }
    let high = in.uv_b.x;
    let y = in.uv.y / high;
    let q = vec2<f32>(in.uv.x, in.uv.y);
    let t = globals.time;
    let bend = (noise(vec2<f32>(q.x * 0.10, q.y * 0.08 - t * 0.12)) - 0.5) * 9.0;
    let tongue = noise(vec2<f32>((q.x + bend) * 0.17, q.y * 0.055 - t * 0.17)) * 0.62
        + noise(vec2<f32>((q.x + bend * 0.6) * 0.46, q.y * 0.13 - t * 0.34)) * 0.38;
    let body = tongue * 1.25 - y * 1.05 + 0.12;
    let dark = smoothstep(0.06, 0.34, body);
    // attorno alle lingue un velo di fumo, sfilacciato
    let wisp = noise(vec2<f32>((q.x + bend) * 0.9, q.y * 0.35 - t * 0.5));
    let halo = smoothstep(-0.16, 0.26, body + (wisp - 0.5) * 0.16);
    // davanti agli occhi di chi ci passa attraverso si apre
    let near = smoothstep(1.0, 7.0, away);
    var c = mix(vec3<f32>(0.016, 0.005, 0.013), vec3<f32>(0.006, 0.003, 0.007), dark);
    let look = eyes(q + vec2<f32>(0.0, -0.6)) * dark;
    c = mix(c, vec3<f32>(5.0, 1.1, 0.35), look);
    return vec4<f32>(c, max(halo * 0.55, dark * 0.97) * near * seen);
}
