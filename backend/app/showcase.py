import json
import re
import secrets
import time
from typing import Any, Callable

from fastapi import APIRouter, Depends, File, Form, HTTPException, UploadFile
from fastapi.responses import Response as RawResponse
from pydantic import BaseModel, Field

from .config import settings
from .db import db
from .moderation import moderate_comment_text
from .security import rate_limiter
from .skins import MAX_PROFILE_IMAGE_BYTES, validate_and_sanitize_showcase_image

BUILD_CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
MAX_GALLERY_IMAGES = 6
ALLOWED_SOURCES = {"modrinth", "curseforge"}

SHOWCASE_LIMITS: dict[str, int | None] = {
    "free": 1,
    "month": 3,
    "year": 10,
    "lifetime": None,
}


class ShowcasePublishBody(BaseModel):
    name: str = Field(min_length=2, max_length=80)
    summary: str = Field(default="", max_length=180)
    description: str = Field(default="", max_length=6000)
    mc_version: str = Field(default="", max_length=40)
    loader: str = Field(default="", max_length=24)
    loader_version: str = Field(default="", max_length=48)
    build: dict[str, Any]


class ShowcaseUpdateBody(BaseModel):
    name: str | None = Field(default=None, min_length=2, max_length=80)
    summary: str | None = Field(default=None, max_length=180)
    description: str | None = Field(default=None, max_length=6000)


class ShowcaseCommentBody(BaseModel):
    body: str = Field(min_length=1, max_length=650)


def _norm_code(code: str) -> str:
    return (code or "").strip().upper()


def _new_code() -> str:
    for _ in range(12):
        candidate = "".join(secrets.choice(BUILD_CODE_ALPHABET) for _ in range(7))
        if not db.query_one("SELECT id FROM showcase_builds WHERE code = %s", (candidate,)):
            return candidate
    raise HTTPException(status_code=503, detail="Не удалось создать код сборки")


def _validate_verified_projects(payload: dict[str, Any]) -> list[dict[str, Any]]:
    projects = payload.get("projects")
    if projects is None:
        return []
    if not isinstance(projects, list):
        raise HTTPException(status_code=400, detail="Некорректный список модов в сборке")
    if len(projects) > 400:
        raise HTTPException(status_code=400, detail="Слишком много модов в сборке (максимум 400)")
    bad_mods: list[str] = []
    verified: list[dict[str, Any]] = []
    for item in projects:
        if not isinstance(item, dict):
            bad_mods.append("неизвестный файл")
            continue
        source = str(item.get("source") or "").strip().lower()
        pid = str(item.get("project_id") or "").strip()
        fname = str(item.get("filename") or item.get("title") or "").strip() or "mod.jar"
        if source not in ALLOWED_SOURCES or not pid:
            bad_mods.append(fname)
            continue
        verified.append(item)
    if bad_mods:
        sample = ", ".join(bad_mods[:8])
        more = f" и ещё {len(bad_mods) - 8}" if len(bad_mods) > 8 else ""
        raise HTTPException(
            status_code=400,
            detail=f"Этих модов нету на Modrinth и CurseForge, удалите их со сборки чтобы продолжить: {sample}{more}",
        )
    return verified


def _quota_for_user(
    user: dict[str, Any],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    effective_tier_fn: Callable[[dict[str, Any]], str],
) -> tuple[str, int | None, int]:
    if is_owner_fn(user):
        tier = "lifetime"
    elif has_plus_fn(user):
        eff = effective_tier_fn(user)
        tier = eff if eff in ("month", "year", "lifetime") else "month"
    else:
        tier = "free"
    limit = SHOWCASE_LIMITS.get(tier, 1)
    row = db.query_one(
        "SELECT COUNT(*) AS cnt FROM showcase_builds WHERE owner_id = %s",
        (int(user["id"]),),
    )
    used = int((row or {}).get("cnt") or 0)
    return tier, limit, used


def build_showcase_router(
    current_user_dep: Callable[..., dict[str, Any]],
    optional_user_dep: Callable[..., dict[str, Any] | None],
    find_user_fn: Callable[[str], dict[str, Any] | None],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    effective_tier_fn: Callable[[dict[str, Any]], str],
    avatar_url_fn: Callable[[dict[str, Any]], str | None],
    skin_url_fn: Callable[[dict[str, Any]], str | None],
) -> APIRouter:
    router = APIRouter(tags=["showcase"])

    def _serialize_card(
        row: dict[str, Any],
        viewer: dict[str, Any] | None,
        liked_ids: set[int],
        followed_ids: set[int],
        images_map: dict[int, list[dict[str, Any]]],
    ) -> dict[str, Any]:
        bid = int(row["id"])
        oid = int(row["owner_id"])
        owner_meta = {
            "username_lower": row.get("owner_lower") or str(row.get("owner_name") or "").lower(),
            "has_plus": row.get("owner_has_plus"),
            "plus_until": row.get("owner_plus_until"),
            "plus_lifetime": row.get("owner_plus_lifetime"),
            "plus_tier": row.get("owner_plus_tier"),
        }
        code = row["code"]
        av_ver = int(row.get("avatar_version") or 0)
        bn_ver = int(row.get("banner_version") or 0)
        viewer_id = int(viewer["id"]) if viewer else 0
        viewer_owner = bool(viewer and is_owner_fn(viewer))
        return {
            "id": bid,
            "code": code,
            "url": f"{settings.public_base_url}/showcase.html?code={code}",
            "name": row["name"],
            "summary": row.get("summary") or "",
            "mc_version": row.get("mc_version") or "",
            "loader": row.get("loader") or "",
            "loader_version": row.get("loader_version") or "",
            "mod_count": int(row.get("mod_count") or 0),
            "owner_id": oid,
            "owner_name": row.get("owner_name") or "",
            "owner_uuid": row.get("owner_uuid") or "",
            "owner_has_plus": has_plus_fn(owner_meta),
            "owner_is_owner": is_owner_fn(owner_meta),
            "owner_avatar_url": avatar_url_fn(
                {"uuid": row.get("owner_uuid") or "", "avatar_version": row.get("owner_avatar_version") or 0}
            ),
            "owner_skin_url": skin_url_fn(
                {"skin_key": row.get("owner_skin_key"), "skin_version": row.get("owner_skin_version") or 0}
            ),
            "avatar_url": (
                f"{settings.public_base_url}/showcase/builds/{code}/avatar?v={av_ver}"
                if av_ver > 0
                else None
            ),
            "banner_url": (
                f"{settings.public_base_url}/showcase/builds/{code}/banner?v={bn_ver}"
                if bn_ver > 0
                else None
            ),
            "images": images_map.get(bid, []),
            "likes_count": int(row.get("likes_count") or 0),
            "installs_count": int(row.get("installs_count") or 0),
            "comments_count": int(row.get("comments_count") or 0),
            "liked_by_me": bid in liked_ids,
            "author_followed": oid in followed_ids,
            "is_mine": viewer_id > 0 and viewer_id == oid,
            "can_manage": viewer_owner or (viewer_id > 0 and viewer_id == oid),
            "created_at": int(row.get("created_at") or 0),
            "updated_at": int(row.get("updated_at") or 0),
        }

    def _load_images_map(build_ids: list[int]) -> dict[int, list[dict[str, Any]]]:
        if not build_ids:
            return {}
        placeholders = ",".join(["%s"] * len(build_ids))
        rows = db.query_all(
            f"""
            SELECT i.id, i.build_id, i.position, b.code
            FROM showcase_build_images i
            JOIN showcase_builds b ON b.id = i.build_id
            WHERE i.build_id IN ({placeholders})
            ORDER BY i.position ASC, i.id ASC
            """,
            tuple(build_ids),
        )
        out: dict[int, list[dict[str, Any]]] = {}
        for r in rows:
            bid = int(r["build_id"])
            iid = int(r["id"])
            out.setdefault(bid, []).append(
                {
                    "id": iid,
                    "url": f"{settings.public_base_url}/showcase/builds/{r['code']}/images/{iid}",
                    "position": int(r.get("position") or 0),
                }
            )
        return out

    def _load_comments(build_id: int, viewer: dict[str, Any] | None, build_owner_id: int) -> list[dict[str, Any]]:
        viewer_owner = bool(viewer and is_owner_fn(viewer))
        viewer_id = int(viewer["id"]) if viewer else 0
        where_status = "" if viewer_owner else "AND c.status = 'visible'"
        rows = db.query_all(
            f"""
            SELECT c.id, c.build_id, c.user_id, c.body, c.status, c.created_at,
                   u.username, u.username_lower, u.uuid, u.avatar_version,
                   u.skin_key, u.skin_version,
                   u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier
            FROM showcase_build_comments c
            JOIN users u ON u.id = c.user_id
            WHERE c.build_id = %s {where_status}
            ORDER BY c.created_at DESC, c.id DESC
            LIMIT 100
            """,
            (build_id,),
        )
        items: list[dict[str, Any]] = []
        for r in rows:
            umeta = {
                "username_lower": r.get("username_lower"),
                "has_plus": r.get("has_plus"),
                "plus_until": r.get("plus_until"),
                "plus_lifetime": r.get("plus_lifetime"),
                "plus_tier": r.get("plus_tier"),
            }
            uid = int(r["user_id"])
            items.append(
                {
                    "id": int(r["id"]),
                    "user_id": uid,
                    "username": r["username"],
                    "uuid": r["uuid"],
                    "user_has_plus": has_plus_fn(umeta),
                    "user_is_owner": is_owner_fn(umeta),
                    "avatar_url": avatar_url_fn(
                        {"uuid": r["uuid"], "avatar_version": r.get("avatar_version") or 0}
                    ),
                    "skin_url": skin_url_fn(
                        {"skin_key": r.get("skin_key"), "skin_version": r.get("skin_version") or 0}
                    ),
                    "body": r["body"],
                    "status": r.get("status") or "visible",
                    "can_delete": viewer_owner or viewer_id == uid or viewer_id == build_owner_id,
                    "can_moderate": viewer_owner,
                    "created_at": int(r.get("created_at") or 0),
                }
            )
        return items

    def _get_build_row(code: str) -> dict[str, Any]:
        norm = _norm_code(code)
        if not re.fullmatch(r"[A-Z0-9]{4,16}", norm):
            raise HTTPException(status_code=404, detail="Сборка не найдена")
        row = db.query_one(
            """
            SELECT b.*,
                   u.uuid AS owner_uuid, u.username_lower AS owner_lower,
                   u.avatar_version AS owner_avatar_version,
                   u.skin_key AS owner_skin_key, u.skin_version AS owner_skin_version,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM showcase_builds b
            JOIN users u ON u.id = b.owner_id
            WHERE b.code = %s
            """,
            (norm,),
        )
        if not row:
            raise HTTPException(status_code=404, detail="Сборка не найдена")
        return row

    @router.get("/showcase/quota")
    def showcase_quota(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        tier, limit, used = _quota_for_user(user, is_owner_fn, has_plus_fn, effective_tier_fn)
        return {
            "tier": tier,
            "limit": limit,
            "used": used,
            "unlimited": limit is None,
            "can_publish": limit is None or used < limit,
        }

    @router.get("/showcase/builds")
    def list_showcase_builds(
        sort: str = "popular",
        q: str = "",
        author: str = "",
        limit: int = 30,
        viewer: dict[str, Any] | None = Depends(optional_user_dep),
    ) -> dict[str, Any]:
        lim = max(1, min(60, int(limit or 30)))
        clauses: list[str] = []
        params: list[Any] = []
        viewer_id = int(viewer["id"]) if viewer else 0

        if author.strip():
            clauses.append("u.username_lower = %s")
            params.append(author.strip().lower())
        if q.strip():
            like = f"%{q.strip().lower()}%"
            clauses.append("(LOWER(b.name) LIKE %s OR LOWER(b.summary) LIKE %s OR LOWER(b.mc_version) LIKE %s OR u.username_lower LIKE %s)")
            params.extend([like, like, like, like])
        if sort == "following":
            if not viewer_id:
                return {"builds": []}
            clauses.append("b.owner_id IN (SELECT target_id FROM user_follows WHERE follower_id = %s)")
            params.append(viewer_id)

        where_sql = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        if sort == "new":
            order_sql = "b.created_at DESC, b.id DESC"
        else:
            order_sql = "b.likes_count DESC, b.installs_count DESC, b.created_at DESC"

        rows = db.query_all(
            f"""
            SELECT b.id, b.code, b.owner_id, b.owner_name, b.name, b.summary,
                   b.mc_version, b.loader, b.loader_version, b.mod_count,
                   b.avatar_version, b.banner_version,
                   b.likes_count, b.installs_count, b.comments_count,
                   b.created_at, b.updated_at,
                   u.uuid AS owner_uuid, u.username_lower AS owner_lower,
                   u.avatar_version AS owner_avatar_version,
                   u.skin_key AS owner_skin_key, u.skin_version AS owner_skin_version,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM showcase_builds b
            JOIN users u ON u.id = b.owner_id
            {where_sql}
            ORDER BY {order_sql}
            LIMIT %s
            """,
            tuple(params + [lim]),
        )
        build_ids = [int(r["id"]) for r in rows]
        liked_ids: set[int] = set()
        followed_ids: set[int] = set()
        if viewer_id and build_ids:
            ph = ",".join(["%s"] * len(build_ids))
            for lr in db.query_all(
                f"SELECT build_id FROM showcase_build_likes WHERE user_id = %s AND build_id IN ({ph})",
                tuple([viewer_id] + build_ids),
            ):
                liked_ids.add(int(lr["build_id"]))
            for fr in db.query_all(
                "SELECT target_id FROM user_follows WHERE follower_id = %s",
                (viewer_id,),
            ):
                followed_ids.add(int(fr["target_id"]))
        images_map = _load_images_map(build_ids)
        return {
            "builds": [
                _serialize_card(r, viewer, liked_ids, followed_ids, images_map)
                for r in rows
            ]
        }

    @router.get("/showcase/builds/{code}")
    def get_showcase_build(
        code: str,
        viewer: dict[str, Any] | None = Depends(optional_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        bid = int(row["id"])
        oid = int(row["owner_id"])
        viewer_id = int(viewer["id"]) if viewer else 0
        liked_ids: set[int] = set()
        followed_ids: set[int] = set()
        if viewer_id:
            if db.query_one(
                "SELECT 1 AS ok FROM showcase_build_likes WHERE build_id = %s AND user_id = %s",
                (bid, viewer_id),
            ):
                liked_ids.add(bid)
            if db.query_one(
                "SELECT 1 AS ok FROM user_follows WHERE follower_id = %s AND target_id = %s",
                (viewer_id, oid),
            ):
                followed_ids.add(oid)
        images_map = _load_images_map([bid])
        data = _serialize_card(row, viewer, liked_ids, followed_ids, images_map)
        try:
            payload = json.loads(row.get("payload_json") or "{}")
        except Exception:
            payload = {}
        data["description"] = row.get("description") or ""
        data["projects"] = payload.get("projects") if isinstance(payload, dict) else []
        data["comments"] = _load_comments(bid, viewer, oid)
        return data

    @router.post("/showcase/builds", status_code=201)
    def publish_showcase_build(
        body: ShowcasePublishBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        if not rate_limiter.allow(f"showcase_pub:u:{uid}", 6, 300):
            raise HTTPException(status_code=429, detail="Слишком много публикаций, повторите позже")
        tier, limit, used = _quota_for_user(user, is_owner_fn, has_plus_fn, effective_tier_fn)
        if limit is not None and used >= limit:
            tier_msg = {
                "free": "Обычный аккаунт Milwhy: максимум 1 сборка. Оформите PLUS (3 на месяц, 10 на год, ∞ навсегда).",
                "month": "PLUS 1 месяц: максимум 3 сборки. Перейдите на год (10) или навсегда (∞).",
                "year": "PLUS 1 год: максимум 10 сборок. Перейдите на тариф Навсегда (∞).",
            }.get(tier, f"Достигнут лимит публикаций ({limit}).")
            raise HTTPException(status_code=403, detail=tier_msg)

        name = body.name.strip()[:80]
        if len(name) < 2:
            raise HTTPException(status_code=400, detail="Название сборки слишком короткое")
        summary = body.summary.strip()[:180]
        description = body.description.strip()[:6000]
        verified_projects = _validate_verified_projects(body.build)

        clean_payload = dict(body.build)
        clean_payload["projects"] = verified_projects
        raw_json = json.dumps(clean_payload, ensure_ascii=False, separators=(",", ":"))
        if len(raw_json.encode("utf-8")) > 512 * 1024:
            raise HTTPException(status_code=400, detail="Сборка слишком большая (лимит 512 KB)")

        code = _new_code()
        now = int(time.time())
        db.execute(
            """
            INSERT INTO showcase_builds (
                code, owner_id, owner_name, name, summary, description,
                mc_version, loader, loader_version, payload_json, mod_count,
                created_at, updated_at
            ) VALUES (%s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s, %s)
            """,
            (
                code,
                uid,
                user["username"],
                name,
                summary,
                description,
                body.mc_version.strip()[:40],
                body.loader.strip()[:24],
                body.loader_version.strip()[:48],
                raw_json,
                len(verified_projects),
                now,
                now,
            ),
        )
        return get_showcase_build(code, user)

    @router.patch("/showcase/builds/{code}")
    def update_showcase_build(
        code: str,
        body: ShowcaseUpdateBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для редактирования этой сборки")
        name = body.name.strip()[:80] if body.name is not None else row["name"]
        summary = body.summary.strip()[:180] if body.summary is not None else (row.get("summary") or "")
        description = (
            body.description.strip()[:6000]
            if body.description is not None
            else (row.get("description") or "")
        )
        db.execute(
            "UPDATE showcase_builds SET name = %s, summary = %s, description = %s, updated_at = %s WHERE id = %s",
            (name, summary, description, int(time.time()), int(row["id"])),
        )
        return get_showcase_build(row["code"], user)

    @router.delete("/showcase/builds/{code}")
    def delete_showcase_build(
        code: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для удаления этой сборки")
        db.execute("DELETE FROM showcase_builds WHERE id = %s", (int(row["id"]),))
        return {"ok": True}

    @router.post("/showcase/builds/{code}/media")
    async def upload_showcase_media(
        code: str,
        file: UploadFile = File(...),
        kind: str = Form("avatar"),
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для изменения медиа сборки")
        clean_kind = kind.strip().lower()
        if clean_kind not in ("avatar", "banner", "gallery"):
            raise HTTPException(status_code=400, detail="Допустимый kind: avatar, banner, gallery")
        if not rate_limiter.allow(f"showcase_media:u:{uid}", 20, 300):
            raise HTTPException(status_code=429, detail="Слишком много загрузок, повторите позже")
        raw = await file.read(MAX_PROFILE_IMAGE_BYTES + 1)
        if len(raw) > MAX_PROFILE_IMAGE_BYTES:
            raise HTTPException(status_code=400, detail="Файл превышает лимит 4 MB")
        try:
            cleaned, mime = validate_and_sanitize_showcase_image(raw, kind=clean_kind)
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc))

        bid = int(row["id"])
        now = int(time.time())
        if clean_kind == "avatar":
            db.execute(
                "UPDATE showcase_builds SET avatar_data = %s, avatar_mime = %s, avatar_version = avatar_version + 1, updated_at = %s WHERE id = %s",
                (cleaned, mime, now, bid),
            )
        elif clean_kind == "banner":
            db.execute(
                "UPDATE showcase_builds SET banner_data = %s, banner_mime = %s, banner_version = banner_version + 1, updated_at = %s WHERE id = %s",
                (cleaned, mime, now, bid),
            )
        else:
            cnt_row = db.query_one(
                "SELECT COUNT(*) AS cnt FROM showcase_build_images WHERE build_id = %s",
                (bid,),
            )
            cnt = int((cnt_row or {}).get("cnt") or 0)
            if cnt >= MAX_GALLERY_IMAGES:
                raise HTTPException(
                    status_code=400,
                    detail=f"Можно загрузить максимум {MAX_GALLERY_IMAGES} картинок на сборку",
                )
            db.execute(
                "INSERT INTO showcase_build_images (build_id, image_data, mime, position, created_at) VALUES (%s, %s, %s, %s, %s)",
                (bid, cleaned, mime, cnt, now),
            )
        return get_showcase_build(row["code"], user)

    @router.delete("/showcase/builds/{code}/images/{image_id}")
    def delete_showcase_image(
        code: str,
        image_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        uid = int(user["id"])
        if uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для удаления картинки")
        deleted = db.execute(
            "DELETE FROM showcase_build_images WHERE id = %s AND build_id = %s",
            (image_id, int(row["id"])),
        )
        if not deleted:
            raise HTTPException(status_code=404, detail="Картинка не найдена")
        return get_showcase_build(row["code"], user)

    @router.get("/showcase/builds/{code}/avatar")
    def serve_showcase_avatar(code: str) -> RawResponse:
        row = db.query_one(
            "SELECT avatar_data, avatar_mime FROM showcase_builds WHERE code = %s",
            (_norm_code(code),),
        )
        if not row or not row.get("avatar_data"):
            raise HTTPException(status_code=404, detail="Not found")
        return RawResponse(
            content=bytes(row["avatar_data"]),
            media_type=row.get("avatar_mime") or "image/png",
            headers={"Cache-Control": "public, max-age=86400"},
        )

    @router.get("/showcase/builds/{code}/banner")
    def serve_showcase_banner(code: str) -> RawResponse:
        row = db.query_one(
            "SELECT banner_data, banner_mime FROM showcase_builds WHERE code = %s",
            (_norm_code(code),),
        )
        if not row or not row.get("banner_data"):
            raise HTTPException(status_code=404, detail="Not found")
        return RawResponse(
            content=bytes(row["banner_data"]),
            media_type=row.get("banner_mime") or "image/jpeg",
            headers={"Cache-Control": "public, max-age=86400"},
        )

    @router.get("/showcase/builds/{code}/images/{image_id}")
    def serve_showcase_image(code: str, image_id: int) -> RawResponse:
        row = db.query_one(
            """
            SELECT i.image_data, i.mime
            FROM showcase_build_images i
            JOIN showcase_builds b ON b.id = i.build_id
            WHERE b.code = %s AND i.id = %s
            """,
            (_norm_code(code), image_id),
        )
        if not row or not row.get("image_data"):
            raise HTTPException(status_code=404, detail="Not found")
        return RawResponse(
            content=bytes(row["image_data"]),
            media_type=row.get("mime") or "image/jpeg",
            headers={"Cache-Control": "public, max-age=86400"},
        )

    @router.post("/showcase/builds/{code}/install")
    def install_showcase_build(code: str) -> dict[str, Any]:
        row = _get_build_row(code)
        bid = int(row["id"])
        db.execute("UPDATE showcase_builds SET installs_count = installs_count + 1 WHERE id = %s", (bid,))
        try:
            payload = json.loads(row.get("payload_json") or "{}")
        except Exception:
            payload = {}
        return {
            "code": row["code"],
            "name": row["name"],
            "mc_version": row.get("mc_version") or "",
            "loader": row.get("loader") or "",
            "owner_name": row.get("owner_name") or "",
            "is_owner": is_owner_fn({"username_lower": row.get("owner_lower")}),
            "build": payload,
            "uses": int(row.get("installs_count") or 0) + 1,
            "created_at": int(row.get("created_at") or 0),
        }

    @router.post("/showcase/builds/{code}/like")
    def toggle_showcase_like(
        code: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        bid = int(row["id"])
        uid = int(user["id"])
        if not rate_limiter.allow(f"showcase_like:u:{uid}", 30, 60):
            raise HTTPException(status_code=429, detail="Слишком часто")
        existing = db.query_one(
            "SELECT 1 AS ok FROM showcase_build_likes WHERE build_id = %s AND user_id = %s",
            (bid, uid),
        )
        if existing:
            db.execute("DELETE FROM showcase_build_likes WHERE build_id = %s AND user_id = %s", (bid, uid))
            liked = False
        else:
            db.execute(
                "INSERT INTO showcase_build_likes (build_id, user_id, created_at) VALUES (%s, %s, %s)",
                (bid, uid, int(time.time())),
            )
            liked = True
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM showcase_build_likes WHERE build_id = %s",
            (bid,),
        )
        cnt = int((cnt_row or {}).get("cnt") or 0)
        db.execute("UPDATE showcase_builds SET likes_count = %s WHERE id = %s", (cnt, bid))
        return {"liked": liked, "likes_count": cnt}

    @router.get("/showcase/builds/{code}/comments")
    def list_showcase_comments(
        code: str,
        viewer: dict[str, Any] | None = Depends(optional_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        return {"comments": _load_comments(int(row["id"]), viewer, int(row["owner_id"]))}

    @router.post("/showcase/builds/{code}/comments", status_code=201)
    def add_showcase_comment(
        code: str,
        body: ShowcaseCommentBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        bid = int(row["id"])
        uid = int(user["id"])
        if not rate_limiter.allow(f"showcase_cmt:u:{uid}", 6, 60):
            raise HTTPException(status_code=429, detail="Слишком много комментариев, подождите минуту")
        ok, reason = moderate_comment_text(body.body)
        if not ok:
            raise HTTPException(status_code=400, detail=reason)
        clean_body = body.body.strip()
        db.execute(
            "INSERT INTO showcase_build_comments (build_id, user_id, body, status, created_at) VALUES (%s, %s, %s, 'visible', %s)",
            (bid, uid, clean_body, int(time.time())),
        )
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM showcase_build_comments WHERE build_id = %s AND status = 'visible'",
            (bid,),
        )
        db.execute(
            "UPDATE showcase_builds SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), bid),
        )
        return {"comments": _load_comments(bid, user, int(row["owner_id"]))}

    @router.delete("/showcase/builds/{code}/comments/{comment_id}")
    def delete_showcase_comment(
        code: str,
        comment_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_build_row(code)
        bid = int(row["id"])
        uid = int(user["id"])
        cmt = db.query_one(
            "SELECT id, user_id FROM showcase_build_comments WHERE id = %s AND build_id = %s",
            (comment_id, bid),
        )
        if not cmt:
            raise HTTPException(status_code=404, detail="Комментарий не найден")
        if uid != int(cmt["user_id"]) and uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для удаления комментария")
        db.execute("DELETE FROM showcase_build_comments WHERE id = %s", (comment_id,))
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM showcase_build_comments WHERE build_id = %s AND status = 'visible'",
            (bid,),
        )
        db.execute(
            "UPDATE showcase_builds SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), bid),
        )
        return {"comments": _load_comments(bid, user, int(row["owner_id"]))}

    @router.post("/showcase/builds/{code}/comments/{comment_id}/moderate")
    def moderate_showcase_comment(
        code: str,
        comment_id: int,
        action: str = Form("toggle"),
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        if not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Модерация доступна только владельцу m1lwh")
        row = _get_build_row(code)
        bid = int(row["id"])
        cmt = db.query_one(
            "SELECT id, status FROM showcase_build_comments WHERE id = %s AND build_id = %s",
            (comment_id, bid),
        )
        if not cmt:
            raise HTTPException(status_code=404, detail="Комментарий не найден")
        act = action.strip().lower()
        if act == "hide":
            new_status = "hidden"
        elif act == "show":
            new_status = "visible"
        else:
            new_status = "visible" if cmt.get("status") == "hidden" else "hidden"
        db.execute(
            "UPDATE showcase_build_comments SET status = %s WHERE id = %s",
            (new_status, comment_id),
        )
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM showcase_build_comments WHERE build_id = %s AND status = 'visible'",
            (bid,),
        )
        db.execute(
            "UPDATE showcase_builds SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), bid),
        )
        return {"comments": _load_comments(bid, user, int(row["owner_id"])), "status": new_status}

    @router.post("/users/{uuid_or_name}/follow")
    def toggle_follow_user(
        uuid_or_name: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        target = find_user_fn(uuid_or_name)
        if not target:
            raise HTTPException(status_code=404, detail="Пользователь не найден")
        uid = int(user["id"])
        tid = int(target["id"])
        if uid == tid:
            raise HTTPException(status_code=400, detail="Нельзя подписаться на самого себя")
        if not rate_limiter.allow(f"follow:u:{uid}", 30, 60):
            raise HTTPException(status_code=429, detail="Слишком часто")
        existing = db.query_one(
            "SELECT 1 AS ok FROM user_follows WHERE follower_id = %s AND target_id = %s",
            (uid, tid),
        )
        if existing:
            db.execute("DELETE FROM user_follows WHERE follower_id = %s AND target_id = %s", (uid, tid))
            following = False
        else:
            db.execute(
                "INSERT INTO user_follows (follower_id, target_id, created_at) VALUES (%s, %s, %s)",
                (uid, tid, int(time.time())),
            )
            following = True
        cnt_row = db.query_one("SELECT COUNT(*) AS cnt FROM user_follows WHERE target_id = %s", (tid,))
        return {"following": following, "followers_count": int((cnt_row or {}).get("cnt") or 0)}

    return router
