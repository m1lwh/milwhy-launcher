import base64
import hashlib
import io
import json
import os
import tempfile
from urllib.parse import urlparse

from PIL import Image

tmp_dir = tempfile.mkdtemp(prefix="milwhy_test_")
os.environ["DATABASE_URL"] = f"sqlite:///{tmp_dir}/test.db"
os.environ["LOCAL_SKINS_DIR"] = f"{tmp_dir}/skins"
os.environ["JWT_SECRET"] = "test-secret-0123456789abcdef0123456789abcdef0123456789abcdef"
os.environ["COOKIE_SECURE"] = "false"

from fastapi.testclient import TestClient
from app.main import app, _build_achievements
from app.skins import current_animated_cape_frame, validate_and_sanitize_animated_cape


def make_image(w: int, h: int, fmt: str = "PNG", color=(31, 145, 90, 255)) -> bytes:
    img = Image.new("RGBA", (w, h), color)
    buf = io.BytesIO()
    if fmt == "JPEG":
        img.convert("RGB").save(buf, format="JPEG")
    else:
        img.save(buf, format=fmt)
    return buf.getvalue()


def make_png(w: int, h: int) -> bytes:
    return make_image(w, h)


def make_animated_gif() -> bytes:
    first = Image.new("RGBA", (64, 32), (220, 40, 40, 255))
    second = Image.new("RGBA", (64, 32), (40, 70, 220, 255))
    buf = io.BytesIO()
    first.save(buf, format="GIF", save_all=True, append_images=[second], duration=[100, 100], loop=0)
    return buf.getvalue()


def auth(token: str) -> dict[str, str]:
    return {"Authorization": f"Bearer {token}"}


def main() -> None:
    sanitized_gif, _ = validate_and_sanitize_animated_cape(make_animated_gif())
    first_frame, _ = current_animated_cape_frame(sanitized_gif, at_ms=0)
    second_frame, _ = current_animated_cape_frame(sanitized_gif, at_ms=100)
    assert first_frame != second_frame

    with TestClient(app) as client:
        r = client.get("/health")
        assert r.status_code == 200 and r.json()["db"] == "connected", r.text

        java_headers = {
            "Accept": "text/html, image/gif, image/jpeg, *; q=.2, */*; q=.2",
            "User-Agent": "Java/17.0.11",
        }
        r = client.get("/", headers=java_headers)
        assert r.status_code == 200 and r.json()["meta"]["serverName"] == "Milwhy", r.text
        browser_headers = {
            "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36",
        }
        r = client.get("/", headers=browser_headers)
        assert r.status_code == 200 and "text/html" in r.headers.get("content-type", ""), r.text

        r = client.post("/auth/register", json={"username": "Alice", "password": "short"})
        assert r.status_code == 400, r.text

        ra = client.post("/auth/register", json={"username": "Alice_01", "password": "Password123"})
        assert ra.status_code == 201, ra.text
        alice = ra.json()
        ta = alice["access_token"]
        rfa = alice["refresh_token"]
        assert alice["user"]["profile_visibility"] == "public", alice
        assert alice["user"]["avatar_url"] is None and alice["user"]["cover_url"] is None

        rd = client.post("/auth/register", json={"username": "alice_01", "password": "Password123"})
        assert rd.status_code == 409, rd.text

        rb = client.post("/auth/register", json={"username": "Bob_02", "password": "Password456"})
        assert rb.status_code == 201, rb.text
        tb = rb.json()["access_token"]

        rc = client.post("/auth/register", json={"username": "Carol_03", "password": "Password789"})
        assert rc.status_code == 201, rc.text
        tc = rc.json()["access_token"]

        radm = client.post("/auth/register", json={"username": "m1lwh", "password": "AdminPass123"})
        assert radm.status_code == 201, radm.text
        assert radm.json()["user"]["is_admin"] is True
        assert radm.json()["user"]["is_owner"] is True, radm.text
        assert alice["user"]["is_owner"] is False, alice
        tadmin = radm.json()["access_token"]

        rr = client.post("/auth/refresh", json={"refresh_token": rfa})
        assert rr.status_code == 200, rr.text
        ta2 = rr.json()["access_token"]
        rfa2 = rr.json()["refresh_token"]
        assert rfa2 != rfa

        r_reuse = client.post("/auth/refresh", json={"refresh_token": rfa})
        assert r_reuse.status_code == 401, r_reuse.text

        r_revoked = client.post("/auth/refresh", json={"refresh_token": rfa2})
        assert r_revoked.status_code == 401, r_revoked.text

        rl = client.post("/auth/login", json={"username": "alice_01", "password": "Password123"})
        assert rl.status_code == 200, rl.text
        ta = rl.json()["access_token"]
        rfa3 = rl.json()["refresh_token"]

        r_bad_origin = client.post(
            "/auth/refresh",
            cookies={"milwhy_refresh": rfa3},
            headers={"Origin": "https://evil.example"},
        )
        assert r_bad_origin.status_code == 403, r_bad_origin.text
        r_ok_origin = client.post(
            "/auth/refresh",
            cookies={"milwhy_refresh": rfa3},
            headers={"Origin": "http://127.0.0.1:4173"},
        )
        assert r_ok_origin.status_code == 200, r_ok_origin.text
        ta = r_ok_origin.json()["access_token"]

        r_web = client.post(
            "/auth/login",
            json={"username": "alice_01", "password": "Password123"},
            headers={"Origin": "https://m1lwh.github.io"},
        )
        assert r_web.status_code == 200 and "refresh_token" not in r_web.json(), r_web.text
        assert "milwhy_refresh" in r_web.cookies
        r_web_refresh = client.post(
            "/auth/refresh",
            json={},
            headers={"Origin": "https://m1lwh.github.io"},
        )
        assert r_web_refresh.status_code == 200, r_web_refresh.text
        assert "refresh_token" not in r_web_refresh.json()
        ta = r_web_refresh.json()["access_token"]

        r_bad = client.post(
            "/me/skin",
            headers=auth(ta),
            files={"file": ("skin.png", b"NOT_A_PNG_DATA", "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_bad.status_code == 400, r_bad.text

        r_dim = client.post(
            "/me/skin",
            headers=auth(ta),
            files={"file": ("skin.png", make_png(32, 32), "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_dim.status_code == 400, r_dim.text

        r_ok = client.post(
            "/me/skin",
            headers=auth(ta),
            files={"file": ("skin.png", make_png(64, 64), "image/png")},
            data={"model": "slim", "kind": "skin"},
        )
        assert r_ok.status_code == 200, r_ok.text
        assert r_ok.json()["skin_model"] == "slim"
        assert "?v=" in r_ok.json()["skin_url"]

        r_tex = client.get("/users/alice_01/textures")
        assert r_tex.status_code == 200 and r_tex.json()["skin_model"] == "slim", r_tex.text

        r_gif_cape = client.post(
            "/me/skin",
            headers=auth(ta),
            files={"file": ("cape.gif", make_animated_gif(), "image/gif")},
            data={"kind": "cape_gif"},
        )
        assert r_gif_cape.status_code == 200, r_gif_cape.text
        assert r_gif_cape.json()["cape_animation_url"], r_gif_cape.text
        gif_url = r_gif_cape.json()["cape_animation_url"]
        gif_path = urlparse(gif_url).path
        r_gif_asset = client.get(gif_path, headers=auth(ta))
        assert r_gif_asset.status_code == 200 and r_gif_asset.headers["content-type"].startswith("image/gif")
        profile = client.get(f"/sessionserver/session/minecraft/profile/{r_gif_cape.json()['uuid']}")
        assert profile.status_code == 200 and profile.json()["milwhyAnimatedCape"] is True, profile.text
        profile_json = profile.json()
        animation_frames = profile_json.get("milwhyCapeFrames") or []
        assert len(animation_frames) == 2, profile_json
        assert all(frame.get("url") and frame.get("durationMs", 0) >= 40 for frame in animation_frames)
        texture_value = base64.b64decode(profile_json["properties"][0]["value"]).decode()
        cape_url = json.loads(texture_value)["textures"]["CAPE"]["url"]
        assert cape_url == animation_frames[0]["url"], (cape_url, animation_frames)
        r_cape_frame = client.get(urlparse(cape_url).path)
        assert r_cape_frame.status_code == 200 and r_cape_frame.headers["content-type"].startswith("image/png")
        r_cape_frame2 = client.get(urlparse(animation_frames[1]["url"]).path)
        assert r_cape_frame2.status_code == 200 and r_cape_frame2.content != r_cape_frame.content
        # The signed texture URL must stay stable between profile requests.
        profile_again = client.get(f"/sessionserver/session/minecraft/profile/{r_gif_cape.json()['uuid']}")
        cape_value_again = base64.b64decode(profile_again.json()["properties"][0]["value"]).decode()
        assert json.loads(cape_value_again)["textures"]["CAPE"]["url"] == cape_url

        r_bad_vis = client.patch(
            "/me/profile", headers=auth(ta), json={"profile_visibility": "everyone"}
        )
        assert r_bad_vis.status_code == 400, r_bad_vis.text
        r_prof = client.patch(
            "/me/profile",
            headers=auth(ta),
            json={
                "status": "Строю <b>базу</b>",
                "bio": "Описание\nв две строки",
                "profile_visibility": "public",
                "allow_friend_requests": True,
            },
        )
        assert r_prof.status_code == 200, r_prof.text
        pdata = r_prof.json()
        assert pdata["profile_status"] == "Строю <b>базу</b>", pdata
        assert pdata["profile_bio"] == "Описание\nв две строки", pdata

        r_fake_avatar = client.post(
            "/me/profile/avatar",
            headers=auth(ta),
            files={"file": ("a.png", b"not image", "image/png")},
        )
        assert r_fake_avatar.status_code == 400, r_fake_avatar.text
        r_av = client.post(
            "/me/profile/avatar",
            headers=auth(ta),
            files={"file": ("a.png", make_png(300, 200), "image/png")},
        )
        assert r_av.status_code == 200 and r_av.json()["avatar_status"] == "pending", r_av.text
        assert r_av.json()["avatar_url"] is None, r_av.text
        r_cov = client.post(
            "/me/profile/cover",
            headers=auth(ta),
            files={"file": ("c.jpg", make_image(900, 900, "JPEG"), "image/jpeg")},
        )
        assert r_cov.status_code == 200 and r_cov.json()["cover_status"] == "pending", r_cov.text

        assert client.get("/admin/moderation", headers=auth(tb)).status_code == 403
        r_mod = client.get("/admin/moderation", headers=auth(tadmin))
        assert r_mod.status_code == 200, r_mod.text
        items = r_mod.json()["items"]
        alice_items = [i for i in items if i["username"] == "Alice_01"]
        assert {i["kind"] for i in alice_items} == {"avatar", "cover"}, alice_items
        alice_id = alice["user"]["id"]

        r_app = client.post(f"/admin/moderation/{alice_id}/avatar/approve", headers=auth(tadmin))
        assert r_app.status_code == 200 and r_app.json()["approved"] is True, r_app.text
        r_rej = client.post(f"/admin/moderation/{alice_id}/cover/reject", headers=auth(tadmin))
        assert r_rej.status_code == 200 and r_rej.json()["approved"] is False, r_rej.text
        assert client.post(f"/admin/moderation/{alice_id}/avatar/approve", headers=auth(tadmin)).status_code == 404

        me = client.get("/me", headers=auth(ta)).json()
        assert me["avatar_url"] and "?v=" in me["avatar_url"], me
        assert me["cover_url"] is None, me
        assert me["avatar_status"] == "approved" and me["cover_status"] == "rejected", me

        r_img = client.get(f"/users/Alice_01/avatar")
        assert r_img.status_code == 200 and r_img.headers["content-type"].startswith("image/png")
        img = Image.open(io.BytesIO(r_img.content))
        assert img.size == (256, 256), img.size

        r_cov2 = client.post(
            "/me/profile/cover",
            headers=auth(ta),
            files={"file": ("c.png", make_png(1500, 500), "image/png")},
        )
        assert r_cov2.status_code == 200, r_cov2.text
        r_app2 = client.post(f"/admin/moderation/{alice_id}/cover/approve", headers=auth(tadmin))
        assert r_app2.status_code == 200, r_app2.text
        me = client.get("/me", headers=auth(ta)).json()
        assert me["cover_url"], me
        r_cimg = client.get("/users/Alice_01/cover")
        assert r_cimg.status_code == 200 and r_cimg.headers["content-type"].startswith("image/jpeg")
        cimg = Image.open(io.BytesIO(r_cimg.content))
        assert cimg.size == (1200, 400), cimg.size

        r_pub = client.get("/users/Alice_01/profile")
        assert r_pub.status_code == 200, r_pub.text
        pub = r_pub.json()
        assert pub["is_private"] is False and pub["profile_status"].startswith("Строю"), pub
        assert pub["avatar_url"] and pub["cover_url"], pub

        r_priv = client.patch("/me/profile", headers=auth(ta), json={"profile_visibility": "private"})
        assert r_priv.status_code == 200 and r_priv.json()["profile_visibility"] == "private"
        anon = client.get("/users/Alice_01/profile").json()
        assert anon["is_private"] is True and "profile_bio" not in anon, anon
        self_prof = client.get("/users/Alice_01/profile", headers=auth(ta)).json()
        assert self_prof["is_private"] is False, self_prof
        assert client.get("/users/Alice_01/cover").status_code == 404
        assert client.get("/users/Alice_01/cover", headers=auth(ta)).status_code == 200
        assert client.get(gif_path).status_code == 404
        assert client.get(gif_path, headers=auth(ta)).status_code == 200

        # Achievements, playtime, and settings-only cloud sync.
        r_ach = client.get("/me/achievements", headers=auth(ta))
        assert r_ach.status_code == 200, r_ach.text
        ach = r_ach.json()
        assert ach["total"] >= 10 and ach["unlocked_count"] == 0 and ach["is_owner"] is False, ach
        r_owner_ach = client.get("/me/achievements", headers=auth(tadmin))
        assert r_owner_ach.status_code == 200 and r_owner_ach.json()["is_owner"] is True
        r_pt = client.post("/me/playtime", headers=auth(ta), json={"playtime_secs": 400000})
        assert r_pt.status_code == 200, r_pt.text
        pt = r_pt.json()
        assert pt["playtime_secs"] == 400000, pt
        unlocked_titles = {a["title"] for a in pt["achievements"] if a["unlocked"]}
        assert "100 часов в игре" in unlocked_titles, unlocked_titles
        assert "500 часов в игре" not in unlocked_titles, unlocked_titles
        assert "1 год с нами!" not in unlocked_titles, unlocked_titles
        r_pt_lower = client.post("/me/playtime", headers=auth(ta), json={"playtime_secs": 100})
        assert r_pt_lower.status_code == 200 and r_pt_lower.json()["playtime_secs"] == 400000
        base_time = 1_600_000_000
        aged = _build_achievements(base_time, 3_600_000, now=base_time + 5 * 365 * 86400 + 10)
        aged_titles = {a["title"] for a in aged if a["unlocked"]}
        assert "1 год с нами!" in aged_titles and "5 лет с нами!" in aged_titles, aged_titles
        assert "1000 часов в игре" in aged_titles, aged_titles
        pub_ach = client.get("/users/Alice_01/achievements")
        assert pub_ach.status_code == 403, pub_ach.text
        assert client.get("/users/Alice_01/achievements", headers=auth(ta)).status_code == 200

        r_sync_empty = client.get("/me/sync", headers=auth(ta))
        assert r_sync_empty.status_code == 200 and r_sync_empty.json()["theme"] == {}, r_sync_empty.text
        r_sync = client.put(
            "/me/sync",
            headers=auth(ta),
            json={
                "theme": {"theme": "cyber_violet", "custom_theme": {"enabled": True, "accent": [1, 2, 3]}},
                "settings": {"language": "ru", "memory_mb": 4096, "builds": ["secret-build"]},
            },
        )
        assert r_sync.status_code == 200, r_sync.text
        sync_data = r_sync.json()
        assert sync_data["theme"]["theme"] == "cyber_violet", sync_data
        assert sync_data["settings"]["memory_mb"] == 4096, sync_data
        assert "builds" not in sync_data["settings"], sync_data
        r_sync_get = client.get("/me/sync", headers=auth(ta))
        assert r_sync_get.json()["settings"]["language"] == "ru", r_sync_get.text
        r_sync_bad = client.put(
            "/me/sync", headers=auth(ta), json={"builds": [{"name": "x"}]}
        )
        assert r_sync_bad.status_code == 400, r_sync_bad.text
        r_sync_big = client.put(
            "/me/sync", headers=auth(ta), json={"settings": {"custom_jvm_args": "x" * 30000}}
        )
        assert r_sync_big.status_code == 400, r_sync_big.text

        # Short-code build sharing.
        payload = {
            "format": "milwhy-build-v1",
            "mc_version": "1.21.4",
            "loader": "fabric",
            "files": [{"path": "mods/sodium.jar", "url": "https://example.invalid/s.jar"}],
        }
        r_share = client.post(
            "/builds/share",
            headers=auth(ta),
            json={"name": "My Build", "mc_version": "1.21.4", "loader": "fabric", "build": payload},
        )
        assert r_share.status_code == 201, r_share.text
        code = r_share.json()["code"]
        assert len(code) == 7, code
        r_shared1 = client.get(f"/builds/{code.lower()}")
        assert r_shared1.status_code == 200, r_shared1.text
        shared = r_shared1.json()
        assert shared["name"] == "My Build" and shared["uses"] == 1, shared
        assert shared["build"]["files"][0]["path"] == "mods/sodium.jar", shared
        assert client.get(f"/builds/{code}").json()["uses"] == 2
        assert client.get("/builds/ZZZZZZZ").status_code == 404
        assert client.post("/builds/share", json={"name": "x", "build": {}}).status_code == 401
        r_share_big = client.post(
            "/builds/share",
            headers=auth(ta),
            json={"name": "Too Big", "build": {"blob": "x" * 600000}},
        )
        assert r_share_big.status_code in (400, 422), r_share_big.text
        r_my_builds = client.get("/me/builds", headers=auth(ta))
        assert any(b["code"] == code for b in r_my_builds.json()["builds"]), r_my_builds.text

        r_fr = client.post(
            "/friends/request",
            headers=auth(ta),
            json={"username": "Bob_02"},
        )
        assert r_fr.status_code == 201, r_fr.text
        req_id = r_fr.json()["id"]

        r_fl_b = client.get("/friends", headers=auth(tb))
        assert len(r_fl_b.json()["incoming"]) == 1

        r_acc = client.post(
            "/friends/accept",
            headers=auth(tb),
            json={"request_id": req_id},
        )
        assert r_acc.status_code == 200, r_acc.text

        # Build sharing directly to a friend with accept and decline.
        alice_friends = client.get("/friends", headers=auth(ta)).json()["friends"]
        bob_id = next(f["user_id"] for f in alice_friends if f["username"] == "Bob_02")
        r_send_self = client.post(
            "/builds/send",
            headers=auth(ta),
            json={"username": "Alice_01", "name": "Self", "build": payload},
        )
        assert r_send_self.status_code == 400, r_send_self.text
        r_send_stranger = client.post(
            "/builds/send",
            headers=auth(tb),
            json={"username": "Carol_03", "name": "No", "build": payload},
        )
        assert r_send_stranger.status_code == 403, r_send_stranger.text
        r_send = client.post(
            "/builds/send",
            headers=auth(ta),
            json={
                "friend_id": bob_id,
                "name": "Friend Build",
                "mc_version": "1.21.4",
                "loader": "fabric",
                "build": payload,
            },
        )
        assert r_send.status_code == 201, r_send.text
        sent_id = r_send.json()["id"]
        assert r_send.json()["target_username"] == "Bob_02", r_send.text
        r_incoming = client.get("/builds/incoming", headers=auth(tb))
        assert r_incoming.status_code == 200, r_incoming.text
        items = r_incoming.json()["incoming"]
        assert any(i["id"] == sent_id and i["name"] == "Friend Build" for i in items), items
        assert "build" not in items[0], items
        assert client.post(f"/builds/incoming/{sent_id}/accept", headers=auth(ta)).status_code == 404
        r_accept = client.post(f"/builds/incoming/{sent_id}/accept", headers=auth(tb))
        assert r_accept.status_code == 200, r_accept.text
        accepted = r_accept.json()
        assert accepted["build"]["files"][0]["path"] == "mods/sodium.jar", accepted
        assert accepted["owner_name"] == "Alice_01", accepted
        assert client.get("/builds/incoming", headers=auth(tb)).json()["incoming"] == []
        assert client.post(f"/builds/incoming/{sent_id}/accept", headers=auth(tb)).status_code == 404
        r_send2 = client.post(
            "/builds/send",
            headers=auth(ta),
            json={"friend_id": bob_id, "name": "Decline Me", "build": payload},
        )
        assert r_send2.status_code == 201, r_send2.text
        sent2 = r_send2.json()["id"]
        r_decline = client.post(f"/builds/incoming/{sent2}/decline", headers=auth(tb))
        assert r_decline.status_code == 200, r_decline.text
        assert client.get("/builds/incoming", headers=auth(tb)).json()["incoming"] == []
        assert client.post(f"/builds/incoming/{sent2}/decline", headers=auth(tb)).status_code == 404

        bob_view = client.get("/users/Alice_01/profile", headers=auth(tb)).json()
        assert bob_view["is_private"] is True and bob_view["is_friend"] is True, bob_view
        assert client.get("/users/Alice_01/cover", headers=auth(tb)).status_code == 404

        r_fr_vis = client.patch(
            "/me/profile", headers=auth(ta), json={"profile_visibility": "friends"}
        )
        assert r_fr_vis.status_code == 200 and r_fr_vis.json()["profile_visibility"] == "friends"
        bob_view = client.get("/users/Alice_01/profile", headers=auth(tb)).json()
        assert bob_view["is_private"] is False and bob_view["is_friend"] is True, bob_view
        assert bob_view["profile_bio"].startswith("Описание"), bob_view
        assert client.get("/users/Alice_01/cover", headers=auth(tb)).status_code == 200
        carol_view = client.get("/users/Alice_01/profile", headers=auth(tc)).json()
        assert carol_view["is_private"] is True and carol_view["is_friend"] is False, carol_view
        assert client.get("/users/Alice_01/cover", headers=auth(tc)).status_code == 404

        r_no_req = client.patch(
            "/me/profile", headers=auth(ta), json={"allow_friend_requests": False}
        )
        assert r_no_req.status_code == 200 and r_no_req.json()["allow_friend_requests"] is False
        r_denied = client.post(
            "/friends/request", headers=auth(tc), json={"username": "Alice_01"}
        )
        assert r_denied.status_code == 403, r_denied.text
        carol_view = client.get("/users/Alice_01/profile", headers=auth(tc)).json()
        assert carol_view["can_send_friend_request"] is False, carol_view

        r_pw_bad = client.post(
            "/auth/change-password",
            headers=auth(ta),
            json={"current_password": "WrongPass123", "new_password": "NewPassword456"},
        )
        assert r_pw_bad.status_code == 400, r_pw_bad.text
        r_pw_weak = client.post(
            "/auth/change-password",
            headers=auth(ta),
            json={"current_password": "Password123", "new_password": "short"},
        )
        assert r_pw_weak.status_code == 400, r_pw_weak.text
        r_pw_same = client.post(
            "/auth/change-password",
            headers=auth(ta),
            json={"current_password": "Password123", "new_password": "Password123"},
        )
        assert r_pw_same.status_code == 400, r_pw_same.text
        r_pw = client.post(
            "/auth/change-password",
            headers=auth(ta),
            json={"current_password": "Password123", "new_password": "NewPassword456"},
        )
        assert r_pw.status_code == 200, r_pw.text
        old_token = ta
        ta = r_pw.json()["access_token"]
        assert client.get("/me", headers=auth(old_token)).status_code == 401
        assert client.post(
            "/auth/login", json={"username": "alice_01", "password": "Password123"}
        ).status_code == 401
        r_new_login = client.post(
            "/auth/login", json={"username": "alice_01", "password": "NewPassword456"}
        )
        assert r_new_login.status_code == 200, r_new_login.text
        ta = r_new_login.json()["access_token"]
        assert client.get("/me", headers=auth(ta)).status_code == 200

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

            r_fl_a = client.get("/friends", headers=auth(ta))
            assert r_fl_a.json()["friends"][0]["presence"]["server_host"] == "play.hypixel.net"

        try:
            with client.websocket_connect(f"/ws/presence?token={old_token}"):
                raise AssertionError("old token websocket should be rejected")
        except Exception as exc:
            assert "old token websocket" not in str(exc)

        # Friend server invites.
        r_inv_bad = client.post(
            "/servers/invites",
            headers=auth(ta),
            json={"username": "Carol_03", "host": "play.hypixel.net", "port": 25565},
        )
        assert r_inv_bad.status_code == 403, r_inv_bad.text
        r_inv = client.post(
            "/servers/invites",
            headers=auth(ta),
            json={
                "username": "Bob_02",
                "host": "play.hypixel.net",
                "port": 25565,
                "name": "Hypixel",
                "mc_version": "1.21.4",
            },
        )
        assert r_inv.status_code == 201, r_inv.text
        inv_id = r_inv.json()["id"]
        r_inv_list = client.get("/servers/invites", headers=auth(tb))
        assert r_inv_list.status_code == 200, r_inv_list.text
        incoming_inv = r_inv_list.json()["incoming"]
        assert len(incoming_inv) == 1 and incoming_inv[0]["host"] == "play.hypixel.net", incoming_inv
        assert incoming_inv[0]["sender_username"] == "Alice_01", incoming_inv
        r_inv_priv = client.post(
            "/servers/invites",
            headers=auth(ta),
            json={"username": "Bob_02", "host": "192.168.1.5", "port": 25565},
        )
        assert r_inv_priv.status_code == 400, r_inv_priv.text
        assert client.delete(f"/servers/invites/{inv_id}", headers=auth(tc)).status_code == 404
        assert client.delete(f"/servers/invites/{inv_id}", headers=auth(tb)).status_code == 200

        fid = r_fl_a.json()["friends"][0]["id"]
        r_del = client.delete(f"/friends/{fid}", headers=auth(ta))
        assert r_del.status_code == 200, r_del.text

        from cryptography.hazmat.primitives import hashes, serialization
        from cryptography.hazmat.primitives.asymmetric import padding

        r_meta = client.get("/")
        assert r_meta.status_code == 200, r_meta.text
        meta = r_meta.json()
        assert meta["meta"]["serverName"] == "Milwhy"
        assert "127.0.0.1" in meta["skinDomains"] or "localhost" in meta["skinDomains"]
        pub_key = serialization.load_pem_public_key(meta["signaturePublickey"].encode())

        alice_uuid = alice["user"]["uuid"]
        r_prof_ygg = client.get(f"/sessionserver/session/minecraft/profile/{alice_uuid}")
        assert r_prof_ygg.status_code == 200, r_prof_ygg.text
        prof = r_prof_ygg.json()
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
        ).status_code == 403
        assert client.post(
            "/sessionserver/session/minecraft/join",
            json={"accessToken": old_token, "selectedProfile": alice_uuid, "serverId": "abc123"},
        ).status_code == 403
        assert client.post(
            "/sessionserver/session/minecraft/join",
            json={"accessToken": tb, "selectedProfile": alice_uuid, "serverId": "abc123"},
        ).status_code == 403
        assert client.post(
            "/sessionserver/session/minecraft/join",
            json={"accessToken": ta, "selectedProfile": alice_uuid, "serverId": "abc123"},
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

        r_donations = client.get("/donations/recent")
        assert r_donations.status_code == 200, r_donations.text
        don_payload = r_donations.json()
        assert don_payload["enabled"] is False and don_payload["items"] == [], don_payload

        print("ALL_BACKEND_TESTS_PASSED")


if __name__ == "__main__":
    main()
