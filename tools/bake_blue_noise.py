"""Bake libs/blackbox-render/src/gpu/post/blue_noise.txt: the dither noise of the finished picture.

    python -I tools/bake_blue_noise.py <output file>

64 x 64 bytes of blue noise as hex that repeats without a seam, each value equally often. Written from the description of the
void-and-cluster method (R. Ulichney, 1993). Needs numpy.
"""
import sys
from pathlib import Path

import numpy as np

SIDE = 64
SIGMA = 1.9
SEED = 7


def main() -> None:
    near = np.minimum(np.arange(SIDE), SIDE - np.arange(SIDE))
    kernel = np.exp(-(near[:, None] ** 2 + near[None] ** 2) / (2 * SIGMA**2))
    points = np.zeros((SIDE, SIDE), bool)
    points.flat[np.random.default_rng(SEED).permutation(SIDE * SIDE)[: SIDE * SIDE // 10]] = True
    energy = np.real(np.fft.ifft2(np.fft.fft2(points.astype(float)) * np.fft.fft2(kernel)))

    def put(pattern, field, at, on):
        pattern[at] = on
        field += (1 if on else -1) * np.roll(kernel, at, (0, 1))

    def cluster(pattern, field):
        return np.unravel_index(np.where(pattern, field, -np.inf).argmax(), pattern.shape)

    def void(pattern, field):
        return np.unravel_index(np.where(pattern, np.inf, field).argmin(), pattern.shape)

    while True:
        crowded = cluster(points, energy)
        put(points, energy, crowded, False)
        empty = void(points, energy)
        put(points, energy, empty, True)
        if crowded == empty:
            break
    rank = np.zeros((SIDE, SIDE), int)
    count = int(points.sum())
    fewer, left = points.copy(), energy.copy()
    for value in range(count - 1, -1, -1):
        at = cluster(fewer, left)
        put(fewer, left, at, False)
        rank[at] = value
    for value in range(count, SIDE * SIDE):
        at = void(points, energy)
        put(points, energy, at, True)
        rank[at] = value
    rows = (rank * 256 // SIDE**2).astype(np.uint8)
    Path(sys.argv[1]).write_text("".join(row.tobytes().hex() + "\n" for row in rows), newline="\n")


if __name__ == "__main__":
    main()
