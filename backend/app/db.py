import sqlite3
import threading
import time
from contextlib import contextmanager
from pathlib import Path
from typing import Any, Iterator

from .config import settings

try:
    import psycopg
    from psycopg.rows import dict_row
except ImportError:
    psycopg = None
    dict_row = None


_EXTRA_USER_COLUMNS = [
    ("profile_status", "TEXT NOT NULL DEFAULT ''"),
    ("profile_bio", "TEXT NOT NULL DEFAULT ''"),
    ("profile_visibility", "TEXT NOT NULL DEFAULT 'public'"),
    ("allow_friend_requests", "INTEGER NOT NULL DEFAULT 1"),
    ("avatar_png", "BYTEA"),
    ("avatar_pending_png", "BYTEA"),
    ("avatar_status", "TEXT NOT NULL DEFAULT ''"),
    ("avatar_version", "INTEGER NOT NULL DEFAULT 0"),
    ("avatar_pending_at", "INTEGER"),
    ("cover_png", "BYTEA"),
    ("cover_pending_png", "BYTEA"),
    ("cover_status", "TEXT NOT NULL DEFAULT ''"),
    ("cover_version", "INTEGER NOT NULL DEFAULT 0"),
    ("cover_pending_at", "INTEGER"),
    ("token_version", "INTEGER NOT NULL DEFAULT 0"),
    ("cape_gif", "BYTEA"),
    ("playtime_secs", "BIGINT NOT NULL DEFAULT 0"),
    ("discord_user_id", "TEXT"),
    ("discord_username", "TEXT NOT NULL DEFAULT ''"),
    ("discord_linked_at", "INTEGER"),
    ("totp_secret", "TEXT NOT NULL DEFAULT ''"),
    ("totp_pending_secret", "TEXT NOT NULL DEFAULT ''"),
    ("totp_enabled", "INTEGER NOT NULL DEFAULT 0"),
    ("totp_last_step", "BIGINT NOT NULL DEFAULT 0"),
    ("recovery_codes_json", "TEXT NOT NULL DEFAULT '[]'"),
]


class Database:
    def __init__(self, url: str) -> None:
        self.url = url
        self.is_postgres = url.startswith("postgres://") or url.startswith("postgresql://")
        self._sqlite_lock = threading.RLock()
        if not self.is_postgres:
            path_str = url.removeprefix("sqlite:///")
            self.sqlite_path = Path(path_str).resolve()
            self.sqlite_path.parent.mkdir(parents=True, exist_ok=True)
        else:
            if psycopg is None:
                raise RuntimeError("psycopg is required for PostgreSQL DATABASE_URL")
            if url.startswith("postgres://"):
                self.url = "postgresql://" + url.removeprefix("postgres://")

    @contextmanager
    def connect(self) -> Iterator[Any]:
        if self.is_postgres:
            conn = psycopg.connect(self.url, row_factory=dict_row)
            try:
                yield conn
                conn.commit()
            except Exception:
                conn.rollback()
                raise
            finally:
                conn.close()
        else:
            with self._sqlite_lock:
                conn = sqlite3.connect(str(self.sqlite_path), timeout=15)
                conn.row_factory = sqlite3.Row
                conn.execute("PRAGMA foreign_keys = ON")
                try:
                    yield conn
                    conn.commit()
                except Exception:
                    conn.rollback()
                    raise
                finally:
                    conn.close()

    def _sql(self, query: str) -> str:
        return query if self.is_postgres else query.replace("%s", "?")

    def query_one(self, query: str, params: tuple[Any, ...] = ()) -> dict[str, Any] | None:
        q = self._sql(query)
        with self.connect() as conn:
            cur = conn.execute(q, params)
            row = cur.fetchone()
            return dict(row) if row is not None else None

    def query_all(self, query: str, params: tuple[Any, ...] = ()) -> list[dict[str, Any]]:
        q = self._sql(query)
        with self.connect() as conn:
            cur = conn.execute(q, params)
            return [dict(r) for r in cur.fetchall()]

    def execute(self, query: str, params: tuple[Any, ...] = ()) -> int:
        q = self._sql(query)
        with self.connect() as conn:
            cur = conn.execute(q, params)
            return int(cur.rowcount or 0)

    def init_schema(self) -> None:
        id_col = "BIGSERIAL PRIMARY KEY" if self.is_postgres else "INTEGER PRIMARY KEY AUTOINCREMENT"
        statements = [
            f"""
            CREATE TABLE IF NOT EXISTS users (
                id {id_col},
                uuid TEXT NOT NULL UNIQUE,
                username TEXT NOT NULL,
                username_lower TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                skin_key TEXT,
                skin_model TEXT NOT NULL DEFAULT 'classic',
                skin_version INTEGER NOT NULL DEFAULT 0,
                skin_png BYTEA,
                cape_key TEXT,
                cape_version INTEGER NOT NULL DEFAULT 0,
                cape_png BYTEA,
                cape_gif BYTEA,
                ad_free INTEGER NOT NULL DEFAULT 0,
                ad_free_at INTEGER,
                profile_status TEXT NOT NULL DEFAULT '',
                profile_bio TEXT NOT NULL DEFAULT '',
                profile_visibility TEXT NOT NULL DEFAULT 'public',
                allow_friend_requests INTEGER NOT NULL DEFAULT 1,
                avatar_png BYTEA,
                avatar_pending_png BYTEA,
                avatar_status TEXT NOT NULL DEFAULT '',
                avatar_version INTEGER NOT NULL DEFAULT 0,
                avatar_pending_at INTEGER,
                cover_png BYTEA,
                cover_pending_png BYTEA,
                cover_status TEXT NOT NULL DEFAULT '',
                cover_version INTEGER NOT NULL DEFAULT 0,
                cover_pending_at INTEGER,
                token_version INTEGER NOT NULL DEFAULT 0,
                playtime_secs BIGINT NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            )
            """.replace("BYTEA", "BYTEA" if self.is_postgres else "BLOB"),
            f"""
            CREATE TABLE IF NOT EXISTS payments (
                id {id_col},
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                provider TEXT NOT NULL,
                provider_payment_id TEXT NOT NULL UNIQUE,
                amount_rub INTEGER NOT NULL,
                status TEXT NOT NULL,
                confirmation_url TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS refresh_tokens (
                id {id_col},
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                family_id TEXT NOT NULL,
                token_hash TEXT NOT NULL UNIQUE,
                expires_at INTEGER NOT NULL,
                revoked_at INTEGER,
                user_agent TEXT NOT NULL DEFAULT '',
                ip_masked TEXT NOT NULL DEFAULT '',
                last_used_at INTEGER,
                created_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS login_events (
                id {id_col},
                user_id INTEGER,
                username_lower TEXT NOT NULL DEFAULT '',
                ip_masked TEXT NOT NULL DEFAULT '',
                user_agent TEXT NOT NULL DEFAULT '',
                success INTEGER NOT NULL DEFAULT 0,
                reason TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS discord_link_codes (
                code TEXT PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                expires_at INTEGER NOT NULL,
                created_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS service_incidents (
                id {id_col},
                service_name TEXT NOT NULL,
                severity TEXT NOT NULL DEFAULT 'info',
                title TEXT NOT NULL,
                message TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'investigating',
                created_at INTEGER NOT NULL,
                resolved_at INTEGER
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS web_builds (
                id {id_col},
                code TEXT NOT NULL UNIQUE,
                owner_id INTEGER,
                owner_name TEXT NOT NULL DEFAULT 'Гость',
                name TEXT NOT NULL,
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                loader_version TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL,
                uses INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS friendships (
                id {id_col},
                requester_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                target_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                status TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                UNIQUE (requester_id, target_id)
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS server_settings (
                name TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS user_sync (
                user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
                theme_json TEXT NOT NULL DEFAULT '{}',
                settings_json TEXT NOT NULL DEFAULT '{}',
                updated_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS shared_builds (
                id {id_col},
                code TEXT NOT NULL UNIQUE,
                owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                owner_name TEXT NOT NULL,
                name TEXT NOT NULL,
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL,
                uses INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS showcase_builds (
                id {id_col},
                code TEXT NOT NULL UNIQUE,
                owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                owner_name TEXT NOT NULL,
                name TEXT NOT NULL,
                summary TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                loader_version TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL,
                mod_count INTEGER NOT NULL DEFAULT 0,
                avatar_data BYTEA,
                avatar_mime TEXT NOT NULL DEFAULT '',
                avatar_version INTEGER NOT NULL DEFAULT 0,
                banner_data BYTEA,
                banner_mime TEXT NOT NULL DEFAULT '',
                banner_version INTEGER NOT NULL DEFAULT 0,
                likes_count INTEGER NOT NULL DEFAULT 0,
                installs_count INTEGER NOT NULL DEFAULT 0,
                comments_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            )
            """.replace("BYTEA", "BYTEA" if self.is_postgres else "BLOB"),
            f"""
            CREATE TABLE IF NOT EXISTS showcase_build_images (
                id {id_col},
                build_id INTEGER NOT NULL REFERENCES showcase_builds(id) ON DELETE CASCADE,
                image_data BYTEA NOT NULL,
                mime TEXT NOT NULL DEFAULT 'image/jpeg',
                position INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            )
            """.replace("BYTEA", "BYTEA" if self.is_postgres else "BLOB"),
            """
            CREATE TABLE IF NOT EXISTS showcase_build_likes (
                build_id INTEGER NOT NULL REFERENCES showcase_builds(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (build_id, user_id)
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS showcase_build_comments (
                id {id_col},
                build_id INTEGER NOT NULL REFERENCES showcase_builds(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                body TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'visible',
                created_at INTEGER NOT NULL
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS user_follows (
                follower_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                target_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (follower_id, target_id)
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS coop_rooms (
                id {id_col},
                code TEXT NOT NULL UNIQUE,
                owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                owner_name TEXT NOT NULL,
                build_name TEXT NOT NULL DEFAULT '',
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                address TEXT NOT NULL DEFAULT '',
                friends_only INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS direct_messages (
                id {id_col},
                sender_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                recipient_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                body TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                read_at INTEGER
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS game_lobbies (
                id {id_col},
                owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'gathering',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS game_lobby_members (
                lobby_id INTEGER NOT NULL REFERENCES game_lobbies(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                role TEXT NOT NULL DEFAULT 'member',
                ready INTEGER NOT NULL DEFAULT 0,
                joined_at INTEGER NOT NULL,
                PRIMARY KEY (lobby_id, user_id)
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS game_lobby_servers (
                id {id_col},
                lobby_id INTEGER NOT NULL REFERENCES game_lobbies(id) ON DELETE CASCADE,
                proposed_by INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                host TEXT NOT NULL,
                port INTEGER NOT NULL DEFAULT 25565,
                created_at INTEGER NOT NULL
            )
            """,
            """
            CREATE TABLE IF NOT EXISTS game_lobby_votes (
                lobby_id INTEGER NOT NULL REFERENCES game_lobbies(id) ON DELETE CASCADE,
                server_id INTEGER NOT NULL REFERENCES game_lobby_servers(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (lobby_id, user_id)
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS community_themes (
                id {id_col},
                owner_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                owner_name TEXT NOT NULL,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                theme_json TEXT NOT NULL,
                dominant_hex TEXT NOT NULL DEFAULT '#12ec84',
                avatar_png BYTEA,
                avg_rating REAL NOT NULL DEFAULT 0,
                ratings_count INTEGER NOT NULL DEFAULT 0,
                installs_count INTEGER NOT NULL DEFAULT 0,
                comments_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            )
            """.replace("BYTEA", "BYTEA" if self.is_postgres else "BLOB"),
            """
            CREATE TABLE IF NOT EXISTS community_theme_ratings (
                theme_id INTEGER NOT NULL REFERENCES community_themes(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                rating INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (theme_id, user_id)
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS community_theme_comments (
                id {id_col},
                theme_id INTEGER NOT NULL REFERENCES community_themes(id) ON DELETE CASCADE,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                body TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'visible',
                created_at INTEGER NOT NULL
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS build_shares (
                id {id_col},
                sender_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                target_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                mc_version TEXT NOT NULL DEFAULT '',
                loader TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                created_at INTEGER NOT NULL,
                responded_at INTEGER NOT NULL DEFAULT 0
            )
            """,
            f"""
            CREATE TABLE IF NOT EXISTS server_invites (
                id {id_col},
                sender_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                target_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                host TEXT NOT NULL,
                port INTEGER NOT NULL,
                name TEXT NOT NULL DEFAULT '',
                mc_version TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            )
            """,
            "CREATE INDEX IF NOT EXISTS idx_refresh_user ON refresh_tokens(user_id)",
            "CREATE INDEX IF NOT EXISTS idx_refresh_family ON refresh_tokens(family_id)",
            "CREATE INDEX IF NOT EXISTS idx_friends_req ON friendships(requester_id)",
            "CREATE INDEX IF NOT EXISTS idx_friends_tgt ON friendships(target_id)",
            "CREATE INDEX IF NOT EXISTS idx_payments_user ON payments(user_id)",
            "CREATE TABLE IF NOT EXISTS processed_donations ("
            "donation_id TEXT PRIMARY KEY,"
            "user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,"
            "matched_username TEXT,"
            "donor_name TEXT,"
            "amount REAL,"
            "currency TEXT,"
            "status TEXT NOT NULL,"
            "processed_at INTEGER NOT NULL"
            ")",
            "CREATE INDEX IF NOT EXISTS idx_shared_builds_code ON shared_builds(code)",
            "CREATE INDEX IF NOT EXISTS idx_shared_builds_owner ON shared_builds(owner_id)",
            "CREATE INDEX IF NOT EXISTS idx_showcase_owner ON showcase_builds(owner_id)",
            "CREATE INDEX IF NOT EXISTS idx_showcase_created ON showcase_builds(created_at)",
            "CREATE INDEX IF NOT EXISTS idx_showcase_images_build ON showcase_build_images(build_id)",
            "CREATE INDEX IF NOT EXISTS idx_showcase_comments_build ON showcase_build_comments(build_id)",
            "CREATE INDEX IF NOT EXISTS idx_follows_target ON user_follows(target_id)",
            "CREATE INDEX IF NOT EXISTS idx_coop_owner ON coop_rooms(owner_id)",
            "CREATE INDEX IF NOT EXISTS idx_coop_expires ON coop_rooms(expires_at)",
            "CREATE INDEX IF NOT EXISTS idx_dm_pair ON direct_messages(sender_id, recipient_id)",
            "CREATE INDEX IF NOT EXISTS idx_dm_recipient_unread ON direct_messages(recipient_id, read_at)",
            "CREATE INDEX IF NOT EXISTS idx_lobby_members_user ON game_lobby_members(user_id)",
            "CREATE INDEX IF NOT EXISTS idx_themes_rating ON community_themes(avg_rating, installs_count)",
            "CREATE INDEX IF NOT EXISTS idx_theme_comments ON community_theme_comments(theme_id)",
            "CREATE INDEX IF NOT EXISTS idx_server_invites_target ON server_invites(target_id)",
            "CREATE INDEX IF NOT EXISTS idx_build_shares_target ON build_shares(target_id)",
            "CREATE INDEX IF NOT EXISTS idx_build_shares_sender ON build_shares(sender_id)",
            "CREATE INDEX IF NOT EXISTS idx_login_events_user ON login_events(user_id, created_at)",
            "CREATE INDEX IF NOT EXISTS idx_rt_user_family ON refresh_tokens(user_id, family_id)",
            "CREATE INDEX IF NOT EXISTS idx_web_builds_code ON web_builds(code)",
        ]
        with self.connect() as conn:
            for stmt in statements:
                conn.execute(stmt)
            if self.is_postgres:
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS skin_png BYTEA")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS cape_png BYTEA")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS cape_gif BYTEA")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS ad_free INTEGER NOT NULL DEFAULT 0")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS ad_free_at INTEGER")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS has_plus INTEGER NOT NULL DEFAULT 0")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS plus_until INTEGER")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS plus_lifetime INTEGER NOT NULL DEFAULT 0")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS plus_tier TEXT NOT NULL DEFAULT ''")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS monitor_trial_used INTEGER NOT NULL DEFAULT 0")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS plus_ai_used INTEGER NOT NULL DEFAULT 0")
                conn.execute("ALTER TABLE users ADD COLUMN IF NOT EXISTS plus_ai_reset_at INTEGER")
                conn.execute("ALTER TABLE refresh_tokens ADD COLUMN IF NOT EXISTS user_agent TEXT NOT NULL DEFAULT ''")
                conn.execute("ALTER TABLE refresh_tokens ADD COLUMN IF NOT EXISTS ip_masked TEXT NOT NULL DEFAULT ''")
                conn.execute("ALTER TABLE refresh_tokens ADD COLUMN IF NOT EXISTS last_used_at INTEGER")
                for col, ddl in _EXTRA_USER_COLUMNS:
                    conn.execute(f"ALTER TABLE users ADD COLUMN IF NOT EXISTS {col} {ddl}")
            else:
                cols = {r[1] for r in conn.execute("PRAGMA table_info(users)").fetchall()}
                rt_cols = {r[1] for r in conn.execute("PRAGMA table_info(refresh_tokens)").fetchall()}
                if "user_agent" not in rt_cols:
                    conn.execute("ALTER TABLE refresh_tokens ADD COLUMN user_agent TEXT NOT NULL DEFAULT ''")
                if "ip_masked" not in rt_cols:
                    conn.execute("ALTER TABLE refresh_tokens ADD COLUMN ip_masked TEXT NOT NULL DEFAULT ''")
                if "last_used_at" not in rt_cols:
                    conn.execute("ALTER TABLE refresh_tokens ADD COLUMN last_used_at INTEGER")
                if "skin_png" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN skin_png BLOB")
                if "cape_png" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN cape_png BLOB")
                if "cape_gif" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN cape_gif BLOB")
                if "ad_free" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN ad_free INTEGER NOT NULL DEFAULT 0")
                if "ad_free_at" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN ad_free_at INTEGER")
                if "has_plus" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN has_plus INTEGER NOT NULL DEFAULT 0")
                if "plus_until" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN plus_until INTEGER")
                if "plus_lifetime" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN plus_lifetime INTEGER NOT NULL DEFAULT 0")
                if "plus_tier" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN plus_tier TEXT NOT NULL DEFAULT ''")
                if "monitor_trial_used" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN monitor_trial_used INTEGER NOT NULL DEFAULT 0")
                if "plus_ai_used" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN plus_ai_used INTEGER NOT NULL DEFAULT 0")
                if "plus_ai_reset_at" not in cols:
                    conn.execute("ALTER TABLE users ADD COLUMN plus_ai_reset_at INTEGER")
                for col, ddl in _EXTRA_USER_COLUMNS:
                    if col not in cols:
                        sqlite_ddl = ddl.replace("BYTEA", "BLOB")
                        conn.execute(f"ALTER TABLE users ADD COLUMN {col} {sqlite_ddl}")

    def ping(self) -> bool:
        try:
            row = self.query_one("SELECT 1 AS ok")
            return bool(row and row.get("ok") == 1)
        except Exception:
            return False

    def cleanup_expired_tokens(self) -> None:
        now = int(time.time())
        self.execute(
            "DELETE FROM refresh_tokens WHERE expires_at < %s OR (revoked_at IS NOT NULL AND revoked_at < %s)",
            (now, now - 86400),
        )

    def cleanup_old_records(self) -> None:
        now = int(time.time())
        cutoff_30d = now - 30 * 86400
        self.cleanup_expired_tokens()
        try:
            self.execute("DELETE FROM discord_link_codes WHERE expires_at < %s", (now,))
        except Exception:
            pass
        try:
            self.execute("DELETE FROM login_events WHERE created_at < %s", (cutoff_30d,))
            row = self.query_one(
                "SELECT id FROM login_events ORDER BY id DESC LIMIT 1 OFFSET 20000"
            )
            if row and row.get("id") is not None:
                self.execute("DELETE FROM login_events WHERE id <= %s", (int(row["id"]),))
        except Exception:
            pass
        try:
            self.execute(
                "DELETE FROM web_builds WHERE owner_id IS NULL AND created_at < %s",
                (cutoff_30d,),
            )
            wrow = self.query_one(
                "SELECT id FROM web_builds WHERE owner_id IS NULL ORDER BY id DESC LIMIT 1 OFFSET 500"
            )
            if wrow and wrow.get("id") is not None:
                self.execute(
                    "DELETE FROM web_builds WHERE owner_id IS NULL AND id <= %s",
                    (int(wrow["id"]),),
                )
        except Exception:
            pass


db = Database(settings.database_url)
