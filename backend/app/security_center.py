# -*- coding: utf-8 -*-
"""Центр безопасности: активные устройства, история входов, logout-all, 2FA (TOTP) и коды восстановления."""
from __future__ import annotations

import base64
import hashlib
import hmac
import ipaddress
import json
import secrets
import struct
import time
from typing import Any, Callable
from urllib.parse import quote

from cryptography.fernet import Fernet, InvalidToken
from fastapi import APIRouter, Depends, HTTPException, Request, Response
from pydantic import BaseModel, Field

from .config import settings
from .db import db
from .security import rate_limiter, verify_password

_TOTP_ENC_PREFIX = "enc1:"


def _totp_fernet() -> Fernet:
    raw = settings.totp_enc_key or settings.jwt_secret
    digest = hashlib.sha256(f"milwhy-totp-v1:{raw}".encode("utf-8")).digest()
    return Fernet(base64.urlsafe_b64encode(digest))


def encrypt_totp_secret(secret: str) -> str:
    clean = (secret or "").strip()
    if not clean:
        return ""
    if clean.startswith(_TOTP_ENC_PREFIX):
        return clean
    token = _totp_fernet().encrypt(clean.encode("utf-8")).decode("ascii")
    return _TOTP_ENC_PREFIX + token


def decrypt_totp_secret(stored: str | None) -> str:
    val = (stored or "").strip()
    if not val:
        return ""
    if not val.startswith(_TOTP_ENC_PREFIX):
        return val
    token = val[len(_TOTP_ENC_PREFIX) :]
    try:
        return _totp_fernet().decrypt(token.encode("ascii")).decode("utf-8")
    except (InvalidToken, ValueError):
        return ""


def mask_ip(raw_ip: str | None) -> str:
    ip_str = (raw_ip or "").strip()
    if not ip_str:
        return "неизвестно"
    try:
        ip = ipaddress.ip_address(ip_str)
        if ip.version == 4:
            parts = ip_str.split(".")
            return f"{parts[0]}.{parts[1]}.{parts[2]}.x"
        parts = ip.exploded.split(":")
        return f"{parts[0]}:{parts[1]}:{parts[2]}::x"
    except ValueError:
        return ip_str[:24]


def short_ua(ua: str | None) -> str:
    s = (ua or "").strip().replace("\r", " ").replace("\n", " ")
    if not s:
        return "Неизвестное устройство"
    low = s.lower()
    if "milwhylauncher" in low:
        return "Milwhy Launcher (ПК)"
    browser = "Браузер"
    if "edg/" in low:
        browser = "Edge"
    elif "firefox/" in low:
        browser = "Firefox"
    elif "opr/" in low or "opera" in low:
        browser = "Opera"
    elif "chrome/" in low:
        browser = "Chrome"
    elif "safari/" in low:
        browser = "Safari"
    os_name = "Неизвестная ОС"
    if "windows" in low:
        os_name = "Windows"
    elif "android" in low:
        os_name = "Android"
    elif "iphone" in low or "ipad" in low:
        os_name = "iOS"
    elif "mac os" in low or "macintosh" in low:
        os_name = "macOS"
    elif "linux" in low:
        os_name = "Linux"
    return f"{browser} · {os_name}"


def record_login_event(
    user_id: int | None,
    username_lower: str,
    ip: str,
    user_agent: str,
    success: bool,
    reason: str = "",
) -> None:
    try:
        db.execute(
            """
            INSERT INTO login_events (user_id, username_lower, ip_masked, user_agent, success, reason, created_at)
            VALUES (%s, %s, %s, %s, %s, %s, %s)
            """,
            (
                user_id,
                (username_lower or "").strip()[:32],
                mask_ip(ip),
                short_ua(user_agent)[:120],
                1 if success else 0,
                (reason or "")[:64],
                int(time.time()),
            ),
        )
    except Exception:
        pass


# --- Pure-Python RFC 6238 TOTP ---

def generate_totp_secret() -> str:
    return base64.b32encode(secrets.token_bytes(20)).decode("ascii").rstrip("=")


def _b32_decode(secret: str) -> bytes:
    clean = secret.strip().upper().replace(" ", "").replace("-", "")
    pad = (-len(clean)) % 8
    return base64.b32decode(clean + "=" * pad)


def totp_code(secret: str, ts: int | None = None, step: int = 30, digits: int = 6) -> str:
    counter = int((ts if ts is not None else time.time()) // step)
    key = _b32_decode(secret)
    msg = struct.pack(">Q", counter)
    digest = hmac.new(key, msg, hashlib.sha1).digest()
    offset = digest[-1] & 0x0F
    code_int = (struct.unpack(">I", digest[offset : offset + 4])[0] & 0x7FFFFFFF) % (10 ** digits)
    return str(code_int).zfill(digits)


def verify_totp_step(
    secret: str, code: str, window: int = 1, last_step: int = 0
) -> int | None:
    """Возвращает использованный 30s шаг TOTP, если код верен и не был использован ранее."""
    if not secret:
        return None
    clean = (code or "").strip().replace(" ", "").replace("-", "")
    if not clean.isdigit() or len(clean) != 6:
        return None
    cur_step = int(time.time()) // 30
    for delta in range(-window, window + 1):
        step = cur_step + delta
        if step <= last_step:
            continue
        try:
            cand = totp_code(secret, step * 30)
            if hmac.compare_digest(cand, clean):
                return step
        except Exception:
            return None
    return None


def verify_totp(secret: str, code: str, window: int = 1) -> bool:
    return verify_totp_step(secret, code, window=window, last_step=0) is not None


def otpauth_uri(secret: str, username: str, issuer: str = "Milwhy Launcher") -> str:
    label = quote(f"{issuer}:{username}", safe="")
    return f"otpauth://totp/{label}?secret={secret}&issuer={quote(issuer)}&algorithm=SHA1&digits=6&period=30"


def _hash_recovery_code(code: str) -> str:
    norm = code.strip().upper().replace("-", "").replace(" ", "")
    return hashlib.sha256(f"milwhy-rc:{norm}".encode("utf-8")).hexdigest()


def generate_recovery_codes(count: int = 8) -> tuple[list[str], list[str]]:
    alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
    plain: list[str] = []
    hashed: list[str] = []
    for _ in range(count):
        raw = "".join(secrets.choice(alphabet) for _ in range(10))
        fmt = f"{raw[:5]}-{raw[5:]}"
        plain.append(fmt)
        hashed.append(_hash_recovery_code(fmt))
    return plain, hashed


def load_recovery_hashes(user: dict[str, Any]) -> list[str]:
    raw = user.get("recovery_codes_json") or "[]"
    try:
        arr = json.loads(raw) if isinstance(raw, str) else raw
        if isinstance(arr, list):
            return [str(x) for x in arr if isinstance(x, str)]
    except Exception:
        pass
    return []


def _consume_totp_for_user(user: dict[str, Any], code: str) -> bool:
    secret = decrypt_totp_secret(user.get("totp_secret"))
    if not secret:
        return False
    last_step = int(user.get("totp_last_step") or 0)
    matched_step = verify_totp_step(secret, code, window=1, last_step=last_step)
    if matched_step is None:
        return False
    updated = db.execute(
        "UPDATE users SET totp_last_step = %s WHERE id = %s AND COALESCE(totp_last_step, 0) < %s",
        (matched_step, int(user["id"]), matched_step),
    )
    if updated == 0:
        return False
    # Opportunistically re-encrypt legacy plaintext secret at rest.
    raw_stored = (user.get("totp_secret") or "").strip()
    if raw_stored and not raw_stored.startswith(_TOTP_ENC_PREFIX):
        db.execute(
            "UPDATE users SET totp_secret = %s WHERE id = %s",
            (encrypt_totp_secret(secret), int(user["id"])),
        )
    return True


def verify_and_consume_second_factor(user: dict[str, Any], raw_code: str | None) -> tuple[bool, str]:
    """Проверяет 6-значный TOTP (с защитой от повтора) или одноразовый код восстановления."""
    code = (raw_code or "").strip()
    if not code:
        return False, "missing"
    if _consume_totp_for_user(user, code):
        return True, "totp"
    hashes = load_recovery_hashes(user)
    if hashes:
        cand = _hash_recovery_code(code)
        for idx, stored in enumerate(hashes):
            if hmac.compare_digest(stored, cand):
                remaining = hashes[:idx] + hashes[idx + 1 :]
                db.execute(
                    "UPDATE users SET recovery_codes_json = %s WHERE id = %s",
                    (json.dumps(remaining), int(user["id"])),
                )
                return True, "recovery"
    return False, "invalid"


class TotpCodeBody(BaseModel):
    code: str = Field(min_length=6, max_length=20)


class TotpDisableBody(BaseModel):
    password: str = Field(min_length=1, max_length=256)
    code: str = Field(min_length=6, max_length=20)


def build_security_router(
    current_user_dep: Callable[..., dict[str, Any]],
    clear_cookie_fn: Callable[[Response], None],
    client_ip_fn: Callable[[Request], str],
    issue_session_fn: Callable[..., dict[str, Any]],
) -> APIRouter:
    router = APIRouter(tags=["security"])

    @router.get("/security/sessions")
    def list_sessions(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        now = int(time.time())
        rows = db.query_all(
            """
            SELECT family_id, user_agent, ip_masked, created_at, last_used_at, expires_at
            FROM refresh_tokens
            WHERE user_id = %s AND revoked_at IS NULL AND expires_at > %s
            ORDER BY COALESCE(last_used_at, created_at) DESC
            """,
            (uid, now),
        )
        seen: set[str] = set()
        sessions: list[dict[str, Any]] = []
        for r in rows:
            fam = str(r["family_id"])
            if fam in seen:
                continue
            seen.add(fam)
            sessions.append(
                {
                    "family_id": fam,
                    "device": short_ua(r.get("user_agent") or ""),
                    "ip_masked": r.get("ip_masked") or "неизвестно",
                    "created_at": int(r["created_at"]),
                    "last_used_at": int(r.get("last_used_at") or r["created_at"]),
                    "expires_at": int(r["expires_at"]),
                }
            )
        return {"sessions": sessions}

    @router.delete("/security/sessions/{family_id}")
    def revoke_session(
        family_id: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        now = int(time.time())
        changed = db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE user_id = %s AND family_id = %s AND revoked_at IS NULL",
            (now, uid, family_id.strip()),
        )
        if not changed:
            raise HTTPException(status_code=404, detail="Сессия не найдена")
        return {"ok": True}

    @router.post("/auth/logout-all")
    def logout_all_sessions(
        response: Response,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        now = int(time.time())
        db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE user_id = %s AND revoked_at IS NULL",
            (now, uid),
        )
        db.execute(
            "UPDATE users SET token_version = COALESCE(token_version, 0) + 1 WHERE id = %s",
            (uid,),
        )
        clear_cookie_fn(response)
        return {"ok": True}

    @router.get("/security/logins")
    def list_login_history(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        rows = db.query_all(
            """
            SELECT id, ip_masked, user_agent, success, reason, created_at
            FROM login_events
            WHERE user_id = %s
            ORDER BY created_at DESC
            LIMIT 40
            """,
            (uid,),
        )
        items = [
            {
                "id": int(r["id"]),
                "ip_masked": r.get("ip_masked") or "неизвестно",
                "device": r.get("user_agent") or "Неизвестное устройство",
                "success": bool(int(r.get("success") or 0)),
                "reason": r.get("reason") or "",
                "created_at": int(r["created_at"]),
            }
            for r in rows
        ]
        return {"events": items}

    @router.get("/security/2fa")
    def status_2fa(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        enabled = bool(int(user.get("totp_enabled") or 0))
        codes_left = len(load_recovery_hashes(user)) if enabled else 0
        return {
            "enabled": enabled,
            "recovery_codes_left": codes_left,
            "pending": bool((user.get("totp_pending_secret") or "").strip()) and not enabled,
        }

    @router.post("/security/2fa/setup")
    def setup_2fa(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        if bool(int(user.get("totp_enabled") or 0)):
            raise HTTPException(status_code=400, detail="2FA уже включена")
        if not rate_limiter.allow(f"2fasetup:{uid}", 8, 300):
            raise HTTPException(status_code=429, detail="Подождите немного перед повторной настройкой")
        secret = generate_totp_secret()
        db.execute(
            "UPDATE users SET totp_pending_secret = %s WHERE id = %s",
            (encrypt_totp_secret(secret), uid),
        )
        return {
            "secret": secret,
            "otpauth_uri": otpauth_uri(secret, user["username"]),
        }

    @router.post("/security/2fa/enable")
    def enable_2fa(
        body: TotpCodeBody,
        request: Request,
        response: Response,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        ip = client_ip_fn(request)
        if not rate_limiter.allow(f"2faen:u:{uid}", 8, 300) or not rate_limiter.allow(
            f"2faen:ip:{ip}", 15, 300
        ):
            raise HTTPException(status_code=429, detail="Слишком много попыток, подождите 5 минут")
        pending = decrypt_totp_secret(user.get("totp_pending_secret"))
        if not pending:
            raise HTTPException(status_code=400, detail="Сначала начните настройку 2FA")
        matched_step = verify_totp_step(pending, body.code, window=1, last_step=0)
        if matched_step is None:
            raise HTTPException(status_code=400, detail="Неверный 6-значный код из приложения")
        now = int(time.time())
        plain_codes, hashed_codes = generate_recovery_codes(8)
        db.execute(
            """
            UPDATE users
            SET totp_secret = %s,
                totp_pending_secret = '',
                totp_enabled = 1,
                totp_last_step = %s,
                recovery_codes_json = %s,
                token_version = COALESCE(token_version, 0) + 1
            WHERE id = %s
            """,
            (encrypt_totp_secret(pending), matched_step, json.dumps(hashed_codes), uid),
        )
        db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE user_id = %s AND revoked_at IS NULL",
            (now, uid),
        )
        refreshed = db.query_one("SELECT * FROM users WHERE id = %s", (uid,)) or user
        session = issue_session_fn(request, response, refreshed)
        return {
            "ok": True,
            "enabled": True,
            "recovery_codes": plain_codes,
            "access_token": session["access_token"],
        }

    @router.post("/security/2fa/disable")
    def disable_2fa(
        body: TotpDisableBody,
        request: Request,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        ip = client_ip_fn(request)
        if not rate_limiter.allow(f"2fadis:u:{uid}", 5, 300) or not rate_limiter.allow(
            f"2fadis:ip:{ip}", 10, 300
        ):
            raise HTTPException(status_code=429, detail="Слишком много попыток, подождите 5 минут")
        if not bool(int(user.get("totp_enabled") or 0)):
            raise HTTPException(status_code=400, detail="2FA не включена")
        if not verify_password(body.password, user["password_hash"]):
            raise HTTPException(status_code=401, detail="Неверный текущий пароль")
        ok, _ = verify_and_consume_second_factor(user, body.code)
        if not ok:
            raise HTTPException(status_code=401, detail="Неверный код 2FA или код восстановления")
        db.execute(
            """
            UPDATE users
            SET totp_secret = '', totp_pending_secret = '', totp_enabled = 0, totp_last_step = 0, recovery_codes_json = '[]'
            WHERE id = %s
            """,
            (uid,),
        )
        return {"ok": True, "enabled": False}

    @router.post("/security/2fa/recovery/regenerate")
    def regen_recovery_codes(
        body: TotpDisableBody,
        request: Request,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        ip = client_ip_fn(request)
        if not rate_limiter.allow(f"2faregen:u:{uid}", 5, 300) or not rate_limiter.allow(
            f"2faregen:ip:{ip}", 10, 300
        ):
            raise HTTPException(status_code=429, detail="Слишком много попыток, подождите 5 минут")
        if not bool(int(user.get("totp_enabled") or 0)):
            raise HTTPException(status_code=400, detail="Сначала включите 2FA")
        if not verify_password(body.password, user["password_hash"]):
            raise HTTPException(status_code=401, detail="Неверный текущий пароль")
        if not _consume_totp_for_user(user, body.code):
            raise HTTPException(status_code=401, detail="Неверный 6-значный код 2FA")
        plain_codes, hashed_codes = generate_recovery_codes(8)
        db.execute(
            "UPDATE users SET recovery_codes_json = %s WHERE id = %s",
            (json.dumps(hashed_codes), uid),
        )
        return {"ok": True, "recovery_codes": plain_codes}

    return router
