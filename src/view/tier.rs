//! Quanto lavora la scheda video: i tre gradi della voce "Dettaglio", il mondo disegnato con meno punti della finestra, e
//! chi abbassa da solo l'uno e l'altro quando il gioco non sta al passo. Il numero dei nemici mai: quello è il gioco.
use super::flow::{Flow, Stage};
use super::opts::Opts;
use super::pace::Pace;
use super::prova;
use super::skin::{Skin, Ways};
use super::style::{INKED, Lamp, Style};
use super::{Cam, Look, Mats};
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::prepass::{DepthPrepass, ViewPrepassTextures};
use bevy::image::ImageSampler;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::prelude::*;
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::window::{PrimaryWindow, WindowRef};
use std::sync::atomic::{AtomicU32, Ordering};

/// Ciò che cambia da un grado all'altro.
#[derive(Clone, Copy)]
pub struct Tier {
    /// Lato di ogni mappa delle ombre del sole, quante sono, e fin dove arrivano.
    map: usize,
    cascades: usize,
    far: f32,
    smooth: ShadowFilteringMethod,
    /// Solo niente o quattro: due campioni non tutte le schede li sanno fare, e il gioco si chiuderebbe.
    pub msaa: Msaa,
    /// Bordi lisciati sull'immagine finita, al posto dei quattro campioni: scelto da Marco il 30/12 per il grado medio.
    pub trim: bool,
    /// Materiali semplici.
    pub lean: bool,
    /// Quanti punti dello schermo può essere grande il dettaglio più fine di un pezzo vicino.
    pub fine: f32,
    /// Quanto prima passano alle versioni ridotte le cose del mondo.
    pub hurry: f32,
    /// Fin dove cresce l'erba, rispetto al solito.
    pub grass: f32,
    /// Prima la sola distanza di tutto (`early.wesl`), poi il colore solo di ciò che si vede davvero, e niente per le cose
    /// tutte nascoste dietro ad altre. Dove i materiali sono già semplici il doppio giro non si ripaga da sé.
    pub early: bool,
    /// Con che parte delle righe della finestra si disegna il mondo, poi riportato a misura (`larger.wesl`). L'85% al medio:
    /// accettato da Marco il 2/1 se serviva ai 120, e la sesta misura dice di sì (30 nemici: 108 fps con tutte, 128 così).
    share: f32,
}
const TIERS: [Tier; 3] = [
    Tier { map: 1024, cascades: 2, far: 45.0, smooth: ShadowFilteringMethod::Hardware2x2, msaa: Msaa::Off, trim: false, lean: true, fine: 3.4, hurry: 1.6, grass: 0.6, early: false, share: 1.0 },
    Tier { map: 2048, cascades: 3, far: 90.0, smooth: ShadowFilteringMethod::Gaussian, msaa: Msaa::Off, trim: true, lean: false, fine: 2.4, hurry: 1.0, grass: 1.0, early: true, share: 0.85 },
    Tier { map: 4096, cascades: 3, far: 90.0, smooth: ShadowFilteringMethod::Gaussian, msaa: Msaa::Sample4, trim: false, lean: false, fine: 1.2, hurry: 0.65, grass: 1.0, early: true, share: 1.0 },
];
pub fn tier(opts: &Opts) -> Tier {
    TIERS[opts.detail()]
}

pub fn trim(cmd: &mut Commands, cam: Entity, on: bool) {
    if on {
        cmd.entity(cam).insert(Smaa { preset: SmaaPreset::Ultra });
    } else {
        cmd.entity(cam).remove::<Smaa>();
    }
}

/// Le forme delle ombre del sole.
fn cascades(t: &Tier) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder { num_cascades: t.cascades, first_cascade_far_bound: 10.0, maximum_distance: t.far, ..default() }.build()
}

/// Porta nella scena il grado scelto.
pub fn wear(
    opts: Res<Opts>,
    mut map: ResMut<DirectionalLightShadowMap>,
    cam: Single<Entity, With<Cam>>,
    suns: Query<(Entity, &Lamp)>,
    mut cmd: Commands,
    mut now: Local<Option<usize>>,
) {
    let k = opts.detail();
    if now.replace(k) == Some(k) {
        return;
    }
    let t = tier(&opts);
    map.size = t.map;
    cmd.entity(*cam).insert((t.msaa, t.smooth));
    trim(&mut cmd, *cam, t.trim);
    if t.early {
        // saltare ciò che è nascosto costa mezzo millesimo più di quanto toglie (misurato sulla 4070)
        cmd.entity(*cam).insert(DepthPrepass);
    } else {
        cmd.entity(*cam).remove::<DepthPrepass>();
    }
    for (e, _) in suns.iter().filter(|(_, l)| l.0 == 0) {
        cmd.entity(e).insert(cascades(&t));
    }
}

/// Bevy copia da parte la distanza di tutto lo schermo a ogni giro, per chi la volesse leggere: qui non la legge nessuno, e a
/// quattro campioni per punto sono più di cento megabyte a fotogramma.
fn spare_copy(mut all: Query<&mut ViewPrepassTextures>) {
    all.iter_mut().for_each(|mut t| t.depth = None);
}
pub fn plugin(app: &mut App) {
    if let Some(app) = app.get_sub_app_mut(RenderApp) {
        app.add_systems(Render, spare_copy.after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render));
    }
}

/// I rami dello shader spenti per prova dalla scena `pesi`.
#[derive(Resource, Default)]
pub struct Trial(pub u16);
/// Solo per misurare (`crowd.rs`, `--colore-prima`): la pelle con tutti i rami, come prima del 2/1.
pub static WHOLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Compila la pelle solo coi pezzi che servono: allo stile del gioco, e al grado scelto.
pub fn ways(opts: Res<Opts>, style: Res<Style>, trial: Res<Trial>, mats: Res<Mats>, mut skins: ResMut<Assets<Skin>>) {
    let ours = if style.0 == INKED { Ways::OURS } else { 0 };
    static ASKED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::args().any(|a| a == "--colore-prima"));
    let short = !*ASKED && !WHOLE.load(Ordering::Relaxed);
    let real = if short && crate::sim::model::real() == 2 { Ways::REAL } else { 0 };
    for h in [&mats.0, &mats.2, &mats.4, &mats.7] {
        let Some(m) = skins.get(h) else { continue };
        // la carne dei nidi si riconosce dalla sua tabella (`Surface::dim`)
        let lair = if short && m.extension.lair() { Ways::LAIR } else { 0 };
        let want = Ways(ours | real | lair | if tier(&opts).lean { Ways::LEAN } else { 0 } | trial.0);
        if m.extension.ways != want
            && let Some(mut m) = skins.get_mut(h)
        {
            m.extension.ways = want;
        }
    }
    let want = Ways(ours | real | Ways::LEAN | Ways::AFAR | if tier(&opts).lean { 0 } else { Ways::LONG });
    if skins.get(&mats.5).is_some_and(|m| m.extension.ways != want)
        && let Some(mut m) = skins.get_mut(&mats.5)
    {
        m.extension.ways = want;
    }
}

// ---------------------------------------------------------------------- punti

/// Il mondo disegnato in piccolo: una ogni quante righe della finestra, e quante ne vengono.
#[derive(Resource, Default)]
pub struct Rows {
    pub each: u32,
    pub count: f32,
}
impl Rows {
    /// Quanto è più grande un punto rispetto a uno schermo da 1080 righe: con meno righe i dettagli
    /// fini non si vedono. Smorzato: preso per intero, i muri a quindici metri uscivano sbreccati.
    pub fn coarse(&self) -> f32 {
        (1080.0 / self.count.max(1.0)).sqrt().clamp(1.0, 1.5)
    }
}
/// Riporta a misura intera un mondo disegnato con un po' meno punti della finestra.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Larger {
    #[texture(0)]
    #[sampler(1)]
    from: Handle<Image>,
}
impl UiMaterial for Larger {
    fn fragment_shader() -> ShaderRef {
        "embedded://purgers/view/larger.wesl".into()
    }
}
/// La quota del grado scelto. `--quota 1.0` la cambia nelle prove.
fn share(own: f32) -> f32 {
    match SHARE.load(Ordering::Relaxed) {
        0 => {
            static ASKED: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
            match *ASKED.get_or_init(|| super::crowd::asked("--quota", 0.0)) {
                0.0 => own,
                q => q.clamp(0.5, 1.0),
            }
        }
        k => k as f32 / 100.0,
    }
}
/// Solo per misurare (`crowd.rs`): la quota in centesimi, 0 = quella di sempre.
pub static SHARE: AtomicU32 = AtomicU32::new(0);
/// La camera e il telo che riportano l'immagine piccola a tutta finestra.
#[derive(Component)]
pub struct Cloth;

/// Con meno punti il mondo si disegna su un'immagine, e quella si ingrandisce a quadretti interi: niente sfocature, e
/// scritte e segni restano nitidi perché vanno sulla finestra.
pub fn weave(
    opts: Res<Opts>,
    window: Single<&Window, With<PrimaryWindow>>,
    cam: Single<(Entity, &mut RenderTarget), With<Cam>>,
    (mut images, mut larger): (ResMut<Assets<Image>>, ResMut<Assets<Larger>>),
    old: Query<Entity, With<Cloth>>,
    mut rows: ResMut<Rows>,
    mut now: Local<(UVec2, u32, f32)>,
    mut cmd: Commands,
) {
    let full = uvec2(window.physical_width(), window.physical_height()).max(UVec2::ONE);
    // su uno schermo piccolo dimezzare ancora renderebbe il gioco illeggibile
    let each = opts.each().min((full.y / 360).max(1));
    // a quadretti interi la quota non vale: lì i punti sono già pochi
    let share = if each == 1 { share(tier(&opts).share) } else { 1.0 };
    if *now == (full, each, share) {
        return;
    }
    *now = (full, each, share);
    *rows = Rows { each, count: (full.y / each) as f32 * share };
    old.iter().for_each(|e| cmd.entity(e).despawn());
    let (_, mut target) = cam.into_inner();
    if each == 1 && share == 1.0 {
        *target = RenderTarget::Window(WindowRef::Primary);
        return;
    }
    // arrotondato per eccesso: ogni quadretto copre punti interi, e l'avanzo esce dal bordo
    let size = if share < 1.0 { (full.as_vec2() * share).ceil().as_uvec2() } else { (full + each - 1) / each };
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(extent, TextureDimension::D2, TextureFormat::Bgra8UnormSrgb, super::mesh::usage());
    img.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    img.sampler = if share < 1.0 { ImageSampler::linear() } else { ImageSampler::nearest() };
    let img = images.add(img);
    let scale = window.scale_factor();
    *target = RenderTarget::Image(ImageRenderTarget { handle: img.clone(), scale_factor: scale * share / each as f32 });
    cmd.spawn((Cloth, Camera2d, Camera { order: 1, ..default() }, Msaa::Off, IsDefaultUiCamera));
    if share < 1.0 {
        let node = Node { position_type: PositionType::Absolute, left: Val::ZERO, top: Val::ZERO, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
        cmd.spawn((Cloth, MaterialNode(larger.add(Larger { from: img })), node, GlobalZIndex(i32::MIN)));
        return;
    }
    // in parti di finestra: i pixel dell'interfaccia hanno una scala loro
    let side = |n: u32, of: u32| Val::Percent((n * each) as f32 / of as f32 * 100.0);
    cmd.spawn((
        Cloth,
        ImageNode::new(img),
        Node { position_type: PositionType::Absolute, left: Val::ZERO, top: Val::ZERO, width: side(size.x, full.x), height: side(size.y, full.y), ..default() },
        GlobalZIndex(i32::MIN),
    ));
}

// ---------------------------------------------------------------------- da solo

/// Un gradino per volta: tetto al dettaglio, e una riga ogni quante almeno.
pub const STAIRS: [(usize, u32); 5] = [(2, 1), (1, 1), (1, 2), (0, 2), (0, 3)];
/// Oltre questi secondi a fotogramma il gioco non sta al passo.
const SLOW: f32 = 1.0 / 38.0;
/// Per quanto deve durare prima di scendere.
const LONG: f32 = 5.0;

/// Quanto è durato di recente il ritardo: secondi guardati, passati in ritardo, e in ritardo per colpa del processore.
#[derive(Default)]
pub struct Strain(f32, f32, f32);
impl Strain {
    /// Un fotogramma in più, e quanto ci ha lavorato il processore. Vero se è ora di scendere.
    fn feel(&mut self, dt: f32, busy: f32) -> bool {
        // se è il processore a non farcela, togliere punti non serve
        let guilty = busy > SLOW && busy > dt * 0.7;
        let dt = dt.min(0.1);
        self.0 += dt;
        self.1 += if dt > SLOW { dt } else { 0.0 };
        self.2 += if guilty { dt } else { 0.0 };
        if self.0 < LONG {
            return false;
        }
        let Strain(all, slow, busy) = std::mem::take(self);
        slow > all * 0.6 && busy < all * 0.4
    }
}

/// Se per qualche secondo i fotogrammi non arrivano in tempo per colpa della scheda video, scende di un gradino. Non risale
/// da solo: andare su e giù si noterebbe più di un'immagine meno fine.
pub fn ease(
    mut opts: ResMut<Opts>,
    flow: Res<Flow>,
    pace: Res<Pace>,
    look: Res<Look>,
    time: Res<Time<Real>>,
    window: Single<&Window, With<PrimaryWindow>>,
    card: Option<Res<RenderAdapterInfo>>,
    (mut met, mut strain): (Local<bool>, Local<Strain>),
) {
    // nelle prove il grado deve restare quello chiesto, salvo `--regola`
    let tried = prova::running();
    if tried && !std::env::args().any(|a| a == "--regola") {
        return;
    }
    if !*met {
        *met = true;
        // una scheda dentro il processore parte già dal basso: i primi minuti non devono andare a scatti
        if card.is_some_and(|c| matches!(format!("{:?}", c.device_type).as_str(), "IntegratedGpu" | "VirtualGpu" | "Cpu")) {
            opts.bypass_change_detection().ease = 3;
        }
    }
    if !opts.eases() || (!tried && (flow.stage != Stage::Shift || !window.focused || !look.grabbed)) {
        *strain = default();
        return;
    }
    if strain.feel(time.delta_secs(), pace.last) {
        let was = (opts.detail(), opts.each());
        // un gradino che non cambia niente, perché chi gioca aveva già scelto di meno, si salta
        while opts.ease + 1 < STAIRS.len() && (opts.detail(), opts.each()) == was {
            opts.ease += 1;
        }
        if (opts.detail(), opts.each()) != was {
            println!("REGOLA gradino {}: dettaglio {}, una riga ogni {}", opts.ease, opts.detail(), opts.each());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quante volte scende in trenta secondi fatti tutti uguali.
    fn falls(dt: f32, busy: f32) -> usize {
        let mut s = Strain::default();
        (0..(30.0 / dt) as usize).filter(|_| s.feel(dt, busy)).count()
    }

    #[test]
    fn scende_solo_se_la_scheda_non_sta_al_passo() {
        assert_eq!(falls(1.0 / 60.0, 0.005), 0, "a sessanta non si tocca niente");
        assert!(falls(1.0 / 30.0, 0.005) >= 5);
        assert_eq!(falls(1.0 / 30.0, 0.030), 0, "colpa del processore");
        assert!(falls(1.0 / 15.0, 0.025) >= 5, "lenti tutti e due, ma di più la scheda");
        // uno scatto ogni tanto non basta
        let mut s = Strain::default();
        assert!(!(0..3000).any(|k| s.feel(if k % 30 == 0 { 0.1 } else { 1.0 / 60.0 }, 0.004)));
    }

    #[test]
    fn i_gradini_scendono_sempre() {
        assert!(STAIRS.windows(2).all(|w| w[1].0 <= w[0].0 && w[1].1 >= w[0].1 && w[0] != w[1]));
    }
}
