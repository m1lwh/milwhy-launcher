import time
from typing import Any, Callable

from fastapi import APIRouter, Depends

from .config import settings
from .db import db


def build_activity_router(
    current_user_dep: Callable[..., dict[str, Any]],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    avatar_url_fn: Callable[[dict[str, Any]], str | None],
    skin_url_fn: Callable[[dict[str, Any]], str | None],
    build_achievements_fn: Callable[[int, int, int | None], list[dict[str, Any]]],
    presence_state_fn: Callable[[int], dict[str, Any]],
) -> APIRouter:
    router = APIRouter(tags=["activity"])

    @router.get("/feed/activity")
    def get_friends_activity(
        kind: str = "all",
        limit: int = 60,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lim = max(1, min(80, int(limit or 60)))
        filt = (kind or "all").strip().lower()
        now = int(time.time())

        friend_rows = db.query_all(
            """
            SELECT u.id, u.uuid, u.username, u.username_lower,
                   u.skin_key, u.skin_version, u.avatar_version,
                   u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier,
                   u.playtime_secs, u.created_at,
                   f.updated_at AS friend_since
            FROM friendships f
            JOIN users u ON u.id = CASE WHEN f.requester_id = %s THEN f.target_id ELSE f.requester_id END
            WHERE f.status = 'accepted' AND (f.requester_id = %s OR f.target_id = %s)
            ORDER BY u.playtime_secs DESC
            LIMIT 100
            """,
            (uid, uid, uid),
        )
        if not friend_rows:
            return {"items": [], "friends_count": 0}

        friend_ids = [int(r["id"]) for r in friend_rows]
        by_id: dict[int, dict[str, Any]] = {}
        for r in friend_rows:
            fid = int(r["id"])
            meta = {
                "username_lower": r.get("username_lower"),
                "has_plus": r.get("has_plus"),
                "plus_until": r.get("plus_until"),
                "plus_lifetime": r.get("plus_lifetime"),
                "plus_tier": r.get("plus_tier"),
            }
            by_id[fid] = {
                "user_id": fid,
                "username": r["username"],
                "uuid": r["uuid"],
                "user_has_plus": has_plus_fn(meta),
                "user_is_owner": is_owner_fn(meta),
                "avatar_url": avatar_url_fn(
                    {"uuid": r["uuid"], "avatar_version": r.get("avatar_version") or 0}
                ),
                "skin_url": skin_url_fn(
                    {"skin_key": r.get("skin_key"), "skin_version": r.get("skin_version") or 0}
                ),
                "playtime_secs": int(r.get("playtime_secs") or 0),
                "created_at": int(r.get("created_at") or now),
                "friend_since": int(r.get("friend_since") or now),
                "presence": presence_state_fn(fid),
            }

        items: list[dict[str, Any]] = []
        ph = ",".join(["%s"] * len(friend_ids))

        # 1. New showcase builds from friends
        if filt in ("all", "build"):
            b_rows = db.query_all(
                f"""
                SELECT id, code, owner_id, name, summary, mc_version, loader,
                       avatar_version, banner_version, likes_count, created_at
                FROM showcase_builds
                WHERE owner_id IN ({ph})
                ORDER BY created_at DESC
                LIMIT 30
                """,
                tuple(friend_ids),
            )
            for b in b_rows:
                u = by_id.get(int(b["owner_id"]))
                if not u:
                    continue
                code = b["code"]
                bn_ver = int(b.get("banner_version") or 0)
                av_ver = int(b.get("avatar_version") or 0)
                img_url = (
                    f"{settings.public_base_url}/showcase/builds/{code}/banner?v={bn_ver}"
                    if bn_ver > 0
                    else (
                        f"{settings.public_base_url}/showcase/builds/{code}/avatar?v={av_ver}"
                        if av_ver > 0
                        else None
                    )
                )
                sub = f"{(b.get('loader') or '').upper()} {b.get('mc_version') or ''}".strip()
                if b.get("summary"):
                    sub = f"{sub} · {b['summary']}" if sub else b["summary"]
                items.append(
                    {
                        "id": f"build_{code}",
                        "kind": "build",
                        "username": u["username"],
                        "user_has_plus": u["user_has_plus"],
                        "user_is_owner": u["user_is_owner"],
                        "avatar_url": u["avatar_url"],
                        "skin_url": u["skin_url"],
                        "title": f"Выложил(а) сборку «{b['name']}»",
                        "subtitle": sub,
                        "image_url": img_url,
                        "build_code": code,
                        "playtime_secs": u["playtime_secs"],
                        "created_at": int(b.get("created_at") or now),
                    }
                )

        # 2. Screenshots uploaded by friends to showcase builds
        if filt in ("all", "screenshot"):
            img_rows = db.query_all(
                f"""
                SELECT i.id, i.created_at, b.code, b.name, b.owner_id
                FROM showcase_build_images i
                JOIN showcase_builds b ON b.id = i.build_id
                WHERE b.owner_id IN ({ph})
                ORDER BY i.created_at DESC
                LIMIT 30
                """,
                tuple(friend_ids),
            )
            for ir in img_rows:
                u = by_id.get(int(ir["owner_id"]))
                if not u:
                    continue
                code = ir["code"]
                iid = int(ir["id"])
                items.append(
                    {
                        "id": f"shot_{iid}",
                        "kind": "screenshot",
                        "username": u["username"],
                        "user_has_plus": u["user_has_plus"],
                        "user_is_owner": u["user_is_owner"],
                        "avatar_url": u["avatar_url"],
                        "skin_url": u["skin_url"],
                        "title": f"Добавил(а) скриншот в «{ir['name']}»",
                        "subtitle": f"Код сборки: {code}",
                        "image_url": f"{settings.public_base_url}/showcase/builds/{code}/images/{iid}",
                        "build_code": code,
                        "playtime_secs": u["playtime_secs"],
                        "created_at": int(ir.get("created_at") or now),
                    }
                )

        # 3. Achievements unlocked by friends (top 2 recent/highest per friend)
        if filt in ("all", "achievement"):
            for u in by_id.values():
                achs = build_achievements_fn(u["created_at"], u["playtime_secs"], now)
                unlocked = [a for a in achs if a.get("unlocked")]
                for idx, a in enumerate(reversed(unlocked[-2:])):
                    if a.get("category") == "tenure":
                        ts = min(now, u["created_at"] + int(a.get("target") or 0))
                    else:
                        ts = max(u["friend_since"], now - (idx + 1) * 600)
                    items.append(
                        {
                            "id": f"ach_{u['user_id']}_{a['id']}",
                            "kind": "achievement",
                            "username": u["username"],
                            "user_has_plus": u["user_has_plus"],
                            "user_is_owner": u["user_is_owner"],
                            "avatar_url": u["avatar_url"],
                            "skin_url": u["skin_url"],
                            "title": f"Достижение: {a['title']}",
                            "subtitle": str(a.get("description") or ""),
                            "image_url": None,
                            "build_code": "",
                            "playtime_secs": u["playtime_secs"],
                            "created_at": ts,
                        }
                    )

        # 4. Playtime & live game status of friends
        if filt in ("all", "playtime"):
            for u in by_id.values():
                pres = u.get("presence") or {}
                in_game = pres.get("status") == "in_game"
                hours = u["playtime_secs"] / 3600.0
                if not in_game and u["playtime_secs"] <= 0:
                    continue
                if in_game:
                    mc = pres.get("mc_version") or ""
                    srv = pres.get("server_name") or pres.get("server_host") or ""
                    title = "Сейчас в игре"
                    if srv:
                        sub = f"{srv} · всего {hours:.1f} ч"
                    elif mc:
                        sub = f"MC {mc} · всего {hours:.1f} ч"
                    else:
                        sub = f"Всего наиграно: {hours:.1f} ч"
                    ts = now
                else:
                    title = f"Наиграно {hours:.1f} ч"
                    sub = "Общее время в Minecraft через Milwhy Launcher"
                    ts = max(u["friend_since"], now - 3600)
                items.append(
                    {
                        "id": f"play_{u['user_id']}",
                        "kind": "playtime",
                        "username": u["username"],
                        "user_has_plus": u["user_has_plus"],
                        "user_is_owner": u["user_is_owner"],
                        "avatar_url": u["avatar_url"],
                        "skin_url": u["skin_url"],
                        "title": title,
                        "subtitle": sub,
                        "image_url": None,
                        "build_code": "",
                        "playtime_secs": u["playtime_secs"],
                        "created_at": ts,
                    }
                )

        items.sort(key=lambda x: int(x.get("created_at") or 0), reverse=True)
        return {"items": items[:lim], "friends_count": len(friend_rows)}

    return router
