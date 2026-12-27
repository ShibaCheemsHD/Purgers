#!/usr/bin/env python3
"""Le penne della vita, intagliate con la stessa bottega delle icone, nel posto che hanno in assets/ferri.png.

Uso: python3 tools/penne.py   (lo richiama anche tools/ferri.py, dopo aver rifatto il foglio)
Quattro penne diverse, in piedi col calamo in basso: le mette in ventaglio `wing` in panel.wesl.
"""
import pathlib

import cv2
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt

from xilo import GAP, INK, N, U, cell, cut, fill, line, press

SHEET = pathlib.Path(__file__).resolve().parent.parent / "assets/ferri.png"
# dove comincia la striscia nel foglio, e quanto è grande una penna: come PENNA in panel.wesl
AT, SIZE = (832, 468), (56, 160)


def quill(k):
    """Una remigante: la bandiera larga dietro e stretta davanti, qualche barba aperta, il calamo nudo in fondo."""
    lean = (0, 2, -1, 1)[k]
    o = fill(f"M50 88C40 80 33 66 32 46C31 28 35 12 {47 + lean} 2C{57 + lean} 8 63 22 63 42C63 62 58 78 50 88Z")
    o += line("M50 78L50 100", 4.2, INK, cap="butt")
    # la spina, e le barbe che si aprono dove la penna è consumata
    o += line(f"M50 90C49 66 48 40 {47 + lean} 12", 1.7, GAP)
    for y, side, deep in ((30, -1, 13), (55, 1, 10), (68, -1, 11), (20, 1, 9), (44, -1, 9), (74, 1, 6))[k % 3 :: 2] + ((36 + 7 * k, 1, 11),):
        x = 32 if side < 0 else 63
        o += cut(x - side * -4, y + 6, x - side * deep, y + 17, 1.5)
        o += fill(f"M{x + side * 4} {y - 2}L{x - side * deep} {y + 11}L{x + side * 4} {y + 4}Z", GAP)
    # tratti lungo le barbe, dal lato in ombra
    for y in range(18 + k, 82, 7):
        o += cut(52.5, y + 5, 60 - max(0, y - 60) * 0.35, y - 3, 0.75)
    return o


def draw():
    w, h = SIZE
    strip = np.zeros((h, w * 4, 4), "f4")
    for k in range(4):
        body, none = cell(lambda: quill(k))
        body = press(body, none, 90 + k, True, False)[0]
        rim = distance_transform_edt(~body) < 2.6 * U
        side = int(N * w / h)
        x = int(N / 2 - U * 2.0 - side / 2)
        small = lambda m: cv2.resize(m[:, x : x + side].astype("f4"), (w, h), interpolation=cv2.INTER_AREA)
        # osso dove c'è inchiostro, nero nei tagli e tutt'intorno
        strip[:, w * k : w * (k + 1), :3] = small(body)[..., None] * 255
        strip[:, w * k : w * (k + 1), 3] = small(rim) * 255
    return Image.fromarray(strip.round().astype("u1"), "RGBA")


def paste():
    sheet = Image.open(SHEET)
    sheet.paste(draw(), AT)
    sheet.save(SHEET, optimize=True)


if __name__ == "__main__":
    paste()
