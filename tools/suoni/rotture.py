"""Come suona ogni materia quando si rompe.

Qui non ci sono note: niente marimba, legnetti o tamburi accordati, che alla lunga stancano e fanno sembrare tutto un
campanello. Il carattere arcade lo danno il taglio netto, la botta che cade, il morso della saturazione e i pezzi che
ricadono a caso, mai a tempo. `materie.py` dà la registrazione vera da cui si parte.
"""

import materie
from dsp import *
from tocco import fine

c = lambda l, i: l[i % len(l)]
SASSI = [
    'b_rock_falling_03',
    'b_rock_falling_04',
    'b_rock_falling_05',
    'b_rock_falling_08',
    'rp_stones_01',
    'rp_stones_04',
]
GHIAIA = ['v2_stones_01', 'v2_stones_02', 'v2_stones_03', 'rp_item_stone_02', 'rp_item_stone_04']
FIBRE = ['wm_wood_cracking_01', 'wm_wood_cracking_02', 'wm_wood_cracking_03', 'wm_wood_cracking_04']
SCHEGGE = ['b_wood_breaking_03', 'b_wood_breaking_04', 'wm_wood_breaking_01', 'wm_wood_breaking_02']
ASSI = ['wm_wood_falling_01', 'wm_wood_falling_02', 'wm_wood_falling_03', 'wm_wood_falling_05', 'b_wood_falling_01']


def botta(f0=170, f1=52, t=0.05):
    "il peso sotto: una caduta troppo svelta per essere una nota"
    return materie.sub(f0, f1, 42, t, 0.3)


def morso(x, d=9):
    "compresso e tosato, come da un cabinato"
    return tnh(x / (abs(x).max() + 1e-9) * 10 ** (d / 20))


def pezzi(nomi, i, n, span, sp=(0.8, 1.4), dur=0.09, t0=0.03, giu=0.45):
    "n pezzi che ricadono, sempre più radi e più piano"
    r = np.random.default_rng(100 + i)
    t = np.sort(span * r.random(n) ** 1.5) + t0
    uno = lambda: g(c(nomi, r.integers(99)), r.uniform(*sp), at=0.15, dur=dur)
    return mix(*[(uno(), r.uniform(0.4, 1) * np.exp(-q / giu), q) for q in t])


def strappo(i, n, span, k=1.0):
    "le fibre cedono una dopo l'altra, sempre più fitte, fino allo schianto"
    r = np.random.default_rng(40 + i)
    t = span * (1 - np.sort(r.random(n))[::-1] ** 1.6)
    t[0] = 0
    uno = lambda: g(c(FIBRE, r.integers(99)), k * r.uniform(0.7, 1.5), at=0.15, dur=0.05)
    return mix(*[(uno(), 0.35 + 0.65 * q / span, q) for q in t])


def materia(strati, lim, d=5, db=7.0, **k):
    x = mix(*strati)
    return fine(gate(spento(x / abs(x).max(), db), lim, 0.09), d, **k)


def stone(i, big=0):
    "mattone e roccia: schianto, granella, sassi che rotolano"
    k = (1 - 0.22 * big) * (1 + 0.05 * (i % 5 - 2))
    crepa = g(c(['b_rock_breaking_01', 'rp_stones_02', 'b_rock_breaking_02'], i), 0.8 * k, at=0.2, dur=0.2)
    return materia(
        [
            (morso(fall(materie.stone(i, big), 5, 0.02)), 1, 0),
            (morso(crepa, 12), 0.8, 0),
            (botta(160, 58, 0.045), 1.1, 0),
            (pezzi(SASSI + GHIAIA, i, 6 + 5 * big, 0.2 + 0.25 * big), 0.8, 0.03),
        ],
        0.26 + 0.25 * big,
        hi=1,
    )


def concrete(i):
    "cemento: sordo e largo, poi polvere"
    q = Q(0.3)
    k = 1 + 0.05 * (i % 5 - 2)
    crepa = g(c(['b_rock_breaking_02', 'b_rock_falling_01', 'b_rock_falling_02'], i), 0.55 * k, at=0.2, dur=0.24)
    return materia(
        [
            (morso(materie.concrete(i), 8), 1, 0),
            (morso(crepa, 12), 0.9, 0),
            (botta(130, 44, 0.06), 0.9, 0),
            (bp(noise(0.3), 250, 2200) * np.minimum(1, q / 0.02) * np.exp(-q / 0.08), 0.5, 0.01),
            (pezzi(SASSI, i + 7, 6, 0.18, (0.5, 0.9)), 1.0, 0.03),
        ],
        0.27,
        hi=-1,
        top=7000,
    )


def wood(i, big=0):
    "legno: si strappa e si scheggia; quello grosso prima geme, poi cede"
    k = (1 - 0.25 * big) * (1 + 0.05 * (i % 5 - 2))
    p = 0.10 * big
    l = [
        (morso(g(c(SCHEGGE, i), 0.85 * k, at=0.2, dur=0.2 + 0.2 * big), 12), 1, p),
        (morso(g(c(FIBRE, i + 1), 0.6 * k, at=0.15, dur=0.14), 10), 0.8, p),
        (g(c(['wm_wood_hit_05', 'v2_wood_hit_03', 'wm_wood_hit_09'], i), 0.8 * k, at=0.25, dur=0.1), 0.7, p),
        (botta(190, 70, 0.035), 0.8 + 0.5 * big, p),
        (strappo(i + 20, 5, 0.07, 1.3), 0.5, p + 0.03),
    ]
    if big:
        l += [
            (strappo(i, 9, 0.11, 0.8), 0.8, 0),
            (pezzi(ASSI, i, 5, 0.4, (0.7, 1.1), 0.16), 0.75, p + 0.08),
        ]
    return materia(l, 0.17 + 0.48 * big, hi=1)


def glass(i, big=0):
    "vetro: uno scroscio di schegge, senza il tintinnio"
    k = 1 + 0.05 * (i % 5 - 2)
    lastra = bp(fall(materie.glass(i, big), 4 + 2 * big, 0.1), 700)
    rotta = bp(g(c(['b_glass_breaking_01', 'b_glass_breaking_03'], i), 0.7 * k, at=0.15, dur=0.2), 500)
    schegge = ['b_glass_breaking_03', 'b_glass_falling_01', 'b_glass_falling_03']
    return materia(
        [
            (morso(lastra, 10), 1, 0),
            (morso(rotta, 10), 0.8, 0),
            (botta(210, 80, 0.03), 0.5 + 0.6 * big, 0),
            (pezzi(schegge, i, 5 + 6 * big, 0.2 + 0.4 * big, (0.9, 1.3), 0.06), 0.5, 0.05),
        ],
        0.24 + 0.36 * big,
        db=5.0,
        hi=0,
        mid=0,
        top=15000,
    )


def tile(i):
    "coccio: tegole e terracotta, secco e vuoto"
    k = 1 + 0.06 * (i % 5 - 2)
    return materia(
        [
            (morso(g(c(['pot_02', 'pot_01'], i), 1.25 * k, at=0.2, dur=0.09), 8), 0.7, 0),
            (morso(g(c(['b_breaking_01', 'b_breaking_03', 'b_breaking_02'], i), 0.95 * k, at=0.15, dur=0.2), 10), 1, 0),
            (botta(200, 80, 0.03), 0.6, 0),
            (pezzi(GHIAIA + ['b_breaking_02', 'rp_item_stone_03'], i, 6, 0.22, (0.8, 1.2)), 0.7, 0.03),
        ],
        0.25,
        db=6.0,
        hi=1,
    )


def leaf(i):
    "foglie e fieno: un fruscio che si apre e si richiude"
    r = np.random.default_rng(60 + i)
    q = Q(0.34)
    onda = np.interp(q, np.linspace(0, 0.34, 24), r.random(24))
    aria = bp(noise(0.34), 2200, 9000) * np.minimum(1, q / 0.025) * np.exp(-q / 0.10) * (0.3 + 0.7 * onda)
    x = mix(
        (
            g(c(['rp_book_01', 'rp_book_02', 'rp_book_04', 'rp_book_03'], i), r.uniform(1.2, 1.6), at=0.1, dur=0.3),
            0.7,
            0,
        ),
        (aria, 1.6, 0),
        (pezzi(FIBRE, i, 3, 0.15, (1.6, 2.2), 0.02), 0.25, 0.02),
    )
    return fine(gate(spento(x / abs(x).max()), 0.26, 0.09), 1, 0, 0, 12000)


def metal(i):
    "lamiera e ferro: l'unica materia che può vibrare, ma smorzata e in basso"
    k = 1 + 0.05 * (i % 5 - 2)
    fogli = ['wm_metal_sheet_03', 'wm_metal_sheet_01', 'wm_metal_sheet_05', 'wm_metal_sheet_02']
    x = mix(
        (morso(materie.metal(i), 6), 1, 0),
        (morso(g(c(fogli, i), 0.75 * k, at=0.2, dur=0.3), 9), 0.8, 0),
        (botta(180, 60, 0.04), 0.6, 0),
        (morso(g(c(['wm_metal_hit_02', 'wm_metal_hit_04', 'wm_metal_hit_01'], i), 0.6 * k, at=0.2, dur=0.12)), 0.8, 0),
    )
    return fine(gate(spento(x / abs(x).max(), 13), 0.30, 0.10), 4, 0, 3, 12000)


def ric(i):
    "colpo che rimbalza sul ferro: lamiera graffiata e una coda di scintille"
    q = Q(0.12)
    lama = g(c(['wm_metal_hit_02', 'wm_metal_hit_04', 'wm_metal_hit_01'], i), 0.8 + 0.06 * (i % 4), at=0.2, dur=0.1)
    x = mix(
        (morso(lama), 1, 0),
        (bp(noise(0.12), 4000, 12000) * np.exp(-q / 0.03) * (rng.random(len(q)) > 0.8), 1.0, 0.005),
    )
    return fine(gate(spento(x / abs(x).max(), 8), 0.10, 0.05), 1, 0, 1, 13000)


def flesh(i):
    "carne: schiaffo bagnato"
    return materia(
        [
            (morso(wah(materie.flesh(i), 500, 2600, 0.05, 2.5, 0, 0.6)), 1, 0),
            (botta(190, 60, 0.035), 0.9, 0),
            (morso(g(c(['mud_16', 'mud_12', 'mud_17', 'mud_13'], i), 1.0, at=0.2, dur=0.12)), 0.6, 0.012),
        ],
        0.15,
        hi=0,
        top=12000,
    )


def meat(i):
    "un pezzo di carne che si strappa: fibra, sugo, tonfo"
    return materia(
        [
            (morso(wah(materie.meat(i), 350, 2200, 0.10, 2.5, 0, 0.7)), 1, 0),
            (strappo(i + 9, 7, 0.10, 0.6), 0.5, 0),
            (morso(g(c(['slime_13', 'slime_09', 'mud_01', 'slime_05'], i), 0.6, at=0.15, dur=0.3)), 0.7, 0.05),
            (botta(150, 42, 0.09), 1.3, 0),
        ],
        0.33,
        6,
    )


def bone(i):
    "osso: una crepa secca e due briciole"
    k = 1 + 0.07 * (i % 5 - 2)
    return materia(
        [
            (morso(g(c(SCHEGGE, i), 1.35 * k, at=0.25, dur=0.05), 12), 1, 0),
            (morso(g(c(FIBRE, i), 0.85 * k, at=0.15, dur=0.07), 12), 1, 0.002),
            (botta(240, 95, 0.02), 0.6, 0),
            (pezzi(FIBRE, i, 3, 0.06, (1.3, 2.0), 0.02), 0.5, 0.02),
        ],
        0.12,
        mid=1,
        top=13000,
    )


def snap(i):
    "arto che si stacca: osso che cede e carne dietro"
    k = 1 - 0.05 * i
    return materia(
        [
            (morso(fall(materie.snapb(i), 6, 0.03), 10), 1, 0),
            (strappo(i + 3, 6, 0.05, 0.9), 0.7, 0),
            (morso(g(c(SCHEGGE, i + 1), 0.7 * k, at=0.2, dur=0.16), 12), 0.8, 0.03),
            (botta(150, 48, 0.06), 1.1, 0.03),
        ],
        0.27,
        6,
    )


def salt(i):
    return materia(
        [(morso(bp(materie.salt(i), 700)), 1, 0), (pezzi(GHIAIA, i, 9, 0.12, (1.3, 2.0), 0.03), 0.8, 0.01)],
        0.17,
        mid=0,
        hi=2,
        top=16000,
    )


def goo(i):
    "sporco: ventosa che si stacca"
    return materia(
        [
            (morso(wah(materie.goo(i), 350, 1900, 0.08, 2.5, 0, 0.5)), 1, 0),
            (morso(g(c(['mud_18', 'mud_19', 'mud_20', 'mud_11'], i), 0.75, at=0.2, dur=0.18)), 0.8, 0.02),
            (botta(200, 60, 0.04), 0.7, 0),
        ],
        0.22,
        hi=-2,
        top=9000,
    )


def pop(i):
    "una chiazza che salta via: schiocco di bolla, svelto, poi bagnato"
    q = Q(0.045)
    f = 170 * 2 ** (2.4 * (q / 0.045) ** 1.3 + 0.08 * (i % 5 - 2))
    bolla = end(np.sin(2 * np.pi * np.cumsum(f) / R) * np.minimum(1, q * 900), 6)
    return fine(gate(mix((tnh(bolla * 2), 0.8, 0), (goo(i), 0.8, 0.012)), 0.16, 0.07), 3, -1, 1, 9000)


def dirt(i):
    return materia(
        [
            (morso(svf(materie.dirt(i), 3000, 1.0)), 1, 0),
            (botta(130, 50, 0.035), 0.35, 0),
            (pezzi(GHIAIA, i, 6, 0.09, (0.5, 0.9), 0.04), 0.9, 0.01),
        ],
        0.16,
        3,
        hi=-2,
        top=9000,
    )


def thud(i):
    return materia([(materie.thud(i), 1, 0), (botta(120, 42, 0.07), 1.2, 0)], 0.17, 3, hi=-4, top=3500)


def crumble(i, n=16, span=0.5):
    "muro che si sbriciola: tonfi grossi, poi una colata di sassi"
    return materia(
        [
            (morso(materie.crumble(i)[: int(0.5 * R)], 7), 1, 0),
            (pezzi(SASSI, i, n, span, (0.45, 1.0), 0.14, 0.0), 1.3, 0),
            (pezzi(GHIAIA, i + 5, n, span, (0.8, 1.3), 0.05, 0.05), 0.9, 0),
            (botta(110, 40, 0.08), 0.7, 0),
            (botta(120, 46, 0.06), 0.4, 0.13 + 0.03 * i),
        ],
        0.55,
        5,
        hi=3,
        top=11000,
    )


def collapse(i):
    "crollo intero: la botta, la valanga, gli ultimi pezzi"
    q = Q(1.5)
    polvere = bp(noise(1.5), 120, 1400) * np.minimum(1, q / 0.10) * np.exp(-q / 0.45)
    return materia(
        [
            (morso(materie.crumble(i), 8), 1, 0.02),
            (morso(g(c(['cannon_01', 'v2_thunder_01'], i), 0.5, at=0.2, dur=1.2), 8), 0.8, 0),
            (pezzi(SASSI, i + 11, 26, 1.0, (0.35, 0.9), 0.2, 0.03, 0.7), 1.5, 0),
            (pezzi(GHIAIA, i + 13, 24, 1.2, (0.7, 1.2), 0.06, 0.15, 0.8), 0.9, 0),
            (polvere, 0.9, 0),
            (botta(110, 34, 0.16), 1.0, 0),
            (botta(100, 38, 0.10), 0.6, 0.24),
        ],
        1.45,
        7,
        hi=3,
        top=11000,
    )


def latch(i):
    "ferro che si aggancia: due scatti, nessuna nota"
    a = g(c(['wm_metal_close_01', 'metal_01'], i), 0.9, dur=0.05)
    b = g(c(['wm_metal_hit_01', 'wm_metal_sheet_04'], i), 1.0, dur=0.05)
    return fine(spento(mix((a, 0.9, 0), (b, 1, 0.045), (botta(200, 90, 0.02), 0.5, 0.045)), 9), 2)


def trill(i):
    "una pulce che avvisa: la sua gola, a scatti"
    r = np.random.default_rng(80 + i)
    v = c(['rp_misc_01', 'rp_misc_04', 'rp_misc_03'], i)
    uno = lambda j: g(v, r.uniform(1.3, 1.6) + 0.1 * j, at=0.15, dur=0.06)
    x = mix(*[(uno(j), 1 - 0.12 * j, 0.062 * j + 0.012 * r.random()) for j in range(4)])
    return fine(spento(morso(x, 8), 9), 3, 1, 1)
