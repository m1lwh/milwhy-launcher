(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var RT_KEY = "milwhy_refresh_token";
  var USER_KEY = "milwhy_cached_user";

  var accessToken = null;
  var authMode = "login";
  var currentUser = null;
  var skinViewer = null;
  var localSkinBlobUrl = null;
  var localCapeBlobUrl = null;

  var noticeEl = document.getElementById("acc-notice");
  var authView = document.getElementById("auth-view");
  var profileView = document.getElementById("profile-view");
  var authForm = document.getElementById("auth-form");
  var authUser = document.getElementById("auth-username");
  var authPass = document.getElementById("auth-password");
  var authBtn = document.getElementById("auth-submit-btn");
  var profUser = document.getElementById("prof-username");
  var profUuid = document.getElementById("prof-uuid");
  var navAdminLink = document.getElementById("nav-admin-link");
  var profAdminBtn = document.getElementById("prof-admin-btn");
  var logoutBtn = document.getElementById("logout-btn");
  var skinForm = document.getElementById("skin-form");
  var skinFile = document.getElementById("skin-file");
  var skinModel = document.getElementById("skin-model");
  var capeForm = document.getElementById("cape-form");
  var capeFile = document.getElementById("cape-file");
  var walkBtn = document.getElementById("sv-walk-btn");
  var pauseBtn = document.getElementById("sv-pause-btn");

  function saveSession(data) {
    if (data && data.access_token) accessToken = data.access_token;
    try {
      if (data && data.refresh_token) localStorage.setItem(RT_KEY, data.refresh_token);
      if (data && data.user) localStorage.setItem(USER_KEY, JSON.stringify(data.user));
    } catch (e) {}
  }

  function clearSession() {
    accessToken = null;
    currentUser = null;
    try {
      localStorage.removeItem(RT_KEY);
      localStorage.removeItem(USER_KEY);
    } catch (e) {}
  }

  function getSavedRefresh() {
    try {
      return localStorage.getItem(RT_KEY) || "";
    } catch (e) {
      return "";
    }
  }

  function getCachedUser() {
    try {
      var raw = localStorage.getItem(USER_KEY);
      return raw ? JSON.parse(raw) : null;
    } catch (e) {
      return null;
    }
  }

  function notify(msg, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = msg;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("error", Boolean(isError));
  }

  function clearNotice() {
    if (noticeEl) noticeEl.style.display = "none";
  }

  function initViewer(skinSrc, model, capeSrc) {
    var canvas = document.getElementById("skin_container");
    if (!canvas || typeof skinview3d === "undefined") return;
    var src = skinSrc || "assets/steve.png";
    if (!skinViewer) {
      skinViewer = new skinview3d.SkinViewer({
        canvas: canvas,
        width: 380,
        height: 420,
        skin: src
      });
      skinViewer.animation = new skinview3d.WalkingAnimation();
      skinViewer.animation.speed = 0.65;
    } else {
      skinViewer.loadSkin(src, { model: model === "slim" ? "slim" : "default" });
    }
    if (skinViewer && model) {
      skinViewer.playerObject.skin.modelType = model === "slim" ? "slim" : "default";
    }
    if (skinViewer && capeSrc) {
      skinViewer.loadCape(capeSrc);
    }
  }

  function showAuth() {
    authView.style.display = "grid";
    profileView.style.display = "none";
    if (navAdminLink) navAdminLink.style.display = "none";
    if (profAdminBtn) profAdminBtn.style.display = "none";
  }

  function showProfile(user) {
    currentUser = user;
    try {
      localStorage.setItem(USER_KEY, JSON.stringify(user));
    } catch (e) {}
    authView.style.display = "none";
    profileView.style.display = "grid";
    profUser.textContent = user.username;
    profUuid.textContent = user.uuid;
    skinModel.value = user.skin_model === "slim" ? "slim" : "classic";
    var isAdm = Boolean(user.is_admin);
    if (navAdminLink) navAdminLink.style.display = isAdm ? "inline-flex" : "none";
    if (profAdminBtn) profAdminBtn.style.display = isAdm ? "inline-flex" : "none";
    initViewer(user.skin_url || "assets/steve.png", user.skin_model, user.cape_url);
  }

  async function apiFetch(path, opts) {
    var o = Object.assign({ credentials: "include" }, opts || {});
    o.headers = Object.assign({}, o.headers || {});
    if (accessToken) o.headers.Authorization = "Bearer " + accessToken;
    var res = await fetch(API + path, o);
    if (res.status === 401 && path !== "/auth/refresh" && path !== "/auth/login" && path !== "/auth/register") {
      var refreshed = await tryRefresh();
      if (refreshed) {
        o.headers.Authorization = "Bearer " + accessToken;
        res = await fetch(API + path, o);
      }
    }
    return res;
  }

  async function tryRefresh() {
    var rt = getSavedRefresh();
    var body = rt ? JSON.stringify({ refresh_token: rt }) : "{}";
    try {
      var res = await fetch(API + "/auth/refresh", {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: body
      });
      if (res.status === 401) {
        clearSession();
        return false;
      }
      if (!res.ok) return false;
      var data = await res.json();
      saveSession(data);
      if (data.user) showProfile(data.user);
      return true;
    } catch (e) {
      return false;
    }
  }

  document.querySelectorAll("[data-auth-tab]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      authMode = btn.getAttribute("data-auth-tab");
      document.querySelectorAll("[data-auth-tab]").forEach(function (b) {
        b.classList.toggle("active", b === btn);
      });
      authBtn.textContent = authMode === "register" ? "Создать аккаунт" : "Войти";
      authPass.setAttribute("autocomplete", authMode === "register" ? "new-password" : "current-password");
      clearNotice();
    });
  });

  if (authForm) {
    authForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      clearNotice();
      var path = authMode === "register" ? "/auth/register" : "/auth/login";
      authBtn.disabled = true;
      try {
        var res = await fetch(API + path, {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            username: authUser.value.trim(),
            password: authPass.value
          })
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          notify(data.detail || "Ошибка авторизации", true);
          return;
        }
        saveSession(data);
        authPass.value = "";
        showProfile(data.user);
        notify(authMode === "register" ? "Аккаунт создан" : "Вход выполнен", false);
      } catch (err) {
        notify("Не удалось подключиться к API: " + API, true);
      } finally {
        authBtn.disabled = false;
      }
    });
  }

  if (logoutBtn) {
    logoutBtn.addEventListener("click", async function () {
      var rt = getSavedRefresh();
      try {
        await apiFetch("/auth/logout", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: rt ? JSON.stringify({ refresh_token: rt }) : "{}"
        });
      } catch (e) {}
      clearSession();
      showAuth();
      notify("Вы вышли из аккаунта", false);
    });
  }

  if (skinFile) {
    skinFile.addEventListener("change", function () {
      var f = skinFile.files && skinFile.files[0];
      if (!f) return;
      if (localSkinBlobUrl) URL.revokeObjectURL(localSkinBlobUrl);
      localSkinBlobUrl = URL.createObjectURL(f);
      initViewer(localSkinBlobUrl, skinModel.value, currentUser && currentUser.cape_url);
    });
  }

  if (skinModel) {
    skinModel.addEventListener("change", function () {
      initViewer(
        localSkinBlobUrl || (currentUser && currentUser.skin_url) || "assets/steve.png",
        skinModel.value,
        localCapeBlobUrl || (currentUser && currentUser.cape_url)
      );
    });
  }

  if (capeFile) {
    capeFile.addEventListener("change", function () {
      var f = capeFile.files && capeFile.files[0];
      if (!f) return;
      if (localCapeBlobUrl) URL.revokeObjectURL(localCapeBlobUrl);
      localCapeBlobUrl = URL.createObjectURL(f);
      if (skinViewer) skinViewer.loadCape(localCapeBlobUrl);
    });
  }

  if (skinForm) {
    skinForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      clearNotice();
      var f = skinFile.files && skinFile.files[0];
      if (!f) {
        notify("Выберите PNG-файл 64x64 или 64x32", true);
        return;
      }
      var fd = new FormData();
      fd.append("file", f);
      fd.append("model", skinModel.value);
      fd.append("kind", "skin");
      try {
        var res = await apiFetch("/me/skin", { method: "POST", body: fd });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          notify(data.detail || "Не удалось обновить скин", true);
          return;
        }
        showProfile(data);
        notify("Скин обновлён", false);
      } catch (err) {
        notify("Ошибка загрузки скина", true);
      }
    });
  }

  if (capeForm) {
    capeForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      clearNotice();
      var f = capeFile.files && capeFile.files[0];
      if (!f) {
        notify("Выберите PNG-файл 64x32", true);
        return;
      }
      var fd = new FormData();
      fd.append("file", f);
      fd.append("kind", "cape");
      fd.append("model", skinModel.value);
      try {
        var res = await apiFetch("/me/skin", { method: "POST", body: fd });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          notify(data.detail || "Не удалось загрузить плащ", true);
          return;
        }
        showProfile(data);
        notify("Плащ загружен", false);
      } catch (err) {
        notify("Ошибка загрузки плаща", true);
      }
    });
  }

  if (walkBtn) {
    walkBtn.addEventListener("click", function () {
      if (skinViewer && skinViewer.animation) skinViewer.animation.paused = false;
    });
  }
  if (pauseBtn) {
    pauseBtn.addEventListener("click", function () {
      if (skinViewer && skinViewer.animation) skinViewer.animation.paused = true;
    });
  }

  (async function boot() {
    var cached = getCachedUser();
    if (cached && getSavedRefresh()) {
      showProfile(cached);
    }
    var ok = await tryRefresh();
    if (!ok) showAuth();
  })();
})();
