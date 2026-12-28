(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var LEGACY_RT_KEY = "milwhy_refresh_token";
  var LEGACY_USER_KEY = "milwhy_cached_user";

  var accessToken = null;
  var refreshInFlight = null;
  var allUsers = [];
  var moderationItems = [];

  var noticeEl = document.getElementById("adm-notice");
  var gateEl = document.getElementById("adm-gate");
  var panelEl = document.getElementById("adm-panel");
  var statsEl = document.getElementById("adm-stats");
  var tbodyEl = document.getElementById("adm-tbody");
  var searchEl = document.getElementById("adm-search");
  var refreshBtn = document.getElementById("adm-refresh");
  var modEl = document.getElementById("adm-moderation");
  var modCountEl = document.getElementById("adm-mod-count");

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

  function fmtDate(ts) {
    if (!ts) return "-";
    return new Date(ts * 1000).toLocaleString("ru-RU", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit"
    });
  }

  function esc(v) {
    return String(v == null ? "" : v).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }

  function tryRefresh() {
    if (refreshInFlight) return refreshInFlight;
    refreshInFlight = (async function () {
      try {
        var r = await fetch(API + "/auth/refresh", {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json" },
          body: "{}"
        });
        if (!r.ok) {
          accessToken = null;
          return null;
        }
        var data = await r.json().catch(function () { return {}; });
        accessToken = data.access_token || null;
        return data.user || null;
      } catch (e) {
        return null;
      }
    })();
    refreshInFlight.finally(function () {
      refreshInFlight = null;
    });
    return refreshInFlight;
  }

  function showGate() {
    accessToken = null;
    panelEl.style.display = "none";
    gateEl.style.display = "block";
  }

  async function adminFetch(path, opts) {
    var o = Object.assign({ credentials: "omit" }, opts || {});
    o.headers = Object.assign({}, o.headers || {});
    if (accessToken) o.headers.Authorization = "Bearer " + accessToken;
    var res = await fetch(API + path, o);
    if (res.status === 401) {
      var user = await tryRefresh();
      if (user && user.is_admin && accessToken) {
        o.headers.Authorization = "Bearer " + accessToken;
        res = await fetch(API + path, o);
      }
    }
    if (res.status === 401 || res.status === 403) {
      showGate();
    }
    return res;
  }

  function renderStats(stats) {
    statsEl.innerHTML =
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.total_users) + '</div><div class="fact-label">Пользователей</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.custom_skins_count) + '</div><div class="fact-label">Свой скин</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.friendships_count) + '</div><div class="fact-label">Пар друзей</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.pending_moderation || 0) + '</div><div class="fact-label">На модерации</div></div>';
  }

  function renderModeration() {
    modEl.textContent = "";
    if (modCountEl) {
      modCountEl.textContent = "В очереди: " + moderationItems.length;
    }
    if (!moderationItems.length) {
      var empty = document.createElement("p");
      empty.className = "muted-note";
      empty.textContent = "Очередь пуста. Новые аватарки и обложки появятся здесь после загрузки.";
      modEl.appendChild(empty);
      return;
    }
    moderationItems.forEach(function (item) {
      var card = document.createElement("div");
      card.className = "mod-card";

      var previewWrap = document.createElement("div");
      previewWrap.className = "mod-preview " + (item.kind === "avatar" ? "mod-preview-avatar" : "mod-preview-cover");
      var img = document.createElement("img");
      if (typeof item.preview === "string" && item.preview.indexOf("data:image/") === 0) {
        img.src = item.preview;
      }
      img.alt = item.kind === "avatar" ? "Аватарка на модерации" : "Обложка на модерации";
      img.loading = "lazy";
      previewWrap.appendChild(img);

      var body = document.createElement("div");
      body.className = "mod-body";

      var meta = document.createElement("div");
      meta.className = "mod-meta";
      var kind = document.createElement("span");
      kind.className = "dm-tag dm-tag-van";
      kind.textContent = item.kind === "avatar" ? "Аватарка" : "Обложка";
      var user = document.createElement("strong");
      user.textContent = item.username;
      var when = document.createElement("span");
      when.className = "mono mod-date";
      when.textContent = fmtDate(item.uploaded_at);
      meta.appendChild(kind);
      meta.appendChild(user);
      meta.appendChild(when);

      var actions = document.createElement("div");
      actions.className = "mod-actions";
      var approve = document.createElement("button");
      approve.type = "button";
      approve.className = "btn btn-sm btn-primary";
      approve.textContent = "Одобрить";
      approve.addEventListener("click", function () {
        decideModeration(item, "approve", approve);
      });
      var reject = document.createElement("button");
      reject.type = "button";
      reject.className = "btn btn-sm btn-danger";
      reject.textContent = "Отклонить";
      reject.addEventListener("click", function () {
        decideModeration(item, "reject", reject);
      });
      actions.appendChild(approve);
      actions.appendChild(reject);

      body.appendChild(meta);
      body.appendChild(actions);
      card.appendChild(previewWrap);
      card.appendChild(body);
      modEl.appendChild(card);
    });
  }

  async function decideModeration(item, action, btn) {
    btn.disabled = true;
    try {
      var r = await adminFetch(
        "/admin/moderation/" + encodeURIComponent(item.user_id) + "/" + encodeURIComponent(item.kind) + "/" + action,
        { method: "POST" }
      );
      if (r.status === 401 || r.status === 403) return;
      var data = await r.json().catch(function () { return {}; });
      if (!r.ok) {
        notify(data.detail || "Не удалось выполнить действие", true);
        btn.disabled = false;
        return;
      }
      notify(action === "approve" ? "Изображение одобрено" : "Изображение отклонено", false);
      await loadAll();
    } catch (e) {
      notify("Ошибка сети", true);
      btn.disabled = false;
    }
  }

  function renderTable() {
    var q = (searchEl ? searchEl.value : "").trim().toLowerCase();
    var rows = allUsers.filter(function (u) {
      return !q || u.username.toLowerCase().includes(q) || u.uuid.toLowerCase().includes(q);
    });
    if (!rows.length) {
      tbodyEl.innerHTML = '<tr><td colspan="6" class="mono" style="color:var(--ink-muted);">Пусто</td></tr>';
      return;
    }
    tbodyEl.innerHTML = rows
      .map(function (u) {
        var skinSrc = esc(u.skin_url || "assets/steve.png");
        var admTag = u.is_admin ? ' <span class="dm-tag dm-tag-van">ADMIN</span>' : "";
        var delBtn = u.is_admin
          ? ""
          : '<button type="button" class="btn btn-sm btn-danger" data-del-user="' + esc(u.id) + '" data-del-name="' + esc(u.username) + '">Удалить</button>';
        return (
          "<tr>" +
          '<td><img class="skin-thumb" src="' + skinSrc + '" alt="" width="32" height="32"></td>' +
          '<td><strong>' + esc(u.username) + "</strong>" + admTag + "</td>" +
          '<td class="mono" style="font-size:0.74rem;color:var(--ink-muted);">' + esc(u.uuid) + "</td>" +
          '<td class="mono">' + esc(u.skin_model) + (u.has_custom_skin ? "" : " (Steve)") + "</td>" +
          '<td class="mono" style="font-size:0.8rem;">' + esc(fmtDate(u.created_at)) + "</td>" +
          "<td>" + delBtn + "</td>" +
          "</tr>"
        );
      })
      .join("");

    tbodyEl.querySelectorAll("[data-del-user]").forEach(function (btn) {
      btn.addEventListener("click", async function () {
        var uid = btn.getAttribute("data-del-user");
        var uname = btn.getAttribute("data-del-name");
        if (!confirm("Удалить пользователя " + uname + "?")) return;
        var r = await adminFetch("/admin/users/" + encodeURIComponent(uid), { method: "DELETE" });
        if (r.status === 401 || r.status === 403) return;
        if (!r.ok) {
          var err = await r.json().catch(function () { return {}; });
          notify(err.detail || "Ошибка удаления", true);
          return;
        }
        notify("Пользователь удалён", false);
        await loadAll();
      });
    });
  }

  async function loadUsers() {
    var r = await adminFetch("/admin/users");
    if (r.status === 401 || r.status === 403) return;
    if (!r.ok) {
      notify("Ошибка загрузки пользователей", true);
      return;
    }
    var data = await r.json();
    allUsers = data.users || [];
    gateEl.style.display = "none";
    panelEl.style.display = "block";
    renderStats(data.stats || {});
    renderTable();
  }

  async function loadModeration() {
    var r = await adminFetch("/admin/moderation");
    if (r.status === 401 || r.status === 403) return;
    if (!r.ok) {
      notify("Ошибка загрузки очереди модерации", true);
      return;
    }
    var data = await r.json();
    moderationItems = data.items || [];
    renderModeration();
  }

  async function loadAll() {
    await Promise.all([loadUsers(), loadModeration()]);
  }

  if (searchEl) searchEl.addEventListener("input", renderTable);
  if (refreshBtn) refreshBtn.addEventListener("click", function () {
    loadAll();
  });

  (async function boot() {
    var user = await tryRefresh();
    if (!user || !user.is_admin || !accessToken) {
      showGate();
      return;
    }
    gateEl.style.display = "none";
    panelEl.style.display = "block";
    await loadAll();
  })();
})();
