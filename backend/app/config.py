import logging
import os
import secrets
from pathlib import Path
from urllib.parse import urlsplit

logger = logging.getLogger("milwhy.config")


def _env_bool(name: str, default: bool) -> bool:
    val = os.getenv(name)
    if val is None:
        return default
    return val.strip().lower() in ("1", "true", "yes", "on")


class Settings:
    def __init__(self) -> None:
        raw_secret = os.getenv("JWT_SECRET", "").strip()
        self.ephemeral_secret = False
        if not raw_secret:
            raw_secret = secrets.token_hex(32)
            self.ephemeral_secret = True
            logger.warning("JWT_SECRET is not set: using ephemeral secret (sessions reset on restart)")
        self.jwt_secret: str = raw_secret
        self.jwt_algo: str = "HS256"
        self.totp_enc_key: str = os.getenv("TOTP_ENC_KEY", "").strip()
        self.access_token_ttl_sec: int = int(os.getenv("ACCESS_TOKEN_TTL_SEC", "1200"))
        self.refresh_token_ttl_days: int = int(os.getenv("REFRESH_TOKEN_TTL_DAYS", "30"))

        self.database_url: str = os.getenv(
            "DATABASE_URL", "sqlite:///./data/milwhy.db"
        ).strip()

        self.public_base_url: str = os.getenv(
            "PUBLIC_BASE_URL", "http://127.0.0.1:8000"
        ).strip().rstrip("/")
        public_url = urlsplit(self.public_base_url)
        self.public_origin = (
            f"{public_url.scheme}://{public_url.netloc}"
            if public_url.scheme in ("http", "https")
            and public_url.hostname
            and not public_url.username
            and not public_url.password
            else ""
        )

        raw_origins = os.getenv(
            "CORS_ORIGINS",
            "https://milwhy.lol,https://www.milwhy.lol,"
            "https://milwhy-launcher-api.onrender.com,https://m1lwh.github.io,"
            "http://127.0.0.1:4173",
        )
        self.cors_origins: list[str] = [
            o.strip().rstrip("/") for o in raw_origins.split(",") if o.strip() and o.strip() != "*"
        ]
        if os.getenv("PUBLIC_BASE_URL") and self.public_origin and self.public_origin not in self.cors_origins:
            self.cors_origins.append(self.public_origin)
        for origin in ("https://milwhy.lol", "https://www.milwhy.lol"):
            if origin not in self.cors_origins:
                self.cors_origins.append(origin)

        self.cookie_secure: bool = _env_bool("COOKIE_SECURE", True)
        self.cookie_samesite: str = os.getenv("COOKIE_SAMESITE", "lax").strip().lower()
        if self.cookie_samesite not in ("lax", "strict", "none"):
            self.cookie_samesite = "lax"

        self.s3_endpoint_url: str = os.getenv("S3_ENDPOINT_URL", "").strip()
        self.s3_bucket: str = os.getenv("S3_BUCKET", "milwhy-skins").strip()
        self.s3_region: str = os.getenv("S3_REGION", "auto").strip()
        self.s3_access_key_id: str = os.getenv("S3_ACCESS_KEY_ID", "").strip()
        self.s3_secret_access_key: str = os.getenv("S3_SECRET_ACCESS_KEY", "").strip()
        self.s3_public_url: str = os.getenv("S3_PUBLIC_URL", "").strip().rstrip("/")

        self.local_skins_dir: Path = Path(
            os.getenv("LOCAL_SKINS_DIR", "./data/skins")
        ).resolve()

        self.admin_username: str = os.getenv("ADMIN_USERNAME", "m1lwh").strip().lower()

        self.gemini_api_key: str = os.getenv("GEMINI_API_KEY", "").strip()
        self.gemini_monitor_api_key: str = (
            os.getenv("GEMINI_MONITOR_API_KEY", "").strip() or self.gemini_api_key
        )
        self.gemini_model: str = (
            os.getenv("GEMINI_MODEL", "gemini-3.5-flash-lite").strip()
            or "gemini-3.5-flash-lite"
        )

        self.donation_alerts_token: str = os.getenv("DONATION_ALERTS_TOKEN", "").strip()
        self.donation_alerts_cache_sec: int = max(
            15, int(os.getenv("DONATION_ALERTS_CACHE_SEC", "60"))
        )

        self.discord_client_id: str = (
            os.getenv("DISCORD_CLIENT_ID", "1586680943840591964").strip()
            or "1586680943840591964"
        )
        self.discord_client_secret: str = os.getenv("DISCORD_CLIENT_SECRET", "").strip()
        self.discord_bot_token: str = os.getenv("DISCORD_BOT_TOKEN", "").strip()
        self.discord_bot_secret: str = os.getenv("DISCORD_BOT_SECRET", "").strip()
        self.discord_guild_id: str = (
            os.getenv("DISCORD_GUILD_ID", "1586314023492911237").strip()
            or "1586314023492911237"
        )
        self.discord_plus_role_id: str = (
            os.getenv("DISCORD_PLUS_ROLE_ID", "1588845375677268048").strip()
            or "1588845375677268048"
        )
        self.discord_redirect_uri: str = (
            os.getenv("DISCORD_REDIRECT_URI", "").strip()
            or f"{self.public_base_url}/discord/link/callback"
        )
        self.discord_bot_invite_url: str = os.getenv("DISCORD_BOT_INVITE_URL", "").strip()


settings = Settings()
