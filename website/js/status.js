(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var overallBox = document.getElementById("st-overall");
  var overallText = document.getElementById("st-overall-text");
  var updatedEl = document.getElementById("st-updated");
  var servicesEl = document.getElementById("st-services");
  var incidentsEl = document.getElementById("st-incidents");
  var refreshBtn = document.getElementById("st-refresh");

  function statusMeta(st) {
    if (st === "operational") return ["РАБОТАЕТ", "#4ade80", "rgba(34,197,94,0.18)"];
    if (st === "degraded") return ["ЧАСТИЧНО", "#fbbf24", "rgba(245,158,11,0.18)"];
    return ["СБОЙ", "#ff6b6b", "rgba(239,68,68,0.2)"];
  }

  function fmtDate(ts) {
    if (!ts) return "-";
    try { return new Date(Number(ts) * 1000).toLocaleString("ru-RU"); } catch (e) { return "-"; }
  }

  async function loadStatus() {
    refreshBtn.disabled = true;
    try {
      var r = await fetch(API + "/status", { cache: "no-store" });
      if (!r.ok) throw new Error("HTTP " + r.status);
      var data = await r.json();

      var om = statusMeta(data.overall);
      overallBox.style.borderColor = om[1];
      overallText.textContent =
        data.overall === "operational"
          ? "Все основные сервисы работают стабильно"
          : data.overall === "degraded"
          ? "Некоторые дополнительные сервисы ограничены"
          : "Обнаружен сбой в работе сервисов";
      updatedEl.textContent = "Проверено: " + fmtDate(data.checked_at);

      servicesEl.innerHTML = "";
      (data.services || []).forEach(function (s) {
        var m = statusMeta(s.status);
        var card = document.createElement("div");
        card.className = "split-pane";
        card.style.borderColor = m[1];
        var top = document.createElement("div");
        top.style.cssText = "display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;";
        var name = document.createElement("strong");
        name.textContent = s.name;
        var badge = document.createElement("span");
        badge.className = "dm-tag";
        badge.style.cssText = "background:" + m[2] + ";color:" + m[1] + ";";
        badge.textContent = m[0];
        top.appendChild(name);
        top.appendChild(badge);
        card.appendChild(top);

        var note = document.createElement("div");
        note.className = "mono";
        note.style.cssText = "font-size:0.78rem;color:var(--ink-muted);margin-top:8px;";
        note.textContent = s.note + (s.latency_ms != null ? " · " + s.latency_ms + " мс" : "");
        card.appendChild(note);
        servicesEl.appendChild(card);
      });

      incidentsEl.innerHTML = "";
      var incs = data.incidents || [];
      if (!incs.length) {
        var p = document.createElement("p");
        p.className = "muted-note";
        p.textContent = "Активных и прошлых инцидентов пока нет.";
        incidentsEl.appendChild(p);
      } else {
        incs.forEach(function (inc) {
          var row = document.createElement("div");
          row.style.cssText = "border:1px solid var(--border);padding:12px;background:var(--surface);";
          var head = document.createElement("div");
          head.style.cssText = "display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:6px;";
          var stTag = document.createElement("span");
          stTag.className = "dm-tag";
          var resolved = inc.status === "resolved";
          stTag.style.cssText = resolved
            ? "background:rgba(34,197,94,0.18);color:#4ade80;"
            : "background:rgba(245,158,11,0.18);color:#fbbf24;";
          stTag.textContent = resolved ? "РЕШЕНО" : "АКТИВЕН";
          var svc = document.createElement("span");
          svc.className = "mono";
          svc.style.cssText = "font-size:0.76rem;color:var(--ink-muted);";
          svc.textContent = inc.service_name + " · " + fmtDate(inc.created_at);
          head.appendChild(stTag);
          head.appendChild(svc);
          row.appendChild(head);

          var t = document.createElement("strong");
          t.textContent = inc.title;
          row.appendChild(t);
          if (inc.message) {
            var msg = document.createElement("p");
            msg.className = "muted-note";
            msg.style.margin = "4px 0 0";
            msg.textContent = inc.message;
            row.appendChild(msg);
          }
          incidentsEl.appendChild(row);
        });
      }
    } catch (e) {
      overallBox.style.borderColor = "#ff6b6b";
      overallText.textContent = "Не удалось подключиться к API";
      updatedEl.textContent = "Проверьте соединение или попробуйте позже.";
    } finally {
      refreshBtn.disabled = false;
    }
  }

  refreshBtn.addEventListener("click", loadStatus);
  loadStatus();
})();
