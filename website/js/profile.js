(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";

  var accessToken = null;
  var me = null;
  var refreshInFlight = null;
  var mediaSeq = { avatar: 0, cover: 0 };
  var mediaUrls = { avatar: null, cover: null };

  function $(id) {
    return document.getElementById(id);
  }

  var noticeEl = $("profile-notice");
  var emptyEl = $("profile-empty");
  var cardEl = $("profile-card");
  var formEl = $("profile-search-form");
  var queryEl = $("profile-query");
  var navAdminLink = $("nav-admin-link");
  var coverBox = $("profile-cover-box");
  var coverImg = $("profile-cover-img");
  var avatarBox = $("profile-avatar-box");
  var avatarImg = $("profile-avatar-img");
  var avatarFallback = $("profile-avatar-fallback");
  var tagsEl = $("profile-tags");
  var nameEl = $("profile-username");
  var statusEl = $("profile-status");
  var bioEl = $("profile-bio");
  var actionsEl = $("profile-actions");
  var detailsEl = $("profile-details");
  var hiddenEl = $("profile-hidden-note");
  var hiddenText = $("profile-hidden-text");
  var uuidEl = $("profile-uuid");
  var visibilityEl = $("profile-visibility");
  var relationshipEl = $("profile-relationship");
  var createdEl = $("profile-created");

  function notify(msg, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = msg;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("error", Boolean(isError));
  }

  function clearNotice() {
    if (noticeEl) noticeEl.style.display = "none";
  }

  function visibilityLabel(v) {
    if (v === "friends") return "Только друзья";
    if (v === "private") return "Закрытый";
    return "Публичный";
  }

  function relationshipLabel(data) {
    if (data.is_self) return "Это ваш профиль";
    if (data.relationship === "friends") return "В друзьях";
    if (data.relationship === "outgoing") return "Заявка отправлена";
    if (data.relationship === "incoming") return "Есть входящая заявка";
    return "Не в друзьях";
  }

  function fmtDate(ts) {
    if (!ts) return "-";
    try {
      return new Date(Number(ts) * 1000).toLocaleDateString("ru-RU", {
        year: "numeric",
        month: "2-digit",
        day: "2-digit"
      });
    } catch (e) {
      return "-";
    }
  }

  function refreshSession() {
    if (refreshInFlight) return refreshInFlight;
    refreshInFlight = (async function () {
      try {
        var res = await fetch(API + "/auth/refresh", {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json" },
          body: "{}"
        });
        if (!res.ok) {
          accessToken = null;
          me = null;
          return false;
        }
        var data = await res.json().catch(function () { return {}; });
        accessToken = data.access_token || null;
        me = data.user || null;
        return Boolean(accessToken);
      } catch (e) {
        return false;
      }
    })();
    refreshInFlight.finally(function () {
      refreshInFlight = null;
    });
    return refreshInFlight;
  }

  function authHeaders(extra) {
    var h = Object.assign({}, extra || {});
    if (accessToken) h.Authorization = "Bearer " + accessToken;
    return h;
  }

  function setMedia(kind, url) {
    var seq = ++mediaSeq[kind];
    var img = kind === "avatar" ? avatarImg : coverImg;
    var box = kind === "avatar" ? avatarBox : coverBox;
    var old = mediaUrls[kind];
    if (old) URL.revokeObjectURL(old);
    mediaUrls[kind] = null;
    if (img) {
      img.hidden = true;
      img.removeAttribute("src");
    }
    if (box) box.classList.remove("has-image");
    if (kind === "avatar" && avatarFallback) avatarFallback.hidden = false;
    if (!url) return;

    fetch(url, { headers: authHeaders(), credentials: "omit" })
      .then(function (res) {
        if (!res.ok) throw new Error("media");
        return res.blob();
      })
      .then(function (blob) {
        if (seq !== mediaSeq[kind]) return;
        var next = URL.createObjectURL(blob);
        mediaUrls[kind] = next;
        img.src = next;
        img.hidden = false;
        if (box) box.classList.add("has-image");
        if (kind === "avatar" && avatarFallback) avatarFallback.hidden = true;
      })
      .catch(function () {
        if (seq !== mediaSeq[kind]) return;
        if (kind === "avatar" && avatarFallback) avatarFallback.hidden = false;
      });
  }

  function addTag(text, cls) {
    var span = document.createElement("span");
    span.className = "dm-tag" + (cls ? " " + cls : "");
    span.textContent = text;
    tagsEl.appendChild(span);
  }

  function makeButton(label, cls, onClick) {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-sm" + (cls ? " " + cls : "");
    btn.textContent = label;
    if (onClick) btn.addEventListener("click", onClick);
    return btn;
  }

  function makeLink(label, href, cls) {
    var a = document.createElement("a");
    a.className = "btn btn-sm" + (cls ? " " + cls : "");
    a.href = href;
    a.textContent = label;
    return a;
  }

  function renderActions(data) {
    actionsEl.textContent = "";
    if (data.is_self) {
      actionsEl.appendChild(makeLink("Редактировать профиль", "account.html", "btn-primary"));
      return;
    }
    if (data.relationship === "friends") {
      var f = document.createElement("span");
      f.className = "status-stamp";
      f.textContent = "В друзьях";
      actionsEl.appendChild(f);
      return;
    }
    if (data.relationship === "outgoing") {
      var o = document.createElement("span");
      o.className = "status-stamp warn";
      o.textContent = "Заявка отправлена";
      actionsEl.appendChild(o);
      return;
    }
    if (data.relationship === "incoming") {
      actionsEl.appendChild(makeLink("Ответить на заявку", "account.html", "btn-primary"));
      return;
    }
    if (data.can_send_friend_request) {
      var add = makeButton("Добавить в друзья", "btn-primary", function () {
        add.disabled = true;
        sendFriendRequest(data.username, add);
      });
      actionsEl.appendChild(add);
    } else if (!data.allow_friend_requests) {
      var off = document.createElement("span");
      off.className = "status-stamp warn";
      off.textContent = "Заявки отключены";
      actionsEl.appendChild(off);
    }
  }

  function renderProfile(data) {
    clearNotice();
    emptyEl.style.display = "none";
    cardEl.style.display = "block";

    nameEl.textContent = data.username || "-";
    if (avatarFallback) {
      avatarFallback.textContent = (data.username || "?").charAt(0).toUpperCase();
    }

    tagsEl.textContent = "";
    addTag(visibilityLabel(data.profile_visibility), data.profile_visibility === "public" ? "dm-tag-van" : "");
    if (data.is_admin) addTag("ADMIN", "dm-tag-van");
    if (data.is_friend) addTag("ДРУГ", "dm-tag-van");

    if (data.is_private) {
      detailsEl.style.display = "none";
      hiddenEl.style.display = "block";
      hiddenText.textContent =
        data.profile_visibility === "private"
          ? "Профиль закрыт. Статус, описание, аватарка и обложка видны только владельцу."
          : "Профиль доступен только друзьям. Отправьте заявку, чтобы открыть детали после принятия.";
      statusEl.style.display = "none";
      bioEl.style.display = "none";
      statusEl.textContent = "";
      bioEl.textContent = "";
      setMedia("avatar", null);
      setMedia("cover", null);
      renderActions(data);
      return;
    }

    hiddenEl.style.display = "none";
    detailsEl.style.display = "block";
    statusEl.style.display = data.profile_status ? "block" : "none";
    statusEl.textContent = data.profile_status || "";
    bioEl.style.display = data.profile_bio ? "block" : "none";
    bioEl.textContent = data.profile_bio || "";

    uuidEl.textContent = data.uuid || "-";
    visibilityEl.textContent = visibilityLabel(data.profile_visibility);
    relationshipEl.textContent = relationshipLabel(data);
    createdEl.textContent = fmtDate(data.created_at);
    renderActions(data);
    setMedia("avatar", data.avatar_url || null);
    setMedia("cover", data.cover_url || null);
  }

  function showEmpty(heading, text) {
    cardEl.style.display = "none";
    emptyEl.style.display = "block";
    emptyEl.textContent = "";
    var h = document.createElement("h2");
    h.className = "display pane-title";
    h.textContent = heading;
    var p = document.createElement("p");
    p.className = "muted-note";
    p.textContent = text;
    emptyEl.appendChild(h);
    emptyEl.appendChild(p);
  }

  async function loadProfile(username) {
    clearNotice();
    var url = API + "/users/" + encodeURIComponent(username) + "/profile";
    try {
      var res = await fetch(url, { headers: authHeaders(), credentials: "omit" });
      if (res.status === 404) {
        notify("Пользователь не найден", true);
        showEmpty("Профиль не найден", "Проверьте ник и попробуйте снова.");
        return;
      }
      if (!res.ok) {
        notify("Не удалось загрузить профиль", true);
        return;
      }
      var data = await res.json();
      renderProfile(data);
    } catch (e) {
      notify("Ошибка сети. Не удалось подключиться к API.", true);
    }
  }

  async function sendFriendRequest(username, btn) {
    if (!accessToken) {
      notify("Войдите в личный кабинет, чтобы отправлять заявки в друзья.", true);
      if (btn) btn.disabled = false;
      return;
    }
    async function send() {
      return fetch(API + "/friends/request", {
        method: "POST",
        credentials: "omit",
        headers: authHeaders({ "Content-Type": "application/json" }),
        body: JSON.stringify({ username: username })
      });
    }
    try {
      var res = await send();
      if (res.status === 401) {
        var ok = await refreshSession();
        if (ok) res = await send();
      }
      var data = await res.json().catch(function () { return {}; });
      if (!res.ok) {
        notify(data.detail || "Не удалось отправить заявку", true);
        if (btn) btn.disabled = false;
        return;
      }
      notify(data.status === "accepted" ? "Теперь вы друзья" : "Заявка в друзья отправлена", false);
      await loadProfile(username);
    } catch (e) {
      notify("Ошибка сети. Заявка не отправлена.", true);
      if (btn) btn.disabled = false;
    }
  }

  if (formEl) {
    formEl.addEventListener("submit", function (e) {
      e.preventDefault();
      var q = (queryEl.value || "").trim();
      if (!q) return;
      window.location.href = "profile.html?u=" + encodeURIComponent(q);
    });
  }

  (async function boot() {
    var ok = await refreshSession();
    if (ok && me && me.is_admin && navAdminLink) {
      navAdminLink.style.display = "inline-flex";
    }
    var params = new URLSearchParams(window.location.search);
    var target = (params.get("u") || params.get("username") || "").trim();
    if (!target && me && me.username) target = me.username;
    if (!target) {
      showEmpty("Введите ник игрока", "Профиль откроется после поиска по нику. Свой профиль доступен после входа в личный кабинет.");
      return;
    }
    queryEl.value = target;
    await loadProfile(target);
  })();
})();
