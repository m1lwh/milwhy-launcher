import asyncio
import base64
import ipaddress
import json
import logging
import re
import secrets
import time
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Any

import httpx

from fastapi import (
    Depends,
    FastAPI,
    File,
    Form,
    Header,
    HTTPException,
    Request,
    Response,
    UploadFile,
    WebSocket,
    WebSocketDisconnect,
)
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse, JSONResponse, Response as RawResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, Field

from .config import settings
from .db import db
from .security import (
    create_access_token,
    decode_access_token,
    generate_refresh_token,
    hash_password,
    hash_refresh_token,
    make_user_uuid,
    rate_limiter,
    validate_password,
    validate_public_server,
    validate_username,
    verify_password,
)
from .skins import (
    MAX_PROFILE_IMAGE_BYTES,
    MAX_ANIMATED_CAPE_BYTES,
    validate_and_sanitize_profile_image,
    validate_and_sanitize_animated_cape,
    validate_and_sanitize_texture,
)
from .steve import build_steve_png
from .storage import storage
from .site_ai import ask_monitor_ai, ask_plus_chat, ask_site_ai
from .ws import presence_hub
from . import yggdrasil

REFRESH_COOKIE = "milwhy_refresh"


@asynccontextmanager
async def lifespan(_app: FastAPI):
    db.init_schema()
    db.cleanup_old_records()
    yggdrasil.ensure_key()
    yield


app = FastAPI(title="Milwhy Launcher API", version="1.0.0", lifespan=lifespan)

app.add_middleware(
    CORSMiddleware,
    allow_origins=settings.cors_origins,
    allow_credentials=True,
    allow_methods=["GET", "POST", "PATCH", "DELETE", "OPTIONS"],
    allow_headers=["Authorization", "Content-Type"],
)


@app.middleware("http")
async def security_headers(request: Request, call_next):
    resp = await call_next(request)
    resp.headers["X-Content-Type-Options"] = "nosniff"
    resp.headers["X-Frame-Options"] = "DENY"
    resp.headers["Referrer-Policy"] = "strict-origin-when-cross-origin"
    resp.headers["Content-Security-Policy"] = (
        "default-src 'self'; base-uri 'self'; object-src 'none'; frame-ancestors 'none'; "
        "script-src 'self' https://pagead2.googlesyndication.com https://*.googlesyndication.com "
        "https://*.doubleclick.net https://*.google.com https://*.gstatic.com; "
        "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; "
        "font-src 'self' https://fonts.gstatic.com; img-src 'self' data: blob: https:; "
        "connect-src 'self' https://milwhy.lol wss://milwhy.lol "
        "https://milwhy-launcher-api.onrender.com wss://milwhy-launcher-api.onrender.com "
        "https://pagead2.googlesyndication.com https://*.googlesyndication.com "
        "https://*.doubleclick.net https://*.google.com https://*.gstatic.com; "
        "frame-src 'self' https://pagead2.googlesyndication.com https://*.googlesyndication.com "
        "https://googleads.g.doubleclick.net https://*.doubleclick.net https://www.google.com"
    )
    if settings.cookie_secure:
        resp.headers["Strict-Transport-Security"] = "max-age=31536000; includeSubDomains"
    return resp


class AuthBody(BaseModel):
    username: str = Field(min_length=1, max_length=64)
    password: str = Field(min_length=1, max_length=256)
    totp_code: str | None = Field(default=None, max_length=32)


class RefreshBody(BaseModel):
    refresh_token: str | None = Field(default=None, max_length=512)


class FriendRequestBody(BaseModel):
    username: str = Field(min_length=1, max_length=64)


class FriendActionBody(BaseModel):
    request_id: int | None = None
    id: int | None = None


class ChangePasswordBody(BaseModel):
    current_password: str = Field(min_length=1, max_length=256)
    new_password: str = Field(min_length=1, max_length=256)


class ProfileUpdateBody(BaseModel):
    status: str | None = Field(default=None, max_length=120)
    bio: str | None = Field(default=None, max_length=500)
    profile_visibility: str | None = Field(default=None, max_length=16)
    allow_friend_requests: bool | None = None


class PlaytimeBody(BaseModel):
    playtime_secs: int = Field(ge=0, le=200_000_000_000)


class BuildShareBody(BaseModel):
    name: str = Field(min_length=1, max_length=80)
    mc_version: str = Field(default="", max_length=40)
    loader: str = Field(default="", max_length=24)
    build: dict[str, Any]


class BuildSendBody(BaseModel):
    friend_id: int | None = None
    username: str | None = Field(default=None, max_length=64)
    name: str = Field(min_length=1, max_length=80)
    mc_version: str = Field(default="", max_length=40)
    loader: str = Field(default="", max_length=24)
    build: dict[str, Any]


class SiteAiChatBody(BaseModel):
    message: str = Field(min_length=1, max_length=1200)


class MonitorAiBody(BaseModel):
    build_id: str = Field(min_length=1, max_length=80)
    mc_version: str = Field(default="", max_length=40)
    duration_secs: int = Field(default=0, ge=0, le=86400 * 7)
    avg_cpu: float = Field(default=0.0, ge=0.0, le=10000.0)
    peak_cpu: float = Field(default=0.0, ge=0.0, le=10000.0)
    avg_ram_mb: float = Field(default=0.0, ge=0.0, le=1048576.0)
    peak_ram_mb: float = Field(default=0.0, ge=0.0, le=1048576.0)
    avg_fps: float | None = Field(default=None, ge=0.0, le=10000.0)
    min_fps: float | None = Field(default=None, ge=0.0, le=10000.0)
    lag_warnings: int = Field(default=0, ge=0, le=1000000)
    logs_excerpt: str = Field(default="", max_length=32000)
    current_java: str = Field(default="", max_length=40)
    current_ram_mb: int = Field(default=0, ge=0, le=131072)
    current_jvm_preset: str = Field(default="", max_length=24)
    installed_mods: list[str] = Field(default_factory=list, max_length=200)


class PlusChatBody(BaseModel):
    message: str = Field(min_length=1, max_length=1500)
    context: str = Field(default="", max_length=8000)
    history: list[dict[str, str]] = Field(default_factory=list, max_length=20)


class AdminSubscriptionBody(BaseModel):
    tier: str = Field(min_length=1, max_length=16)
    days: int | None = Field(default=None, ge=1, le=3650)
    reset_ai_quota: bool = False


class ServerInviteBody(BaseModel):
    username: str | None = Field(default=None, max_length=64)
    friend_id: int | None = None
    host: str = Field(min_length=1, max_length=255)
    port: int = Field(default=25565, ge=1, le=65535)
    name: str = Field(default="", max_length=64)
    mc_version: str = Field(default="", max_length=40)


def _client_ip(request: Request) -> str:
    fwd = request.headers.get("x-forwarded-for")
    if fwd:
        parts = [p.strip() for p in fwd.split(",") if p.strip()]
        if parts:
            candidate = parts[-1]
            try:
                ipaddress.ip_address(candidate)
                return candidate[:64]
            except ValueError:
                pass
    return request.client.host if request.client else "unknown"


def _set_refresh_cookie(response: Response, raw_token: str) -> None:
    response.set_cookie(
        key=REFRESH_COOKIE,
        value=raw_token,
        httponly=True,
        secure=settings.cookie_secure,
        samesite=settings.cookie_samesite,
        max_age=settings.refresh_token_ttl_days * 86400,
        path="/auth",
    )


def _clear_refresh_cookie(response: Response) -> None:
    response.delete_cookie(
        key=REFRESH_COOKIE,
        path="/auth",
        httponly=True,
        secure=settings.cookie_secure,
        samesite=settings.cookie_samesite,
    )


def _default_steve_url() -> str:
    return f"{settings.public_base_url}/skins/default/steve.png"


def _is_admin_user(row: dict[str, Any]) -> bool:
    return str(row.get("username_lower") or "").lower() == settings.admin_username


def _is_owner_user(row: dict[str, Any]) -> bool:
    return str(row.get("username_lower") or "").lower() == "m1lwh"


def _avatar_url(row: dict[str, Any]) -> str | None:
    if int(row.get("avatar_version") or 0) <= 0:
        return None
    return f"{settings.public_base_url}/users/{row['uuid']}/avatar?v={int(row['avatar_version'])}"


def _cover_url(row: dict[str, Any]) -> str | None:
    if int(row.get("cover_version") or 0) <= 0:
        return None
    return f"{settings.public_base_url}/users/{row['uuid']}/cover?v={int(row['cover_version'])}"


def _cape_animation_url(row: dict[str, Any]) -> str | None:
    if not row.get("cape_gif"):
        return None
    return f"{settings.public_base_url}/users/{row['uuid']}/cape.gif?v={int(row.get('cape_version') or 0)}"


PLUS_AI_LIMITS_BY_TIER: dict[str, int | None] = {
    "month": 100,
    "year": 500,
    "lifetime": None,
}
PLUS_AI_TOTAL_LIMIT = 100
PLUS_AI_RESET_PERIOD_SEC = 7 * 86400


def _effective_plus_tier(row: dict[str, Any]) -> str:
    if _is_owner_user(row) or bool(int(row.get("plus_lifetime") or 0)):
        return "lifetime"
    if not _has_active_plus(row):
        return ""
    stored = str(row.get("plus_tier") or "").strip().lower()
    if stored in ("year", "month"):
        return stored
    return "month"


def _plus_ai_limit_for_user(row: dict[str, Any]) -> int | None:
    tier = _effective_plus_tier(row)
    if tier == "lifetime":
        return None
    if tier == "year":
        return PLUS_AI_LIMITS_BY_TIER["year"]
    return PLUS_AI_LIMITS_BY_TIER["month"]


def _normalize_plus_ai_quota(row: dict[str, Any], persist: bool = True) -> tuple[int, int]:
    now = int(time.time())
    used = int(row.get("plus_ai_used") or 0)
    reset_at = int(row.get("plus_ai_reset_at") or 0)
    if reset_at <= 0 or now >= reset_at:
        next_reset = now + PLUS_AI_RESET_PERIOD_SEC
        if persist and row.get("id") is not None:
            db.execute(
                "UPDATE users SET plus_ai_used = 0, plus_ai_reset_at = %s WHERE id = %s",
                (next_reset, int(row["id"])),
            )
        return 0, next_reset
    return max(0, used), reset_at


def _public_user(row: dict[str, Any]) -> dict[str, Any]:
    skin_url = storage.public_url(row.get("skin_key"), int(row.get("skin_version") or 0))
    ai_used, ai_reset_at = _normalize_plus_ai_quota(row, persist=False)
    is_life = _is_owner_user(row) or bool(int(row.get("plus_lifetime") or 0))
    eff_tier = _effective_plus_tier(row)
    ai_limit = _plus_ai_limit_for_user(row)
    ai_unlimited = _is_owner_user(row) or ai_limit is None
    return {
        "id": row["id"],
        "uuid": row["uuid"],
        "username": row["username"],
        "skin_url": skin_url or _default_steve_url(),
        "has_custom_skin": skin_url is not None,
        "skin_model": row.get("skin_model") or "classic",
        "cape_url": storage.public_url(row.get("cape_key"), int(row.get("cape_version") or 0)),
        "cape_animation_url": _cape_animation_url(row),
        "is_admin": _is_admin_user(row),
        "is_owner": _is_owner_user(row),
        "has_plus": _has_active_plus(row),
        "plus_lifetime": is_life,
        "plus_tier": eff_tier,
        "plus_until": None if is_life else row.get("plus_until"),
        "plus_ai_used": ai_used,
        "plus_ai_limit": 0 if ai_unlimited else ai_limit,
        "plus_ai_unlimited": ai_unlimited,
        "plus_ai_reset_at": ai_reset_at,
        "playtime_secs": int(row.get("playtime_secs") or 0),
        "discord_linked": bool((row.get("discord_user_id") or "").strip()),
        "discord_username": (row.get("discord_username") or "").strip(),
        "discord_plus_role_id": settings.discord_plus_role_id,
        "totp_enabled": bool(int(row.get("totp_enabled") or 0)),
        "created_at": row["created_at"],
    }


def _has_active_plus(row: dict[str, Any]) -> bool:
    if _is_owner_user(row):
        return True
    if int(row.get("plus_lifetime") or 0):
        return True
    if not int(row.get("has_plus") or 0):
        return False
    until = row.get("plus_until")
    if until is None or int(until) <= 0:
        return True
    return int(until) > int(time.time())


def _me_response(row: dict[str, Any]) -> dict[str, Any]:
    data = _public_user(row)
    data.update(
        has_plus=_has_active_plus(row),
        monitor_trial_used=bool(int(row.get("monitor_trial_used") or 0)),
        profile_status=row.get("profile_status") or "",
        profile_bio=row.get("profile_bio") or "",
        profile_visibility=row.get("profile_visibility") or "public",
        allow_friend_requests=bool(row.get("allow_friend_requests", 1)),
        avatar_url=_avatar_url(row),
        cover_url=_cover_url(row),
        avatar_status=row.get("avatar_status") or "",
        cover_status=row.get("cover_status") or "",
    )
    return data


def _find_user(uuid_or_name: str) -> dict[str, Any] | None:
    val = uuid_or_name.strip()
    if not val:
        return None
    return db.query_one(
        "SELECT * FROM users WHERE uuid = %s OR username_lower = %s",
        (val.replace("-", ""), val.lower()),
    )


def _friendship_row(uid: int, other_id: int) -> dict[str, Any] | None:
    return db.query_one(
        """
        SELECT * FROM friendships
        WHERE (requester_id = %s AND target_id = %s)
           OR (requester_id = %s AND target_id = %s)
        """,
        (uid, other_id, other_id, uid),
    )


def _relationship(uid: int, other_id: int) -> str:
    row = _friendship_row(uid, other_id)
    if not row:
        return "none"
    if row["status"] == "accepted":
        return "friends"
    return "outgoing" if int(row["requester_id"]) == uid else "incoming"


def _issue_session(
    request: Request,
    response: Response,
    user: dict[str, Any],
    family_id: str | None = None,
) -> dict[str, Any]:
    import uuid as _uuid

    now = int(time.time())
    fam = family_id or _uuid.uuid4().hex
    raw_refresh = generate_refresh_token()
    token_hash = hash_refresh_token(raw_refresh)
    from .security_center import mask_ip as _mask_ip, short_ua as _short_ua

    expires_at = now + settings.refresh_token_ttl_days * 86400
    ua = _short_ua(request.headers.get("user-agent") or "")
    ip_m = _mask_ip(_client_ip(request))
    db.execute(
        """
        INSERT INTO refresh_tokens (user_id, family_id, token_hash, expires_at, user_agent, ip_masked, last_used_at, created_at)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
        """,
        (user["id"], fam, token_hash, expires_at, ua, ip_m, now, now),
    )
    access = create_access_token(
        int(user["id"]),
        user["uuid"],
        user["username"],
        int(user.get("token_version") or 0),
        session_family=fam,
    )
    _set_refresh_cookie(response, raw_refresh)
    payload = {
        "access_token": access,
        "token_type": "bearer",
        "expires_in": settings.access_token_ttl_sec,
        "user": _me_response(user),
    }
    if not request.headers.get("origin") and not request.headers.get("sec-fetch-mode"):
        payload["refresh_token"] = raw_refresh
    return payload


def current_user(authorization: str | None = Header(default=None)) -> dict[str, Any]:
    if not authorization or not authorization.lower().startswith("bearer "):
        raise HTTPException(status_code=401, detail="Требуется авторизация")
    token = authorization[7:].strip()
    payload = decode_access_token(token)
    if not payload:
        raise HTTPException(status_code=401, detail="Токен недействителен или истёк")
    user_id = int(payload["sub"])
    row = db.query_one("SELECT * FROM users WHERE id = %s", (user_id,))
    if not row:
        raise HTTPException(status_code=401, detail="Пользователь не найден")
    if int(payload.get("tv", 0)) != int(row.get("token_version") or 0):
        raise HTTPException(status_code=401, detail="Сессия устарела, войдите снова")
    sid = payload.get("sid")
    if isinstance(sid, str) and sid:
        now = int(time.time())
        active = db.query_one(
            """
            SELECT 1 AS ok FROM refresh_tokens
            WHERE user_id = %s AND family_id = %s AND revoked_at IS NULL AND expires_at > %s
            LIMIT 1
            """,
            (user_id, sid, now),
        )
        if not active:
            raise HTTPException(status_code=401, detail="Сессия завершена, войдите снова")
    return row


def optional_user(authorization: str | None = Header(default=None)) -> dict[str, Any] | None:
    if not authorization or not authorization.lower().startswith("bearer "):
        return None
    try:
        return current_user(authorization)
    except HTTPException:
        return None


def require_admin(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    if not _is_admin_user(user):
        raise HTTPException(status_code=403, detail="Доступ только для администратора")
    return user


def _cookie_origin_ok(request: Request) -> bool:
    """Reject cross-site browser requests that rely only on the refresh cookie."""
    origin = (request.headers.get("origin") or "").strip().rstrip("/")
    if not origin:
        return request.headers.get("sec-fetch-site", "").lower() != "cross-site"
    return origin in settings.cors_origins


def _profile_visibility(row: dict[str, Any]) -> str:
    vis = (row.get("profile_visibility") or "public").strip().lower()
    return vis if vis in ("public", "friends", "private") else "public"


def _can_view_profile(row: dict[str, Any], viewer: dict[str, Any] | None) -> bool:
    vis = _profile_visibility(row)
    if vis == "public":
        return True
    if viewer is None:
        return False
    if int(viewer["id"]) == int(row["id"]):
        return True
    if vis == "friends":
        return _relationship(int(viewer["id"]), int(row["id"])) == "friends"
    return False


@app.get("/health")
def health() -> dict[str, Any]:
    db_ok = db.ping()
    return {
        "status": "ok" if db_ok else "degraded",
        "db": "connected" if db_ok else "error",
        "storage": storage.backend_name,
        "timestamp": int(time.time()),
    }


_donations_cache: dict[str, Any] = {"at": 0.0, "items": []}


def _clean_donation_text(value: Any, limit: int) -> str:
    text = str(value or "").replace("\r", " ").replace("\n", " ").strip()
    return text[:limit]


def _parse_donation_amount(value: Any) -> float:
    if value is None or isinstance(value, bool):
        return 0.0
    if isinstance(value, (int, float)):
        return float(value) if value == value else 0.0
    text = str(value).replace("\u00a0", "").replace(" ", "").strip()
    if not text:
        return 0.0
    if "," in text and "." in text:
        if text.rfind(",") > text.rfind("."):
            text = text.replace(".", "").replace(",", ".")
        else:
            text = text.replace(",", "")
    elif "," in text:
        text = text.replace(",", ".")
    try:
        num = float(text)
        return num if num == num else 0.0
    except ValueError:
        return 0.0


def _map_donations(rows: Any, limit: int = 25) -> list[dict[str, Any]]:
    items: list[dict[str, Any]] = []
    if not isinstance(rows, list):
        return items
    for row in rows:
        if not isinstance(row, dict):
            continue
        alert_type = row.get("alert_type")
        if alert_type is not None:
            try:
                is_donation = int(alert_type) == 1
            except (TypeError, ValueError):
                is_donation = False
        else:
            is_donation = str(row.get("name") or "donation") == "donation"
        if not is_donation:
            continue
        amount = _parse_donation_amount(row.get("amount"))
        if amount <= 0:
            amount = _parse_donation_amount(row.get("amount_main"))
        if amount <= 0:
            continue
        items.append(
            {
                "id": row.get("id"),
                "username": _clean_donation_text(row.get("username") or row.get("user_name"), 40) or "Аноним",
                "message": _clean_donation_text(row.get("message"), 180),
                "amount": amount,
                "currency": _clean_donation_text(row.get("currency"), 8).upper() or "RUB",
                "created_at": _clean_donation_text(
                    row.get("date_created") or row.get("created_at"), 32
                ),
            }
        )
        if len(items) >= limit:
            break
    return items


logger = logging.getLogger("milwhy.donations")


async def _fetch_donations() -> list[dict[str, Any]] | None:
    token = settings.donation_alerts_token
    if not token:
        return []
    headers = {"User-Agent": "MilwhySite/1.0 (+https://milwhy.lol)"}
    attempts = 3
    for attempt in range(attempts):
        try:
            async with httpx.AsyncClient(timeout=15.0, follow_redirects=True, headers=headers) as client:
                response = await client.get(
                    "https://www.donationalerts.com/api/getwidgetdata", params={"token": token}
                )
                if response.status_code != 200:
                    logger.warning(
                        "DonationAlerts returned HTTP %s on attempt %s/%s",
                        response.status_code,
                        attempt + 1,
                        attempts,
                    )
                    if attempt + 1 < attempts:
                        await asyncio.sleep(0.6)
                        continue
                    return None
                body = response.text.strip()
                while body.startswith("(") and body.endswith(")"):
                    body = body[1:-1].strip()
                payload = json.loads(body)
                if not isinstance(payload, dict):
                    logger.warning("DonationAlerts returned a non-object payload")
                    return None
                return _map_donations(payload.get("alerts"))
        except Exception as exc:
            logger.warning(
                "DonationAlerts request failed on attempt %s/%s: %s",
                attempt + 1,
                attempts,
                type(exc).__name__,
            )
            if attempt + 1 < attempts:
                await asyncio.sleep(0.6)
    return None


_last_periodic_cleanup = 0.0


def _maybe_periodic_cleanup() -> None:
    global _last_periodic_cleanup
    now_m = time.monotonic()
    if now_m - _last_periodic_cleanup < 3600.0:
        return
    _last_periodic_cleanup = now_m
    try:
        db.cleanup_old_records()
    except Exception:
        pass


@app.post("/ai/chat")
async def site_ai_chat(body: SiteAiChatBody, request: Request) -> dict[str, str]:
    ip = _client_ip(request)
    if not rate_limiter.allow(f"siteai:ip:{ip}", 12, 300):
        raise HTTPException(status_code=429, detail="Слишком много запросов. Попробуй чуть позже.")
    if not rate_limiter.allow("siteai:global:1h", 250, 3600) or not rate_limiter.allow(
        "siteai:global:1d", 1500, 86400
    ):
        raise HTTPException(
            status_code=429,
            detail="Дневной лимит публичного чата исчерпан. Попробуй позже или открой Milwhy AI в лаунчере.",
        )
    answer, source = await ask_site_ai(body.message)
    return {"answer": answer, "source": source}


@app.post("/ai/monitor")
async def monitor_ai_analyze(
    body: MonitorAiBody,
    request: Request,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    ip = _client_ip(request)
    if not rate_limiter.allow(f"monitor:u:{uid}", 6, 300) or not rate_limiter.allow(
        f"monitor:ip:{ip}", 12, 300
    ):
        raise HTTPException(status_code=429, detail="Слишком много запросов. Попробуйте позже.")

    is_owner = _is_owner_user(user)
    has_plus = _has_active_plus(user)
    used_trial = False
    if not is_owner and not has_plus:
        updated = db.execute(
            "UPDATE users SET monitor_trial_used = 1 WHERE id = %s AND monitor_trial_used = 0",
            (uid,),
        )
        if not updated:
            raise HTTPException(
                status_code=403,
                detail="Чтобы использовать эту функцию, приобретите подписку Plus на сайте",
            )
        used_trial = True

    text, actions, err = await ask_monitor_ai(
        build_id=body.build_id,
        mc_version=body.mc_version,
        duration_secs=body.duration_secs,
        avg_cpu=body.avg_cpu,
        peak_cpu=body.peak_cpu,
        avg_ram_mb=body.avg_ram_mb,
        peak_ram_mb=body.peak_ram_mb,
        avg_fps=body.avg_fps,
        min_fps=body.min_fps,
        lag_warnings=body.lag_warnings,
        logs_excerpt=body.logs_excerpt,
        current_java=body.current_java,
        current_ram_mb=body.current_ram_mb,
        current_jvm_preset=body.current_jvm_preset,
        installed_mods=body.installed_mods,
    )
    if err or not text:
        raise HTTPException(status_code=503, detail=err or "ИИ-анализ временно недоступен.")
    return {
        "analysis": text,
        "actions": actions,
        "trial_used": used_trial or bool(int(user.get("monitor_trial_used") or 0)),
        "has_plus": has_plus,
    }


@app.post("/ai/plus-chat")
async def plus_ai_chat(
    body: PlusChatBody,
    request: Request,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    ip = _client_ip(request)
    if not rate_limiter.allow(f"pluschat:u:{uid}", 20, 300) or not rate_limiter.allow(
        f"pluschat:ip:{ip}", 30, 300
    ):
        raise HTTPException(status_code=429, detail="Слишком много запросов. Попробуйте позже.")
    is_owner = _is_owner_user(user)
    has_plus = _has_active_plus(user)
    if not is_owner and not has_plus:
        raise HTTPException(
            status_code=403,
            detail="Чат с Milwhy AI доступен только с подпиской Plus",
        )
    _, reset_at = _normalize_plus_ai_quota(user, persist=True)
    ai_limit = _plus_ai_limit_for_user(user)
    is_unlimited = is_owner or ai_limit is None
    if not is_unlimited:
        reserved = db.execute(
            "UPDATE users SET plus_ai_used = plus_ai_used + 1 WHERE id = %s AND plus_ai_used < %s",
            (uid, ai_limit),
        )
        if not reserved:
            raise HTTPException(
                status_code=429,
                detail=f"Недельный лимит сообщений PLUS ({ai_limit}) исчерпан. Он сбросится автоматически через 7 дней.",
            )
    answer, err = await ask_plus_chat(body.message, body.context, body.history)
    if err or not answer:
        if not is_unlimited:
            db.execute(
                "UPDATE users SET plus_ai_used = CASE WHEN plus_ai_used > 0 THEN plus_ai_used - 1 ELSE 0 END WHERE id = %s",
                (uid,),
            )
        raise HTTPException(status_code=503, detail=err or "Milwhy AI временно недоступен.")
    row = db.query_one("SELECT plus_ai_used, plus_ai_reset_at FROM users WHERE id = %s", (uid,))
    used_now = int((row or {}).get("plus_ai_used") or 0)
    reset_now = int((row or {}).get("plus_ai_reset_at") or reset_at)
    return {
        "answer": answer,
        "plus_ai_used": used_now,
        "plus_ai_limit": 0 if is_unlimited else ai_limit,
        "plus_ai_unlimited": is_unlimited,
        "plus_ai_reset_at": reset_now,
    }


PLUS_TIERS: list[tuple[str, int | None, dict[str, float]]] = [
    ("lifetime", None, {"RUB": 5000.0, "USD": 60.0, "EUR": 55.0, "AZN": 100.0}),
    ("year", 365, {"RUB": 999.0, "USD": 12.0, "EUR": 11.0, "AZN": 20.0}),
    ("month", 30, {"RUB": 119.0, "USD": 2.37, "EUR": 2.15, "AZN": 4.0}),
]
PLUS_TIER_LABELS: dict[str, str] = {
    "lifetime": "Навсегда",
    "year": "1 год",
    "month": "1 месяц",
}
_USERNAME_TOKEN_RE = re.compile(r"[A-Za-z0-9_]{3,16}")


def _resolve_plus_tier(amount: float, currency: str) -> tuple[str, int | None] | None:
    cur = (currency or "RUB").strip().upper()
    eps = 1e-4
    for tier_slug, days, thresholds in PLUS_TIERS:
        min_amt = thresholds.get(cur)
        if min_amt is None:
            continue
        if amount + eps >= min_amt:
            return tier_slug, days
    return None


def _donation_qualifies_for_plus(amount: float, currency: str) -> bool:
    return _resolve_plus_tier(amount, currency) is not None


def _find_user_for_donation(donor_name: str, message: str) -> dict[str, Any] | None:
    clean_donor = (donor_name or "").strip().lower()
    if clean_donor and clean_donor != "аноним":
        row = db.query_one("SELECT * FROM users WHERE username_lower = %s", (clean_donor,))
        if row:
            return row
    for tok in _USERNAME_TOKEN_RE.findall(message or ""):
        row = db.query_one("SELECT * FROM users WHERE username_lower = %s", (tok.lower(),))
        if row:
            return row
    return None


def _process_donations_for_plus(items: list[dict[str, Any]]) -> list[dict[str, Any]]:
    now = int(time.time())
    results: list[dict[str, Any]] = []
    for item in items:
        raw_id = item.get("id")
        if raw_id is None:
            continue
        donation_id = str(raw_id).strip()
        if not donation_id:
            continue
        existing = db.query_one(
            "SELECT donation_id, status, matched_username FROM processed_donations WHERE donation_id = %s",
            (donation_id,),
        )
        if existing:
            results.append(existing)
            continue
        amount = float(item.get("amount") or 0.0)
        currency = str(item.get("currency") or "RUB").upper()
        donor_name = _clean_donation_text(item.get("username"), 40)
        message = _clean_donation_text(item.get("message"), 180)
        tier_match = _resolve_plus_tier(amount, currency)
        if tier_match is None:
            db.execute(
                "INSERT INTO processed_donations (donation_id, user_id, matched_username, donor_name, amount, currency, status, processed_at) "
                "VALUES (%s, %s, %s, %s, %s, %s, %s, %s)",
                (donation_id, None, None, donor_name, amount, currency, "support_amount", now),
            )
            results.append({"donation_id": donation_id, "status": "support_amount", "matched_username": None})
            continue
        user = _find_user_for_donation(donor_name, message)
        if user is None:
            db.execute(
                "INSERT INTO processed_donations (donation_id, user_id, matched_username, donor_name, amount, currency, status, processed_at) "
                "VALUES (%s, %s, %s, %s, %s, %s, %s, %s)",
                (donation_id, None, None, donor_name, amount, currency, "support_no_user", now),
            )
            results.append({"donation_id": donation_id, "status": "support_no_user", "matched_username": None})
            continue
        tier_slug, duration_days = tier_match
        uid = int(user["id"])
        already_lifetime = bool(int(user.get("plus_lifetime") or 0))
        if duration_days is None or already_lifetime:
            db.execute(
                "UPDATE users SET has_plus = 1, plus_lifetime = 1, plus_tier = %s, plus_until = NULL WHERE id = %s",
                ("lifetime", uid),
            )
            effective_tier = "lifetime"
        else:
            current_until = int(user.get("plus_until") or 0)
            existing_tier = str(user.get("plus_tier") or "").strip().lower()
            base_ts = current_until if current_until > now else now
            new_until = base_ts + duration_days * 86400
            if existing_tier == "year" and current_until > now and tier_slug == "month":
                effective_tier = "year"
            else:
                effective_tier = tier_slug
            db.execute(
                "UPDATE users SET has_plus = 1, plus_tier = %s, plus_until = %s WHERE id = %s",
                (effective_tier, new_until, uid),
            )
        status_code = f"activated_{effective_tier}"
        db.execute(
            "INSERT INTO processed_donations (donation_id, user_id, matched_username, donor_name, amount, currency, status, processed_at) "
            "VALUES (%s, %s, %s, %s, %s, %s, %s, %s)",
            (donation_id, uid, user["username"], donor_name, amount, currency, status_code, now),
        )
        try:
            from .discord_roles import sync_discord_plus_role_sync
            sync_discord_plus_role_sync(user.get("discord_user_id"), True)
        except Exception:
            pass
        results.append(
            {
                "donation_id": donation_id,
                "status": status_code,
                "tier": effective_tier,
                "matched_username": user["username"],
            }
        )
    return results


@app.post("/plus/check-donation")
async def check_plus_donation(
    request: Request,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    ip = _client_ip(request)
    if not rate_limiter.allow(f"pluschk:u:{uid}", 8, 120) or not rate_limiter.allow(
        f"pluschk:ip:{ip}", 20, 120
    ):
        raise HTTPException(status_code=429, detail="Подождите немного перед повторной проверкой.")
    if not settings.donation_alerts_token:
        return {
            "status": "disabled",
            "message": "Автопроверка DonationAlerts временно недоступна.",
            "has_plus": _has_active_plus(user),
            "plus_lifetime": bool(int(user.get("plus_lifetime") or 0)) or _is_owner_user(user),
        }
    fresh = await _fetch_donations()
    if fresh is None:
        return {
            "status": "error",
            "message": "Не удалось получить список донатов. Попробуйте через 30 секунд.",
            "has_plus": _has_active_plus(user),
            "plus_lifetime": bool(int(user.get("plus_lifetime") or 0)) or _is_owner_user(user),
        }
    _donations_cache["at"] = time.time()
    _donations_cache["items"] = fresh[:4]
    processed = _process_donations_for_plus(fresh)
    refreshed_user = db.query_one("SELECT * FROM users WHERE id = %s", (uid,)) or user
    active = _has_active_plus(refreshed_user)
    is_life = bool(int(refreshed_user.get("plus_lifetime") or 0)) or _is_owner_user(refreshed_user)
    tier_rank = {"month": 1, "year": 2, "lifetime": 3}
    matched_tier = None
    for row in processed:
        if (row.get("matched_username") or "").lower() == refreshed_user["username_lower"]:
            st = str(row.get("status") or "")
            if st.startswith("activated_"):
                cand = st.removeprefix("activated_")
                if matched_tier is None or tier_rank.get(cand, 0) > tier_rank.get(matched_tier, 0):
                    matched_tier = cand
    if active:
        eff_tier = _effective_plus_tier(refreshed_user)
        if is_life:
            msg = "Подписка PLUS (Навсегда) активна на вашем аккаунте Milwhy!"
        elif matched_tier in PLUS_TIER_LABELS:
            msg = f"Подписка PLUS ({PLUS_TIER_LABELS[matched_tier]}) активна на вашем аккаунте Milwhy!"
        elif eff_tier in PLUS_TIER_LABELS:
            msg = f"Подписка PLUS ({PLUS_TIER_LABELS[eff_tier]}) активна на вашем аккаунте Milwhy!"
        else:
            msg = "Подписка PLUS активна на вашем аккаунте Milwhy!"
        ai_limit = _plus_ai_limit_for_user(refreshed_user)
        ai_unlimited = is_life or ai_limit is None
        return {
            "status": "activated",
            "has_plus": True,
            "plus_lifetime": is_life,
            "plus_tier": "lifetime" if is_life else (matched_tier or eff_tier),
            "plus_until": None if is_life else refreshed_user.get("plus_until"),
            "plus_ai_limit": 0 if ai_unlimited else ai_limit,
            "plus_ai_unlimited": ai_unlimited,
            "message": msg,
        }
    return {
        "status": "not_found",
        "has_plus": False,
        "plus_lifetime": False,
        "message": (
            "Платёж с вашим ником пока не найден. "
            "Такого ника не было в нике или комментарии доната, либо платёж ещё обрабатывается "
            "(если вы отправили без ника - скорее всего вы просто поддержали проект, спасибо!)."
        ),
    }


@app.get("/donations/recent")
async def donations_recent() -> JSONResponse:
    if not settings.donation_alerts_token:
        return JSONResponse(
            {"enabled": False, "items": [], "error": False},
            headers={"Cache-Control": "public, max-age=30"},
        )
    now = time.time()
    if now - float(_donations_cache["at"]) < settings.donation_alerts_cache_sec:
        return JSONResponse(
            {"enabled": True, "items": _donations_cache["items"], "error": False},
            headers={"Cache-Control": "public, max-age=30"},
        )
    fresh = await _fetch_donations()
    if fresh is None:
        return JSONResponse(
            {"enabled": True, "items": _donations_cache["items"], "error": True},
            headers={"Cache-Control": "no-store"},
        )
    _donations_cache["at"] = now
    _donations_cache["items"] = fresh[:4]
    try:
        _process_donations_for_plus(fresh)
    except Exception:
        logger.exception("Failed to process donations for PLUS")
    return JSONResponse(
        {"enabled": True, "items": fresh[:4], "error": False},
        headers={"Cache-Control": "public, max-age=30"},
    )


@app.post("/auth/register", status_code=201)
def register(body: AuthBody, request: Request, response: Response) -> dict[str, Any]:
    ip = _client_ip(request)
    if not rate_limiter.allow(f"reg:ip:{ip}", 6, 300):
        raise HTTPException(status_code=429, detail="Слишком много регистраций, повторите позже")

    username = body.username.strip()
    if err := validate_username(username):
        raise HTTPException(status_code=400, detail=err)
    if err := validate_password(body.password):
        raise HTTPException(status_code=400, detail=err)

    u_lower = username.lower()
    if db.query_one("SELECT id FROM users WHERE username_lower = %s", (u_lower,)):
        raise HTTPException(status_code=409, detail="Этот логин уже занят")

    now = int(time.time())
    u_uuid = make_user_uuid(u_lower)
    pw_hash = hash_password(body.password)
    db.execute(
        """
        INSERT INTO users (uuid, username, username_lower, password_hash, skin_model, created_at)
        VALUES (%s, %s, %s, %s, 'classic', %s)
        """,
        (u_uuid, username, u_lower, pw_hash, now),
    )
    user = db.query_one("SELECT * FROM users WHERE username_lower = %s", (u_lower,))
    assert user is not None
    return _issue_session(request, response, user)


@app.post("/auth/login")
def login(body: AuthBody, request: Request, response: Response) -> dict[str, Any]:
    ip = _client_ip(request)
    username = body.username.strip()
    u_lower = username.lower()

    if not rate_limiter.allow(f"login:ip:{ip}", 12, 300) or not rate_limiter.allow(
        f"login:user:{u_lower}", 8, 300
    ):
        raise HTTPException(status_code=429, detail="Слишком много попыток входа, подождите 5 минут")

    user = db.query_one("SELECT * FROM users WHERE username_lower = %s", (u_lower,))
    ua = request.headers.get("user-agent") or ""
    from .security_center import record_login_event, verify_and_consume_second_factor

    if not user or not verify_password(body.password, user["password_hash"]):
        record_login_event(int(user["id"]) if user else None, u_lower, ip, ua, False, "bad_password")
        raise HTTPException(status_code=401, detail="Неверный логин или пароль")

    if bool(int(user.get("totp_enabled") or 0)):
        ok, why = verify_and_consume_second_factor(user, body.totp_code)
        if not ok:
            if why == "missing":
                raise HTTPException(
                    status_code=401,
                    detail="Требуется код 2FA из приложения или код восстановления",
                    headers={"X-2FA-Required": "1"},
                )
            record_login_event(int(user["id"]), u_lower, ip, ua, False, "bad_2fa")
            raise HTTPException(
                status_code=401,
                detail="Неверный код 2FA или код восстановления",
                headers={"X-2FA-Required": "1"},
            )

    record_login_event(int(user["id"]), u_lower, ip, ua, True, "ok")
    _maybe_periodic_cleanup()
    return _issue_session(request, response, user)


@app.post("/auth/refresh")
def refresh_token(
    request: Request,
    response: Response,
    body: RefreshBody | None = None,
) -> dict[str, Any]:
    body_token = body.refresh_token if body else None
    raw = body_token or request.cookies.get(REFRESH_COOKIE)
    if not raw:
        raise HTTPException(status_code=401, detail="Отсутствует refresh_token")
    if not body_token and not _cookie_origin_ok(request):
        raise HTTPException(status_code=403, detail="Запрос с недопустимого источника")

    ip = _client_ip(request)
    if not rate_limiter.allow(f"refresh:ip:{ip}", 30, 300):
        raise HTTPException(
            status_code=429,
            detail="Слишком много запросов обновления токена",
            headers={"Retry-After": "300"},
        )

    now = int(time.time())
    th = hash_refresh_token(raw)
    row = db.query_one("SELECT * FROM refresh_tokens WHERE token_hash = %s", (th,))
    if not row:
        raise HTTPException(status_code=401, detail="Недействительный refresh_token")

    if row.get("revoked_at") is not None:
        db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE family_id = %s AND revoked_at IS NULL",
            (now, row["family_id"]),
        )
        _clear_refresh_cookie(response)
        raise HTTPException(status_code=401, detail="Обнаружено повторное использование токена, сессия отозвана")

    if int(row["expires_at"]) < now:
        _clear_refresh_cookie(response)
        raise HTTPException(status_code=401, detail="Срок действия refresh_token истёк")

    db.execute("UPDATE refresh_tokens SET revoked_at = %s WHERE id = %s", (now, row["id"]))
    user = db.query_one("SELECT * FROM users WHERE id = %s", (row["user_id"],))
    if not user:
        raise HTTPException(status_code=401, detail="Пользователь не найден")

    return _issue_session(request, response, user, family_id=row["family_id"])


@app.post("/auth/logout")
def logout(
    request: Request,
    response: Response,
    body: RefreshBody | None = None,
) -> dict[str, Any]:
    body_token = body.refresh_token if body else None
    raw = body_token or request.cookies.get(REFRESH_COOKIE)
    if not body_token and raw and not _cookie_origin_ok(request):
        raise HTTPException(status_code=403, detail="Запрос с недопустимого источника")
    if raw:
        now = int(time.time())
        db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE token_hash = %s",
            (now, hash_refresh_token(raw)),
        )
    _clear_refresh_cookie(response)
    return {"ok": True}


@app.post("/auth/change-password")
def change_password(
    body: ChangePasswordBody,
    request: Request,
    response: Response,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    ip = _client_ip(request)
    if not rate_limiter.allow(f"pw:u:{uid}", 5, 300) or not rate_limiter.allow(f"pw:ip:{ip}", 15, 300):
        raise HTTPException(status_code=429, detail="Слишком много попыток, повторите позже")
    if not verify_password(body.current_password, user["password_hash"]):
        raise HTTPException(status_code=400, detail="Текущий пароль неверный")
    err = validate_password(body.new_password)
    if err:
        raise HTTPException(status_code=400, detail=err)
    if verify_password(body.new_password, user["password_hash"]):
        raise HTTPException(status_code=400, detail="Новый пароль должен отличаться от текущего")
    now = int(time.time())
    new_hash = hash_password(body.new_password)
    db.execute(
        "UPDATE users SET password_hash = %s, token_version = token_version + 1 WHERE id = %s",
        (new_hash, uid),
    )
    db.execute(
        "UPDATE refresh_tokens SET revoked_at = %s WHERE user_id = %s AND revoked_at IS NULL",
        (now, uid),
    )
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
    assert updated is not None
    return _issue_session(request, response, updated)


@app.get("/me")
def get_me(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    return _me_response(user)


@app.get("/me/profile")
def get_my_profile(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    return _me_response(user)


@app.patch("/me/profile")
def update_my_profile(
    body: ProfileUpdateBody,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    sets: list[str] = []
    params: list[Any] = []
    if body.status is not None:
        clean = "".join(ch for ch in body.status.strip() if ch == "\n" or ord(ch) >= 32)[:120]
        sets.append("profile_status = %s")
        params.append(clean)
    if body.bio is not None:
        clean = "".join(ch for ch in body.bio.strip() if ch in "\n\t" or ord(ch) >= 32)[:500]
        sets.append("profile_bio = %s")
        params.append(clean)
    if body.profile_visibility is not None:
        vis = body.profile_visibility.strip().lower()
        if vis not in ("public", "friends", "private"):
            raise HTTPException(
                status_code=400,
                detail="Видимость должна быть public, friends или private",
            )
        sets.append("profile_visibility = %s")
        params.append(vis)
    if body.allow_friend_requests is not None:
        sets.append("allow_friend_requests = %s")
        params.append(1 if body.allow_friend_requests else 0)
    if sets:
        params.append(uid)
        db.execute(f"UPDATE users SET {', '.join(sets)} WHERE id = %s", tuple(params))
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
    assert updated is not None
    return _me_response(updated)


SYNC_THEME_KEYS = {"theme", "custom_theme"}
SYNC_SETTING_KEYS = {
    "language",
    "auto_memory",
    "memory_mb",
    "max_xms",
    "jvm_preset",
    "custom_jvm_args",
    "custom_game_args",
    "window_width",
    "window_height",
    "fullscreen",
    "gpu_mode",
    "use_gamemode",
    "open_console_on_crash",
    "discord_rpc_enabled",
    "milwhy_share_server",
    "verify_hashes",
    "concurrent_downloads",
    "compact_sidebar",
    "animated_banner",
    "winter_snow_enabled",
    "mascot",
    "backup_before_updates",
    "cloud_sync_enabled",
    "suppress_perf_warning",
}

TENURE_ACHIEVEMENTS = [
    (30, "1 месяц с нами!", "Первый месяц в лагере Milwhy"),
    (180, "6 месяцев с нами!", "Полгода с лаунчером Milwhy"),
    (365, "1 год с нами!", "Целый год вместе"),
    (730, "2 года с нами!", "Два года в сообществе"),
    (1825, "5 лет с нами!", "Полпятилетия с Milwhy"),
    (3650, "10 лет с нами!", "Десятилетие Milwhy"),
]

PLAYTIME_ACHIEVEMENTS = [
    (3600, "1 час в игре", "Первые 60 минут в Minecraft"),
    (36000, "10 часов в игре", "10 часов за любимым делом"),
    (360000, "100 часов в игре", "Сотня часов в Minecraft"),
    (1800000, "500 часов в игре", "Полтысячи часов в игре"),
    (3600000, "1000 часов в игре", "Тысяча часов в Minecraft"),
    (7200000, "2000 часов в игре", "Две тысячи часов в Minecraft"),
]


def _build_achievements(created_at: int, playtime_secs: int, now: int | None = None) -> list[dict[str, Any]]:
    now = int(time.time()) if now is None else int(now)
    created = max(0, int(created_at or 0))
    tenure_secs = max(0, now - created)
    play_secs = max(0, int(playtime_secs or 0))
    items: list[dict[str, Any]] = []
    for days, title, desc in TENURE_ACHIEVEMENTS:
        target = days * 86400
        items.append(
            {
                "id": f"tenure_{days}d",
                "category": "tenure",
                "title": title,
                "description": desc,
                "unlocked": tenure_secs >= target,
                "progress": min(1.0, round(tenure_secs / target, 4)),
                "current": tenure_secs,
                "target": target,
                "unit": "seconds",
            }
        )
    for seconds, title, desc in PLAYTIME_ACHIEVEMENTS:
        items.append(
            {
                "id": f"playtime_{seconds}s",
                "category": "playtime",
                "title": title,
                "description": desc,
                "unlocked": play_secs >= seconds,
                "progress": min(1.0, round(play_secs / seconds, 4)),
                "current": play_secs,
                "target": seconds,
                "unit": "seconds",
            }
        )
    return items


def _achievement_payload(row: dict[str, Any]) -> dict[str, Any]:
    now = int(time.time())
    created = int(row.get("created_at") or now)
    playtime = int(row.get("playtime_secs") or 0)
    items = _build_achievements(created, playtime, now)
    return {
        "achievements": items,
        "unlocked_count": sum(1 for item in items if item["unlocked"]),
        "total": len(items),
        "tenure_days": max(0, (now - created) // 86400),
        "playtime_secs": playtime,
        "is_owner": _is_owner_user(row),
    }


def _parse_sync_json(raw: Any) -> dict[str, Any]:
    if isinstance(raw, dict):
        return raw
    try:
        parsed = json.loads(raw or "{}")
    except Exception:
        return {}
    return parsed if isinstance(parsed, dict) else {}


def _clean_sync_object(value: Any, allowed: set[str], label: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise HTTPException(status_code=400, detail=f"{label} должен быть объектом")
    cleaned = {key: val for key, val in value.items() if key in allowed}
    encoded = json.dumps(cleaned, ensure_ascii=False, separators=(",", ":"))
    if len(encoded.encode("utf-8")) > 20000:
        raise HTTPException(status_code=400, detail=f"{label} слишком большой")
    return cleaned


@app.get("/me/achievements")
def my_achievements(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    return _achievement_payload(user)


@app.get("/users/{uuid_or_name}/achievements")
def user_achievements(
    uuid_or_name: str,
    viewer: dict[str, Any] | None = Depends(optional_user),
) -> dict[str, Any]:
    row = _find_user(uuid_or_name)
    if not row:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    if not _can_view_profile(row, viewer):
        raise HTTPException(status_code=403, detail="Достижения скрыты настройками приватности")
    return _achievement_payload(row)


@app.post("/me/playtime")
def update_my_playtime(
    body: PlaytimeBody,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    db.execute(
        "UPDATE users SET playtime_secs = %s WHERE id = %s AND playtime_secs < %s",
        (body.playtime_secs, uid, body.playtime_secs),
    )
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
    if not updated:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    data = _me_response(updated)
    data.update(_achievement_payload(updated))
    return data


@app.get("/me/sync")
def get_my_sync(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    row = db.query_one("SELECT * FROM user_sync WHERE user_id = %s", (int(user["id"]),))
    if not row:
        return {"theme": {}, "settings": {}, "updated_at": 0}
    return {
        "theme": _parse_sync_json(row.get("theme_json")),
        "settings": _parse_sync_json(row.get("settings_json")),
        "updated_at": int(row.get("updated_at") or 0),
    }


@app.put("/me/sync")
async def put_my_sync(
    request: Request,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    try:
        payload = await request.json()
    except Exception:
        raise HTTPException(status_code=400, detail="Некорректный JSON")
    if not isinstance(payload, dict):
        raise HTTPException(status_code=400, detail="Ожидается объект")
    unknown = set(payload.keys()) - {"theme", "settings"}
    if unknown:
        raise HTTPException(
            status_code=400,
            detail="Синхронизируются только тема и настройки, сборки и моды не передаются",
        )
    current = db.query_one("SELECT * FROM user_sync WHERE user_id = %s", (uid,))
    theme = _parse_sync_json(current.get("theme_json") if current else "{}")
    settings = _parse_sync_json(current.get("settings_json") if current else "{}")
    if "theme" in payload and payload["theme"] is not None:
        theme = _clean_sync_object(payload["theme"], SYNC_THEME_KEYS, "Тема")
    if "settings" in payload and payload["settings"] is not None:
        settings = _clean_sync_object(payload["settings"], SYNC_SETTING_KEYS, "Настройки")
    now = int(time.time())
    db.execute(
        """
        INSERT INTO user_sync (user_id, theme_json, settings_json, updated_at)
        VALUES (%s, %s, %s, %s)
        ON CONFLICT (user_id) DO UPDATE SET
            theme_json = EXCLUDED.theme_json,
            settings_json = EXCLUDED.settings_json,
            updated_at = EXCLUDED.updated_at
        """,
        (
            uid,
            json.dumps(theme, ensure_ascii=False, separators=(",", ":")),
            json.dumps(settings, ensure_ascii=False, separators=(",", ":")),
            now,
        ),
    )
    return {"theme": theme, "settings": settings, "updated_at": now}


BUILD_CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"


def _normalize_build_code(code: str) -> str:
    return code.strip().upper()


def _new_build_code() -> str:
    return "".join(secrets.choice(BUILD_CODE_ALPHABET) for _ in range(7))


@app.post("/builds/share", status_code=201)
def share_build(
    body: BuildShareBody,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    name = body.name.strip()[:80]
    if not name:
        raise HTTPException(status_code=400, detail="Укажите название сборки")
    raw = json.dumps(body.build, ensure_ascii=False, separators=(",", ":"))
    if len(raw.encode("utf-8")) > 512 * 1024:
        raise HTTPException(status_code=400, detail="Сборка слишком большая для общего кода")
    code = ""
    for _ in range(8):
        candidate = _new_build_code()
        if not db.query_one("SELECT id FROM shared_builds WHERE code = %s", (candidate,)):
            code = candidate
            break
    if not code:
        raise HTTPException(status_code=503, detail="Не удалось создать код, попробуйте снова")
    now = int(time.time())
    db.execute(
        """
        INSERT INTO shared_builds
            (code, owner_id, owner_name, name, mc_version, loader, payload_json, created_at)
        VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
        """,
        (
            code,
            uid,
            user["username"],
            name,
            body.mc_version.strip()[:40],
            body.loader.strip()[:24],
            raw,
            now,
        ),
    )
    return {
        "code": code,
        "url": f"{settings.public_base_url}/build.html?code={code}",
        "uses": 0,
        "created_at": now,
    }


@app.post("/builds/send", status_code=201)
def send_build_to_friend(
    body: BuildSendBody,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    if not rate_limiter.allow(f"buildsend:u:{uid}", 30, 300):
        raise HTTPException(status_code=429, detail="Слишком много отправок, повторите позже")
    target = None
    if body.friend_id is not None:
        target = db.query_one("SELECT * FROM users WHERE id = %s", (int(body.friend_id),))
    elif body.username:
        target = db.query_one(
            "SELECT * FROM users WHERE username_lower = %s",
            (body.username.strip().lower(),),
        )
    if not target:
        raise HTTPException(status_code=404, detail="Друг не найден")
    tid = int(target["id"])
    if tid == uid:
        raise HTTPException(status_code=400, detail="Нельзя отправить сборку себе")
    friendship = _friendship_row(uid, tid)
    if not friendship or friendship.get("status") != "accepted":
        raise HTTPException(status_code=403, detail="Отправлять сборки можно только друзьям")
    name = body.name.strip()[:80]
    if not name:
        raise HTTPException(status_code=400, detail="Укажите название сборки")
    raw = json.dumps(body.build, ensure_ascii=False, separators=(",", ":"))
    if len(raw.encode("utf-8")) > 512 * 1024:
        raise HTTPException(status_code=400, detail="Сборка слишком большая для отправки")
    now = int(time.time())
    db.execute(
        """
        INSERT INTO build_shares
            (sender_id, target_id, name, mc_version, loader, payload_json, status, created_at)
        VALUES (%s, %s, %s, %s, %s, %s, 'pending', %s)
        """,
        (
            uid,
            tid,
            name,
            body.mc_version.strip()[:40],
            body.loader.strip()[:24],
            raw,
            now,
        ),
    )
    row = db.query_one(
        "SELECT id FROM build_shares WHERE sender_id = %s AND target_id = %s ORDER BY id DESC LIMIT 1",
        (uid, tid),
    )
    return {
        "ok": True,
        "id": int(row["id"]) if row else 0,
        "target_id": tid,
        "target_username": target["username"],
    }


@app.get("/builds/incoming")
def incoming_build_shares(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    uid = int(user["id"])
    rows = db.query_all(
        """
        SELECT s.id, s.sender_id, s.name, s.mc_version, s.loader, s.created_at,
               u.uuid AS sender_uuid, u.username AS sender_username,
               u.skin_key, u.skin_version, u.username_lower AS sender_lower,
               u.has_plus, u.plus_until, u.plus_lifetime
        FROM build_shares s
        JOIN users u ON u.id = s.sender_id
        WHERE s.target_id = %s AND s.status = 'pending'
        ORDER BY s.created_at DESC, s.id DESC
        LIMIT 50
        """,
        (uid,),
    )
    incoming = []
    for row in rows:
        sender_meta = {
            "username_lower": row.get("sender_lower"),
            "has_plus": row.get("has_plus"),
            "plus_until": row.get("plus_until"),
            "plus_lifetime": row.get("plus_lifetime"),
        }
        incoming.append(
            {
                "id": int(row["id"]),
                "sender_id": int(row["sender_id"]),
                "sender_username": row["sender_username"],
                "sender_uuid": row["sender_uuid"],
                "sender_skin_url": storage.public_url(
                    row.get("skin_key"), int(row.get("skin_version") or 0)
                ),
                "sender_is_owner": _is_owner_user(sender_meta),
                "sender_has_plus": _has_active_plus(sender_meta),
                "name": row["name"],
                "mc_version": row.get("mc_version") or "",
                "loader": row.get("loader") or "",
                "created_at": int(row.get("created_at") or 0),
            }
        )
    return {"incoming": incoming}


@app.post("/builds/incoming/{share_id}/accept")
def accept_build_share(
    share_id: int,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    row = db.query_one(
        """
        SELECT s.*, u.username AS sender_username
        FROM build_shares s
        JOIN users u ON u.id = s.sender_id
        WHERE s.id = %s AND s.target_id = %s AND s.status = 'pending'
        """,
        (share_id, uid),
    )
    if not row:
        raise HTTPException(status_code=404, detail="Предложение сборки не найдено")
    now = int(time.time())
    updated = db.execute(
        "UPDATE build_shares SET status = 'accepted', responded_at = %s WHERE id = %s AND target_id = %s AND status = 'pending'",
        (now, share_id, uid),
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Предложение сборки не найдено")
    try:
        build = json.loads(row.get("payload_json") or "{}")
    except Exception:
        build = {}
    return {
        "id": int(row["id"]),
        "name": row["name"],
        "mc_version": row.get("mc_version") or "",
        "loader": row.get("loader") or "",
        "owner_name": row.get("sender_username") or "",
        "is_owner": (row.get("sender_username") or "").lower() == "m1lwh",
        "build": build,
        "uses": 1,
        "created_at": int(row.get("created_at") or 0),
    }


@app.post("/builds/incoming/{share_id}/decline")
def decline_build_share(
    share_id: int,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    updated = db.execute(
        "UPDATE build_shares SET status = 'declined', responded_at = %s WHERE id = %s AND target_id = %s AND status = 'pending'",
        (int(time.time()), share_id, uid),
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Предложение сборки не найдено")
    return {"ok": True}


@app.get("/builds/{code}")
def get_shared_build(code: str) -> dict[str, Any]:
    norm = _normalize_build_code(code)
    if not re.fullmatch(r"[A-Z0-9]{4,16}", norm):
        raise HTTPException(status_code=404, detail="Код сборки не найден")
    row = db.query_one("SELECT * FROM shared_builds WHERE code = %s", (norm,))
    if row:
        db.execute("UPDATE shared_builds SET uses = uses + 1 WHERE id = %s", (row["id"],))
        try:
            build = json.loads(row.get("payload_json") or "{}")
        except Exception:
            build = {}
        return {
            "code": row["code"],
            "name": row["name"],
            "mc_version": row["mc_version"],
            "loader": row["loader"],
            "owner_name": row["owner_name"],
            "is_owner": row["owner_name"].lower() == "m1lwh",
            "build": build,
            "uses": int(row.get("uses") or 0) + 1,
            "created_at": int(row.get("created_at") or 0),
        }
    wrow = db.query_one("SELECT * FROM web_builds WHERE code = %s", (norm,))
    if not wrow:
        raise HTTPException(status_code=404, detail="Код сборки не найден")
    db.execute("UPDATE web_builds SET uses = uses + 1 WHERE id = %s", (wrow["id"],))
    try:
        build = json.loads(wrow.get("payload_json") or "{}")
    except Exception:
        build = {}
    return {
        "code": wrow["code"],
        "name": wrow["name"],
        "mc_version": wrow["mc_version"],
        "loader": wrow["loader"],
        "owner_name": wrow["owner_name"],
        "is_owner": str(wrow.get("owner_name") or "").lower() == "m1lwh",
        "build": build,
        "uses": int(wrow.get("uses") or 0) + 1,
        "created_at": int(wrow.get("created_at") or 0),
    }


@app.get("/me/builds")
def my_shared_builds(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    rows = db.query_all(
        "SELECT code, name, mc_version, loader, uses, created_at FROM shared_builds WHERE owner_id = %s ORDER BY created_at DESC LIMIT 50",
        (int(user["id"]),),
    )
    return {"builds": rows}


@app.delete("/builds/{code}")
def delete_shared_build(code: str, user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    norm = _normalize_build_code(code)
    deleted = db.execute(
        "DELETE FROM shared_builds WHERE code = %s AND owner_id = %s",
        (norm, int(user["id"])),
    )
    if not deleted:
        raise HTTPException(status_code=404, detail="Сборка не найдена")
    return {"ok": True}


async def _upload_profile_media(
    file: UploadFile,
    kind: str,
    user: dict[str, Any],
) -> dict[str, Any]:
    uid = int(user["id"])
    if not rate_limiter.allow(f"media:u:{uid}", 12, 300):
        raise HTTPException(status_code=429, detail="Слишком много загрузок, повторите позже")
    raw = await file.read(MAX_PROFILE_IMAGE_BYTES + 1)
    if len(raw) > MAX_PROFILE_IMAGE_BYTES:
        raise HTTPException(status_code=400, detail="Файл превышает лимит 4 MB")
    try:
        cleaned, _mime = validate_and_sanitize_profile_image(raw, kind=kind)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc))
    now = int(time.time())
    if kind == "avatar":
        db.execute(
            """
            UPDATE users
            SET avatar_pending_png = %s, avatar_status = 'pending', avatar_pending_at = %s
            WHERE id = %s
            """,
            (cleaned, now, uid),
        )
    else:
        db.execute(
            """
            UPDATE users
            SET cover_pending_png = %s, cover_status = 'pending', cover_pending_at = %s
            WHERE id = %s
            """,
            (cleaned, now, uid),
        )
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
    assert updated is not None
    return _me_response(updated)


@app.post("/me/profile/avatar")
async def upload_profile_avatar(
    file: UploadFile = File(...),
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    return await _upload_profile_media(file, "avatar", user)


@app.post("/me/profile/cover")
async def upload_profile_cover(
    file: UploadFile = File(...),
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    return await _upload_profile_media(file, "cover", user)


@app.post("/me/skin")
async def upload_skin(
    file: UploadFile = File(...),
    model: str = Form("classic"),
    kind: str = Form("skin"),
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    clean_kind = kind.strip().lower()
    if clean_kind not in ("skin", "cape", "cape_gif"):
        raise HTTPException(status_code=400, detail="Недопустимый тип текстуры")
    clean_model = model.strip().lower()
    if clean_model not in ("classic", "slim"):
        clean_model = "classic"

    if clean_kind == "cape_gif":
        raw = await file.read(MAX_ANIMATED_CAPE_BYTES + 1)
        try:
            sanitized, first_frame = validate_and_sanitize_animated_cape(raw)
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc))
    else:
        raw = await file.read(130 * 1024)
        try:
            sanitized = validate_and_sanitize_texture(raw, kind=clean_kind)
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc))
        first_frame = sanitized

    now = int(time.time())
    storage_kind = "cape" if clean_kind == "cape_gif" else clean_kind
    key = f"{storage_kind}s/{user['uuid']}.png"
    if storage.use_s3:
        storage.put_png(key, first_frame)
        if clean_kind in ("cape", "cape_gif"):
            db.execute(
                "UPDATE users SET cape_key = %s, cape_version = %s, cape_png = NULL, cape_gif = %s WHERE id = %s",
                (key, now, sanitized if clean_kind == "cape_gif" else None, user["id"]),
            )
        else:
            db.execute(
                "UPDATE users SET skin_key = %s, skin_model = %s, skin_version = %s, skin_png = NULL WHERE id = %s",
                (key, clean_model, now, user["id"]),
            )
    else:
        if clean_kind in ("cape", "cape_gif"):
            db.execute(
                "UPDATE users SET cape_key = %s, cape_version = %s, cape_png = %s, cape_gif = %s WHERE id = %s",
                (key, now, first_frame, sanitized if clean_kind == "cape_gif" else None, user["id"]),
            )
        else:
            db.execute(
                "UPDATE users SET skin_key = %s, skin_model = %s, skin_version = %s, skin_png = %s WHERE id = %s",
                (key, clean_model, now, sanitized, user["id"]),
            )

    updated = db.query_one("SELECT * FROM users WHERE id = %s", (user["id"],))
    assert updated is not None
    return _me_response(updated)


@app.get("/skins/default/steve.png")
def serve_default_steve():
    return RawResponse(
        content=build_steve_png(),
        media_type="image/png",
        headers={"Cache-Control": "public, max-age=86400"},
    )


@app.get("/skins/{folder}/{filename}")
def serve_skin(folder: str, filename: str):
    if folder not in ("skins", "capes") or not filename.endswith(".png") or "/" in filename:
        raise HTTPException(status_code=404, detail="Not found")
    user_uuid = filename[:-4].replace("-", "")
    col = "cape_png" if folder == "capes" else "skin_png"
    row = db.query_one(f"SELECT {col} AS data FROM users WHERE uuid = %s", (user_uuid,))
    if row and row.get("data"):
        raw = bytes(row["data"])
        return RawResponse(
            content=raw,
            media_type="image/png",
            headers={"Cache-Control": "public, max-age=31536000, immutable"},
        )
    path = storage.get_local_path(f"{folder}/{filename}")
    if path is None:
        raise HTTPException(status_code=404, detail="Not found")
    return FileResponse(path, media_type="image/png", headers={"Cache-Control": "public, max-age=3600"})


@app.get("/users/{uuid_or_name}/textures")
def user_textures(uuid_or_name: str) -> dict[str, Any]:
    val = uuid_or_name.strip()
    row = db.query_one(
        "SELECT * FROM users WHERE uuid = %s OR username_lower = %s",
        (val.replace("-", ""), val.lower()),
    )
    if not row:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    skin_url = storage.public_url(row.get("skin_key"), int(row.get("skin_version") or 0))
    return {
        "uuid": row["uuid"],
        "username": row["username"],
        "skin_url": skin_url or _default_steve_url(),
        "skin_model": row.get("skin_model") or "classic",
        "cape_url": storage.public_url(row.get("cape_key"), int(row.get("cape_version") or 0)),
        "version": int(row.get("skin_version") or 0),
    }


@app.get("/users/{uuid_or_name}/profile")
def public_profile(
    uuid_or_name: str,
    viewer: dict[str, Any] | None = Depends(optional_user),
) -> dict[str, Any]:
    row = _find_user(uuid_or_name)
    if not row:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    viewer_id = int(viewer["id"]) if viewer else 0
    is_self = bool(viewer and viewer_id == int(row["id"]))
    relationship = _relationship(viewer_id, int(row["id"])) if viewer_id and not is_self else "none"
    is_friend = relationship == "friends"
    visibility = _profile_visibility(row)
    allow_requests = bool(row.get("allow_friend_requests", 1))
    base = {
        "username": row["username"],
        "uuid": row["uuid"],
        "is_admin": _is_admin_user(row),
        "is_owner": _is_owner_user(row),
        "has_plus": _has_active_plus(row),
        "plus_lifetime": _is_owner_user(row) or bool(int(row.get("plus_lifetime") or 0)),
        "plus_tier": _effective_plus_tier(row),
        "profile_visibility": visibility,
        "is_self": is_self,
        "is_friend": is_friend,
        "relationship": relationship,
        "can_send_friend_request": bool(allow_requests and not is_self and relationship == "none"),
        "allow_friend_requests": allow_requests,
    }
    if not _can_view_profile(row, viewer):
        base["is_private"] = True
        base["skin_url"] = _public_user(row)["skin_url"]
        return base
    data = _public_user(row)
    data.update(base)
    tid = int(row["id"])
    f_in = db.query_one("SELECT COUNT(*) AS cnt FROM user_follows WHERE target_id = %s", (tid,))
    f_out = db.query_one("SELECT COUNT(*) AS cnt FROM user_follows WHERE follower_id = %s", (tid,))
    b_cnt = db.query_one("SELECT COUNT(*) AS cnt FROM showcase_builds WHERE owner_id = %s", (tid,))
    is_fol = bool(
        viewer_id
        and viewer_id != tid
        and db.query_one(
            "SELECT 1 AS ok FROM user_follows WHERE follower_id = %s AND target_id = %s",
            (viewer_id, tid),
        )
    )
    data.update(
        is_private=False,
        profile_status=row.get("profile_status") or "",
        profile_bio=row.get("profile_bio") or "",
        avatar_url=_avatar_url(row),
        cover_url=_cover_url(row),
        followers_count=int((f_in or {}).get("cnt") or 0),
        following_count=int((f_out or {}).get("cnt") or 0),
        is_following=is_fol,
        published_builds_count=int((b_cnt or {}).get("cnt") or 0),
    )
    return data


@app.get("/users/{uuid_or_name}/avatar")
def profile_avatar(
    uuid_or_name: str,
    authorization: str | None = Header(default=None),
) -> RawResponse:
    return _serve_profile_media(uuid_or_name, "avatar", authorization)


@app.get("/users/{uuid_or_name}/cover")
def profile_cover(
    uuid_or_name: str,
    authorization: str | None = Header(default=None),
) -> RawResponse:
    return _serve_profile_media(uuid_or_name, "cover", authorization)


@app.get("/users/{uuid_or_name}/cape.gif")
def profile_animated_cape(
    uuid_or_name: str,
    authorization: str | None = Header(default=None),
) -> RawResponse:
    row = _find_user(uuid_or_name)
    if not row:
        raise HTTPException(status_code=404, detail="Not found")
    viewer = None
    if authorization and authorization.lower().startswith("bearer "):
        try:
            viewer = current_user(authorization)
        except HTTPException:
            viewer = None
    if not _can_view_profile(row, viewer) or not row.get("cape_gif"):
        raise HTTPException(status_code=404, detail="Not found")
    return RawResponse(
        content=bytes(row["cape_gif"]),
        media_type="image/gif",
        headers={"Cache-Control": "private, max-age=3600" if _profile_visibility(row) != "public"
                 else "public, max-age=31536000, immutable"},
    )


def _serve_profile_media(
    uuid_or_name: str, kind: str, authorization: str | None
) -> RawResponse:
    row = _find_user(uuid_or_name)
    if not row:
        raise HTTPException(status_code=404, detail="Not found")
    restricted = _profile_visibility(row) != "public"
    if restricted:
        viewer = None
        if authorization and authorization.lower().startswith("bearer "):
            try:
                viewer = current_user(authorization)
            except HTTPException:
                viewer = None
        if not _can_view_profile(row, viewer):
            raise HTTPException(status_code=404, detail="Not found")
    data = row.get("avatar_png" if kind == "avatar" else "cover_png")
    if not data:
        raise HTTPException(status_code=404, detail="Not found")
    headers = (
        {"Cache-Control": "private, max-age=3600"}
        if restricted
        else {"Cache-Control": "public, max-age=31536000, immutable"}
    )
    return RawResponse(
        content=bytes(data),
        media_type="image/png" if kind == "avatar" else "image/jpeg",
        headers=headers,
    )


@app.get("/admin/moderation")
def admin_moderation_list(_admin: dict[str, Any] = Depends(require_admin)) -> dict[str, Any]:
    rows = db.query_all(
        """
        SELECT id, uuid, username, avatar_status, cover_status,
               avatar_pending_png, cover_pending_png,
               avatar_pending_at, cover_pending_at
        FROM users
        WHERE avatar_status = 'pending' OR cover_status = 'pending'
        """
    )
    items: list[dict[str, Any]] = []
    for row in rows:
        for kind, status_col, col, at_col, mime in (
            ("avatar", "avatar_status", "avatar_pending_png", "avatar_pending_at", "image/png"),
            ("cover", "cover_status", "cover_pending_png", "cover_pending_at", "image/jpeg"),
        ):
            if (row.get(status_col) or "") != "pending":
                continue
            data = row.get(col)
            if not data:
                continue
            preview = f"data:{mime};base64," + base64.b64encode(bytes(data)).decode("ascii")
            items.append(
                {
                    "user_id": row["id"],
                    "username": row["username"],
                    "uuid": row["uuid"],
                    "kind": kind,
                    "uploaded_at": row.get(at_col),
                    "preview": preview,
                }
            )
    items.sort(key=lambda x: int(x.get("uploaded_at") or 0), reverse=True)
    return {"items": items}


@app.post("/admin/moderation/{user_id}/{kind}/approve")
def admin_moderation_approve(
    user_id: int,
    kind: str,
    _admin: dict[str, Any] = Depends(require_admin),
) -> dict[str, Any]:
    return _moderation_decide(user_id, kind, approve=True)


@app.post("/admin/moderation/{user_id}/{kind}/reject")
def admin_moderation_reject(
    user_id: int,
    kind: str,
    _admin: dict[str, Any] = Depends(require_admin),
) -> dict[str, Any]:
    return _moderation_decide(user_id, kind, approve=False)


def _moderation_decide(user_id: int, kind: str, approve: bool) -> dict[str, Any]:
    if kind == "avatar":
        approved_col, pending_col, status_col, version_col, at_col = (
            "avatar_png", "avatar_pending_png", "avatar_status", "avatar_version", "avatar_pending_at"
        )
    elif kind == "cover":
        approved_col, pending_col, status_col, version_col, at_col = (
            "cover_png", "cover_pending_png", "cover_status", "cover_version", "cover_pending_at"
        )
    else:
        raise HTTPException(status_code=400, detail="Неизвестный тип изображения")
    row = db.query_one(
        f"SELECT id, {pending_col} AS pending, {status_col} AS status FROM users WHERE id = %s",
        (user_id,),
    )
    if not row:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    if row.get("status") != "pending" or not row.get("pending"):
        raise HTTPException(status_code=404, detail="Нет изображения на модерации")
    if approve:
        db.execute(
            f"""
            UPDATE users
            SET {approved_col} = {pending_col}, {pending_col} = NULL,
                {status_col} = 'approved', {version_col} = {version_col} + 1,
                {at_col} = NULL
            WHERE id = %s
            """,
            (user_id,),
        )
    else:
        db.execute(
            f"""
            UPDATE users
            SET {pending_col} = NULL, {status_col} = 'rejected', {at_col} = NULL
            WHERE id = %s
            """,
            (user_id,),
        )
    return {"ok": True, "kind": kind, "approved": approve}


@app.get("/admin/users")
def admin_list_users(_admin: dict[str, Any] = Depends(require_admin)) -> dict[str, Any]:
    rows = db.query_all(
        """
        SELECT id, uuid, username, username_lower, skin_key, skin_model, skin_version,
               cape_key, cape_version, has_plus, plus_until, plus_lifetime, plus_tier,
               plus_ai_used, plus_ai_reset_at, created_at
        FROM users
        ORDER BY created_at DESC
        """
    )
    users = [_public_user(r) for r in rows]
    fr_row = db.query_one("SELECT COUNT(*) AS cnt FROM friendships WHERE status = 'accepted'")
    mod_row = db.query_one(
        """
        SELECT COALESCE(SUM(
            (CASE WHEN avatar_status = 'pending' AND avatar_pending_png IS NOT NULL THEN 1 ELSE 0 END) +
            (CASE WHEN cover_status = 'pending' AND cover_pending_png IS NOT NULL THEN 1 ELSE 0 END)
        ), 0) AS cnt
        FROM users
        """
    )
    return {
        "stats": {
            "total_users": len(users),
            "custom_skins_count": sum(1 for u in users if u["has_custom_skin"]),
            "friendships_count": int(fr_row["cnt"]) if fr_row else 0,
            "pending_moderation": int(mod_row["cnt"]) if mod_row else 0,
            "plus_users_count": sum(1 for u in users if u["has_plus"]),
        },
        "users": users,
    }


@app.post("/admin/users/{user_id}/subscription")
def admin_set_user_subscription(
    user_id: int,
    body: AdminSubscriptionBody,
    _admin: dict[str, Any] = Depends(require_admin),
) -> dict[str, Any]:
    target = db.query_one("SELECT * FROM users WHERE id = %s", (user_id,))
    if target is None:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    if _is_owner_user(target):
        raise HTTPException(status_code=400, detail="У аккаунта владельца всегда полный доступ OWNER")
    tier = body.tier.strip().lower()
    if tier not in ("none", "month", "year", "lifetime"):
        raise HTTPException(status_code=400, detail="Недопустимый тариф подписки")
    now = int(time.time())
    if tier == "none":
        db.execute(
            "UPDATE users SET has_plus = 0, plus_lifetime = 0, plus_tier = '', plus_until = NULL WHERE id = %s",
            (user_id,),
        )
    elif tier == "month":
        days = int(body.days) if body.days else 30
        db.execute(
            "UPDATE users SET has_plus = 1, plus_lifetime = 0, plus_tier = 'month', plus_until = %s WHERE id = %s",
            (now + days * 86400, user_id),
        )
    elif tier == "year":
        days = int(body.days) if body.days else 365
        db.execute(
            "UPDATE users SET has_plus = 1, plus_lifetime = 0, plus_tier = 'year', plus_until = %s WHERE id = %s",
            (now + days * 86400, user_id),
        )
    else:
        db.execute(
            "UPDATE users SET has_plus = 1, plus_lifetime = 1, plus_tier = 'lifetime', plus_until = NULL WHERE id = %s",
            (user_id,),
        )
    if body.reset_ai_quota:
        db.execute(
            "UPDATE users SET plus_ai_used = 0, plus_ai_reset_at = %s WHERE id = %s",
            (now + PLUS_AI_RESET_PERIOD_SEC, user_id),
        )
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (user_id,)) or target
    try:
        from .discord_roles import sync_discord_plus_role_sync
        sync_discord_plus_role_sync(updated.get("discord_user_id"), tier != "none")
    except Exception:
        pass
    return {"ok": True, "user": _public_user(updated)}


@app.delete("/admin/users/{user_id}")
def admin_delete_user(
    user_id: int,
    admin: dict[str, Any] = Depends(require_admin),
) -> dict[str, Any]:
    if int(admin["id"]) == user_id:
        raise HTTPException(status_code=400, detail="Нельзя удалить собственный аккаунт администратора")
    deleted = db.execute("DELETE FROM users WHERE id = %s", (user_id,))
    if not deleted:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    return {"ok": True}


@app.get("/friends")
def list_friends(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    uid = int(user["id"])
    rows = db.query_all(
        """
        SELECT f.id AS friendship_id, f.requester_id, f.target_id, f.status,
               u.id AS other_id, u.uuid AS other_uuid, u.username AS other_username,
               u.username_lower AS other_lower,
               u.skin_key, u.skin_version, u.skin_model, u.avatar_version,
               u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier
        FROM friendships f
        JOIN users u ON u.id = CASE WHEN f.requester_id = %s THEN f.target_id ELSE f.requester_id END
        WHERE f.requester_id = %s OR f.target_id = %s
        ORDER BY u.username_lower ASC
        """,
        (uid, uid, uid),
    )

    friends = []
    incoming = []
    outgoing = []
    for r in rows:
        other_meta = {
            "username_lower": r.get("other_lower"),
            "has_plus": r.get("has_plus"),
            "plus_until": r.get("plus_until"),
            "plus_lifetime": r.get("plus_lifetime"),
            "plus_tier": r.get("plus_tier"),
        }
        item = {
            "id": r["friendship_id"],
            "user_id": r["other_id"],
            "uuid": r["other_uuid"],
            "username": r["other_username"],
            "skin_url": storage.public_url(r.get("skin_key"), int(r.get("skin_version") or 0)),
            "avatar_url": _avatar_url({"uuid": r["other_uuid"], "avatar_version": r.get("avatar_version")}),
            "skin_model": r.get("skin_model") or "classic",
            "is_owner": _is_owner_user(other_meta),
            "has_plus": _has_active_plus(other_meta),
            "plus_lifetime": _is_owner_user(other_meta) or bool(int(r.get("plus_lifetime") or 0)),
            "plus_tier": _effective_plus_tier(other_meta),
        }
        if r["status"] == "accepted":
            item["presence"] = presence_hub.get_state(int(r["other_id"]))
            friends.append(item)
        elif int(r["target_id"]) == uid:
            incoming.append(item)
        else:
            outgoing.append(item)

    return {"friends": friends, "incoming": incoming, "outgoing": outgoing}


@app.post("/friends/request", status_code=201)
def send_friend_request(
    body: FriendRequestBody, user: dict[str, Any] = Depends(current_user)
) -> dict[str, Any]:
    uid = int(user["id"])
    target_name = body.username.strip().lower()
    if not rate_limiter.allow(f"freq:u:{uid}", 20, 300):
        raise HTTPException(status_code=429, detail="Слишком много заявок в друзья")

    target = db.query_one(
        "SELECT id, username, allow_friend_requests FROM users WHERE username_lower = %s",
        (target_name,),
    )
    if not target:
        raise HTTPException(status_code=404, detail="Пользователь с таким ником не найден")
    tid = int(target["id"])
    if tid == uid:
        raise HTTPException(status_code=400, detail="Нельзя добавить самого себя")
    if not bool(target.get("allow_friend_requests", 1)):
        raise HTTPException(status_code=403, detail="Пользователь отключил заявки в друзья")

    existing = db.query_one(
        """
        SELECT * FROM friendships
        WHERE (requester_id = %s AND target_id = %s) OR (requester_id = %s AND target_id = %s)
        """,
        (uid, tid, tid, uid),
    )
    now = int(time.time())
    if existing:
        if existing["status"] == "accepted":
            raise HTTPException(status_code=409, detail="Вы уже друзья")
        if int(existing["target_id"]) == uid:
            db.execute(
                "UPDATE friendships SET status = 'accepted', updated_at = %s WHERE id = %s",
                (now, existing["id"]),
            )
            return {"ok": True, "status": "accepted", "id": existing["id"]}
        raise HTTPException(status_code=409, detail="Заявка уже отправлена")

    db.execute(
        """
        INSERT INTO friendships (requester_id, target_id, status, created_at, updated_at)
        VALUES (%s, %s, 'pending', %s, %s)
        """,
        (uid, tid, now, now),
    )
    created = db.query_one(
        "SELECT id FROM friendships WHERE requester_id = %s AND target_id = %s", (uid, tid)
    )
    return {"ok": True, "status": "pending", "id": created["id"] if created else None}


@app.post("/friends/accept")
def accept_friend(body: FriendActionBody, user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    rid = body.request_id or body.id
    if not rid:
        raise HTTPException(status_code=400, detail="Укажите request_id")
    uid = int(user["id"])
    row = db.query_one(
        "SELECT * FROM friendships WHERE id = %s AND target_id = %s AND status = 'pending'",
        (rid, uid),
    )
    if not row:
        raise HTTPException(status_code=404, detail="Заявка не найдена")
    db.execute(
        "UPDATE friendships SET status = 'accepted', updated_at = %s WHERE id = %s",
        (int(time.time()), rid),
    )
    return {"ok": True, "status": "accepted"}


@app.post("/friends/reject")
def reject_friend(body: FriendActionBody, user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    rid = body.request_id or body.id
    if not rid:
        raise HTTPException(status_code=400, detail="Укажите request_id")
    uid = int(user["id"])
    deleted = db.execute(
        "DELETE FROM friendships WHERE id = %s AND (target_id = %s OR requester_id = %s) AND status = 'pending'",
        (rid, uid, uid),
    )
    if not deleted:
        raise HTTPException(status_code=404, detail="Заявка не найдена")
    return {"ok": True}


@app.delete("/friends/{friend_id}")
def delete_friend(friend_id: int, user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    uid = int(user["id"])
    deleted = db.execute(
        """
        DELETE FROM friendships
        WHERE (id = %s OR requester_id = %s OR target_id = %s)
          AND (requester_id = %s OR target_id = %s)
          AND id = %s
        """,
        (friend_id, friend_id, friend_id, uid, uid, friend_id),
    )
    if not deleted:
        deleted = db.execute(
            """
            DELETE FROM friendships
            WHERE (requester_id = %s AND target_id = %s) OR (requester_id = %s AND target_id = %s)
            """,
            (uid, friend_id, friend_id, uid),
        )
    if not deleted:
        raise HTTPException(status_code=404, detail="Запись дружбы не найдена")
    return {"ok": True}


@app.post("/servers/invites", status_code=201)
def create_server_invite(
    body: ServerInviteBody,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    target = None
    if body.friend_id is not None:
        target = db.query_one("SELECT * FROM users WHERE id = %s", (int(body.friend_id),))
    elif body.username:
        target = db.query_one(
            "SELECT * FROM users WHERE username_lower = %s",
            (body.username.strip().lower(),),
        )
    if not target:
        raise HTTPException(status_code=404, detail="Друг не найден")
    tid = int(target["id"])
    if tid == uid:
        raise HTTPException(status_code=400, detail="Нельзя отправить приглашение себе")
    row = _friendship_row(uid, tid)
    if not row or row.get("status") != "accepted":
        raise HTTPException(status_code=403, detail="Приглашать серверы можно только друзьям")
    ok, clean_host, clean_port, clean_ver, clean_name = validate_public_server(
        body.host, body.port, body.mc_version, body.name
    )
    if not ok or clean_host is None or clean_port is None:
        raise HTTPException(status_code=400, detail="Недопустимый адрес сервера")
    now = int(time.time())
    existing = db.query_one(
        """
        SELECT id FROM server_invites
        WHERE sender_id = %s AND target_id = %s AND host = %s AND port = %s AND created_at > %s
        """,
        (uid, tid, clean_host, clean_port, now - 3600),
    )
    if existing:
        db.execute(
            "UPDATE server_invites SET name = %s, mc_version = %s, created_at = %s WHERE id = %s",
            (clean_name or clean_host, clean_ver or "", now, existing["id"]),
        )
        invite_id = int(existing["id"])
    else:
        db.execute(
            """
            INSERT INTO server_invites
                (sender_id, target_id, host, port, name, mc_version, created_at)
            VALUES (%s, %s, %s, %s, %s, %s, %s)
            """,
            (uid, tid, clean_host, clean_port, clean_name or clean_host, clean_ver or "", now),
        )
        created = db.query_one(
            "SELECT id FROM server_invites WHERE sender_id = %s AND target_id = %s ORDER BY id DESC LIMIT 1",
            (uid, tid),
        )
        invite_id = int(created["id"]) if created else 0
    return {
        "ok": True,
        "id": invite_id,
        "target_username": target["username"],
        "host": clean_host,
        "port": clean_port,
        "name": clean_name or clean_host,
        "mc_version": clean_ver or "",
    }


@app.get("/servers/invites")
def list_server_invites(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    uid = int(user["id"])
    incoming_rows = db.query_all(
        """
        SELECT i.*, u.uuid AS sender_uuid, u.username AS sender_username,
               u.skin_key, u.skin_version, u.username_lower AS sender_lower,
               u.has_plus, u.plus_until, u.plus_lifetime
        FROM server_invites i
        JOIN users u ON u.id = i.sender_id
        WHERE i.target_id = %s
        ORDER BY i.created_at DESC
        LIMIT 50
        """,
        (uid,),
    )
    outgoing_rows = db.query_all(
        """
        SELECT i.*, u.uuid AS target_uuid, u.username AS target_username,
               u.username_lower AS target_lower,
               u.has_plus, u.plus_until, u.plus_lifetime
        FROM server_invites i
        JOIN users u ON u.id = i.target_id
        WHERE i.sender_id = %s
        ORDER BY i.created_at DESC
        LIMIT 50
        """,
        (uid,),
    )

    def incoming(row: dict[str, Any]) -> dict[str, Any]:
        smeta = {
            "username_lower": row.get("sender_lower"),
            "has_plus": row.get("has_plus"),
            "plus_until": row.get("plus_until"),
            "plus_lifetime": row.get("plus_lifetime"),
        }
        return {
            "id": row["id"],
            "sender_id": row["sender_id"],
            "sender_username": row["sender_username"],
            "sender_uuid": row["sender_uuid"],
            "sender_skin_url": storage.public_url(row.get("skin_key"), int(row.get("skin_version") or 0)),
            "sender_is_owner": _is_owner_user(smeta),
            "sender_has_plus": _has_active_plus(smeta),
            "host": row["host"],
            "port": int(row["port"]),
            "name": row["name"],
            "mc_version": row.get("mc_version") or "",
            "created_at": row["created_at"],
        }

    def outgoing(row: dict[str, Any]) -> dict[str, Any]:
        tmeta = {
            "username_lower": row.get("target_lower"),
            "has_plus": row.get("has_plus"),
            "plus_until": row.get("plus_until"),
            "plus_lifetime": row.get("plus_lifetime"),
        }
        return {
            "id": row["id"],
            "target_id": row["target_id"],
            "target_username": row["target_username"],
            "target_uuid": row["target_uuid"],
            "target_is_owner": _is_owner_user(tmeta),
            "target_has_plus": _has_active_plus(tmeta),
            "host": row["host"],
            "port": int(row["port"]),
            "name": row["name"],
            "mc_version": row.get("mc_version") or "",
            "created_at": row["created_at"],
        }

    return {
        "incoming": [incoming(r) for r in incoming_rows],
        "outgoing": [outgoing(r) for r in outgoing_rows],
    }


@app.delete("/servers/invites/{invite_id}")
def delete_server_invite(
    invite_id: int,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    uid = int(user["id"])
    deleted = db.execute(
        "DELETE FROM server_invites WHERE id = %s AND (target_id = %s OR sender_id = %s)",
        (invite_id, uid, uid),
    )
    if not deleted:
        raise HTTPException(status_code=404, detail="Приглашение не найдено")
    return {"ok": True}


@app.post("/presence/update")
async def http_presence_update(
    request: Request,
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    try:
        payload = await request.json()
    except Exception:
        raise HTTPException(status_code=400, detail="Invalid JSON")
    if not isinstance(payload, dict):
        raise HTTPException(status_code=400, detail="Invalid payload")
    st = await presence_hub.update_presence(int(user["id"]), payload)
    return {"ok": True, "presence": st.to_dict()}


@app.websocket("/ws/presence")
async def ws_presence(websocket: WebSocket, token: str = ""):
    payload = decode_access_token(token)
    if not payload:
        await websocket.close(code=4401)
        return
    user_id = int(payload["sub"])
    user_row = db.query_one("SELECT token_version FROM users WHERE id = %s", (user_id,))
    if not user_row or int(payload.get("tv", 0)) != int(user_row.get("token_version") or 0):
        await websocket.close(code=4401)
        return
    sid = payload.get("sid")
    if isinstance(sid, str) and sid:
        now = int(time.time())
        active = db.query_one(
            """
            SELECT 1 AS ok FROM refresh_tokens
            WHERE user_id = %s AND family_id = %s AND revoked_at IS NULL AND expires_at > %s
            LIMIT 1
            """,
            (user_id, sid, now),
        )
        if not active:
            await websocket.close(code=4401)
            return
    await presence_hub.connect(user_id, websocket)
    try:
        while True:
            data = await websocket.receive_json()
            if isinstance(data, dict):
                st = await presence_hub.update_presence(user_id, data)
                await websocket.send_json({"type": "ack", "presence": st.to_dict()})
    except WebSocketDisconnect:
        pass
    except Exception:
        pass
    finally:
        await presence_hub.disconnect(user_id, websocket)




@app.get("/")
def yggdrasil_root(request: Request) -> Any:
    accept = request.headers.get("accept", "").lower()
    user_agent = request.headers.get("user-agent", "").lower()
    # Browsers ask for text/html and identify as Mozilla. authlib-injector
    # fetches the Yggdrasil metadata here with Java's default Accept header,
    # which also contains text/html, so the Accept check alone is not enough.
    # Google crawlers (Googlebot, AdsBot, Mediapartners-Google) may not send
    # a Mozilla UA, so they are matched explicitly and always get the site.
    is_browser = "text/html" in accept and "mozilla/" in user_agent
    is_google_crawler = any(
        bot in user_agent
        for bot in ("googlebot", "adsbot", "mediapartners", "apis-google")
    )
    if is_browser or is_google_crawler:
        return FileResponse(Path(__file__).resolve().parents[2] / "website" / "index.html")
    return yggdrasil.metadata()


@app.get("/sessionserver/session/minecraft/profile/{uuid}")
def yggdrasil_profile(uuid: str, unsigned: bool = False) -> RawResponse:
    prof = yggdrasil.profile(uuid)
    if prof is None:
        return RawResponse(status_code=204, headers={"Cache-Control": "no-store"})
    if unsigned:
        props = [
            {"name": "textures", "value": p["value"]}
            for p in prof.get("properties", [])
        ]
        prof = {"id": prof["id"], "name": prof["name"], "properties": props}
    return RawResponse(
        content=json.dumps(prof, ensure_ascii=False).encode("utf-8"),
        media_type="application/json; charset=utf-8",
        headers={"Cache-Control": "no-store"},
    )


@app.post("/sessionserver/session/minecraft/join")
async def yggdrasil_join(request: Request) -> RawResponse:
    try:
        body = await request.json()
    except Exception:
        body = {}
    if not isinstance(body, dict):
        body = {}
    selected = str(body.get("selectedProfile") or "")
    server_id = str(body.get("serverId") or "")
    access_token = str(body.get("accessToken") or "")
    if not server_id or not yggdrasil.record_join(selected, server_id, access_token):
        return RawResponse(
            content=b'{"error":"ForbiddenOperationException","errorMessage":"Invalid token."}',
            status_code=403,
            media_type="application/json",
        )
    return RawResponse(status_code=204)


@app.get("/sessionserver/session/minecraft/hasJoined")
def yggdrasil_has_joined(username: str = "", serverId: str = "") -> RawResponse:
    prof = yggdrasil.has_joined(username, serverId)
    if prof is None:
        return RawResponse(status_code=204, headers={"Cache-Control": "no-store"})
    return RawResponse(
        content=json.dumps(prof, ensure_ascii=False).encode("utf-8"),
        media_type="application/json; charset=utf-8",
        headers={"Cache-Control": "no-store"},
    )


@app.post("/api/profiles/minecraft")
async def yggdrasil_profiles_by_name(request: Request) -> list[dict[str, str]]:
    try:
        names = await request.json()
    except Exception:
        names = []
    if not isinstance(names, list):
        names = []
    return yggdrasil.lookup_names([str(n) for n in names])


@app.get("/textures/{uuid}/{kind}/{digest}")
def yggdrasil_texture(uuid: str, kind: str, digest: str) -> RawResponse:
    data = yggdrasil.texture_response(uuid, kind, digest)
    if data is None:
        raise HTTPException(status_code=404, detail="Not found")
    return RawResponse(
        content=data,
        media_type="image/png",
        headers={"Cache-Control": "public, max-age=31536000, immutable"},
    )


@app.exception_handler(Exception)
async def unhandled_exception(_req: Request, _exc: Exception):
    return JSONResponse(status_code=500, content={"detail": "Внутренняя ошибка сервера"})


from .showcase import build_showcase_router

app.include_router(
    build_showcase_router(
        current_user_dep=current_user,
        optional_user_dep=optional_user,
        find_user_fn=_find_user,
        is_owner_fn=_is_owner_user,
        has_plus_fn=_has_active_plus,
        effective_tier_fn=_effective_plus_tier,
        avatar_url_fn=_avatar_url,
        skin_url_fn=lambda r: storage.public_url(r.get("skin_key"), int(r.get("skin_version") or 0)),
    )
)

from .coop import build_coop_router

app.include_router(
    build_coop_router(
        current_user_dep=current_user,
        is_owner_fn=_is_owner_user,
        has_plus_fn=_has_active_plus,
        effective_tier_fn=_effective_plus_tier,
        relationship_fn=_relationship,
    )
)

from .activity import build_activity_router

app.include_router(
    build_activity_router(
        current_user_dep=current_user,
        is_owner_fn=_is_owner_user,
        has_plus_fn=_has_active_plus,
        avatar_url_fn=_avatar_url,
        skin_url_fn=lambda r: storage.public_url(r.get("skin_key"), int(r.get("skin_version") or 0)),
        build_achievements_fn=_build_achievements,
        presence_state_fn=presence_hub.get_state,
    )
)

from .social import build_social_router
from .themes import build_themes_router

app.include_router(
    build_social_router(
        current_user_dep=current_user,
        find_user_fn=_find_user,
        is_owner_fn=_is_owner_user,
        has_plus_fn=_has_active_plus,
        relationship_fn=_relationship,
        avatar_url_fn=_avatar_url,
        skin_url_fn=lambda r: storage.public_url(r.get("skin_key"), int(r.get("skin_version") or 0)),
        presence_state_fn=presence_hub.get_state,
    )
)
app.include_router(
    build_themes_router(
        current_user_dep=current_user,
        optional_user_dep=optional_user,
        is_owner_fn=_is_owner_user,
        has_plus_fn=_has_active_plus,
        effective_tier_fn=_effective_plus_tier,
    )
)

from .discord_roles import build_discord_router
from .security_center import build_security_router
from .site_tools import build_site_tools_router

app.include_router(
    build_discord_router(
        current_user_dep=current_user,
        has_plus_fn=_has_active_plus,
    )
)
app.include_router(
    build_security_router(
        current_user_dep=current_user,
        clear_cookie_fn=_clear_refresh_cookie,
        client_ip_fn=_client_ip,
        issue_session_fn=_issue_session,
    )
)
app.include_router(
    build_site_tools_router(
        optional_user_dep=optional_user,
        require_admin_dep=require_admin,
        presence_hub_ref=presence_hub,
        client_ip_fn=_client_ip,
    )
)

app.mount(
    "/",
    StaticFiles(directory=Path(__file__).resolve().parents[2] / "website", html=True),
    name="website",
)
