"""L'ultimo passaggio, uguale per tutti."""

from dsp import *


def fine(x, d, hi=2.0, mid=2.0, top=15000):
    "colore comune: poco bassissimo, poco altissimo, tutto nel mezzo, saturo"
    x = tnh(peq(peq(bp(x, 42, top), 900, mid, 0.5), 3200, hi, 0.8) / (abs(x).max() + 1e-9) * 1.6)
    x = x + bp(tnh(bp(x, 3000) * 3), min(7500, top * 0.8)) * 0.07 * (top > 9000)
    return trim(fat(x, d * 0.7), -50)
