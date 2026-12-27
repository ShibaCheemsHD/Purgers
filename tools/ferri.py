#!/usr/bin/env python3
"""Dalle immagini di `--prova ferri CARTELLA` al foglio unico dei pezzi dell'interfaccia, assets/ferri.png.

Uso: python3 tools/ferri.py CARTELLA   (servono numpy e pillow)
Toglie il telo verde, ritaglia ogni pezzo lasciando 6 pixel per il tratto e stampa le righe da mettere in panel.wesl.
"""
import pathlib
import re
import sys

import numpy as np
from PIL import Image

import penne

HOME = pathlib.Path(__file__).resolve().parent.parent
GREEN = np.array([173.5, 232.5, 125.0])  # il telo, come esce dallo schermo
EDGE, KEEP, SCALE = 0.16, 0.06, 200  # bordo in unità, quanto se ne tiene, pixel per unità
WIDE = 2048


def cut(path, w, h):
    im = np.asarray(Image.open(path).convert("RGB")).astype(np.float32)
    rows, cols = im.shape[:2]
    s = rows / max(h + 2 * EDGE, (w + 2 * EDGE) * 9 / 16)
    x0, x1 = (cols / 2 + q * (w / 2 + KEEP) * s for q in (-1, 1))
    y0, y1 = (rows / 2 + q * (h / 2 + KEEP) * s for q in (-1, 1))
    green = im[..., 1] - np.maximum(im[..., 0], im[..., 2])
    a = 1 - np.clip((green - 9) / 45, 0, 1)
    a = np.where(a < 0.06, 0, a)
    rgb = np.clip((im - (1 - a[..., None]) * GREEN) / np.maximum(a, 0.06)[..., None], 0, 255)
    top = np.maximum(rgb[..., 0], rgb[..., 2]) * 1.05 + 3
    rgb[..., 1] = np.where(a < 0.97, np.minimum(rgb[..., 1], top), rgb[..., 1])
    # dove non c'è niente resta nero, così il bordo sfuma nel tratto e non nel verde
    rgb *= (a > 0)[..., None]
    out = Image.fromarray(np.dstack([rgb, a * 255]).astype(np.uint8), "RGBA")
    size = (round((w + 2 * KEEP) * SCALE), round((h + 2 * KEEP) * SCALE))
    return out.resize(size, Image.LANCZOS, box=(x0, y0, x1, y1))


def main():
    source = (HOME / "src/view/forge.rs").read_text()
    list_ = re.findall(r'\("([\w-]+)", Iron::\w+, vec2\(([\d.]+), ([\d.]+)\)\)', source)
    parts = [(n, cut(f"{sys.argv[1]}/ferri-{20 + 4 * k:03}.png", float(w), float(h))) for k, (n, w, h) in enumerate(list_)]
    x = y = deep = 0
    spots = {}
    for name, im in sorted(parts, key=lambda p: -p[1].height):
        if x + im.width > WIDE:
            x, y, deep = 0, y + deep + 4, 0
        spots[name] = (x, y, im)
        x, deep = x + im.width + 4, max(deep, im.height)
    sheet = Image.new("RGBA", (WIDE, (y + deep + 3) // 4 * 4))
    for name, _ in parts:
        x, y, im = spots[name]
        sheet.paste(im, (x, y))
        print(f"const {name.upper()}: vec4<f32> = vec4<f32>({x}.0, {y}.0, {im.width}.0, {im.height}.0);")
    sheet.save(HOME / "assets/ferri.png", optimize=True)
    print("foglio", sheet.size)
    penne.paste()


main()
