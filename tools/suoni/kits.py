"""Le ricette dei suoni. Una funzione per suono: `i` è la variante. I nomi sono quelli di `Cue` in src/view/sound/cue.rs.

La regola: si sente la cosa vera. Ogni suono è una o più registrazioni libere sovrapposte, tagliate, rallentate o
filtrate, e basta. Niente note sotto i colpi, niente sintetizzatori, niente batteria: sono quelli i "dung" e gli
"sdeong" che stancano. Il peso lo danno registrazioni gravi, non un tamburo. L'unica musica è il coro, e canta solo
nei miracoli.
"""

from dsp import *

c = lambda l, i: l[i % len(l)]


def S(nome, *n):
    "le registrazioni numerate di una famiglia"
    return [nome + (f'{k:02d}' if nome.endswith('_') else str(k)) for k in n]


# --- spari veri, da vicino (il colpo) e da qualche metro (il posto che risponde)
AK = S('ak-47-near-shot', 1, 2, 3, 4)
PPSH = S('ppsh-near-shot', 1, 2, 3, 4, 5)
POMPA = ['charles-daly-12ga-near-shot1', 'model-12-near-shot1', 'nova-near-shot1', 'mossberg-near-shot2']
FUCILE = ['arisaka-near-shot1', 'springfield-1917-3006-near-shot1', 'tikka-near-shot1', 'arisaka-near-shot2']
ECO = ['ak-47-mid-shot2', 'sks-mid-shot1', 'mosin-nagant-mid-shot1', 'marlin-336-mid-shot1', 'sks-mid-shot2']
ECO_GRANDE = ['tikka-mid-shot1', 'springfield-1917-3006-mid-shot2', 'charles-daly-12ga-mid-shot1', 'tikka-mid-shot2']
# --- materie
SASSI = S('b_rock_falling_', 1, 3, 4, 5, 8, 9) + ['rp_stones_01', 'rp_stones_04', 'b_rock_breaking_01']
GHIAIA = S('v2_stones_', 1, 2, 3) + S('b_rock_falling_', 4, 5, 6)
FIBRE = S('wm_wood_cracking_', 1, 2, 3, 4)
SCHIANTI = S('wm_wood_breaking_', 1, 2) + S('b_wood_breaking_', 3, 4)
ASSI = S('wm_wood_falling_', 1, 2, 3, 5)
SCHEGGE = ['b_glass_breaking_01', 'b_glass_breaking_03', 'b_glass_falling_03', 'b_glass_falling_02']
FANGO = S('mud_', 2, 4, 5, 12, 13, 16, 23, 20)


def vero(strati, d=3, lungo=None, sfuma=0.08, lo=35, hi=16000):
    """somma gli strati e li chiude: `d` è quanto si schiacciano i picchi, che nel vero sono altissimi e brevi, e che
    altrimenti lascerebbero il resto del suono inudibile. Sopra i sei il vero comincia a sembrare finto"""
    x = bp(mix(*strati), lo, hi)
    if lungo:
        x = gate(x, lungo, sfuma)
    return trim(fat(x, d), -50)


def giri(i, largo=0.05):
    "ogni variante è un'altra registrazione e un'altra velocità: nel vero due colpi uguali non esistono"
    return 1 + largo * ((i * 3) % 7 - 3) / 3


def cadono(nomi, i, n, span, sp=(0.8, 1.2), dur=0.12, giu=0.4, t0=0.0):
    "n pezzi che ricadono, sempre più radi e più piano"
    r = np.random.default_rng(100 + i)
    uno = lambda: g(c(nomi, r.integers(99)), r.uniform(*sp), at=0.1, dur=dur * r.uniform(0.7, 1.4))
    return mix(*[(uno(), r.uniform(0.25, 1) * np.exp(-t / giu), t + t0) for t in np.sort(span * r.random(n) ** 1.5)])


def basso(n, sp=1.0, dur=None, hi=160):
    "il peso: di una registrazione resta solo ciò che si sente nello stomaco"
    x = bp(g(n, sp, dur=dur), 28, hi, 3)
    return x / (abs(x).max() + 1e-9)


# --- armi


def shot(i, q):
    "la Caldaia: un'arma automatica pesante. Più pressione, più colpi: più secca e più corta"
    k = giri(i, 0.03)
    if q == 1:
        return vero(
            [
                (g(c(PPSH, i), 0.92 * k, dur=0.11), 0.9, 0),
                (g(c(AK, i), 1.10 * k, dur=0.10), 0.8, 0),
                (bp(g(c(ECO, i), 1.0, dur=0.16), 200), 0.12, 0.01),
            ],
            4,
            0.10,
            0.06,
        )
    return vero(
        [
            (g(c(AK, i), (0.94 + 0.08 * q) * k, dur=0.4), 1, 0),
            (g(c(POMPA, i), 0.95 * k, dur=0.14), 0.45, 0.0005),
            (g(c(PPSH, i + 1), k, dur=0.1), 0.30, 0),
            (bp(g(c(ECO, i), 0.95 * k, dur=0.9 - 0.7 * q), 90), 0.75 - 0.2 * q, 0.004),
        ],
        4,
        0.80 - 0.6 * q,
        0.35,
    )


def punch(i):
    "il Punzone: un fucile da elefanti sparato con una mano sola, e il posto intero che risponde"
    k = giri(i, 0.04)
    return vero(
        [
            (g(c(POMPA, i), 0.80 * k, dur=0.5), 1.0, 0),
            (g(c(FUCILE, i), 0.88 * k, dur=0.9), 0.9, 0.0008),
            (g(c(AK, i), 0.90 * k, dur=0.12), 0.35, 0),
            (g(c(ECO_GRANDE, i), 0.84 * k, dur=2.0), 0.80, 0.006),
            (g(c(['mi_interaction2', 'mi_interaction1'], i), 0.95, dur=0.3), 0.07, 0.24),
        ],
        5,
        1.7,
        0.9,
    )


def latch(i):
    "ferro che si aggancia: un pulsante di metallo premuto davvero"
    return vero([(g(c(S('mi_button_press', 1, 2), i), 0.95 * giri(i), dur=0.3), 1, 0)], 2, 0.25, hi=11000)


def drum(i):
    "il caricatore che entra: una mano, un attrezzo, un incastro"
    x = [(g(c(S('mi_interaction', 2, 1), i), 0.9 * giri(i), dur=0.4), 1, 0)]
    return vero(x + [(g(c(['att_click_1', 'att_click_2'], i), 0.85, dur=0.1), 0.4, 0.09)], 2, 0.4, hi=11000)


def vent(i):
    "lo sfiato: una valvola che si apre e l'aria sotto pressione che esce"
    q = Q(1.1)
    aria = bp(noise(1.1), 900, 9000) * np.minimum(1, q / 0.012) * np.exp(-q / 0.28)
    soffio = g('v2_air_01', 0.8, dur=1.1) * np.exp(-q[: int(1.1 * R)] / 0.4)
    return vero([(g('mi_button_press2', 0.7, dur=0.2), 0.6, 0), (aria, 1.4, 0.02), (soffio, 0.4, 0.02)], 3, 0.9, 0.5)


# --- lame e ali

SPADATE = S('axe-swing-', 1, 2, 4, 5) + S('spear-swing-', 2, 4)


def swish(i, k=1.0):
    "un'arma pesante che taglia l'aria"
    a = g(c(SPADATE, i), 0.72 * k * giri(i), at=0.05, dur=0.6)
    b = bp(g(c(SPADATE, i + 2), 0.5 * k, at=0.05, dur=0.6), 160, 1200)
    return vero([(bp(a, 220), 1, 0), (bp(b, 160), 0.5, 0)], 3, 0.45, 0.15, lo=160, hi=9000)


def slam(i):
    "la lama calata a terra: ferro grosso, terra che si apre, sassi"
    k = giri(i)
    return vero(
        [
            (g(c(['v2_metal_05', 'b_metal_hit_06', 'v2_metal_05'], i), 0.55 * k, at=0.1, dur=0.18), 0.45, 0),
            (g(c(['b_rock_breaking_01', 'b_breaking_02'], i), 0.6 * k, at=0.1, dur=0.5), 0.9, 0),
            (basso(c(['cannon_04', 'cannon_01'], i), 0.8, 0.5, 300), 0.35, 0),
            (cadono(SASSI, i, 9, 0.5, (0.6, 1.0)), 0.5, 0.05),
        ],
        5,
        0.7,
        0.3,
        hi=9000,
    )


def wing(i, k=1.0, lungo=0.55):
    "un battito d'ali: penne larghe che spostano aria, senza fischi"
    r = np.random.default_rng(70 + i)
    aria = bp(g(c(SPADATE, i), 0.42 * k * giri(i), at=0.04, dur=lungo), 110, 1600)
    q = Q(lungo)
    colpo = bp(noise(lungo), 70, 480) * np.exp(-(((q - 0.10 / k) / (0.055 / k)) ** 2))
    penne = bp(g(c(S('rp_book_', 1, 2, 4), i), 0.62 * k * r.uniform(0.9, 1.1), at=0.08, dur=lungo * 0.8), 250, 5000)
    unita = lambda x: x / (abs(x).max() + 1e-9)
    return vero([(unita(aria), 0.8, 0), (unita(colpo), 1.0, 0), (unita(penne), 0.35, 0.03)], 3, lungo, 0.2, hi=6000)


def unfurl(i):
    "le ali si spalancano e l'aria sotto cede: un telone preso dal vento"
    q = Q(1.2)
    raffica = bp(noise(1.2), 60, 900) * np.minimum(1, q / 0.06) * np.exp(-q / 0.30)
    return vero(
        [
            (wing(i, 0.72, 0.8), 1, 0),
            (raffica / abs(raffica).max(), 0.7, 0.05),
            (wing(i + 1, 0.9, 0.5), 0.5, 0.16),
            (cadono(S('rp_book_', 1, 2, 3, 4), i, 5, 0.25, (0.7, 1.0), 0.15), 0.25, 0.02),
        ],
        4,
        1.1,
        0.6,
        hi=6000,
    )


# --- ciò che viene colpito: lo schianto del proiettile nella materia, poi quello che si stacca


def stone(i):
    k = giri(i)
    return vero(
        [
            (
                g(c(['b_rock_breaking_03', 'b_rock_hit_01', 'im:mining-1', 'im:mining-3'], i), 0.78 * k, dur=0.16),
                0.9,
                0,
            ),
            (g(c(['b_rock_breaking_01', 'b_breaking_02', 'rp_stones_02'], i), 0.8 * k, at=0.15, dur=0.22), 1, 0),
            (cadono(GHIAIA, i, 5, 0.20, (0.8, 1.2), 0.05), 0.40, 0.04),
        ],
        4,
        0.32,
        0.15,
        lo=170,
        hi=10000,
    )


def concrete(i):
    "sordo, poi polvere"
    k = giri(i)
    return vero(
        [
            (g(c(['b_rock_breaking_01', 'b_misc_07', 'b_breaking_02'], i), 0.58 * k, at=0.15, dur=0.3), 1, 0),
            (bp(g(c(['im:mining-2', 'im:mining-4', 'im:mining-5'], i), 0.6 * k, dur=0.14), None, 2500), 0.7, 0),
            (bp(g(c(['b_falling_01', 'b_rock_falling_01'], i), 0.6, at=0.1, dur=0.35), 300, 5000), 0.4, 0.03),
        ],
        4,
        0.34,
        0.18,
        lo=120,
        hi=6000,
    )


def wood(i):
    "il legno si apre: una crepa, qualche scheggia"
    k = giri(i, 0.08)
    return vero(
        [
            (
                g(c(['b_wood_breaking_01', 'v2_wood_04', 'rp_wood_01', 'b_wood_breaking_02'], i), 0.62 * k, dur=0.12),
                0.8,
                0,
            ),
            (g(c(SCHIANTI, i), 0.95 * k, at=0.2, dur=0.2), 0.9, 0),
            (g(c(FIBRE, i), 0.9 * k, at=0.15, dur=0.12), 0.45, 0.03),
        ],
        4,
        0.26,
        0.12,
        lo=110,
        hi=10000,
    )


def splinter(i):
    "una trave o un tronco che si spezza: geme, cede, ricade"
    k = giri(i, 0.08)
    r = np.random.default_rng(40 + i)
    fibre = [
        (g(c(FIBRE, i + j), k * r.uniform(0.55, 0.8), at=0.15, dur=0.12), 0.3 + 0.12 * j, 0.045 * j) for j in range(4)
    ]
    return vero(
        fibre
        + [
            (g(c(SCHIANTI, i), 0.55 * k, at=0.2, dur=0.6), 1, 0.13),
            (g(c(SCHIANTI, i + 1), 0.72 * k, at=0.2, dur=0.4), 0.8, 0.15),
            (basso(c(['cannon_04', 'bang_08'], i), 0.7, 0.4, 260), 0.25, 0.14),
            (cadono(ASSI, i, 5, 0.6, (0.6, 0.95), 0.2), 0.45, 0.28),
        ],
        5,
        1.1,
        0.5,
        lo=45,
        hi=9000,
    )


def glass(i):
    k = giri(i)
    return vero(
        [
            (g(c(SCHEGGE[:2] + ['b_breaking_01'], i), 0.82 * k, at=0.1, dur=0.3), 1, 0),
            (g(c(['b_wood_breaking_01', 'b_rock_hit_01'], i), 0.8 * k, dur=0.05), 0.35, 0),
        ],
        3,
        0.36,
        0.2,
        lo=250,
        hi=12000,
    )


def shatter(i):
    "una vetrata intera"
    k = giri(i)
    return vero(
        [
            (g(c(SCHEGGE, i), 0.7 * k, at=0.1, dur=0.8), 1, 0),
            (g('b_breaking_01', 0.75 * k, at=0.1, dur=1.1), 0.9, 0.01),
            (g(c(['b_misc_07', 'b_rock_breaking_01'], i), 0.6, at=0.1, dur=0.2), 0.4, 0),
            (cadono(SCHEGGE, i, 7, 0.7, (0.75, 1.1), 0.12), 0.4, 0.12),
        ],
        4,
        1.1,
        0.5,
        lo=120,
        hi=12000,
    )


def tile(i):
    "tegole: coccio secco"
    k = giri(i)
    return vero(
        [
            (g(c(S('b_breaking_', 2, 3) + ['rp_item_stone_03'], i), 0.9 * k, at=0.1, dur=0.28), 1, 0),
            (g(c(['b_rock_falling_08', 'b_rock_falling_09'], i), 0.75 * k, dur=0.2), 0.6, 0.004),
            (cadono(S('b_breaking_', 2, 3) + GHIAIA, i, 4, 0.2, (1.0, 1.3), 0.06), 0.35, 0.06),
        ],
        4,
        0.34,
        0.16,
        lo=150,
        hi=10000,
    )


def leaf(i):
    "foglie e fieno: carta vera, sfogliata in fretta"
    r = np.random.default_rng(60 + i)
    uno = lambda j: g(c(S('rp_book_', 1, 2, 3, 4), i + j), r.uniform(1.0, 1.5), at=0.35, dur=0.3)
    return vero([(uno(0), 1, 0), (uno(1), 0.6, 0.03 + 0.03 * r.random()), (uno(2), 0.4, 0.10)], 2, 0.36, 0.2, 300, 9000)


def metal(i):
    "lamiera e ferro presi in pieno: un colpo secco e sordo, che non resta a suonare"
    k = giri(i)
    a = g(c(['v2_metal_05', 'b_metal_hit_06', 'rp_metal_01', 'rp_metal_03'], i), 0.68 * k, at=0.1, dur=0.18)
    b = g(c(S('wm_metal_sheet_', 1, 3, 5), i), 0.7 * k, at=0.2, dur=0.14)
    x = mix((a, 1, 0), (spento(b, 5), 0.6, 0), (g(c(['v2_metal_hit_02', 'b_rock_hit_01'], i), 0.6, dur=0.04), 0.5, 0))
    return vero([(spento(x, 7), 1, 0)], 4, 0.20, 0.12, lo=110, hi=8500)


def ric(i):
    "schegge di ferro che graffiano: un sibilo corto, senza la nota che scende"
    a = g(c(['wf_ric1', 'v2_hit_03', 'v2_metal_hit_02'], i), 0.8 * giri(i), at=0.1, dur=0.14)
    return vero([(spento(a, 6), 1, 0)], 2, 0.13, 0.08, lo=400, hi=9000)


def flesh(i):
    "un proiettile nella carne: schiocco bagnato, corto"
    k = giri(i, 0.08)
    return vero(
        [
            (g(c(S('mud_', 5, 6, 25, 23), i), 0.78 * k, at=0.15, dur=0.16), 1, 0),
            (bp(g(c(S('im:punch-heavy-', 1, 3, 5), i), 0.85 * k, dur=0.12), 170), 0.6, 0),
            (g(c(S('mud_', 12, 13, 14, 4), i), 1.0 * k, at=0.15, dur=0.16), 0.35, 0.02),
        ],
        4,
        0.20,
        0.10,
        lo=110,
        hi=9000,
    )


def meat(i):
    "carne che si strappa, con qualcosa che si rompe dentro"
    k = giri(i, 0.08)
    return vero(
        [
            (g(c(S('mud_', 16, 12, 4, 17), i), 0.70 * k, at=0.1, dur=0.5), 1, 0),
            (g(c(S('mud_', 3, 5, 20), i), 0.60 * k, at=0.15, dur=0.3), 0.8, 0),
            (g(c(FIBRE, i), 0.62 * k, at=0.15, dur=0.18), 0.35, 0.01),
            (g(c(S('slime_', 9, 5, 13), i), 0.75 * k, at=0.1, dur=0.35), 0.30, 0.06),
        ],
        5,
        0.55,
        0.25,
        lo=45,
        hi=9000,
    )


def bone(i):
    "osso: uno schiocco e una crepa"
    k = giri(i, 0.08)
    return vero(
        [
            (g(c(['b_wood_breaking_02', 'b_wood_breaking_01', 'att_snap'], i), 0.62 * k, dur=0.06), 0.9, 0),
            (g(c(FIBRE, i), 1.05 * k, at=0.2, dur=0.10), 0.9, 0.002),
            (g(c(S('mud_', 5, 6), i), 0.8, at=0.15, dur=0.08), 0.35, 0.004),
        ],
        4,
        0.15,
        0.08,
        lo=130,
        hi=9000,
    )


def snap(i):
    "un arto che si stacca: l'osso cede, la carne segue"
    k = giri(i, 0.06)
    return vero(
        [
            (g(c(SCHIANTI, i), 0.72 * k, at=0.2, dur=0.24), 1, 0),
            (g(c(FIBRE, i + 1), 0.7 * k, at=0.15, dur=0.2), 0.7, 0.03),
            (g(c(S('mud_', 16, 4, 12), i), 0.75 * k, at=0.1, dur=0.4), 0.75, 0.05),
        ],
        5,
        0.48,
        0.2,
        lo=55,
        hi=9500,
    )


def salt(i):
    k = giri(i)
    return vero(
        [
            (g(c(S('v2_stones_', 1, 2, 3), i), 0.95 * k, dur=0.18), 1, 0),
            (g(c(['b_breaking_03', 'b_glass_breaking_01'], i), 0.9 * k, at=0.1, dur=0.2), 0.6, 0),
            (cadono(S('b_rock_falling_', 5, 6, 9), i, 5, 0.15, (0.9, 1.3), 0.05), 0.4, 0.03),
        ],
        3,
        0.26,
        0.12,
        lo=300,
        hi=11000,
    )


def goo(i):
    "sporco: melma che si stacca"
    k = giri(i, 0.08)
    return vero(
        [
            (g(c(S('mud_', 13, 20, 15, 4), i), 0.8 * k, at=0.35, dur=0.3), 1, 0),
            (g(c(S('slime_', 15, 16, 13, 6), i), 0.8 * k, at=0.25, dur=0.3), 0.5, 0.01),
        ],
        4,
        0.30,
        0.14,
        lo=80,
        hi=7000,
    )


def pop(i):
    "una chiazza che salta via"
    k = giri(i, 0.10)
    x = [(g(c(S('mud_', 6, 25, 15, 5), i), 1.0 * k, at=0.35, dur=0.14), 1, 0)]
    return vero(x + [(g(c(S('splash_', 10, 2), i), 0.9 * k, at=0.1, dur=0.2), 0.35, 0.02)], 3, 0.20, 0.1, 100, 8000)


def dirt(i):
    "terra e intonaco: un tonfo morbido e granelli"
    k = giri(i)
    return vero(
        [
            (bp(g(c(S('im:soft-heavy-', 1, 3, 2), i), 0.75 * k, dur=0.14), 160), 0.7, 0),
            (g(c(S('v2_footstep_', 1, 2), i), 0.7 * k, at=0.35, dur=0.2), 1, 0),
            (cadono(GHIAIA, i, 5, 0.14, (0.55, 0.9), 0.05), 0.35, 0.02),
        ],
        3,
        0.24,
        0.12,
        lo=110,
        hi=7000,
    )


def thud(i):
    "un peso che tocca terra: sordo, senza rimbombo"
    k = giri(i)
    a = bp(g(c(['b_hit_03', 'im:soft-heavy-1', 'im:soft-heavy-3'], i), 0.55 * k, at=0.2, dur=0.22), 110, 1500)
    b = bp(g(c(S('v2_footstep_', 2, 1), i), 0.5 * k, at=0.3, dur=0.2), 110, 2000)
    x = [
        (a / abs(a).max(), 1, 0),
        (b / abs(b).max(), 0.7, 0),
        (cadono(GHIAIA, i, 3, 0.1, (0.4, 0.6), 0.05), 0.12, 0.03),
    ]
    return vero(x, 4, 0.22, 0.12, lo=100, hi=2600)


def splash(i):
    "il rotolo di sporco che si spacca"
    k = giri(i)
    return vero(
        [
            (g(c(S('splash_', 4, 2, 11), i), 0.7 * k, at=0.1, dur=0.8), 0.9, 0),
            (g(c(S('mud_', 17, 16, 4), i), 0.6 * k, at=0.1, dur=0.6), 1, 0),
            (cadono(FANGO, i, 6, 0.5, (0.8, 1.2), 0.15), 0.35, 0.15),
        ],
        5,
        0.8,
        0.4,
        lo=45,
        hi=8000,
    )


def gore(i):
    "un corpo che scoppia"
    k = giri(i)
    return vero(
        [
            (g(c(S('bang_', 8, 5, 6), i), 0.62 * k, at=0.15, dur=0.35), 0.7, 0),
            (g(c(S('mud_', 17, 16, 4), i), 0.6 * k, at=0.1, dur=0.7), 1, 0.002),
            (g(c(SCHIANTI, i), 0.62 * k, at=0.2, dur=0.3), 0.55, 0.005),
            (g(c(S('splash_', 4, 2, 11), i), 0.7 * k, at=0.1, dur=0.8), 0.6, 0.02),
            (cadono(FANGO, i, 8, 0.7, (0.7, 1.1), 0.18), 0.45, 0.2),
        ],
        6,
        1.0,
        0.5,
        lo=40,
        hi=9000,
    )


def crumble(i):
    "un pezzo di muro che viene giù"
    k = giri(i)
    return vero(
        [
            (g(c(['b_rock_falling_01', 'b_rock_falling_03', 'b_rock_breaking_01'], i), 0.62 * k, at=0.08), 1, 0),
            (basso(c(['cannon_01', 'bang_08'], i), 0.6, 0.4, 200), 0.35, 0),
            (cadono(SASSI, i, 16, 0.8, (0.5, 0.95), 0.25), 0.8, 0.02),
            (cadono(GHIAIA, i + 5, 12, 0.9, (0.8, 1.1), 0.06), 0.3, 0.1),
        ],
        5,
        1.0,
        0.5,
        lo=45,
        hi=9000,
    )


def collapse(i):
    "una casa intera: cede, la valanga, gli ultimi sassi, la polvere"
    q = Q(2.6)
    polvere = bp(noise(2.6), 70, 900) * np.minimum(1, q / 0.25) * np.exp(-q / 0.8)
    return vero(
        [
            (g(c(SCHIANTI, i), 0.45, at=0.2, dur=0.7), 0.5, 0),
            (g(c(['b_rock_breaking_01', 'b_rock_falling_01'], i), 0.42, at=0.08), 1, 0.05),
            (basso(c(['cannon_01', 'cannon_04'], i), 0.45, 1.2, 180), 0.8, 0.04),
            (cadono(SASSI, i + 11, 34, 1.8, (0.38, 0.85), 0.4, 0.9), 1.1, 0.04),
            (cadono(ASSI, i, 5, 1.0, (0.5, 0.8), 0.3), 0.35, 0.2),
            (cadono(GHIAIA, i + 13, 26, 2.2, (0.7, 1.1), 0.07, 1.0), 0.35, 0.2),
            (polvere / abs(polvere).max(), 0.5, 0.05),
        ],
        7,
        2.5,
        1.2,
        lo=35,
        hi=9000,
    )


def boom(i):
    "un'esplosione vera: lo strappo, la botta, il rombo che rotola via, i detriti"
    k = giri(i)
    rombo = bp(g(c(ECO_GRANDE, i), 0.42 * k, dur=3.0), 40, 1500)
    return vero(
        [
            (g(c(S('bang_', 6, 1, 4), i), 0.55 * k, at=0.15, dur=1.4), 0.9, 0),
            (g(c(S('cannon_', 4, 1, 3), i), 0.55 * k, at=0.15, dur=1.4), 1, 0),
            (g(c(POMPA, i), 0.45 * k, dur=0.4), 0.8, 0),
            (basso('wf_rocket_strong_explosion', 0.8 * k, 1.8, 140), 0.22, 0.005),
            (rombo / abs(rombo).max(), 0.55, 0.02),
            (cadono(SASSI, i + 3, 16, 1.5, (0.55, 1.0), 0.2, 0.8), 0.28, 0.35),
        ],
        8,
        2.6,
        1.5,
        lo=30,
        hi=11000,
    )


# --- creature: gole vere, rallentate quanto basta a farle grandi


def roar(i):
    a, b = [
        ('cr_roar_05', 'be_growl_1'),
        ('cr_roar_06', 'be_growl_2'),
        ('cr_monster_20', 'be_growl_1'),
        ('cr_roar_02', 'be_growl_2'),
    ][i % 4]
    fondo = bp(g(b, 0.8, at=0.1, dur=1.8), 60, 1200)
    x = vero(
        [
            (g(a, 0.66, at=0.08, dur=1.7), 1, 0),
            (
                g(c(['cr_monster_18', 'cr_roar_03', 'cr_monster_05', 'cr_monster_10'], i), 0.55, at=0.08, dur=1.4),
                0.35,
                0.05,
            ),
            (fondo / abs(fondo).max(), 0.55, 0),
        ],
        5,
        1.7,
        0.7,
        lo=50,
        hi=8000,
    )
    return trim(hall(x, 1.1, 0.16).mean(1))


def grunt(i):
    gole = S('cr_grunt_', 4, 5, 1, 3) + S('cr_monster_', 8, 10, 18)
    return vero([(g(c(gole, i), 0.76 * giri(i), at=0.08, dur=0.6), 1, 0)], 4, 0.55, 0.2, lo=60, hi=7000)


def groan(i):
    a = g(c(['cr_die_02', 'cr_die_03', 'cr_misc_05', 'cr_monster_20'], i), 0.62, at=0.08, dur=1.1)
    b = bp(g(c(['be_voice', 'be_growl_2'], i), 0.7, at=0.1, dur=1.1), 60, 1500)
    return vero([(a, 1, 0), (b, 0.45, 0.02)], 4, 1.0, 0.4, lo=55, hi=6000)


def trill(i):
    "una pulce che avvisa: mandibole, a scatti"
    r = np.random.default_rng(80 + i)
    v = c(S('cr_bug_', 2, 11, 7, 1), i)
    x = [(g(v, r.uniform(0.75, 0.95), at=0.1, dur=0.14), 1 - 0.15 * j, 0.10 * j + 0.03 * r.random()) for j in range(3)]
    return vero(x, 3, 0.42, 0.12, lo=250, hi=8500)


def call(i):
    "il richiamo del branco: un urlo lungo, sentito da lontano"
    a = g(c(['cr_howl', 'cr_scream_02', 'cr_roar_06'], i), c([0.52, 0.55, 0.6], i), at=0.08, dur=1.6)
    b = g(c(['cr_roar_04', 'cr_monster_20', 'cr_howl'], i), 0.55, at=0.08, dur=1.5)
    x = vero([(a, 1, 0), (b, 0.5, 0.06)], 4, 1.5, 0.6, lo=70, hi=5000)
    return trim(hall(x, 2.0, 0.30).mean(1))


def swarm(i):
    "locuste: tante ali piccole tutte insieme"
    r = np.random.default_rng(90 + i)
    ali = S('cr_bug_', 3, 5, 8, 9, 12)
    x = [
        (g(c(ali, r.integers(99)), r.uniform(0.6, 1.0), at=0.05, dur=0.3), r.uniform(0.3, 1), 0.6 * r.random())
        for _ in range(26)
    ]
    return vero(x, 4, 0.8, 0.35, lo=300, hi=8000)


def caw(i):
    return vero([(g('sp:misc_crow', (0.92, 1.0, 0.85, 1.06)[i % 4], dur=0.5), 1, 0)], 3, 0.45, 0.15, hi=9000)


def winch(i):
    "una catena tirata su un cricco"
    a = g('mec_ratchet_harsh_2', 0.72, at=0.05, dur=1.3)
    b = bp(g('att_metal_hinge_1', 0.6, at=0.1, dur=1.3), 200, 5000)
    return vero([(a, 1, 0), (b, 0.35, 0), (g('rp_chain_03', 0.6, dur=1.2), 0.25, 0.05)], 3, 1.2, 0.3, hi=9000)


def flame(i):
    "una vampata"
    q = Q(0.8)
    aria = bp(noise(0.8), 120, 1600) * np.minimum(1, q / 0.05) * np.exp(-q / 0.2)
    return vero(
        [
            (g(c(S('rp_spell_fire_', 3, 4, 6), i), 0.7 * giri(i), at=0.1, dur=0.8), 0.8, 0),
            (aria / abs(aria).max(), 1, 0),
        ],
        3,
        0.65,
        0.35,
        lo=60,
        hi=8000,
    )


# --- il coro: soprani, contralti, tenori e bassi veri, in una chiesa. Solo nei miracoli

RE = [('B', 50), ('B', 57), ('T', 62), ('A', 66), ('A', 69), ('S', 74), ('S', 78)]
SOL = [('B', 47), ('B', 55), ('T', 62), ('A', 67), ('A', 71), ('S', 74), ('S', 79)]
RE_MINORE = [('B', 50), ('B', 57), ('T', 62), ('A', 65), ('A', 69), ('S', 74)]
VUOTO = [('B', 45), ('B', 50), ('T', 57), ('T', 62)]
FERMO = [('B', 46), ('T', 58), ('A', 65), ('A', 69), ('S', 74)]


def coro(note, v='ah', dura=1.0, sale=0.12, scende=0.8, seme=1):
    "ogni nota la cantano in tre, un po' fuori tempo e un po' stonati fra loro: è così che un coro sembra un coro"
    r = np.random.default_rng(seme)
    n = int((dura + scende) * R)
    q = np.arange(n) / R
    forma = np.sin(np.minimum(1, q / sale) * np.pi / 2) ** 2
    forma *= np.where(q > dura, np.maximum(0, 1 - (q - dura) / scende) ** 2, 1)
    o = np.zeros((n + 4800, 2))
    for s, m in note:
        for j, scarto in enumerate((-0.07, 0.02, 0.08)):
            x = voice(s, v, 'mf', m + scarto)
            a = int(r.uniform(0, 0.5) * R)
            y = x[a : a + n]
            y = y / (np.sqrt((y**2).mean()) + 1e-9) * 0.1
            t = int(r.uniform(0, 0.05) * R)
            lato = 0.5 + 0.35 * (j - 1)
            o[t : t + len(y)] += y * forma[: len(y), None] * [1.2 - lato, 0.2 + lato]
    return o


def chiesa(x, d=2, t=3.0, umido=0.45):
    return trim(fat(hall(x, t, umido, 0.03), d), -45)


def hopen(i):
    "l'aureola si apre: il coro prende fiato e sale"
    return chiesa(coro([('T', 57), ('T', 62), ('A', 69), ('S', 74)], 'oo', 0.5, 0.45, 0.6), 1, 2.4) * 0.85


def full(i):
    "il miracolo parte"
    return chiesa(smix((coro([RE, SOL][i % 2], 'ah', 0.9, 0.06, 1.1, i + 1), 1, 0), (tuono(0.5), 0.25, 0)), 3)


def polso(i):
    return chiesa(coro([('B', 50), ('T', 57), ('T', 62)], 'oh', 0.3, 0.1, 0.5), 1, 2.0)


def hempty(i):
    "niente Grazia: solo i bassi, piano, e si spengono"
    return chiesa(coro([('B', 45), ('B', 50)], 'oo', 0.35, 0.12, 0.6), 0, 1.8) * 0.8


def tuono(sp=0.6, dur=2.0):
    x = bp(g('v2_thunder_01', sp, at=0.4, dur=dur), 35, 900)
    return x / abs(x).max()


def bell(i):
    "qualcosa di enorme si annuncia: bassi e tuono"
    return chiesa(smix((coro(VUOTO, 'oh', 1.3, 0.25, 1.4), 1, 0), (tuono(0.5, 3), 0.5, 0)), 3)


def purify(i):
    "il nido è pulito: tre accordi, uno dopo l'altro, l'ultimo resta nell'aria"
    return chiesa(
        smix(
            (coro(FERMO, 'oh', 1.0, 0.25, 0.7, 1), 0.7, 0),
            (coro(SOL, 'ah', 1.0, 0.2, 0.7, 2), 0.85, 1.2),
            (coro(RE + [('S', 81)], 'ah', 2.6, 0.2, 2.0, 3), 1.1, 2.4),
            (tuono(0.45, 3), 0.35, 2.4),
        ),
        3,
        3.6,
        0.55,
    )


def parry(i):
    "il colpo fermato: ferro contro ferro, e un soffio di voci"
    lame = g(c(['axe-katana-1', 'axe-katana-3', 'sabre-katana-4'], i), 0.6, dur=0.4)
    x = vero([(spento(lame, 6), 0.8, 0), (slam(i), 0.8, 0)], 5, 0.7, 0.4)
    return trim(fat(smix((x, 1, 0), (chiesa(coro(RE[2:], 'ah', 0.25, 0.04, 0.6), 0, 2.0), 0.45, 0.01)), 3), -45)


def react(i):
    return trim(fat(smix((boom(i), 1, 0), (chiesa(coro(RE_MINORE, 'ah', 0.8, 0.08, 1.0, i + 5)), 0.5, 0.03)), 4), -45)


def phys(e, i):
    k = giri(i)
    if e == 0:  # fulmine: lo schianto vicino, poi il tuono che rotola
        return [
            (g(c(['mosin-nagant-near-shot1', 'model-12-near-shot1'], i), 0.6 * k, dur=0.4), 0.9, 0),
            (g(c(ECO_GRANDE, i), 0.5 * k, dur=2.0), 0.8, 0.01),
            (g('b_wood_breaking_01', 0.6, dur=0.1), 0.6, 0.015),
            (g('v2_thunder_01', 1.0, at=0.4, dur=2.2), 0.9, 0.05),
        ]
    if e == 1:  # sale
        return [
            (g('b_breaking_01', 0.6 * k, at=0.1, dur=1.0), 1, 0),
            (g(c(['b_rock_breaking_01', 'b_rock_falling_01'], i), 0.55 * k, at=0.1), 1, 0),
            (cadono(S('v2_stones_', 1, 2, 3), i, 14, 0.9, (0.7, 1.2), 0.1), 0.5, 0.08),
        ]
    if e == 2:  # fuoco
        q = Q(1.6)
        vampa = bp(noise(1.6), 60, 1300) * np.minimum(1, q / 0.05) * np.exp(-q / 0.45)
        return [
            (g(c(S('fw_', 3, 4), i), 0.55 * k, at=0.1, dur=1.6), 0.8, 0),
            (vampa / abs(vampa).max(), 1, 0),
            (g(c(S('rp_spell_fire_', 3, 4), i), 0.6 * k, at=0.1, dur=1.6), 0.6, 0.05),
        ]
    if e == 3:  # acqua
        return [
            (g(c(S('splash_', 4, 2), i), 0.48 * k, at=0.1, dur=1.4), 1, 0),
            (g('splash_11', 0.55 * k, at=0.1, dur=1.5), 0.8, 0.05),
            (basso('bang_08', 0.6, 0.5, 220), 0.6, 0),
        ]
    if e == 4:  # vento
        q = Q(1.5)
        raffica = bp(noise(1.5), 70, 1100) * np.exp(-(((q - 0.3) / 0.28) ** 2))
        return [
            (raffica / abs(raffica).max(), 1, 0),
            (g(c(SPADATE, i), 0.35 * k, at=0.05, dur=1.0), 0.7, 0.05),
        ]
    if e == 5:  # roccia
        return [(slam(i), 0.8, 0), (collapse(i)[: int(1.9 * R)], 1, 0.02)]
    if e == 6:  # acido
        return [
            (g(c(S('mud_', 17, 16), i), 0.55 * k, at=0.1, dur=1.0), 1, 0),
            (g('slime_13', 0.55 * k, at=0.1, dur=0.8), 0.7, 0),
            (bp(noise(1.2), 2500, 8000) * np.exp(-Q(1.2) / 0.4) * np.minimum(1, Q(1.2) / 0.08), 0.7, 0.03),
        ]
    # luce: l'aria che si apre
    return [(g(c(ECO_GRANDE, i + 1), 0.55 * k, dur=1.8), 0.9, 0), (tuono(0.6), 0.7, 0.02)]


CANTO = [
    (RE_MINORE, 'ah'),
    (FERMO, 'oh'),
    (RE_MINORE, 'ah'),
    (FERMO, 'oh'),
    (SOL, 'oh'),
    (VUOTO, 'oh'),
    (RE_MINORE, 'oh'),
    (RE, 'ah'),
]


def elem(e, i, grosso):
    x = vero(phys(e, i), 6 if grosso else 4, 1.9 if grosso else 0.6, 0.8 if grosso else 0.35, hi=10000)
    if grosso is not True:
        return x
    note, v = CANTO[e]
    voci = chiesa(coro(note, v, 1.0, 0.10, 1.2, e + 3), 1)
    return trim(fat(smix((x, 0.9, 0), (voci, 0.9 if e == 7 else 0.55, 0.05)), 3), -45)


# --- suoni continui


def ring(x, f=0.4):
    "giunta invisibile: la coda sfuma dentro la testa"
    n = int(f * R)
    w = np.linspace(0, 1, n) ** 0.5
    y = x[: len(x) - n].copy()
    y[:n] = y[:n] * w + x[-n:] * w[::-1]
    return np.tanh(y / (np.sqrt((y**2).mean()) * 4)) * 0.9


def onde(t, hz, da, seme=3):
    "un'intensità che va e viene a caso, `hz` volte al secondo, mai sotto `da`"
    r = np.random.default_rng(seme)
    n = max(int(t * hz), 4)
    y = r.random(n)
    y[-1] = y[0]
    return da + (1 - da) * np.interp(Q(t), np.linspace(0, t, n), y)


def lfire(i):
    x = raw('fw_loop')[30000 : 30000 + int(5 * R)]
    x = x / abs(x).max()
    return ring(x / (follow(x, 0.02, 0.3) + 0.08) * 0.3 + bp(noise(5), 60, 700) * onde(5, 7, 0.3))


def lhiss(i):
    return ring(bp(noise(4), 1500, 8000) * onde(4, 5, 0.8))


def larc(i):
    "corrente: scariche fitte e irregolari"
    r = np.random.default_rng(5)
    scatti = (r.random(int(4 * R)) > 0.9985) * r.uniform(0.3, 1, int(4 * R))
    x = sg.fftconvolve(scatti, np.exp(-Q(0.01) / 0.0015) * noise(0.01))[: int(4 * R)]
    return ring(bp(x, 900, 9000) * onde(4, 9, 0.15) ** 2)


def lhum(i):
    "le mani giunte: due bassi e due tenori che tengono la nota"
    return ring(bp(coro(VUOTO, 'oo', 6.0, 0.01, 0.01).mean(1)[4800 : 4800 + int(5.5 * R)], 80, 1800), 0.8)


def lscrape(i):
    "ferro trascinato sulla terra"
    r = np.random.default_rng(8)
    t = 4.0
    lame = ['sabre-draw-slow-2', 'col_big_knife_scrape_3', 'col_big_knife_scrape_6']
    ferro = np.concatenate([g(c(lame, j), 0.5)[2400:] for j in range(6)])
    ferro = np.resize(ferro, int(t * R))
    ferro = bp(ferro / (follow(ferro, 0.02, 0.15) + 0.05), 200, 2600)
    terra = mix(
        *[
            (g(c(GHIAIA, r.integers(99)), r.uniform(0.4, 0.8), dur=0.08), r.uniform(0.2, 1), t * r.random())
            for _ in range(90)
        ],
        n=int(t * R),
    )
    return ring(ferro / abs(ferro).max() * 0.5 + terra * 0.7 + bp(noise(t), 150, 900) * onde(t, 8, 0.4) * 0.6)


def lwind(i):
    "il vento addosso a chi vola: largo e scuro, a folate"
    t = 9.0
    return ring(
        bp(noise(t), 45, 420, 1) * onde(t, 1.3, 0.55, 1) + bp(noise(t), 300, 1500, 1) * onde(t, 2.1, 0.15, 2) * 0.35,
        1.0,
    )


# nome: (ricetta, quante varianti, altri argomenti)
KIT = {
    'Boiler(0)': (shot, 10, (0,)),
    'Boiler(1)': (shot, 10, (0.5,)),
    'Boiler(2)': (shot, 10, (1,)),
    'Punch': (punch, 4, ()),
    'Vent': (vent, 2, ()),
    'Latch': (latch, 2, ()),
    'Drum': (drum, 2, ()),
    'Swish': (swish, 6, ()),
    'Heave': (swish, 3, (0.75,)),
    'Wing': (wing, 5, ()),
    'Unfurl': (unfurl, 2, ()),
    'Flesh': (flesh, 10, ()),
    'Meat': (meat, 8, ()),
    'Bone': (bone, 8, ()),
    'Stone': (stone, 10, ()),
    'Concrete': (concrete, 8, ()),
    'Glass': (glass, 6, ()),
    'Tile': (tile, 6, ()),
    'Wood': (wood, 10, ()),
    'Metal': (metal, 8, ()),
    'Salt': (salt, 6, ()),
    'Dirt': (dirt, 8, ()),
    'Leaf': (leaf, 8, ()),
    'Goo': (goo, 8, ()),
    'Splash': (splash, 3, ()),
    'Slam': (slam, 4, ()),
    'Ricochet': (ric, 5, ()),
    'Snap': (snap, 6, ()),
    'Gore': (gore, 5, ()),
    'Shatter': (shatter, 4, ()),
    'Splinter': (splinter, 6, ()),
    'Crumble': (crumble, 6, ()),
    'Collapse': (collapse, 3, ()),
    'Boom': (boom, 4, ()),
    'Thud': (thud, 5, ()),
    'Roar': (roar, 4, ()),
    'Grunt': (grunt, 7, ()),
    'Groan': (groan, 4, ()),
    'Trill': (trill, 4, ()),
    'Call': (call, 3, ()),
    'HaloOpen': (hopen, 1, ()),
    'HaloFull': (full, 2, ()),
    'HaloEmpty': (hempty, 1, ()),
    'React': (react, 2, ()),
    'Parry': (parry, 3, ()),
    'Swarm': (swarm, 3, ()),
    'Caw': (caw, 4, ()),
    'Pulse': (polso, 1, ()),
    'Purify': (purify, 1, ()),
    'Pop': (pop, 8, ()),
    'Flame': (flame, 3, ()),
    'Bell': (bell, 1, ()),
    'Winch': (winch, 1, ()),
    'LoopFire': (lfire, 1, ()),
    'LoopHiss': (lhiss, 1, ()),
    'LoopArc': (larc, 1, ()),
    'LoopHum': (lhum, 1, ()),
    'LoopScrape': (lscrape, 1, ()),
    'LoopWind': (lwind, 1, ()),
}
for e in range(8):
    KIT[f'El({e}, true)'] = (elem, 1, (e, True))
    KIT[f'El({e}, false)'] = (elem, 3, (e, False))
    KIT[f'Blast({e})'] = (elem, 2, (e, 'solo'))


def tosa(x, db):
    "taglia le punte: in uno sparo durano un millesimo, l'orecchio non le sente ma tengono giù tutto il resto"
    y = sg.resample_poly(x / abs(x).max() * 10 ** (db / 20), 4, 1, axis=0)
    return sg.resample_poly(np.tanh(y), 1, 4, axis=0)[: len(x)]


def forza(x, quanto):
    "porta ogni variante alla stessa forza all'orecchio: un colpo più piano dell'altro sembra un difetto"
    m = bp(x if x.ndim == 1 else x.mean(1), 150)
    n = int(0.06 * R)
    p = np.sqrt(np.convolve(np.pad(m, (0, n)) ** 2, np.ones(n) / n, 'valid').max()) / abs(x).max()
    manca = np.clip(20 * np.log10(quanto / p), -30, 11)
    # le punte che non ci stanno: metà si tagliano, il resto lo abbassa il limitatore
    if manca > 0:
        return trim(fat(tosa(x, manca * 0.6), manca * 0.4, 0.97), -46)
    return trim(x / abs(x).max() * 0.97 * 10 ** (manca / 20), -46)


# chi deve sembrare enorme anche accanto a tutto il resto
FORTE = {
    'Boom': 0.40,
    'Collapse': 0.34,
    'Punch': 0.40,
    'Gore': 0.32,
    'Slam': 0.30,
    'Boiler(0)': 0.34,
    'Boiler(1)': 0.34,
    'Boiler(2)': 0.34,
    'React': 0.32,
    'Purify': 0.28,
}


def make(k):
    f, n, a = KIT[k]
    tutti = [f(a[0], i, a[1]) if f is elem else f(i, *a) for i in range(n)]
    return (
        tutti
        if k.startswith('Loop')
        else [forza(x, FORTE.get(k, 0.30 if k.endswith('true)') else 0.26)) for x in tutti]
    )
