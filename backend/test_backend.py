import io
import os
import tempfile

from PIL import Image

tmp_dir = tempfile.mkdtemp(prefix="milwhy_test_")
os.environ["DATABASE_URL"] = f"sqlite:///{tmp_dir}/test.db"
os.environ["LOCAL_SKINS_DIR"] = f"{tmp_dir}/skins"
os.environ["JWT_SECRET"] = "test-secret-0123456789abcdef0123456789abcdef0123456789abcdef"
os.environ["COOKIE_SECURE"] = "false"

from fastapi.testclient import TestClient
from app.main import app


def make_png(w: int, h: int) -> bytes:
    img = Image.new("RGBA", (w, h), (31, 145, 90, 255))
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


def main() -> None:
    with TestClient(app) as client:
        r = client.get("/health")
        assert r.status_code == 200 and r.json()["db"] == "connected", r.text

        # Weak password rejected
        r = client.post("/auth/register", json={"username": "Alice", "password": "short"})
        assert r.status_code == 400, r.text

        # Register Alice & Bob
        ra = client.post("/auth/register", json={"username": "Alice_01", "password": "Password123"})
        assert ra.status_code == 201, ra.text
        alice = ra.json()
        ta = alice["access_token"]
        rfa = alice["refresh_token"]

        # Case-insensitive duplicate rejected
        rd = client.post("/auth/register", json={"username": "alice_01", "password": "Password123"})
        assert rd.status_code == 409, rd.text

        rb = client.post("/auth/register", json={"username": "Bob_02", "password": "Password456"})
        assert rb.status_code == 201, rb.text
        tb = rb.json()["access_token"]

        # Refresh token rotation + reuse detection
        rr = client.post("/auth/refresh", json={"refresh_token": rfa})
        assert rr.status_code == 200, rr.text
        ta2 = rr.json()["access_token"]
        rfa2 = rr.json()["refresh_token"]
        assert rfa2 != rfa

        r_reuse = client.post("/auth/refresh", json={"refresh_token": rfa})
        assert r_reuse.status_code == 401, r_reuse.text

        # Family revoked after reuse
        r_revoked = client.post("/auth/refresh", json={"refresh_token": rfa2})
        assert r_revoked.status_code == 401, r_revoked.text

        # Re-login Alice
        rl = client.post("/auth/login", json={"username": "alice_01", "password": "Password123"})
        assert rl.status_code == 200, rl.text
        ta = rl.json()["access_token"]

        # Reject fake PNG
        r_bad = client.post(
            "/me/skin",
            headers={"Authorization": f"Bearer {ta}"},
            files={"file": ("skin.png", b"NOT_A_PNG_DATA", "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_bad.status_code == 400, r_bad.text

        # Reject wrong dimensions
        r_dim = client.post(
            "/me/skin",
            headers={"Authorization": f"Bearer {ta}"},
            files={"file": ("skin.png", make_png(32, 32), "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_dim.status_code == 400, r_dim.text

        # Accept valid 64x64 PNG
        r_ok = client.post(
            "/me/skin",
            headers={"Authorization": f"Bearer {ta}"},
            files={"file": ("skin.png", make_png(64, 64), "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_ok.status_code == 200, r_ok.text
        assert r_ok.json()["skin_model"] == "slim"
        assert "?v=" in r_ok.json()["skin_url"]

        # Public textures endpoint
        r_tex = client.get("/users/alice_01/textures")
        assert r_tex.status_code == 200 and r_tex.json()["skin_model"] == "slim", r_tex.text

        # Friend request -> accept -> list
        r_fr = client.post(
            "/friends/request",
            headers={"Authorization": f"Bearer {ta}"},
            json={"username": "Bob_02"},
        )
        assert r_fr.status_code == 201, r_fr.text
        req_id = r_fr.json()["id"]

        r_fl_b = client.get("/friends", headers={"Authorization": f"Bearer {tb}"})
        assert len(r_fl_b.json()["incoming"]) == 1

        r_acc = client.post(
            "/friends/accept",
            headers={"Authorization": f"Bearer {tb}"},
            json={"request_id": req_id},
        )
        assert r_acc.status_code == 200, r_acc.text

        # WebSocket presence rejects private IP, accepts public host
        with client.websocket_connect(f"/ws/presence?token={tb}") as ws:
            ws.send_json(
                {
                    "status": "in_game",
                    "is_public_server": True,
                    "mc_version": "1.21.4",
                    "server_host": "192.168.1.10",
                    "server_port": 25565,
                    "server_name": "Local LAN",
                }
            )
            ack = ws.receive_json()
            assert ack["presence"]["is_public_server"] is False, ack
            assert ack["presence"]["server_host"] is None, ack

            ws.send_json(
                {
                    "status": "in_game",
                    "is_public_server": True,
                    "mc_version": "1.21.4",
                    "server_host": "play.hypixel.net",
                    "server_port": 25565,
                    "server_name": "Hypixel",
                }
            )
            ack2 = ws.receive_json()
            assert ack2["presence"]["is_public_server"] is True, ack2
            assert ack2["presence"]["server_host"] == "play.hypixel.net", ack2

            r_fl_a = client.get("/friends", headers={"Authorization": f"Bearer {ta}"})
            assert r_fl_a.json()["friends"][0]["presence"]["server_host"] == "play.hypixel.net"

        # Delete friend
        fid = r_fl_a.json()["friends"][0]["id"]
        r_del = client.delete(f"/friends/{fid}", headers={"Authorization": f"Bearer {ta}"})
        assert r_del.status_code == 200, r_del.text

        # Yggdrasil / authlib-injector service
        import base64
        import hashlib
        import json

        from cryptography.hazmat.primitives import hashes, serialization
        from cryptography.hazmat.primitives.asymmetric import padding

        r_meta = client.get("/")
        assert r_meta.status_code == 200, r_meta.text
        meta = r_meta.json()
        assert meta["meta"]["serverName"] == "Milwhy"
        assert "127.0.0.1" in meta["skinDomains"] or "localhost" in meta["skinDomains"]
        pub_key = serialization.load_pem_public_key(meta["signaturePublickey"].encode())

        alice_uuid = alice["user"]["uuid"]
        r_prof = client.get(f"/sessionserver/session/minecraft/profile/{alice_uuid}")
        assert r_prof.status_code == 200, r_prof.text
        prof = r_prof.json()
        assert prof["id"] == alice_uuid and prof["name"] == "Alice_01", prof
        prop = prof["properties"][0]
        assert prop["name"] == "textures" and prop["signature"]
        sig = base64.b64decode(prop["signature"])
        pub_key.verify(sig, prop["value"].encode("ascii"), padding.PKCS1v15(), hashes.SHA1())
        payload = json.loads(base64.b64decode(prop["value"]))
        assert payload["profileId"] == alice_uuid
        skin_url = payload["textures"]["SKIN"]["url"]
        assert "/textures/" in skin_url
        assert payload["textures"]["SKIN"]["metadata"]["model"] == "slim"
        r_png = client.get(skin_url.replace("http://127.0.0.1:8000", ""))
        assert r_png.status_code == 200 and r_png.content.startswith(b"\x89PNG"), r_png.status_code
        assert hashlib.sha1(r_png.content).hexdigest() == skin_url.rsplit("/", 1)[-1]

        r_unsigned = client.get(
            f"/sessionserver/session/minecraft/profile/{alice_uuid}?unsigned=true"
        )
        assert r_unsigned.status_code == 200
        assert "signature" not in r_unsigned.json()["properties"][0]

        r_missing = client.get(
            "/sessionserver/session/minecraft/profile/00000000000000000000000000000000"
        )
        assert r_missing.status_code == 204, r_missing.status_code

        assert client.post(
            "/sessionserver/session/minecraft/join",
            json={"accessToken": "0", "selectedProfile": alice_uuid, "serverId": "abc123"},
        ).status_code == 204
        r_has = client.get(
            "/sessionserver/session/minecraft/hasJoined",
            params={"username": "Alice_01", "serverId": "abc123"},
        )
        assert r_has.status_code == 200 and r_has.json()["name"] == "Alice_01", r_has.text
        assert client.get(
            "/sessionserver/session/minecraft/hasJoined",
            params={"username": "Alice_01", "serverId": "wrong"},
        ).status_code == 204

        r_lookup = client.post("/api/profiles/minecraft", json=["Alice_01", "nobody"])
        assert r_lookup.status_code == 200 and r_lookup.json() == [
            {"id": alice_uuid, "name": "Alice_01"}
        ], r_lookup.text

        print("ALL_BACKEND_TESTS_PASSED")


if __name__ == "__main__":
    main()
