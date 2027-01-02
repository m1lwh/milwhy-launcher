import time
from typing import Any, Callable

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from .db import db
from .security import rate_limiter, validate_public_server

ALLOWED_LOBBY_STATUSES = ("gathering", "voting", "ready", "in_game")


class DmSendBody(BaseModel):
    body: str = Field(min_length=1, max_length=1000)


class LobbyCreateBody(BaseModel):
    name: str = Field(min_length=2, max_length=64)
    mc_version: str = Field(default="", max_length=40)
    loader: str = Field(default="", max_length=24)


class LobbyInviteBody(BaseModel):
    username: str = Field(min_length=1, max_length=64)


class LobbyReadyBody(BaseModel):
    ready: bool


class LobbyServerBody(BaseModel):
    name: str = Field(default="", max_length=64)
    host: str = Field(min_length=1, max_length=255)
    port: int = Field(default=25565, ge=1, le=65535)


class LobbyVoteBody(BaseModel):
    server_id: int


class LobbyStatusBody(BaseModel):
    status: str = Field(min_length=1, max_length=24)


def build_social_router(
    current_user_dep: Callable[..., dict[str, Any]],
    find_user_fn: Callable[[str], dict[str, Any] | None],
    is_owner_fn: Callable[[dict[str, Any]], bool],
    has_plus_fn: Callable[[dict[str, Any]], bool],
    relationship_fn: Callable[[int, int], str],
    avatar_url_fn: Callable[[dict[str, Any]], str | None],
    skin_url_fn: Callable[[dict[str, Any]], str | None],
    presence_state_fn: Callable[[int], dict[str, Any]],
) -> APIRouter:
    router = APIRouter(tags=["social"])

    def _user_meta(row: dict[str, Any], prefix: str = "") -> dict[str, Any]:
        meta = {
            "username_lower": row.get(f"{prefix}username_lower"),
            "has_plus": row.get(f"{prefix}has_plus"),
            "plus_until": row.get(f"{prefix}plus_until"),
            "plus_lifetime": row.get(f"{prefix}plus_lifetime"),
            "plus_tier": row.get(f"{prefix}plus_tier"),
        }
        return {
            "has_plus": has_plus_fn(meta),
            "is_owner": is_owner_fn(meta),
        }

    # --- Direct Messages (with offline delivery & read receipts) ---

    @router.get("/dm/unread")
    def dm_unread_count(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        row = db.query_one(
            "SELECT COUNT(*) AS cnt FROM direct_messages WHERE recipient_id = %s AND read_at IS NULL",
            (uid,),
        )
        return {"unread_total": int((row or {}).get("cnt") or 0)}

    @router.get("/dm/conversations")
    def list_dm_conversations(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        friend_rows = db.query_all(
            """
            SELECT u.id, u.uuid, u.username, u.username_lower,
                   u.skin_key, u.skin_version, u.avatar_version,
                   u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier
            FROM friendships f
            JOIN users u ON u.id = CASE WHEN f.requester_id = %s THEN f.target_id ELSE f.requester_id END
            WHERE f.status = 'accepted' AND (f.requester_id = %s OR f.target_id = %s)
            ORDER BY u.username_lower ASC
            """,
            (uid, uid, uid),
        )
        convs: list[dict[str, Any]] = []
        total_unread = 0
        for r in friend_rows:
            fid = int(r["id"])
            last = db.query_one(
                """
                SELECT body, sender_id, created_at
                FROM direct_messages
                WHERE (sender_id = %s AND recipient_id = %s)
                   OR (sender_id = %s AND recipient_id = %s)
                ORDER BY id DESC
                LIMIT 1
                """,
                (uid, fid, fid, uid),
            )
            unr = db.query_one(
                "SELECT COUNT(*) AS cnt FROM direct_messages WHERE sender_id = %s AND recipient_id = %s AND read_at IS NULL",
                (fid, uid),
            )
            unread_cnt = int((unr or {}).get("cnt") or 0)
            total_unread += unread_cnt
            flags = _user_meta(r)
            convs.append(
                {
                    "user_id": fid,
                    "uuid": r["uuid"],
                    "username": r["username"],
                    "has_plus": flags["has_plus"],
                    "is_owner": flags["is_owner"],
                    "avatar_url": avatar_url_fn(
                        {"uuid": r["uuid"], "avatar_version": r.get("avatar_version") or 0}
                    ),
                    "skin_url": skin_url_fn(
                        {"skin_key": r.get("skin_key"), "skin_version": r.get("skin_version") or 0}
                    ),
                    "presence": presence_state_fn(fid),
                    "last_message": (last.get("body") or "")[:90] if last else "",
                    "last_from_me": bool(last and int(last["sender_id"]) == uid),
                    "last_at": int(last["created_at"]) if last else 0,
                    "unread_count": unread_cnt,
                }
            )
        convs.sort(key=lambda x: (x["unread_count"] > 0, x["last_at"]), reverse=True)
        return {"conversations": convs, "unread_total": total_unread}

    @router.get("/dm/{username}")
    def get_dm_messages(
        username: str,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        peer = find_user_fn(username)
        if not peer:
            raise HTTPException(status_code=404, detail="Пользователь не найден")
        pid = int(peer["id"])
        if uid == pid:
            raise HTTPException(status_code=400, detail="Нельзя открыть чат с самим собой")
        if relationship_fn(uid, pid) != "friends" and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Личные сообщения доступны только друзьям")
        now = int(time.time())
        # Deliver/mark read any messages waiting from this friend
        db.execute(
            "UPDATE direct_messages SET read_at = %s WHERE sender_id = %s AND recipient_id = %s AND read_at IS NULL",
            (now, pid, uid),
        )
        rows = db.query_all(
            """
            SELECT id, sender_id, recipient_id, body, created_at, read_at
            FROM direct_messages
            WHERE (sender_id = %s AND recipient_id = %s)
               OR (sender_id = %s AND recipient_id = %s)
            ORDER BY id ASC
            LIMIT 120
            """,
            (uid, pid, pid, uid),
        )
        flags = _user_meta(peer)
        return {
            "peer": peer["username"],
            "peer_has_plus": flags["has_plus"],
            "peer_is_owner": flags["is_owner"],
            "messages": [
                {
                    "id": int(r["id"]),
                    "sender_id": int(r["sender_id"]),
                    "from_me": int(r["sender_id"]) == uid,
                    "sender_name": user["username"] if int(r["sender_id"]) == uid else peer["username"],
                    "body": r["body"],
                    "created_at": int(r["created_at"] or 0),
                    "delivered": r.get("read_at") is not None,
                }
                for r in rows
            ],
        }

    @router.post("/dm/{username}", status_code=201)
    def send_dm_message(
        username: str,
        body: DmSendBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        if not rate_limiter.allow(f"dm:u:{uid}", 25, 60):
            raise HTTPException(status_code=429, detail="Слишком много сообщений, подождите немного")
        peer = find_user_fn(username)
        if not peer:
            raise HTTPException(status_code=404, detail="Пользователь не найден")
        pid = int(peer["id"])
        if uid == pid:
            raise HTTPException(status_code=400, detail="Нельзя отправить сообщение себе")
        if relationship_fn(uid, pid) != "friends" and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Писать можно только друзьям")
        text = body.body.strip()
        if not text:
            raise HTTPException(status_code=400, detail="Сообщение пустое")
        now = int(time.time())
        db.execute(
            "INSERT INTO direct_messages (sender_id, recipient_id, body, created_at) VALUES (%s, %s, %s, %s)",
            (uid, pid, text[:1000], now),
        )
        return get_dm_messages(peer["username"], user)

    @router.delete("/dm/messages/{msg_id}")
    def delete_dm_message(
        msg_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        row = db.query_one("SELECT id, sender_id FROM direct_messages WHERE id = %s", (msg_id,))
        if not row:
            raise HTTPException(status_code=404, detail="Сообщение не найдено")
        if int(row["sender_id"]) != uid and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Нельзя удалить чужое сообщение")
        db.execute("DELETE FROM direct_messages WHERE id = %s", (msg_id,))
        return {"ok": True}

    # --- Game Lobbies (invites, server voting, overall status, ready check) ---

    def _serialize_lobby(row: dict[str, Any], viewer_id: int) -> dict[str, Any]:
        lid = int(row["id"])
        members_rows = db.query_all(
            """
            SELECT m.user_id, m.role, m.ready, u.username, u.username_lower,
                   u.has_plus, u.plus_until, u.plus_lifetime, u.plus_tier
            FROM game_lobby_members m
            JOIN users u ON u.id = m.user_id
            WHERE m.lobby_id = %s
            ORDER BY CASE WHEN m.role = 'owner' THEN 0 ELSE 1 END, u.username_lower ASC
            """,
            (lid,),
        )
        srv_rows = db.query_all(
            """
            SELECT s.id, s.name, s.host, s.port, s.proposed_by, u.username AS proposed_name
            FROM game_lobby_servers s
            JOIN users u ON u.id = s.proposed_by
            WHERE s.lobby_id = %s
            ORDER BY s.id ASC
            """,
            (lid,),
        )
        vote_rows = db.query_all(
            "SELECT server_id, user_id FROM game_lobby_votes WHERE lobby_id = %s",
            (lid,),
        )
        votes_by_srv: dict[int, int] = {}
        my_vote: int | None = None
        for v in vote_rows:
            sid = int(v["server_id"])
            votes_by_srv[sid] = votes_by_srv.get(sid, 0) + 1
            if int(v["user_id"]) == viewer_id:
                my_vote = sid

        members = []
        ready_count = 0
        my_ready = False
        for mr in members_rows:
            is_r = bool(int(mr.get("ready") or 0))
            if is_r:
                ready_count += 1
            if int(mr["user_id"]) == viewer_id:
                my_ready = is_r
            flags = _user_meta(mr)
            members.append(
                {
                    "user_id": int(mr["user_id"]),
                    "username": mr["username"],
                    "role": mr.get("role") or "member",
                    "ready": is_r,
                    "has_plus": flags["has_plus"],
                    "is_owner": flags["is_owner"],
                    "presence": presence_state_fn(int(mr["user_id"])),
                }
            )
        servers = []
        for sr in srv_rows:
            sid = int(sr["id"])
            servers.append(
                {
                    "id": sid,
                    "name": sr["name"],
                    "host": sr["host"],
                    "port": int(sr["port"]),
                    "proposed_by": sr["proposed_name"],
                    "votes": votes_by_srv.get(sid, 0),
                    "voted_by_me": my_vote == sid,
                }
            )
        servers.sort(key=lambda x: (-x["votes"], x["id"]))
        return {
            "id": lid,
            "owner_id": int(row["owner_id"]),
            "name": row["name"],
            "mc_version": row.get("mc_version") or "",
            "loader": row.get("loader") or "",
            "status": row.get("status") or "gathering",
            "is_owner": int(row["owner_id"]) == viewer_id,
            "my_ready": my_ready,
            "ready_count": ready_count,
            "members_count": len(members),
            "members": members,
            "servers": servers,
            "created_at": int(row.get("created_at") or 0),
        }

    def _require_lobby_member(lobby_id: int, uid: int) -> dict[str, Any]:
        lobby = db.query_one("SELECT * FROM game_lobbies WHERE id = %s", (lobby_id,))
        if not lobby:
            raise HTTPException(status_code=404, detail="Комната не найдена")
        mem = db.query_one(
            "SELECT 1 AS ok FROM game_lobby_members WHERE lobby_id = %s AND user_id = %s",
            (lobby_id, uid),
        )
        if not mem:
            raise HTTPException(status_code=403, detail="Вы не участник этой комнаты")
        return lobby

    @router.get("/lobbies")
    def list_lobbies(user: dict[str, Any] = Depends(current_user_dep)) -> dict[str, Any]:
        uid = int(user["id"])
        rows = db.query_all(
            """
            SELECT l.*
            FROM game_lobbies l
            JOIN game_lobby_members m ON m.lobby_id = l.id
            WHERE m.user_id = %s
            ORDER BY l.updated_at DESC, l.id DESC
            LIMIT 25
            """,
            (uid,),
        )
        return {"lobbies": [_serialize_lobby(r, uid) for r in rows]}

    @router.post("/lobbies", status_code=201)
    def create_lobby(
        body: LobbyCreateBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        if not rate_limiter.allow(f"lobby_create:u:{uid}", 10, 300):
            raise HTTPException(status_code=429, detail="Слишком много комнат, подождите")
        cnt_row = db.query_one("SELECT COUNT(*) AS cnt FROM game_lobbies WHERE owner_id = %s", (uid,))
        if int((cnt_row or {}).get("cnt") or 0) >= 8:
            raise HTTPException(status_code=400, detail="Максимум 8 активных комнат для игры")
        name = body.name.strip()[:64]
        if len(name) < 2:
            raise HTTPException(status_code=400, detail="Название комнаты слишком короткое")
        now = int(time.time())
        db.execute(
            "INSERT INTO game_lobbies (owner_id, name, mc_version, loader, status, created_at, updated_at) VALUES (%s, %s, %s, %s, 'gathering', %s, %s)",
            (uid, name, body.mc_version.strip()[:40], body.loader.strip()[:24], now, now),
        )
        created = db.query_one(
            "SELECT * FROM game_lobbies WHERE owner_id = %s ORDER BY id DESC LIMIT 1",
            (uid,),
        )
        assert created is not None
        db.execute(
            "INSERT INTO game_lobby_members (lobby_id, user_id, role, ready, joined_at) VALUES (%s, %s, 'owner', 0, %s)",
            (int(created["id"]), uid, now),
        )
        return {"lobby": _serialize_lobby(created, uid)}

    @router.post("/lobbies/{lobby_id}/invite")
    def invite_to_lobby(
        lobby_id: int,
        body: LobbyInviteBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        target = find_user_fn(body.username)
        if not target:
            raise HTTPException(status_code=404, detail="Друг не найден")
        tid = int(target["id"])
        if tid == uid:
            raise HTTPException(status_code=400, detail="Вы уже в комнате")
        if relationship_fn(uid, tid) != "friends" and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Приглашать можно только друзей")
        exists = db.query_one(
            "SELECT 1 AS ok FROM game_lobby_members WHERE lobby_id = %s AND user_id = %s",
            (lobby_id, tid),
        )
        if not exists:
            now = int(time.time())
            db.execute(
                "INSERT INTO game_lobby_members (lobby_id, user_id, role, ready, joined_at) VALUES (%s, %s, 'member', 0, %s)",
                (lobby_id, tid, now),
            )
            db.execute("UPDATE game_lobbies SET updated_at = %s WHERE id = %s", (now, lobby_id))
        return {"lobby": _serialize_lobby(lobby, uid)}

    @router.post("/lobbies/{lobby_id}/ready")
    def set_lobby_ready(
        lobby_id: int,
        body: LobbyReadyBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        now = int(time.time())
        db.execute(
            "UPDATE game_lobby_members SET ready = %s WHERE lobby_id = %s AND user_id = %s",
            (1 if body.ready else 0, lobby_id, uid),
        )
        db.execute("UPDATE game_lobbies SET updated_at = %s WHERE id = %s", (now, lobby_id))
        return {"lobby": _serialize_lobby(lobby, uid)}

    @router.post("/lobbies/{lobby_id}/servers")
    def add_lobby_server(
        lobby_id: int,
        body: LobbyServerBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        raw_host = body.host.strip()
        port = int(body.port)
        if ":" in raw_host and port == 25565:
            h, ps = raw_host.rsplit(":", 1)
            try:
                port = int(ps)
                raw_host = h
            except ValueError:
                pass
        ok, clean_host, clean_port, _, clean_name = validate_public_server(
            raw_host, port, None, body.name or raw_host
        )
        if not ok or not clean_host or not clean_port:
            raise HTTPException(status_code=400, detail="Укажите публичный адрес сервера")
        cnt = db.query_one("SELECT COUNT(*) AS cnt FROM game_lobby_servers WHERE lobby_id = %s", (lobby_id,))
        if int((cnt or {}).get("cnt") or 0) >= 8:
            raise HTTPException(status_code=400, detail="Максимум 8 серверов на голосование")
        now = int(time.time())
        db.execute(
            "INSERT INTO game_lobby_servers (lobby_id, proposed_by, name, host, port, created_at) VALUES (%s, %s, %s, %s, %s, %s)",
            (lobby_id, uid, clean_name or clean_host, clean_host, clean_port, now),
        )
        db.execute("UPDATE game_lobbies SET updated_at = %s WHERE id = %s", (now, lobby_id))
        return {"lobby": _serialize_lobby(lobby, uid)}

    @router.post("/lobbies/{lobby_id}/vote")
    def vote_lobby_server(
        lobby_id: int,
        body: LobbyVoteBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        srv = db.query_one(
            "SELECT id FROM game_lobby_servers WHERE id = %s AND lobby_id = %s",
            (body.server_id, lobby_id),
        )
        if not srv:
            raise HTTPException(status_code=404, detail="Сервер не найден в этой комнате")
        now = int(time.time())
        db.execute(
            "DELETE FROM game_lobby_votes WHERE lobby_id = %s AND user_id = %s",
            (lobby_id, uid),
        )
        db.execute(
            "INSERT INTO game_lobby_votes (lobby_id, server_id, user_id, created_at) VALUES (%s, %s, %s, %s)",
            (lobby_id, body.server_id, uid, now),
        )
        db.execute("UPDATE game_lobbies SET updated_at = %s WHERE id = %s", (now, lobby_id))
        return {"lobby": _serialize_lobby(lobby, uid)}

    @router.post("/lobbies/{lobby_id}/status")
    def set_lobby_status(
        lobby_id: int,
        body: LobbyStatusBody,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        if int(lobby["owner_id"]) != uid and not is_owner_fn(user):
            raise HTTPException(status_code=403, detail="Только создатель меняет статус комнаты")
        st = body.status.strip().lower()
        if st not in ALLOWED_LOBBY_STATUSES:
            raise HTTPException(status_code=400, detail="Недопустимый статус комнаты")
        db.execute(
            "UPDATE game_lobbies SET status = %s, updated_at = %s WHERE id = %s",
            (st, int(time.time()), lobby_id),
        )
        updated = db.query_one("SELECT * FROM game_lobbies WHERE id = %s", (lobby_id,)) or lobby
        return {"lobby": _serialize_lobby(updated, uid)}

    @router.delete("/lobbies/{lobby_id}")
    def delete_or_leave_lobby(
        lobby_id: int,
        user: dict[str, Any] = Depends(current_user_dep),
    ) -> dict[str, Any]:
        uid = int(user["id"])
        lobby = _require_lobby_member(lobby_id, uid)
        if int(lobby["owner_id"]) == uid or is_owner_fn(user):
            db.execute("DELETE FROM game_lobbies WHERE id = %s", (lobby_id,))
        else:
            db.execute(
                "DELETE FROM game_lobby_votes WHERE lobby_id = %s AND user_id = %s",
                (lobby_id, uid),
            )
            db.execute(
                "DELETE FROM game_lobby_members WHERE lobby_id = %s AND user_id = %s",
                (lobby_id, uid),
            )
        return {"ok": True}

    return router
