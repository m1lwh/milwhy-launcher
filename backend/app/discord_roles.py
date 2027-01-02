# -*- coding: utf-8 -*-
"""Привязка Discord к аккаунту Milwhy и автовыдача роли PLUS через Milwhy Bot."""
from __future__ import annotations

import base64
import hashlib
import hmac
import logging
import secrets
import time
from typing import Any, Callable
from urllib.parse import urlencode

import httpx
import jwt
from fastapi import APIRouter, Depends, Header, HTTPException, Query, Request, Response
from fastapi.responses import RedirectResponse
from pydantic import BaseModel, Field

from .config import settings
from .db import db
from .security import rate_limiter

logger = logging.getLogger("milwhy.discord")

DISCORD_API_BASE = "https://discord.com/api/v10"
DISCORD_OAUTH_AUTHORIZE = "https://discord.com/oauth2/authorize"
DISCORD_OAUTH_TOKEN = "https://discord.com/api/oauth2/token"
CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
CODE_TTL_SEC = 15 * 60
OAUTH_COOKIE = "milwhy_discord_oauth"
OAUTH_COOKIE_PATH = "/discord/link"
OAUTH_TTL_SEC = 600


def _plus_role_id() -> str:
    return settings.discord_plus_role_id or "1588845375677268048"


def _make_link_code() -> str:
    return "".join(secrets.choice(CODE_ALPHABET) for _ in range(8))


def _make_pkce_pair() -> tuple[str, str]:
    verifier = secrets.token_urlsafe(64)
    challenge = (
        base64.urlsafe_b64encode(hashlib.sha256(verifier.encode("ascii")).digest())
        .rstrip(b"=")
        .decode("ascii")
    )
    return verifier, challenge


def _make_oauth_state(user_id: int, nonce: str) -> str:
    now = int(time.time())
    return jwt.encode(
        {
            "typ": "discord_state",
            "uid": int(user_id),
            "nonce": nonce,
            "iat": now,
            "exp": now + OAUTH_TTL_SEC,
        },
        settings.jwt_secret,
        algorithm=settings.jwt_algo,
    )


def _decode_oauth_state(token: str) -> tuple[int, str] | None:
    try:
        payload = jwt.decode(
            token,
            settings.jwt_secret,
            algorithms=[settings.jwt_algo],
            options={"require": ["typ", "uid", "nonce", "exp"]},
        )
        if payload.get("typ") != "discord_state":
            return None
        nonce = payload.get("nonce")
        if not isinstance(nonce, str) or not nonce:
            return None
        return int(payload["uid"]), nonce
    except (jwt.PyJWTError, ValueError, TypeError):
        return None


def _discord_oauth_redirect(url: str) -> RedirectResponse:
    response = RedirectResponse(url=url, status_code=302)
    response.delete_cookie(
        key=OAUTH_COOKIE,
        path=OAUTH_COOKIE_PATH,
        httponly=True,
        secure=settings.cookie_secure,
        samesite=settings.cookie_samesite,
    )
    return response


def sync_discord_plus_role_sync(discord_user_id: str | None, has_plus: bool) -> dict[str, Any]:
    """Синхронно выдаёт или снимает роль PLUS в Discord через REST API бота."""
    duid = (discord_user_id or "").strip()
    role_id = _plus_role_id()
    guild_id = settings.discord_guild_id
    bot_token = settings.discord_bot_token
    if not duid:
        return {"ok": False, "reason": "not_linked", "role_id": role_id}
    if not bot_token or not guild_id:
        logger.info("Discord role sync skipped (bot_token or guild_id missing) for user %s", duid)
        return {"ok": False, "reason": "bot_not_configured", "role_id": role_id}
    url = f"{DISCORD_API_BASE}/guilds/{guild_id}/members/{duid}/roles/{role_id}"
    headers = {
        "Authorization": f"Bot {bot_token}",
        "User-Agent": "MilwhyBot (https://milwhy.lol, 1.0)",
    }
    try:
        with httpx.Client(timeout=8.0) as client:
            resp = client.put(url, headers=headers) if has_plus else client.delete(url, headers=headers)
        if resp.status_code in (200, 204):
            return {"ok": True, "action": "added" if has_plus else "removed", "role_id": role_id}
        if resp.status_code == 404:
            return {"ok": False, "reason": "member_not_in_guild", "role_id": role_id}
        logger.warning("Discord role sync HTTP %s: %s", resp.status_code, resp.text[:200])
        return {"ok": False, "reason": f"http_{resp.status_code}", "role_id": role_id}
    except Exception as exc:
        logger.warning("Discord role sync error: %s", exc)
        return {"ok": False, "reason": "network_error", "role_id": role_id}


def _check_bot_secret(secret_header: str | None) -> None:
    expected = settings.discord_bot_secret
    if not expected:
        raise HTTPException(status_code=503, detail="DISCORD_BOT_SECRET не настроен на сервере")
    if not secret_header or not hmac.compare_digest(secret_header.strip(), expected):
        raise HTTPException(status_code=403, detail="Неверный секрет бота")


class BotVerifyBody(BaseModel):
    code: str = Field(min_length=4, max_length=24)
    discord_user_id: str = Field(min_length=5, max_length=32)
    discord_username: str = Field(default="", max_length=80)


class BotCheckUserBody(BaseModel):
    discord_user_id: str = Field(min_length=5, max_length=32)


def build_discord_router(
    current_user_dep: Callable[..., dict[str, Any]],
    has_plus_fn: Callable[[dict[str, Any]], bool],
) -> APIRouter:
    router = APIRouter(tags=["discord"])

    @router.get("/discord/status")
    def discord_status(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        duid = (user.get("discord_user_id") or "").strip()
        return {
            "linked": bool(duid),
            "discord_user_id": duid or None,
            "discord_username": (user.get("discord_username") or "").strip(),
            "linked_at": user.get("discord_linked_at"),
            "plus_role_id": _plus_role_id(),
            "has_plus": bool(has_plus_fn(user)),
            "oauth_configured": bool(settings.discord_client_id),
            "bot_configured": bool(settings.discord_bot_token and settings.discord_guild_id),
            "bot_invite_url": settings.discord_bot_invite_url or "https://discord.gg/JNFGarY2VF",
        }

    @router.get("/discord/link/start")
    def discord_link_start(
        response: Response,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        if not settings.discord_client_id:
            raise HTTPException(
                status_code=503,
                detail="Discord OAuth пока не настроен. Используйте привязку по коду через Milwhy Bot.",
            )
        verifier, challenge = _make_pkce_pair()
        nonce = secrets.token_urlsafe(18)
        state = _make_oauth_state(int(user["id"]), nonce)
        response.set_cookie(
            key=OAUTH_COOKIE,
            value=f"{nonce}.{verifier}",
            httponly=True,
            secure=settings.cookie_secure,
            samesite=settings.cookie_samesite,
            max_age=OAUTH_TTL_SEC,
            path=OAUTH_COOKIE_PATH,
        )
        params = urlencode(
            {
                "client_id": settings.discord_client_id,
                "redirect_uri": settings.discord_redirect_uri,
                "response_type": "code",
                "scope": "identify",
                "state": state,
                "prompt": "consent",
                "code_challenge": challenge,
                "code_challenge_method": "S256",
            }
        )
        return {"url": f"{DISCORD_OAUTH_AUTHORIZE}?{params}"}

    @router.get("/discord/link/callback")
    async def discord_link_callback(
        request: Request,
        code: str = Query(default=""),
        state: str = Query(default=""),
        error: str = Query(default=""),
    ) -> RedirectResponse:
        base = settings.public_base_url or "https://milwhy.lol"
        if error or not code or not state:
            return _discord_oauth_redirect(f"{base}/plus.html?discord=cancelled")
        decoded = _decode_oauth_state(state)
        if decoded is None:
            return _discord_oauth_redirect(f"{base}/plus.html?discord=invalid_state")
        uid, nonce = decoded
        if not settings.discord_client_id:
            return _discord_oauth_redirect(f"{base}/plus.html?discord=not_configured")
        cookie_value = request.cookies.get(OAUTH_COOKIE) or ""
        cookie_nonce, sep, verifier = cookie_value.partition(".")
        if not sep or not verifier or not hmac.compare_digest(cookie_nonce, nonce):
            return _discord_oauth_redirect(f"{base}/plus.html?discord=invalid_state")

        form = {
            "client_id": settings.discord_client_id,
            "grant_type": "authorization_code",
            "code": code,
            "redirect_uri": settings.discord_redirect_uri,
            "code_verifier": verifier,
        }
        if settings.discord_client_secret:
            form["client_secret"] = settings.discord_client_secret
        try:
            async with httpx.AsyncClient(timeout=10.0) as client:
                tok_resp = await client.post(
                    DISCORD_OAUTH_TOKEN,
                    data=form,
                    headers={"Content-Type": "application/x-www-form-urlencoded"},
                )
                if tok_resp.status_code != 200:
                    return _discord_oauth_redirect(f"{base}/plus.html?discord=token_error")
                access_tok = tok_resp.json().get("access_token")
                if not access_tok:
                    return _discord_oauth_redirect(f"{base}/plus.html?discord=token_error")
                me_resp = await client.get(
                    f"{DISCORD_API_BASE}/users/@me",
                    headers={"Authorization": f"Bearer {access_tok}"},
                )
                if me_resp.status_code != 200:
                    return _discord_oauth_redirect(f"{base}/plus.html?discord=profile_error")
                du = me_resp.json()
        except Exception:
            return _discord_oauth_redirect(f"{base}/plus.html?discord=network_error")

        duid = str(du.get("id") or "").strip()
        dname = str(du.get("global_name") or du.get("username") or "").strip()[:80]
        if not duid.isdigit():
            return _discord_oauth_redirect(f"{base}/plus.html?discord=profile_error")

        other = db.query_one(
            "SELECT id FROM users WHERE discord_user_id = %s AND id != %s", (duid, uid)
        )
        if other:
            return _discord_oauth_redirect(f"{base}/plus.html?discord=already_used")

        now = int(time.time())
        db.execute(
            "UPDATE users SET discord_user_id = %s, discord_username = %s, discord_linked_at = %s WHERE id = %s",
            (duid, dname, now, uid),
        )
        user_row = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
        if user_row and has_plus_fn(user_row):
            sync_discord_plus_role_sync(duid, True)
        return _discord_oauth_redirect(f"{base}/plus.html?discord=linked")

    @router.post("/discord/link/code")
    def discord_generate_link_code(
        request: Request,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        if not rate_limiter.allow(f"dcode:{uid}", 8, 300):
            raise HTTPException(status_code=429, detail="Слишком много запросов кода. Подождите пару минут.")
        now = int(time.time())
        db.execute("DELETE FROM discord_link_codes WHERE user_id = %s OR expires_at < %s", (uid, now))
        code = _make_link_code()
        expires_at = now + CODE_TTL_SEC
        db.execute(
            "INSERT INTO discord_link_codes (code, user_id, expires_at, created_at) VALUES (%s, %s, %s, %s)",
            (code, uid, expires_at, now),
        )
        return {
            "code": code,
            "command": f"/link {code}",
            "expires_at": expires_at,
            "plus_role_id": _plus_role_id(),
        }

    @router.post("/discord/bot/verify")
    def discord_bot_verify(
        body: BotVerifyBody,
        x_bot_secret: str | None = Header(default=None, alias="X-Bot-Secret"),
    ) -> dict[str, Any]:
        _check_bot_secret(x_bot_secret)
        duid = body.discord_user_id.strip()
        if not duid.isdigit():
            raise HTTPException(status_code=400, detail="Некорректный discord_user_id")
        code = body.code.strip().upper().replace(" ", "")
        now = int(time.time())
        row = db.query_one("SELECT * FROM discord_link_codes WHERE code = %s", (code,))
        if not row or int(row["expires_at"]) < now:
            raise HTTPException(status_code=404, detail="Код не найден или истёк")
        uid = int(row["user_id"])
        other = db.query_one(
            "SELECT id FROM users WHERE discord_user_id = %s AND id != %s", (duid, uid)
        )
        if other:
            raise HTTPException(status_code=409, detail="Этот Discord уже привязан к другому аккаунту Milwhy")
        dname = body.discord_username.strip()[:80]
        db.execute(
            "UPDATE users SET discord_user_id = %s, discord_username = %s, discord_linked_at = %s WHERE id = %s",
            (duid, dname, now, uid),
        )
        db.execute("DELETE FROM discord_link_codes WHERE user_id = %s", (uid,))
        user_row = db.query_one("SELECT * FROM users WHERE id = %s", (uid,))
        has_plus = bool(user_row and has_plus_fn(user_row))
        role_sync = sync_discord_plus_role_sync(duid, True) if has_plus else {"ok": False, "reason": "no_plus"}
        return {
            "ok": True,
            "username": user_row["username"] if user_row else "",
            "has_plus": has_plus,
            "plus_role_id": _plus_role_id(),
            "role_sync": role_sync,
        }

    @router.post("/discord/bot/check-user")
    def discord_bot_check_user(
        body: BotCheckUserBody,
        x_bot_secret: str | None = Header(default=None, alias="X-Bot-Secret"),
    ) -> dict[str, Any]:
        _check_bot_secret(x_bot_secret)
        duid = body.discord_user_id.strip()
        user_row = db.query_one("SELECT * FROM users WHERE discord_user_id = %s", (duid,))
        if not user_row:
            return {"linked": False, "has_plus": False, "plus_role_id": _plus_role_id()}
        return {
            "linked": True,
            "username": user_row["username"],
            "has_plus": bool(has_plus_fn(user_row)),
            "plus_role_id": _plus_role_id(),
        }

    @router.post("/discord/sync-role")
    def discord_sync_my_role(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        duid = (user.get("discord_user_id") or "").strip()
        if not duid:
            raise HTTPException(status_code=400, detail="Сначала привяжите аккаунт Discord")
        res = sync_discord_plus_role_sync(duid, bool(has_plus_fn(user)))
        return {"has_plus": bool(has_plus_fn(user)), "sync": res}

    @router.delete("/discord/link")
    def discord_unlink(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        duid = (user.get("discord_user_id") or "").strip()
        if duid and has_plus_fn(user):
            sync_discord_plus_role_sync(duid, False)
        db.execute(
            "UPDATE users SET discord_user_id = NULL, discord_username = '', discord_linked_at = NULL WHERE id = %s",
            (int(user["id"]),),
        )
        return {"ok": True}

    return router
