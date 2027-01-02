import re
import secrets
import time
from typing import Any, Callable

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from .db import db
from .security import rate_limiter, validate_public_server

ROOM_CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
ROOM_TTL_SEC = 12 * 3600

COOP_LIMITS: dict[str, int] = {
    "free": 1,
    "month": 2,
    "year": 5,
    "lifetime": 15,
}


class CoopCreateBody(BaseModel):
    build_name: str = Field(default="", max_length=80)
    mc_version: str = Field(default="", max_length=40)
    loader: str = Field(default="", max_length=24)
    address: str = Field(default="", max_length=255)
    friends_only: bool = True


class CoopUpdateBody(BaseModel):
    address: str | None = Field(default=None, max_length=255)
    build_name: str | None = Field(default=None, max_length=80)
    friends_only: bool | None = None


def _norm_code(code: str) -> str:
    return (code or "").strip().upper()


def _parse_addr(raw: str) -> tuple[str, int]:
    text = (raw or "").strip()
    if not text:
        return "", 25565
    if text.lower().startswith("https://"):
        text = text[8:]
    elif text.lower().startswith("http://"):
        text = text[7:]
    text = text.split("/", 1)[0].strip()
    if ":" in text:
        host, port_s = text.rsplit(":", 1)
        try:
            port = int(port_s)
        except ValueError:
            raise HTTPException(status_code=400, detail="Некорректный порт в адресе")
    else:
        host, port = text, 25565
    ok, clean_host, clean_port, _, _ = validate_public_server(host, port, None, None)
    if not ok or not clean_host or not clean_port:
        raise HTTPException(status_code=400, detail="Укажите публичный адрес (например, xxx.e4mc.link), локальные IP запрещены")
    return clean_host, clean_port


def _new_code() -> str:
    for _ in range(12):
        candidate = "".join(secrets.choice(ROOM_CODE_ALPHABET) for _ in range(6))
        if not db.query_one("SELECT id FROM coop_rooms WHERE code = %s", (candidate,)):
            return candidate
    raise HTTPException(status_code=503, detail="Не удалось создать код комнаты")


def _cleanup_expired() -> None:
    now = int(time.time())
    db.execute("DELETE FROM coop_rooms WHERE expires_at <= %s", (now,))


def build_coop_router(
    current_user_dep: Callable[..., dict[str, Any]],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    effective_tier_fn: Callable[[dict[str, Any]], str],
    relationship_fn: Callable[[int, int], str],
) -> APIRouter:
    router = APIRouter(tags=["coop"])

    def _quota(user: dict[str, Any]) -> dict[str, Any]:
        if is_owner_fn(user):
            tier = "lifetime"
        elif has_plus_fn(user):
            eff = effective_tier_fn(user)
            tier = eff if eff in ("month", "year", "lifetime") else "month"
        else:
            tier = "free"
        limit = COOP_LIMITS.get(tier, 1)
        row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM coop_rooms WHERE owner_id = %s AND expires_at > %s",
            (int(user["id"]), int(time.time())),
        )
        used = int((row or {}).get("cnt") or 0)
        return {
            "tier": tier,
            "limit": limit,
            "used": used,
            "can_create": used < limit,
        }

    def _serialize_room(r: dict[str, Any], viewer_id: int) -> dict[str, Any]:
        ometa = {
            "username_lower": r.get("owner_lower") or str(r.get("owner_name") or "").lower(),
            "has_plus": r.get("owner_has_plus"),
            "plus_until": r.get("owner_plus_until"),
            "plus_lifetime": r.get("owner_plus_lifetime"),
            "plus_tier": r.get("owner_plus_tier"),
        }
        addr = str(r.get("address") or "").strip()
        return {
            "code": r["code"],
            "owner_id": int(r["owner_id"]),
            "owner_name": r.get("owner_name") or "",
            "owner_has_plus": has_plus_fn(ometa),
            "owner_is_owner": is_owner_fn(ometa),
            "build_name": r.get("build_name") or "",
            "mc_version": r.get("mc_version") or "",
            "loader": r.get("loader") or "",
            "address": addr,
            "ready": bool(addr),
            "friends_only": bool(int(r.get("friends_only") or 0)),
            "is_mine": int(r["owner_id"]) == viewer_id,
            "created_at": int(r.get("created_at") or 0),
            "expires_at": int(r.get("expires_at") or 0),
        }

    @router.get("/coop/rooms")
    def list_coop_rooms(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        _cleanup_expired()
        uid = int(user["id"])
        now = int(time.time())
        my_rows = db.query_all(
            """
            SELECT c.*, u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM coop_rooms c
            JOIN users u ON u.id = c.owner_id
            WHERE c.owner_id = %s AND c.expires_at > %s
            ORDER BY c.created_at DESC
            """,
            (uid, now),
        )
        friend_rows = db.query_all(
            """
            SELECT c.*, u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM coop_rooms c
            JOIN users u ON u.id = c.owner_id
            WHERE c.owner_id != %s AND c.expires_at > %s AND c.address != ''
              AND c.owner_id IN (
                  SELECT CASE WHEN requester_id = %s THEN target_id ELSE requester_id END
                  FROM friendships
                  WHERE status = 'accepted' AND (requester_id = %s OR target_id = %s)
              )
            ORDER BY c.created_at DESC
            LIMIT 40
            """,
            (uid, now, uid, uid, uid),
        )
        return {
            "quota": _quota(user),
            "my_rooms": [_serialize_room(r, uid) for r in my_rows],
            "friend_rooms": [_serialize_room(r, uid) for r in friend_rows],
        }

    @router.post("/coop/rooms", status_code=201)
    def create_coop_room(
        body: CoopCreateBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        _cleanup_expired()
        uid = int(user["id"])
        if not rate_limiter.allow(f"coop_create:u:{uid}", 15, 300):
            raise HTTPException(status_code=429, detail="Слишком часто, подождите немного")
        q = _quota(user)
        if not q["can_create"]:
            tier_msg = {
                "free": "Бесплатный аккаунт Milwhy: максимум 1 кооп-сервер одновременно. PLUS: 2 (мес.), 5 (год), 15 (навсегда).",
                "month": "PLUS 1 месяц: максимум 2 кооп-сервера одновременно. Перейдите на год (5) или навсегда (15).",
                "year": "PLUS 1 год: максимум 5 кооп-серверов одновременно. Перейдите на Навсегда (15).",
            }.get(q["tier"], f"Достигнут лимит активных комнат ({q['limit']}).")
            raise HTTPException(status_code=403, detail=tier_msg)

        clean_addr = ""
        if body.address.strip():
            host, port = _parse_addr(body.address)
            clean_addr = f"{host}:{port}" if port != 25565 else host

        code = _new_code()
        now = int(time.time())
        expires_at = now + ROOM_TTL_SEC
        db.execute(
            """
            INSERT INTO coop_rooms (
                code, owner_id, owner_name, build_name, mc_version, loader,
                address, friends_only, created_at, expires_at
            ) VALUES (%s, %s, %s, %s, %s, %s, %s, %s, %s, %s)
            """,
            (
                code,
                uid,
                user["username"],
                body.build_name.strip()[:80],
                body.mc_version.strip()[:40],
                body.loader.strip()[:24],
                clean_addr,
                1 if body.friends_only else 0,
                now,
                expires_at,
            ),
        )
        row = db.query_one(
            """
            SELECT c.*, u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM coop_rooms c JOIN users u ON u.id = c.owner_id
            WHERE c.code = %s
            """,
            (code,),
        )
        assert row is not None
        return {"room": _serialize_room(row, uid), "quota": _quota(user)}

    @router.patch("/coop/rooms/{code}")
    def update_coop_room(
        code: str,
        body: CoopUpdateBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        _cleanup_expired()
        norm = _norm_code(code)
        if not re.fullmatch(r"[A-Z0-9]{4,12}", norm):
            raise HTTPException(status_code=404, detail="Комната не найдена")
        row = db.query_one("SELECT * FROM coop_rooms WHERE code = %s", (norm,))
        if not row:
            raise HTTPException(status_code=404, detail="Комната не найдена")
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Только создатель может менять эту комнату")
        addr = row.get("address") or ""
        if body.address is not None:
            if body.address.strip():
                host, port = _parse_addr(body.address)
                addr = f"{host}:{port}" if port != 25565 else host
            else:
                addr = ""
        bname = body.build_name.strip()[:80] if body.build_name is not None else (row.get("build_name") or "")
        fo = (1 if body.friends_only else 0) if body.friends_only is not None else int(row.get("friends_only") or 0)
        db.execute(
            "UPDATE coop_rooms SET address = %s, build_name = %s, friends_only = %s, expires_at = %s WHERE id = %s",
            (addr, bname, fo, int(time.time()) + ROOM_TTL_SEC, int(row["id"])),
        )
        updated = db.query_one(
            """
            SELECT c.*, u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM coop_rooms c JOIN users u ON u.id = c.owner_id
            WHERE c.id = %s
            """,
            (int(row["id"]),),
        )
        assert updated is not None
        return {"room": _serialize_room(updated, uid)}

    @router.delete("/coop/rooms/{code}")
    def close_coop_room(
        code: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        norm = _norm_code(code)
        row = db.query_one("SELECT id, owner_id FROM coop_rooms WHERE code = %s", (norm,))
        if not row:
            raise HTTPException(status_code=404, detail="Комната не найдена")
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Только создатель может закрыть эту комнату")
        db.execute("DELETE FROM coop_rooms WHERE id = %s", (int(row["id"]),))
        return {"ok": True, "quota": _quota(user)}

    @router.post("/coop/rooms/{code}/join")
    def join_coop_room(
        code: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        _cleanup_expired()
        norm = _norm_code(code)
        if not re.fullmatch(r"[A-Z0-9]{4,12}", norm):
            raise HTTPException(status_code=404, detail="Код комнаты не найден")
        row = db.query_one("SELECT * FROM coop_rooms WHERE code = %s", (norm,))
        if not row:
            raise HTTPException(status_code=404, detail="Комната не найдена или уже закрыта")
        uid = int(user["id"])
        oid = int(row["owner_id"])
        if bool(int(row.get("friends_only") or 0)) and uid != oid and not is_owner_fn(user):
            if relationship_fn(uid, oid) != "friends":
                raise HTTPException(
                    status_code=403,
                    detail="Эта комната доступна только друзьям создателя",
                )
        raw_addr = str(row.get("address") or "").strip()
        if not raw_addr:
            raise HTTPException(
                status_code=409,
                detail="Хост ещё не открыл мир для сети (Open to LAN). Подождите пару секунд.",
            )
        host, port = _parse_addr(raw_addr)
        return {
            "code": row["code"],
            "owner_name": row.get("owner_name") or "",
            "build_name": row.get("build_name") or "",
            "mc_version": row.get("mc_version") or "",
            "loader": row.get("loader") or "",
            "host": host,
            "port": port,
        }

    return router
