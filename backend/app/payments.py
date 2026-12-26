import uuid
from typing import Any

import httpx

from .config import settings

YOOKASSA_API = "https://api.yookassa.ru/v3/payments"


def payments_configured() -> bool:
    return bool(settings.yookassa_shop_id and settings.yookassa_secret_key)


def create_yookassa_payment(user_id: int, username: str) -> dict[str, Any]:
    if not payments_configured():
        raise RuntimeError(
            "Платёжный шлюз YooKassa ещё не настроен (добавьте YOOKASSA_SHOP_ID и YOOKASSA_SECRET_KEY в переменные окружения Render)."
        )
    idem_key = str(uuid.uuid4())
    payload = {
        "amount": {
            "value": f"{settings.adfree_price_rub}.00",
            "currency": "RUB",
        },
        "capture": True,
        "confirmation": {
            "type": "redirect",
            "return_url": f"{settings.site_account_url}?payment=check",
        },
        "description": f"Milwhy Launcher: отключение рекламы навсегда ({username})",
        "metadata": {
            "user_id": str(user_id),
            "username": username,
            "product": "ad_free_lifetime",
        },
    }
    with httpx.Client(timeout=20.0) as client:
        resp = client.post(
            YOOKASSA_API,
            auth=(settings.yookassa_shop_id, settings.yookassa_secret_key),
            headers={"Idempotence-Key": idem_key, "Content-Type": "application/json"},
            json=payload,
        )
    if resp.status_code not in (200, 201):
        raise RuntimeError(f"Ошибка YooKassa ({resp.status_code}): {resp.text[:240]}")
    return resp.json()


def fetch_yookassa_payment(payment_id: str) -> dict[str, Any]:
    if not payments_configured():
        raise RuntimeError("Платёжный шлюз YooKassa не настроен")
    with httpx.Client(timeout=15.0) as client:
        resp = client.get(
            f"{YOOKASSA_API}/{payment_id}",
            auth=(settings.yookassa_shop_id, settings.yookassa_secret_key),
        )
    if resp.status_code != 200:
        raise RuntimeError(f"YooKassa lookup error ({resp.status_code})")
    return resp.json()
