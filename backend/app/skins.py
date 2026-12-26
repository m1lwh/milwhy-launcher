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
