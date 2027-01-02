(function () {
  if (window.MILWHY_REDIRECTING) return;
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
        var r = await window.MilwhySession.request(API, "refresh");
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
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.plus_users_count || 0) + '</div><div class="fact-label">С PLUS</div></div>' +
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

  function fmtShortDate(ts) {
    if (!ts) return "";
    return new Date(ts * 1000).toLocaleDateString("ru-RU");
  }

  function renderPlusCell(u) {
    if (u.is_owner) {
      return '<span class="dm-tag dm-tag-plus">OWNER</span> <span class="mono" style="font-size:0.75rem;color:var(--ink-muted);">Навсегда · ∞</span>';
    }
    var curTier = "none";
    var summary = "Нет";
    if (u.has_plus) {
      if (u.plus_lifetime) {
        curTier = "lifetime";
        summary = '<span class="dm-tag dm-tag-plus">PLUS</span> Навсегда · ∞';
      } else if (u.plus_tier === "year") {
        curTier = "year";
        var limY = Number(u.plus_ai_limit) || 500;
        summary = '<span class="dm-tag dm-tag-plus">PLUS</span> Год' +
          (u.plus_until ? " до " + esc(fmtShortDate(u.plus_until)) : "") +
          " · " + esc(Number(u.plus_ai_used) || 0) + "/" + esc(limY);
      } else {
        curTier = "month";
        var limM = Number(u.plus_ai_limit) || 100;
        summary = '<span class="dm-tag dm-tag-plus">PLUS</span> Мес' +
          (u.plus_until ? " до " + esc(fmtShortDate(u.plus_until)) : "") +
          " · " + esc(Number(u.plus_ai_used) || 0) + "/" + esc(limM);
      }
    }
    var selectHtml =
      '<select data-sub-select="' + esc(u.id) + '" aria-label="Тариф PLUS" style="padding:4px 6px;font-size:0.76rem;background:var(--surface);color:var(--ink);border:1px solid var(--line);border-radius:4px;">' +
        '<option value="none"' + (curTier === "none" ? " selected" : "") + '>Без PLUS</option>' +
        '<option value="month"' + (curTier === "month" ? " selected" : "") + '>1 мес (100/нед.)</option>' +
        '<option value="year"' + (curTier === "year" ? " selected" : "") + '>1 год (500/нед.)</option>' +
        '<option value="lifetime"' + (curTier === "lifetime" ? " selected" : "") + '>Навсегда (∞)</option>' +
      '</select>';
    var applyBtn =
      '<button type="button" class="btn btn-sm btn-primary" data-sub-apply="' + esc(u.id) + '" data-sub-name="' + esc(u.username) + '">ОК</button>';
    var resetBtn = (u.has_plus && !u.plus_lifetime && (Number(u.plus_ai_used) || 0) > 0)
      ? '<button type="button" class="btn btn-sm" data-sub-reset="' + esc(u.id) + '" data-sub-tier="' + esc(curTier) + '" title="Сбросить недельный счётчик Milwhy AI">Сброс ИИ</button>'
      : "";
    return (
      '<div style="display:grid;gap:6px;min-width:210px;">' +
        '<div class="mono" style="font-size:0.74rem;display:flex;align-items:center;gap:6px;flex-wrap:wrap;">' + summary + '</div>' +
        '<div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">' + selectHtml + applyBtn + resetBtn + '</div>' +
      '</div>'
    );
  }

  async function updateUserSubscription(uid, tier, resetQuota, btn) {
    if (btn) btn.disabled = true;
    try {
      var r = await adminFetch("/admin/users/" + encodeURIComponent(uid) + "/subscription", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ tier: tier, reset_ai_quota: Boolean(resetQuota) })
      });
      if (r.status === 401 || r.status === 403) return;
      var data = await r.json().catch(function () { return {}; });
      if (!r.ok) {
        notify(data.detail || "Не удалось обновить подписку", true);
        if (btn) btn.disabled = false;
        return;
      }
      notify(resetQuota ? "Счётчик Milwhy AI сброшен" : "Подписка обновлена", false);
      await loadAll();
    } catch (e) {
      notify("Ошибка сети", true);
      if (btn) btn.disabled = false;
    }
  }

  function renderTable() {
    var q = (searchEl ? searchEl.value : "").trim().toLowerCase();
    var rows = allUsers.filter(function (u) {
      return !q || u.username.toLowerCase().includes(q) || u.uuid.toLowerCase().includes(q);
    });
    if (!rows.length) {
      tbodyEl.innerHTML = '<tr><td colspan="7" class="mono" style="color:var(--ink-muted);">Пусто</td></tr>';
      return;
    }
    tbodyEl.innerHTML = rows
      .map(function (u) {
        var skinSrc = esc(u.skin_url || "assets/steve.png");
        var admTag = u.is_admin ? ' <span class="dm-tag dm-tag-van">ADMIN</span>' : "";
        var plusTag = u.has_plus && !u.is_owner ? ' <span class="dm-tag dm-tag-plus">PLUS</span>' : "";
        var delBtn = u.is_admin
          ? ""
          : '<button type="button" class="btn btn-sm btn-danger" data-del-user="' + esc(u.id) + '" data-del-name="' + esc(u.username) + '">Удалить</button>';
        return (
          "<tr>" +
          '<td><img class="skin-thumb" src="' + skinSrc + '" alt="" width="32" height="32"></td>' +
          '<td><strong>' + esc(u.username) + "</strong>" + plusTag + admTag + "</td>" +
          '<td class="mono" style="font-size:0.74rem;color:var(--ink-muted);">' + esc(u.uuid) + "</td>" +
          "<td>" + renderPlusCell(u) + "</td>" +
          '<td class="mono">' + esc(u.skin_model) + (u.has_custom_skin ? "" : " (Steve)") + "</td>" +
          '<td class="mono" style="font-size:0.8rem;">' + esc(fmtDate(u.created_at)) + "</td>" +
          "<td>" + delBtn + "</td>" +
          "</tr>"
        );
      })
      .join("");

    tbodyEl.querySelectorAll("[data-sub-apply]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var uid = btn.getAttribute("data-sub-apply");
        var sel = tbodyEl.querySelector('[data-sub-select="' + uid + '"]');
        var tier = sel ? sel.value : "none";
        updateUserSubscription(uid, tier, false, btn);
      });
    });

    tbodyEl.querySelectorAll("[data-sub-reset]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var uid = btn.getAttribute("data-sub-reset");
        var tier = btn.getAttribute("data-sub-tier") || "month";
        updateUserSubscription(uid, tier, true, btn);
      });
    });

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

  async function loadIncidents() {
    var box = document.getElementById("adm-incidents");
    if (!box) return;
    try {
      var r = await fetch(API + "/status", { cache: "no-store" });
      if (!r.ok) return;
      var data = await r.json();
      var incs = data.incidents || [];
      box.innerHTML = "";
      if (!incs.length) {
        box.innerHTML = '<span class="muted-note">Инцидентов нет.</span>';
        return;
      }
      incs.forEach(function (inc) {
        var row = document.createElement("div");
        row.style.cssText = "display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;border:1px solid var(--border);padding:8px 10px;";
        var txt = document.createElement("span");
        txt.className = "mono";
        txt.style.fontSize = "0.78rem";
        txt.textContent = "[" + (inc.status === "resolved" ? "РЕШЕНО" : "АКТИВЕН") + "] " + inc.service_name + " - " + inc.title;
        row.appendChild(txt);
        var btns = document.createElement("div");
        btns.style.cssText = "display:flex;gap:6px;";
        if (inc.status !== "resolved") {
          var rb = document.createElement("button");
          rb.type = "button";
          rb.className = "btn btn-sm";
          rb.textContent = "Решено";
          rb.addEventListener("click", async function () {
            await adminFetch("/admin/incidents/" + encodeURIComponent(inc.id) + "/resolve", { method: "POST" });
            loadIncidents();
          });
          btns.appendChild(rb);
        }
        var db = document.createElement("button");
        db.type = "button";
        db.className = "btn btn-sm btn-danger";
        db.textContent = "Удалить";
        db.addEventListener("click", async function () {
          await adminFetch("/admin/incidents/" + encodeURIComponent(inc.id), { method: "DELETE" });
          loadIncidents();
        });
        btns.appendChild(db);
        row.appendChild(btns);
        box.appendChild(row);
      });
    } catch (e) {}
  }

  var incForm = document.getElementById("adm-inc-form");
  if (incForm) {
    incForm.addEventListener("submit", async function (e) {
      e.preventDefault();
      var r = await adminFetch("/admin/incidents", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          service_name: document.getElementById("adm-inc-service").value.trim(),
          severity: document.getElementById("adm-inc-sev").value,
          title: document.getElementById("adm-inc-title").value.trim(),
          message: document.getElementById("adm-inc-msg").value.trim()
        })
      });
      if (r.ok) {
        incForm.reset();
        notify("Инцидент добавлен", false);
        loadIncidents();
      } else {
        notify("Не удалось добавить инцидент", true);
      }
    });
  }

  async function loadAll() {
    await Promise.all([loadUsers(), loadModeration(), loadIncidents()]);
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
