//! I miracoli al banco: l'elenco che li mostra tutti insieme, e la pagina di ognuno. Tutto ciò che si legge viene da
//! `deck::CARDS`.
use super::flow::Act;
use super::sheet::Leaf;
use super::ui::{self, BONE, COAL, COLD, GRACE, LAMP, Panel, RUST, SOOT, column, free, middle, row};
use crate::sim::deck::{CARDS, Card, SEATS, Sort};
use bevy::prelude::*;

/// Le misure valgono su uno schermo di 1600 per 900.
fn stage() -> Node {
    Node { width: px(1600), height: px(900), flex_shrink: 0.0, ..default() }
}
fn spot(x: f32, y: f32, w: f32, h: f32) -> Node {
    free(|n| (n.left, n.top, n.width, n.height) = (px(x), px(y), px(w), px(h)))
}
fn figure(l: &mut Leaf, p: &mut ChildSpawnerCommands, c: &Card, size: f32, ink: Color, force: Color) {
    let skin = l.skin(Panel::figure(c.wonder, ink, force));
    p.spawn((skin, Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }));
}
/// Una targa di cuoio appesa in un punto preciso.
fn hide(l: &mut Leaf, p: &mut ChildSpawnerCommands, at: Node) {
    let skin = l.skin(Panel::plate(1.0));
    p.spawn((skin, at));
}
fn foot(l: &mut Leaf, p: &mut ChildSpawnerCommands, x: f32, y: f32, all: &[(&str, &str)]) {
    let at = free(|n| (n.left, n.top, n.column_gap, n.align_items) = (px(x), px(y), px(9), AlignItems::Center));
    p.spawn(at).with_children(|p| {
        for (key, what) in all {
            l.key(p, key, 29.0);
            let gap = Node { margin: UiRect::right(px(22)), ..default() };
            p.spawn((l.kit.say(*what, 21.0, BONE), ui::shade(), gap));
        }
    });
}

/// In alto l'aureola coi quattro scelti, sotto un telo per ogni categoria.
pub fn all(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let deck = l.opts.deck;
    p.spawn(stage()).with_children(|p| {
        // la stola entra da fuori schermo, anche su quelli molto larghi
        p.spawn(spot(38.0, 36.0, 900.0, 108.0)).with_children(|p| l.sash(p, "MIRACOLI", 56.0, 460.0));
        p.spawn(Node { row_gap: px(2), flex_direction: FlexDirection::Column, ..spot(38.0, 158.0, 560.0, 60.0) })
            .with_children(|p| {
                p.spawn((l.kit.say("Ne porti quattro, di qualunque tipo.", 25.0, BONE), ui::shade()));
                let say = format!("{} accende l'aureola, poi ogni posto ha il suo tasto.", halo(l));
                p.spawn((l.kit.say(say, 20.0, COLD), ui::shade()));
            });
        let (cx, cy, r) = (1085.0, 900.0, 858.0);
        let (above, w, h) = (30.0, 900.0, 150.0);
        let skin = l.skin(Panel::arc(28, r, 29f32.to_radians(), above).level(1.0));
        p.spawn((skin, spot(cx - w * 0.5, cy - r - above, w, h)));
        for (k, w) in deck.0.into_iter().enumerate() {
            let (s, c) = ((k as f32 - 1.5) * 11.6).to_radians().sin_cos();
            let (x, y) = (cx + s * 765.0, cy - c * 765.0);
            let skin = l.skin(Panel::socket().lit(1.0));
            let at = Node {
                position_type: PositionType::Absolute,
                left: px(x - 68.0),
                top: px(y - 64.0),
                ..middle(136.0, 136.0)
            };
            p.spawn((skin, at)).with_children(|p| figure(l, p, w.card(), 74.0, BONE, GRACE));
            let at = Node {
                position_type: PositionType::Absolute,
                left: px(x - 60.0),
                top: px(y + 60.0),
                ..middle(120.0, 32.0)
            };
            p.spawn(at).with_children(|p| l.key(p, ui::trigger(k, l.opts), 30.0));
        }
        let (wide, step, top) = (478.0, 503.0, 276.0);
        for k in 0..Sort::ALL.len() {
            hide(l, p, spot(58.0 + step * k as f32, top, wide, 566.0));
        }
        let rod = l.skin(Panel::rod());
        p.spawn((rod, spot(34.0, top - 22.0, 1532.0, 42.0)));
        for (k, sort) in Sort::ALL.into_iter().enumerate() {
            let at = Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..spot(58.0 + step * k as f32, top + 28.0, wide, 520.0)
            };
            p.spawn(at).with_children(|p| {
                l.head(p, sort.name(), 32.0, BONE);
                let mine: Vec<_> = CARDS.iter().filter(|c| c.sort == sort).collect();
                // se diventano di più, si stringono
                let high = (446.0 / mine.len() as f32 - 6.0).min(146.0);
                for c in mine {
                    sign(l, p, c, high, deck.seat(c.wonder));
                }
            });
        }
        foot(
            l,
            p,
            62.0,
            853.0,
            &[("INVIO", "apri la pagina"), ("1-4", "mettilo in quel posto"), ("ESC", "torna al deposito")],
        );
    });
}
fn halo(l: &Leaf) -> &'static str {
    l.opts.say(super::opts::Do::Halo)
}
/// Un cartello dell'elenco: la figura, il nome, che cosa fa in una riga, e il tasto se è montato.
fn sign(l: &mut Leaf, p: &mut ChildSpawnerCommands, c: &'static Card, high: f32, seat: Option<usize>) {
    let node = Node {
        width: px(420),
        height: px(high),
        padding: UiRect::new(px(14), px(18), px(0), px(0)),
        flex_shrink: 0.0,
        ..row(14.0)
    };
    l.hot(p, Act::Card(c.wonder), node, 1.0, 0.0, |l, p, k| {
        figure(l, p, c, high - 34.0, COAL, RUST);
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..column(3.0) }).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, height: px(30), ..row(4.0) }).with_children(
                |p| {
                    l.hot_head(p, k, c.name, 23.0, COAL);
                },
            );
            l.hot_say(p, k, c.brief, 20.0, SOOT);
            if let Some(s) = seat {
                let skin = l.skin(Panel::sash());
                let node = Node {
                    height: px(31),
                    align_self: AlignSelf::Start,
                    align_items: AlignItems::Center,
                    margin: UiRect::top(px(3)),
                    padding: UiRect::new(px(12), px(26), px(0), px(1)),
                    ..default()
                };
                p.spawn((skin, node)).with_child(l.kit.head(plain(ui::trigger(s, l.opts)), 17.0, COAL));
            }
        });
    });
}
/// Il nome di un tasto in parole, dove il disegno del mouse non ci sta.
fn plain(key: &'static str) -> &'static str {
    match key {
        "CLIC SIN" => "CLIC SINISTRO",
        "CLIC DES" => "CLIC DESTRO",
        k => k,
    }
}

/// La pagina di un miracolo: a sinistra la figura dentro l'aureola e i quattro posti, a destra che cosa fa, quanto
/// costa, e il segno che lascia.
pub fn one(l: &mut Leaf, p: &mut ChildSpawnerCommands) {
    let c = l.flow.card.card();
    let deck = l.opts.deck;
    p.spawn(stage()).with_children(|p| {
        let ring = l.skin(Panel::halo(GRACE).level(1.0));
        let (cx, cy, r) = (404.0, 318.0, 272.0);
        // dentro l'aureola è buio, e l'orlo arde: la figura si stacca da ciò che c'è dietro
        let stop = |c: Color, at: f32| ColorStop::new(c, percent(at));
        let ember = RadialGradient {
            stops: vec![
                stop(Color::srgb(0.045, 0.030, 0.025), 0.0),
                stop(Color::srgb(0.09, 0.040, 0.022), 62.0),
                stop(Color::srgb(0.46, 0.15, 0.03), 100.0),
            ],
            ..default()
        };
        let disc = Node {
            border_radius: BorderRadius::MAX,
            ..spot(cx - r + 12.0, cy - r + 12.0, r * 2.0 - 24.0, r * 2.0 - 24.0)
        };
        p.spawn((disc, BackgroundGradient::from(ember)));
        p.spawn((ring, spot(cx - r, cy - r, r * 2.0, r * 2.0)));
        let big = l.skin(Panel::figure(c.wonder, BONE, LAMP));
        p.spawn((big, spot(cx - 172.0, cy - 172.0, 344.0, 344.0)));

        // i quattro posti: chi c'è adesso, e il tasto
        let at = Node { justify_content: JustifyContent::Center, ..spot(84.0, 628.0, 640.0, 32.0) };
        p.spawn(at).with_children(|p| {
            let say = if deck.seat(c.wonder).is_some() { "Lo porti qui" } else { "Dove lo metti?" };
            p.spawn((l.kit.say(say, 25.0, BONE), ui::shade()));
        });
        p.spawn(Node { column_gap: px(12), ..spot(84.0, 670.0, 640.0, 150.0) }).with_children(|p| {
            for (k, w) in deck.0.into_iter().enumerate().take(SEATS) {
                let node = Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::bottom(px(8)),
                    row_gap: px(3),
                    ..middle(151.0, 150.0)
                };
                let mine = if w == c.wonder { 0.7 } else { 0.0 };
                l.hot(p, Act::Mount(k), node, 1.0, mine, |l, p, i| {
                    figure(l, p, w.card(), 76.0, COAL, RUST);
                    l.hot_say(p, i, w.card().name, 18.0, COAL);
                    let key = plain(ui::trigger(k, l.opts));
                    l.hot_head(p, i, key, if key.len() > 8 { 15.0 } else { 17.0 }, SOOT);
                });
            }
        });

        // il telo
        hide(l, p, spot(796.0, 92.0, 750.0, 728.0));
        let rod = l.skin(Panel::rod());
        p.spawn((rod, spot(770.0, 70.0, 802.0, 42.0)));
        p.spawn(spot(856.0, 126.0, 640.0, 100.0)).with_children(|p| l.sash(p, c.name, 48.0, 86.0));
        let at = free(|n| (n.right, n.top) = (px(1600.0 - 1504.0), px(158)));
        p.spawn(at).with_children(|p| l.head(p, c.sort.name(), 24.0, LAMP));
        p.spawn(spot(856.0, 246.0, 632.0, 110.0)).with_children(|p| l.say(p, c.what, 27.0, BONE));
        p.spawn(Node { column_gap: px(11), ..spot(854.0, 356.0, 640.0, 134.0) }).with_children(|p| {
            for (what, v, unit) in
                [("ATTESA", c.delay, "secondi"), ("GRAZIA", c.cost, "su 100"), ("RICARICA", c.wait, "secondi")]
            {
                let skin = l.skin(Panel::sign(1.0));
                let node = Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::vertical(px(6)),
                    ..middle(206.0, 138.0)
                };
                p.spawn((skin, node)).with_children(|p| {
                    p.spawn(l.kit.head(what, 17.0, RUST));
                    let v = if v == 0.0 { "SUBITO".into() } else { v.to_string().replace('.', ",") };
                    p.spawn(l.kit.head(&v, if v.len() > 4 { 32.0 } else { 46.0 }, COAL));
                    l.say(p, if v == "SUBITO" { "" } else { unit }, 19.0, SOOT);
                });
            }
        });
        let skin = l.skin(Panel::sign(1.0));
        let at = Node { position_type: PositionType::Absolute, left: px(854), top: px(506), ..middle(312.0, 262.0) };
        p.spawn((skin, at)).with_children(|p| {
            let skin = l.skin(Panel::print(c.print));
            p.spawn((skin, Node { width: px(268), height: px(214), ..default() }));
            let at = free(|n| (n.right, n.bottom) = (px(40), px(38)));
            p.spawn(at).with_child(l.kit.head("10 M", 17.0, RUST));
        });
        let at = Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..spot(1190.0, 512.0, 306.0, 250.0) };
        p.spawn(at).with_children(|p| {
            l.head(p, "CHE SEGNO LASCIA", 23.0, BONE);
            l.say(p, c.trace, 22.0, BONE);
            p.spawn((
                l.kit.head("ATTENTO", 23.0, LAMP),
                ui::shade(),
                Node { margin: UiRect::top(px(10)), ..default() },
            ));
            l.say(p, c.heed, 22.0, BONE);
        });
        // si sfogliano tutti senza tornare all'elenco
        let (n, k) = (CARDS.len(), c.wonder as usize);
        p.spawn(Node { column_gap: px(12), ..spot(812.0, 836.0, 740.0, 48.0) }).with_children(|p| {
            l.button(p, Act::Card(CARDS[(k + n - 1) % n].wonder), "PRIMA", 22.0);
            l.button(p, Act::Card(CARDS[(k + 1) % n].wonder), "DOPO", 22.0);
            l.button(p, Act::Back, "TUTTI I MIRACOLI", 22.0);
        });
        foot(l, p, 84.0, 846.0, &[("1-4", "mettilo in quel posto"), ("ESC", "tutti i miracoli")]);
    });
}
