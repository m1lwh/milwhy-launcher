import io
from PIL import Image, UnidentifiedImageError

PNG_MAGIC = b"\x89PNG\r\n\x1a\n"
MAX_SKIN_BYTES = 128 * 1024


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
                # Cover: 3:1 banner, 1200x400 JPEG.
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
            # Avatar: square 256x256 PNG.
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
