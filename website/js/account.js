(function () {
  if (window.MILWHY_REDIRECTING) return;
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var LEGACY_RT_KEY = "milwhy_refresh_token";
  var LEGACY_USER_KEY = "milwhy_cached_user";

  var accessToken = null;
  var refreshInFlight = null;
  var refreshUnavailable = false;
  var refreshFailureStatus = 0;
  var authMode = "login";
  var currentUser = null;
  var skinViewer = null;
  var localSkinBlobUrl = null;
  var localCapeBlobUrl = null;
  var avatarBlobUrl = null;
  var coverBlobUrl = null;
  var mediaSeq = { avatar: 0, cover: 0 };
  var capeAnimationBlobUrl = null;
  var capeAnimationRaf = 0;
  var capeAnimationSeq = 0;
  var capeAnimationImg = null;
  var capeAnimationCtx = null;
  var capeAnimationLast = null;
  var capeAnimationFrames = null;
  var localCapeBlob = null;
  var viewerState = {
    skinSrc: "assets/steve.png",
    model: "classic",
    capeSrc: null,
    capeAnimSrc: null,
    capeBlob: null
  };

  function $(id) {
    return document.getElementById(id);
  }

  var noticeEl = $("acc-notice");
  var authView = $("auth-view");
  var profileView = $("profile-view");
  var authForm = $("auth-form");
  var authUser = $("auth-username");
  var authPass = $("auth-password");
  var authBtn = $("auth-submit-btn");
  var profUser = $("prof-username");
  var profUuid = $("prof-uuid");
  var navAdminLink = $("nav-admin-link");
  var profAdminBtn = $("prof-admin-btn");
  var logoutBtn = $("logout-btn");
  var publicProfileLink = $("public-profile-link");
  var profileForm = $("profile-form");
  var profileStatus = $("profile-status");
  var profileBio = $("profile-bio");
  var profileVisibility = $("profile-visibility");
  var profileAllow = $("profile-allow-requests");
  var profileSaveBtn = $("profile-save-btn");
  var avatarForm = $("avatar-form");
  var avatarFile = $("avatar-file");
  var avatarSubmitBtn = $("avatar-submit-btn");
  var avatarStatus = $("avatar-status");
  var profAvatarImg = $("prof-avatar-img");
  var coverForm = $("cover-form");
  var coverFile = $("cover-file");
  var coverSubmitBtn = $("cover-submit-btn");
  var coverStatus = $("cover-status");
  var profCoverImg = $("prof-cover-img");
  var passwordForm = $("password-form");
  var pwCurrent = $("pw-current");
  var pwNew = $("pw-new");
  var pwConfirm = $("pw-confirm");
  var pwSubmitBtn = $("pw-submit-btn");
  var skinForm = $("skin-form");
  var skinFile = $("skin-file");
  var skinModel = $("skin-model");
  var capeForm = $("cape-form");
  var capeFile = $("cape-file");
  var walkBtn = $("sv-walk-btn");
  var pauseBtn = $("sv-pause-btn");

  try {
    localStorage.removeItem(LEGACY_RT_KEY);
    localStorage.removeItem(LEGACY_USER_KEY);
  } catch (e) {}

  function notify(msg, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = msg;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("error", Boolean(isError));
  }

  function clearNotice() {
    if (noticeEl) noticeEl.style.display = "none";
  }

  function saveSession(data) {
    if (data && data.access_token) accessToken = data.access_token;
    if (data && data.user) currentUser = data.user;
    try { window.dispatchEvent(new CustomEvent("milwhy:session", { detail: { token: accessToken, user: currentUser } })); } catch (e) {}
  }

  function clearSession() {
    accessToken = null;
    currentUser = null;
    try { window.dispatchEvent(new CustomEvent("milwhy:session", { detail: { token: null, user: null } })); } catch (e) {}
  }

  window.addEventListener("milwhy:token-rotated", function (ev) {
    if (ev.detail && ev.detail.token) accessToken = ev.detail.token;
  });

  function isAuthPath(path) {
    return path === "/auth/refresh" || path === "/auth/login" || path === "/auth/register";
  }

  function tryRefresh() {
    if (refreshInFlight) return refreshInFlight;
    refreshUnavailable = false;
    refreshFailureStatus = 0;
    refreshInFlight = (async function () {
      try {
        var res = await window.MilwhySession.request(API, "refresh");
        if (!res.ok) {
          if (res.status === 401) clearSession();
          else {
            refreshUnavailable = true;
            refreshFailureStatus = res.status;
          }
          return false;
        }
        var data = await res.json().catch(function () { return {}; });
        if (!data.access_token) {
          refreshUnavailable = true;
          return false;
        }
        saveSession(data);
        return true;
      } catch (e) {
        refreshUnavailable = true;
        return false;
      }
    })();
    refreshInFlight.finally(function () {
      refreshInFlight = null;
    });
    return refreshInFlight;
  }

  async function apiFetch(path, opts) {
    var o = Object.assign({ credentials: "include" }, opts || {});
    o.headers = Object.assign({}, o.headers || {});
    if (accessToken) o.headers.Authorization = "Bearer " + accessToken;
    async function send() {
      if (path === "/auth/change-password") {
        return window.MilwhySession.request(API, "change-password", JSON.parse(o.body), accessToken);
      }
      return fetch(API + path, o);
    }
    var res = await send();
    if (res.status === 401 && !isAuthPath(path)) {
      var refreshed = await tryRefresh();
      if (refreshed) {
        o.headers.Authorization = "Bearer " + accessToken;
        res = await send();
      }
    }
    return res;
  }

  async function fetchMedia(url) {
    async function doFetch() {
      var headers = {};
      if (accessToken) headers.Authorization = "Bearer " + accessToken;
      return fetch(url, { headers: headers, credentials: "omit" });
    }
    var res = await doFetch();
    if (res.status === 401) {
      if (await tryRefresh()) res = await doFetch();
    }
    return res;
  }

  function setMedia(kind, imgEl, url) {
    var seq = ++mediaSeq[kind];
    var oldUrl = kind === "avatar" ? avatarBlobUrl : coverBlobUrl;
    function clearImg() {
      if (oldUrl) URL.revokeObjectURL(oldUrl);
      if (kind === "avatar") avatarBlobUrl = null;
      else coverBlobUrl = null;
      if (imgEl) {
        imgEl.hidden = true;
        imgEl.removeAttribute("src");
      }
    }
    if (!url || !imgEl) {
      clearImg();
      return;
    }
    fetchMedia(url)
      .then(function (res) {
        if (!res.ok) throw new Error("media");
        return res.blob();
      })
      .then(function (blob) {
        if (seq !== mediaSeq[kind]) return;
        var nextUrl = URL.createObjectURL(blob);
        var previous = kind === "avatar" ? avatarBlobUrl : coverBlobUrl;
        if (previous) URL.revokeObjectURL(previous);
        if (kind === "avatar") avatarBlobUrl = nextUrl;
        else coverBlobUrl = nextUrl;
        imgEl.src = nextUrl;
        imgEl.hidden = false;
      })
      .catch(function () {
        if (seq === mediaSeq[kind]) clearImg();
      });
  }

  function moderateLabel(status, url) {
    if (status === "pending") return url ? "На модерации (показывается одобренная версия)" : "На модерации";
    if (status === "rejected") return "Отклонено администратором, загрузите другое изображение";
    if (url || status === "approved") return "Одобрено";
    return "Не загружена";
  }

  function applyMediaState(user) {
    if (avatarStatus) {
      avatarStatus.textContent = moderateLabel(user.avatar_status, user.avatar_url);
      avatarStatus.classList.toggle("is-pending", user.avatar_status === "pending");
      avatarStatus.classList.toggle("is-rejected", user.avatar_status === "rejected");
    }
    if (coverStatus) {
      coverStatus.textContent = moderateLabel(user.cover_status, user.cover_url);
      coverStatus.classList.toggle("is-pending", user.cover_status === "pending");
      coverStatus.classList.toggle("is-rejected", user.cover_status === "rejected");
    }
    setMedia("avatar", profAvatarImg, user.avatar_url);
    setMedia("cover", profCoverImg, user.cover_url);
  }

  function stopCapeAnimation() {
    capeAnimationSeq++;
    if (capeAnimationRaf) cancelAnimationFrame(capeAnimationRaf);
    capeAnimationRaf = 0;
    capeAnimationFrames = null;
    capeAnimationCtx = null;
    capeAnimationLast = null;
    if (capeAnimationImg) {
      capeAnimationImg.onload = null;
      capeAnimationImg.removeAttribute("src");
      if (capeAnimationImg.parentNode) capeAnimationImg.parentNode.removeChild(capeAnimationImg);
      capeAnimationImg = null;
    }
    if (capeAnimationBlobUrl) URL.revokeObjectURL(capeAnimationBlobUrl);
    capeAnimationBlobUrl = null;
    return capeAnimationSeq;
  }

  async function decodeGifFrames(blob) {
    if (typeof ImageDecoder === "undefined") return null;
    var decoder = null;
    try {
      if (!(await ImageDecoder.isTypeSupported("image/gif"))) return null;
      var data = await blob.arrayBuffer();
      decoder = new ImageDecoder({ data: data, type: "image/gif" });
      await decoder.tracks.ready;
      var track = decoder.tracks.selectedTrack;
      var count = track && track.frameCount ? track.frameCount : 0;
      if (!count || count < 2) return null;
      var frames = [];
      for (var i = 0; i < count; i++) {
        var result = await decoder.decode({ frameIndex: i });
        var videoFrame = result.image;
        var durationUs = videoFrame.duration || 100000;
        var canvas = document.createElement("canvas");
        canvas.width = 64;
        canvas.height = 32;
        var ctx = canvas.getContext("2d");
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(videoFrame, 0, 0, 64, 32);
        frames.push({
          canvas: canvas,
          durationMs: Math.max(40, Math.min(durationUs / 1000, 2000))
        });
        videoFrame.close();
      }
      return frames.length >= 2 ? frames : null;
    } catch (e) {
      return null;
    } finally {
      if (decoder) {
        try { decoder.close(); } catch (e) {}
      }
    }
  }

  function updateCapeTextureInPlace(frameCanvas) {
    if (!skinViewer) return;
    try {
      if (!skinViewer.capeTexture || !skinViewer.capeCanvas) throw new Error("cape texture");
      var canvas = skinViewer.capeCanvas;
      var ctx = canvas.getContext("2d");
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(frameCanvas, 0, 0, canvas.width, canvas.height);
      skinViewer.capeTexture.needsUpdate = true;
    } catch (e) {
      skinViewer.loadCape(frameCanvas);
    }
  }

  function startGifFallback(imgUrl, seq) {
    if (!skinViewer || seq !== capeAnimationSeq) return;
    var img = document.createElement("img");
    img.alt = "";
    img.style.cssText = "position:fixed;left:0;top:0;width:2px;height:2px;opacity:0.01;pointer-events:none;z-index:-1;";
    img.onload = function () {
      if (seq !== capeAnimationSeq || !skinViewer) return;
      var canvas = document.createElement("canvas");
      canvas.width = 64;
      canvas.height = 32;
      var ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.imageSmoothingEnabled = false;
      function draw() {
        ctx.clearRect(0, 0, 64, 32);
        ctx.drawImage(img, 0, 0, 64, 32);
      }
      draw();
      skinViewer.loadCape(canvas);
      capeAnimationCtx = ctx;
      capeAnimationLast = ctx.getImageData(0, 0, 64, 32).data;
      function tick() {
        if (seq !== capeAnimationSeq || !skinViewer) return;
        draw();
        var cur = ctx.getImageData(0, 0, 64, 32).data;
        var changed = false;
        for (var i = 0; i < cur.length; i += 4) {
          if (cur[i] !== capeAnimationLast[i] || cur[i + 1] !== capeAnimationLast[i + 1] ||
              cur[i + 2] !== capeAnimationLast[i + 2] || cur[i + 3] !== capeAnimationLast[i + 3]) {
            changed = true;
            break;
          }
        }
        if (changed) {
          capeAnimationLast = cur;
          updateCapeTextureInPlace(canvas);
        }
        capeAnimationRaf = requestAnimationFrame(tick);
      }
      capeAnimationRaf = requestAnimationFrame(tick);
    };
    img.onerror = function () {};
    img.src = imgUrl;
    document.body.appendChild(img);
    capeAnimationImg = img;
  }

  function startCapeAnimation(blob, fallbackUrl, seq) {
    if (!skinViewer || seq !== capeAnimationSeq) return;
    decodeGifFrames(blob).then(function (frames) {
      if (seq !== capeAnimationSeq || !skinViewer) return;
      if (!frames || frames.length < 2) {
        startGifFallback(fallbackUrl, seq);
        return;
      }
      capeAnimationFrames = frames;
      var idx = 0;
      var frameStart = performance.now();
      skinViewer.loadCape(frames[0].canvas);
      function tick(now) {
        if (seq !== capeAnimationSeq || !skinViewer || !capeAnimationFrames) return;
        while (now - frameStart >= capeAnimationFrames[idx].durationMs) {
          frameStart += capeAnimationFrames[idx].durationMs;
          idx = (idx + 1) % capeAnimationFrames.length;
          updateCapeTextureInPlace(capeAnimationFrames[idx].canvas);
        }
        capeAnimationRaf = requestAnimationFrame(tick);
      }
      capeAnimationRaf = requestAnimationFrame(tick);
    }).catch(function () {
      if (seq === capeAnimationSeq) startGifFallback(fallbackUrl, seq);
    });
  }

  function loadAnimatedCapeFromBlob(blob, fallbackUrl) {
    var seq = stopCapeAnimation();
    if (!skinViewer || !blob) return;
    startCapeAnimation(blob, fallbackUrl, seq);
  }

  function loadAnimatedCapeFromUrl(url) {
    var seq = stopCapeAnimation();
    if (!skinViewer || !url) return;
    fetchMedia(url)
      .then(function (res) {
        if (!res.ok) throw new Error("cape");
        return res.blob();
      })
      .then(function (blob) {
        if (seq !== capeAnimationSeq || !skinViewer) return;
        var objectUrl = URL.createObjectURL(blob);
        if (capeAnimationBlobUrl) URL.revokeObjectURL(capeAnimationBlobUrl);
        capeAnimationBlobUrl = objectUrl;
        startCapeAnimation(blob, objectUrl, seq);
      })
      .catch(function () {
        if (seq !== capeAnimationSeq || !skinViewer) return;
        if (viewerState.capeSrc) skinViewer.loadCape(viewerState.capeSrc);
      });
  }

  function ensureSkinViewer() {
    var canvas = $("skin_container");
    if (!canvas || typeof skinview3d === "undefined") return false;
    if (!skinViewer) {
      skinViewer = new skinview3d.SkinViewer({
        canvas: canvas,
        width: 380,
        height: 420,
        skin: viewerState.skinSrc
      });
      skinViewer.animation = new skinview3d.WalkingAnimation();
      skinViewer.animation.speed = 0.65;
    }
    return true;
  }

  function applyViewerModel() {
    if (!skinViewer) return;
    skinViewer.loadSkin(viewerState.skinSrc, {
      model: viewerState.model === "slim" ? "slim" : "default"
    });
  }

  function applyViewerCape() {
    if (!skinViewer) return;
    if (viewerState.capeAnimSrc) {
      if (viewerState.capeBlob) {
        loadAnimatedCapeFromBlob(viewerState.capeBlob, viewerState.capeAnimSrc);
      } else {
        loadAnimatedCapeFromUrl(viewerState.capeAnimSrc);
      }
    } else if (viewerState.capeSrc) {
      stopCapeAnimation();
      skinViewer.loadCape(viewerState.capeSrc);
    } else {
      stopCapeAnimation();
      skinViewer.loadCape(null);
    }
  }

  function initViewer(skinSrc, model, capeSrc, capeAnimationSrc) {
    viewerState.skinSrc = skinSrc || "assets/steve.png";
    viewerState.model = model === "slim" ? "slim" : "classic";
    viewerState.capeSrc = capeSrc || null;
    viewerState.capeAnimSrc = capeAnimationSrc || null;
    viewerState.capeBlob = null;
    if (!ensureSkinViewer()) return;
    applyViewerModel();
    applyViewerCape();
  }

  function resetViewerFromUser(user) {
    var prevLocalSkin = localSkinBlobUrl;
    var prevLocalCape = localCapeBlobUrl;
    localSkinBlobUrl = null;
    localCapeBlobUrl = null;
    localCapeBlob = null;
    initViewer(
      user.skin_url || "assets/steve.png",
      user.skin_model,
      user.cape_url,
      user.cape_animation_url
    );
    if (prevLocalSkin) URL.revokeObjectURL(prevLocalSkin);
    if (prevLocalCape) URL.revokeObjectURL(prevLocalCape);
  }

  function showAuth() {
    stopCapeAnimation();
    authView.style.display = "grid";
    profileView.style.display = "none";
    if (navAdminLink) navAdminLink.style.display = "none";
    if (profAdminBtn) profAdminBtn.style.display = "none";
  }

  function showProfile(user) {
    if (!user) return;
    currentUser = user;
    authView.style.display = "none";
    profileView.style.display = "grid";
    profUser.textContent = user.username || "-";
    profUuid.textContent = user.uuid || "-";
    var plusBadgeEl = document.getElementById("prof-plus-badge");
    if (plusBadgeEl) plusBadgeEl.style.display = user.has_plus ? "inline-flex" : "none";
    var plusStatusEl = document.getElementById("plus-promo-status");
    var plusBtnEl = document.getElementById("plus-promo-btn");
    if (plusStatusEl && plusBtnEl) {
      if (user.is_owner) {
        plusStatusEl.textContent = "Активно (OWNER)";
        plusBtnEl.textContent = "Страница PLUS";
      } else if (user.has_plus) {
        var used = Number(user.plus_ai_used) || 0;
        var isUnlimited = Boolean(user.plus_lifetime || user.plus_ai_unlimited);
        var lim = Number(user.plus_ai_limit) || (user.plus_tier === "year" ? 500 : 100);
        var life = user.plus_lifetime ? "Навсегда · " : "";
        var quota = isUnlimited ? "безлимит" : (used + "/" + lim + " в нед.");
        plusStatusEl.textContent = life + "Подписка активна · чат ИИ: " + quota;
        plusBtnEl.textContent = user.plus_lifetime ? "Страница PLUS" : "Продлить PLUS";
      } else {
        plusStatusEl.textContent = "119 ₽ / 999 ₽ год / 5000 ₽ навсегда";
        plusBtnEl.textContent = "Оформить PLUS";
      }
    }
    if (skinModel) skinModel.value = user.skin_model === "slim" ? "slim" : "classic";
    if (profileStatus) profileStatus.value = user.profile_status || "";
    if (profileBio) profileBio.value = user.profile_bio || "";
    if (profileVisibility) {
      profileVisibility.value =
        user.profile_visibility === "friends" || user.profile_visibility === "private"
          ? user.profile_visibility
          : "public";
    }
    if (profileAllow) profileAllow.checked = user.allow_friend_requests !== false;
    if (publicProfileLink) {
      publicProfileLink.href = "profile.html?u=" + encodeURIComponent(user.username || "");
    }
    var isAdm = Boolean(user.is_admin);
    if (navAdminLink) navAdminLink.style.display = isAdm ? "inline-flex" : "none";
    if (profAdminBtn) profAdminBtn.style.display = isAdm ? "inline-flex" : "none";
    applyMediaState(user);
    resetViewerFromUser(user);
  }

  async function submitProfileMedia(kind, fileInput, btn) {
    clearNotice();
    var f = fileInput && fileInput.files && fileInput.files[0];
    if (!f) {
      notify("Выберите файл изображения", true);
      return;
    }
    if (f.size > 4 * 1024 * 1024) {
      notify("Файл превышает лимит 4 MB", true);
      return;
    }
    var fd = new FormData();
    fd.append("file", f);
    btn.disabled = true;
    try {
      var res = await apiFetch("/me/profile/" + kind, { method: "POST", body: fd });
      var data = await res.json().catch(function () { return {}; });
      if (!res.ok) {
        if (res.status === 401) showAuth();
        notify(data.detail || "Не удалось загрузить изображение", true);
        return;
      }
      fileInput.value = "";
      showProfile(data);
      notify("Изображение отправлено на модерацию. Оно появится после одобрения.", false);
    } catch (e) {
      notify("Ошибка загрузки изображения", true);
    } finally {
      btn.disabled = false;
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
        var payload = {
          username: authUser.value.trim(),
          password: authPass.value
        };
        var totpInput = $("auth-totp");
        if (authMode === "login" && totpInput && totpInput.value.trim()) {
          payload.totp_code = totpInput.value.trim();
        }
        var res = await window.MilwhySession.request(API, path.slice("/auth/".length), payload);
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          if (data.detail && String(data.detail).indexOf("2FA") >= 0) {
            var g2 = $("auth-2fa-group");
            if (g2) g2.style.display = "block";
          }
          notify(data.detail || "Ошибка авторизации", true);
          return;
        }
        saveSession(data);
        authPass.value = "";
        if (totpInput) totpInput.value = "";
        var g2ok = $("auth-2fa-group");
        if (g2ok) g2ok.style.display = "none";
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
      try {
        var response = await window.MilwhySession.request(API, "logout");
        if (!response.ok) throw new Error("Logout failed");
      } catch (e) {
        notify("Не удалось завершить сессию. Повторите выход.", true);
        return;
      }
      clearSession();
      showAuth();
      clearNotice();
      notify("Вы вышли из аккаунта", false);
    });
  }

  if (profileForm) {
    profileForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      clearNotice();
      profileSaveBtn.disabled = true;
      try {
        var res = await apiFetch("/me/profile", {
          method: "PATCH",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            status: profileStatus.value,
            bio: profileBio.value,
            profile_visibility: profileVisibility.value,
            allow_friend_requests: Boolean(profileAllow.checked)
          })
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          if (res.status === 401) showAuth();
          notify(data.detail || "Не удалось сохранить профиль", true);
          return;
        }
        showProfile(data);
        notify("Профиль сохранён", false);
      } catch (err) {
        notify("Ошибка сохранения профиля", true);
      } finally {
        profileSaveBtn.disabled = false;
      }
    });
  }

  if (avatarForm) {
    avatarForm.addEventListener("submit", function (e) {
      e.preventDefault();
      submitProfileMedia("avatar", avatarFile, avatarSubmitBtn);
    });
  }

  if (coverForm) {
    coverForm.addEventListener("submit", function (e) {
      e.preventDefault();
      submitProfileMedia("cover", coverFile, coverSubmitBtn);
    });
  }

  if (passwordForm) {
    passwordForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      clearNotice();
      if (pwNew.value !== pwConfirm.value) {
        notify("Новый пароль и подтверждение не совпадают", true);
        return;
      }
      pwSubmitBtn.disabled = true;
      try {
        var res = await apiFetch("/auth/change-password", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            current_password: pwCurrent.value,
            new_password: pwNew.value
          })
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          if (res.status === 401) {
            showAuth();
            notify("Сессия истекла, войдите снова", true);
          } else {
            notify(data.detail || "Не удалось изменить пароль", true);
          }
          return;
        }
        saveSession(data);
        pwCurrent.value = "";
        pwNew.value = "";
        pwConfirm.value = "";
        if (data.user) showProfile(data.user);
        notify("Пароль изменён. Остальные сессии завершены.", false);
      } catch (err) {
        notify("Ошибка смены пароля", true);
      } finally {
        pwSubmitBtn.disabled = false;
      }
    });
  }

  if (skinFile) {
    skinFile.addEventListener("change", function () {
      var f = skinFile.files && skinFile.files[0];
      if (!f) return;
      if (localSkinBlobUrl) URL.revokeObjectURL(localSkinBlobUrl);
      localSkinBlobUrl = URL.createObjectURL(f);
      viewerState.skinSrc = localSkinBlobUrl;
      viewerState.model = skinModel.value === "slim" ? "slim" : "classic";
      if (ensureSkinViewer()) applyViewerModel();
    });
  }

  if (skinModel) {
    skinModel.addEventListener("change", function () {
      viewerState.model = skinModel.value === "slim" ? "slim" : "classic";
      if (ensureSkinViewer()) applyViewerModel();
    });
  }

  if (capeFile) {
    capeFile.addEventListener("change", function () {
      var f = capeFile.files && capeFile.files[0];
      if (!f) return;
      if (localCapeBlobUrl) URL.revokeObjectURL(localCapeBlobUrl);
      localCapeBlobUrl = URL.createObjectURL(f);
      localCapeBlob = f;
      var isGif = f.type === "image/gif" || /\.gif$/i.test(f.name);
      if (isGif) {
        viewerState.capeSrc = null;
        viewerState.capeAnimSrc = localCapeBlobUrl;
        viewerState.capeBlob = f;
      } else {
        viewerState.capeAnimSrc = null;
        viewerState.capeBlob = null;
        viewerState.capeSrc = localCapeBlobUrl;
      }
      if (ensureSkinViewer()) applyViewerCape();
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
          if (res.status === 401) showAuth();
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
      var isGif = Boolean(f && (f.type === "image/gif" || /\.gif$/i.test(f.name)));
      if (!f) {
        notify("Выберите PNG 64x32 или GIF-файл", true);
        return;
      }
      if (f.size > (isGif ? 5 * 1024 * 1024 : 128 * 1024)) {
        notify(isGif ? "GIF плаща превышает лимит 5 MB" : "PNG плаща превышает лимит 128 KB", true);
        return;
      }
      var fd = new FormData();
      fd.append("file", f);
      fd.append("kind", isGif ? "cape_gif" : "cape");
      fd.append("model", skinModel.value);
      try {
        var res = await apiFetch("/me/skin", { method: "POST", body: fd });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          if (res.status === 401) showAuth();
          notify(data.detail || "Не удалось загрузить плащ", true);
          return;
        }
        showProfile(data);
        notify(isGif ? "Анимированный плащ загружен" : "Плащ загружен", false);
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

  async function boot() {
    authView.style.display = "none";
    profileView.style.display = "none";
    notify("Проверяем сессию…", false);
    var ok = await tryRefresh();
    if (ok && currentUser) {
      clearNotice();
      showProfile(currentUser);
    } else {
      showAuth();
      if (!refreshUnavailable) {
        clearNotice();
        return;
      }
      var message = "Не удалось связаться с сервером. Попробуйте ещё раз.";
      if (refreshFailureStatus === 429) {
        message = "Слишком много запросов. Повторите через 5 минут.";
      } else if (refreshFailureStatus === 403) {
        message = "Сервер отклонил проверку сессии (403). Обновите страницу позже.";
      } else if (refreshFailureStatus) {
        message = "Сервер не смог проверить сессию (" + refreshFailureStatus + "). Попробуйте позже.";
      }
      notify(message, true);
      var retry = document.createElement("button");
      retry.type = "button";
      retry.className = "btn btn-sm";
      retry.textContent = "Повторить";
      retry.addEventListener("click", function () {
        retry.disabled = true;
        boot();
      });
      noticeEl.appendChild(document.createTextNode(" "));
      noticeEl.appendChild(retry);
    }
  }
  boot();
})();
