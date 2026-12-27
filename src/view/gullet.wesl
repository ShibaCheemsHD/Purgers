// La gola dentro il portale: un budello di carne che va in fondo, non un disegno su un disco. Ogni punto dell'apertura è una
// finestra: da lì il raggio dello sguardo scende nel budello finché tocca la parete, quindi girandogli attorno si vede dentro.
import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::{view, fog, globals},
    view_transformations::position_world_to_clip,
};
struct Gullet {
    /// Dal mondo all'apertura: raggio uno, l'asse lungo z.
    inside: mat4x4<f32>,
    /// quanto freme, giro, quanto è aperto, passi
    state: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gullet: Gullet;

struct In {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
}
@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    let m = mesh_functions::get_world_from_local(in.instance_index);
    out.world = (m * vec4<f32>(in.position, 1.0)).xyz;
    out.position = position_world_to_clip(out.world);
    return out;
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
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x), s.y);
}
const STEP: f32 = 1.05;
fn beat() -> f32 {
    return globals.time * (0.55 + 1.6 * gullet.state.x);
}
/// Il centro del budello serpeggia, ma all'imbocco combacia con l'anello.
fn bend(z: f32) -> vec2<f32> {
    let k = smoothstep(0.2, 3.5, z);
    return vec2<f32>(sin(z * 0.75 + beat() * 0.35), cos(z * 0.6 + beat() * 0.27) - 0.5) * 0.34 * k;
}
/// Distanza dalla carne, e quanto è dente.
fn flesh(p: vec3<f32>) -> vec2<f32> {
    let q = p.xy - bend(p.z);
    let r = length(q);
    let a = atan2(q.y, q.x);
    // anelli di muscolo che spingono verso fuori
    let ring = p.z / STEP + beat() * 0.35;
    let squeeze = pow(0.5 + 0.5 * cos(ring * 6.28318), 2.5);
    let fold = 0.035 * sin(a * 9.0 + p.z * 1.7 + sin(p.z * 2.0)) + 0.018 * sin(a * 23.0 - p.z * 3.0);
    let wide = 1.08 - 0.050 * p.z - 0.26 * squeeze * smoothstep(0.1, 0.8, p.z) + fold;
    var d = wide - r;
    // una fila di denti su ogni anello, piegati verso il fondo
    let id = floor(ring + 0.5);
    let along = (ring - id) * STEP;
    let count = 13.0;
    let t = a / 6.28318 * count + id * 0.5;
    let side = (fract(t) - 0.5) * 6.28318 / count * r;
    let long = 0.24 * (0.55 + 0.6 * hash(vec2<f32>(floor(t), id))) * smoothstep(0.35, 0.9, p.z);
    let up = clamp(d / max(long, 0.001), 0.0, 1.0);
    let tooth = length(vec2<f32>(side, along - up * up * 0.12)) - 0.050 * (1.0 - up);
    let bone = select(1.0, max(tooth, d - long), long > 0.02);
    return vec2<f32>(min(d, bone), select(0.0, 1.0, bone < d));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let eye = (gullet.inside * vec4<f32>(view.world_position, 1.0)).xyz;
    var p = (gullet.inside * vec4<f32>(in.world, 1.0)).xyz;
    var v = normalize(p - eye);
    // da qualunque lato lo si guardi il budello sta dall'altra parte
    if (v.z < 0.0) { v = vec3<f32>(-v.x, v.y, -v.z); p.x = -p.x; }
    let rim = length(p.xy);
    p.z = 0.0;
    var hit = vec2<f32>(1.0, 0.0);
    var gone = 0.0;
    let steps = i32(gullet.state.w);
    for (var i = 0; i < steps; i += 1) {
        hit = flesh(p);
        if (hit.x < 0.006 || p.z > 7.5) { break; }
        let s = max(hit.x * 0.72, 0.010);
        p += v * s;
        gone += s;
    }
    let e = 0.012;
    let n = -normalize(vec3<f32>(
        flesh(p + vec3<f32>(e, 0.0, 0.0)).x - flesh(p - vec3<f32>(e, 0.0, 0.0)).x,
        flesh(p + vec3<f32>(0.0, e, 0.0)).x - flesh(p - vec3<f32>(0.0, e, 0.0)).x,
        flesh(p + vec3<f32>(0.0, 0.0, e)).x - flesh(p - vec3<f32>(0.0, 0.0, e)).x) + vec3<f32>(0.0, 0.0, 0.00001)) * -1.0;
    let q = p.xy - bend(p.z);
    let a = atan2(q.y, q.x);
    // fibre lungo il giro, vene, chiazze
    let fibre = soft(vec2<f32>(p.z * 26.0 + sin(a * 5.0) * 1.5, (a + 3.2) * 4.0));
    let blot = soft(q * 3.0 + p.z * 1.3) * 0.6 + soft(q * 9.0 - p.z * 4.0) * 0.4;
    let vein = 1.0 - smoothstep(0.02, 0.09, abs(soft(vec2<f32>((a + 3.2) * 3.0, p.z * 2.2)) - 0.5));
    var skin = mix(vec3<f32>(0.115, 0.012, 0.018), vec3<f32>(0.34, 0.050, 0.055), blot) * (0.70 + 0.55 * fibre);
    skin = mix(skin, vec3<f32>(0.075, 0.006, 0.040), vein * 0.75);
    if (hit.y > 0.5) { skin = mix(vec3<f32>(0.42, 0.33, 0.20), vec3<f32>(0.16, 0.07, 0.04), clamp(blot, 0.0, 1.0)); }
    // due luci: il giorno che entra dall'imbocco e la brace che sta in fondo e pulsa
    let day = exp(-p.z * 1.1) * (0.35 + 0.65 * max(dot(n, normalize(vec3<f32>(0.25, 0.55, -0.8))), 0.0));
    let pulse = 0.78 + 0.22 * sin(globals.time * 2.3) + 0.9 * gullet.state.x;
    let toward = normalize(vec3<f32>(bend(7.0), 7.5) - p);
    let ember = vec3<f32>(3.6, 0.42, 1.55) * pulse;
    let near = 0.10 + 1.5 / (1.0 + 0.28 * (7.5 - p.z) * (7.5 - p.z));
    let wrap = clamp(dot(n, toward) * 0.7 + 0.3, 0.0, 1.0);
    var c = skin * (vec3<f32>(1.7, 1.6, 1.3) * day + ember * near * wrap * 1.5);
    // bagnato: la luce del fondo scivola sulle pieghe
    let wet = pow(max(dot(reflect(v, n), toward), 0.0), 24.0) + 0.5 * pow(max(dot(reflect(v, n), normalize(vec3<f32>(0.3, 0.7, -0.6))), 0.0), 40.0) * exp(-p.z);
    c += ember * wet * 0.30 * near + vec3<f32>(0.35, 0.30, 0.25) * wet * day;
    // vapore che sale dal fondo: più è lontano più la brace vince
    let mist = 0.75 + 0.5 * soft(q * 2.0 + vec2<f32>(globals.time * 0.25, p.z - globals.time * 0.8));
    c = mix(c, ember * vec3<f32>(0.62, 0.50, 0.62) * mist, 1.0 - exp(-pow(max(p.z, 0.0) * 0.20, 2.2)));
    // dove la gola nasce dall'anello c'è l'ombra dell'anello
    c *= mix(0.25, 1.0, smoothstep(1.02, 0.80, rim));
    let x = distance(in.world, view.world_position) * fog.be.x;
    c = mix(fog.base_color.rgb, c, exp(-x * x));
    return vec4<f32>(c, 1.0);
}
