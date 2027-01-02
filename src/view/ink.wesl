// Il tratto nero: una seconda pelle di ogni oggetto, gonfiata di pochi pixel e vista solo da dietro.
// Nasce dalla forma vera, quindi è continua e ferma sul pezzo; lo spessore è quello di un pennino.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, fog},
    forward_io::{Vertex, decompress_vertex},
    view_transformations::{position_world_to_clip, direction_world_to_view},
};

struct Nib {
    // rgb inchiostro; w quante volte più spesso è attorno a nemici e angelo
    ink: vec4<f32>,
    // in pixel a 900 righe: x lato in ombra, y lato in luce; z quanto varia la pressione della mano; w 1 = bordi a quadretti
    pen: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> nib: Nib;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<storage, read> dents: Dents;

// ---- la carne che rientra: le stesse righe in skin.wesl e ink.wesl, o il tratto si stacca dalla pelle
struct Dents {
    count: vec4<f32>,
    at: array<vec4<f32>, 12>,
    dir: array<vec4<f32>, 12>,
}
// 1 carne, 0 pietra e metallo; l'osso segue appena, perché ci sta piantato dentro
fn soft(m: f32) -> f32 {
    let k = u32(m + 0.5);
    if (k == 1u || k == 4u) { return 0.35; }
    return select(0.0, 1.0, k == 2u || k == 3u || k == 6u || k == 8u || (k >= 32u && k <= 38u) || (k >= 76u && k <= 78u));
}
// Quanto si sposta il punto p, sommando tutte le botte recenti.
fn give(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < i32(dents.count.x); k++) {
        let at = dents.at[k];
        let deep = dents.dir[k].w;
        let d = distance(p, at.xyz);
        let wide = 0.10 + deep * 1.7;
        if (d > wide * 5.0) { continue; }
        let t = at.w;
        // rientra subito, poi rimbalza in fuori e si spegne
        let hole = exp(-d * d / (wide * wide)) * exp(-7.0 * t) * cos(t * 24.0) * smoothstep(-0.01, 0.02, t);
        // l'onda parte dal bordo e si allarga
        let run = d - t * 2.6;
        let ring = sin(run * 5.0 / wide) * exp(-run * run / (wide * wide * 1.4)) * exp(-5.0 * t) * smoothstep(0.0, wide, d) * 0.55;
        sum += deep * (dents.dir[k].xyz * hole + normalize(p - at.xyz + vec3<f32>(0.0001)) * ring);
    }
    return sum;
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) away: f32,
    @location(1) mist: f32,
}

fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(p) + vec3<i32>(4096));
    var h = (q.x * 374761393u) ^ (q.y * 668265263u) ^ (q.z * 2147483647u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 65535.0;
}
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec3<f32>(0.0), vec3<f32>(1.0), p - i);
    let a = mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), f.x);
    let b = mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), f.x);
    let c = mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), f.x);
    let d = mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), f.x);
    return mix(mix(a, b, f.y), mix(c, d, f.y), f.z);
}
// Il verso medio delle facce attorno al vertice, chiuso in un numero da `mesh.rs`: sugli spigoli il guscio non si apre.
// In w lo spessore del pezzo in quel punto, in metri.
fn open(code: f32) -> vec4<f32> {
    let deep = floor(code / 262144.0) / 63.0;
    let flat_code = code % 262144.0;
    let e = vec2<f32>(floor(flat_code / 512.0), flat_code % 512.0) / 511.0 * 2.0 - 1.0;
    var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
    if (n.z < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
        n = vec3<f32>((1.0 - abs(n.yx)) * s, n.z);
    }
    return vec4<f32>(normalize(n), deep * deep * 0.6);
}

// Verso l'ombra sullo schermo: in basso a destra, sempre lo stesso come in una tavola a fumetti.
const HEAVY: vec2<f32> = vec2<f32>(0.62, -0.785);

// La nebbia fino a venti metri è quella di sempre; più in là si infittisce sempre meno, così a centinaia di metri le cose
// sbiadiscono ma si riconoscono ancora. La stessa formula in skin.wesl e ink.wesl.
fn veiled(d: f32) -> f32 { return 33.0 * d / (d + 115.0) * (1.0 + pow(d / 1050.0, 3.0)); }

// Le proprie braccia (`OWN` in style.rs) stanno davanti a tutto: la loro profondità si schiaccia nel poco spazio accanto agli occhi.
fn before(clip: vec4<f32>, tag: u32) -> vec4<f32> {
    return select(clip, vec4<f32>(clip.xy, mix(clip.z, clip.w, 0.35), clip.w), (tag & 32u) != 0u && clip.w > 0.0);
}

// ---- il respiro del Mantice: le stesse righe in skin.wesl, early.wesl e ink.wesl, e la stessa formula in `mantice::Breath`
const PIVOT: vec3<f32> = vec3<f32>(0.35, 7.6, 0.5);
fn breath(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    let z = c.z - 0.42 * max(7.6 - c.y, 0.0);
    let u = clamp((z + 2.25) / 5.6, 0.0, 1.0);
    let g = clamp(how.x * 1.35 - 0.35 * u, 0.0, 1.0);
    return vec3<f32>(z, g, how.z * (sin(6.2831853 * (how.y - 0.8 * u)) - 1.0));
}
fn bulk(b: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.47 + 0.53 * b.y + 0.06 * b.z, 0.82 + 0.18 * b.y + 0.02 * b.z, 0.97 + 0.03 * b.y);
}
fn membrane(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    let b = breath(c, how);
    let near = 0.5 - 0.5 * cos(6.2831853 * (b.x + 1.95) / 1.25);
    let off = smoothstep(0.0, 1.0, (c.x - 0.35) / 2.2);
    return PIVOT + (c - PIVOT) * bulk(b) + vec3<f32>(-0.26 * off * near * (1.0 - b.y), -0.55 * (1.0 - b.y) * off, 0.0);
}
fn lung(c: vec3<f32>, how: vec3<f32>) -> vec3<f32> {
    var to = membrane(c, how);
    var sores = array<vec3<f32>, 2>(vec3<f32>(3.411, 6.785, 0.312), vec3<f32>(2.242, 5.402, 2.912));
    for (var k = 0; k < 2; k++) {
        let s = sores[k];
        let b = breath(s, how);
        to = mix(membrane(s, how) + (c - s) * (0.85 + 0.20 * b.y + 0.10 * b.z), to, smoothstep(0.50, 1.0, distance(c, s)));
    }
    return to;
}
fn how_full(tag: u32) -> vec3<f32> {
    return vec3<f32>(f32((tag >> 8u) & 1023u) / 1023.0, f32((tag >> 18u) & 255u) / 256.0, f32((tag >> 26u) & 15u) / 15.0);
}
// Dove va il punto `p` di un pezzo che respira: 1 e 2 i polmoni, 3 la gerla, che si apre una costa dopo l'altra.
fn swell(p: vec3<f32>, tag: u32) -> vec3<f32> {
    let kind = tag >> 30u;
    let how = how_full(tag);
    if (kind == 3u) {
        let s = select(-1.0, 1.0, p.x >= 0.0);
        let q = vec3<f32>(p.x * s, p.yz);
        let b = breath(vec3<f32>(q.x, q.y + 7.1, q.z + 0.6), how);
        let a = 0.50 * (b.y - how.x) + 0.02 * b.z;
        return vec3<f32>((q.x * cos(a) - q.y * sin(a)) * s, q.x * sin(a) + q.y * cos(a), q.z);
    }
    let s = vec3<f32>(select(1.0, -1.0, kind == 2u), 1.0, 1.0);
    let root = vec3<f32>(1.45, 5.7, 0.4);
    return (lung(p * s + root, how) - root) * s;
}
fn swell_turn(p: vec3<f32>, n: vec3<f32>, tag: u32) -> vec3<f32> {
    let a = normalize(cross(n, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.8)));
    let b = cross(n, a);
    let at = swell(p, tag);
    let c = cross(swell(p + a * 0.03, tag) - at, swell(p + b * 0.03, tag) - at);
    return normalize(c * sign(dot(cross(a, b), n)) + n * 1e-7);
}
// ---- fine del respiro

@vertex
fn vertex(packed: Vertex) -> Out {
    var v = decompress_vertex(packed, packed.instance_index);
    let puff = mesh_functions::get_tag(packed.instance_index);
    var shape = open(v.uv_b.y);
    if ((puff >> 30u) != 0u) {
        shape = vec4<f32>(swell_turn(v.position, shape.xyz, puff), shape.w);
        v.position = swell(v.position, puff);
    }
    let m = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    if (dents.count.x > 0.0) { world += vec4<f32>(give(world.xyz) * soft(v.color.r * 255.0), 0.0); }
    let n = mesh_functions::mesh_normal_local_to_world(shape.xyz, packed.instance_index);
    let seen = normalize(direction_world_to_view(n));
    let away = distance(world.xyz, view.world_position);
    var at = position_world_to_clip(world.xyz);

    // come in un font: pieno da un lato, filo dall'altro, e in mezzo si passa senza scalini
    let out = seen.xy / max(length(seen.xy), 0.25);
    let turn = smoothstep(-0.25, 0.95, dot(out, HEAVY));
    // la mano preme e si alleggerisce lungo il segno, in tratti lunghi
    let press = mix(1.0, 0.45 + 1.1 * noise(v.position * 2.6 + m[0].xyz * 0.01), nib.pen.z);
    // sulle punte si assottiglia
    let tip = smoothstep(0.04, 0.40, v.color.a);
    let hurt = 1.0 - 0.60 * v.uv_b.x;
    let near = clamp(7.0 / away, 0.30, 1.3);
    // attorno ai nemici si vede da più lontano, ma sempre più fine: su una pulce a cento metri coprirebbe tutto
    let who = (mesh_functions::get_tag(packed.instance_index) & 15u);
    let foe = who == 1u;
    // nella resa naturale il mondo ha un segno più fine: quello pieno resta a chi si muove (vedi `ANGEL` in style.rs)
    let bold = select(1.0, nib.ink.w, foe || who == 3u);
    let fade = select(1.0 - smoothstep(32.0, 46.0, away), 1.0 - 0.10 * smoothstep(30.0, 60.0, away) - 0.90 * smoothstep(100.0, 128.0, away), foe);
    // il segno è sempre una piccola parte di ciò che contorna: una zampa sottile o un mostro lontano hanno un filo
    let seen_thick = shape.w * view.clip_from_view[1][1] * 450.0 / max(at.w, 0.05);
    let most = max(seen_thick * mix(0.055, 0.19, turn), mix(0.6, 1.0, turn));
    var wide = min(mix(nib.pen.y * mix(1.0, press, 0.5), nib.pen.x * press, turn) * near * bold, most) * tip * hurt
        // lontano svanisce, così smettere di disegnarlo non si nota
        * fade;
    // a quadretti il segno è largo almeno quasi un quadretto, o si spezzerebbe in puntini; attorno a chi si muove resta così
    // anche senza quadretti, e sul resto del mondo è circa la metà: si vede, ma i nemici vengono prima
    let least = min(mix(3.1, 6.2 * near, turn), max(seen_thick * 0.38, 2.4)) * mix(0.55, 1.0, tip) * hurt * fade;
    if (nib.pen.w > 0.0 || bold > 1.0) { wide = max(wide * 1.27, least); }
    else if (nib.ink.w > 1.0) { wide = max(wide, least * 0.55); }
    // attorno ai nemici una linea quasi uguale da ogni lato (Marco, 2/1: "un blob nero, non un contorno"):
    // ogni muscolo ha la sua, e larghe si sommavano in una macchia. Basta un quadretto piccolo (`CLOSE` in finish.wesl)
    if (foe) { wide = min(wide, mix(2.3, 3.5, turn) * mix(0.6, 1.0, tip)) * min(fade, 1.0); }
    // il tratto bianco di ciò che si raccoglie si deve vedere sempre
    if (nib.pen.z == 0.0) { wide = max(wide, 5.0 * clamp(12.0 / away, 0.5, 1.0)); }
    // foglie e penne vere sono migliaia: contornarle una per una farebbe una macchia nera (vedi `real.rs`)
    // e sull'orlo di un buco la veste è un foglio aperto: il rovescio sarebbe una scheggia nera (`dress.rs`)
    if (abs(v.color.b * 255.0 - 200.0) < 0.5 || v.uv_b.x < -0.5) { return Out(vec4<f32>(at.xy, -abs(at.w), at.w), away, away); }
    let unit = 2.0 / 900.0;
    at.x += out.x * wide * unit * at.w * view.viewport.w / view.viewport.z;
    at.y += out.y * wide * unit * at.w;
    // un passo indietro: le piccole gobbe della superficie non si riempiono di righe
    // (dietro chi guarda il passo vale zero, se no le facce lunghe che gli passano accanto finiscono davanti a tutto)
    let ahead = max(at.w, 0.0);
    // e sui nemici un palmo: fra un muscolo e l'altro si vede la carne che c'è dietro, non il nero
    at.z *= ahead / (ahead + select(0.035, 0.22, foe && nib.pen.z > 0.0) + 0.004 * away);
    // la creatura enorme esce dalla nebbia, e il tratto con lei: gli stessi numeri di skin.wesl
    let huge = mesh_functions::get_tag(packed.instance_index) == 2u;
    return Out(before(at, mesh_functions::get_tag(packed.instance_index)), away, select(away, min(away, 14.0 + max(away - 14.0, 0.0) * 0.045), huge));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    // nella nebbia l'inchiostro sbiadisce con ciò che contorna
    let x = veiled(in.mist) * fog.be.x;
    let c = mix(fog.base_color.rgb, nib.ink.rgb, exp(-x * x));
    return vec4<f32>(c, 2.0 + in.away + nib.pen.w * 4096.0);
}
