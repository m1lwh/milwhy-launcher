(function () {
  if (window.MILWHY_REDIRECTING) return;
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "http://127.0.0.1:8000";
  var noticeEl = document.getElementById("build-notice");
  var emptyEl = document.getElementById("build-empty");
  var cardEl = document.getElementById("build-card");
  var formEl = document.getElementById("build-code-form");
  var inputEl = document.getElementById("build-code-input");
  var tagsEl = document.getElementById("build-tags");
  var nameEl = document.getElementById("build-name");
  var ownerEl = document.getElementById("build-owner");
  var codeEl = document.getElementById("build-code");
  var summaryEl = document.getElementById("build-summary");
  var metaEl = document.getElementById("build-meta");
  var copyCodeBtn = document.getElementById("build-copy-code");
  var copyLinkBtn = document.getElementById("build-copy-link");
  var currentCode = "";

  function notice(text, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = text;
    noticeEl.className = "notice-bar" + (isError ? " notice-error" : " notice-ok");
    noticeEl.style.display = "block";
  }

  function clearNotice() {
    if (!noticeEl) return;
    noticeEl.style.display = "none";
    noticeEl.textContent = "";
  }

  function addTag(text, cls) {
    var span = document.createElement("span");
    span.className = "dm-tag" + (cls ? " " + cls : "");
    span.textContent = text;
    tagsEl.appendChild(span);
  }

  function normalizeCode(raw) {
    return String(raw || "").trim().toUpperCase().replace(/[^A-Z0-9]/g, "");
  }

  function fmtDate(ts) {
    if (!ts) return "";
    try {
      return new Date(Number(ts) * 1000).toLocaleDateString("ru-RU");
    } catch (e) {
      return "";
    }
  }

  function copyText(text, okMessage) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () {
        notice(okMessage, false);
      }).catch(function () {
        window.prompt("Скопируйте значение", text);
      });
      return;
    }
    window.prompt("Скопируйте значение", text);
  }

  function loaderLabel(raw) {
    var map = {
      vanilla: "Vanilla",
      fabric: "Fabric",
      quilt: "Quilt",
      forge: "Forge",
      neoforge: "NeoForge",
      optifine: "OptiFine"
    };
    var key = String(raw || "").toLowerCase();
    return map[key] || (raw || "?");
  }

  function renderBuild(data) {
    clearNotice();
    emptyEl.style.display = "none";
    cardEl.style.display = "block";
    currentCode = data.code || currentCode;
    tagsEl.textContent = "";
    addTag("MC " + (data.mc_version || "?"), "dm-tag-van");
    addTag(loaderLabel(data.loader), "dm-tag-van");
    if (data.is_owner) addTag("OWNER", "dm-tag-owner");
    if (data.has_plus) addTag("PLUS", "dm-tag-plus");
    nameEl.textContent = data.name || "Сборка";
    ownerEl.textContent = "Автор: " + (data.owner_name || "неизвестен");
    codeEl.textContent = currentCode;
    var build = data.build || {};
    var projects = Array.isArray(build.projects) ? build.projects : [];
    if (!projects.length) {
      [].concat(build.mods || [], build.shaders || [], build.resourcepacks || []).forEach(function (it) {
        if (it && (it.title || it.slug || it.filename)) {
          projects.push({ name: it.title || it.slug || it.filename, source: it.source || "modrinth" });
        }
      });
    }
    var configs = Array.isArray(build.config_files) ? build.config_files : [];
    summaryEl.textContent = "Модов и проектов: " + projects.length + ". Конфигов: " + configs.length + ".";
    metaEl.textContent = "";
    var rows = [
      ["Версия Minecraft", data.mc_version || "?"],
      ["Загрузчик", loaderLabel(data.loader) + (build.loader_version ? " " + build.loader_version : "")],
      ["Использований", String(Number(data.uses) || 0)],
      ["Создано", fmtDate(data.created_at)]
    ];
    rows.forEach(function (row) {
      var item = document.createElement("div");
      item.className = "build-meta-item";
      var label = document.createElement("span");
      label.textContent = row[0];
      var value = document.createElement("strong");
      value.textContent = row[1];
      item.appendChild(label);
      item.appendChild(value);
      metaEl.appendChild(item);
    });
    if (projects.length) {
      var list = document.createElement("div");
      list.className = "build-projects";
      var title = document.createElement("div");
      title.className = "build-projects-title";
      title.textContent = "Состав сборки";
      list.appendChild(title);
      projects.slice(0, 60).forEach(function (p) {
        var row = document.createElement("div");
        row.className = "build-project-row";
        var n = document.createElement("span");
        n.textContent = p.title || p.slug || p.project_id || "Проект";
        var t = document.createElement("span");
        t.className = "mono";
        t.textContent = p.source || p.project_type || "";
        row.appendChild(n);
        row.appendChild(t);
        list.appendChild(row);
      });
      if (projects.length > 60) {
        var more = document.createElement("div");
        more.className = "build-project-row";
        more.textContent = "И ещё " + (projects.length - 60) + " проектов";
        list.appendChild(more);
      }
      cardEl.insertBefore(list, cardEl.querySelector(".build-actions"));
    }
  }

  function showEmpty(heading, text) {
    cardEl.style.display = "none";
    emptyEl.style.display = "block";
    var title = emptyEl.querySelector(".pane-title");
    var note = emptyEl.querySelector(".muted-note");
    if (title) title.textContent = heading;
    if (note) note.textContent = text;
  }

  async function loadBuild(code) {
    var norm = normalizeCode(code);
    if (norm.length < 4) {
      showEmpty("Нужен код сборки", "Код состоит из 4-16 латинских букв и цифр.");
      notice("Проверьте код сборки", true);
      return;
    }
    if (inputEl) inputEl.value = norm;
    try {
      var res = await fetch(API + "/builds/" + encodeURIComponent(norm), { credentials: "omit" });
      if (res.status === 404) {
        showEmpty("Сборка не найдена", "Проверьте код: возможно, он устарел или удалён автором.");
        notice("Код сборки не найден", true);
        return;
      }
      if (!res.ok) {
        notice("Не удалось загрузить сборку", true);
        return;
      }
      var data = await res.json();
      if (cardEl.querySelector(".build-projects")) {
        cardEl.querySelector(".build-projects").remove();
      }
      renderBuild(data);
    } catch (e) {
      notice("Ошибка сети. Не удалось подключиться к API.", true);
    }
  }

  if (formEl) {
    formEl.addEventListener("submit", function (ev) {
      ev.preventDefault();
      var code = normalizeCode(inputEl ? inputEl.value : "");
      if (!code) {
        notice("Введите код сборки", true);
        return;
      }
      var url = new URL(window.location.href);
      url.searchParams.set("code", code);
      window.history.replaceState(null, "", url.toString());
      loadBuild(code);
    });
  }
  if (copyCodeBtn) {
    copyCodeBtn.addEventListener("click", function () {
      if (currentCode) copyText(currentCode, "Код сборки скопирован");
    });
  }
  if (copyLinkBtn) {
    copyLinkBtn.addEventListener("click", function () {
      if (!currentCode) return;
      var url = new URL("build.html", window.location.href);
      url.searchParams.set("code", currentCode);
      copyText(url.toString(), "Ссылка на сборку скопирована");
    });
  }

  var params = new URLSearchParams(window.location.search);
  var initial = normalizeCode(params.get("code") || "");
  if (initial) {
    loadBuild(initial);
  } else {
    showEmpty("Нужен код сборки", "Откройте ссылку вида build.html?code=XXXXXXX или вставьте код в поле ниже.");
  }
})();
