"""Rank short flashes and persistent shimmer in a native presented-frame recording.

Requires numpy and opencv-python. See docs/flicker.md for the opt-in capture command.
"""
import argparse
import json
from pathlib import Path

import cv2
import numpy as np


def recording(directory, moving):
    lines = (directory / "frames.txt").read_text().splitlines()
    count = int(lines.pop(0))
    if len(lines) != count or count < 3:
        raise ValueError(f"incomplete burst: {len(lines)} of {count} frames")
    poses, paths = [], []
    for i, line in enumerate(lines):
        index, reused, pose = line.split(maxsplit=2)
        if int(index) != i:
            raise ValueError("out-of-order recording")
        poses.append(json.loads(pose))
        paths.append(directory / f"{i:04}.ppm")
    if not moving and np.any(np.ptp(poses, axis=0) > 1e-4):
        raise ValueError("camera changed, use --motion or record a fixed view")
    return paths, sum(line.split()[1] == "true" for line in lines)


def read(path):
    frame = cv2.imread(str(path))
    if frame is None:
        raise ValueError(f"unreadable frame {path}")
    return frame


def align(frames):
    """Warp into the middle frame. Mask edges and failed forward/backward matches."""
    ref = frames[len(frames) // 2]
    h, w = ref.shape
    scale = max(1, round(w / 960))
    small = (w // scale, h // scale)
    def down(im):
        return cv2.resize(im.astype(np.uint8), small, interpolation=cv2.INTER_AREA)

    flow = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    a = down(ref)
    y, x = np.indices(ref.shape, dtype=np.float32)
    for i, frame in enumerate(frames):
        # Compare features larger than one pixel. This also keeps the unwarped reference
        # from looking like a one-frame sharpening event next to interpolated frames.
        smooth = cv2.GaussianBlur(frame, (7, 7), 1.25)
        if i == len(frames) // 2:
            frames[i] = smooth
            continue
        b = down(frame)
        forward = flow.calc(a, b, None)
        backward = flow.calc(b, a, None)
        sx, sy = cv2.resize(forward, (w, h)).transpose(2, 0, 1)
        u, v = x + sx * w / small[0], y + sy * h / small[1]
        back = cv2.remap(backward, (u + .5) * small[0] / w - .5, (v + .5) * small[1] / h - .5, cv2.INTER_LINEAR)
        valid = (u >= 1) & (v >= 1) & (u < w - 2) & (v < h - 2)
        valid &= (sx + back[:, :, 0]) ** 2 + (sy + back[:, :, 1]) ** 2 < 0.75 ** 2
        warped = cv2.remap(smooth, u, v, cv2.INTER_LINEAR)
        warped[~valid] = -1
        frames[i] = warped


def tiles(frames, block):
    n, h, w = frames.shape
    y, x = -h % block, -w % block
    padded = np.pad(frames, ((0, 0), (0, y), (0, x)), constant_values=-1)
    return padded.reshape(n, (h+y)//block, block, (w+x)//block, block).transpose(1, 3, 0, 2, 4).reshape(-1, n, block**2)


def scan(frames, block=16, threshold=6, fraction=.03):
    """Only rank a block when several of the same pixels return, or repeated changes persist."""
    n, h, w = frames.shape
    if n < 3 or block < 2 or not 1 <= threshold <= 255 or not 0 < fraction <= 1:
        raise ValueError("need 3+ frames, block >= 2, threshold 1..255 and fraction in (0,1]")
    hits, changed, observed = [], 0, 0
    data = tiles(frames.astype(np.int16, copy=False), block)
    nx = (w + block - 1) // block
    for start in range(0, len(data), 128):
        part = data[start:start+128]
        valid = (part >= 0).all(axis=1)
        size = valid.sum(axis=1)
        need = np.maximum(2, np.ceil(size * fraction)).astype(int)
        delta = np.diff(part, axis=1)
        delta *= valid[:, None]
        above = np.abs(delta) >= threshold
        changed += int(above.sum())
        observed += int(size.sum()) * (n - 1)
        active = above.sum(axis=2) >= need[:, None]
        for j in np.flatnonzero(active.any(axis=1)):
            y, x = divmod(start + int(j), nx)
            x, y = x * block, y * block
            area = min(block, w - x) * min(block, h - y)
            if size[j] < area / 2:
                continue
            row = part[j][:, valid[j]]
            d = delta[j][:, valid[j]]
            strength = np.sqrt(np.mean(np.where(np.abs(d) >= threshold, d.astype('f')**2, 0), axis=1))
            # A return must be to the original level on the same pixels. Require the whole
            # excursion to stay on one side of the starting value, including intermediate frames.
            events = []
            for t in np.flatnonzero(active[j]):
                first = d[t]
                sign = np.sign(first)
                amplitude = np.abs(first)
                live = amplitude >= threshold
                for length in range(1, min(5, n - t - 2) + 1):
                    end = row[t+length+1] - row[t]
                    returned = live & (np.abs(end) <= threshold // 2)
                    if returned.sum() >= need[j]:
                        events.append((int(t), length, int(returned.sum())))
                        break
                    live &= sign * end >= threshold
                    if live.sum() < need[j]:
                        break
            changes = int(active[j].sum())
            sustained = changes >= max(3, np.ceil((n-1) / 4))
            if not events and not sustained:
                continue
            score = float(np.sqrt(np.mean(strength[active[j]] ** 2) * changes / (n - 1)))
            top = int(np.argmax(strength * active[j]))
            middle = min(max(1, top + 1), n - 2)
            example = [middle - 1, middle, middle + 1]
            if events:
                t, length, _ = max(events, key=lambda e: strength[e[0]])
                example = [t, t + 1, t + length + 1]
            hits.append(dict(x=x, y=y, changes=changes, returns=len(events), shimmer=bool(sustained),
                             score=round(score, 4), peak_rms=round(float(strength[active[j]].max()), 3),
                             peak_delta=int(np.abs(d[active[j]]).max()), frames=example, events=events))
    if not observed:
        raise ValueError("no pixels tracked through the sequence")
    hits.sort(key=lambda hit: -hit["score"])
    return dict(width=w, height=h, frames=n, block=block, threshold=threshold, fraction=fraction,
                coverage=observed / ((n-1)*w*h), changed_percent=100 * changed / observed,
                blocks=len(hits), shimmer=sum(r["shimmer"] for r in hits),
                returns=sum(r["returns"] for r in hits), ranked=hits)


def crops(paths, gray, hits, block, out, moving):
    h, w = gray.shape[1:]
    radius = 4 * block
    for rank, hit in enumerate(hits, 1):
        cx, cy = hit["x"] + block//2, hit["y"] + block//2
        x = max(0, min(w - 2*radius, cx - radius))
        y = max(0, min(h - 2*radius, cy - radius))
        panels = []
        for i in hit["frames"]:
            if moving:
                image = cv2.cvtColor(np.maximum(gray[i], 0).astype("uint8"), cv2.COLOR_GRAY2BGR)
            if not moving:
                image = read(paths[i])
            crop = image[y:y+2*radius, x:x+2*radius].copy()
            panel = cv2.resize(crop, None, fx=3, fy=3, interpolation=cv2.INTER_NEAREST)
            u, v = (hit["x"] - x) * 3, (hit["y"] - y) * 3
            cv2.rectangle(panel, (u-2, v-2), (u+block*3+1, v+block*3+1), (64, 201, 255), 1)
            panel = cv2.copyMakeBorder(panel, 34, 0, 2, 2, cv2.BORDER_CONSTANT, value=(25, 22, 21))
            cv2.putText(panel, f"#{i:03}    x {hit['x']}   y {hit['y']}", (10, 23),
                        cv2.FONT_HERSHEY_SIMPLEX, .56, (232, 232, 232), 1, cv2.LINE_AA)
            panels.append(panel)
        if not cv2.imwrite(str(out / f"rank-{rank:02}.png"), np.hstack(panels)):
            raise OSError("could not write crop")


def commands(label, pose, hour, count, step):
    """Console lines at a fixed 60 Hz simulation step. Never reset history during the move."""
    if not 3 <= count <= 240 or not 0 <= hour <= 24 or not np.isfinite(pose).all():
        raise ValueError("use 3 to 240 frames, a valid pose and an hour in 0..24")
    if not label.isascii() or not label.replace("-", "_").isidentifier():
        raise ValueError("use a simple label starting with a letter")
    yield from ("wait ready", "set metrics off", "set readout off", "traffic off", f"time {hour}",
                "colour_look untouched", "environment clouds 0", "environment wet 0",
                "environment rain 0", "environment settle", "cam " + " ".join(map(str, pose)), "wait 3")
    yield f"flicker {label} {count}"
    if step is not None:
        if not 0 < np.linalg.norm(step) <= .1:
            raise ValueError("step length must be positive and at most 0.1 m")
        for _ in range(count - 1):
            yield "wait 0.001"
            yield "flicker-step " + " ".join(map(str, step))
        yield "wait 0.2"
        return
    yield f"wait {count / 60 + .2:.3f}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--script", nargs=6, type=float, metavar=("X", "Y", "Z", "YAW", "PITCH", "FOV"),
                        help="print console lines to record this camera pose instead of analysing")
    parser.add_argument("--hour", type=float, default=12)
    parser.add_argument("--count", type=int, default=32)
    parser.add_argument("--step", type=float, nargs=3, help="world-space camera translation per frame in metres")
    parser.add_argument("--motion", action="store_true", help="align a slow move to the middle frame")
    parser.add_argument("--threshold", type=int, default=6, help="minimum luma step out of 255")
    parser.add_argument("--fraction", type=float, default=.03, help="affected fraction of each block")
    parser.add_argument("--block", type=int, default=16)
    parser.add_argument("--top", type=int, default=8)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.script:
        print("\n".join(commands(args.directory.name, args.script, args.hour, args.count, args.step)))
        return
    cv2.setNumThreads(3)
    paths, reused = recording(args.directory, args.motion)
    gray = np.stack([cv2.cvtColor(read(p), cv2.COLOR_BGR2GRAY) for p in paths]).astype(np.int16)
    if args.motion:
        align(gray)
    result = scan(gray, args.block, args.threshold, args.fraction)
    result.update(motion=args.motion, reused=reused)
    out = args.out or args.directory / "flicker"
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.json").write_text(json.dumps(result, indent=2))
    print(f"{result['blocks']} blocks, {result['shimmer']} shimmering, {result['returns']} returns, "
          f"{result['changed_percent']:.4f}% pixels changed per pair, {result['coverage']:.1%} tracked, {reused} reused")
    best = result["ranked"][:args.top]
    for hit in best:
        print(f"({hit['x']}, {hit['y']}) {hit['changes']}/{len(paths)-1} steps, {hit['returns']} returns, "
              f"RMS score {hit['score']:.2f}, peak {hit['peak_delta']}/255, frames {hit['frames']}")
    crops(paths, gray, best, args.block, out, args.motion)


if __name__ == "__main__":
    main()
