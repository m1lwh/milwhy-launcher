import time
from dataclasses import dataclass, asdict
from typing import Any

from fastapi import WebSocket

from .db import db
from .security import validate_public_server


@dataclass
class PresenceState:
    status: str = "offline"
    is_public_server: bool = False
    mc_version: str | None = None
    server_host: str | None = None
    server_port: int | None = None
    server_name: str | None = None
    updated_at: int = 0

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


class PresenceHub:
    def __init__(self) -> None:
        self._sockets: dict[int, set[WebSocket]] = {}
        self._states: dict[int, PresenceState] = {}

    def get_state(self, user_id: int) -> dict[str, Any]:
        st = self._states.get(user_id)
        if st is None:
            return PresenceState().to_dict()
        return st.to_dict()

    def _accepted_friend_ids(self, user_id: int) -> list[int]:
        rows = db.query_all(
            """
            SELECT CASE WHEN requester_id = %s THEN target_id ELSE requester_id END AS fid
            FROM friendships
            WHERE status = 'accepted' AND (requester_id = %s OR target_id = %s)
            """,
            (user_id, user_id, user_id),
        )
        return [int(r["fid"]) for r in rows]

    async def connect(self, user_id: int, ws: WebSocket) -> None:
        await ws.accept()
        self._sockets.setdefault(user_id, set()).add(ws)
        if user_id not in self._states or self._states[user_id].status == "offline":
            self._states[user_id] = PresenceState(
                status="online", updated_at=int(time.time())
            )
            await self.broadcast_to_friends(user_id)

    async def disconnect(self, user_id: int, ws: WebSocket) -> None:
        conns = self._sockets.get(user_id)
        if conns is not None:
            conns.discard(ws)
            if not conns:
                del self._sockets[user_id]
                self._states[user_id] = PresenceState(
                    status="offline", updated_at=int(time.time())
                )
                await self.broadcast_to_friends(user_id)

    async def update_presence(self, user_id: int, payload: dict[str, Any]) -> PresenceState:
        raw_status = str(payload.get("status", "online")).strip().lower()
        if raw_status not in ("online", "in_game", "offline"):
            raw_status = "online"

        is_pub = False
        host = None
        port = None
        mc_ver = None
        server_name = None

        if raw_status == "in_game":
            req_pub = bool(payload.get("is_public_server", False))
            raw_ver = payload.get("mc_version")
            if req_pub:
                is_pub, host, port, mc_ver, server_name = validate_public_server(
                    payload.get("server_host"),
                    payload.get("server_port"),
                    raw_ver,
                    payload.get("server_name"),
                )
            elif raw_ver:
                mc_ver = str(raw_ver).strip()[:40] or None

        st = PresenceState(
            status=raw_status,
            is_public_server=is_pub,
            mc_version=mc_ver,
            server_host=host,
            server_port=port,
            server_name=server_name,
            updated_at=int(time.time()),
        )
        self._states[user_id] = st
        await self.broadcast_to_friends(user_id)
        return st

    async def broadcast_to_friends(self, user_id: int) -> None:
        user_row = db.query_one(
            "SELECT id, uuid, username FROM users WHERE id = %s", (user_id,)
        )
        if not user_row:
            return
        msg = {
            "type": "presence",
            "user_id": user_row["id"],
            "uuid": user_row["uuid"],
            "username": user_row["username"],
            "presence": self.get_state(user_id),
        }
        for fid in self._accepted_friend_ids(user_id):
            conns = self._sockets.get(fid)
            if not conns:
                continue
            dead: list[WebSocket] = []
            for sock in list(conns):
                try:
                    await sock.send_json(msg)
                except Exception:
                    dead.append(sock)
            for sock in dead:
                conns.discard(sock)


presence_hub = PresenceHub()
