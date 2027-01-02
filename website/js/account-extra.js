(function () {
  if (window.MILWHY_REDIRECTING) return;
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var token = null;
  var activeTab = "profile";
  var activePeer = "";
  var dmPollTimer = null;

  function $(id) { return document.getElementById(id); }

  function fmtDate(ts) {
    if (!ts) return "-";
    try { return new Date(Number(ts) * 1000).toLocaleString("ru-RU"); } catch (e) { return "-"; }
  }

  function apiFetch(path, opts) {
    opts = opts || {};
    var headers = Object.assign({}, opts.headers || {});
    if (token) headers.Authorization = "Bearer " + token;
    return fetch(API + path, Object.assign({ credentials: "include" }, opts, { headers: headers }));
  }

  function setTab(tab) {
    activeTab = tab;
    document.querySelectorAll("[data-acc-tab]").forEach(function (b) {
      b.classList.toggle("active", b.getAttribute("data-acc-tab") === tab);
    });
    ["profile", "messages", "security"].forEach(function (k) {
      var el = $("acc-panel-" + k);
      if (el) el.style.display = k === tab ? "" : "none";
    });
    if (tab === "messages" && token) {
      loadConversations();
      if (activePeer) loadThread(activePeer);
    } else if (tab === "security" && token) {
      loadSecurity();
    }
  }

  document.querySelectorAll("[data-acc-tab]").forEach(function (b) {
    b.addEventListener("click", function () {
      setTab(b.getAttribute("data-acc-tab") || "profile");
    });
  });

  // --- DM Chats ---
  async function loadConversations() {
    if (!token) return;
    var listEl = $("dm-conv-list");
    var pill = $("dm-unread-pill");
    try {
      var [cRes, fRes] = await Promise.all([
        apiFetch("/dm/conversations"),
        apiFetch("/friends")
      ]);
      var convData = cRes.ok ? await cRes.json() : { conversations: [], unread_total: 0 };
      var frData = fRes.ok ? await fRes.json() : { friends: [] };
      var convs = convData.conversations || [];
      var friends = frData.friends || [];
      var unread = Number(convData.unread_total) || 0;
      if (pill) {
        pill.textContent = String(unread);
        pill.style.display = unread > 0 ? "inline-flex" : "none";
      }
      if (!listEl) return;
      listEl.innerHTML = "";
      var seen = {};
      function addPeerItem(name, hasPlus, status, preview, unreadCnt) {
        seen[name.toLowerCase()] = true;
        var btn = document.createElement("button");
        btn.type = "button";
        btn.style.cssText =
          "text-align:left;width:100%;padding:8px 10px;cursor:pointer;border:1px solid " +
          (activePeer.toLowerCase() === name.toLowerCase() ? "#56ccf2" : "var(--border)") +
          ";background:" +
          (activePeer.toLowerCase() === name.toLowerCase() ? "rgba(56,189,248,0.12)" : "var(--surface)") +
          ";color:var(--ink);display:flex;align-items:center;justify-content:space-between;gap:8px;";
        var left = document.createElement("div");
        left.style.minWidth = "0";
        var top = document.createElement("div");
        top.style.cssText = "display:flex;align-items:center;gap:6px;flex-wrap:wrap;";
        var dot = document.createElement("span");
        dot.style.cssText =
          "width:7px;height:7px;border-radius:50%;display:inline-block;background:" +
          (status === "in_game" ? "#4ade80" : status === "online" ? "#38bdf8" : "#6b7280") + ";";
        top.appendChild(dot);
        var nm = document.createElement("strong");
        nm.textContent = name;
        nm.style.fontSize = "0.88rem";
        top.appendChild(nm);
        if (hasPlus) {
          var pt = document.createElement("span");
          pt.className = "dm-tag dm-tag-plus";
          pt.textContent = "PLUS";
          top.appendChild(pt);
        }
        left.appendChild(top);
        if (preview) {
          var pr = document.createElement("div");
          pr.className = "mono";
          pr.style.cssText = "font-size:0.72rem;color:var(--ink-muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:190px;";
          pr.textContent = preview;
          left.appendChild(pr);
        }
        btn.appendChild(left);
        if (unreadCnt > 0) {
          var ub = document.createElement("span");
          ub.className = "dm-tag dm-tag-plus";
          ub.textContent = String(unreadCnt);
          btn.appendChild(ub);
        }
        btn.addEventListener("click", function () {
          activePeer = name;
          var inp = $("dm-input");
          var sb = $("dm-send-btn");
          if (inp) inp.disabled = false;
          if (sb) sb.disabled = false;
          loadConversations();
          loadThread(name);
        });
        listEl.appendChild(btn);
      }

      convs.forEach(function (c) {
        var pv = c.last_message ? (c.last_from_me ? "Вы: " : "") + c.last_message : "Нет сообщений";
        addPeerItem(c.username, c.has_plus || c.is_owner, c.presence && c.presence.status, pv, c.unread_count || 0);
      });
      friends.forEach(function (f) {
        if (!seen[String(f.username || "").toLowerCase()]) {
          addPeerItem(f.username, f.has_plus || f.is_owner, f.presence && f.presence.status, "Начать чат", 0);
        }
      });
      if (!convs.length && !friends.length) {
        listEl.innerHTML = '<p class="muted-note">Добавьте друзей в Milwhy Launcher, чтобы переписываться на сайте.</p>';
      }
    } catch (e) {}
  }

  async function loadThread(peer) {
    if (!token || !peer) return;
    var titleEl = $("dm-peer-title");
    var threadEl = $("dm-thread");
    if (titleEl) titleEl.textContent = "Чат с " + peer;
    try {
      var r = await apiFetch("/dm/" + encodeURIComponent(peer));
      if (!r.ok) return;
      var d = await r.json();
      if (!threadEl) return;
      threadEl.innerHTML = "";
      var msgs = d.messages || [];
      if (!msgs.length) {
        threadEl.innerHTML = '<p class="muted-note">Сообщений пока нет. Напишите первым!</p>';
        return;
      }
      msgs.forEach(function (m) {
        var wrap = document.createElement("div");
        wrap.style.cssText = "display:flex;justify-content:" + (m.from_me ? "flex-end" : "flex-start") + ";";
        var box = document.createElement("div");
        box.style.cssText =
          "max-width:78%;padding:8px 10px;border:1px solid " +
          (m.from_me ? "rgba(56,189,248,0.55)" : "var(--border)") +
          ";background:" +
          (m.from_me ? "rgba(56,189,248,0.12)" : "var(--card, #111417)") + ";";
        var txt = document.createElement("div");
        txt.style.cssText = "font-size:0.9rem;white-space:pre-wrap;word-break:break-word;";
        txt.textContent = m.body;
        box.appendChild(txt);
        var meta = document.createElement("div");
        meta.className = "mono";
        meta.style.cssText = "font-size:0.68rem;color:var(--ink-muted);margin-top:4px;display:flex;align-items:center;gap:8px;";
        var st = document.createElement("span");
        st.textContent = m.from_me ? (m.delivered ? "✓✓ доставлено" : "✓ ждёт входа") : m.sender_name;
        meta.appendChild(st);
        if (m.from_me) {
          var del = document.createElement("button");
          del.type = "button";
          del.style.cssText = "background:none;border:none;color:#ff6b6b;cursor:pointer;font-size:0.68rem;padding:0;";
          del.textContent = "удалить";
          del.addEventListener("click", async function () {
            await apiFetch("/dm/messages/" + encodeURIComponent(m.id), { method: "DELETE" });
            loadThread(peer);
          });
          meta.appendChild(del);
        }
        box.appendChild(meta);
        wrap.appendChild(box);
        threadEl.appendChild(wrap);
      });
      threadEl.scrollTop = threadEl.scrollHeight;
    } catch (e) {}
  }

  var dmRefreshBtn = $("dm-refresh-btn");
  if (dmRefreshBtn) dmRefreshBtn.addEventListener("click", function () {
    loadConversations();
    if (activePeer) loadThread(activePeer);
  });

  var dmForm = $("dm-send-form");
  if (dmForm) dmForm.addEventListener("submit", async function (e) {
    e.preventDefault();
    if (!token || !activePeer) return;
    var inp = $("dm-input");
    var body = inp.value.trim();
    if (!body) return;
    inp.value = "";
    var r = await apiFetch("/dm/" + encodeURIComponent(activePeer), {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ body: body })
    });
    if (r.ok) {
      loadThread(activePeer);
      loadConversations();
    }
  });

  // --- Security Center ---
  async function loadSecurity() {
    if (!token) return;
    try {
      var [s2Res, ssRes, lgRes, dcRes] = await Promise.all([
        apiFetch("/security/2fa"),
        apiFetch("/security/sessions"),
        apiFetch("/security/logins"),
        apiFetch("/discord/status")
      ]);
      if (s2Res.ok) {
        var s2 = await s2Res.json();
        $("sec-2fa-status").textContent = s2.enabled
          ? "2FA включена. Осталось одноразовых кодов восстановления: " + s2.recovery_codes_left + "."
          : "2FA выключена. Включите её, чтобы защитить аккаунт даже при утечке пароля.";
        $("sec-2fa-setup-btn").style.display = s2.enabled ? "none" : "inline-flex";
        $("sec-2fa-disable-form").style.display = s2.enabled ? "grid" : "none";
      }
      if (dcRes.ok) {
        var dc = await dcRes.json();
        $("sec-discord-info").textContent = dc.linked
          ? "Привязан Discord: " + (dc.discord_username || dc.discord_user_id) + ". Роль PLUS: " + (dc.plus_role_id || "1588845375677268048")
          : "Discord не привязан. Привязка обязательна перед покупкой PLUS.";
        $("sec-discord-unlink-btn").style.display = dc.linked ? "inline-flex" : "none";
      }
      if (ssRes.ok) {
        var ss = await ssRes.json();
        var el = $("sec-sessions-list");
        el.innerHTML = "";
        (ss.sessions || []).forEach(function (s) {
          var row = document.createElement("div");
          row.style.cssText = "border:1px solid var(--border);padding:8px 10px;background:var(--surface);display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;";
          var info = document.createElement("div");
          var dev = document.createElement("strong");
          dev.textContent = s.device;
          dev.style.fontSize = "0.86rem";
          var sub = document.createElement("div");
          sub.className = "mono";
          sub.style.cssText = "font-size:0.72rem;color:var(--ink-muted);";
          sub.textContent = "IP: " + s.ip_masked + " · " + fmtDate(s.last_used_at);
          info.appendChild(dev);
          info.appendChild(sub);
          var btn = document.createElement("button");
          btn.type = "button";
          btn.className = "btn btn-sm";
          btn.textContent = "Завершить";
          btn.addEventListener("click", async function () {
            await apiFetch("/security/sessions/" + encodeURIComponent(s.family_id), { method: "DELETE" });
            loadSecurity();
          });
          row.appendChild(info);
          row.appendChild(btn);
          el.appendChild(row);
        });
      }
      if (lgRes.ok) {
        var lg = await lgRes.json();
        var lel = $("sec-logins-list");
        lel.innerHTML = "";
        var evs = lg.events || [];
        if (!evs.length) {
          lel.innerHTML = '<p class="muted-note">История пока пуста.</p>';
        }
        evs.forEach(function (ev) {
          var row = document.createElement("div");
          row.className = "mono";
          row.style.cssText = "border:1px solid var(--border);padding:6px 9px;font-size:0.74rem;display:flex;justify-content:space-between;gap:8px;flex-wrap:wrap;";
          var l = document.createElement("span");
          l.textContent = (ev.success ? "OK" : "ОТКАЗ (" + ev.reason + ")") + " · " + ev.device + " · " + ev.ip_masked;
          l.style.color = ev.success ? "#4ade80" : "#ff8080";
          var r = document.createElement("span");
          r.style.color = "var(--ink-muted)";
          r.textContent = fmtDate(ev.created_at);
          row.appendChild(l);
          row.appendChild(r);
          lel.appendChild(row);
        });
      }
    } catch (e) {}
  }

  var setup2faBtn = $("sec-2fa-setup-btn");
  if (setup2faBtn) setup2faBtn.addEventListener("click", async function () {
    var r = await apiFetch("/security/2fa/setup", { method: "POST" });
    var d = await r.json().catch(function () { return {}; });
    if (r.ok && d.secret) {
      $("sec-2fa-secret").textContent = d.secret;
      $("sec-2fa-setup-box").style.display = "block";
    }
  });

  var enable2faForm = $("sec-2fa-enable-form");
  if (enable2faForm) enable2faForm.addEventListener("submit", async function (e) {
    e.preventDefault();
    var code = $("sec-2fa-code").value.trim();
    var r = await apiFetch("/security/2fa/enable", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code: code })
    });
    var d = await r.json().catch(function () { return {}; });
    if (!r.ok) {
      alert(d.detail || "Неверный код");
      return;
    }
    if (d.access_token) {
      token = d.access_token;
      try {
        window.dispatchEvent(new CustomEvent("milwhy:token-rotated", { detail: { token: d.access_token } }));
      } catch (err) {}
    }
    $("sec-2fa-setup-box").style.display = "none";
    $("sec-recovery-codes").textContent = (d.recovery_codes || []).join("\n");
    $("sec-recovery-box").style.display = "block";
    loadSecurity();
  });

  var copyRcBtn = $("sec-copy-recovery");
  if (copyRcBtn) copyRcBtn.addEventListener("click", async function () {
    try { await navigator.clipboard.writeText($("sec-recovery-codes").textContent); } catch (e) {}
  });

  var dis2faForm = $("sec-2fa-disable-form");
  if (dis2faForm) dis2faForm.addEventListener("submit", async function (e) {
    e.preventDefault();
    var r = await apiFetch("/security/2fa/disable", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ password: $("sec-dis-pw").value, code: $("sec-dis-code").value.trim() })
    });
    var d = await r.json().catch(function () { return {}; });
    if (!r.ok) {
      alert(d.detail || "Ошибка отключения 2FA");
      return;
    }
    $("sec-dis-pw").value = "";
    $("sec-dis-code").value = "";
    $("sec-recovery-box").style.display = "none";
    loadSecurity();
  });

  var regenBtn = $("sec-regen-codes-btn");
  if (regenBtn) regenBtn.addEventListener("click", async function () {
    var pw = $("sec-dis-pw").value;
    var code = $("sec-dis-code").value.trim();
    if (!pw || !code) {
      alert("Введите пароль и 6-значный код 2FA выше.");
      return;
    }
    var r = await apiFetch("/security/2fa/recovery/regenerate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ password: pw, code: code })
    });
    var d = await r.json().catch(function () { return {}; });
    if (!r.ok) {
      alert(d.detail || "Не удалось обновить коды");
      return;
    }
    $("sec-recovery-codes").textContent = (d.recovery_codes || []).join("\n");
    $("sec-recovery-box").style.display = "block";
    loadSecurity();
  });

  var unlinkBtn = $("sec-discord-unlink-btn");
  if (unlinkBtn) unlinkBtn.addEventListener("click", async function () {
    if (!confirm("Отвязать аккаунт Discord? Роль PLUS в Discord будет снята.")) return;
    await apiFetch("/discord/link", { method: "DELETE" });
    loadSecurity();
  });

  var logoutAllBtn = $("sec-logout-all-btn");
  if (logoutAllBtn) logoutAllBtn.addEventListener("click", async function () {
    if (!confirm("Выйти со всех устройств, включая текущее?")) return;
    await apiFetch("/auth/logout-all", { method: "POST" });
    location.reload();
  });

  window.addEventListener("milwhy:session", function (ev) {
    token = ev.detail && ev.detail.token ? ev.detail.token : null;
    if (token) {
      loadConversations();
      if (activeTab === "security") loadSecurity();
      if (!dmPollTimer) {
        dmPollTimer = setInterval(function () {
          if (token && activeTab === "messages") {
            loadConversations();
            if (activePeer) loadThread(activePeer);
          }
        }, 8000);
      }
    }
  });
})();
