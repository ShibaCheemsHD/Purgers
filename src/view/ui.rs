//! I pezzi con cui è fatta tutta l'interfaccia: colori, caratteri, segni, superfici, e chi le aggiorna.
//!
//! Le superfici sono pezzi veri dell'angelo, scolpiti in `forge.rs`. Ogni materia dice una cosa: smalto = si legge,
//! stola arancio = ciò che conta adesso, cuoio = il fondo, ottone e fuoco = ciò che si consuma.
use super::icons::{self, Icon, Ink};
use crate::sim::deck::{Print, Wonder};
use crate::sim::miracle::{Element, Gift, Piece, Plague};
use crate::sim::nest::Kind;
use crate::sim::{Arm, miracle::Role};
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};

pub const BONE: Color = Color::srgb(0.95, 0.91, 0.82);
/// Arancio di lampada: ciò che è scelto o acceso.
pub const LAMP: Color = Color::srgb(1.0, 0.55, 0.16);
/// Ciò che si legge dopo: sul cuoio dev'essere più chiaro che sul ferro.
pub const COLD: Color = Color::srgb(0.74, 0.70, 0.59);
/// Scritte minori sullo smalto.
pub const SOOT: Color = Color::srgb(0.27, 0.21, 0.14);
/// Accenti e allarmi sullo smalto, dove l'arancio e il rosso chiari non si leggono.
pub const RUST: Color = Color::srgb(0.66, 0.24, 0.03);
pub const BLOOD: Color = Color::srgb(0.70, 0.07, 0.03);
pub const ALARM: Color = Color::srgb(1.0, 0.30, 0.20);
pub const GRACE: Color = Color::srgb(1.0, 0.86, 0.52);
pub const SKY: Color = Color::srgb(0.55, 0.88, 1.0);
/// Sopra ciò che è acceso si scrive scuro.
pub const COAL: Color = Color::srgb(0.07, 0.05, 0.04);
/// Ferro freddo: ciò che è spento.
pub const IRON: Color = Color::srgb(0.085, 0.115, 0.105);

/// Una superficie disegnata da `panel.wesl`: i campi sono spiegati lì.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub struct Panel {
    #[uniform(0)]
    pub base: Vec4,
    #[uniform(0)]
    pub glow: Vec4,
    #[uniform(0)]
    pub dial: Vec4,
    #[uniform(0)]
    pub more: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub ferri: Handle<Image>,
    #[texture(3)]
    pub segni: Handle<Image>,
}
/// Il foglio dei pezzi, caricato da `Kit`.
const FERRI: Handle<Image> = uuid_handle!("5b0c1c5e-3a0f-4c58-9d0e-6f0a7e2b9d41");
/// Le figure dei miracoli, nell'ordine di `deck::CARDS`.
const SEGNI: Handle<Image> = uuid_handle!("0d9a7f43-52c6-4f0e-8a5b-2c1f6e93b7d8");
impl UiMaterial for Panel {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/panel.wesl".into()
    }
}
fn paint(c: Color, w: f32) -> Vec4 {
    let l = c.to_linear();
    vec4(l.red, l.green, l.blue, w)
}
/// Le forme di `panel.wesl`.
#[derive(Clone, Copy)]
enum Form {
    Plate,
    Furnace,
    Halo,
    Dial,
    Bar,
    Edges,
    Compass,
    Sign,
    Socket,
    Arc,
    Pipes,
    Rod,
    Sash,
    Figure,
    Print,
}
impl Panel {
    fn of(f: Form, base: Color, thick: f32, glow: Color) -> Panel {
        Panel {
            base: paint(base, thick),
            glow: paint(glow, 0.0),
            dial: vec4(f as u8 as f32, 0.0, 0.0, 0.0),
            more: Vec4::ZERO,
            ferri: FERRI,
            segni: SEGNI,
        }
    }
    /// Cuoio: il fondo su cui si scrive chiaro. Grande, è un grembiule cucito.
    pub fn plate(thick: f32) -> Panel {
        Panel::of(Form::Plate, IRON, thick, LAMP)
    }
    /// Smalto color osso: ci si scrive scuro. Acceso diventa arancio; con `thick` 0 si vede solo da acceso.
    pub fn sign(thick: f32) -> Panel {
        Panel::of(Form::Sign, BONE, thick, LAMP)
    }
    /// La stola arancio: titoli e ciò che c'è da fare.
    pub fn sash() -> Panel {
        Panel::of(Form::Sash, LAMP, 1.0, LAMP).level(1.0)
    }
    /// La stecca d'ottone che regge i fogli.
    pub fn rod() -> Panel {
        Panel::of(Form::Rod, LAMP, 1.0, LAMP)
    }
    /// Dove si monta un miracolo.
    pub fn socket() -> Panel {
        Panel::of(Form::Socket, IRON, 1.0, LAMP)
    }
    /// L'aureola aperta ad arco: segmenti, raggio, mezza apertura in radianti, spazio sopra.
    pub fn arc(n: usize, r: f32, half: f32, above: f32) -> Panel {
        let mut p = Panel::of(Form::Arc, IRON, 1.0, GRACE);
        p.more = vec4(n as f32, r, half, above);
        p
    }
    /// Una canna d'organo per caricatore.
    pub fn pipes() -> Panel {
        Panel::of(Form::Pipes, IRON, 1.0, LAMP)
    }
    /// La figura di un miracolo: la sagoma color `ink`, la forza che agisce color `force`.
    pub fn figure(w: Wonder, ink: Color, force: Color) -> Panel {
        Panel::of(Form::Figure, ink, 1.0, force).level(w as u8 as f32)
    }
    /// Il segno che un miracolo lascia, visto dall'alto e in scala.
    pub fn print(p: Print) -> Panel {
        let (kind, a, b) = match p {
            Print::Groove(l, w) => (0.0, l, w),
            Print::Crater(r) => (1.0, r * 2.0, r * 2.0),
            Print::Cone(l, w) => (2.0, l, w),
            Print::Wall(w, d) => (3.0, w, d),
            Print::Cross(l) => (4.0, l * 2.0, l * 2.0),
            Print::Rain(r) => (5.0, r * 2.0, r * 2.0),
        };
        let mut p = Panel::of(Form::Print, COAL, 1.0, RUST);
        (p.dial.y, p.dial.z, p.dial.w) = (kind, a, b);
        p
    }
    pub fn furnace() -> Panel {
        Panel::of(Form::Furnace, Color::srgb(0.62, 0.58, 0.50), 1.0, LAMP)
    }
    pub fn halo(glow: Color) -> Panel {
        Panel::of(Form::Halo, Color::srgb(0.14, 0.15, 0.14), 1.0, glow)
    }
    pub fn dial() -> Panel {
        Panel::of(Form::Dial, Color::srgb(0.55, 0.36, 0.16), 1.0, LAMP)
    }
    /// Una barra, con `cells` tacche.
    pub fn bar(glow: Color, cells: usize) -> Panel {
        let mut p = Panel::of(Form::Bar, Color::srgb(0.11, 0.12, 0.115), 1.0, glow);
        p.more.x = cells as f32;
        p
    }
    pub fn edges() -> Panel {
        Panel::of(Form::Edges, IRON, 1.0, LAMP)
    }
    pub fn compass() -> Panel {
        Panel::of(Form::Compass, IRON, 1.0, BONE)
    }
    pub fn lit(mut self, v: f32) -> Panel {
        self.glow.w = v;
        self
    }
    pub fn level(mut self, v: f32) -> Panel {
        self.dial.y = v;
        self
    }
    pub fn hue(&mut self, c: Color) {
        self.glow = paint(c, self.glow.w);
    }
}

/// Un'occhiata al materiale di un nodo: lo cambia solo se serve, perché ogni cambio torna alla scheda video.
pub fn alter(all: &mut Assets<Panel>, h: &Handle<Panel>, f: impl FnOnce(&mut Panel)) {
    let Some(old) = all.get(h) else { return };
    let mut new = old.clone();
    f(&mut new);
    let far = |a: Vec4, b: Vec4| (a - b).abs().max_element() > 0.0015;
    if (far(new.base, old.base) || far(new.glow, old.glow) || far(new.dial, old.dial) || far(new.more, old.more))
        && let Some(mut p) = all.get_mut(h)
    {
        *p = new;
    }
}

const SIGNS: &[u8] = include_bytes!("../../assets/segni.png");
/// Caratteri e segni pronti.
#[derive(Resource, Clone)]
pub struct Kit {
    head: Handle<Font>,
    body: Handle<Font>,
    icons: Vec<[Handle<Image>; 3]>,
}
impl FromWorld for Kit {
    fn from_world(w: &mut World) -> Kit {
        let mut fonts = w.resource_mut::<Assets<Font>>();
        let head = fonts.add(Font::from_bytes(include_bytes!("../../assets/Purgers.ttf").to_vec()));
        let body = fonts.add(Font::from_bytes(include_bytes!("../../assets/Grenze-SemiBold.ttf").to_vec()));
        let mut images = w.resource_mut::<Assets<Image>>();
        for (at, png, srgb) in [(&FERRI, &include_bytes!("../../assets/ferri.png")[..], true), (&SEGNI, SIGNS, false)] {
            let kind = ImageType::Extension("png");
            let i = Image::from_buffer(png, kind, default(), srgb, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD);
            images.insert(at, i.expect("i disegni sono dentro l'eseguibile")).expect("maniglia fissa");
        }
        let (wood, wide) = open(icons::WOOD);
        let mut print = |i, how| {
            let (data, n) = icons::printed(i, how, (&wood, wide));
            images.add(shrinking(data, n))
        };
        let icons = icons::every().map(|i| [Ink::Rimmed, Ink::Bare, Ink::Shaded].map(|h| print(i, h))).collect();
        Kit { head, body, icons }
    }
}
/// Un PNG di quelli dentro l'eseguibile: i suoi punti RGBA, e quanto è largo.
pub fn open(png: &[u8]) -> (Vec<u8>, u32) {
    let kind = ImageType::Extension("png");
    let i = Image::from_buffer(png, kind, default(), false, ImageSampler::linear(), RenderAssetUsages::MAIN_WORLD);
    let i = i.expect("i disegni sono dentro l'eseguibile");
    (i.data.clone().expect("appena aperta"), i.width())
}
/// Un'immagine quadrata da byte RGBA.
pub fn sheet(data: Vec<u8>, n: u32) -> Image {
    let size = Extent3d { width: n, height: n, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    let mut i = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    i.sampler = ImageSampler::linear();
    i
}
/// Come `sheet`, con le copie sempre più piccole: un segno grande come un'unghia resta pulito.
fn shrinking(data: Vec<u8>, n: u32) -> Image {
    let mut i = sheet(data.clone(), n);
    let (mut all, mut last, mut side, mut levels) = (data.clone(), data, n as usize, 1);
    while side >= 24 && side % 2 == 0 {
        let half = side / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for (x, y) in (0..half * half).map(|k| (k % half * 2, k / half * 2)) {
            let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| &last[(y * side + x) * 4..][..4]);
            let a: u32 = four.iter().map(|c| c[3] as u32).sum();
            // il colore pesa quanto si vede
            let v = four.iter().map(|c| c[0] as u32 * c[3] as u32).sum::<u32>() / a.max(1);
            next.extend([v as u8, v as u8, v as u8, (a / 4) as u8]);
        }
        all.extend(&next);
        (last, side, levels) = (next, half, levels + 1);
    }
    i.data = Some(all);
    i.texture_descriptor.mip_level_count = levels;
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Nearest, ..ImageSamplerDescriptor::linear() });
    i
}

pub fn shade() -> TextShadow {
    TextShadow { offset: Vec2::splat(1.8), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }
}
impl Kit {
    fn text(&self, f: &Handle<Font>, s: String, size: f32, c: Color) -> (Text, TextFont, TextColor) {
        let font = TextFont { font: f.clone().into(), font_size: FontSize::Px(size), ..default() };
        (Text::new(s), font, TextColor(c))
    }
    /// Titoli, numeri, tasti.
    pub fn head(&self, s: impl Into<String>, size: f32, c: Color) -> (Text, TextFont, TextColor) {
        self.text(&self.head, s.into(), size, c)
    }
    /// Tutto ciò che si legge.
    pub fn say(&self, s: impl Into<String>, size: f32, c: Color) -> (Text, TextFont, TextColor) {
        self.text(&self.body, s.into(), size, c)
    }
    /// Il segno stampato come serve: coi colori scuri si scrive sullo smalto, e lì il contorno nero lo impasterebbe.
    pub fn image(&self, i: Icon, size: f32, c: Color) -> Handle<Image> {
        let how = match c.luminance() < 0.13 {
            false => Ink::Rimmed,
            true if size < 80.0 => Ink::Bare,
            true => Ink::Shaded,
        };
        self.icons[i as usize][how as usize].clone()
    }
    pub fn icon(&self, i: Icon, size: f32, c: Color) -> impl Bundle + use<> {
        let node = Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() };
        (ImageNode { color: c, image: self.image(i, size, c), ..default() }, node)
    }
    /// Un tasto da premere: il nome su una targhetta chiara, o il disegno del mouse color `ink`.
    pub fn key(&self, p: &mut ChildSpawnerCommands, panels: &mut Assets<Panel>, name: &str, size: f32, ink: Color) -> Entity {
        let mouse = match name {
            "CLIC SIN" => Some(Icon::MouseLeft),
            "CLIC DES" => Some(Icon::MouseRight),
            _ => None,
        };
        if let Some(i) = mouse {
            return p.spawn(self.icon(i, size * 1.15, ink)).id();
        }
        p.spawn((
            MaterialNode(panels.add(Panel::sign(1.0))),
            Node {
                height: px(size),
                min_width: px(size),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(size * 0.28), px(0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child(self.head(name, size * 0.56, COAL))
        .id()
    }
}

// ---------------------------------------------------------------- che segno e che colore ha ogni cosa del gioco

pub trait Sign {
    fn icon(&self) -> Icon;
}
impl Sign for Element {
    fn icon(&self) -> Icon {
        match self {
            Element::Bolt => Icon::Bolt,
            Element::Salt => Icon::Salt,
            Element::Fire => Icon::Fire,
            Element::Water => Icon::Water,
            Element::Wind => Icon::Wind,
            Element::Rock => Icon::Rock,
            Element::Acid => Icon::Acid,
            Element::Light => Icon::Light,
        }
    }
}
impl Sign for Piece {
    fn icon(&self) -> Icon {
        match self {
            Piece::Pillar => Icon::Pillar,
            Piece::Ray => Icon::Ray,
            Piece::Rubble => Icon::Rubble,
            Piece::Wire => Icon::Wire,
            Piece::Spill => Icon::Spill,
            Piece::Wall => Icon::Wall,
            Piece::Circle => Icon::Circle,
            Piece::Shield => Icon::Shield,
            Piece::Dive => Icon::Dive,
            Piece::Rush => Icon::Rush,
            Piece::Swap => Icon::Swap,
        }
    }
}
impl Sign for Plague {
    fn icon(&self) -> Icon {
        match self {
            Plague::Locusts => Icon::Locusts,
            Plague::Tares => Icon::Tares,
            Plague::Stigmata => Icon::Stigmata,
            Plague::Crows => Icon::Crows,
            Plague::Blood => Icon::Blood,
            Plague::Goliath => Icon::Goliath,
            Plague::Whale => Icon::Whale,
        }
    }
}
impl Sign for Gift {
    fn icon(&self) -> Icon {
        match self {
            Gift::Piece(p) => p.icon(),
            Gift::Plague(p) => p.icon(),
            Gift::Ring => Icon::Ring,
        }
    }
}
impl Sign for Kind {
    fn icon(&self) -> Icon {
        match self {
            Kind::Womb => Icon::Womb,
            Kind::Ossuary => Icon::Ossuary,
            Kind::Crypt => Icon::Crypt,
        }
    }
}
impl Sign for Arm {
    fn icon(&self) -> Icon {
        match self {
            Arm::Punch => Icon::Punch,
            Arm::Scraper => Icon::Scraper,
            _ => Icon::Boiler,
        }
    }
}
/// Il tasto che lancia la cartuccia `k`, e a cosa serve.
pub fn trigger(k: usize, opts: &super::opts::Opts) -> &'static str {
    use super::opts::Do;
    match k {
        0 => "CLIC SIN",
        1 => "CLIC DES",
        2 => opts.say(Do::Jump),
        _ => opts.say(Do::Wing),
    }
}
/// Come si chiama la cartuccia `k` per chi gioca.
pub fn title(k: usize) -> &'static str {
    ["Attacco 1", "Attacco 2", "Difesa", "Movimento"][k]
}
pub fn role(r: Role) -> &'static str {
    match r {
        Role::Attack => "pezzo d'attacco",
        Role::Guard => "pezzo di difesa",
        Role::Move => "pezzo di movimento",
    }
}
/// I Corvi sono quasi neri: a schermo si schiariscono.
pub fn sick(p: Plague) -> Color {
    if p == Plague::Crows { Color::srgb(0.62, 0.66, 0.78) } else { super::miracle::sore(p).mix(&Color::WHITE, 0.25) }
}

pub fn free(f: impl FnOnce(&mut Node)) -> Node {
    let mut n = Node { position_type: PositionType::Absolute, ..default() };
    f(&mut n);
    n
}
pub fn row(gap: f32) -> Node {
    Node { column_gap: px(gap), align_items: AlignItems::Center, ..default() }
}
pub fn column(gap: f32) -> Node {
    Node { row_gap: px(gap), flex_direction: FlexDirection::Column, ..default() }
}
/// Una scatola di misura fissa col contenuto in mezzo.
pub fn middle(w: f32, h: f32) -> Node {
    Node {
        width: px(w),
        height: px(h),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}
