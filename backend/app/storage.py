from pathlib import Path
from typing import Optional

from .config import settings

try:
    import boto3
    from botocore.config import Config as BotoConfig
except ImportError:
    boto3 = None
    BotoConfig = None


class TextureStorage:
    def __init__(self) -> None:
        self.use_s3 = bool(
            settings.s3_endpoint_url
            and settings.s3_access_key_id
            and settings.s3_secret_access_key
            and boto3 is not None
        )
        self._client = None
        if self.use_s3:
            self._client = boto3.client(
                "s3",
                endpoint_url=settings.s3_endpoint_url,
                region_name=settings.s3_region or "auto",
                aws_access_key_id=settings.s3_access_key_id,
                aws_secret_access_key=settings.s3_secret_access_key,
                config=BotoConfig(signature_version="s3v4"),
            )
        else:
            settings.local_skins_dir.mkdir(parents=True, exist_ok=True)

    @property
    def backend_name(self) -> str:
        return "s3" if self.use_s3 else "postgres"

    def put_png(self, key: str, data: bytes) -> None:
        safe_key = key.lstrip("/").replace("..", "")
        if self.use_s3 and self._client is not None:
            self._client.put_object(
                Bucket=settings.s3_bucket,
                Key=safe_key,
                Body=data,
                ContentType="image/png",
                CacheControl="public, max-age=31536000, immutable",
            )
        else:
            target = (settings.local_skins_dir / safe_key).resolve()
            if not str(target).startswith(str(settings.local_skins_dir)):
                raise ValueError("Invalid storage key")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)

    def get_bytes(self, key: str) -> Optional[bytes]:
        safe_key = key.lstrip("/").replace("..", "")
        if self.use_s3 and self._client is not None:
            try:
                obj = self._client.get_object(Bucket=settings.s3_bucket, Key=safe_key)
                return obj["Body"].read()
            except Exception:
                return None
        path = self.get_local_path(safe_key)
        if path is None:
            return None
        try:
            return path.read_bytes()
        except OSError:
            return None

    def get_local_path(self, key: str) -> Optional[Path]:
        if self.use_s3:
            return None
        safe_key = key.lstrip("/").replace("..", "")
        target = (settings.local_skins_dir / safe_key).resolve()
        if not str(target).startswith(str(settings.local_skins_dir)):
            return None
        return target if target.is_file() else None

    def public_url(self, key: Optional[str], version: int) -> Optional[str]:
        if not key:
            return None
        safe_key = key.lstrip("/")
        if self.use_s3 and settings.s3_public_url:
            return f"{settings.s3_public_url}/{safe_key}?v={version}"
        return f"{settings.public_base_url}/skins/{safe_key}?v={version}"


storage = TextureStorage()
