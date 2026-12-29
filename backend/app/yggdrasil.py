"""Yggdrasil-compatible session service for Milwhy accounts.

authlib-injector points Minecraft at this service. It signs texture properties
with a persistent RSA key, so any client or server that trusts the Milwhy
Yggdrasil endpoint can render Milwhy skins and capes.
"""
from __future__ import annotations

import base64
import hashlib
import json
import threading
import time
from typing import Any
from urllib.parse import urlparse

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa

from .config import settings
from .db import db
from .security import decode_access_token
from .skins import animated_cape_frame_by_digest, animated_cape_frames
from .storage import storage

_KEY_NAME = "yggdrasil_private_key_pem"
_private_key: rsa.RSAPrivateKey | None = None
_key_lock = threading.RLock()
_join_lock = threading.RLock()
_joins: dict[str, tuple[str, float]] = {}
JOIN_TTL_SEC = 120


def _public_key_pem(key: rsa.RSAPrivateKey) -> str:
    return key.public_key().public_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    ).decode("ascii")


def ensure_key() -> rsa.RSAPrivateKey:
    """Loads the signing key from the database, creating it once."""
    global _private_key
    with _key_lock:
        if _private_key is not None:
            return _private_key
        row = db.query_one("SELECT value FROM server_settings WHERE name = %s", (_KEY_NAME,))
        if row and row.get("value"):
            key = serialization.load_pem_private_key(row["value"].encode("ascii"), password=None)
            if not isinstance(key, rsa.RSAPrivateKey):
                raise RuntimeError("Stored Yggdrasil key is not RSA")
            _private_key = key
            return key
        key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
        pem = key.private_bytes(
            encoding=serialization.Encoding.PEM,
            format=serialization.PrivateFormat.PKCS8,
            encryption_algorithm=serialization.NoEncryption(),
        ).decode("ascii")
        try:
            db.execute(
                "INSERT INTO server_settings (name, value) VALUES (%s, %s)",
                (_KEY_NAME, pem),
            )
            _private_key = key
        except Exception:
            row = db.query_one("SELECT value FROM server_settings WHERE name = %s", (_KEY_NAME,))
            if not row or not row.get("value"):
                raise
            loaded = serialization.load_pem_private_key(
                row["value"].encode("ascii"), password=None
            )
            if not isinstance(loaded, rsa.RSAPrivateKey):
                raise RuntimeError("Stored Yggdrasil key is not RSA")
            _private_key = loaded
        return _private_key


def metadata() -> dict[str, Any]:
    key = ensure_key()
    host = (urlparse(settings.public_base_url).hostname or "localhost").strip()
    domains = [host]
    for local in ("localhost", "127.0.0.1"):
        if local not in domains:
            domains.append(local)
    return {
        "meta": {
            "serverName": "Milwhy",
            "implementationName": "milwhy-launcher",
            "implementationVersion": "1.0.0",
        },
        "skinDomains": domains,
        "signaturePublickey": _public_key_pem(key),
    }


def normalize_uuid(value: str) -> str | None:
    clean = value.replace("-", "").strip().lower()
    if len(clean) == 32 and all(c in "0123456789abcdef" for c in clean):
        return clean
    return None


def _texture_bytes(row: dict[str, Any], kind: str) -> bytes | None:
    blob_col = "skin_png" if kind == "skin" else "cape_png"
    key_col = "skin_key" if kind == "skin" else "cape_key"
    raw = row.get(blob_col)
    if raw:
        return bytes(raw)
    key = row.get(key_col)
    if key:
        return storage.get_bytes(str(key))
    return None


def _texture_info(
    row: dict[str, Any], kind: str, data_override: bytes | None = None
) -> dict[str, Any] | None:
    data = data_override if data_override is not None else _texture_bytes(row, kind)
    if not data:
        return None
    digest = hashlib.sha1(data).hexdigest()
    uuid = normalize_uuid(str(row["uuid"]))
    if not uuid:
        return None
    return {
        "url": f"{settings.public_base_url}/textures/{uuid}/{kind}/{digest}",
        "digest": digest,
        "data": data,
    }


def signed_profile(row: dict[str, Any]) -> dict[str, Any]:
    uuid = normalize_uuid(str(row["uuid"]))
    if not uuid:
        raise ValueError("Invalid user UUID")
    textures: dict[str, Any] = {}
    skin = _texture_info(row, "skin")
    if skin is not None:
        entry: dict[str, Any] = {"url": skin["url"]}
        if (row.get("skin_model") or "classic") == "slim":
            entry["metadata"] = {"model": "slim"}
        textures["SKIN"] = entry
    animated_cape = row.get("cape_gif")
    cape_data = None
    animation_frames: list[dict[str, Any]] = []
    if animated_cape:
        frames, durations = animated_cape_frames(bytes(animated_cape))
        if frames:
            # The signed texture always points to the first frame so that the
            # texture property (and therefore the client skin cache key) stays
            # stable. Animated clients download every frame once and play the
            # animation locally instead of reloading the whole player skin.
            cape_data = frames[0]
            for frame, duration in zip(frames, durations):
                frame_digest = hashlib.sha1(frame).hexdigest()
                animation_frames.append({
                    "url": f"{settings.public_base_url}/textures/{uuid}/cape/{frame_digest}",
                    "durationMs": int(duration),
                })
    cape = _texture_info(row, "cape", cape_data)
    if cape is not None:
        textures["CAPE"] = {"url": cape["url"]}
    if not textures:
        return {
            "id": uuid,
            "name": row["username"],
            "properties": [],
        }
    payload = {
        "timestamp": int(time.time() * 1000),
        "profileId": uuid,
        "profileName": row["username"],
        "textures": textures,
    }
    value = base64.b64encode(
        json.dumps(payload, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    ).decode("ascii")
    key = ensure_key()
    signature = base64.b64encode(
        key.sign(value.encode("ascii"), padding.PKCS1v15(), hashes.SHA1())
    ).decode("ascii")
    result = {
        "id": uuid,
        "name": row["username"],
        "properties": [
            {"name": "textures", "value": value, "signature": signature}
        ],
    }
    if len(animation_frames) >= 2:
        result["milwhyAnimatedCape"] = True
        result["milwhyCapeFrameDelayMs"] = animation_frames[0]["durationMs"]
        result["milwhyCapeFrames"] = animation_frames
    return result


def find_user(uuid_or_name: str) -> dict[str, Any] | None:
    raw = uuid_or_name.strip()
    uuid = normalize_uuid(raw)
    if uuid:
        return db.query_one(
            "SELECT * FROM users WHERE uuid = %s OR REPLACE(uuid, '-', '') = %s",
            (uuid, uuid),
        )
    return db.query_one("SELECT * FROM users WHERE username_lower = %s", (raw.lower(),))


def profile(uuid: str) -> dict[str, Any] | None:
    row = find_user(uuid)
    if not row:
        return None
    return signed_profile(row)


def record_join(selected_profile: str, server_id: str, access_token: str = "") -> bool:
    """Record a join only when the access token belongs to the selected profile."""
    payload = decode_access_token(str(access_token or ""))
    if not payload:
        return False
    try:
        token_user_id = int(payload.get("sub", "0"))
    except (TypeError, ValueError):
        return False
    owner = db.query_one(
        "SELECT id, uuid, token_version FROM users WHERE id = %s", (token_user_id,)
    )
    if not owner or int(payload.get("tv", 0)) != int(owner.get("token_version") or 0):
        return False
    row = find_user(selected_profile)
    if not row or int(row["id"]) != int(owner["id"]):
        return False
    uuid = normalize_uuid(str(row["uuid"]))
    if not uuid:
        return False
    with _join_lock:
        now = time.time()
        _joins[uuid] = (str(server_id), now + JOIN_TTL_SEC)
        if len(_joins) > 2048:
            for k, (_, exp) in list(_joins.items()):
                if exp < now:
                    _joins.pop(k, None)
    return True


def has_joined(username: str, server_id: str) -> dict[str, Any] | None:
    row = find_user(username)
    if not row:
        return None
    uuid = normalize_uuid(str(row["uuid"]))
    if not uuid:
        return None
    with _join_lock:
        entry = _joins.get(uuid)
        if not entry:
            return None
        joined_server, expires = entry
        if expires < time.time() or joined_server != str(server_id):
            return None
    return signed_profile(row)


def texture_response(uuid: str, kind: str, digest: str) -> bytes | None:
    if kind not in ("skin", "cape"):
        return None
    clean = normalize_uuid(uuid)
    if not clean or len(digest) != 40 or any(c not in "0123456789abcdef" for c in digest):
        return None
    row = find_user(clean)
    if not row:
        return None
    if kind == "cape" and row.get("cape_gif"):
        frame = animated_cape_frame_by_digest(bytes(row["cape_gif"]), digest)
        if frame is not None:
            return frame
    info = _texture_info(row, kind)
    if info is None or info["digest"] != digest:
        return None
    return info["data"]


def lookup_names(names: list[str]) -> list[dict[str, str]]:
    out: list[dict[str, str]] = []
    for name in names[:100]:
        row = find_user(str(name))
        if not row:
            continue
        uuid = normalize_uuid(str(row["uuid"]))
        if uuid:
            out.append({"id": uuid, "name": row["username"]})
    return out
