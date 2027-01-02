//! Fumo, fuoco, sangue, scintille, onde, fulmini: tutte le cose senza corpo stanno in una sola mesh rifatta a ogni
//! fotogramma, un foglietto per ognuna, e le disegna `burst.wesl` senza immagini. Così ne reggono migliaia al costo di
//! un oggetto, e hanno lo stesso segno del resto: forme piene con l'orlo d'inchiostro, non sfumature.
use super::skin::keep_distance;
use super::{Look, View};
use crate::sim::soil::Soil;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat,
};
use bevy::shader::ShaderRef;

/// Cosa disegna un foglietto; i numeri sono gli stessi in `burst.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Smoke,
    Fire,
    /// Striscia luminosa, x è il verso.
    Spark,
    /// Stella dello sparo.
    Star,
    /// Onda circolare.
    Ring,
    /// Goccia densa, x è il verso.
    Drop,
    /// Macchia a terra.
    Splat,
    /// Bruciatura con le braci che si spengono.
    Scorch,
    /// Raggio, x è il verso.
    Beam,
    /// Alone.
    Glow,
    /// Scarica, x è il verso.
    Bolt,
    /// Crepe a terra.
    Crack,
    /// Fiamma alta, x va dal basso in alto.
    Blaze,
    /// Getto d'acqua o d'acido, x è il verso in cui scorre.
    Flood,
    /// Nastro di vento, x è il verso.
    Gust,
    /// Tromba d'aria, x va dal basso in alto; col seme sopra 0,5 è un tubo dritto.
    Twist,
    /// Un pezzo della scia di una lama: y va dal centro del giro al filo, `age` e `heat` da dove a dove nella coda.
    Slash,
    /// Un pezzo dell'aria staccata da un'ala: y va verso la punta, `age` e `heat` come in `Slash`.
    Wake,
    /// Colonna di fuoco, x va dal basso in alto.
    Pyre,
    /// Onda che avanza: x di traverso, y in alto; `heat` è quante volte è più larga che alta.
    Surge,
    /// Pozza che ribolle, a terra.
    Slick,
    /// Sciame d'insetti; `heat` è quanti ce ne stanno in mezza larghezza.
    Swarm,
    /// Un'ala o una penna: x dal corpo alla punta, y in avanti.
    Wing,
    /// Il corpo di un uccello, x è il verso.
    Bird,
    /// Il sigillo del Cerchio, disegnato su più piastrelle: vedi `Canvas::seal`.
    Seal,
    /// La bolla dello Scudo; `heat` è quanto ha appena preso.
    Dome,
    /// Lo strappo del Varco, x va dal basso in alto; `age` 1 è chiuso.
    Rift,
    /// Un filo di sangue che scorre, x è il verso.
    Vein,
    /// Un rovo, x dalla radice alla punta; `age` è quanto gli manca per essere cresciuto.
    Thorn,
    /// La lancia di luce del Raggio, x è il verso.
    Lance,
    /// Luce che scende dal cielo, x va dal basso in alto.
    Shaft,
    /// L'ombra della Mano sul terreno.
    Palm,
    /// Lampo di uno scoppio: tanti raggi sottili e disuguali.
    Flare,
    /// Bolla d'acido che gonfia fino a scoppiare.
    Bubble,
    /// Spaccatura rovente a terra, x è il verso; `age` 1 è fredda.
    Fissure,
    /// Scheggia di vetro che gira su se stessa.
    Shard,
    /// Una penna sola: x dal calamo alla punta.
    Quill,
}

/// Come sta girato.
#[derive(Clone, Copy)]
pub enum Lay {
    /// Verso chi guarda.
    Face,
    /// Lungo la velocità, lungo quanto la strada fatta in questi secondi.
    Along(f32),
    /// Steso su una superficie.
    Flat(Vec3),
}

/// Un foglietto che vive da solo.
#[derive(Clone, Copy)]
pub struct Mote {
    pub kind: Kind,
    pub lay: Lay,
    pub at: Vec3,
    pub vel: Vec3,
    /// Mezzo lato alla nascita e alla fine.
    pub size: (f32, f32),
    pub life: f32,
    pub age: f32,
    pub color: Vec4,
    /// Freno dell'aria al secondo, e gravità in m/s².
    pub drag: f32,
    pub fall: f32,
    /// Luce propria dentro il fumo, o quanto è lungo un raggio rispetto alla larghezza.
    pub heat: f32,
    pub seed: f32,
}
/// Un foglietto che vale solo per questo fotogramma, ricalcolato da chi lo mette.
#[derive(Clone, Copy)]
pub struct Card {
    pub kind: Kind,
    pub at: Vec3,
    /// Mezzi lati.
    pub x: Vec3,
    pub y: Vec3,
    pub color: Vec4,
    pub age: f32,
    pub heat: f32,
    pub seed: f32,
}

/// Quanti foglietti al massimo, e quante macchie a terra tra questi.
const MOST: usize = 3600;
const STAINS: usize = 240;

#[derive(Resource, Default)]
pub struct Cloud {
    motes: Vec<Mote>,
    pub cards: Vec<Card>,
    seed: u32,
    epoch: u32,
    /// Fumo e fuoco che hanno un volume.
    pub air: super::volume::Air,
    /// Le nuvole aggiunte adesso bruciano d'oro, col tratto bruno: solo per i miracoli. Chi lo accende poi lo spegne.
    pub gold: bool,
    /// Ciò che si aggiunge adesso è in miniatura: dov'è l'origine, e quanto è piccolo. Chi lo accende poi lo spegne.
    pub lens: Option<(Vec3, f32)>,
}
pub fn rgb(hex: u32, k: f32) -> Vec4 {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    vec4(c.red * k, c.green * k, c.blue * k, 1.0)
}

impl Cloud {
    pub fn r(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
    pub fn s(&mut self) -> Vec3 {
        vec3(self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0)
    }
    /// Un verso a caso, tutti ugualmente probabili.
    pub fn any(&mut self) -> Vec3 {
        let (y, a) = (self.r() * 2.0 - 1.0, self.r() * std::f32::consts::TAU);
        let r = (1.0 - y * y).sqrt();
        vec3(r * a.cos(), y, r * a.sin())
    }
    fn stain(k: Kind) -> bool {
        matches!(k, Kind::Splat | Kind::Scorch | Kind::Crack | Kind::Slick)
    }
    pub fn add(&mut self, mut m: Mote) {
        if !m.at.is_finite() || !m.vel.is_finite() {
            return;
        }
        if let Some((at, s)) = self.lens {
            (m.at, m.vel, m.size, m.fall) = (at + m.at * s, m.vel * s, (m.size.0 * s, m.size.1 * s), m.fall * s);
        }
        m.seed = self.r();
        if Self::stain(m.kind) {
            if self.motes.iter().filter(|m| Self::stain(m.kind)).count() >= STAINS
                && let Some(k) = self.motes.iter().position(|m| Self::stain(m.kind))
            {
                self.motes.remove(k);
            }
        } else if self.motes.len() >= MOST - 600 {
            return;
        }
        self.motes.push(m);
    }
    pub fn plain(kind: Kind, at: Vec3, vel: Vec3, size: (f32, f32), life: f32, color: Vec4) -> Mote {
        Mote { kind, lay: Lay::Face, at, vel, size, life, age: 0.0, color, drag: 0.0, fall: 0.0, heat: 0.0, seed: 0.0 }
    }

    pub fn smoke(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, color: Vec4) {
        self.add(Mote {
            drag: 3.2,
            fall: -0.35,
            ..Self::plain(Kind::Smoke, at, vel, (size * 0.45, size), life, color)
        });
    }
    /// Fumo con il fuoco dentro.
    pub fn soot(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, color: Vec4, heat: f32) {
        let m = Self::plain(Kind::Smoke, at, vel, (size * 0.40, size), life, color);
        self.add(Mote { drag: 2.6, fall: -1.1, heat, ..m });
    }
    pub fn fire(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, color: Vec4) {
        let m = Self::plain(Kind::Fire, at, vel, (size * 0.55, size), life, color);
        self.add(Mote { drag: 3.0, fall: -2.2, ..m });
    }
    pub fn star(&mut self, at: Vec3, size: f32, life: f32, color: Vec4) {
        self.add(Self::plain(Kind::Star, at, Vec3::ZERO, (size * 0.75, size), life, color));
    }
    /// Il lampo dei miracoli: più largo della stella e fitto di raggi.
    pub fn flare(&mut self, at: Vec3, size: f32, life: f32, color: Vec4) {
        self.add(Self::plain(Kind::Flare, at, Vec3::ZERO, (size * 1.1, size * 1.6), life, color));
    }
    pub fn glow(&mut self, at: Vec3, size: f32, life: f32, color: Vec4) {
        self.add(Self::plain(Kind::Glow, at, Vec3::ZERO, (size, size * 0.8), life, color));
    }
    pub fn ring(&mut self, at: Vec3, n: Vec3, size: f32, life: f32, color: Vec4) {
        self.add(Mote {
            lay: Lay::Flat(n),
            ..Self::plain(Kind::Ring, at, Vec3::ZERO, (size * 0.10, size), life, color)
        });
    }
    /// Scintille a ventaglio: cadono e si fermano come limatura.
    pub fn sparks(&mut self, at: Vec3, dir: Vec3, n: usize, speed: f32, wild: f32, color: Vec4) {
        for _ in 0..n {
            let vel = dir * speed * (0.35 + 0.75 * self.r()) + self.any() * wild * self.r();
            // una su sei è un granello grosso, che vola, rimbalza e si spegne tardi
            let big = self.r() < 0.16;
            let (size, life) = (0.006 + 0.008 * self.r(), 0.14 + 0.42 * self.r().powi(2));
            let (size, life) = if big { (size * 1.5, life + 0.7) } else { (size, life) };
            let m = Self::plain(Kind::Spark, at, vel, (size, size * 0.4), life, color);
            self.add(Mote { lay: Lay::Along(0.028), drag: 2.4, fall: 9.0, ..m });
        }
    }
    /// Braci che salgono piano e si spengono.
    pub fn embers(&mut self, at: Vec3, wide: f32, n: usize, up: f32, color: Vec4) {
        for _ in 0..n {
            let off = self.s() * wide;
            let vel = self.s() * 0.9 + Vec3::Y * up * (0.3 + 0.9 * self.r());
            let (size, life) = (0.008 + 0.010 * self.r(), 0.7 + 1.5 * self.r());
            let m = Self::plain(Kind::Spark, at + off.with_y(off.y.abs() * 0.4), vel, (size, size * 0.5), life, color);
            self.add(Mote { lay: Lay::Along(0.030), drag: 0.9, fall: -0.4, ..m });
        }
    }
    /// Braci minute attorno alle mani di chi guarda: quelle grandi, a mezzo metro dagli occhi, sembrano mattoni.
    pub fn motes(&mut self, at: Vec3, color: Vec4) {
        let vel = self.s() * 0.35 + Vec3::Y * (0.25 + 0.6 * self.r());
        let (size, life) = (0.0022 + 0.0022 * self.r(), 0.35 + 0.6 * self.r());
        let m = Self::plain(Kind::Spark, at + self.s() * 0.07, vel, (size, size * 0.4), life, color);
        self.add(Mote { lay: Lay::Along(0.012), drag: 0.9, fall: -0.3, ..m });
    }
    /// Sangue: gocce pesanti che dove cadono lasciano la macchia, dentro una nuvola fine.
    pub fn blood(&mut self, at: Vec3, dir: Vec3, n: usize, speed: f32, color: Vec4) {
        for _ in 0..n {
            let vel = dir * speed * (0.25 + 0.85 * self.r()) + self.any() * speed * 0.32 + Vec3::Y * 0.9;
            let size = 0.010 + 0.034 * self.r().powi(3);
            let m = Self::plain(Kind::Drop, at, vel, (size, size * 0.8), 1.6, color);
            self.add(Mote { lay: Lay::Along(0.020), drag: 0.7, fall: 12.0, ..m });
        }
        for _ in 0..n.div_ceil(9) {
            let (vel, size) = (dir * speed * 0.30 + self.s() * 0.5, 0.13 + 0.18 * self.r());
            let life = 0.16 + 0.18 * self.r();
            self.smoke(at, vel, size, life, (color.truncate() * 1.1).extend(0.55));
        }
    }
    pub fn stamp(&mut self, kind: Kind, at: Vec3, n: Vec3, size: f32, life: f32, color: Vec4) {
        let lift = 0.012 + 0.008 * self.r();
        let m = Self::plain(kind, at + n * lift, Vec3::ZERO, (size * 0.55, size), life, color);
        self.add(Mote { lay: Lay::Flat(n), ..m });
    }
    /// Un raggio che resta un istante e si assottiglia.
    pub fn trace(&mut self, kind: Kind, a: Vec3, b: Vec3, r: f32, life: f32, color: Vec4) {
        let d = b - a;
        // la velocità qui dice solo verso e lunghezza: non si muove
        let m = Self::plain(kind, (a + b) * 0.5, d, (r, r * 0.35), life, color);
        self.add(Mote { lay: Lay::Along(-1.0), heat: d.length() / r.max(0.001), ..m });
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct Sheet {
    /// Inchiostro degli orli.
    #[uniform(0)]
    pub ink: Vec4,
    /// Verso il sole, il suo colore, la luce del cielo: li tiene aggiornati `volume::show`.
    #[uniform(0)]
    pub sun: Vec4,
    #[uniform(0)]
    pub gold: Vec4,
    #[uniform(0)]
    pub air: Vec4,
    /// La trama delle gobbe.
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub billow: Handle<Image>,
}
const CARD: MeshVertexAttribute = MeshVertexAttribute::new("Card", 77_120_001, VertexFormat::Float32x4);
const MORE: MeshVertexAttribute = MeshVertexAttribute::new("More", 77_120_002, VertexFormat::Float32x4);
impl Material for Sheet {
    fn vertex_shader() -> ShaderRef {
        "embedded://purgers/view/burst.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/burst.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        desc.primitive.cull_mode = None;
        desc.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(1),
            CARD.at_shader_location(2),
            MORE.at_shader_location(3),
        ])?];
        Ok(())
    }
}

#[derive(Component)]
pub struct Paper;
pub fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sheets: ResMut<Assets<Sheet>>,
    billow: Res<super::volume::Billow>,
) {
    let mesh = meshes.add(sheet(&[], Vec3::ZERO));
    let look = sheets.add(Sheet { ink: vec4(0.010, 0.007, 0.010, 1.0), billow: billow.0.clone(), ..default() });
    cmd.spawn((
        Paper,
        Mesh3d(mesh),
        MeshMaterial3d(look),
        NotShadowCaster,
        NoFrustumCulling,
        super::style::Bare,
        Transform::default(),
    ));
    let mut cloud = Cloud { seed: 77, ..default() };
    cloud.air.wind = vec3(0.75, 0.0, 0.35);
    cmd.insert_resource(cloud);
}

/// Un foglietto pronto da scrivere nella mesh, con l'altezza del terreno sotto.
struct Quad(Card, f32);
fn sheet(quads: &[Quad], eye: Vec3) -> Mesh {
    // la misura cresce a scatti, così la scheda video riusa lo stesso spazio
    let room = quads.len().max(64).next_power_of_two();
    let (mut pos, mut col) = (Vec::with_capacity(room * 4), Vec::with_capacity(room * 4));
    let (mut card, mut more) = (Vec::with_capacity(room * 4), Vec::with_capacity(room * 4));
    for Quad(c, floor) in quads {
        for (u, v) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((c.at + c.x * u + c.y * v).to_array());
            col.push(c.color.to_array());
            card.push([u, v, c.kind as u8 as f32, c.age]);
            more.push([c.seed, c.heat, *floor, 0.0]);
        }
    }
    pos.resize(room * 4, eye.to_array());
    col.resize(room * 4, [0.0; 4]);
    card.resize(room * 4, [0.0; 4]);
    more.resize(room * 4, [0.0; 4]);
    let idx = (0..room as u32).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|i| k * 4 + i)).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::Float32x4(col))
        .with_inserted_attribute(CARD, VertexAttributeValues::Float32x4(card))
        .with_inserted_attribute(MORE, VertexAttributeValues::Float32x4(more))
        .with_inserted_indices(Indices::U32(idx))
}

fn step(motes: &mut Vec<Mote>, soil: &Soil, dt: f32) -> Vec<(Vec3, f32, Vec4)> {
    let mut stains = vec![];
    motes.retain_mut(|m| {
        m.age += dt;
        if m.age >= m.life {
            return false;
        }
        if m.vel == Vec3::ZERO && m.fall == 0.0 || matches!(m.lay, Lay::Along(s) if s < 0.0) {
            return true;
        }
        m.vel.y -= m.fall * dt;
        m.vel *= (-m.drag * dt).exp();
        m.at += m.vel * dt;
        match m.kind {
            Kind::Drop => {
                let y = soil.at(m.at);
                if m.at.y < y {
                    // le gocce fini si perdono, le grosse macchiano
                    if m.size.0 > 0.017 {
                        stains.push((m.at.with_y(y), m.size.0 * (4.0 + 5.0 * m.seed), m.color));
                    }
                    return false;
                }
            }
            Kind::Spark if m.fall > 0.0 => {
                let y = soil.at(m.at) + 0.01;
                if m.at.y < y {
                    m.at.y = y;
                    m.vel = vec3(m.vel.x * 0.6, m.vel.y.abs() * 0.42, m.vel.z * 0.6);
                }
            }
            Kind::Smoke => m.at.y = m.at.y.max(soil.at(m.at) + 0.05),
            _ => {}
        }
        true
    });
    stains
}

/// Fa vivere i foglietti e rifà la mesh. Va dopo tutti quelli che ne aggiungono.
pub fn weave(
    time: Res<Time>,
    view: Res<View>,
    look: Res<Look>,
    mut cloud: ResMut<Cloud>,
    mut meshes: ResMut<Assets<Mesh>>,
    paper: Single<&Mesh3d, With<Paper>>,
    lights: Query<(&PointLight, &Transform), With<super::fx::Flash>>,
) {
    let clock = std::time::Instant::now();
    let cloud = &mut *cloud;
    if std::mem::replace(&mut cloud.epoch, view.epoch) != view.epoch {
        cloud.motes.clear();
        cloud.air.clear();
    }
    let soil = &view.sim.soil;
    for (p, size, color) in step(&mut cloud.motes, soil, time.delta_secs().min(0.05)) {
        cloud.stamp(Kind::Splat, p, soil.normal(p), size, 16.0 + 8.0 * cloud.seed as f32 / u32::MAX as f32, color);
    }
    cloud.air.step(soil, time.delta_secs().min(0.05));
    let eye = look.view();
    let (cam, right, up) = (eye.translation, *eye.right(), *eye.up());
    let ahead = *eye.forward();
    let lit: Vec<(Vec3, Vec3)> = lights
        .iter()
        .map(|(l, t)| {
            let c = l.color.to_linear();
            (t.translation, vec3(c.red, c.green, c.blue) * l.intensity * 1.1e-6)
        })
        .collect();
    let foggy = cloud.air.busy();
    let mut quads: Vec<(f32, Quad)> = Vec::with_capacity(cloud.motes.len() + cloud.cards.len());
    for m in &cloud.motes {
        let to = m.at - cam;
        let deep = to.dot(ahead);
        let long = matches!(m.lay, Lay::Along(s) if s < 0.0);
        if deep < -m.size.1 && !long || deep > 90.0 {
            continue;
        }
        // chi sta dentro o dietro una nuvola con un volume si vede quanto lei lascia passare
        let through = if foggy && !Cloud::stain(m.kind) { cloud.air.clear_to(cam, m.at) } else { 1.0 };
        if through < 0.03 {
            continue;
        }
        let k = m.age / m.life;
        let mut size = m.size.0 + (m.size.1 - m.size.0) * (1.0 - (1.0 - k).powi(3));
        let mut color = m.color;
        let (x, y) = match m.lay {
            Lay::Face => (right * size, up * size),
            Lay::Flat(n) => {
                if Cloud::stain(m.kind) {
                    // si spande in un attimo e poi resta
                    size = m.size.1 * (0.55 + 0.45 * (m.age * 9.0).min(1.0));
                }
                let a = n.any_orthonormal_vector();
                let turn = Quat::from_axis_angle(n, m.seed * std::f32::consts::TAU);
                (turn * a * size, turn * n.cross(a) * size)
            }
            Lay::Along(s) => {
                let d = m.vel.normalize_or(Vec3::Y);
                let side = d.cross(to).normalize_or(right);
                if long {
                    (m.vel * 0.5, side * size)
                } else {
                    // mai più corta che larga, e mai sotto il mezzo pixel, o sfarfalla
                    let thick = size.max(to.length() * 0.0011);
                    // una penna è lunga e stretta
                    let slim = if m.kind == Kind::Wing { 0.42 } else { 1.0 };
                    (d * (m.vel.length() * s * 0.5 + thick), side * thick * slim)
                }
            }
        };
        if matches!(m.kind, Kind::Smoke | Kind::Drop | Kind::Splat) {
            // gli scoppi illuminano il loro fumo
            let near = |a: Vec3, (p, c): &(Vec3, Vec3)| a + *c / (0.6 + p.distance_squared(m.at));
            let glow = lit.iter().fold(Vec3::ZERO, near).min(Vec3::splat(2.5));
            color = (color.truncate() * (Vec3::ONE + glow * 2.0)).extend(color.w);
        }
        if m.kind == Kind::Smoke {
            color.w *= look.veil(m.at);
        }
        if through < 1.0 {
            if matches!(m.kind, Kind::Spark | Kind::Glow | Kind::Star | Kind::Flare | Kind::Beam | Kind::Ring) {
                color *= through;
            } else {
                color.w *= through;
            }
        }
        let floor = if matches!(m.kind, Kind::Smoke | Kind::Fire | Kind::Glow) { soil.at(m.at) } else { -999.0 };
        let c = Card { kind: m.kind, at: m.at, x, y, color, age: k, heat: m.heat, seed: m.seed };
        // le macchie stanno sotto a tutto il resto
        quads.push((if Cloud::stain(m.kind) { deep + 500.0 } else { deep }, Quad(c, floor)));
    }
    quads.extend(cloud.cards.drain(..).map(|c| ((c.at - cam).dot(ahead), Quad(c, -999.0))));
    // dal più lontano al più vicino, che si sovrappongano nel verso giusto
    quads.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let all = quads.len();
    if quads.len() > MOST {
        quads.drain(..quads.len() - MOST);
    }
    let quads: Vec<Quad> = quads.into_iter().map(|q| q.1).collect();
    _ = meshes.insert(&paper.0, sheet(&quads, cam));
    if super::prova::tally() {
        eprintln!("fogli {all} in {:.2} ms, luci {}", clock.elapsed().as_secs_f32() * 1e3, lit.len());
    }
}

#[test]
fn le_gocce_macchiano_e_le_macchie_non_crescono_senza_fine() {
    let mut c = Cloud::default();
    let soil = Soil::default();
    for _ in 0..40 {
        c.blood(Vec3::Y, Vec3::Y, 60, 4.0, Vec4::ONE);
        for _ in 0..60 {
            for (p, size, color) in step(&mut c.motes, &soil, 1.0 / 60.0) {
                c.stamp(Kind::Splat, p, Vec3::Y, size, 20.0, color);
            }
        }
    }
    let stains = c.motes.iter().filter(|m| Cloud::stain(m.kind)).count();
    assert!(stains > 50 && stains <= STAINS, "{stains}");
    assert!(c.motes.len() <= MOST);
}
