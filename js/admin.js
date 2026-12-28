(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var accessToken = null;
  var allUsers = [];

  var noticeEl = document.getElementById("adm-notice");
  var gateEl = document.getElementById("adm-gate");
  var panelEl = document.getElementById("adm-panel");
  var statsEl = document.getElementById("adm-stats");
  var tbodyEl = document.getElementById("adm-tbody");
  var searchEl = document.getElementById("adm-search");
  var refreshBtn = document.getElementById("adm-refresh");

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

  var RT_KEY = "milwhy_refresh_token";
  var USER_KEY = "milwhy_cached_user";

  async function tryRefresh() {
    var rt = "";
    try {
      rt = localStorage.getItem(RT_KEY) || "";
    } catch (e) {}
    try {
      var r = await fetch(API + "/auth/refresh", {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: rt ? JSON.stringify({ refresh_token: rt }) : "{}"
      });
      if (r.status === 401) {
        try {
          localStorage.removeItem(RT_KEY);
          localStorage.removeItem(USER_KEY);
        } catch (e) {}
        return null;
      }
      if (!r.ok) return null;
      var data = await r.json();
      accessToken = data.access_token;
      try {
        if (data.refresh_token) localStorage.setItem(RT_KEY, data.refresh_token);
        if (data.user) localStorage.setItem(USER_KEY, JSON.stringify(data.user));
      } catch (e) {}
      return data.user || null;
    } catch (e) {
      return null;
    }
  }

  function esc(v) {
    return String(v == null ? "" : v).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }

  function renderStats(stats) {
    statsEl.innerHTML =
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.total_users) + '</div><div class="fact-label">Пользователей</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.custom_skins_count) + '</div><div class="fact-label">Свой скин</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + esc(stats.friendships_count) + '</div><div class="fact-label">Пар друзей</div></div>';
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
        var r = await fetch(API + "/admin/users/" + uid, {
          method: "DELETE",
          credentials: "include",
          headers: { Authorization: "Bearer " + accessToken }
        });
        if (!r.ok) {
          var err = await r.json().catch(function () { return {}; });
          notify(err.detail || "Ошибка удаления", true);
          return;
        }
        notify("Пользователь удалён", false);
        loadUsers();
      });
    });
  }

  async function loadUsers() {
    var r = await fetch(API + "/admin/users", {
      credentials: "include",
      headers: { Authorization: "Bearer " + accessToken }
    });
    if (r.status === 403 || r.status === 401) {
      panelEl.style.display = "none";
      gateEl.style.display = "block";
      return;
    }
    if (!r.ok) {
      notify("Ошибка загрузки", true);
      return;
    }
    var data = await r.json();
    allUsers = data.users || [];
    gateEl.style.display = "none";
    panelEl.style.display = "block";
    renderStats(data.stats);
    renderTable();
  }

  if (searchEl) searchEl.addEventListener("input", renderTable);
  if (refreshBtn) refreshBtn.addEventListener("click", loadUsers);

  (async function boot() {
    var user = await tryRefresh();
    if (!user || !user.is_admin) {
      gateEl.style.display = "block";
      panelEl.style.display = "none";
      return;
    }
    loadUsers();
  })();
})();
