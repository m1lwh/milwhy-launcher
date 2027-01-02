(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var noticeEl = document.getElementById("bld-notice");
  var resBox = document.getElementById("bld-result");
  var resCode = document.getElementById("bld-res-code");
  var resLink = document.getElementById("bld-res-link");
  var openBtn = document.getElementById("bld-open-btn");
  var copyCodeBtn = document.getElementById("bld-copy-code");
  var copyLinkBtn = document.getElementById("bld-copy-link");

  var nameEl = document.getElementById("bld-name");
  var mcEl = document.getElementById("bld-mc");
  var loaderEl = document.getElementById("bld-loader");
  var searchForm = document.getElementById("bld-search-form");
  var queryEl = document.getElementById("bld-query");
  var searchBtn = document.getElementById("bld-search-btn");
  var resultsEl = document.getElementById("bld-results");
  var selectedEl = document.getElementById("bld-selected");
  var countEl = document.getElementById("bld-count");
  var shareBtn = document.getElementById("bld-share-btn");
  var clearBtn = document.getElementById("bld-clear-btn");

  var kind = "mod";
  var items = { mod: [], shader: [], resourcepack: [] };
  var lastShare = { code: "", url: "" };

  var DEFAULT_VERSIONS = [
    "1.21.5", "1.21.4", "1.21.3", "1.21.1", "1.21",
    "1.20.6", "1.20.4", "1.20.2", "1.20.1",
    "1.19.4", "1.19.2", "1.18.2", "1.16.5", "1.12.2"
  ];

  function notice(text, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = text;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("is-error", Boolean(isError));
  }

  function populateVersions(list) {
    mcEl.innerHTML = "";
    list.forEach(function (v) {
      var opt = document.createElement("option");
      opt.value = v;
      opt.textContent = v;
      mcEl.appendChild(opt);
    });
    if (list.indexOf("1.21.4") >= 0) mcEl.value = "1.21.4";
  }

  async function loadVersions() {
    populateVersions(DEFAULT_VERSIONS);
    try {
      var r = await fetch("https://api.modrinth.com/v2/tag/game_version");
      if (!r.ok) return;
      var arr = await r.json();
      var releases = arr.filter(function (x) { return x.version_type === "release"; }).map(function (x) { return x.version; }).slice(0, 45);
      if (releases.length > 5) populateVersions(releases);
    } catch (e) {}
  }

  function totalSelected() {
    return items.mod.length + items.shader.length + items.resourcepack.length;
  }

  function isSelected(k, pid) {
    return items[k].some(function (x) { return x.project_id === pid; });
  }

  function renderSelected() {
    selectedEl.innerHTML = "";
    var total = totalSelected();
    countEl.textContent = items.mod.length + " мод. · " + items.shader.length + " шейд. · " + items.resourcepack.length + " рп";
    if (total === 0) {
      var p = document.createElement("p");
      p.className = "muted-note";
      p.textContent = "Пока пусто. Добавьте моды, шейдеры или ресурспаки из поиска слева.";
      selectedEl.appendChild(p);
      return;
    }
    var labels = { mod: "Мод", shader: "Шейдер", resourcepack: "Ресурспак" };
    ["mod", "shader", "resourcepack"].forEach(function (k) {
      items[k].forEach(function (it, idx) {
        var row = document.createElement("div");
        row.style.cssText = "display:flex;align-items:center;justify-content:space-between;gap:8px;border:1px solid var(--border);padding:8px 10px;background:var(--surface);";
        var left = document.createElement("div");
        var t = document.createElement("strong");
        t.textContent = it.title;
        t.style.fontSize = "0.88rem";
        var sub = document.createElement("div");
        sub.className = "mono";
        sub.style.cssText = "font-size:0.72rem;color:var(--ink-muted);";
        sub.textContent = labels[k] + (it.version_number ? " · " + it.version_number : "");
        left.appendChild(t);
        left.appendChild(sub);

        var del = document.createElement("button");
        del.type = "button";
        del.className = "btn btn-sm";
        del.textContent = "Убрать";
        del.addEventListener("click", function () {
          items[k].splice(idx, 1);
          renderSelected();
        });
        row.appendChild(left);
        row.appendChild(del);
        selectedEl.appendChild(row);
      });
    });
  }

  async function resolveLatestFile(pid, k) {
    var mc = mcEl.value;
    var loader = loaderEl.value;
    var qs = new URLSearchParams();
    qs.set("game_versions", JSON.stringify([mc]));
    if (k === "mod" && loader !== "vanilla") {
      qs.set("loaders", JSON.stringify([loader]));
    }
    try {
      var r = await fetch("https://api.modrinth.com/v2/project/" + encodeURIComponent(pid) + "/version?" + qs.toString());
      if (!r.ok) return {};
      var arr = await r.json();
      if (!Array.isArray(arr) || !arr.length) return {};
      var v = arr[0];
      var f = (v.files || []).find(function (x) { return x.primary; }) || (v.files || [])[0] || {};
      return {
        filename: f.filename || "",
        download_url: f.url || "",
        version_number: v.version_number || ""
      };
    } catch (e) {
      return {};
    }
  }

  async function doSearch(e) {
    if (e) e.preventDefault();
    var q = queryEl.value.trim();
    var mc = mcEl.value;
    var loader = loaderEl.value;
    var facets = [["project_type:" + kind]];
    if (mc) facets.push(["versions:" + mc]);
    if (kind === "mod" && loader !== "vanilla") facets.push(["categories:" + loader]);

    searchBtn.disabled = true;
    resultsEl.innerHTML = '<p class="muted-note">Поиск на Modrinth...</p>';
    try {
      var url = "https://api.modrinth.com/v2/search?limit=15&query=" + encodeURIComponent(q) + "&facets=" + encodeURIComponent(JSON.stringify(facets));
      var r = await fetch(url);
      if (!r.ok) {
        resultsEl.innerHTML = '<p class="muted-note">Ошибка ответа Modrinth.</p>';
        return;
      }
      var data = await r.json();
      var hits = data.hits || [];
      resultsEl.innerHTML = "";
      if (!hits.length) {
        resultsEl.innerHTML = '<p class="muted-note">Ничего не найдено под выбранную версию и загрузчик.</p>';
        return;
      }
      hits.forEach(function (h) {
        var row = document.createElement("div");
        row.style.cssText = "display:flex;align-items:center;gap:10px;border:1px solid var(--border);padding:8px 10px;background:var(--surface);";
        if (h.icon_url) {
          var img = document.createElement("img");
          img.src = h.icon_url;
          img.alt = "";
          img.width = 36;
          img.height = 36;
          img.style.cssText = "border-radius:6px;flex-shrink:0;object-fit:cover;";
          row.appendChild(img);
        }
        var info = document.createElement("div");
        info.style.cssText = "flex:1;min-width:0;";
        var title = document.createElement("strong");
        title.textContent = h.title || h.slug;
        title.style.cssText = "font-size:0.9rem;display:block;";
        var desc = document.createElement("div");
        desc.textContent = (h.description || "").slice(0, 100);
        desc.style.cssText = "font-size:0.76rem;color:var(--ink-muted);";
        info.appendChild(title);
        info.appendChild(desc);

        var addBtn = document.createElement("button");
        addBtn.type = "button";
        addBtn.className = "btn btn-sm " + (isSelected(kind, h.project_id) ? "" : "btn-primary");
        addBtn.textContent = isSelected(kind, h.project_id) ? "Добавлен" : "Добавить";
        addBtn.disabled = isSelected(kind, h.project_id);
        addBtn.addEventListener("click", async function () {
          addBtn.disabled = true;
          addBtn.textContent = "...";
          var fileInfo = await resolveLatestFile(h.project_id, kind);
          if (!isSelected(kind, h.project_id)) {
            items[kind].push({
              project_id: h.project_id,
              slug: h.slug || "",
              title: h.title || h.slug || "Проект",
              filename: fileInfo.filename || "",
              download_url: fileInfo.download_url || "",
              version_number: fileInfo.version_number || ""
            });
          }
          addBtn.textContent = "Добавлен";
          addBtn.className = "btn btn-sm";
          renderSelected();
        });
        row.appendChild(info);
        row.appendChild(addBtn);
        resultsEl.appendChild(row);
      });
    } catch (err) {
      resultsEl.innerHTML = '<p class="muted-note">Не удалось связаться с Modrinth API.</p>';
    } finally {
      searchBtn.disabled = false;
    }
  }

  document.querySelectorAll("[data-bld-kind]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      kind = btn.getAttribute("data-bld-kind") || "mod";
      document.querySelectorAll("[data-bld-kind]").forEach(function (b) {
        b.classList.toggle("active", b === btn);
      });
      doSearch();
    });
  });

  searchForm.addEventListener("submit", doSearch);
  clearBtn.addEventListener("click", function () {
    items = { mod: [], shader: [], resourcepack: [] };
    renderSelected();
    resBox.style.display = "none";
  });

  shareBtn.addEventListener("click", async function () {
    var name = nameEl.value.trim() || ("Сборка " + loaderEl.value + " " + mcEl.value);
    if (totalSelected() === 0 && loaderEl.value !== "vanilla") {
      notice("Добавьте хотя бы один мод, шейдер или ресурспак.", true);
      return;
    }
    shareBtn.disabled = true;
    shareBtn.textContent = "Создаём код...";
    try {
      var r = await fetch(API + "/builder/share", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          name: name,
          mc_version: mcEl.value,
          loader: loaderEl.value,
          mods: items.mod,
          shaders: items.shader,
          resourcepacks: items.resourcepack
        })
      });
      var data = await r.json().catch(function () { return {}; });
      if (!r.ok) {
        notice(data.detail || "Не удалось создать код сборки.", true);
        return;
      }
      lastShare = { code: data.code, url: data.url };
      resCode.textContent = data.code;
      resLink.textContent = data.url;
      resLink.href = "build.html?code=" + encodeURIComponent(data.code);
      openBtn.href = "build.html?code=" + encodeURIComponent(data.code);
      resBox.style.display = "block";
      notice("Сборка создана! Код: " + data.code, false);
    } catch (e) {
      notice("Ошибка связи с сервером.", true);
    } finally {
      shareBtn.disabled = false;
      shareBtn.textContent = "Создать ссылку и код";
    }
  });

  copyCodeBtn.addEventListener("click", async function () {
    if (!lastShare.code) return;
    try { await navigator.clipboard.writeText(lastShare.code); notice("Код скопирован: " + lastShare.code, false); } catch (e) {}
  });
  copyLinkBtn.addEventListener("click", async function () {
    if (!lastShare.url) return;
    try { await navigator.clipboard.writeText(lastShare.url); notice("Ссылка скопирована!", false); } catch (e) {}
  });

  loadVersions().then(function () {
    doSearch();
  });
  renderSelected();
})();
