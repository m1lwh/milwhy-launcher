#!/usr/bin/env python3
"""Repair seasonal mascot GIF frames whose headwear drifted/scaled/floated.

The seasonal animation packs (winter/summer/autumn) ship clean full-canvas
pose PNGs, but their pre-rendered GIF frames contain broken headwear layers.
This tool rebuilds the affected clips from the clean pose artwork:

  1. Each GIF frame is matched to its source pose PNG. Calm clips use a
     similarity transform fitted on the lower body and cached in
     headwear_align.json. Walk clips use the original pose coordinates with
     no body-derived transform, keeping each hat/scarf locked to the head and
     torso in the supplied artwork.
  2. The clean pose is warped with that transform. Ambient particles (stars,
     snowflakes, leaves, plus hearts) outside the character silhouette are
     copied back from the original GIF; large stale headwear components are
     discarded.
  3. The result is encoded back to GIF with the original frame delays/loop.

Spring uses its own shorter frame maps and has no headwear; it is rebuilt from
its clean pose PNGs as well. The script only reads the original ZIP archives
and writes repaired GIFs into resources/mascot/seasons/<season>/animations/.
"""
from __future__ import annotations

import argparse
import glob
import io
import json
import math
import sys
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.optimize import minimize

SEASONS = ("winter", "summer", "autumn", "spring")
CLIPS = (
    "idle", "idle-blink", "sit-idle", "sleep-deep",
    "walk-left", "walk-right", "wave", "happy", "surprised",
)
PACK_GLOBS = {
    "winter": "christmas/*.zip",
    "summer": "summer/*.zip",
    "autumn": "autumn/*.zip",
    "spring": "spring/*.zip",
}
POSES = {
    "N": "01-idle-neutral", "B": "02-idle-blink", "H": "03-love-heart",
    "SIT": "12-sitting", "CU": "13-sleep-curled", "SP": "14-sleep-sprawled",
    "SUP": "16-surprised", "WA": "05-walk-step-a", "WB": "06-walk-step-b",
}
# Pose key and horizontal mirror flag for every frame of every used clip.
FRAME_MAP = {
    "idle": [("N", 0)] * 6 + [("B", 0)] * 4,
    "idle-blink": [("N", 0)] * 3 + [("B", 0)] * 3 + [("N", 0)] * 4,
    "sit-idle": [("SIT", 0)] * 10,
    "sleep-deep": [("SP", 0)] * 6 + [("CU", 0)] * 3 + [("SP", 0)],
    "walk-right": [("WA", 0)] * 3 + [("WB", 0)] * 3 + [("WA", 0)] * 3 + [("WB", 0)],
    "walk-left": [("WB", 1)] * 3 + [("WA", 1)] * 3 + [("WB", 1)] * 3 + [("WA", 1)],
    "wave": [("N", 0)] * 3 + [("H", 0)] * 3 + [("N", 0)] * 3 + [("H", 0)],
    "happy": [("N", 0)] * 3 + [("H", 0)] * 3 + [("N", 0)] * 3 + [("H", 0)],
    "surprised": [("SUP", 0)] * 6 + [("N", 0)] * 3 + [("SUP", 0)],
}
# The spring pack uses fewer source frames in several clips. These mappings
# were matched frame-by-frame to its original pose PNGs.
SPRING_FRAME_MAP = {
    "idle": [("N", 0)] * 5 + [("B", 0)] * 3,
    "idle-blink": [("N", 0)] * 2 + [("B", 0)] * 2 + [("N", 0)] * 3,
    "sit-idle": [("SIT", 0)] * 8,
    "sleep-deep": [("SP", 0)] * 6 + [("CU", 0)] * 3 + [("SP", 0)],
    "walk-right": [("WA", 0)] * 3 + [("WB", 0)] * 3 + [("WA", 0)] * 2 + [("WB", 0)],
    "walk-left": [("WB", 1)] * 3 + [("WA", 1)] * 3 + [("WB", 1)] * 2 + [("WA", 1)],
    "wave": [("N", 0)] * 3 + [("H", 0)] * 3 + [("N", 0)] * 3 + [("H", 0)],
    "happy": [("N", 0)] * 3 + [("H", 0)] * 3 + [("N", 0)] * 3 + [("H", 0)],
    "surprised": [("SUP", 0)] * 6 + [("N", 0)] * 3 + [("SUP", 0)],
}


def premultiply(rgba: np.ndarray) -> np.ndarray:
    f = rgba.astype(np.float32)
    f[:, :, :3] *= f[:, :, 3:4] / 255.0
    return f


def warp_premult(a: np.ndarray, params, center=(128.0, 128.0)) -> np.ndarray:
    """Warp a premultiplied float RGBA array with rotation/scale/translation."""
    theta, scale, tx, ty = params
    cx, cy = center
    ct, st = math.cos(theta), math.sin(theta)
    a11, a12, a21, a22 = ct / scale, st / scale, -st / scale, ct / scale
    ox, oy = cx + tx, cy + ty
    c = cx - a11 * ox - a12 * oy
    f = cy - a21 * ox - a22 * oy
    im = Image.fromarray(np.clip(a + 0.5, 0, 255).astype(np.uint8), "RGBA")
    warped = im.transform((256, 256), Image.AFFINE, (a11, a12, c, a21, a22, f),
                          resample=Image.BILINEAR)
    return np.asarray(warped, dtype=np.float32)


class PackSource:
    def __init__(self, packs_dir: Path):
        self.zips = {}
        for season, pattern in PACK_GLOBS.items():
            matches = sorted(glob.glob(str(packs_dir / pattern)))
            if not matches:
                raise FileNotFoundError(f"no ZIP for {season}: {packs_dir / pattern}")
            self.zips[season] = matches[0]
        self._pose_cache = {}

    def pose(self, season: str, name: str) -> np.ndarray:
        key = (season, name)
        if key not in self._pose_cache:
            with zipfile.ZipFile(self.zips[season]) as zf:
                member = next(n for n in zf.namelist() if n.endswith(f"/poses/{name}.png"))
                self._pose_cache[key] = np.array(Image.open(io.BytesIO(zf.read(member))).convert("RGBA"))
        return self._pose_cache[key]

    def gif(self, season: str, clip: str):
        with zipfile.ZipFile(self.zips[season]) as zf:
            member = next(n for n in zf.namelist() if n.endswith(f"/animations/{clip}.gif"))
            im = Image.open(io.BytesIO(zf.read(member)))
            frames, durations = [], []
            for i in range(im.n_frames):
                im.seek(i)
                durations.append(int(im.info.get("duration", 90)))
                frames.append(np.array(im.convert("RGBA")))
            return frames, durations, int(im.info.get("loop", 0))


def fit_transform(src: PackSource, season: str, clip: str, idx: int,
                  pose_name: str, mirror: int) -> dict:
    """Fit pose->frame similarity on body rows y>=110 (below the headwear)."""
    frame = premultiply(src.gif(season, clip)[0][idx])
    pose = src.pose(season, pose_name)
    if mirror:
        pose = pose[:, ::-1]
    pp = premultiply(pose)
    yy, _ = np.mgrid[0:256, 0:256]
    mask = ((yy >= 110) & (yy < 252)).astype(np.float32)[:, :, None]

    def loss(x):
        if not (0.7 < x[1] < 1.35 and abs(x[0]) < 0.6 and abs(x[2]) < 35 and abs(x[3]) < 35):
            return 1e6
        return float((np.abs(warp_premult(pp, x) - frame) * mask).mean())

    x0 = np.array([0.0, 1.0, 0.0, 0.0])
    simplex = np.vstack([x0, x0 + [0.05, 0, 0, 0], x0 + [0, 0.04, 0, 0],
                         x0 + [0, 0, 2.5, 0], x0 + [0, 0, 0, 2.5]])
    res = minimize(loss, x0, method="Nelder-Mead",
                   options={"initial_simplex": simplex, "xatol": 0.008,
                            "fatol": 0.008, "maxiter": 180})
    x = np.array(res.x, dtype=float)
    if abs(x[0]) < 0.01:
        x[0] = 0.0
    if abs(x[1] - 1.0) < 0.006:
        x[1] = 1.0
    for k in (2, 3):
        if abs(x[k] - round(x[k])) < 0.15:
            x[k] = round(x[k])
    return {"params": x.tolist(), "loss": float(res.fun),
            "loss0": float(loss(np.array([0.0, 1.0, 0.0, 0.0])))}


def rebuild_frame(original: np.ndarray, warped: np.ndarray,
                  particle_max: int = 96, diff_thr: float = 30.0,
                  silhouette_thr: float = 6.0) -> np.ndarray:
    """Use the clean pose as character; keep small ambient particles only."""
    fpm = premultiply(original)
    diff = np.abs(warped - fpm).max(axis=2)
    out = warped.copy()
    outside = warped[:, :, 3] < silhouette_thr
    candidates = outside & (original[:, :, 3] > 10)
    labels, count = ndimage.label(candidates, structure=np.ones((3, 3)))
    if count:
        keep = np.zeros(count + 1, dtype=bool)
        for k in range(1, count + 1):
            ys, xs = np.where(labels == k)
            if len(xs) == 0:
                continue
            width = int(xs.max() - xs.min() + 1)
            height = int(ys.max() - ys.min() + 1)
            # A broad component near the character's head/torso is a detached
            # accessory or stale sprite fragment, even when its total pixel
            # count is smaller than a seasonal particle cluster.
            detached_sprite = (
                len(xs) >= 40
                and ys.min() < 160
                and width >= 22
                and height >= 8
            )
            if detached_sprite or (diff[ys, xs].max() > diff_thr and len(xs) > particle_max):
                continue
            keep[k] = True
        keep_mask = keep[labels] & (labels > 0)
        out[keep_mask] = fpm[keep_mask]
    alpha = out[:, :, 3]
    rgba = np.zeros((256, 256, 4), dtype=np.uint8)
    rgba[:, :, 3] = np.clip(alpha + 0.5, 0, 255).astype(np.uint8)
    nz = alpha > 0.5
    for k in range(3):
        v = np.zeros_like(alpha)
        v[nz] = out[:, :, k][nz] * 255.0 / alpha[nz]
        rgba[:, :, k] = np.clip(v + 0.5, 0, 255).astype(np.uint8)
    return rgba


def walk_step_b_with_attached_wear(src: PackSource, season: str) -> np.ndarray:
    """Move the authored seasonal outfit with the second walking pose.

    The seasonal packs kept hats and neckwear at the step-A coordinates while
    the fox's head and torso move about 34 px right in step B. The spring pack
    supplies the same clean base poses without clothes, so use its step-B art
    as the body and transfer the season-specific pixels from step A along with
    the head/torso. This makes the outfit one layer on the moving fox.
    """
    step_a = src.pose(season, POSES["WA"])
    base_a = src.pose("spring", POSES["WA"])
    base_b = src.pose("spring", POSES["WB"]).copy()
    yy, xx = np.mgrid[0:256, 0:256]
    wear = (
        (step_a[:, :, 3] > 0)
        & np.any(step_a != base_a, axis=2)
        & (yy < 160)
        & (xx >= 55)
        & (xx <= 175)
    )
    labels, count = ndimage.label(wear, structure=np.ones((3, 3)))
    components = []
    for label in range(1, count + 1):
        ys, xs = np.where(labels == label)
        if len(xs) >= 100:
            components.append((len(xs), ys, xs))
    # The two large seasonal components are the headwear and neckwear. Small
    # decorative particles and differences in body outlines are not outfit.
    components.sort(key=lambda item: item[0], reverse=True)
    dx, dy = 34, -1
    for _, ys, xs in components[:2]:
        tx, ty = xs + dx, ys + dy
        inside = (tx >= 0) & (tx < 256) & (ty >= 0) & (ty < 256)
        base_b[ty[inside], tx[inside]] = step_a[ys[inside], xs[inside]]
    return base_b


def main() -> int:
    here = Path(__file__).resolve().parent
    repo = here.parent
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--packs", type=Path, default=Path.home() / "Документы/Milwhy-launcher/mascot",
                    help="directory containing christmas/, spring/, summer/, autumn/ ZIP packs")
    ap.add_argument("--out", type=Path, default=repo / "resources/mascot/seasons")
    ap.add_argument("--align", type=Path, default=here / "headwear_align.json",
                    help="cached pose alignment table (created if missing)")
    ap.add_argument("--seasons", nargs="+", choices=SEASONS, default=list(SEASONS))
    ap.add_argument("--clips", nargs="+", choices=CLIPS, default=list(CLIPS))
    ap.add_argument("--write-align", action="store_true",
                    help="save newly fitted transforms back into --align")
    args = ap.parse_args()

    cache = {}
    if args.align.exists():
        cache = json.loads(args.align.read_text(encoding="utf-8"))
    src = PackSource(args.packs)
    fitted_any = False
    total_frames = 0

    for season in args.seasons:
        season_dir = args.out / season / "animations"
        season_dir.mkdir(parents=True, exist_ok=True)
        for clip in args.clips:
            frames, durations, loop = src.gif(season, clip)
            frame_map = SPRING_FRAME_MAP if season == "spring" else FRAME_MAP
            if len(frames) != len(frame_map[clip]):
                raise RuntimeError(f"{season}/{clip}: unexpected frame count {len(frames)}")
            fixed = []
            for idx, original in enumerate(frames):
                pose_key, mirror = frame_map[clip][idx]
                pose_name = POSES[pose_key]
                key = f"{season}/{clip}/{idx}/{pose_name}/{mirror}"
                if clip in ("walk-left", "walk-right") and pose_key == "WB" and season != "spring":
                    pose = walk_step_b_with_attached_wear(src, season)
                else:
                    pose = src.pose(season, pose_name)
                if mirror:
                    pose = pose[:, ::-1]
                if clip in ("walk-left", "walk-right"):
                    # Walk frame transforms are estimated from the legs/body
                    # in the source GIF. That introduces a few pixels of
                    # headwear drift, so keep the authored full pose intact.
                    params = (0.0, 1.0, 0.0, 0.0)
                else:
                    if key not in cache:
                        cache[key] = fit_transform(src, season, clip, idx, pose_name, mirror)
                        fitted_any = True
                    params = cache[key]["params"]
                warped = warp_premult(premultiply(pose), params)
                fixed.append(Image.fromarray(rebuild_frame(original, warped), "RGBA"))
            dst = season_dir / f"{clip}.gif"
            fixed[0].save(dst, save_all=True, append_images=fixed[1:],
                          duration=durations, loop=loop, disposal=2)
            total_frames += len(fixed)
            print(f"{season:6s} {clip:12s} frames={len(fixed):2d} -> {dst} ({dst.stat().st_size} bytes)")
    if args.write_align and fitted_any:
        args.align.write_text(json.dumps(cache, indent=1), encoding="utf-8")
        print(f"updated {args.align}")
    print(f"done: {len(args.seasons)} seasons, {total_frames} frames")
    return 0


if __name__ == "__main__":
    sys.exit(main())
