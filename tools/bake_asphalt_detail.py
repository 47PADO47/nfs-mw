"""Bake assets/road/asphalt-detail.png from Poly Haven "Asphalt 03" (CC0), see assets/road/README.md.

    python -I tools/bake_asphalt_detail.py <folder with the 2K maps> <output folder>

The folder holds asphalt_03_nor_gl_2k.png and asphalt_03_rough_2k.png from https://polyhaven.com/a/asphalt_03.
Needs numpy and Pillow. Writes asphalt-detail.png (8-bit grey and alpha, 512 x 512) and stats.json; the
`slope_per_height_step` it prints is `SLOPE_PER_STEP` in crates/nfsmw/src/scenes/world/materials/road_surface.rs.
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 512
# The material's size, and the relief scale above which the game's own road textures own the look (Gaussian sigma).
MATERIAL_METRES = 2.05
HIGH_PASS_METRES = 0.04
# Roughness offsets are stored four times finer than 1/255.
ROUGH_GAIN = 4.0


def load(path):
    image = Image.open(path)
    data = np.asarray(image)
    if data.dtype == np.uint16 or image.mode.startswith("I;16"):
        return data.astype(np.float64) / 65535.0
    return data.astype(np.float64) / 255.0


def gaussian_wrap(field, sigma):
    fy = np.fft.fftfreq(field.shape[0])[:, None]
    fx = np.fft.fftfreq(field.shape[1])[None, :]
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (fx * fx + fy * fy))
    return np.real(np.fft.ifft2(np.fft.fft2(field) * kernel))


def box_down(field, factor):
    rows, cols = field.shape
    return field.reshape(rows // factor, factor, cols // factor, factor).mean(axis=(1, 3))


def central_slopes(height):
    gx = 0.5 * (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1))
    gy = 0.5 * (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0))
    return gx, gy


def integrate(sx, sy):
    """Height whose gradient best fits (sx, sy) in the least-squares sense (Frankot-Chellappa)."""
    wy = 2 * np.pi * np.fft.fftfreq(sx.shape[0])[:, None]
    wx = 2 * np.pi * np.fft.fftfreq(sx.shape[1])[None, :]
    denominator = wx * wx + wy * wy
    denominator[0, 0] = np.inf
    spectrum = -1j * (wx * np.fft.fft2(sx) + wy * np.fft.fft2(sy)) / denominator
    return np.real(np.fft.ifft2(spectrum))


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    source = Path(sys.argv[1])
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    normal = load(source / "asphalt_03_nor_gl_2k.png")[..., :3]
    rough = load(source / "asphalt_03_rough_2k.png")
    if rough.ndim == 3:
        rough = rough[..., 0]
    factor = normal.shape[0] // SIZE
    sigma = HIGH_PASS_METRES / MATERIAL_METRES * normal.shape[0]
    nx = normal[..., 0] * 2 - 1
    ny = normal[..., 1] * 2 - 1
    nz = np.maximum(normal[..., 2] * 2 - 1, 1e-3)
    # OpenGL convention: green points up the picture, against the row direction.
    sx = -nx / nz
    sy = ny / nz
    sx = box_down(sx - gaussian_wrap(sx, sigma), factor)
    sy = box_down(sy - gaussian_wrap(sy, sigma), factor)
    r = box_down(rough - gaussian_wrap(rough, sigma), factor)
    height = integrate(sx, sy)
    # Quantise to 4 standard deviations; the game differentiates with central differences, which see less of the finest
    # relief than the integration put in, so one step's slope is scaled to give the source's RMS slope back.
    step = 4.0 * height.std() / 127.0
    h8 = np.clip(np.round(128 + height / step), 1, 255).astype(np.uint8)
    gx, gy = central_slopes(height)
    slope_per_step = step * np.sqrt(np.mean(sx * sx + sy * sy) / np.mean(gx * gx + gy * gy))
    r8 = np.clip(np.round(128 + r * 255.0 * ROUGH_GAIN), 1, 255).astype(np.uint8)
    Image.fromarray(np.stack([h8, r8], axis=-1), "LA").save(out / "asphalt-detail.png", optimize=True)
    gx, gy = central_slopes((h8.astype(np.float64) - 128) * slope_per_step)
    correlation = np.sum(gx * sx + gy * sy) / np.sqrt(np.sum(gx * gx + gy * gy) * np.sum(sx * sx + sy * sy))
    stats = {
        "slope_per_height_step": float(slope_per_step),
        "rms_slope": float(np.sqrt(np.mean(sx * sx + sy * sy))),
        "height_clip_fraction": float(np.mean(np.abs(height / step) > 127)),
        "slope_correlation_with_source": float(correlation),
        "png_bytes": (out / "asphalt-detail.png").stat().st_size,
    }
    (out / "stats.json").write_text(json.dumps(stats, indent=2))
    print(json.dumps(stats, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
