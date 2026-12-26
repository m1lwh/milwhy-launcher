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
    var d = new Date(ts * 1000);
    return d.toLocaleString("ru-RU", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit"
    });
  }

  async function tryRefresh() {
    try {
      var r = await fetch(API + "/auth/refresh", {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": "application/json" },
        body: "{}"
      });
      if (!r.ok) return null;
      var data = await r.json();
      accessToken = data.access_token;
      return data.user || null;
    } catch (e) {
      return null;
    }
  }

  function renderStats(stats) {
    statsEl.innerHTML =
      '<div class="kpi-cell"><div class="fact-num">' + stats.total_users + '</div><div class="fact-label">Всего пользователей</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + stats.custom_skins_count + '</div><div class="fact-label">Со своим скином</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + stats.ad_free_count + '</div><div class="fact-label">Без рекламы</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + stats.payments_succeeded + '</div><div class="fact-label">Оплат YooKassa</div></div>' +
      '<div class="kpi-cell"><div class="fact-num">' + stats.friendships_count + '</div><div class="fact-label">Пар друзей</div></div>';
  }

  function renderTable() {
    var q = (searchEl ? searchEl.value : "").trim().toLowerCase();
    var rows = allUsers.filter(function (u) {
      return !q || u.username.toLowerCase().includes(q) || u.uuid.toLowerCase().includes(q);
    });
    if (!rows.length) {
      tbodyEl.innerHTML = '<tr><td colspan="7" class="mono" style="color:var(--ink-muted);">Пользователи не найдены</td></tr>';
      return;
    }
    tbodyEl.innerHTML = rows
      .map(function (u) {
        var skinSrc = u.skin_url || "assets/steve.png";
        var badge = u.ad_free
          ? '<span class="status-stamp">ДА</span>'
          : '<span class="status-stamp warn">НЕТ</span>';
        var admTag = u.is_admin ? ' <span class="dm-tag dm-tag-van">ADMIN</span>' : "";
        var delBtn = u.is_admin
          ? ""
          : '<button type="button" class="btn btn-sm btn-danger" data-del-user="' + u.id + '" data-del-name="' + u.username + '">Удалить</button>';
        return (
          "<tr>" +
          '<td><img class="skin-thumb" src="' + skinSrc + '" alt="" width="32" height="32"></td>' +
          '<td><strong>' + u.username + "</strong>" + admTag + "</td>" +
          '<td class="mono" style="font-size:0.74rem;color:var(--ink-muted);">' + u.uuid + "</td>" +
          '<td class="mono">' + u.skin_model + (u.has_custom_skin ? "" : " (Steve)") + "</td>" +
          '<td class="mono" style="font-size:0.8rem;">' + fmtDate(u.created_at) + "</td>" +
          "<td>" + badge + "</td>" +
          '<td><div style="display:flex;gap:6px;flex-wrap:wrap;">' +
          '<button type="button" class="btn btn-sm" data-toggle-af="' + u.id + '" data-next="' + (u.ad_free ? "0" : "1") + '">' +
          (u.ad_free ? "Снять" : "Выдать 100 ₽") +
          "</button>" +
          delBtn +
          "</div></td>" +
          "</tr>"
        );
      })
      .join("");

    tbodyEl.querySelectorAll("[data-toggle-af]").forEach(function (btn) {
      btn.addEventListener("click", async function () {
        var uid = btn.getAttribute("data-toggle-af");
        var next = btn.getAttribute("data-next") === "1";
        var r = await fetch(API + "/admin/users/" + uid + "/ad-free", {
          method: "POST",
          credentials: "include",
          headers: {
            "Content-Type": "application/json",
            Authorization: "Bearer " + accessToken
          },
          body: JSON.stringify({ ad_free: next })
        });
        if (!r.ok) {
          var err = await r.json().catch(function () { return {}; });
          notify(err.detail || "Не удалось обновить статус", true);
          return;
        }
        notify("Статус отключения рекламы обновлён", false);
        loadUsers();
      });
    });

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
          notify(err.detail || "Не удалось удалить пользователя", true);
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
      notify("Ошибка загрузки списка пользователей", true);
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
