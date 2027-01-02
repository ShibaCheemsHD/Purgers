//! Materiali: un solo materiale di Bevy, con tabella dei colori e trame calcolate all'avvio.
use bevy::render::storage::ShaderBuffer;
use crate::sim::voxel::mat;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MaterialPipeline,
    MaterialPipelineKey,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, ColorWrites, Extent3d, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use std::f32::consts::TAU;

pub const GROUND: u8 = 20;
/// Sasso naturale, senza mattoni.
pub const ROCK: u8 = 21;
pub const ROWS: usize = 79;

pub type Skin = ExtendedMaterial<StandardMaterial, Surface>;

#[derive(ShaderType, Clone, Copy, PartialEq, Debug, Default, Reflect)]
pub struct Row {
    /// Colore; w ruvidezza.
    color: Vec4,
    /// Colore negli incavi e nello sporco; w metallo.
    dirt: Vec4,
    /// Luce propria.
    glow: Vec4,
    /// x trama, y ripetizioni al metro, z rilievo, w bordi consumati.
    detail: Vec4,
    /// Tinta dell'ombra più fonda e della luce piena: la scala di colori passa per `color`.
    deep: Vec4,
    high: Vec4,
}
/// Con quali pezzi si compila lo shader della pelle: ognuno è un ramo che la scheda video non deve nemmeno leggere.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Reflect)]
pub struct Ways(pub u16);
impl Ways {
    /// Solo lo stile del gioco, senza quelli di confronto.
    pub const OURS: u16 = 1;
    /// Meno trame e luce più semplice, per le schede video deboli.
    pub const LEAN: u16 = 2;
    /// Per la scena `pesi`: un colore solo, e tutto tranne la luce.
    pub const BARE: u16 = 4;
    pub const DARK: u16 = 8;
    /// Il paesaggio lontano: nessuna trama, solo tinte.
    pub const AFAR: u16 = 16;
    /// Laggiù si cercano anche le ombre lunghe: non sulle schede deboli.
    pub const LONG: u16 = 32;
    /// Per la scena `pesi`: il terreno e la luce coi conti di prima, per vedere quanto si è guadagnato.
    pub const OLD_SOIL: u16 = 64;
    pub const OLD_LIGHT: u16 = 128;
    /// Il grado di realismo scelto da Marco, `model::real() == 2`: gli altri servono solo ai confronti.
    pub const REAL: u16 = 256;
    /// La pelle dei nidi e del terreno: la carne dei nemici lì non c'è.
    pub const LAIR: u16 = 512;
    /// Il solo terreno: terra, roccia e la carne dei nidi. Niente di ciò che riguarda muri, alberi, metalli e creature.
    pub const SOIL: u16 = 1024;
    const DEFS: [(u16, &str); 11] = [(Self::REAL, "VERA"), (Self::LAIR, "TANA"), (Self::SOIL, "SUOLO"), (Self::OLD_SOIL, "TERRA_PRIMA"), (Self::OLD_LIGHT, "LUCE_PRIMA"), (Self::LONG, "OMBRE"), (Self::AFAR, "LONTANO"), (Self::OURS, "TURNO"), (Self::LEAN, "SEMPLICE"), (Self::BARE, "NUDA"), (Self::DARK, "SPENTA")];
}
impl From<&Surface> for Ways {
    fn from(s: &Surface) -> Ways {
        s.ways
    }
}
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
#[bind_group_data(Ways)]
pub struct Surface {
    pub ways: Ways,
    #[uniform(100)]
    table: [Row; ROWS],
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    grain: Handle<Image>,
    /// Luce e tempo (`Mood`). Sta in un posto a parte come le botte: col cielo che cambia si riscrive due volte al secondo, e dal
    /// materiale farebbe rimandare alla scheda video tutta la scena.
    #[storage(103, read_only, visibility(vertex, fragment))]
    pub mood: Handle<ShaderBuffer>,
    #[storage(104, read_only, visibility(vertex, fragment))]
    pub dents: Handle<ShaderBuffer>,
    /// Di che cosa è fatto il terreno, casella per casella: solo per le zone.
    #[texture(105)]
    pub paint: Option<Handle<Image>>,
    /// Dove e quanto le piante sono piegate da chi passa (vedi `wake.rs`).
    #[texture(106)]
    #[sampler(107)]
    pub wake: Handle<Image>,
    /// Le trame del terreno (vedi `ground.rs`), poi quelle di muri, legno e carne (`wall.rs`): due strati ciascuna.
    #[texture(108, dimension = "2d_array")]
    pub floor: Handle<Image>,
    /// Perché la terra è fatta così: umido, roccia, calpestato, fertile (vedi `erode.rs`).
    #[texture(111)]
    pub cause: Option<Handle<Image>>,
    /// La quota del terreno, e che cosa c'è vicino a ogni punto (vedi `land.rs` e `sim/foot.rs`).
    #[texture(112)]
    pub land: Option<Handle<Image>>,
    #[texture(113)]
    pub foot: Option<Handle<Image>>,
}
/// Le caselle del terreno come immagine: materia e verso dei solchi.
pub fn map(paint: &[[u8; 2]]) -> Image {
    let n = crate::sim::soil::PATCHES as u32;
    let size = Extent3d { width: n, height: n, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rg8Unorm, super::mesh::usage());
    img.data = Some(paint.as_flattened().to_vec());
    img
}
/// La mappa delle cause come immagine, un punto al metro.
pub fn causes(cause: &[[u8; 4]]) -> Image {
    let n = crate::sim::erode::CAUSES as u32;
    let size = Extent3d { width: n, height: n, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, super::mesh::usage());
    img.data = Some(cause.as_flattened().to_vec());
    img
}
/// Come lo stile tratta luce e trame; i campi sono spiegati in skin.wesl.
#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct Mood {
    pub dial: Vec4,
    pub shade: Vec4,
    pub lit: Vec4,
    /// x quanto tira il vento, y quanto è bagnato, zw verso dove va il vento.
    pub air: Vec4,
}
pub const MOOD: Handle<ShaderBuffer> = bevy::asset::uuid_handle!("7c1f3a52-6a0e-4d7b-9a57-0d1f6be0a122");
impl Mood {
    pub fn sheet(&self) -> ShaderBuffer {
        ShaderBuffer::new([self.dial, self.shade, self.lit, self.air].map(|v| v.to_array()).to_vec(), default())
    }
}
impl Surface {
    /// Cambia tavolozza tenendo le trame. Con `only` tutto diventa di quella materia sola.
    fn wear(&mut self, style: usize, only: Option<u8>) {
        self.table = std::array::from_fn(|m| row(only.unwrap_or(m as u8), style));
    }
    /// Veste un materiale, e lo tocca solo se la tavolozza cambia davvero: toccarlo rimanda alla scheda video ogni cosa che lo porta.
    pub fn dress(skins: &mut Assets<Skin>, h: &Handle<Skin>, style: usize, only: Option<u8>, more: fn(&mut Surface)) {
        let Some(old) = skins.get(h) else { return };
        let mut new = old.extension.clone();
        new.wear(style, only);
        more(&mut new);
        if new.table != old.extension.table
            && let Some(mut m) = skins.get_mut(h)
        {
            m.extension.table = new.table;
        }
    }
    /// La carne della creatura enorme: il muscolo è bruno rosso, il tendine quasi bianco, e dentro è tutto più scuro dei
    /// nemici.
    pub fn colossal(&mut self) {
        self.dim();
        if crate::sim::model::real() < 2 {
            return;
        }
        for (m, color, dirt) in [
            (mat::MUSCLE, 0x8e4437, 0x260a08),
            (mat::MUSCLE_Z, 0x8e4437, 0x260a08),
            (mat::FLESH, 0x74382f, 0x1e0a08),
            (mat::SINEW, 0xa88470, 0x4a2620),
            (mat::MAW, 0x4a2422, 0x0a0304),
            (mat::FILTH, 0x5c3226, 0x180806),
            (mat::VEIN, 0x5a1a2c, 0x1c0606),
        ] {
            let r = &mut self.table[m as usize];
            r.color = lin(color).extend(r.color.w);
            r.dirt = lin(dirt).extend(r.dirt.w);
        }
    }
    /// Se è la pelle dei nidi (`dim`).
    pub fn lair(&self) -> bool {
        self.table[mat::FLESH as usize].deep.w > 0.5
    }
    /// La carne dei nidi: rossa, ma sangue secco. Le luci si fermano al cremisi: l'arancio acceso è solo di nemici e gole.
    pub fn dim(&mut self) {
        // le vene e le chiazze di skin.wesl sono dei nemici: i nidi restano com'erano
        self.table[mat::FLESH as usize].deep.w = 1.0;
        if crate::sim::model::real() >= 2 {
            // carne vera al buio: rossa ancora, ma verso il bruno, e i tendini color grasso
            let raw = (0x4e1512, 0x180705);
            for (m, (color, dirt)) in [
                (mat::FLESH, raw),
                (mat::MUSCLE, (0x561b14, 0x1a0806)),
                (mat::MUSCLE_Z, (0x561b14, 0x1a0806)),
                (mat::MAW, (0x26090a, 0x080303)),
                (mat::SINEW, (0x7a5846, 0x33190f)),
                (mat::FILTH, (0x3e100d, 0x160605)),
                (mat::VEIN, (0x64140c, 0x1c0604)),
            ] {
                let r = &mut self.table[m as usize];
                r.color = lin(color).extend(r.color.w);
                r.dirt = lin(dirt).extend(r.dirt.w);
                if m == mat::VEIN {
                    r.glow = (lin(color) * 0.3).extend(0.0);
                }
            }
            return;
        }
        let raw = (0x5c0e14, 0x180406, 0x1c0424, 0xb02a30);
        for (m, (color, dirt, deep, high)) in [
            (mat::FLESH, raw),
            (mat::MUSCLE, raw),
            (mat::MUSCLE_Z, raw),
            (mat::MAW, (0x26080c, 0x080203, 0x100420, 0x742030)),
            (mat::SINEW, (0x8a5c50, 0x34100f, 0x3a1238, 0xd49a80)),
            (mat::FILTH, (0x4a0c10, 0x1a0405, 0x180420, 0x942426)),
            // le arterie portano alle gole: si devono vedere, ma non sembrare un nemico
            (mat::VEIN, (0x6c100c, 0x1c0404, 0x240428, 0xc03a20)),
        ] {
            let r = &mut self.table[m as usize];
            r.color = lin(color).extend(r.color.w);
            r.dirt = lin(dirt).extend(r.dirt.w);
            r.deep = lin(deep).extend(0.0);
            r.high = lin(high).extend(0.0);
            if m == mat::VEIN {
                r.glow = (lin(color) * 0.3).extend(0.0);
            }
        }
    }
}
impl Surface {
    /// Tutto di un colore solo che brilla da sé: il telo da togliere dietro i pezzi dell'interfaccia.
    pub fn flood(&mut self, glow: Vec3) {
        let detail = vec4(METAL, 1.0, 0.0, 0.0);
        let black = glow.extend(1.0);
        self.table = [Row { color: black, dirt: Vec4::ZERO, glow: (glow * 0.35).extend(0.0), detail, deep: Vec4::ZERO, high: black }; ROWS];
    }
}
impl MaterialExtension for Surface {
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://purgers/view/early.wesl".into()
    }
    fn vertex_shader() -> ShaderRef {
        "embedded://purgers/view/skin.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/skin.wesl".into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut desc.fragment {
            let on = Ways::DEFS.iter().filter(|d| key.bind_group_data.0 & d.0 != 0);
            f.shader_defs.extend(on.map(|d| d.1.into()));
        }
        Ok(())
    }
}

// trame, nell'ordine in cui stanno nell'immagine
const BONE: f32 = 0.0;
const FLESH: f32 = 1.0;
const ROCK_TEX: f32 = 2.0;
const METAL: f32 = 3.0;
const CLOTH: f32 = 4.0;
const SAND: f32 = 5.0;
const HIDE: f32 = 6.0;
const TIMBER: f32 = 7.0;
const FIBRE: f32 = 8.0;
const LAYERS: u32 = 9;

fn lin(hex: u32) -> Vec3 {
    let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear();
    vec3(c.red, c.green, c.blue)
}
fn row(m: u8, style: usize) -> Row {
    // colore, sporco, ruvidezza, metallo, luce, trama, ripetizioni, rilievo, bordi consumati
    let (c, d, rough, metal, glow, tex, rep, bump, edge) = match m {
        mat::PLATE => (0x867a68, 0x1f1813, 0.55, 0.0, 0.0, BONE, 1.9, 1.5, 0.55),
        mat::BONE => (0xb3a68a, 0x3a261a, 0.40, 0.0, 0.0, BONE, 3.0, 0.7, 0.4),
        mat::TAR => (0x201a1d, 0x070506, 0.40, 0.0, 0.0, HIDE, 2.6, 1.3, 0.0),
        mat::FLESH => (0x6a1214, 0x1c0406, 0.20, 0.0, 0.0, FLESH, 2.4, 1.3, 0.1),
        mat::MUSCLE | mat::MUSCLE_Z => (0x5e1a18, 0x180406, 0.30, 0.0, 0.0, FIBRE, 2.0, 1.6, 0.10),
        mat::SINEW => (0x9c7a68, 0x3a1412, 0.32, 0.0, 0.0, FIBRE, 2.6, 0.9, 0.2),
        mat::TUMOR => (0x9a5a4e, 0x3c1418, 0.16, 0.0, 0.0, FLESH, 2.8, 1.2, 0.0),
        mat::BILE => (0x7cb41a, 0x2a4a08, 0.06, 0.0, 0.7, FLESH, 2.4, 0.5, 0.0),
        mat::PHLEGM => (0xb4a6cc, 0x5a4a74, 0.06, 0.0, 0.12, FLESH, 2.0, 0.5, 0.0),
        mat::MAW => (0x2a0a0c, 0x080203, 0.25, 0.0, 0.0, FLESH, 4.0, 1.2, 0.0),
        mat::HEART => (0xffb800, 0x8a1c06, 0.12, 0.0, 0.45, FLESH, 4.0, 0.5, 0.0),
        mat::GLUE => (0x6b4a1c, 0x1c1006, 0.10, 0.0, 0.0, FLESH, 1.6, 0.6, 0.0),
        mat::EYE => (0x2a0202, 0x120101, 0.08, 0.0, 5.0, METAL, 1.0, 0.1, 0.0),
        mat::STONE | mat::STONE_B | mat::MORTAR => (0x77736b, 0x282624, 0.92, 0.0, 0.0, ROCK_TEX, 0.9, 1.5, 0.35),
        mat::SAIL => (0xb0705a, 0x5a2420, 0.46, 0.0, 0.42, HIDE, 1.6, 0.5, 0.1),
        mat::ASHLAR => (0x9a8a6e, 0x38302a, 0.92, 0.0, 0.0, ROCK_TEX, 0.9, 1.2, 0.35),
        mat::SUIT => (0x1f3a40, 0x0a1214, 0.86, 0.0, 0.0, CLOTH, 6.0, 0.8, 0.15),
        mat::ARMOR => (0xa9a69c, 0x2e2822, 0.40, 0.25, 0.0, METAL, 2.0, 0.3, 0.5),
        mat::STRIPE => (0xa8501a, 0x2a1408, 0.46, 0.15, 0.0, METAL, 2.2, 0.8, 0.6),
        mat::LEATHER => (0x4a2e1c, 0x140b06, 0.62, 0.0, 0.0, HIDE, 5.0, 0.6, 0.3),
        mat::STEEL => (0x8d9296, 0x26211d, 0.33, 0.95, 0.0, METAL, 2.4, 0.35, 0.5),
        mat::HALO => (0xffb060, 0xc07020, 0.4, 0.0, 6.0, METAL, 2.0, 0.2, 0.0),
        mat::VISOR => (0xff9a40, 0x702808, 0.08, 0.0, 5.0, METAL, 1.0, 0.1, 0.0),
        mat::EARTH => (0x9c7f58, 0x5a4630, 0.96, 0.0, 0.0, SAND, 1.3, 0.8, 0.0),
        mat::CONCRETE => (0x8b8d8c, 0x3a3a38, 0.90, 0.0, 0.0, ROCK_TEX, 1.7, 0.9, 0.3),
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM => (0x766049, 0x2a1c12, 0.78, 0.0, 0.0, TIMBER, 1.5, 1.2, 0.35),
        mat::GLASS => (0xb8d4cc, 0x6f8f88, 0.08, 0.0, 0.0, METAL, 1.0, 0.1, 0.4),
        mat::IRON => (0x9aa0a6, 0x5a4030, 0.40, 0.60, 0.0, METAL, 0.8, 0.5, 0.5),
        mat::COAL => (0x141210, 0x050404, 0.95, 0.0, 0.0, ROCK_TEX, 3.0, 1.4, 0.0),
        mat::EMBER => (0x1c1410, 0x080504, 0.90, 0.0, 5.0, FLESH, 2.6, 1.0, 0.0),
        mat::SCORCH => (0x2b231d, 0x0a0706, 0.88, 0.0, 0.0, BONE, 2.6, 1.7, 0.25),
        mat::FILTH => (0x661313, 0x260607, 0.42, 0.0, 0.0, FLESH, 0.9, 0.9, 0.0),
        mat::VEIN => (0x5e100e, 0x1c0404, 0.34, 0.0, 0.5, FLESH, 1.4, 1.0, 0.0),
        mat::CRUST => (0x4a3a34, 0x140c0c, 0.90, 0.0, 0.0, HIDE, 0.7, 1.7, 0.25),
        mat::SALT => (0xe9e4d8, 0x9a8f8a, 0.62, 0.0, 0.10, ROCK_TEX, 2.2, 1.1, 0.4),
        mat::FIRE => (0x3a0e04, 0x180402, 0.9, 0.0, 0.0, FLESH, 2.2, 0.6, 0.0),
        mat::CAST => (0x34403f, 0x0e0f0e, 0.50, 0.55, 0.0, METAL, 1.8, 0.8, 0.6),
        mat::BRASS => (0x9c6428, 0x2c170a, 0.36, 0.80, 0.0, METAL, 2.4, 0.4, 0.6),
        mat::HIDE => (0x74452a, 0x1e100a, 0.55, 0.0, 0.0, HIDE, 3.2, 0.9, 0.5),
        mat::GRIME => (0x33222a, 0x0c0709, 0.30, 0.0, 0.0, FLESH, 2.4, 1.3, 0.1),
        mat::WASHED => (0xa09684, 0x5a5246, 0.22, 0.0, 0.0, ROCK_TEX, 0.5, 0.35, 0.0),
        mat::BLISTER => (0xb8280c, 0x4a0a06, 0.14, 0.0, 1.5, FLESH, 2.2, 0.9, 0.0),
        mat::PAINT => (0xb84a08, 0x2c1004, 0.44, 0.20, 0.0, METAL, 1.1, 0.35, 0.6),
        mat::TAPE => (0xe8e6d6, 0x6a6452, 0.30, 0.0, 0.16, CLOTH, 5.0, 0.3, 0.2),
        mat::PLASTER => (0xc88a44, 0x5a3420, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::PLASTER_B => (0xbc6a4c, 0x542a24, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::PLASTER_C => (0xc9bd9c, 0x5c4c3c, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::PLASTER_D => (0x9c9a74, 0x4a4836, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::PLASTER_E => (0xa04a34, 0x481e1a, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::PLASTER_F => (0xd0ac64, 0x604430, 0.92, 0.0, 0.0, ROCK_TEX, 0.8, 0.6, 0.25),
        mat::GREEN => (0x4c6a4c, 0x1c2a1e, 0.74, 0.0, 0.0, TIMBER, 1.5, 0.9, 0.35),
        mat::BLUE => (0x567482, 0x1e2c34, 0.74, 0.0, 0.0, TIMBER, 1.5, 0.9, 0.35),
        mat::TILE => (0xb04c28, 0x4a1a16, 0.80, 0.0, 0.0, ROCK_TEX, 2.0, 0.7, 0.35),
        mat::LEAF => (0x66782a, 0x283414, 0.85, 0.0, 0.0, HIDE, 1.6, 1.4, 0.15),
        mat::LEAF_B => (0x3c5a30, 0x14241c, 0.85, 0.0, 0.0, FIBRE, 1.4, 1.4, 0.15),
        mat::LEAF_C => (0x9c6a22, 0x40221a, 0.88, 0.0, 0.0, HIDE, 1.6, 1.4, 0.15),
        mat::HAY => (0xd0a044, 0x6a4420, 0.95, 0.0, 0.0, FIBRE, 2.2, 1.2, 0.2),
        mat::WHEAT => (0xdca638, 0x7a4c1c, 0.95, 0.0, 0.0, FIBRE, 3.0, 0.4, 0.0),
        mat::STALK => (0x6c8030, 0x2c3a18, 0.95, 0.0, 0.0, FIBRE, 3.0, 0.4, 0.0),
        mat::PETAL => (0xf2aa14, 0x8a4410, 0.90, 0.0, 0.0, FIBRE, 3.0, 0.3, 0.0),
        mat::TRACK => (0xb0936a, 0x5a4634, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        mat::PLOW => (0x7a5236, 0x38221c, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        mat::LITTER => (0x86562c, 0x3a2018, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        mat::COBBLE => (0x8c7e6c, 0x3a302c, 0.80, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        mat::GRASS => (0x747e3a, 0x343c1c, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        mat::WATER => (0x3a5a52, 0x12201e, 0.06, 0.0, 0.0, SAND, 0.55, 0.0, 0.0),
        mat::ASH => (0x4a3a31, 0x1c1411, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        ROCK => (0x6b645a, 0x2a2622, 0.93, 0.0, 0.0, ROCK_TEX, 1.6, 1.5, 0.3),
        GROUND => (0x6a645b, 0x39342f, 0.95, 0.0, 0.0, SAND, 0.55, 1.0, 0.0),
        _ => (0x17181a, 0x050505, 0.55, 0.0, 0.0, CLOTH, 5.0, 0.5, 0.2),
    };
    let (c, d) = super::style::tint(m, style).unwrap_or((c, d));
    let (c, d) = natural(m).filter(|_| style == super::style::INKED && crate::sim::model::real() >= 2).unwrap_or((c, d));
    let hue = match m {
        mat::HEART => vec3(1.0, 0.52, 0.01),
        mat::EYE => vec3(1.0, 0.13, 0.02),
        mat::BLISTER => vec3(1.0, 0.17, 0.02),
        mat::EMBER => vec3(1.0, 0.24, 0.03),
        _ => lin(c),
    };
    let (deep, high) = ramp(m);
    Row {
        color: lin(c).extend(rough),
        dirt: lin(d).extend(metal),
        glow: (hue * glow).extend(0.0),
        detail: vec4(tex, rep, bump, edge),
        deep: lin(deep).extend(0.0),
        high: lin(high).extend(0.0),
    }
}
/// I colori delle cose vere, per il campione realista: meno accesi, e lo sporco è terra e non inchiostro.
fn natural(m: u8) -> Option<(u32, u32)> {
    Some(match m {
        mat::FLESH => (0x4a1614, 0x180606),
        mat::TUMOR => (0x94604e, 0x44201c),
        mat::MUSCLE | mat::MUSCLE_Z => (0x54302a, 0x1c0c0a),
        mat::SINEW => (0x84594a, 0x401c16),
        mat::SAIL => (0xa86852, 0x5a2822),
        mat::PLATE | mat::BONE => (0xa89878, 0x46331f),
        mat::STONE | mat::STONE_B | mat::MORTAR => (0x8c8170, 0x38312a),
        mat::CONCRETE => (0x9c968a, 0x48433a),
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z => (0x6e5c48, 0x261c14),
        mat::PLASTER => (0xb29668, 0x5c4a36),
        mat::PLASTER_B => (0xb98262, 0x5e3e2e),
        mat::PLASTER_C => (0xcbbfa4, 0x6a6050),
        mat::PLASTER_D => (0x9a9a7c, 0x4e4c3c),
        mat::PLASTER_E => (0x9c5844, 0x4c2a22),
        mat::PLASTER_F => (0xc4ac7c, 0x645440),
        mat::GREEN => (0x50664e, 0x20291e),
        mat::BLUE => (0x5e7480, 0x232c32),
        mat::TILE => (0xa4603f, 0x4c2c20),
        mat::CRUST => (0x5e463a, 0x241a16),
        mat::LEAF => (0x62702f, 0x222c14),
        mat::LEAF_B => (0x475a2a, 0x1a2612),
        mat::LEAF_C => (0x8c6c36, 0x3a2a18),
        mat::CAST => (0x3c4841, 0x161b17),
        mat::STEEL => (0x7a7167, 0x26211c),
        mat::ARMOR => (0xc6b797, 0x45392a),
        mat::SUIT => (0x7c2818, 0x260d08),
        mat::PAINT => (0x7e4232, 0x2a1610),
        mat::IRON => (0x86867e, 0x3a332b),
        mat::BRASS => (0x98722f, 0x33240f),
        mat::LEATHER => (0x523420, 0x1c1009),
        mat::HIDE => (0x684a30, 0x271910),
        mat::TAPE => (0xc4b898, 0x5e503a),
        mat::GRIME => (0x4e3b28, 0x21170e),
        mat::STRIPE => (0xa47a26, 0x34260f),
        mat::GRASS => (0x66793a, 0x2c381c),
        GROUND => (0x7a7052, 0x3a3422),
        ROCK => (0x787264, 0x302c26),
        mat::EARTH => (0x8a7658, 0x46382a),
        mat::HAY => (0x9c8c68, 0x54442e),
        mat::WHEAT => (0xa88c54, 0x57432a),
        mat::STALK => (0x5a6636, 0x282e1a),
        mat::PETAL => (0xb8862c, 0x603a18),
        mat::TRACK => (0x86745a, 0x463a2c),
        mat::PLOW => (0x5a4432, 0x2a1f19),
        mat::LITTER => (0x664c34, 0x2e2119),
        mat::COBBLE => (0x7a7164, 0x37322c),
        mat::WATER => (0x3c4a42, 0x141c1a),
        mat::FILTH => (0x46120f, 0x190706),
        _ => return None,
    })
}
/// Dove finisce il colore di una materia nell'ombra e nella luce: cambia tinta, non solo chiarezza.
fn ramp(m: u8) -> (u32, u32) {
    match m {
        mat::FLESH | mat::MUSCLE | mat::MUSCLE_Z | mat::FILTH | mat::VEIN | mat::FIRE => (0x2c0636, 0xff6a3c),
        mat::TUMOR => (0x4a1648, 0xffb48c),
        mat::BILE => (0x123c1c, 0xe8ff70),
        mat::PHLEGM => (0x3a2a66, 0xfff0ff),
        mat::MAW | mat::GRIME | mat::TAR => (0x120428, 0x8c3a5c),
        mat::SINEW => (0x561848, 0xffd09a),
        mat::PLATE | mat::BONE | mat::SALT => (0x4c2c5c, 0xfff2c4),
        mat::BRASS | mat::GLUE | mat::STRIPE => (0x561a10, 0xffe27a),
        mat::STEEL | mat::IRON | mat::CAST => (0x12244a, 0xc4f0e4),
        mat::ARMOR | mat::TAPE | mat::WASHED | mat::GLASS => (0x34386c, 0xfff6dc),
        mat::SUIT | mat::PAINT | mat::LEATHER | mat::HIDE => (0x4a0c30, 0xffa83c),
        mat::WOOD | mat::WOOD_X | mat::WOOD_Z | mat::BEAM | mat::GREEN | mat::BLUE | mat::EARTH => (0x34122c, 0xe8b060),
        mat::CRUST => (0x260c30, 0xc8886c),
        mat::STONE | mat::STONE_B | mat::MORTAR | mat::CONCRETE | mat::ASHLAR => (0x1e2650, 0xe6d8a8),
        GROUND => (0x123c44, 0xe6cc78),
        ROCK => (0x0e2c52, 0xb8bca0),
        mat::PLASTER | mat::PLASTER_B | mat::PLASTER_E | mat::PLASTER_F => (0x4a1c3c, 0xffd68a),
        mat::PLASTER_C | mat::PLASTER_D => (0x3c3058, 0xfff2cc),
        mat::TILE => (0x3c0c30, 0xff9a50),
        mat::LEAF | mat::STALK | mat::GRASS => (0x0c2c44, 0xd0cc5c),
        mat::LEAF_B => (0x08203c, 0x8cb060),
        mat::LEAF_C | mat::LITTER => (0x360e30, 0xf0a840),
        mat::HAY | mat::WHEAT | mat::PETAL => (0x6a2a20, 0xffe884),
        mat::TRACK | mat::COBBLE => (0x342848, 0xf0d8a0),
        mat::PLOW | mat::ASH => (0x260c2c, 0xd09468),
        mat::WATER => (0x081c34, 0xd8d49c),
        _ => (0x100c2c, 0x8c8ca8),
    }
}

pub fn material(images: &mut Assets<Image>) -> Skin {
    ExtendedMaterial {
        base: StandardMaterial::default(),
        extension: Surface {
            ways: Ways::default(),
            table: std::array::from_fn(|m| row(m as u8, 0)),
            grain: images.add(textures()),
            mood: MOOD,
            dents: super::dent::NONE,
            paint: None,
            cause: None,
            land: None,
            foot: None,
            wake: images.add(super::wake::blank()),
            floor: images.add(floor()),
        },
    }
}

/// Cielo: colore secondo la direzione dello sguardo, senza luci.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct Sky {
    #[uniform(0)]
    pub dome: super::day::Dome,
    /// Nuvole, dipinte da `day.rs`.
    #[texture(1)]
    #[sampler(2)]
    pub clouds: Handle<Image>,
    /// Quelle della tappa che viene: si danno il cambio.
    #[texture(3)]
    pub spare: Handle<Image>,
    /// Le montagne in pianta e dove le tocca il sole: vedi `ranges.rs`.
    #[texture(4)]
    pub relief: Option<Handle<Image>>,
    #[texture(5)]
    pub sunlit: Option<Handle<Image>>,
}
impl Material for Sky {
    fn enable_prepass() -> bool {
        false
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/sky.wesl".into()
    }
}

/// La pelle di ciò che è rotto, uguale a quella delle strutture ma da due lati: dove una rottura toglie la faccia davanti si vede
/// il dietro dell'altra, della sua materia. Con un lato solo ci si vedrebbe il guscio del tratto, che è nero (`Ink`).
/// Non vale per tutto perché disegnare anche i rovesci costa.
pub fn both_sides(s: &Skin) -> Skin {
    let mut s = s.clone();
    (s.base.double_sided, s.base.cull_mode) = (true, None);
    s
}
/// La pelle a due lati segue quella delle strutture: stile e mappa del terreno.
pub fn follow(mut news: MessageReader<AssetEvent<Skin>>, mats: Res<super::Mats>, mut skins: ResMut<Assets<Skin>>) {
    if !news.read().any(|e| e.is_modified(&mats.4)) {
        return;
    }
    let Some(s) = skins.get(&mats.4) else { return };
    // e la segue anche il terreno, che è lei stessa senza i conti di muri, alberi, metalli e creature
    let (s, mut soil) = (both_sides(s), s.clone());
    if soil.extension.ways.0 & Ways::LAIR != 0 {
        soil.extension.ways.0 |= Ways::SOIL;
    }
    if let Some(mut m) = skins.get_mut(&mats.8) {
        *m = soil;
    }
    if let Some(mut m) = skins.get_mut(&mats.6) {
        *m = s;
    }
}

/// Tratto nero attorno a ogni oggetto.
#[derive(Asset, TypePath, AsBindGroup, Clone, PartialEq, Debug, Default)]
pub struct Ink {
    #[uniform(0)]
    pub ink: Vec4,
    /// Pixel a 900 righe sul lato in ombra e su quello in luce; quanto varia la pressione.
    #[uniform(0)]
    pub pen: Vec4,
    #[storage(1, read_only, visibility(vertex, fragment))]
    pub dents: Handle<ShaderBuffer>,
}
impl Material for Ink {
    fn enable_prepass() -> bool {
        false
    }
    fn vertex_shader() -> ShaderRef {
        "embedded://purgers/view/ink.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/ink.wesl".into()
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// Fascio di luce nell'aria.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Beam {
    #[uniform(0)]
    pub color: Vec4,
}
impl Material for Beam {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/beam.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

/// Il buio al bordo della zona: cortine e braccia d'ombra.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct Shroud {}
impl Material for Shroud {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/gloom.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

/// Fumo, fiamme, vetro, scintille: non toccano la distanza scritta nell'alfa, o il tratto li contornerebbe di nero.
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct Veil {}
impl MaterialExtension for Veil {
    fn specialize(
        _: &MaterialExtensionPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        keep_distance(desc);
        Ok(())
    }
}
pub fn keep_distance(desc: &mut RenderPipelineDescriptor) {
    for t in desc.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
        if t.format != TextureFormat::Depth32Float {
            t.write_mask = ColorWrites::COLOR;
        }
    }
}
pub type Plain = ExtendedMaterial<StandardMaterial, Veil>;
pub fn veil(base: StandardMaterial) -> Plain {
    ExtendedMaterial { base, extension: Veil {} }
}

const N: usize = 512;

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    crate::sim::voxel::hash3(IVec3::new(x, y, 0), seed)
}
/// Rumore che si ripete ogni `per` celle: la trama non ha giunture.
fn noise(p: Vec2, per: IVec2, seed: u32) -> f32 {
    let p = p * per.as_vec2();
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let i = i.as_ivec2();
    let h = |dx: i32, dy: i32| hash((i.x + dx).rem_euclid(per.x), (i.y + dy).rem_euclid(per.y), seed);
    let (a, b) = (h(0, 0) + (h(1, 0) - h(0, 0)) * f.x, h(0, 1) + (h(1, 1) - h(0, 1)) * f.x);
    a + (b - a) * f.y
}
fn fbm(p: Vec2, per: i32, oct: i32, seed: u32) -> f32 {
    let (mut v, mut a, mut sum) = (0.0f32, 1.0f32, 0.0f32);
    for k in 0..oct {
        v += a * noise(p, IVec2::splat(per << k), seed + k as u32);
        sum += a;
        a *= 0.55;
    }
    v / sum
}
/// Distanza dal punto più vicino e dal confine tra le celle.
fn cells(p: Vec2, per: i32, seed: u32) -> (f32, f32) {
    let p = p * per as f32;
    let i = p.floor().as_ivec2();
    let (mut a, mut b) = (9.0f32, 9.0f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = i + IVec2::new(dx, dy);
            let w = c.rem_euclid(IVec2::splat(per));
            let q = c.as_vec2() + vec2(hash(w.x, w.y, seed), hash(w.x, w.y, seed + 1));
            let d = p.distance(q);
            if d < a {
                (b, a) = (a, d);
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b - a)
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Altezza e tinta di una trama, 0..1.
fn pattern(layer: u32, p: Vec2) -> (f32, f32) {
    let wave = |s: u32, k: f32| p + vec2(fbm(p, 4, 3, s) - 0.5, fbm(p, 4, 3, s + 9) - 0.5) * k;
    match layer {
        // osso: crepe sottili, pori, venature nel verso della crescita
        0 => {
            let crack = step(0.0, 0.05, cells(wave(1, 0.16), 5, 20).1);
            let pore = step(0.10, 0.28, cells(p, 26, 40).0 + noise(p, IVec2::splat(9), 3) * 0.35);
            let grain = noise(wave(5, 0.05), IVec2::new(64, 7), 50);
            let big = fbm(p, 4, 5, 60);
            (0.42 * big + 0.16 * grain + 0.24 * crack + 0.18 * pore, 0.65 * big + 0.35 * grain)
        }
        // carne: fibre intrecciate e noduli lucidi
        1 => {
            let q = wave(70, 0.22);
            let fibre = 1.0 - (noise(q, IVec2::new(7, 40), 71) * 2.0 - 1.0).abs();
            let lump = 1.0 - cells(q, 9, 75).0.min(1.0);
            (0.5 * fibre + 0.3 * lump + 0.2 * fbm(p, 8, 4, 77), 0.5 * fibre + 0.5 * fbm(p, 5, 4, 78))
        }
        // pietra: scheggiature a gradini, buchi, grana
        2 => {
            let (_, e) = cells(wave(80, 0.2), 6, 81);
            let chip = step(0.0, 0.22, e);
            let pit = step(0.08, 0.30, cells(p, 19, 85).0 + noise(p, IVec2::splat(7), 86) * 0.45);
            let f = fbm(p, 4, 7, 88);
            (0.55 * f + 0.17 * chip + 0.28 * pit, 0.7 * fbm(p, 3, 5, 89) + 0.3 * f)
        }
        // metallo: graffi, ammaccature larghe
        3 => {
            let s = (0..3).map(|k| {
                let (a, b) = [(3, 150), (110, 5), (60, 71)][k as usize];
                step(0.80, 0.97, noise(wave(90 + k, 0.03), IVec2::new(a, b), 95 + k))
            });
            let dent = fbm(p, 5, 3, 99);
            (0.75 * dent + 0.25 * (1.0 - s.fold(0.0, f32::max)), fbm(p, 6, 5, 100))
        }
        // tessuto: trama e pieghe
        4 => {
            let w = (p.x * TAU * 48.0).sin() * (p.y * TAU * 48.0).sin();
            (0.35 * (w * 0.5 + 0.5) + 0.65 * fbm(wave(110, 0.2), 3, 4, 111), fbm(p, 4, 5, 112))
        }
        // sabbia: increspature, granelli, ciottoli
        5 => {
            let q = wave(120, 0.10);
            let ripple = ((q.y * 9.0 + q.x * 2.0) * TAU).sin() * 0.5 + 0.5;
            // pochi ciottoli di misura diversa, non un tappeto regolare
            let stone = 1.0 - step(0.04, 0.26, cells(p, 11, 121).0 + noise(p, IVec2::splat(6), 125) * 0.62);
            let f = fbm(p, 6, 6, 123);
            (0.42 * f + 0.16 * ripple + 0.42 * stone, 0.6 * fbm(p, 3, 6, 124) + 0.4 * noise(p, IVec2::splat(200), 126))
        }
        // legno: vena lungo y, nodi, fessure
        7 => {
            let q = wave(140, 0.05);
            let vein = noise(q, IVec2::new(46, 3), 141) * 0.6 + noise(q, IVec2::new(110, 6), 142) * 0.4;
            let split = step(0.86, 0.97, noise(wave(143, 0.03), IVec2::new(34, 2), 144));
            let knot = 1.0 - step(0.05, 0.22, cells(p, 3, 146).0);
            (
                0.75 * vein + 0.25 * (1.0 - split) - 0.2 * knot * vein,
                0.75 * vein + 0.25 * fbm(p, 3, 4, 147) - 0.35 * knot,
            )
        }
        // muscolo: fibre lunghe lungo y, raccolte in fasci, con un velo lucido a chiazze
        8 => {
            let q = wave(150, 0.10);
            let fine = noise(q, IVec2::new(90, 5), 151);
            let cord = 1.0 - (noise(q, IVec2::new(22, 2), 152) * 2.0 - 1.0).abs();
            let fat = step(0.62, 0.80, fbm(wave(153, 0.3), 5, 4, 154));
            (0.50 * cord + 0.32 * fine + 0.18 * fbm(p, 7, 4, 155), 0.38 * cord + 0.34 * fine + 0.28 * fat)
        }
        // cuoio e pelle: squame irregolari con solchi
        _ => {
            let (a, e) = cells(wave(130, 0.12), 15, 131);
            (0.55 * step(0.0, 0.25, e) + 0.2 * (1.0 - a.min(1.0)) + 0.25 * fbm(p, 6, 5, 133), fbm(p, 4, 5, 134))
        }
    }
}

/// Le trame del terreno e dei muri in una sola immagine a strati.
fn floor() -> Image {
    use super::ground::{self, bake};
    const LAYERS: usize = ground::LAYERS + super::wall::LAYERS;
    const N: usize = 1024;
    let all: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..LAYERS).map(|l| s.spawn(move || bake(l, N))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: LAYERS as u32 * 2 };
    let mut img = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, super::mesh::usage());
    img.texture_descriptor.mip_level_count = all[0].1;
    img.data = Some(all.into_iter().flat_map(|l| l.0).flatten().collect());
    img
}

/// Per ogni trama: inclinazione in x e y, altezza, tinta. Con le copie rimpicciolite per la distanza.
fn textures() -> Image {
    let layers: Vec<(Vec<u8>, u32)> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..LAYERS)
            .map(|l| {
                s.spawn(move || {
                    let at = |x: usize, y: usize| pattern(l, vec2(x as f32, y as f32) / N as f32);
                    let h: Vec<(f32, f32)> = (0..N * N).map(|i| at(i % N, i / N)).collect();
                    let g = |x: usize, y: usize| h[(y % N) * N + x % N].0;
                    let mut px: Vec<[f32; 4]> = (0..N * N)
                        .map(|i| {
                            let (x, y) = (i % N, i / N);
                            let dx = (g(x + 1, y) - g(x + N - 1, y)) * 4.0;
                            let dy = (g(x, y + 1) - g(x, y + N - 1)) * 4.0;
                            [0.5 - dx.clamp(-1.0, 1.0) * 0.5, 0.5 - dy.clamp(-1.0, 1.0) * 0.5, h[i].0, h[i].1]
                        })
                        .collect();
                    let (mut out, mut w, mut levels) = (vec![], N, 0);
                    loop {
                        out.extend(px.iter().flatten().map(|v| (v * 255.0) as u8));
                        levels += 1;
                        if w == 1 {
                            return (out, levels);
                        }
                        let k = w / 2;
                        px = (0..k * k)
                            .map(|i| {
                                let (x, y) = (i % k * 2, i / k * 2);
                                let q =
                                    [px[y * w + x], px[y * w + x + 1], px[(y + 1) * w + x], px[(y + 1) * w + x + 1]];
                                std::array::from_fn(|c| q.iter().map(|q| q[c]).sum::<f32>() / 4.0)
                            })
                            .collect();
                        w = k;
                    }
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: LAYERS };
    let mut img = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8Unorm, default());
    img.texture_descriptor.mip_level_count = layers[0].1;
    img.data = Some(layers.into_iter().flat_map(|l| l.0).collect());
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img
}
