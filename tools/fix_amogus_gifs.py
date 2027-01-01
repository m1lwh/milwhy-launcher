#!/usr/bin/env python3
"""Extract launcher clips from the supplied Among Us season packs and repair GIF transparency."""
from __future__ import annotations

import io
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

PACKS = {
    "winter": "Amogus_Christmas.zip",
    "spring": "Amogus_Spring.zip",
    "summer": "Amogus_Summer.zip",
    "autumn": "Amogus_Autumn.zip",
}
CLIPS = {
    "idle": "idle_breathing",
    "idle-blink": "blink_simulated_glint",
    "sit-idle": "sit_idle",
    "sleep-deep": "sleep_idle",
    "walk-left": "walk_left_in_place",
    "walk-right": "walk_right_in_place",
    "wave": "wave_short",
    "happy": "happy_bob",
    "surprised": "surprised_soft",
}


def clean_black_backdrop(frame: Image.Image) -> Image.Image:
    """Remove the large black matte while keeping black ink near colored pixels."""
    rgba = np.asarray(frame.convert("RGBA")).copy()
    rgb = rgba[:, :, :3]
    black = np.all(rgb == 0, axis=2)
    colored = (rgba[:, :, 3] > 0) & ~black
    distance_to_color = ndimage.distance_transform_edt(~colored)
    # The source GIFs sometimes composite a black matte inside the sprite's
    # bounding box, so edge flood-fill misses it. Preserve the black line art
    # immediately beside colored pixels and clear all distant pure black.
    rgba[black & (distance_to_color > 2.1), 3] = 0
    return Image.fromarray(rgba, "RGBA")


def make_walk_motion(frames: list[Image.Image], direction: str) -> list[Image.Image]:
    """Give the supplied in-place walk a readable step bounce at launcher size."""
    moved = []
    sign = -1.0 if direction == "left" else 1.0
    for index, frame in enumerate(frames):
        phase = 4.0 * np.pi * index / max(1, len(frames))
        lift = (1.0 - np.cos(phase)) * 4.0
        sway = sign * 2.5 * np.sin(phase)
        lean = sign * 3.5 * np.sin(phase)
        moved.append(
            frame.rotate(
                lean,
                resample=Image.Resampling.NEAREST,
                center=(64, 108),
                translate=(sway, -lift),
                fillcolor=(0, 0, 0, 0),
            )
        )
    return moved


def main() -> None:
    source = Path("/home/m1lwh/Документы/Milwhy-launcher/mascot/among us")
    destination = Path("resources/mascot/amogus")
    for season, archive in PACKS.items():
        with zipfile.ZipFile(source / archive) as pack:
            for target, state in CLIPS.items():
                raw = pack.read(f"animations/{state}.gif")
                gif = Image.open(io.BytesIO(raw))
                frames = []
                durations = []
                for index in range(gif.n_frames):
                    gif.seek(index)
                    frame = gif.convert("RGBA")
                    frame = clean_black_backdrop(frame)
                    frames.append(frame)
                    durations.append(gif.info.get("duration", 60))
                if target == "walk-left":
                    frames = make_walk_motion(frames, "left")
                elif target == "walk-right":
                    frames = make_walk_motion(frames, "right")
                # The shared mascot renderer and hit testing use a 256x256
                # source canvas. Upscaling the 128px source art keeps its
                # on-screen size while putting its hitbox on the right grid.
                frames = [frame.resize((256, 256), Image.Resampling.NEAREST) for frame in frames]
                sheet = Image.new("RGBA", (256, 256 * len(frames)), (0, 0, 0, 0))
                for index, frame in enumerate(frames):
                    sheet.alpha_composite(frame.convert("RGBA"), (0, index * 256))
                output = destination / season / "animations" / f"{target}.png"
                output.parent.mkdir(parents=True, exist_ok=True)
                sheet.save(output, format="PNG", optimize=True)
                print(f"{season:6} {target:12} {len(frames):2} frames -> {output}")


if __name__ == "__main__":
    main()
