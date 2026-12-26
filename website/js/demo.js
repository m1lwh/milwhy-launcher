(function () {
  var D = window.MILWHY_DATA;
  var root = document.getElementById("demo-shell");
  if (!D || !root) return;

  var state = {
    tab: "home",
    theme: "oled",
    builds: D.initialBuilds.map(function (b) {
      return Object.assign({}, b, { mods: b.mods.slice() });
    }),
    activeBuildId: D.initialBuilds[0].id,
    accounts: D.initialAccounts.slice(),
    activeAccountId: D.initialAccounts[0].id,
    installLoader: "Fabric",
    modQuery: "",
    modResults: D.fallbackMods.slice(),
    modSource: "локальный кэш",
    loadingSkeleton: false,
    ramMb: 4096,
    javaSel: "auto",
    gamemode: true,
    launchPhase: "idle",
    launchPct: 0,
    launchLabel: "Готово к запуску",
    sessionSecs: 0,
    toast: "",
    modal: null
  };

  var launchTimer = null;
  var playtimeTimer = null;
  var skelTimer = null;

  var bodyEl = document.getElementById("demo-body");
  var titleEl = document.getElementById("demo-header-title");
  var accPillEl = document.getElementById("demo-account-pill");
  var dockMetaEl = document.getElementById("demo-dock-meta");
  var dockProgEl = document.getElementById("demo-progress-wrap");
  var dockFillEl = document.getElementById("demo-progress-fill");
  var dockLabelEl = document.getElementById("demo-progress-label");
  var playBtn = document.getElementById("demo-play-btn");
  var sidePlaytimeEl = document.getElementById("demo-side-playtime");
  var sideRssEl = document.getElementById("demo-side-rss");
  var navBtns = document.querySelectorAll(".demo-nav-btn[data-dm-tab]");
  var themeBar = document.getElementById("demo-theme-bar");
  var replaySkelBtn = document.getElementById("demo-replay-skel");

  function activeBuild() {
    for (var i = 0; i < state.builds.length; i++) {
      if (state.builds[i].id === state.activeBuildId) return state.builds[i];
    }
    return state.builds[0] || null;
  }

  function activeAccount() {
    for (var i = 0; i < state.accounts.length; i++) {
      if (state.accounts[i].id === state.activeAccountId) return state.accounts[i];
    }
    return state.accounts[0];
  }

  function totalPlaytime() {
    var sum = state.sessionSecs;
    for (var i = 0; i < state.builds.length; i++) sum += state.builds[i].playtimeSecs;
    return sum;
  }

  function fmtPlaytime(sec) {
    var h = Math.floor(sec / 3600);
    var m = Math.floor((sec % 3600) / 60);
    var s = sec % 60;
    if (h > 0) return h + " ч " + m + " мин";
    if (m > 0) return m + " мин " + s + " с";
    return s + " с";
  }

  function fmtDownloads(n) {
    if (n >= 1000000) return (n / 1000000).toFixed(1) + "M";
    if (n >= 1000) return (n / 1000).toFixed(1) + "K";
    return String(n);
  }

  function accountIconSvg(type) {
    if (type === "ely") {
      return '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="1" y="1" width="14" height="14" fill="none" stroke="#1F915A" stroke-width="1.5"/><path d="M5 4.5H11V6.2H6.8V7.2H10.2V8.8H6.8V9.8H11V11.5H5Z" fill="#1F915A"/></svg>';
    }
    if (type === "ms") {
      return '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="1" y="1" width="6.2" height="6.2" fill="#BF7135"/><rect x="8.8" y="1" width="6.2" height="6.2" fill="#229B62"/><rect x="1" y="8.8" width="6.2" height="6.2" fill="#2E86B8"/><rect x="8.8" y="8.8" width="6.2" height="6.2" fill="#C79638"/></svg>';
    }
    return '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="2" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.4"/><rect x="5" y="6" width="2" height="2" fill="currentColor"/><rect x="9" y="6" width="2" height="2" fill="currentColor"/><path d="M5 11H11" stroke="currentColor" stroke-width="1.4"/></svg>';
  }

  function screenshotSvg(s) {
    return (
      '<svg viewBox="0 0 320 180" style="width:100%;height:auto;aspect-ratio:16/9;display:block;" aria-hidden="true">' +
      '<rect x="0" y="0" width="320" height="180" fill="' + s.sky + '"/>' +
      '<rect x="0" y="96" width="320" height="84" fill="' + s.horizon + '"/>' +
      '<rect x="242" y="26" width="28" height="28" fill="' + s.sun + '"/>' +
      '<polygon points="0,126 60,126 60,104 128,104 128,122 192,122 192,98 258,98 258,128 320,128 320,180 0,180" fill="' + s.hillA + '"/>' +
      '<polygon points="0,144 92,144 92,130 168,130 168,148 260,148 260,136 320,136 320,180 0,180" fill="' + s.hillB + '"/>' +
      '<rect x="86" y="76" width="24" height="24" fill="' + s.blockA + '"/>' +
      '<rect x="110" y="76" width="24" height="24" fill="' + s.blockB + '"/>' +
      '<rect x="110" y="100" width="24" height="24" fill="' + s.blockA + '"/>' +
      '<rect x="208" y="88" width="16" height="16" fill="' + s.blockB + '"/>' +
      '</svg>'
    );
  }

  function showToast(msg) {
    state.toast = msg;
    renderHeader();
    setTimeout(function () {
      if (state.toast === msg) {
        state.toast = "";
        renderHeader();
      }
    }, 2800);
  }

  function triggerSkeleton(ms, cb) {
    state.loadingSkeleton = true;
    clearTimeout(skelTimer);
    renderBody();
    skelTimer = setTimeout(function () {
      state.loadingSkeleton = false;
      if (cb) cb();
      renderBody();
    }, ms);
  }

  function renderThemeBar() {
    if (!themeBar) return;
    themeBar.innerHTML = D.themes
      .map(function (t) {
        return (
          '<button type="button" class="demo-theme-btn' +
          (state.theme === t.id ? " active" : "") +
          '" data-theme-id="' +
          t.id +
          '"><span class="swatch" style="background:' +
          t.swatch +
          '"></span>' +
          t.label +
          "</button>"
        );
      })
      .join("");
    themeBar.querySelectorAll("[data-theme-id]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        state.theme = btn.getAttribute("data-theme-id");
        root.setAttribute("data-dm-theme", state.theme);
        renderThemeBar();
      });
    });
  }

  function renderHeader() {
    var titles = {
      home: "Главная",
      builds: "Сборки",
      install: "Установить",
      mods: "Моды · Modrinth",
      accounts: "Аккаунты",
      settings: "Настройки"
    };
    if (titleEl) {
      titleEl.textContent = state.toast ? state.toast : titles[state.tab] || "Главная";
    }
    var acc = activeAccount();
    if (accPillEl && acc) {
      accPillEl.innerHTML = accountIconSvg(acc.type) + "<span>" + acc.name + "</span>";
    }
    if (sidePlaytimeEl) sidePlaytimeEl.textContent = fmtPlaytime(totalPlaytime());
    if (sideRssEl) {
      sideRssEl.textContent = state.launchPhase === "running" ? "91 MB" : "89 MB";
    }
    navBtns.forEach(function (btn) {
      var tab = btn.getAttribute("data-dm-tab");
      btn.classList.toggle("active", tab === state.tab);
      if (tab === "mods") {
        var b = activeBuild();
        btn.style.display = b && b.loader === "Vanilla" ? "none" : "flex";
      }
    });
  }

  function renderDock() {
    var b = activeBuild();
    if (dockMetaEl) {
      if (b) {
        dockMetaEl.innerHTML =
          "<strong>" +
          b.name +
          "</strong><span>" +
          b.ram +
          " MB · " +
          fmtPlaytime(b.playtimeSecs + (state.launchPhase === "running" ? state.sessionSecs : 0)) +
          "</span>";
      } else {
        dockMetaEl.innerHTML = "<strong>Нет сборок</strong><span>Создайте сборку во вкладке Установить</span>";
      }
    }
    if (dockProgEl && dockFillEl && dockLabelEl) {
      if (state.launchPhase === "loading" || state.launchPhase === "running") {
        dockProgEl.style.display = "flex";
        dockFillEl.style.width = state.launchPct + "%";
        dockLabelEl.textContent = state.launchLabel;
      } else {
        dockProgEl.style.display = "none";
      }
    }
    if (playBtn) {
      if (state.launchPhase === "running") {
        playBtn.textContent = "СТОП";
        playBtn.className = "demo-btn demo-btn-danger demo-play-btn";
      } else if (state.launchPhase === "loading") {
        playBtn.textContent = "ОТМЕНА";
        playBtn.className = "demo-btn demo-play-btn";
      } else {
        playBtn.textContent = "ИГРАТЬ";
        playBtn.className = "demo-btn demo-btn-accent demo-play-btn";
      }
    }
  }

  function skeletonListHtml(rows) {
    var html = '<div class="dm-list">';
    for (var i = 0; i < rows; i++) {
      html +=
        '<div class="skel-row">' +
        '<div class="skel-stack">' +
        '<div class="skel-box skel-line" style="width:' +
        (38 + (i % 3) * 14) +
        '%"></div>' +
        '<div class="skel-box skel-line-sm" style="width:' +
        (56 + (i % 2) * 18) +
        '%"></div>' +
        "</div>" +
        '<div class="skel-box skel-btn"></div>' +
        "</div>";
    }
    return html + "</div>";
  }

  function renderHome() {
    var b = activeBuild();
    var metrics =
      '<div class="dm-metrics-row">' +
      '<div class="dm-metric"><div class="dm-metric-val">' +
      fmtPlaytime(totalPlaytime()) +
      '</div><div class="dm-metric-lbl">Всего в игре</div></div>' +
      '<div class="dm-metric"><div class="dm-metric-val">' +
      state.builds.length +
      '</div><div class="dm-metric-lbl">Сборок</div></div>' +
      '<div class="dm-metric"><div class="dm-metric-val">89 MB</div><div class="dm-metric-lbl">VmRSS</div></div>' +
      '<div class="dm-metric"><div class="dm-metric-val">' +
      (state.launchPhase === "running" ? "В игре" : "Готово") +
      '</div><div class="dm-metric-lbl">Статус</div></div>' +
      "</div>";

    var buildsHtml =
      '<div class="dm-list">' +
      state.builds
        .map(function (item) {
          var isAct = b && item.id === b.id;
          var extra =
            item.loader === "Vanilla"
              ? ""
              : '<button type="button" class="demo-btn" data-open-mods="' + item.id + '">Моды (' + item.mods.length + ")</button>";
          return (
            '<div class="dm-row">' +
            '<div class="dm-row-main">' +
            '<div class="dm-row-title"><span class="dm-tag ' +
            (item.loader === "Vanilla" ? "dm-tag-van" : item.loader === "Forge" ? "dm-tag-frg" : "") +
            '">' +
            item.badge +
            "</span>" +
            item.name +
            (isAct ? ' <span class="dm-tag dm-tag-van">АКТИВНА</span>' : "") +
            "</div>" +
            '<div class="dm-row-sub">' +
            item.date +
            " · " +
            item.ram +
            " MB · " +
            fmtPlaytime(item.playtimeSecs + (isAct && state.launchPhase === "running" ? state.sessionSecs : 0)) +
            "</div>" +
            "</div>" +
            '<div class="dm-row-actions">' +
            extra +
            '<button type="button" class="demo-btn' +
            (isAct ? " demo-btn-accent" : "") +
            '" data-select-build="' +
            item.id +
            '">' +
            (isAct ? "Выбрана" : "Выбрать") +
            "</button>" +
            "</div>" +
            "</div>"
          );
        })
        .join("") +
      "</div>";

    var shotsHtml =
      '<div class="dm-row-sub" style="margin-top:4px;">СКРИНШОТЫ АКТИВНОЙ СБОРКИ (нажмите для просмотра)</div>' +
      '<div class="dm-shot-grid">' +
      D.screenshots
        .slice(0, 2)
        .map(function (s) {
          return (
            '<button type="button" class="dm-shot-btn" data-open-shot="' +
            s.id +
            '">' +
            screenshotSvg(s) +
            '<div class="dm-shot-cap">' +
            s.file +
            " · " +
            s.label +
            "</div></button>"
          );
        })
        .join("") +
      "</div>";

    return metrics + buildsHtml + shotsHtml;
  }

  function renderBuilds() {
    var html = '<div class="dm-list">';
    html += state.builds
      .map(function (item) {
        var modBtn =
          item.loader === "Vanilla"
            ? ""
            : '<button type="button" class="demo-btn" data-open-mods="' + item.id + '">Моды (' + item.mods.length + ")</button>";
        return (
          '<div class="dm-row">' +
          '<div class="dm-row-main">' +
          '<div class="dm-row-title"><span class="dm-tag ' +
          (item.loader === "Vanilla" ? "dm-tag-van" : item.loader === "Forge" ? "dm-tag-frg" : "") +
          '">' +
          item.badge +
          "</span>" +
          item.name +
          "</div>" +
          '<div class="dm-row-sub">MC ' +
          item.mc +
          " · " +
          item.ram +
          " MB · наиграно " +
          fmtPlaytime(item.playtimeSecs) +
          "</div>" +
          "</div>" +
          '<div class="dm-row-actions">' +
          modBtn +
          '<button type="button" class="demo-btn" data-open-shot="shot-1">Скриншоты</button>' +
          '<button type="button" class="demo-btn" data-select-build="' +
          item.id +
          '">Выбрать</button>' +
          '<button type="button" class="demo-btn demo-btn-danger" data-ask-del="' +
          item.id +
          '">Удалить</button>' +
          "</div>" +
          "</div>"
        );
      })
      .join("");
    html += "</div>";
    html +=
      '<div class="dm-row-sub">Для ванильных сборок кнопка «Моды» скрыта. Удаление сборки запрашивает подтверждение.</div>';
    return html;
  }

  function renderInstall() {
    var loaders = Object.keys(D.loaderCatalog);
    var tabs =
      '<div class="dm-tabs">' +
      loaders
        .map(function (l) {
          return (
            '<button type="button" class="dm-tab' +
            (state.installLoader === l ? " active" : "") +
            '" data-inst-loader="' +
            l +
            '">' +
            l +
            "</button>"
          );
        })
        .join("") +
      "</div>";

    if (state.loadingSkeleton) return tabs + skeletonListHtml(5);

    var entries = D.loaderCatalog[state.installLoader] || [];
    var rows =
      '<div class="dm-list">' +
      entries
        .map(function (e) {
          return (
            '<div class="dm-row">' +
            '<div class="dm-row-main">' +
            '<div class="dm-row-title">' +
            state.installLoader +
            " " +
            e.mc +
            ' <span class="dm-tag">' +
            e.tag +
            "</span></div>" +
            '<div class="dm-row-sub">Сборка загрузчика: ' +
            e.ver +
            "</div>" +
            "</div>" +
            '<div class="dm-row-actions">' +
            '<button type="button" class="demo-btn demo-btn-accent" data-create-build="' +
            e.mc +
            '">Создать сборку</button>' +
            "</div>" +
            "</div>"
          );
        })
        .join("") +
      "</div>";
    return tabs + rows;
  }

  function renderMods() {
    var b = activeBuild();
    if (!b || b.loader === "Vanilla") {
      return '<div class="dm-list"><div class="dm-row"><div class="dm-row-sub">Ванильная сборка не поддерживает моды. Выберите Fabric, Forge, NeoForge или Quilt.</div></div></div>';
    }

    var search =
      '<form class="dm-search-bar" id="dm-mod-form">' +
      '<input type="text" class="dm-input" id="dm-mod-input" value="' +
      state.modQuery.replace(/"/g, "&quot;") +
      '" aria-label="Поиск модов на Modrinth">' +
      '<button type="submit" class="demo-btn demo-btn-accent">Поиск Modrinth</button>' +
      "</form>" +
      '<div class="dm-row-sub">Источник: ' +
      state.modSource +
      " · сборка: " +
      b.name +
      " · удаление модов мгновенное</div>";

    var installed =
      '<div class="dm-list">' +
      (b.mods.length === 0
        ? '<div class="dm-row"><div class="dm-row-sub">В этой сборке пока нет модов.</div></div>'
        : b.mods
            .map(function (m, idx) {
              return (
                '<div class="dm-row">' +
                '<div class="dm-row-main"><div class="dm-row-title">' +
                m.name +
                '</div><div class="dm-row-sub">' +
                m.size +
                " · включён</div></div>" +
                '<button type="button" class="demo-btn demo-btn-danger" data-del-mod="' +
                idx +
                '">Удалить</button>' +
                "</div>"
              );
            })
            .join("")) +
      "</div>";

    if (state.loadingSkeleton) return search + installed + skeletonListHtml(4);

    var catalog =
      '<div class="dm-list">' +
      state.modResults
        .map(function (p) {
          return (
            '<div class="dm-row">' +
            '<div class="dm-row-main">' +
            '<div class="dm-row-title">' +
            p.title +
            ' <span class="dm-tag">' +
            fmtDownloads(p.downloads) +
            "</span></div>" +
            '<div class="dm-row-sub">' +
            (p.author ? p.author + " · " : "") +
            (p.description || "").slice(0, 96) +
            "</div>" +
            "</div>" +
            '<button type="button" class="demo-btn demo-btn-accent" data-add-mod="' +
            p.project_id +
            '">Установить</button>' +
            "</div>"
          );
        })
        .join("") +
      "</div>";

    return search + installed + catalog;
  }

  function renderAccounts() {
    var list =
      '<div class="dm-list">' +
      state.accounts
        .map(function (a) {
          var isAct = a.id === state.activeAccountId;
          return (
            '<div class="dm-row">' +
            '<div class="dm-row-main">' +
            '<div class="dm-row-title">' +
            accountIconSvg(a.type) +
            "<span>" +
            a.name +
            "</span>" +
            (a.elySkin ? ' <span class="dm-tag dm-tag-van">ELY SKIN</span>' : "") +
            "</div>" +
            '<div class="dm-row-sub">' +
            a.typeLabel +
            "</div>" +
            "</div>" +
            '<button type="button" class="demo-btn' +
            (isAct ? " demo-btn-accent" : "") +
            '" data-sel-acc="' +
            a.id +
            '">' +
            (isAct ? "Активен" : "Выбрать") +
            "</button>" +
            "</div>"
          );
        })
        .join("") +
      "</div>";

    var addOffline =
      '<form class="dm-settings-grid" id="dm-add-acc-form">' +
      '<div class="dm-field">' +
      '<label for="dm-new-nick">Новый пиратский профиль</label>' +
      '<input id="dm-new-nick" type="text" class="dm-input">' +
      '<label style="justify-content:flex-start;gap:8px;cursor:pointer;">' +
      '<input id="dm-ely-skin" type="checkbox" checked> Использовать скины Ely.by' +
      "</label>" +
      '<button type="submit" class="demo-btn demo-btn-accent">Добавить профиль</button>' +
      "</div>" +
      '<div class="dm-field">' +
      "<label>Браузерная авторизация</label>" +
      '<div class="dm-row-sub">Ely.by: OAuth2 + PKCE S256 (публичный клиент milwhy-launcher, без Client Secret).</div>' +
      '<div class="dm-row-sub">Microsoft: Device Code Flow с входом в браузере.</div>' +
      "</div>" +
      "</form>";

    return list + addOffline;
  }

  function renderSettings() {
    var html =
      '<div class="dm-settings-grid">' +
      '<div class="dm-field">' +
      '<label for="dm-ram">Выделено ОЗУ <span>' +
      state.ramMb +
      " MB</span></label>" +
      '<input id="dm-ram" class="dm-range" type="range" min="1024" max="12288" step="512" value="' +
      state.ramMb +
      '">' +
      '<div class="dm-row-sub">Автоматический расчёт для текущей сборки</div>' +
      "</div>" +
      '<div class="dm-field">' +
      '<label for="dm-java">Версия Java</label>' +
      '<select id="dm-java" class="dm-select">' +
      '<option value="auto"' +
      (state.javaSel === "auto" ? " selected" : "") +
      ">Автоподбор (рекомендуется)</option>" +
      '<option value="8"' +
      (state.javaSel === "8" ? " selected" : "") +
      ">Temurin 8 (для MC 1.7 - 1.16.5)</option>" +
      '<option value="17"' +
      (state.javaSel === "17" ? " selected" : "") +
      ">Temurin 17 (для MC 1.17 - 1.20.4)</option>" +
      '<option value="21"' +
      (state.javaSel === "21" ? " selected" : "") +
      ">Temurin 21 (для MC 1.20.5+)</option>" +
      '<option value="25"' +
      (state.javaSel === "25" ? " selected" : "") +
      ">Temurin 25</option>" +
      "</select>" +
      "</div>" +
      '<div class="dm-field">' +
      "<label>Темы оформления (6)</label>" +
      '<div class="dm-tabs">' +
      D.themes
        .map(function (t) {
          return (
            '<button type="button" class="demo-theme-btn' +
            (state.theme === t.id ? " active" : "") +
            '" data-inner-theme="' +
            t.id +
            '"><span class="swatch" style="background:' +
            t.swatch +
            '"></span>' +
            t.label +
            "</button>"
          );
        })
        .join("") +
      "</div>" +
      "</div>" +
      '<div class="dm-field">' +
      "<label>Оптимизация Linux</label>" +
      '<label style="justify-content:flex-start;gap:8px;cursor:pointer;">' +
      '<input id="dm-gm" type="checkbox"' +
      (state.gamemode ? " checked" : "") +
      "> Запускать через gamemoderun" +
      "</label>" +
      '<div class="dm-row-sub">Путь игры: ~/.milwhy · конфиг: ~/.config/milwhy-launcher</div>' +
      "</div>" +
      "</div>";
    return html;
  }

  function renderModal() {
    if (!state.modal) return "";
    if (state.modal.type === "confirm-del") {
      var target = state.builds.find(function (b) {
        return b.id === state.modal.buildId;
      });
      if (!target) return "";
      return (
        '<div class="dm-modal-backdrop">' +
        '<div class="dm-modal">' +
        '<h4 class="dm-modal-title">Удалить сборку?</h4>' +
        '<p class="dm-modal-body">Сборка «' +
        target.name +
        "» будет удалена из списка. Это действие касается только выбранной сборки.</p>" +
        '<div class="dm-row-actions">' +
        '<button type="button" class="demo-btn demo-btn-danger" id="dm-confirm-del-yes">Да</button>' +
        '<button type="button" class="demo-btn" id="dm-modal-close">Отмена</button>' +
        "</div>" +
        "</div></div>"
      );
    }
    if (state.modal.type === "shot") {
      var s =
        D.screenshots.find(function (x) {
          return x.id === state.modal.shotId;
        }) || D.screenshots[0];
      return (
        '<div class="dm-modal-backdrop">' +
        '<div class="dm-modal dm-modal-wide">' +
        '<div style="display:flex;justify-content:space-between;align-items:center;gap:12px;">' +
        '<h4 class="dm-modal-title">' +
        s.file +
        "</h4>" +
        '<button type="button" class="demo-btn" id="dm-modal-close">Закрыть</button>' +
        "</div>" +
        screenshotSvg(s) +
        '<div class="dm-tabs">' +
        D.screenshots
          .map(function (item) {
            return (
              '<button type="button" class="dm-tab' +
              (item.id === s.id ? " active" : "") +
              '" data-switch-shot="' +
              item.id +
              '">' +
              item.file.slice(11, 19) +
              "</button>"
            );
          })
          .join("") +
        "</div>" +
        "</div></div>"
      );
    }
    return "";
  }

  function renderBody() {
    if (!bodyEl) return;
    var html = "";
    if (state.tab === "home") html = renderHome();
    else if (state.tab === "builds") html = renderBuilds();
    else if (state.tab === "install") html = renderInstall();
    else if (state.tab === "mods") html = renderMods();
    else if (state.tab === "accounts") html = renderAccounts();
    else if (state.tab === "settings") html = renderSettings();
    bodyEl.innerHTML = html;

    var existingModal = root.querySelector(".dm-modal-backdrop");
    if (existingModal) existingModal.remove();
    var mHtml = renderModal();
    if (mHtml) root.insertAdjacentHTML("beforeend", mHtml);

    bindBodyEvents();
  }

  function searchModrinth(q) {
    state.modQuery = q;
    state.loadingSkeleton = true;
    renderBody();
    var query = q.trim();
    var url =
      "https://api.modrinth.com/v2/search?limit=6&facets=" +
      encodeURIComponent('[["project_type:mod"]]') +
      "&query=" +
      encodeURIComponent(query);

    var done = false;
    var fallbackTimer = setTimeout(function () {
      if (done) return;
      done = true;
      applyFallback(query);
    }, 3500);

    fetch(url)
      .then(function (r) {
        if (!r.ok) throw new Error("HTTP " + r.status);
        return r.json();
      })
      .then(function (data) {
        if (done) return;
        done = true;
        clearTimeout(fallbackTimer);
        state.modResults = (data.hits || []).slice(0, 6);
        state.modSource = "Modrinth API v2 (живой ответ)";
        state.loadingSkeleton = false;
        renderBody();
      })
      .catch(function () {
        if (done) return;
        done = true;
        clearTimeout(fallbackTimer);
        applyFallback(query);
      });
  }

  function applyFallback(query) {
    var lq = query.toLowerCase();
    state.modResults = D.fallbackMods.filter(function (m) {
      return !lq || m.title.toLowerCase().includes(lq) || m.description.toLowerCase().includes(lq);
    });
    state.modSource = "локальный кэш";
    state.loadingSkeleton = false;
    renderBody();
  }

  function bindBodyEvents() {
    bodyEl.querySelectorAll("[data-select-build]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.activeBuildId = el.getAttribute("data-select-build");
        var b = activeBuild();
        if (b && b.loader === "Vanilla" && state.tab === "mods") state.tab = "builds";
        renderHeader();
        renderDock();
        renderBody();
      });
    });

    bodyEl.querySelectorAll("[data-open-mods]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.activeBuildId = el.getAttribute("data-open-mods");
        state.tab = "mods";
        renderHeader();
        renderDock();
        triggerSkeleton(360);
      });
    });

    bodyEl.querySelectorAll("[data-ask-del]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.modal = { type: "confirm-del", buildId: el.getAttribute("data-ask-del") };
        renderBody();
      });
    });

    bodyEl.querySelectorAll("[data-open-shot]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.modal = { type: "shot", shotId: el.getAttribute("data-open-shot") };
        renderBody();
      });
    });

    bodyEl.querySelectorAll("[data-inst-loader]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.installLoader = el.getAttribute("data-inst-loader");
        triggerSkeleton(380);
      });
    });

    bodyEl.querySelectorAll("[data-create-build]").forEach(function (el) {
      el.addEventListener("click", function () {
        var mc = el.getAttribute("data-create-build");
        var ldr = state.installLoader;
        var badge = ldr === "Vanilla" ? "VAN" : ldr === "Fabric" ? "FAB" : ldr === "Forge" ? "FRG" : ldr === "NeoForge" ? "NEO" : ldr === "Quilt" ? "QLT" : "OPT";
        var id = "b-" + Date.now();
        state.builds.unshift({
          id: id,
          name: ldr + " " + mc,
          mc: mc,
          loader: ldr,
          badge: badge,
          ram: ldr === "Forge" || ldr === "NeoForge" ? 6144 : 4096,
          playtimeSecs: 0,
          date: "2026-12-26",
          mods: []
        });
        state.activeBuildId = id;
        state.tab = "builds";
        showToast("Создана сборка " + ldr + " " + mc);
        renderDock();
        renderBody();
      });
    });

    bodyEl.querySelectorAll("[data-add-mod]").forEach(function (el) {
      el.addEventListener("click", function () {
        var pid = el.getAttribute("data-add-mod");
        var proj = state.modResults.find(function (m) {
          return m.project_id === pid;
        });
        var b = activeBuild();
        if (!proj || !b) return;
        var fname = (proj.slug || proj.title.toLowerCase().replace(/\s+/g, "-")) + ".jar";
        if (!b.mods.some(function (m) { return m.name === fname; })) {
          b.mods.push({ name: fname, size: "0.9 MB" });
          showToast("Добавлен мод " + proj.title);
        }
        renderBody();
      });
    });

    bodyEl.querySelectorAll("[data-del-mod]").forEach(function (el) {
      el.addEventListener("click", function () {
        var idx = Number(el.getAttribute("data-del-mod"));
        var b = activeBuild();
        if (b && b.mods[idx]) {
          var removed = b.mods.splice(idx, 1)[0];
          showToast("Удалён " + removed.name);
          renderBody();
        }
      });
    });

    var modForm = document.getElementById("dm-mod-form");
    if (modForm) {
      modForm.addEventListener("submit", function (e) {
        e.preventDefault();
        var inp = document.getElementById("dm-mod-input");
        searchModrinth(inp ? inp.value : "");
      });
    }

    bodyEl.querySelectorAll("[data-sel-acc]").forEach(function (el) {
      el.addEventListener("click", function () {
        state.activeAccountId = el.getAttribute("data-sel-acc");
        renderHeader();
        renderBody();
      });
    });

    var addAccForm = document.getElementById("dm-add-acc-form");
    if (addAccForm) {
      addAccForm.addEventListener("submit", function (e) {
        e.preventDefault();
        var nick = (document.getElementById("dm-new-nick").value || "").trim();
        var elySkin = document.getElementById("dm-ely-skin").checked;
        if (!nick) return;
        var id = "off-" + Date.now();
        state.accounts.push({
          id: id,
          name: nick,
          type: "offline",
          typeLabel: "Пиратский",
          elySkin: elySkin
        });
        state.activeAccountId = id;
        showToast("Добавлен профиль " + nick);
        renderBody();
      });
    }

    var ramSlider = document.getElementById("dm-ram");
    if (ramSlider) {
      ramSlider.addEventListener("input", function () {
        state.ramMb = Number(ramSlider.value);
        var b = activeBuild();
        if (b) b.ram = state.ramMb;
        var lbl = ramSlider.parentElement.querySelector("label span");
        if (lbl) lbl.textContent = state.ramMb + " MB";
        renderDock();
      });
    }

    var javaSel = document.getElementById("dm-java");
    if (javaSel) {
      javaSel.addEventListener("change", function () {
        state.javaSel = javaSel.value;
      });
    }

    var gmBox = document.getElementById("dm-gm");
    if (gmBox) {
      gmBox.addEventListener("change", function () {
        state.gamemode = gmBox.checked;
      });
    }

    bodyEl.querySelectorAll("[data-inner-theme]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        state.theme = btn.getAttribute("data-inner-theme");
        root.setAttribute("data-dm-theme", state.theme);
        renderThemeBar();
        renderBody();
      });
    });

    var closeModal = document.getElementById("dm-modal-close");
    if (closeModal) {
      closeModal.addEventListener("click", function () {
        state.modal = null;
        renderBody();
      });
    }

    var yesDel = document.getElementById("dm-confirm-del-yes");
    if (yesDel) {
      yesDel.addEventListener("click", function () {
        if (state.modal && state.modal.buildId) {
          state.builds = state.builds.filter(function (b) {
            return b.id !== state.modal.buildId;
          });
          if (!activeBuild() && state.builds.length) state.activeBuildId = state.builds[0].id;
        }
        state.modal = null;
        showToast("Сборка удалена");
        renderDock();
        renderBody();
      });
    }

    root.querySelectorAll("[data-switch-shot]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        state.modal = { type: "shot", shotId: btn.getAttribute("data-switch-shot") };
        renderBody();
      });
    });
  }

  function stopSession() {
    clearInterval(launchTimer);
    clearInterval(playtimeTimer);
    if (state.launchPhase === "running") {
      var b = activeBuild();
      if (b) b.playtimeSecs += state.sessionSecs;
    }
    state.sessionSecs = 0;
    state.launchPhase = "idle";
    state.launchPct = 0;
    renderHeader();
    renderDock();
    renderBody();
  }

  function startSession() {
    var b = activeBuild();
    if (!b) return;
    state.launchPhase = "loading";
    state.launchPct = 8;
    state.launchLabel = "Проверка SHA-1 библиотек...";
    renderDock();
    var stages = [
      { p: 32, t: "assets/indexes/" + b.mc + ".json" },
      { p: 61, t: "Загрузка библиотек (16 потоков)..." },
      { p: 88, t: "Распаковка нативных библиотек..." },
      { p: 100, t: "Запуск JVM с параметрами " + b.ram + " MB..." }
    ];
    var idx = 0;
    launchTimer = setInterval(function () {
      if (idx < stages.length) {
        state.launchPct = stages[idx].p;
        state.launchLabel = stages[idx].t;
        idx++;
        renderDock();
      } else {
        clearInterval(launchTimer);
        state.launchPhase = "running";
        state.launchPct = 100;
        state.launchLabel = b.name + " запущен · идёт учёт времени";
        renderHeader();
        renderDock();
        renderBody();
        playtimeTimer = setInterval(function () {
          state.sessionSecs += 1;
          renderHeader();
          renderDock();
          if (state.tab === "home") renderBody();
        }, 1000);
      }
    }, 450);
  }

  navBtns.forEach(function (btn) {
    btn.addEventListener("click", function () {
      state.tab = btn.getAttribute("data-dm-tab");
      renderHeader();
      if (state.tab === "install" || state.tab === "mods") {
        triggerSkeleton(400);
      } else {
        renderBody();
      }
    });
  });

  if (accPillEl) {
    accPillEl.addEventListener("click", function () {
      state.tab = "accounts";
      renderHeader();
      renderBody();
    });
  }

  if (playBtn) {
    playBtn.addEventListener("click", function () {
      if (state.launchPhase === "idle") startSession();
      else stopSession();
    });
  }

  if (replaySkelBtn) {
    replaySkelBtn.addEventListener("click", function () {
      if (state.tab !== "install" && state.tab !== "mods") {
        state.tab = "install";
        renderHeader();
      }
      triggerSkeleton(1100);
    });
  }

  renderThemeBar();
  renderHeader();
  renderDock();
  renderBody();
})();
