(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var kpisEl = document.getElementById("stat-kpis");
  var versEl = document.getElementById("stat-versions");
  var loadersEl = document.getElementById("stat-loaders");
  var buildsEl = document.getElementById("stat-top-builds");

  function renderBars(container, list, emptyText) {
    container.innerHTML = "";
    if (!list || !list.length) {
      var p = document.createElement("p");
      p.className = "muted-note";
      p.textContent = emptyText;
      container.appendChild(p);
      return;
    }
    var max = Math.max.apply(null, list.map(function (x) { return x.count; })) || 1;
    list.forEach(function (it) {
      var wrap = document.createElement("div");
      var top = document.createElement("div");
      top.className = "mono";
      top.style.cssText = "display:flex;justify-content:space-between;font-size:0.8rem;margin-bottom:4px;";
      var lbl = document.createElement("span");
      lbl.textContent = String(it.name || "?").toUpperCase();
      var cnt = document.createElement("strong");
      cnt.textContent = String(it.count);
      top.appendChild(lbl);
      top.appendChild(cnt);
      wrap.appendChild(top);

      var track = document.createElement("div");
      track.style.cssText = "height:8px;background:var(--surface);border:1px solid var(--border);";
      var fill = document.createElement("div");
      fill.style.cssText = "height:100%;background:var(--accent, #56ccf2);width:" + Math.max(4, Math.round((it.count / max) * 100)) + "%;";
      track.appendChild(fill);
      wrap.appendChild(track);
      container.appendChild(wrap);
    });
  }

  async function loadStats() {
    try {
      var r = await fetch(API + "/stats/public", { cache: "no-store" });
      if (!r.ok) return;
      var d = await r.json();

      var kpis = [
        ["Скачивания", String(d.downloads_total || 0)],
        ["Версия", String(d.latest_version || "0.1.5")],
        ["Игроков", String(d.registered_users || 0)],
        ["Онлайн сейчас", String(d.active_online || 0)],
        ["Активно за 24ч", String(d.active_24h || 0)],
        ["Сборок", String(d.builds_total || 0)],
        ["Установок сборок", String(d.build_installs_total || 0)],
        ["Тем сообщества", String(d.themes_total || 0)]
      ];
      kpisEl.innerHTML = "";
      kpis.forEach(function (k) {
        var box = document.createElement("div");
        box.className = "split-pane";
        var lbl = document.createElement("div");
        lbl.className = "fact-label";
        lbl.style.marginTop = "0";
        lbl.textContent = k[0];
        var val = document.createElement("div");
        val.className = "display";
        val.style.cssText = "font-size:1.5rem;margin-top:6px;";
        val.textContent = k[1];
        box.appendChild(lbl);
        box.appendChild(val);
        kpisEl.appendChild(box);
      });

      renderBars(versEl, d.popular_versions, "Пока недостаточно данных о версиях.");
      renderBars(loadersEl, d.popular_loaders, "Пока недостаточно данных о загрузчиках.");

      buildsEl.innerHTML = "";
      var top = d.top_builds || [];
      if (!top.length) {
        var tr = document.createElement("tr");
        var td = document.createElement("td");
        td.colSpan = 6;
        td.className = "muted-note";
        td.textContent = "Публичные сборки появятся здесь после публикации из лаунчера.";
        tr.appendChild(td);
        buildsEl.appendChild(tr);
      } else {
        top.forEach(function (b) {
          var tr = document.createElement("tr");
          var tdName = document.createElement("td");
          var a = document.createElement("a");
          a.href = "build.html?code=" + encodeURIComponent(b.code);
          a.textContent = b.name;
          tdName.appendChild(a);
          tr.appendChild(tdName);

          [b.owner_name, (b.loader || "").toUpperCase() + " " + b.mc_version, String(b.mod_count), String(b.likes_count), String(b.installs_count)].forEach(function (val) {
            var td = document.createElement("td");
            td.textContent = val;
            tr.appendChild(td);
          });
          buildsEl.appendChild(tr);
        });
      }
    } catch (e) {
      kpisEl.innerHTML = '<p class="muted-note">Не удалось загрузить статистику.</p>';
    }
  }

  loadStats();
})();
