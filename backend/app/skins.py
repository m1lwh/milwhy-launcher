import io
import functools
import hashlib
import time
from PIL import Image, UnidentifiedImageError

PNG_MAGIC = b"\x89PNG\r\n\x1a\n"
MAX_SKIN_BYTES = 128 * 1024
MAX_ANIMATED_CAPE_BYTES = 5 * 1024 * 1024
MAX_ANIMATED_CAPE_FRAMES = 80


def validate_and_sanitize_texture(data: bytes, kind: str = "skin") -> bytes:
    if not data:
        raise ValueError("Пустой файл")
    if len(data) > MAX_SKIN_BYTES:
        raise ValueError("Файл превышает лимит 128 KB")
    if not data.startswith(PNG_MAGIC):
        raise ValueError("Файл должен быть настоящим PNG (неверная сигнатура)")

    try:
        with Image.open(io.BytesIO(data)) as probe:
            if probe.format != "PNG":
                raise ValueError("Поддерживается только формат PNG")
            probe.verify()
    except (UnidentifiedImageError, OSError, SyntaxError) as exc:
        raise ValueError("Повреждённый PNG-файл") from exc

    try:
        with Image.open(io.BytesIO(data)) as img:
            w, h = img.size
            if kind == "cape":
                if (w, h) != (64, 32):
                    raise ValueError("Размер плаща должен быть ровно 64x32 пикселей")
            else:
                if (w, h) not in ((64, 64), (64, 32)):
                    raise ValueError("Размер скина должен быть ровно 64x64 или 64x32 пикселей")
            rgba = img.convert("RGBA")
            out = io.BytesIO()
            clean = Image.new("RGBA", rgba.size)
            clean.paste(rgba)
            clean.save(out, format="PNG", optimize=True)
            return out.getvalue()
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Не удалось перекодировать PNG") from exc


def validate_and_sanitize_animated_cape(data: bytes) -> tuple[bytes, bytes]:
    """Normalize a small GIF into 64x32 frames and return (gif, first-frame PNG)."""
    if not data:
        raise ValueError("Пустой файл")
    if len(data) > MAX_ANIMATED_CAPE_BYTES:
        raise ValueError("GIF плаща превышает лимит 5 MB")
    try:
        with Image.open(io.BytesIO(data)) as source:
            if source.format != "GIF":
                raise ValueError("Для анимированного плаща нужен GIF-файл")
            frame_count = int(getattr(source, "n_frames", 1))
            if frame_count < 2:
                raise ValueError("GIF плаща должен содержать хотя бы 2 кадра")
            if frame_count > MAX_ANIMATED_CAPE_FRAMES:
                raise ValueError(f"В GIF плаща максимум {MAX_ANIMATED_CAPE_FRAMES} кадров")
            if source.width > 2048 or source.height > 2048:
                raise ValueError("Размер GIF плаща не должен превышать 2048x2048")

            frames: list[Image.Image] = []
            durations: list[int] = []
            for index in range(frame_count):
                source.seek(index)
                frame = source.convert("RGBA").resize((64, 32), Image.Resampling.LANCZOS)
                frames.append(frame)
                duration = int(source.info.get("duration", 100) or 100)
                durations.append(max(40, min(duration, 2000)))

            gif = io.BytesIO()
            frames[0].save(
                gif,
                format="GIF",
                save_all=True,
                append_images=frames[1:],
                duration=durations,
                loop=0,
                disposal=2,
                optimize=True,
            )
            first = io.BytesIO()
            frames[0].save(first, format="PNG", optimize=True)
            return gif.getvalue(), first.getvalue()
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Повреждённый GIF плаща") from exc


@functools.lru_cache(maxsize=128)
def _cape_frames(data: bytes) -> tuple[tuple[bytes, ...], tuple[int, ...]]:
    frames: list[bytes] = []
    durations: list[int] = []
    with Image.open(io.BytesIO(data)) as source:
        if source.format != "GIF":
            return (), ()
        for index in range(int(getattr(source, "n_frames", 1))):
            source.seek(index)
            frame = source.convert("RGBA").resize((64, 32), Image.Resampling.LANCZOS)
            out = io.BytesIO()
            frame.save(out, format="PNG", optimize=True)
            frames.append(out.getvalue())
            durations.append(max(40, min(int(source.info.get("duration", 100) or 100), 2000)))
    return tuple(frames), tuple(durations)


def animated_cape_frames(data: bytes) -> tuple[tuple[bytes, ...], tuple[int, ...]]:
    """All 64x32 PNG frames and their durations (ms) for an animated cape."""
    return _cape_frames(bytes(data))


def current_animated_cape_frame(data: bytes, at_ms: int | None = None) -> tuple[bytes, int] | None:
    frames, durations = _cape_frames(bytes(data))
    if not frames or not durations:
        return None
    total = sum(durations)
    point = int(time.time() * 1000) if at_ms is None else at_ms
    position = point % total
    for frame, duration in zip(frames, durations):
        if position < duration:
            return frame, duration
        position -= duration
    return frames[-1], durations[-1]


def animated_cape_frame_by_digest(data: bytes, digest: str) -> bytes | None:
    frames, _ = _cape_frames(bytes(data))
    for frame in frames:
        if hashlib.sha1(frame).hexdigest() == digest:
            return frame
    return None


MAX_PROFILE_IMAGE_BYTES = 4 * 1024 * 1024
try:
    Image.MAX_IMAGE_PIXELS = 25_000_000
except Exception:
    pass


def validate_and_sanitize_profile_image(data: bytes, kind: str = "avatar") -> tuple[bytes, str]:
    """Validate an uploaded avatar/cover and re-encode it into a safe, stripped image."""
    if not data:
        raise ValueError("Пустой файл")
    if len(data) > MAX_PROFILE_IMAGE_BYTES:
        raise ValueError("Файл превышает лимит 4 MB")
    try:
        with Image.open(io.BytesIO(data)) as probe:
            if probe.format not in ("PNG", "JPEG", "WEBP"):
                raise ValueError("Поддерживаются только PNG, JPEG и WEBP")
            probe.verify()
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Повреждённый файл изображения") from exc

    try:
        from PIL import ImageOps

        with Image.open(io.BytesIO(data)) as img:
            img.load()
            img = ImageOps.exif_transpose(img)
            if kind == "cover":
                target_w, target_h = 1200, 400
                rgb = img.convert("RGB")
                w, h = rgb.size
                target_ratio = target_w / target_h
                ratio = w / max(h, 1)
                if ratio > target_ratio:
                    new_w = int(h * target_ratio)
                    left = (w - new_w) // 2
                    rgb = rgb.crop((left, 0, left + new_w, h))
                else:
                    new_h = int(w / target_ratio)
                    top = (h - new_h) // 2
                    rgb = rgb.crop((0, top, w, top + new_h))
                rgb = rgb.resize((target_w, target_h), Image.Resampling.LANCZOS)
                out = io.BytesIO()
                rgb.save(out, format="JPEG", quality=86, optimize=True, progressive=True)
                return out.getvalue(), "image/jpeg"
            rgba = img.convert("RGBA")
            w, h = rgba.size
            side = min(w, h)
            left = (w - side) // 2
            top = (h - side) // 2
            rgba = rgba.crop((left, top, left + side, top + side)).resize(
                (256, 256), Image.Resampling.LANCZOS
            )
            out = io.BytesIO()
            rgba.save(out, format="PNG", optimize=True)
            return out.getvalue(), "image/png"
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Не удалось обработать изображение") from exc


def validate_and_sanitize_showcase_image(data: bytes, kind: str = "avatar") -> tuple[bytes, str]:
    """Validate and re-encode a build showcase avatar, banner, or gallery screenshot."""
    if not data:
        raise ValueError("Пустой файл")
    if len(data) > MAX_PROFILE_IMAGE_BYTES:
        raise ValueError("Файл превышает лимит 4 MB")
    try:
        with Image.open(io.BytesIO(data)) as probe:
            if probe.format not in ("PNG", "JPEG", "WEBP"):
                raise ValueError("Поддерживаются только PNG, JPEG и WEBP")
            probe.verify()
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Повреждённый файл изображения") from exc

    try:
        from PIL import ImageOps

        with Image.open(io.BytesIO(data)) as img:
            img.load()
            img = ImageOps.exif_transpose(img)
            if kind == "banner":
                target_w, target_h = 1200, 360
                rgb = img.convert("RGB")
                w, h = rgb.size
                target_ratio = target_w / target_h
                ratio = w / max(h, 1)
                if ratio > target_ratio:
                    new_w = int(h * target_ratio)
                    left = (w - new_w) // 2
                    rgb = rgb.crop((left, 0, left + new_w, h))
                else:
                    new_h = int(w / target_ratio)
                    top = (h - new_h) // 2
                    rgb = rgb.crop((0, top, w, top + new_h))
                rgb = rgb.resize((target_w, target_h), Image.Resampling.LANCZOS)
                out = io.BytesIO()
                rgb.save(out, format="JPEG", quality=86, optimize=True, progressive=True)
                return out.getvalue(), "image/jpeg"
            if kind == "gallery":
                rgb = img.convert("RGB")
                rgb.thumbnail((1280, 720), Image.Resampling.LANCZOS)
                out = io.BytesIO()
                rgb.save(out, format="JPEG", quality=84, optimize=True, progressive=True)
                return out.getvalue(), "image/jpeg"
            rgba = img.convert("RGBA")
            w, h = rgba.size
            side = min(w, h)
            left = (w - side) // 2
            top = (h - side) // 2
            rgba = rgba.crop((left, top, left + side, top + side)).resize(
                (256, 256), Image.Resampling.LANCZOS
            )
            out = io.BytesIO()
            rgba.save(out, format="PNG", optimize=True)
            return out.getvalue(), "image/png"
    except ValueError:
        raise
    except Exception as exc:
        raise ValueError("Не удалось обработать изображение") from exc
