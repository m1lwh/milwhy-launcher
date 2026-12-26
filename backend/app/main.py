import time
from contextlib import asynccontextmanager
from typing import Any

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
from pydantic import BaseModel

from .config import settings
from .db import db
from .payments import create_yookassa_payment, fetch_yookassa_payment, payments_configured
from .security import (
    create_access_token,
    decode_access_token,
    generate_refresh_token,
    hash_password,
    hash_refresh_token,
    make_user_uuid,
    rate_limiter,
    validate_password,
    validate_username,
    verify_password,
)
from .skins import validate_and_sanitize_texture
from .steve import build_steve_png
from .storage import storage
from .ws import presence_hub

REFRESH_COOKIE = "milwhy_refresh"


@asynccontextmanager
async def lifespan(_app: FastAPI):
    db.init_schema()
    db.cleanup_expired_tokens()
    yield


app = FastAPI(title="Milwhy Launcher API", version="1.0.0", lifespan=lifespan)

app.add_middleware(
    CORSMiddleware,
    allow_origins=settings.cors_origins,
    allow_credentials=True,
    allow_methods=["GET", "POST", "DELETE", "OPTIONS"],
    allow_headers=["Authorization", "Content-Type"],
)


@app.middleware("http")
async def security_headers(request: Request, call_next):
    resp = await call_next(request)
    resp.headers["X-Content-Type-Options"] = "nosniff"
    resp.headers["X-Frame-Options"] = "DENY"
    resp.headers["Referrer-Policy"] = "strict-origin-when-cross-origin"
    resp.headers["Content-Security-Policy"] = "default-src 'none'; frame-ancestors 'none'"
    return resp


class AuthBody(BaseModel):
    username: str
    password: str


class RefreshBody(BaseModel):
    refresh_token: str | None = None


class FriendRequestBody(BaseModel):
    username: str


class FriendActionBody(BaseModel):
    request_id: int | None = None
    id: int | None = None


class AdminAdFreeBody(BaseModel):
    ad_free: bool


def _client_ip(request: Request) -> str:
    fwd = request.headers.get("x-forwarded-for")
    if fwd:
        return fwd.split(",")[0].strip()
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


def _public_user(row: dict[str, Any]) -> dict[str, Any]:
    skin_url = storage.public_url(row.get("skin_key"), int(row.get("skin_version") or 0))
    return {
        "id": row["id"],
        "uuid": row["uuid"],
        "username": row["username"],
        "skin_url": skin_url or _default_steve_url(),
        "has_custom_skin": skin_url is not None,
        "skin_model": row.get("skin_model") or "classic",
        "cape_url": storage.public_url(row.get("cape_key"), int(row.get("cape_version") or 0)),
        "ad_free": bool(row.get("ad_free") or 0),
        "is_admin": _is_admin_user(row),
        "created_at": row["created_at"],
    }


def _issue_session(response: Response, user: dict[str, Any], family_id: str | None = None) -> dict[str, Any]:
    import uuid as _uuid

    now = int(time.time())
    fam = family_id or _uuid.uuid4().hex
    raw_refresh = generate_refresh_token()
    token_hash = hash_refresh_token(raw_refresh)
    expires_at = now + settings.refresh_token_ttl_days * 86400
    db.execute(
        """
        INSERT INTO refresh_tokens (user_id, family_id, token_hash, expires_at, created_at)
        VALUES (%s, %s, %s, %s, %s)
        """,
        (user["id"], fam, token_hash, expires_at, now),
    )
    access = create_access_token(int(user["id"]), user["uuid"], user["username"])
    _set_refresh_cookie(response, raw_refresh)
    return {
        "access_token": access,
        "refresh_token": raw_refresh,
        "token_type": "bearer",
        "expires_in": settings.access_token_ttl_sec,
        "user": _public_user(user),
    }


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
    return row


def require_admin(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    if not _is_admin_user(user):
        raise HTTPException(status_code=403, detail="Доступ только для администратора")
    return user


@app.get("/health")
def health() -> dict[str, Any]:
    db_ok = db.ping()
    return {
        "status": "ok" if db_ok else "degraded",
        "db": "connected" if db_ok else "error",
        "storage": storage.backend_name,
        "timestamp": int(time.time()),
    }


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
    return _issue_session(response, user)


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
    if not user or not verify_password(body.password, user["password_hash"]):
        raise HTTPException(status_code=401, detail="Неверный логин или пароль")

    return _issue_session(response, user)


@app.post("/auth/refresh")
def refresh_token(
    request: Request,
    response: Response,
    body: RefreshBody | None = None,
) -> dict[str, Any]:
    ip = _client_ip(request)
    if not rate_limiter.allow(f"refresh:ip:{ip}", 30, 300):
        raise HTTPException(status_code=429, detail="Слишком много запросов обновления токена")

    raw = (body.refresh_token if body else None) or request.cookies.get(REFRESH_COOKIE)
    if not raw:
        raise HTTPException(status_code=401, detail="Отсутствует refresh_token")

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

    return _issue_session(response, user, family_id=row["family_id"])


@app.post("/auth/logout")
def logout(
    request: Request,
    response: Response,
    body: RefreshBody | None = None,
) -> dict[str, Any]:
    raw = (body.refresh_token if body else None) or request.cookies.get(REFRESH_COOKIE)
    if raw:
        now = int(time.time())
        db.execute(
            "UPDATE refresh_tokens SET revoked_at = %s WHERE token_hash = %s",
            (now, hash_refresh_token(raw)),
        )
    _clear_refresh_cookie(response)
    return {"ok": True}


@app.get("/me")
def get_me(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    return _public_user(user)


@app.post("/me/skin")
async def upload_skin(
    file: UploadFile = File(...),
    model: str = Form("classic"),
    kind: str = Form("skin"),
    user: dict[str, Any] = Depends(current_user),
) -> dict[str, Any]:
    clean_kind = kind.strip().lower()
    if clean_kind not in ("skin", "cape"):
        raise HTTPException(status_code=400, detail="Недопустимый тип текстуры")
    clean_model = model.strip().lower()
    if clean_model not in ("classic", "slim"):
        clean_model = "classic"

    raw = await file.read(130 * 1024)
    try:
        sanitized = validate_and_sanitize_texture(raw, kind=clean_kind)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc))

    now = int(time.time())
    key = f"{clean_kind}s/{user['uuid']}.png"
    if storage.use_s3:
        storage.put_png(key, sanitized)
        if clean_kind == "cape":
            db.execute(
                "UPDATE users SET cape_key = %s, cape_version = %s, cape_png = NULL WHERE id = %s",
                (key, now, user["id"]),
            )
        else:
            db.execute(
                "UPDATE users SET skin_key = %s, skin_model = %s, skin_version = %s, skin_png = NULL WHERE id = %s",
                (key, clean_model, now, user["id"]),
            )
    else:
        if clean_kind == "cape":
            db.execute(
                "UPDATE users SET cape_key = %s, cape_version = %s, cape_png = %s WHERE id = %s",
                (key, now, sanitized, user["id"]),
            )
        else:
            db.execute(
                "UPDATE users SET skin_key = %s, skin_model = %s, skin_version = %s, skin_png = %s WHERE id = %s",
                (key, clean_model, now, sanitized, user["id"]),
            )

    updated = db.query_one("SELECT * FROM users WHERE id = %s", (user["id"],))
    assert updated is not None
    return _public_user(updated)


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


@app.get("/admin/users")
def admin_list_users(_admin: dict[str, Any] = Depends(require_admin)) -> dict[str, Any]:
    rows = db.query_all(
        """
        SELECT id, uuid, username, username_lower, skin_key, skin_model, skin_version,
               cape_key, cape_version, ad_free, created_at
        FROM users
        ORDER BY created_at DESC
        """
    )
    users = [_public_user(r) for r in rows]
    fr_row = db.query_one("SELECT COUNT(*) AS cnt FROM friendships WHERE status = 'accepted'")
    pay_row = db.query_one("SELECT COUNT(*) AS cnt FROM payments WHERE status = 'succeeded'")
    return {
        "stats": {
            "total_users": len(users),
            "ad_free_count": sum(1 for u in users if u["ad_free"]),
            "custom_skins_count": sum(1 for u in users if u["has_custom_skin"]),
            "friendships_count": int(fr_row["cnt"]) if fr_row else 0,
            "payments_succeeded": int(pay_row["cnt"]) if pay_row else 0,
        },
        "users": users,
    }


@app.post("/admin/users/{user_id}/ad-free")
def admin_set_ad_free(
    user_id: int,
    body: AdminAdFreeBody,
    _admin: dict[str, Any] = Depends(require_admin),
) -> dict[str, Any]:
    target = db.query_one("SELECT * FROM users WHERE id = %s", (user_id,))
    if not target:
        raise HTTPException(status_code=404, detail="Пользователь не найден")
    now = int(time.time()) if body.ad_free else None
    db.execute(
        "UPDATE users SET ad_free = %s, ad_free_at = %s WHERE id = %s",
        (1 if body.ad_free else 0, now, user_id),
    )
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (user_id,))
    assert updated is not None
    return _public_user(updated)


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


@app.get("/billing/status")
def billing_status(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    last_p = db.query_one(
        """
        SELECT provider_payment_id, amount_rub, status, confirmation_url, created_at
        FROM payments
        WHERE user_id = %s
        ORDER BY created_at DESC
        LIMIT 1
        """,
        (user["id"],),
    )
    return {
        "ad_free": bool(user.get("ad_free") or 0),
        "price_rub": settings.adfree_price_rub,
        "payment_configured": payments_configured(),
        "provider": "yookassa",
        "last_payment": last_p,
    }


@app.post("/billing/create")
def billing_create(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    if bool(user.get("ad_free") or 0):
        raise HTTPException(status_code=400, detail="Реклама уже отключена навсегда для этого аккаунта")
    try:
        data = create_yookassa_payment(int(user["id"]), str(user["username"]))
    except RuntimeError as exc:
        raise HTTPException(status_code=503, detail=str(exc))

    pid = str(data.get("id") or "")
    status = str(data.get("status") or "pending")
    conf_url = (data.get("confirmation") or {}).get("confirmation_url")
    now = int(time.time())
    db.execute(
        """
        INSERT INTO payments (user_id, provider, provider_payment_id, amount_rub, status, confirmation_url, created_at, updated_at)
        VALUES (%s, 'yookassa', %s, %s, %s, %s, %s, %s)
        """,
        (user["id"], pid, settings.adfree_price_rub, status, conf_url, now, now),
    )
    return {
        "payment_id": pid,
        "status": status,
        "amount_rub": settings.adfree_price_rub,
        "confirmation_url": conf_url,
    }


def _apply_verified_payment(payment_id: str) -> dict[str, Any]:
    data = fetch_yookassa_payment(payment_id)
    status = str(data.get("status") or "pending")
    amount_val = str((data.get("amount") or {}).get("value") or "0")
    currency = str((data.get("amount") or {}).get("currency") or "")
    now = int(time.time())

    row = db.query_one(
        "SELECT * FROM payments WHERE provider_payment_id = %s",
        (payment_id,),
    )
    if row:
        db.execute(
            "UPDATE payments SET status = %s, updated_at = %s WHERE id = %s",
            (status, now, row["id"]),
        )
        if status == "succeeded" and currency == "RUB" and float(amount_val) >= settings.adfree_price_rub:
            db.execute(
                "UPDATE users SET ad_free = 1, ad_free_at = %s WHERE id = %s",
                (now, row["user_id"]),
            )
    return {"payment_id": payment_id, "status": status}


@app.post("/billing/check/{payment_id}")
def billing_check(payment_id: str, user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    row = db.query_one(
        "SELECT * FROM payments WHERE provider_payment_id = %s AND user_id = %s",
        (payment_id, user["id"]),
    )
    if not row:
        raise HTTPException(status_code=404, detail="Платёж не найден")
    try:
        res = _apply_verified_payment(payment_id)
    except RuntimeError as exc:
        raise HTTPException(status_code=503, detail=str(exc))
    updated = db.query_one("SELECT * FROM users WHERE id = %s", (user["id"],))
    assert updated is not None
    return {"status": res["status"], "ad_free": bool(updated.get("ad_free") or 0)}


@app.post("/billing/yookassa/webhook")
async def yookassa_webhook(request: Request) -> dict[str, Any]:
    try:
        body = await request.json()
    except Exception:
        raise HTTPException(status_code=400, detail="Invalid JSON")
    obj = body.get("object") or {}
    pid = str(obj.get("id") or "").strip()
    if not pid:
        return {"ok": True}
    try:
        _apply_verified_payment(pid)
    except Exception:
        pass
    return {"ok": True}


@app.get("/friends")
def list_friends(user: dict[str, Any] = Depends(current_user)) -> dict[str, Any]:
    uid = int(user["id"])
    rows = db.query_all(
        """
        SELECT f.id AS friendship_id, f.requester_id, f.target_id, f.status,
               u.id AS other_id, u.uuid AS other_uuid, u.username AS other_username,
               u.skin_key, u.skin_version, u.skin_model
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
        item = {
            "id": r["friendship_id"],
            "user_id": r["other_id"],
            "uuid": r["other_uuid"],
            "username": r["other_username"],
            "skin_url": storage.public_url(r.get("skin_key"), int(r.get("skin_version") or 0)),
            "skin_model": r.get("skin_model") or "classic",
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

    target = db.query_one("SELECT id, username FROM users WHERE username_lower = %s", (target_name,))
    if not target:
        raise HTTPException(status_code=404, detail="Пользователь с таким ником не найден")
    tid = int(target["id"])
    if tid == uid:
        raise HTTPException(status_code=400, detail="Нельзя добавить самого себя")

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


@app.websocket("/ws/presence")
async def ws_presence(websocket: WebSocket, token: str = ""):
    payload = decode_access_token(token)
    if not payload:
        await websocket.close(code=4401)
        return
    user_id = int(payload["sub"])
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


@app.exception_handler(Exception)
async def unhandled_exception(_req: Request, _exc: Exception):
    return JSONResponse(status_code=500, content={"detail": "Внутренняя ошибка сервера"})
