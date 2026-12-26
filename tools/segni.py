#!/usr/bin/env python3
"""Disegna i segni dei miracoli in assets/segni.png: figure piatte a due inchiostri, come cartelli di sicurezza.

Uso: python3 tools/segni.py   (servono numpy e pillow)
Regola: sempre il terreno in sezione, e ciò che il miracolo gli fa. Ogni riga ha due tracciati SVG in una casella
100x100: la sagoma, e la forza che agisce. Nell'immagine la sagoma sta nel rosso e la forza nel verde; l'ordine è
quello di `CARDS` in src/sim/deck.rs.
"""
import math
import re

import numpy as np
from PIL import Image, ImageDraw

SIDE, OVER = 160, 4
SIGNS = [
    (
        "mano",
        "M37 3H63V15H37Z M35 19H65L69 30 80 34V61L77 64H68L65 61V45H63V63L60 66H53L51 63V45H49V63L47 66H40L37 63V45H35V61L32 64H23L20 61V48L14 53 7 50 5 44 14 34 31 30Z M4 58L14 60 19 72 81 72 86 60 96 58 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M6 10L20 20 8 28Z M94 10L80 20 92 28Z M86 52L88 38 98 48Z",
    ),
    (
        "stella",
        "M40 26L49 41 65 38 55 51 63 66 47 61 35 74 35 57 18 50 34 43Z M4 62L14 62 20 78 40 85 60 79 68 62 96 66 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M52 32L88 2 66 34Z M68 36L97 24 70 48Z M41 20L58 1 50 34Z",
    ),
    (
        "gerico",
        "M52 68L58 44 66 47 72 40 80 45 77 68Z M60 38L66 8 73 10 72 17 78 18 80 11 87 13 85 20 91 22 93 15 99 17 92 46 82 38 74 33 67 41Z M4 68H44L50 74 80 74 86 68H96 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M4 30L14 34V48L4 52Z M20 26Q29 41 20 56L27 60Q39 41 27 22Z M33 14Q50 41 33 66L40 69Q59 41 40 11Z",
    ),
    (
        "arca",
        "M24.1 83.5L31.6 69.4L39.2 53.1L25.9 46.0L36.3 26.6L47.8 32.7L57.4 3.9L78.9 20.9L78.0 39.7L68.7 55.1L52.2 69.0L37.7 77.2ZM41.5 67.9L63.4 13.8L67.4 17.1L46.0 68.0ZM33.2 43.1L36.5 36.9L41.8 39.7L38.5 45.9ZM4 64L14 62 22 80 36 90 52 80 60 62 76 66 96 62 V87L85 93 62 95 38 96 15 90 4 87Z",
        "M12 56L2 44 18 48Z M20 44L10 28 25 38Z M72 60L90 50 80 65Z M74 48L90 34 80 52Z",
    ),
    (
        "sorgente",
        "M50 3Q76 36 76 48Q74 65 50 65Q26 65 24 48Q24 36 50 3Z M45 31V40H36V49H45V58H55V49H64V40H55V31Z M4 72H96 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M10 22Q18 34 18 39Q17 46 10 46Q3 46 2 39Q2 34 10 22Z M90 22Q98 34 98 39Q97 46 90 46Q83 46 82 39Q82 34 90 22Z M20 48Q26 57 26 61Q25 66 20 66Q15 66 14 61Q14 57 20 48Z M80 48Q86 57 86 61Q85 66 80 66Q75 66 74 61Q74 57 80 48Z",
    ),
    (
        "lazzaro",
        "M50 2Q82 20 82 50V68H70V50Q68 28 50 17Q32 28 30 50V68H18V50Q18 20 50 2Z M4 72H34L40 82H60L66 72H96 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M50 27A8 8 0 1 1 49.9 27Z M38 46H62L60 64 56 78H44L40 64Z",
    ),
    (
        "organo",
        "M7 46L20 42V72H7Z M11 58V66H16V58Z M25 38L38 33V72H25Z M29 56V66H34V56Z M43 28L57 23V72H43Z M47 54V66H53V54Z M62 38L75 33V72H62Z M66 56V66H71V56Z M80 46L93 42V72H80Z M84 58V66H89V58Z M4 76H96 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M10 34L8 22 14 8 18 21 17 33Z M29 25L27 12 33 0 37 11 36 24Z M47 15L45 5 51 -5 55 4 54 14Z M66 25L64 12 70 0 74 11 73 24Z M83 34L81 22 87 8 91 21 90 33Z",
    ),
    (
        "carro",
        "M60 14A29 29 0 1 1 59.9 14Z M60 25A18 18 0 1 0 60.1 25Z M56 24H64V62H56Z M41 39H79V47H41Z M4 76L30 78 60 80 96 74 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M28 20L2 12 22 30 0 32 22 42 4 50 26 56Q24 36 38 16L22 6Z",
    ),
    (
        "cherubino",
        "M44 26L8 2Q6 22 20 30L12 32Q18 42 36 38Z M56 26L92 2Q94 22 80 30L88 32Q82 42 64 38Z M36 44L10 50Q14 62 28 60L26 66Q38 68 46 56Z M64 44L90 50Q86 62 72 60L74 66Q62 68 54 56Z M50 24Q68 40 50 58Q32 40 50 24Z M50 33A8 8 0 1 0 50.1 33Z M4 76H96 V87L85 93 62 89 38 94 15 90 4 87Z",
        "M50 36A5 5 0 1 0 50.1 36Z",
    ),
]


def arc(a, r, large, sweep, b):
    """L'arco di cerchio di SVG, a corde."""
    (x1, y1), (x2, y2) = a, b
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    q = dx * dx + dy * dy
    r = max(r, math.sqrt(q))
    k = math.sqrt(max(r * r - q, 0) / q) * (-1 if large == sweep else 1)
    cx, cy = k * dy + (x1 + x2) / 2, -k * dx + (y1 + y2) / 2
    t1, t2 = math.atan2(y1 - cy, x1 - cx), math.atan2(y2 - cy, x2 - cx)
    if sweep and t2 < t1:
        t2 += 2 * math.pi
    if not sweep and t2 > t1:
        t2 -= 2 * math.pi
    return [(cx + r * math.cos(t1 + (t2 - t1) * i / 48), cy + r * math.sin(t1 + (t2 - t1) * i / 48)) for i in range(1, 49)]


def rings(path):
    """Un tracciato SVG con comandi assoluti, come poligoni."""
    todo, all_, now, cmd = re.findall(r"[A-Z]|-?[0-9.]+", path), [], [], "M"
    take = lambda n: [float(todo.pop(0)) for _ in range(n)]
    while todo:
        if todo[0].isalpha():
            cmd = todo.pop(0)
        if cmd == "Z":
            all_.append(now)
            now = []
        elif cmd == "M":
            now, cmd = [tuple(take(2))], "L"
        elif cmd == "L":
            now.append(tuple(take(2)))
        elif cmd == "H":
            now.append((take(1)[0], now[-1][1]))
        elif cmd == "V":
            now.append((now[-1][0], take(1)[0]))
        elif cmd == "Q":
            (ax, ay), (bx, by, cx, cy) = now[-1], take(4)
            for i in range(1, 17):
                t = i / 16
                f = lambda a, b, c: (1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c
                now.append((f(ax, bx, cx), f(ay, by, cy)))
        elif cmd == "A":
            r, _, _, large, sweep, x, y = take(7)
            now += arc(now[-1], r, large, sweep, (x, y))
        else:
            raise ValueError(cmd)
    return all_


def mask(path, union):
    """Riempie: la sagoma si buca dove due contorni si coprono, la forza no."""
    n = SIDE * OVER
    full = np.zeros((n, n), bool)
    for ring in rings(path):
        m = Image.new("1", (n, n))
        ImageDraw.Draw(m).polygon([((x + 6) / 112 * n, (y + 6) / 112 * n) for x, y in ring], fill=1)
        full = full | np.array(m) if union else full ^ np.array(m)
    return Image.fromarray((full * 255).astype("uint8")).resize((SIDE, SIDE), Image.BOX)


sheet = Image.new("RGB", (SIDE * len(SIGNS), SIDE))
for k, (_, body, force) in enumerate(SIGNS):
    sheet.paste(Image.merge("RGB", (mask(body, False), mask(force, True), Image.new("L", (SIDE, SIDE)))), (SIDE * k, 0))
sheet.save("assets/segni.png")
