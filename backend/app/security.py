import hashlib
import ipaddress
import re
import secrets
import threading
import time
import uuid
from collections import deque
from typing import Any

import jwt
from argon2 import PasswordHasher
from argon2.exceptions import VerifyMismatchError, InvalidHashError

from .config import settings

USERNAME_RE = re.compile(r"^[A-Za-z0-9_]{3,16}$")
HOST_RE = re.compile(r"^[A-Za-z0-9.-]{1,253}$")
MC_VER_RE = re.compile(r"^[A-Za-z0-9._+-]{1,40}$")

_hasher = PasswordHasher(time_cost=2, memory_cost=65536, parallelism=2)


def hash_password(password: str) -> str:
    return _hasher.hash(password)


def verify_password(password: str, stored_hash: str) -> bool:
    try:
        return _hasher.verify(stored_hash, password)
    except (VerifyMismatchError, InvalidHashError):
        return False


def validate_username(username: str) -> str | None:
    u = username.strip()
    if not USERNAME_RE.fullmatch(u):
        return "Логин должен содержать 3-16 символов: латиница, цифры или _"
    return None


def validate_password(password: str) -> str | None:
    if len(password) < 8:
        return "Пароль должен быть не короче 8 символов"
    if len(password) > 128:
        return "Пароль слишком длинный"
    has_letter = any(c.isalpha() for c in password)
    has_digit = any(c.isdigit() for c in password)
    if not (has_letter and has_digit):
        return "Пароль должен содержать хотя бы одну букву и одну цифру"
    return None


def make_user_uuid(username_lower: str) -> str:
    ns = uuid.UUID("6f7a9d3c-58b1-4e72-9c1d-4d62a174f88c")
    return uuid.uuid5(ns, f"milwhy:{username_lower}").hex


def create_access_token(
    user_id: int,
    user_uuid: str,
    username: str,
    token_version: int = 0,
    session_family: str | None = None,
) -> str:
    now = int(time.time())
    payload: dict[str, Any] = {
        "sub": str(user_id),
        "uuid": user_uuid,
        "username": username,
        "tv": int(token_version),
        "iat": now,
        "exp": now + settings.access_token_ttl_sec,
        "typ": "access",
    }
    if session_family:
        payload["sid"] = str(session_family)
    return jwt.encode(payload, settings.jwt_secret, algorithm=settings.jwt_algo)


def decode_access_token(token: str) -> dict[str, Any] | None:
    try:
        payload = jwt.decode(
            token,
            settings.jwt_secret,
            algorithms=[settings.jwt_algo],
            options={"require": ["sub", "exp", "typ"]},
        )
        if payload.get("typ") != "access":
            return None
        return payload
    except jwt.PyJWTError:
        return None


def generate_refresh_token() -> str:
    return secrets.token_urlsafe(48)


def hash_refresh_token(raw_token: str) -> str:
    return hashlib.sha256(raw_token.encode("utf-8")).hexdigest()


class SlidingRateLimiter:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._hits: dict[str, deque[float]] = {}

    def allow(self, key: str, limit: int, window_sec: float) -> bool:
        now = time.monotonic()
        cutoff = now - window_sec
        with self._lock:
            q = self._hits.get(key)
            if q is None:
                q = deque()
                self._hits[key] = q
            while q and q[0] <= cutoff:
                q.popleft()
            if len(q) >= limit:
                return False
            q.append(now)
            if len(self._hits) > 10000:
                stale = [k for k, v in self._hits.items() if not v or v[-1] <= cutoff]
                for k in stale:
                    del self._hits[k]
            return True


rate_limiter = SlidingRateLimiter()


def is_forbidden_server_host(raw_host: str) -> bool:
    host = raw_host.strip().lower().strip("[]")
    if not host:
        return True
    if host == "localhost" or host.endswith(".localhost") or host.endswith(".local"):
        return True
    if not HOST_RE.fullmatch(host) and ":" not in host:
        return True
    try:
        ip = ipaddress.ip_address(host)
        if (
            ip.is_private
            or ip.is_loopback
            or ip.is_link_local
            or ip.is_multicast
            or ip.is_reserved
            or ip.is_unspecified
        ):
            return True
        return False
    except ValueError:
        if "." not in host:
            return True
        return False


def validate_public_server(
    host: str | None, port: int | None, mc_version: str | None, server_name: str | None
) -> tuple[bool, str | None, int | None, str | None, str | None]:
    if not host:
        return False, None, None, None, None
    clean_host = host.strip()
    if is_forbidden_server_host(clean_host):
        return False, None, None, None, None
    clean_port = int(port) if port is not None else 25565
    if clean_port < 1 or clean_port > 65535:
        return False, None, None, None, None
    clean_ver = (mc_version or "").strip() or None
    if clean_ver and not MC_VER_RE.fullmatch(clean_ver):
        clean_ver = None
    clean_name = (server_name or "").strip()[:64] or None
    return True, clean_host, clean_port, clean_ver, clean_name
