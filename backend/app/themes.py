import io
import json
import time
from collections import Counter
from typing import Any, Callable

from fastapi import APIRouter, Depends, Form, HTTPException
from fastapi.responses import Response as RawResponse
from PIL import Image, ImageDraw
from pydantic import BaseModel, Field

from .config import settings
from .db import db
from .moderation import moderate_comment_text
from .security import rate_limiter

THEME_LIMITS: dict[str, int] = {
    "free": 1,
    "month": 5,
    "year": 15,
    "lifetime": 50,
}


class ThemePublishBody(BaseModel):
    name: str = Field(min_length=2, max_length=60)
    description: str = Field(default="", max_length=400)
    theme: dict[str, Any]


class ThemeRateBody(BaseModel):
    rating: int = Field(ge=1, le=5)


class ThemeCommentBody(BaseModel):
    body: str = Field(min_length=1, max_length=650)


def _clamp_rgb(raw: Any) -> tuple[int, int, int] | None:
    if not isinstance(raw, (list, tuple)) or len(raw) != 3:
        return None
    try:
        r, g, b = int(raw[0]), int(raw[1]), int(raw[2])
    except (TypeError, ValueError):
        return None
    if not (0 <= r <= 255 and 0 <= g <= 255 and 0 <= b <= 255):
        return None
    return (r, g, b)


def _sanitize_theme(theme: dict[str, Any]) -> tuple[dict[str, Any], tuple[int, int, int], list[tuple[int, int, int]]]:
    accent = _clamp_rgb(theme.get("accent")) or (18, 236, 132)
    bg = _clamp_rgb(theme.get("bg")) or (7, 9, 14)
    raw_colors = theme.get("colors")
    colors: list[tuple[int, int, int]] = []
    if isinstance(raw_colors, list):
        for c in raw_colors[:4]:
            rgb = _clamp_rgb(c)
            if rgb is not None:
                colors.append(rgb)
    if not colors:
        colors = [accent]
    speed = theme.get("speed", 1.0)
    try:
        speed_f = max(0.15, min(3.0, float(speed)))
    except (TypeError, ValueError):
        speed_f = 1.0
    try:
        radius = max(4, min(20, int(theme.get("corner_radius", 12))))
    except (TypeError, ValueError):
        radius = 12
    cleaned = {
        "enabled": True,
        "accent": list(accent),
        "use_gradient": bool(theme.get("use_gradient", True)),
        "colors": [list(c) for c in colors],
        "animate": bool(theme.get("animate", True)),
        "speed": round(speed_f, 2),
        "use_custom_bg": bool(theme.get("use_custom_bg", False)),
        "bg": list(bg),
        "corner_radius": radius,
    }
    # Determine dominant color by frequency across accent, palette colors, and bg
    counter: Counter[tuple[int, int, int]] = Counter()
    for c in colors:
        counter[c] += 2
    counter[accent] += 1
    if cleaned["use_custom_bg"]:
        counter[bg] += 1
    dominant = counter.most_common(1)[0][0]
    return cleaned, dominant, colors


def _generate_dominant_avatar_png(
    dominant: tuple[int, int, int],
    colors: list[tuple[int, int, int]],
    bg: tuple[int, int, int],
) -> bytes:
    size = 128
    img = Image.new("RGBA", (size, size), (*dominant, 255))
    draw = ImageDraw.Draw(img)
    sec = colors[1] if len(colors) > 1 else tuple(min(255, int(c * 0.72 + 40)) for c in dominant)
    # Soft diagonal accent band using dominant + secondary palette tones
    for i in range(size):
        t = i / float(size - 1)
        r = int(dominant[0] * (1.0 - t * 0.45) + sec[0] * (t * 0.45))
        g = int(dominant[1] * (1.0 - t * 0.45) + sec[1] * (t * 0.45))
        b = int(dominant[2] * (1.0 - t * 0.45) + sec[2] * (t * 0.45))
        draw.line([(0, i), (size, i)], fill=(r, g, b, 255))
    # Geometric center emblem in background/dark contrast
    pad = 26
    draw.rounded_rectangle([pad, pad, size - pad, size - pad], radius=18, fill=(*bg, 220))
    inner = 42
    draw.rounded_rectangle([inner, inner, size - inner, size - inner], radius=12, fill=(*dominant, 255))
    out = io.BytesIO()
    img.save(out, format="PNG", optimize=True)
    return out.getvalue()


def build_themes_router(
    current_user_dep: Callable[..., dict[str, Any]],
    optional_user_dep: Callable[..., dict[str, Any] | None],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    effective_tier_fn: Callable[[dict[str, Any]], str],
) -> APIRouter:
    router = APIRouter(tags=["themes"])

    def _quota(user: dict[str, Any]) -> dict[str, Any]:
        if is_owner_fn(user):
            tier = "lifetime"
        elif has_plus_fn(user):
            eff = effective_tier_fn(user)
            tier = eff if eff in ("month", "year", "lifetime") else "month"
        else:
            tier = "free"
        limit = THEME_LIMITS.get(tier, 1)
        row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM community_themes WHERE owner_id = %s",
            (int(user["id"]),),
        )
        used = int((row or {}).get("cnt") or 0)
        return {"tier": tier, "limit": limit, "used": used, "can_publish": used < limit}

    def _load_comments(theme_id: int, viewer: dict[str, Any] | None, owner_id: int) -> list[dict[str, Any]]:
        viewer_owner = bool(viewer and is_owner_fn(viewer))
        viewer_id = int(viewer["id"]) if viewer else 0
        where_st = "" if viewer_owner else "AND c.status = 'visible'"
        rows = db.query_all(
            f"""
            SELECT c.id, c.user_id, c.body, c.status, c.created_at,
                   u.username, u.username_lower, u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier
            FROM community_theme_comments c
            JOIN users u ON u.id = c.user_id
            WHERE c.theme_id = %s {where_st}
            ORDER BY c.created_at DESC, c.id DESC
            LIMIT 80
            """,
            (theme_id,),
        )
        out = []
        for r in rows:
            meta = {
                "username_lower": r.get("username_lower"),
                "has_plus": r.get("has_plus"),
                "plus_until": r.get("plus_until"),
                "plus_lifetime": r.get("plus_lifetime"),
                "plus_tier": r.get("plus_tier"),
            }
            uid = int(r["user_id"])
            out.append(
                {
                    "id": int(r["id"]),
                    "user_id": uid,
                    "username": r["username"],
                    "user_has_plus": has_plus_fn(meta),
                    "user_is_owner": is_owner_fn(meta),
                    "body": r["body"],
                    "status": r.get("status") or "visible",
                    "can_delete": viewer_owner or viewer_id == uid or viewer_id == owner_id,
                    "can_moderate": viewer_owner,
                    "created_at": int(r.get("created_at") or 0),
                }
            )
        return out

    def _serialize(
        row: dict[str, Any],
        viewer: dict[str, Any] | None,
        my_rating: int = 0,
        include_comments: bool = False,
    ) -> dict[str, Any]:
        tid = int(row["id"])
        oid = int(row["owner_id"])
        viewer_id = int(viewer["id"]) if viewer else 0
        viewer_owner = bool(viewer and is_owner_fn(viewer))
        ometa = {
            "username_lower": row.get("owner_lower") or str(row.get("owner_name") or "").lower(),
            "has_plus": row.get("owner_has_plus"),
            "plus_until": row.get("owner_plus_until"),
            "plus_lifetime": row.get("owner_plus_lifetime"),
            "plus_tier": row.get("owner_plus_tier"),
        }
        try:
            theme_obj = json.loads(row.get("theme_json") or "{}")
        except Exception:
            theme_obj = {}
        data: dict[str, Any] = {
            "id": tid,
            "owner_id": oid,
            "owner_name": row["owner_name"],
            "owner_has_plus": has_plus_fn(ometa),
            "owner_is_owner": is_owner_fn(ometa),
            "name": row["name"],
            "description": row.get("description") or "",
            "theme": theme_obj,
            "dominant_hex": row.get("dominant_hex") or "#12ec84",
            "avatar_url": f"{settings.public_base_url}/themes/{tid}/avatar",
            "avg_rating": round(float(row.get("avg_rating") or 0.0), 2),
            "ratings_count": int(row.get("ratings_count") or 0),
            "my_rating": my_rating,
            "installs_count": int(row.get("installs_count") or 0),
            "comments_count": int(row.get("comments_count") or 0),
            "can_manage": viewer_owner or (viewer_id > 0 and viewer_id == oid),
            "created_at": int(row.get("created_at") or 0),
        }
        if include_comments:
            data["comments"] = _load_comments(tid, viewer, oid)
        return data

    def _get_row(theme_id: int) -> dict[str, Any]:
        row = db.query_one(
            """
            SELECT t.*, u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM community_themes t
            JOIN users u ON u.id = t.owner_id
            WHERE t.id = %s
            """,
            (theme_id,),
        )
        if not row:
            raise HTTPException(status_code=404, detail="Тема не найдена")
        return row

    @router.get("/themes/quota")
    def theme_quota(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        return _quota(user)

    @router.get("/themes")
    def list_themes(
        sort: str = "rating",
        q: str = "",
        limit: int = 40,
        viewer: dict[str, Any] | None = Depends(optional_user_dep),
    ) -> dict[str, Any]:
        lim = max(1, min(60, int(limit or 40)))
        clauses = []
        params: list[Any] = []
        if q.strip():
            like = f"%{q.strip().lower()}%"
            clauses.append("(LOWER(t.name) LIKE %s OR LOWER(t.description) LIKE %s OR u.username_lower LIKE %s)")
            params.extend([like, like, like])
        where_sql = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        if sort == "new":
            order_sql = "t.created_at DESC, t.id DESC"
        elif sort == "popular":
            order_sql = "t.installs_count DESC, t.avg_rating DESC, t.id DESC"
        else:
            order_sql = "t.avg_rating DESC, t.ratings_count DESC, t.installs_count DESC"
        rows = db.query_all(
            f"""
            SELECT t.id, t.owner_id, t.owner_name, t.name, t.description, t.theme_json,
                   t.dominant_hex, t.avg_rating, t.ratings_count, t.installs_count,
                   t.comments_count, t.created_at,
                   u.username_lower AS owner_lower,
                   u.has_plus AS owner_has_plus, u.plus_until AS owner_plus_until,
                   u.plus_lifetime AS owner_plus_lifetime, u.plus_tier AS owner_plus_tier
            FROM community_themes t
            JOIN users u ON u.id = t.owner_id
            {where_sql}
            ORDER BY {order_sql}
            LIMIT %s
            """,
            tuple(params + [lim]),
        )
        ratings_map: dict[int, int] = {}
        if viewer and rows:
            ids = [int(r["id"]) for r in rows]
            ph = ",".join(["%s"] * len(ids))
            for rr in db.query_all(
                f"SELECT theme_id, rating FROM community_theme_ratings WHERE user_id = %s AND theme_id IN ({ph})",
                tuple([int(viewer["id"])] + ids),
            ):
                ratings_map[int(rr["theme_id"])] = int(rr["rating"])
        return {
            "themes": [_serialize(r, viewer, ratings_map.get(int(r["id"]), 0)) for r in rows]
        }

    @router.get("/themes/{theme_id}")
    def get_theme_detail(
        theme_id: int,
        viewer: dict[str, Any] | None = Depends(optional_user_dep),
    ) -> dict[str, Any]:
        row = _get_row(theme_id)
        my_rating = 0
        if viewer:
            rr = db.query_one(
                "SELECT rating FROM community_theme_ratings WHERE theme_id = %s AND user_id = %s",
                (theme_id, int(viewer["id"])),
            )
            if rr:
                my_rating = int(rr["rating"])
        return _serialize(row, viewer, my_rating, include_comments=True)

    @router.get("/themes/{theme_id}/avatar")
    def get_theme_avatar(theme_id: int) -> RawResponse:
        row = db.query_one("SELECT avatar_png FROM community_themes WHERE id = %s", (theme_id,))
        if not row or not row.get("avatar_png"):
            raise HTTPException(status_code=404, detail="Not found")
        return RawResponse(
            content=bytes(row["avatar_png"]),
            media_type="image/png",
            headers={"Cache-Control": "public, max-age=86400"},
        )

    @router.post("/themes", status_code=201)
    def publish_theme(
        body: ThemePublishBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        if not rate_limiter.allow(f"theme_pub:u:{uid}", 10, 300):
            raise HTTPException(status_code=429, detail="Слишком много загрузок тем, подождите")
        q = _quota(user)
        if not q["can_publish"]:
            msg = {
                "free": "Бесплатный аккаунт Milwhy: максимум 1 тема. PLUS: 5 (мес.), 15 (год), 50 (навсегда).",
                "month": "PLUS 1 месяц: максимум 5 тем. Перейдите на год (15) или навсегда (50).",
                "year": "PLUS 1 год: максимум 15 тем. Перейдите на Навсегда (50).",
            }.get(q["tier"], f"Достигнут лимит тем ({q['limit']}).")
            raise HTTPException(status_code=403, detail=msg)
        name = body.name.strip()[:60]
        if len(name) < 2:
            raise HTTPException(status_code=400, detail="Название темы слишком короткое")
        cleaned, dominant, colors = _sanitize_theme(body.theme)
        dominant_hex = f"#{dominant[0]:02x}{dominant[1]:02x}{dominant[2]:02x}"
        bg_rgb = tuple(cleaned["bg"])
        avatar_bytes = _generate_dominant_avatar_png(dominant, colors, (bg_rgb[0], bg_rgb[1], bg_rgb[2]))
        now = int(time.time())
        db.execute(
            """
            INSERT INTO community_themes (
                owner_id, owner_name, name, description, theme_json, dominant_hex, avatar_png, created_at
            ) VALUES (%s, %s, %s, %s, %s, %s, %s, %s)
            """,
            (
                uid,
                user["username"],
                name,
                body.description.strip()[:400],
                json.dumps(cleaned, ensure_ascii=False, separators=(",", ":")),
                dominant_hex,
                avatar_bytes,
                now,
            ),
        )
        created = db.query_one(
            "SELECT * FROM community_themes WHERE owner_id = %s ORDER BY id DESC LIMIT 1",
            (uid,),
        )
        assert created is not None
        return get_theme_detail(int(created["id"]), user)

    @router.delete("/themes/{theme_id}")
    def delete_theme(
        theme_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_row(theme_id)
        if int(row["owner_id"]) != int(user["id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для удаления этой темы")
        db.execute("DELETE FROM community_themes WHERE id = %s", (theme_id,))
        return {"ok": True}

    @router.post("/themes/{theme_id}/install")
    def install_theme(theme_id: int) -> dict[str, Any]:
        row = _get_row(theme_id)
        db.execute(
            "UPDATE community_themes SET installs_count = installs_count + 1 WHERE id = %s",
            (theme_id,),
        )
        try:
            theme_obj = json.loads(row.get("theme_json") or "{}")
        except Exception:
            theme_obj = {}
        return {"id": theme_id, "name": row["name"], "theme": theme_obj}

    @router.post("/themes/{theme_id}/rate")
    def rate_theme(
        theme_id: int,
        body: ThemeRateBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        _get_row(theme_id)
        uid = int(user["id"])
        if not rate_limiter.allow(f"theme_rate:u:{uid}", 30, 60):
            raise HTTPException(status_code=429, detail="Слишком часто")
        existing = db.query_one(
            "SELECT rating FROM community_theme_ratings WHERE theme_id = %s AND user_id = %s",
            (theme_id, uid),
        )
        now = int(time.time())
        if existing:
            db.execute(
                "UPDATE community_theme_ratings SET rating = %s, created_at = %s WHERE theme_id = %s AND user_id = %s",
                (body.rating, now, theme_id, uid),
            )
        else:
            db.execute(
                "INSERT INTO community_theme_ratings (theme_id, user_id, rating, created_at) VALUES (%s, %s, %s, %s)",
                (theme_id, uid, body.rating, now),
            )
        agg = db.query_one(
            "SELECT COUNT(*) AS cnt, AVG(rating) AS avg_r FROM community_theme_ratings WHERE theme_id = %s",
            (theme_id,),
        )
        cnt = int((agg or {}).get("cnt") or 0)
        avg_r = float((agg or {}).get("avg_r") or 0.0)
        db.execute(
            "UPDATE community_themes SET avg_rating = %s, ratings_count = %s WHERE id = %s",
            (avg_r, cnt, theme_id),
        )
        return {"avg_rating": round(avg_r, 2), "ratings_count": cnt, "my_rating": body.rating}

    @router.post("/themes/{theme_id}/comments", status_code=201)
    def add_theme_comment(
        theme_id: int,
        body: ThemeCommentBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_row(theme_id)
        uid = int(user["id"])
        if not rate_limiter.allow(f"theme_cmt:u:{uid}", 6, 60):
            raise HTTPException(status_code=429, detail="Слишком много комментариев, подождите минуту")
        ok, reason = moderate_comment_text(body.body)
        if not ok:
            raise HTTPException(status_code=400, detail=reason)
        db.execute(
            "INSERT INTO community_theme_comments (theme_id, user_id, body, status, created_at) VALUES (%s, %s, %s, 'visible', %s)",
            (theme_id, uid, body.body.strip(), int(time.time())),
        )
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM community_theme_comments WHERE theme_id = %s AND status = 'visible'",
            (theme_id,),
        )
        db.execute(
            "UPDATE community_themes SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), theme_id),
        )
        return {"comments": _load_comments(theme_id, user, int(row["owner_id"]))}

    @router.delete("/themes/{theme_id}/comments/{comment_id}")
    def delete_theme_comment(
        theme_id: int,
        comment_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        row = _get_row(theme_id)
        uid = int(user["id"])
        cmt = db.query_one(
            "SELECT id, user_id FROM community_theme_comments WHERE id = %s AND theme_id = %s",
            (comment_id, theme_id),
        )
        if not cmt:
            raise HTTPException(status_code=404, detail="Комментарий не найден")
        if uid != int(cmt["user_id"]) and uid != int(row["owner_id"]) and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Недостаточно прав для удаления комментария")
        db.execute("DELETE FROM community_theme_comments WHERE id = %s", (comment_id,))
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM community_theme_comments WHERE theme_id = %s AND status = 'visible'",
            (theme_id,),
        )
        db.execute(
            "UPDATE community_themes SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), theme_id),
        )
        return {"comments": _load_comments(theme_id, user, int(row["owner_id"]))}

    @router.post("/themes/{theme_id}/comments/{comment_id}/moderate")
    def moderate_theme_comment(
        theme_id: int,
        comment_id: int,
        action: str = Form("toggle"),
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        if not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Модерация доступна только владельцу m1lwh")
        row = _get_row(theme_id)
        cmt = db.query_one(
            "SELECT id, status FROM community_theme_comments WHERE id = %s AND theme_id = %s",
            (comment_id, theme_id),
        )
        if not cmt:
            raise HTTPException(status_code=404, detail="Комментарий не найден")
        act = action.strip().lower()
        new_status = "hidden" if act == "hide" else ("visible" if act == "show" else ("visible" if cmt.get("status") == "hidden" else "hidden"))
        db.execute(
            "UPDATE community_theme_comments SET status = %s WHERE id = %s",
            (new_status, comment_id),
        )
        cnt_row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM community_theme_comments WHERE theme_id = %s AND status = 'visible'",
            (theme_id,),
        )
        db.execute(
            "UPDATE community_themes SET comments_count = %s WHERE id = %s",
            (int((cnt_row or {}).get("cnt") or 0), theme_id),
        )
        return {"comments": _load_comments(theme_id, user, int(row["owner_id"])), "status": new_status}

    return router
