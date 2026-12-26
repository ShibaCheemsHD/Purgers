"""Le materie vere, prima di diventare arcade: `kits.py` le colora, le accorda e le fonde con uno strumento."""

import dsp
from dsp import *

SUB = 0.42


def sub(f0, f1, *a):
    return drive(dsp.sub(f0 * 1.1, f1 * (1.4 if f1 < 48 else 1.12), *a), 1.8) * SUB


c = lambda l, i: l[i % len(l)]
AK = ['ak-47-near-shot%d' % i for i in (1, 2, 3, 4)]
SK = ['sks-near-shot%d' % i for i in (1, 2, 3, 4, 5)]
MO = ['mosin-nagant-near-shot%d' % i for i in (1, 2, 3, 4)]
SG = [
    'charles-daly-12ga-near-shot1',
    'nova-near-shot1',
    'model-12-near-shot1',
    'mossberg-near-shot2',
    'charles-daly-12ga-near-shot2',
    'nova-near-shot2',
]
FAR = [
    'mosin-nagant-mid-shot1',
    'sks-mid-shot1',
    'springfield-1917-3006-mid-shot1',
    'mosin-nagant-mid-shot3',
    'sks-mid-shot3',
    'marlin-336-mid-shot1',
]
BIG = ['charles-daly-12ga-mid-shot2', 'nova-mid-shot2', 'tikka-mid-shot1']


def bus(x, d, hi=3.0, lo=0.0, mud=-2.0):
    "ultimo passaggio: togli scatola, spingi peso e taglio, riempi fino al tetto"
    x = peq(peq(peq(x, 90, lo, 0.9), 380, mud, 0.9), 3600, hi, 0.7)
    return trim(fat(bp(x, 30), d))


def punch(i):
    "Punzone: scatto di metallo, un attimo di vuoto, poi un cannone"
    k = 1 - 0.05 * i
    p = 0.022
    body = mix(
        (g(c(SG, i), 0.50 * k, dur=0.30), 1, 0),
        (g(c(MO, i), 0.48 * k, dur=0.3), 0.9, 0),
        (g(c(['cannon_04', 'cannon_01', 'cannon_04'], i), 0.85 * k, at=0.25, dur=0.4), 0.8, 0.002),
        (g('bang_04', 0.8 * k, at=0.2, dur=0.4), 0.5, 0.002),
    )
    body = clip(body / abs(body).max(), 16) * np.exp(-np.maximum(np.arange(len(body)) / R - 0.10, 0) / 0.10)
    x = mix(
        (g('wm_metal_close_01', 0.9, dur=0.03), 0.55, 0),
        (crush(bp(g(c(AK, i), 0.8 * k, dur=0.08), 1300), 14000, 9), 0.9, p),
        (body, 1.05, p),
        (sub(150 * k, 40, 20, 0.15, 0.9), 1.45, p),
        (bp(g('pc:38', 0.8 * k), 35, 120) * 2, 0.7, p),
        (peq(bp(g(c(BIG, i), 0.70 * k, dur=1.2), 160), 2600, 5), 0.55, p + 0.02),
        (steam(0.12, 3000, 700, 14), 0.16, p + 0.05),
        (g('wm_metal_slam_01', 1.1 * k, dur=0.25), 0.34, p + 0.20),
        (g('metal_01', 1.0, dur=0.2), 0.22, p + 0.30),
    )
    return bus(x, 8, lo=1.5)


# --- materie: ognuna ha il suo registro, il suo tempo e il suo modo di rompersi
def flesh(i):
    "bagnato: schiaffo pieno, risucchio, niente schiocco secco"
    k = 1 + 0.06 * ((i * 3) % 5 - 2)
    x = mix(
        (dec(g(c(['im:punch-heavy-1', 'im:punch-heavy-3', 'im:punch-heavy-5'], i), 1.05 * k, at=0.2), 0.06), 1.0, 0),
        (
            g(c(['mud_03', 'mud_05', 'mud_08', 'mud_12', 'mud_14', 'mud_24'], i), 1.15 * k, at=0.2, dur=0.16),
            0.95,
            0.004,
        ),
        (g(c(['cr_slime_04', 'slime_05', 'slime_09', 'slime_13'], i), 1.3 * k, at=0.25, dur=0.14), 0.55, 0.018),
        (sub(150, 62, 40, 0.035, 0.18), 0.7, 0),
    )
    return bus(clip(x / abs(x).max(), 7), 3, hi=1)


def meat(i):
    k = 1 - 0.05 * i
    x = mix(
        (g('hit_04', 0.8 * k, at=0.3, dur=0.2), 0.8, 0),
        (g(c(['mud_14', 'mud_03', 'mud_12'], i), 0.7 * k, at=0.2, dur=0.4), 1, 0.003),
        (
            g(c(['wm_wood_cracking_02', 'wm_wood_cracking_04', 'b_wood_breaking_04'], i), 0.75 * k, at=0.2, dur=0.14),
            0.7,
            0.006,
        ),
        (g(c(['slime_13', 'slime_10', 'slime_05'], i), 0.8 * k, at=0.15, dur=0.35), 0.6, 0.05),
        (sub(130, 40, 24, 0.10, 0.5), 1.2, 0),
    )
    return bus(clip(x / abs(x).max(), 10), 5, hi=2)


def bone(i):
    "secchissimo: due o tre schiocchi in fila"
    k = 1 + 0.07 * (i % 4 - 1.5)
    r = np.random.default_rng(i)
    L = [
        (
            crush(
                g(
                    c(['wm_wood_hit_06', 'hit_01', 'hit_02', 'wm_wood_hit_03'], i + j),
                    (1.15 + 0.25 * j) * k,
                    at=0.2,
                    dur=0.045,
                ),
                15000,
                10,
            ),
            [1, 0.75, 0.5][j],
            t,
        )
        for j, t in enumerate((0, r.uniform(0.016, 0.024), r.uniform(0.040, 0.058)))
    ]
    x = mix(*L, (dec(bp(g('fo:chop', 1.2 * k), 900), 0.02), 0.6, 0))
    return bus(clip(x / abs(x).max(), 8), 3, hi=2, lo=-3)


def snapb(i):
    k = 1 - 0.06 * i
    x = mix(
        (
            g(c(['b_wood_breaking_04', 'b_wood_breaking_03', 'wm_wood_breaking_01'], i), 0.85 * k, at=0.25, dur=0.3),
            1,
            0,
        ),
        (g(c(AK, i), 0.9, dur=0.03), 0.7, 0),
        (g('wm_wood_cracking_02', 0.7 * k, at=0.2, dur=0.2), 0.9, 0.012),
        (g(c(['mud_05', 'mud_24'], i), 0.9, at=0.2, dur=0.15), 0.5, 0.02),
        (sub(140, 55, 30, 0.06, 0.3), 0.9, 0),
    )
    return bus(clip(x / abs(x).max(), 9), 4)


def stone(i, big=0):
    "schiocco di cava e ghiaia che rotola"
    k = (1 - 0.28 * big) * (1 + 0.05 * (i % 5 - 2))
    x = mix(
        (crush(bp(g(c(SK, i), 1.3 * k, dur=0.02), 1500), 14000, 9), 0.8, 0),
        (g(c(['im:mining-1', 'im:mining-3', 'im:mining-5'], i), 1.25 * k, dur=0.14), 1, 0),
        (
            g(
                c(['b_rock_breaking_01', 'b_rock_falling_01', 'b_rock_falling_02'], i),
                1.1 * k,
                at=0.2,
                dur=0.35 + 0.4 * big,
            ),
            0.85,
            0.008,
        ),
        (
            g(c(['v2_stones_01', 'v2_stones_02', 'b_rock_falling_04'], i), 1.0 * k, at=0.2, dur=0.30 + 0.3 * big),
            0.45,
            0.05,
        ),
        (sub(150, 75, 40, 0.03, 0.2), 0.35 + 0.8 * big, 0),
    )
    return bus(bp(clip(x / abs(x).max(), 6), 45 if big else 170), 4, hi=2)


def concrete(i, big=0):
    "sordo e largo: un pezzo che si stacca, poi polvere; niente punte"
    k = (1 - 0.2 * big) * (1 + 0.05 * (i % 5 - 2))
    q = np.arange(int(0.35 * R)) / R
    x = mix(
        (g(c(['slam_03', 'slam_04', 'door_close_04', 'wm_misc_06'], i), 0.95 * k, at=0.25, dur=0.22), 1, 0),
        (g(c(['im:mining-2', 'im:mining-4'], i), 0.72 * k, dur=0.16), 0.8, 0.001),
        (bp(noise(0.35), 300, 1500) * np.minimum(1, q / 0.03) * np.exp(-q / 0.09), 0.45, 0.01),
        (g('b_rock_falling_02', 0.62 * k, at=0.2, dur=0.3), 0.6, 0.04),
        (sub(120, 52, 30, 0.06, 0.3), 1.0, 0),
    )
    return bus(bp(clip(x / abs(x).max(), 8), None, 4200), 4, hi=0, lo=2, mud=1)


def wood(i, big=0):
    "cavo che bussa, poi la fibra che si strappa"
    k = (1 - 0.28 * big) * (1 + 0.05 * (i % 5 - 2))
    x = mix(
        (
            g(
                c(['wm_wood_hit_07', 'wm_wood_hit_05', 'wm_wood_hammer_01', 'wm_wood_misc_07'], i),
                1.0 * k,
                at=0.25,
                dur=0.16,
            ),
            1,
            0,
        ),
        (g(c(['v2_wood_hit_02', 'v2_wood_hit_03', 'b_wood_hit_01'], i), 1.05 * k, at=0.25, dur=0.12), 0.7, 0),
        (
            g(
                c(['b_wood_breaking_04', 'wm_wood_breaking_01', 'b_wood_breaking_03', 'wm_wood_cracking_01'], i),
                1.05 * k,
                at=0.2,
                dur=0.22 + 0.4 * big,
            ),
            0.75 + 0.3 * big,
            0.012,
        ),
        (
            g(
                c(['wm_wood_falling_01', 'wm_wood_falling_04', 'b_wood_falling_01'], i),
                1.15 * k,
                at=0.2,
                dur=0.25 + 0.6 * big,
            ),
            0.35 + 0.2 * big,
            0.08,
        ),
    )
    return bus(peq(clip(x / abs(x).max(), 6), 520, 5, 1.2), 4, hi=1, mud=0)


def glass(i, big=0):
    "solo in alto: scoppio e schegge che piovono"
    k = (1 - 0.15 * big) * (1 + 0.05 * (i % 5 - 2))
    B = ['b_glass_breaking_%02d' % j for j in (4, 1, 5, 6, 3, 2)]
    F = ['b_glass_falling_%02d' % j for j in (2, 3, 4, 1)]
    x = mix(
        (g(c(B, i), 0.92 * k, at=0.15, dur=0.28 + 0.4 * big), 1, 0),
        (g(c(['glass_03', 'glass_04', 'v2_glass_03'], i), 1.0 * k, at=0.2, dur=0.12), 0.7, 0),
        (bp(g(c(AK, i), 1.2, dur=0.02), 2000), 0.8, 0),
        (g(c(F, i), 1.0 * k, at=0.15, dur=0.35 + 0.5 * big), 0.5 + 0.2 * big, 0.06),
    )
    if big:
        x = mix((x, 1, 0), (sub(130, 55, 30, 0.05, 0.3), 0.7, 0), (g(c(B, i + 2), 0.75, at=0.15, dur=0.7), 0.7, 0.03))
    return bus(bp(clip(x / abs(x).max(), 7), 40 if big else 700), 4, hi=-2, lo=0, mud=0)


def metal(i):
    "lamiera pesante che resta a vibrare in basso: un tonfo di cisterna, non un campanello"
    k = 0.80 * (1 + 0.05 * (i % 5 - 2))
    x = mix(
        (g(c(['metal_10', 'metal_05', 'metal_07', 'metal_03', 'metal_04'], i), 0.80 * k, at=0.25, dur=0.55), 1, 0),
        (g(c(['v2_metal_hit_01', 'wm_metal_slam_01', 'metal_09'], i), 1.0 * k, at=0.25, dur=0.35), 0.8, 0),
        (
            bp(
                g(c(['wm_metal_hit_01', 'wm_metal_hit_03', 'wm_metal_sheet_05'], i), 0.8 * k, at=0.2, dur=0.10),
                900,
                5000,
            ),
            0.6,
            0,
        ),
        (g(c(MO, i), 1.0, dur=0.03), 0.6, 0),
    )
    return bus(bp(clip(x / abs(x).max(), 7), None, 6000), 4, hi=0, mud=3)


def salt(i):
    k = 1 + 0.06 * (i % 5 - 2)
    x = mix(
        (g(c(['v2_stones_03', 'v2_stones_02', 'b_breaking_01'], i), 1.25 * k, at=0.15, dur=0.22), 1, 0),
        (g(c(['im:mining-1', 'im:mining-4'], i), 1.7 * k, dur=0.05), 0.8, 0),
        (g(c(['b_breaking_02', 'b_breaking_03'], i), 1.4 * k, at=0.2, dur=0.13), 0.7, 0.004),
    )
    return bus(bp(clip(x / abs(x).max(), 6), 420), 3, hi=2)


def goo(i):
    k = 1 - 0.06 * (i % 4 - 1.5)
    x = mix(
        (g(c(['slime_15', 'slime_13', 'slime_16', 'mud_19', 'bubble_01'], i), 0.85 * k, at=0.2, dur=0.26), 1, 0),
        (g(c(['mud_11', 'mud_18', 'splash_10'], i), 0.9 * k, at=0.25, dur=0.10), 0.8, 0),
        (g(c(['slime_08', 'slime_03', 'slime_06'], i), 1.0 * k, at=0.2, dur=0.2), 0.5, 0.03),
        (sub(230, 80, 24, 0.05, 0.22), 0.6, 0.004),
    )
    return bus(clip(x / abs(x).max(), 6), 3, hi=-2, mud=2)


def dirt(i):
    k = 1 + 0.06 * (i % 5 - 2)
    q = np.arange(int(0.22 * R)) / R
    x = mix(
        (g(c(['v2_footstep_01', 'im:soft-heavy-1', 'im:soft-heavy-3'], i), 0.8 * k, at=0.2, dur=0.14), 1, 0),
        (sub(115, 52, 34, 0.045, 0.2), 1.1, 0),
        (bp(noise(0.22), 1200, 5200) * np.exp(-q / 0.05) * (rng.random(len(q)) > 0.90), 1.6, 0.01),
        (g(c(['b_rock_falling_05', 'b_rock_falling_08'], i), 1.0 * k, at=0.15, dur=0.14), 0.22, 0.05),
    )
    return bus(clip(x / abs(x).max(), 6), 3, hi=0)


def gore(i):
    "uccisione: attimo di vuoto, sfondamento, scoppio bagnato, pezzi che ricadono"
    k = 1 - 0.05 * i
    p = 0.03
    x = mix(
        (g(c(SG, i), 0.55 * k, dur=0.12), 0.8, p),
        (
            g(c(['b_wood_breaking_03', 'b_wood_breaking_04', 'wm_wood_breaking_01'], i), 0.62 * k, at=0.2, dur=0.35),
            1,
            p + 0.002,
        ),
        (g(c(['mud_16', 'mud_12', 'mud_17'], i), 0.65 * k, at=0.2, dur=0.5), 1.1, p + 0.008),
        (g(c(['splash_04', 'splash_02', 'splash_11'], i), 0.75 * k, at=0.25, dur=0.5), 0.6, p + 0.03),
        (g(c(['slime_09', 'slime_13', 'slime_05'], i), 0.7 * k, at=0.15, dur=0.45), 0.7, p + 0.10),
        (g(c(['mud_01', 'mud_13', 'mud_20'], i), 0.8, at=0.2, dur=0.25), 0.45, p + 0.34),
        (g('im:soft-heavy-2', 0.8, at=0.2, dur=0.2), 0.4, p + 0.42),
        (sub(130 * k, 38, 17, 0.14, 0.8), 1.5, p),
    )
    return bus(clip(x / abs(x).max(), 11), 6)


def thud(i):
    return bus(
        clip(
            mix(
                (g(c(['wm_wood_hit_09', 'im:soft-heavy-2', 'b_hit_07'], i), 0.8, at=0.25, dur=0.2), 1, 0),
                (sub(105, 42, 26, 0.08, 0.35), 1.1, 0),
                (g(c(['mud_24', 'v2_footstep_01'], i), 0.9, at=0.2, dur=0.1), 0.4, 0),
            ),
            5,
        ),
        3,
        hi=0,
    )


def boom(i):
    k = 1 - 0.06 * i
    p = 0.035
    body = mix(
        (g('cannon_01', 0.62 * k, at=0.2, dur=1.2), 1, 0),
        (g(c(['bang_04', 'bang_06', 'bang_01'], i), 0.55 * k, at=0.2, dur=1.2), 0.9, 0),
        (g('charles-daly-12ga-near-shot1', 0.35, dur=0.35), 1, 0),
        (g('cannon_04', 0.5 * k, at=0.2, dur=1.2), 0.8, 0.004),
    )
    body = peq(clip(body / abs(body).max(), 15), 600, 5, 0.5)
    x = mix(
        (body * np.exp(-np.arange(len(body)) / R / 0.55), 1, p),
        (crush(bp(g('mosin-nagant-near-shot1', 0.6, dur=0.1), 1100), 12000, 9), 0.9, p),
        (sub(120 * k, 30, 9, 0.42, 1.9), 1.2, p),
        (g('tikka-mid-shot1', 0.42, dur=2.0), 0.55, p + 0.05),
        (
            grains(
                ['b_rock_falling_01', 'b_rock_falling_02', 'b_rock_breaking_01', 'v2_stones_01'],
                20,
                1.3,
                (0.6, 1.2),
                0.7,
                0.25,
                i,
            ),
            0.40,
            p + 0.18,
        ),
        (bp(noise(1.6), 120, 900) * np.exp(-np.arange(int(1.6 * R)) / R / 0.45), 0.5, p + 0.02),
    )
    return bus(x, 9, lo=1.5)


def crumble(i):
    return bus(
        mix(
            (g(c(['b_rock_falling_01', 'b_rock_falling_03', 'b_rock_breaking_01'], i), 0.8, at=0.1), 1, 0),
            (g('b_rock_falling_02', 0.55, at=0.1), 0.9, 0.05),
            (sub(90, 45, 10, 0.15, 0.6), 0.6, 0),
        ),
        5,
        hi=1,
    )


def collapse(i):
    return bus(
        mix(
            (boom(i), 0.6, 0),
            (g('b_rock_falling_01', 0.45, at=0.1), 1, 0.05),
            (g('b_rock_falling_03', 0.6, at=0.1), 0.8, 0.25),
            (g('b_rock_breaking_01', 0.45, at=0.1), 0.9, 0.1),
            (g('b_wood_breaking_03', 0.5, at=0.1), 0.6, 0.3),
        ),
        8,
        lo=1.5,
    )


def slam(i):
    return bus(
        clip(
            mix(
                (g('slam_02', 0.7, at=0.25, dur=0.4), 1, 0),
                (bp(g(c(['axe-katana-1', 'axe-katana-3', 'sabre-katana-4'], i), 0.45, dur=0.3), 500, 5000), 0.6, 0),
                (stone(i, 1), 0.8, 0.004),
                (g('charles-daly-12ga-near-shot1', 0.6, dur=0.08), 0.7, 0),
                (sub(120, 40, 18, 0.14, 0.7), 1.4, 0),
            ),
            8,
        ),
        6,
        lo=1.5,
    )


# --- versi: mostri veri rallentati e raddoppiati
def beast(names, sp, dur, d, i, low=1.0):
    a = g('cr_' + c(names, i), sp, at=0.1, dur=dur)
    b = g('cr_' + c(names, i + 1), sp * 0.62, at=0.1, dur=dur)
    x = mix((a, 1, 0), (b, 0.9 * low, 0.01), (a * np.sin(2 * np.pi * 34 * np.arange(len(a)) / R), 0.5, 0))
    return bus(clip(x / abs(x).max(), d), 4, hi=1)


def roar(i):
    return trim(fat(hall(beast(['roar_01', 'roar_05', 'monster_12', 'roar_03'], 0.62, 1.6, 9, i, 1.3), 1.2, 0.25), 4))


def grunt(i):
    return beast(['grunt_01', 'grunt_06', 'monster_03', 'attack_02', 'grunt_03', 'monster_15'], 0.80, 0.45, 7, i)


def groan(i):
    return beast(['die_01', 'die_03', 'hurt_02', 'monster_16'], 0.62, 1.0, 7, i)


# --- teatro: re maggiore e re minore, coro vero, organo, timpani
DM = [38 + 12, 45 + 12 - 12, 54 + 0, 62, 66, 69, 74, 78]
DMAJ = [('B', 50), ('B', 57), ('T', 62), ('T', 66), ('A', 69), ('A', 74), ('S', 78), ('S', 81)]
DMIN = [('B', 50), ('B', 57), ('T', 62), ('T', 65), ('A', 69), ('S', 74), ('S', 77)]
EL = ['Bolt', 'Salt', 'Fire', 'Water', 'Wind', 'Rock', 'Acid', 'Light']


def phys(e, i):
    k = 1 - 0.05 * i
    if e == 0:
        return mix(
            (crush(bp(g('mosin-nagant-near-shot1', 0.55 * k, dur=0.16), 900), 13000, 8), 1, 0),
            (clip(g('springfield-1917-3006-mid-shot2', 0.5 * k, dur=1.6), 12), 0.8, 0),
            (clip(g('cannon_03', 0.6 * k, at=0.2, dur=0.8), 8), 0.7, 0.01),
            (
                bp(noise(0.5), 2500, 9000)
                * (rng.random(int(0.5 * R)) > 0.93)
                * np.exp(-np.arange(int(0.5 * R)) / R / 0.12),
                2.0,
                0.02,
            ),
            (sub(110, 32, 12, 0.35, 1.4), 1.4, 0),
            (g('v2_thunder_01', 1.1, at=0.5, dur=2.0), 0.7, 0.1),
        )
    if e == 1:
        return mix(
            (g('b_breaking_01', 0.6 * k, at=0.1, dur=0.9), 1, 0),
            (glass(i, 1), 0.7, 0),
            (g('b_rock_breaking_02', 0.8, at=0.1, dur=0.9), 0.8, 0.02),
            (sub(120, 38, 16, 0.2, 0.9), 1.2, 0),
            (g('nova-near-shot1', 0.5, dur=0.15), 0.8, 0),
        )
    if e == 2:
        return mix(
            (clip(g('bang_01', 0.5 * k, at=0.15, dur=1.3), 12), 1, 0),
            (clip(g('fw_03', 0.55 * k, at=0.1, dur=1.6), 8), 0.8, 0.03),
            (
                bp(noise(1.5), 200, 3000)
                * np.minimum(1, np.arange(int(1.5 * R)) / R / 0.06)
                * np.exp(-np.arange(int(1.5 * R)) / R / 0.4),
                0.7,
                0,
            ),
            (sub(115, 34, 10, 0.4, 1.6), 1.5, 0),
        )
    if e == 3:
        return mix(
            (g('splash_04', 0.5 * k, at=0.2, dur=1.2), 1, 0),
            (g('splash_11', 0.6 * k, at=0.1, dur=1.5), 0.8, 0.05),
            (g('splash_02', 0.5, at=0.1, dur=1.2), 0.8, 0),
            (sub(105, 36, 10, 0.35, 1.3), 1.5, 0),
            (g('bang_08', 0.6, at=0.2, dur=0.6), 0.6, 0),
        )
    if e == 4:
        q = np.arange(int(1.3 * R)) / R
        f = np.exp(-(((q - 0.25) / 0.22) ** 2))
        return mix(
            (bp(noise(1.3), 250, 1400) * f * 3, 1, 0),
            (bp(noise(1.3), 1800, 6000) * f**2, 0.7, 0),
            (g('v2_air_01', 0.6, at=0.05, dur=1.0), 0.6, 0.1),
            (sub(90, 40, 6, 0.35, 1.2), 1.1, 0.12),
            (g('axe-swing-2', 0.8, at=0.1), 0.6, 0.1),
        )
    if e == 5:
        return mix((slam(i), 1, 0), (collapse(i)[: int(1.8 * R)], 0.9, 0.02), (sub(95, 28, 9, 0.45, 1.6), 1.4, 0))
    if e == 6:
        return mix(
            (g('slime_13', 0.55 * k, at=0.1, dur=0.8), 1, 0),
            (g('mud_17', 0.6, at=0.1, dur=1.0), 1, 0.02),
            (steam(0.35, 7000, 2500, 3), 0.55, 0.05),
            (g('bubble_01', 0.7, at=0.1, dur=0.7), 0.6, 0.2),
            (sub(140, 45, 12, 0.2, 0.9), 1.2, 0),
        )
    return mix(
        (crush(bp(g('sks-near-shot1', 0.6, dur=0.1), 1200), 14000, 9), 0.8, 0),
        (sub(130, 42, 10, 0.35, 1.4), 1.3, 0),
        (clip(g('fw_01', 0.7 * k, at=0.2, dur=0.8), 6), 0.7, 0),
    )


def elem(e, i, big):
    if big == 'p':
        p = phys(e, i)
        return bus(peq(clip(p / abs(p).max(), 7), 900, 3, 0.6), 5)
    n, v = VO[e]
    p = phys(e, i)
    p = clip(p / abs(p).max(), 7 if big else 5)
    if not big:
        return bus(p[: int(0.45 * R)] * np.linspace(1, 0, len(p[: int(0.45 * R)])) ** 0.7, 3)
    C = stab(
        n,
        v,
        0.9 if e != 7 else 1.3,
        0.9,
        [n[0][1] - 12 if n[0][1] > 49 else n[0][1], n[0][1], n[1][1]],
        {0: 38, 1: 45, 2: 38, 3: 46, 4: 41, 5: 38, 6: 39, 7: 38}[e],
        0.6,
        ch=1.15 if e in (7, 4, 3) else 0.9,
        seed=e + i,
    )
    return trim(fat(smix((peq(fat(bp(p, 30), 6), 3000, 2), 0.85, 0), (C, 1.0, 0.03)), 7))


def flame(i):
    return bus(clip(g(c(['fw_01', 'fw_05'], i), 0.7, at=0.1, dur=0.4), 5), 3)
