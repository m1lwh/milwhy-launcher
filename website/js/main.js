(function () {
  var D = window.MILWHY_DATA;

  var themeToggle = document.getElementById("site-theme-toggle");
  var savedTheme = null;
  try {
    savedTheme = localStorage.getItem("milwhy_site_theme");
  } catch (e) {}
  if (savedTheme === "parchment" || savedTheme === "basalt") {
    document.documentElement.setAttribute("data-theme", savedTheme);
  }

  function updateThemeLabel() {
    if (!themeToggle) return;
    var cur = document.documentElement.getAttribute("data-theme") || "basalt";
    themeToggle.textContent = cur === "basalt" ? "ПЕРГАМЕНТ" : "БАЗАЛЬТ";
  }

  if (themeToggle) {
    updateThemeLabel();
    themeToggle.addEventListener("click", function () {
      var cur = document.documentElement.getAttribute("data-theme") || "basalt";
      var next = cur === "basalt" ? "parchment" : "basalt";
      document.documentElement.setAttribute("data-theme", next);
      try {
        localStorage.setItem("milwhy_site_theme", next);
      } catch (e) {}
      updateThemeLabel();
    });
  }

  var menuBtn = document.getElementById("menu-toggle");
  var nav = document.getElementById("site-nav");
  if (menuBtn && nav) {
    menuBtn.addEventListener("click", function () {
      nav.classList.toggle("open");
      menuBtn.textContent = nav.classList.contains("open") ? "ЗАКРЫТЬ" : "МЕНЮ";
    });
    nav.querySelectorAll("a").forEach(function (a) {
      a.addEventListener("click", function () {
        nav.classList.remove("open");
        menuBtn.textContent = "МЕНЮ";
      });
    });
  }

  var railFill = document.getElementById("scroll-rail-fill");
  function updateRail() {
    if (!railFill) return;
    var max = document.documentElement.scrollHeight - window.innerHeight;
    var pct = max > 0 ? Math.min(100, Math.max(0, (window.scrollY / max) * 100)) : 0;
    railFill.style.width = pct.toFixed(1) + "%";
  }
  window.addEventListener("scroll", updateRail, { passive: true });
  updateRail();

  (function setupAutoDownload() {
    var base = "https://github.com/m1lwh/milwhy-launcher/releases/latest/download/";
    var ua = (navigator.userAgent || "").toLowerCase();
    var plat = (navigator.platform || "").toLowerCase();
    var target = {
      url: "https://github.com/m1lwh/milwhy-launcher/releases/latest",
      label: "Скачать 0.1.5",
      meta: "GitHub Releases · v0.1.5"
    };

    if (ua.indexOf("win") !== -1 || plat.indexOf("win") !== -1) {
      target = {
        url: base + "MilwhyLauncher-Setup-x64.exe",
        label: "Скачать для Windows (.exe)",
        meta: "Windows x64 · Установщик .exe"
      };
    } else if (ua.indexOf("mac") !== -1 || plat.indexOf("mac") !== -1) {
      target = {
        url: base + "MilwhyLauncher-macOS-universal.dmg",
        label: "Скачать для macOS (.dmg)",
        meta: "macOS · Образ .dmg"
      };
    } else if (
      ua.indexOf("ubuntu") !== -1 ||
      ua.indexOf("debian") !== -1 ||
      ua.indexOf("linux mint") !== -1 ||
      ua.indexOf("pop!_os") !== -1 ||
      ua.indexOf("elementary") !== -1 ||
      ua.indexOf("kali") !== -1
    ) {
      target = {
        url: base + "milwhy-launcher_amd64.deb",
        label: "Скачать для Debian (.deb)",
        meta: "Debian / Ubuntu x86_64 · .deb"
      };
    } else if (ua.indexOf("linux") !== -1 || ua.indexOf("x11") !== -1) {
      target = {
        url: base + "milwhy-launcher-linux-x86_64.tar.gz",
        label: "Скачать для Linux (.tar.gz)",
        meta: "Linux x86_64 · .tar.gz + install.sh"
      };
    }

    document.querySelectorAll("[data-auto-download]").forEach(function (el) {
      el.setAttribute("href", target.url);
      if (el.id === "auto-download-btn") {
        el.textContent = target.label;
      }
    });
    var metaEl = document.getElementById("auto-download-meta");
    if (metaEl) {
      metaEl.textContent = target.meta;
    }
  })();

  var shots = [
    {
      id: "home",
      tab: "Главная",
      file: "assets/shots/home.png?v=015",
      tag: "ЭКРАН 01 / 08",
      title: "Главный экран и сборки",
      desc: "Активная сборка с быстрым переходом к настройкам, общее время в игре по всем профилям, счётчики сборок и ОЗУ, папки сборок, компактный сайдбар, бейдж PLUS и быстрый запуск."
    },
    {
      id: "builds",
      tab: "Сборки",
      file: "assets/shots/builds.png?v=015",
      tag: "ЭКРАН 02 / 08",
      title: "Изолированные сборки",
      desc: "Каждая сборка хранит свои моды, логи, скриншоты и параметры Java. Импорт .mrpack и из других лаунчеров, экспорт, обмен с друзьями, история и откат, мониторинг и публикация в витрину."
    },
    {
      id: "install",
      tab: "Установить",
      file: "assets/shots/install.png?v=015",
      tag: "ЭКРАН 03 / 08",
      title: "Все версии и загрузчики",
      desc: "Отдельные вкладки Vanilla, Fabric, Forge, NeoForge, Quilt и OptiFine с фильтрами релизов, снапшотов, Beta и Alpha. Показываются совместимые пары без лишних ошибок."
    },
    {
      id: "friends",
      tab: "Друзья",
      file: "assets/shots/friends.png?v=015",
      tag: "ЭКРАН 04 / 08",
      title: "Друзья, e4mc-кооп и комнаты",
      desc: "Список друзей с бейджами PLUS и кнопкой ЛС, кооп-серверы в 1 клик через e4mc, комнаты для игры с голосованием за сервер и готовностью, избранные серверы и системные уведомления."
    },
    {
      id: "feed",
      tab: "Лента",
      file: "assets/shots/feed.png?v=015",
      tag: "ЭКРАН 05 / 08",
      title: "Лента: витрина, ЛС и темы",
      desc: "Публичная витрина сборок с лайками и установкой в 1 клик, лента активности друзей, профили и достижения, личные сообщения с офлайн-доставкой и темы сообщества."
    },
    {
      id: "accounts",
      tab: "Аккаунты",
      file: "assets/shots/accounts.png?v=015",
      tag: "ЭКРАН 06 / 08",
      title: "Аккаунты и профили",
      desc: "Оффлайн-профили, Ely.by (OAuth2 PKCE S256), Microsoft и аккаунты Milwhy Launcher с аватарками, бейджами PLUS, скинами, анимированными плащами и 3D-предпросмотром."
    },
    {
      id: "themes",
      tab: "Настройки",
      file: "assets/shots/themes.png?v=015",
      tag: "ЭКРАН 07 / 08",
      title: "Темы, стартовая вкладка и трей",
      desc: "OLED Чёрная по умолчанию, 5 готовых тем и редактор своей палитры, сезонный маскот, выбор стартовой вкладки, скрытие ненужных разделов и иконка в системном трее."
    },
    {
      id: "ai_chat",
      tab: "Чат с ИИ",
      file: "assets/shots/ai_chat.png?v=015",
      tag: "ЭКРАН 08 / 08",
      title: "Встроенный чат с Milwhy AI",
      desc: "Помощник Milwhy AI прямо в лаунчере для подписчиков PLUS: разбор крашей, подбор модов и оптимизация FPS с умными действиями."
    }
  ];

  var gTabs = document.getElementById("gallery-tabs");
  var gImg = document.getElementById("gallery-main-img");
  var gTag = document.getElementById("gallery-tag");
  var gTitle = document.getElementById("gallery-title");
  var gDesc = document.getElementById("gallery-desc");
  var gThumbs = document.getElementById("gallery-thumbs");
  var activeShotIdx = 0;

  function renderGallery(idx) {
    activeShotIdx = idx;
    var s = shots[idx] || shots[0];
    if (gImg) {
      gImg.src = s.file;
      gImg.alt = s.title;
    }
    if (gTag) gTag.textContent = s.tag;
    if (gTitle) gTitle.textContent = s.title;
    if (gDesc) gDesc.textContent = s.desc;
    if (gTabs) {
      gTabs.querySelectorAll("[data-shot-idx]").forEach(function (b) {
        b.classList.toggle("active", Number(b.getAttribute("data-shot-idx")) === idx);
      });
    }
    if (gThumbs) {
      gThumbs.querySelectorAll("[data-shot-idx]").forEach(function (b) {
        b.classList.toggle("active", Number(b.getAttribute("data-shot-idx")) === idx);
      });
    }
  }

  if (gTabs && gThumbs) {
    gTabs.innerHTML = shots
      .map(function (s, i) {
        return (
          '<button type="button" class="gallery-tab' +
          (i === 0 ? " active" : "") +
          '" data-shot-idx="' +
          i +
          '">' +
          s.tab +
          "</button>"
        );
      })
      .join("");
    gThumbs.innerHTML = shots
      .map(function (s, i) {
        return (
          '<button type="button" class="gallery-thumb' +
          (i === 0 ? " active" : "") +
          '" data-shot-idx="' +
          i +
          '"><img src="' +
          s.file +
          '" alt="' +
          s.title +
          '"><span>' +
          s.tab +
          "</span></button>"
        );
      })
      .join("");

    document.querySelectorAll("[data-shot-idx]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        renderGallery(Number(btn.getAttribute("data-shot-idx")));
      });
    });
    renderGallery(0);
  }

  var lb = document.getElementById("lightbox");
  var lbImg = document.getElementById("lightbox-img");
  var lbTitle = document.getElementById("lightbox-title");
  var lbClose = document.getElementById("lightbox-close");

  function openLightbox(src, title) {
    if (!lb || !lbImg) return;
    lbImg.src = src;
    lbImg.alt = title || "";
    if (lbTitle) lbTitle.textContent = title || "Скриншот Milwhy Launcher";
    lb.classList.add("open");
  }

  function closeLightbox() {
    if (lb) lb.classList.remove("open");
  }

  document.querySelectorAll("[data-lightbox-src]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      openLightbox(btn.getAttribute("data-lightbox-src"), btn.getAttribute("data-lightbox-title"));
    });
  });

  var gZoomBtn = document.getElementById("gallery-zoom-btn");
  if (gZoomBtn) {
    gZoomBtn.addEventListener("click", function () {
      var s = shots[activeShotIdx] || shots[0];
      openLightbox(s.file, s.title);
    });
  }

  var gMainBtn = document.getElementById("gallery-main-btn");
  if (gMainBtn) {
    gMainBtn.addEventListener("click", function () {
      var s = shots[activeShotIdx] || shots[0];
      openLightbox(s.file, s.title);
    });
  }

  if (lbClose) lbClose.addEventListener("click", closeLightbox);
  if (lb) {
    lb.addEventListener("click", function (e) {
      if (e.target === lb) closeLightbox();
    });
  }

  var archContainer = document.getElementById("arch-index");
  if (archContainer && D) {
    archContainer.innerHTML = D.architecture
      .map(function (item, idx) {
        return (
          '<div class="index-item' +
          (idx === 0 ? " open" : "") +
          '">' +
          '<button type="button" class="index-trigger" aria-expanded="' +
          (idx === 0 ? "true" : "false") +
          '">' +
          '<span class="index-num">' +
          item.num +
          "</span>" +
          '<span class="index-name">' +
          item.name +
          "</span>" +
          '<span class="index-file">' +
          item.file +
          "</span>" +
          '<span class="index-toggle">' +
          (idx === 0 ? "Свернуть" : "Открыть") +
          "</span>" +
          "</button>" +
          '<div class="index-panel">' +
          "<p>" +
          item.desc +
          "</p>" +
          '<div class="index-specs">' +
          item.specs
            .map(function (sp) {
              return "<div>" + sp + "</div>";
            })
            .join("") +
          "</div>" +
          "</div>" +
          "</div>"
        );
      })
      .join("");

    archContainer.querySelectorAll(".index-trigger").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var item = btn.closest(".index-item");
        var willOpen = !item.classList.contains("open");
        item.classList.toggle("open", willOpen);
        btn.setAttribute("aria-expanded", willOpen ? "true" : "false");
        btn.querySelector(".index-toggle").textContent = willOpen ? "Свернуть" : "Открыть";
      });
    });
  }

  var logContainer = document.getElementById("changelog-grid");
  if (logContainer && D) {
    logContainer.innerHTML = D.changelog
      .map(function (row) {
        return (
          '<div class="changelog-row">' +
          '<div class="mono" style="font-weight:600;">' +
          row.ver +
          "</div>" +
          '<div class="mono" style="color:var(--ink-muted);font-size:0.84rem;">' +
          row.date +
          "</div>" +
          '<div style="color:var(--ink);font-size:0.94rem;">' +
          row.text +
          "</div>" +
          "</div>"
        );
      })
      .join("");
  }

  var advMc = document.getElementById("adv-mc");
  var advLoader = document.getElementById("adv-loader");
  var advRam = document.getElementById("adv-ram");
  var advRamVal = document.getElementById("adv-ram-val");
  var advJava = document.getElementById("adv-java");
  var advGpu = document.getElementById("adv-gpu");
  var advGm = document.getElementById("adv-gm");
  var advOut = document.getElementById("adv-output");
  var advApply = document.getElementById("adv-apply-btn");

  function renderAdvisor() {
    if (!advOut || !D) return;
    if (advRamVal && advRam) advRamVal.textContent = advRam.value + " MB";
    var res = D.evaluateSetup({
      mc: advMc.value,
      loader: advLoader.value,
      ram: advRam.value,
      java: advJava.value,
      gpu: advGpu.value,
      gamemode: advGm.checked
    });

    var cls = res.level === "ok" ? "" : res.level === "warn" ? " warn" : " bad";
    advOut.innerHTML =
      '<div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:12px;">' +
      '<span class="status-stamp' +
      cls +
      '">' +
      res.statusLabel +
      "</span>" +
      '<span class="mono" style="font-size:0.82rem;color:var(--ink-muted);">Прогноз: <strong style="color:var(--ink);">' +
      res.fpsEstimate +
      "</strong></span>" +
      "</div>" +
      '<div class="adv-kv">' +
      '<div class="adv-kv-row"><span>Рекомендуемая Java</span><strong class="mono">' +
      res.recJava +
      "</strong></div>" +
      '<div class="adv-kv-row"><span>Рекомендуемое ОЗУ</span><strong class="mono">' +
      res.recRam +
      "</strong></div>" +
      '<div class="adv-kv-row"><span>Рекомендуемый загрузчик</span><strong class="mono">' +
      res.recLoader +
      "</strong></div>" +
      '<div class="adv-kv-row"><span>Флаги GC</span><strong class="mono" style="font-size:0.78rem;">' +
      res.gcFlag +
      "</strong></div>" +
      "</div>" +
      '<ul class="adv-reasons">' +
      res.reasons
        .map(function (r) {
          return "<li>" + r + "</li>";
        })
        .join("") +
      "</ul>";
  }

  if (advMc && advLoader && advRam && advJava && advGpu && advGm) {
    [advMc, advLoader, advRam, advJava, advGpu, advGm].forEach(function (el) {
      el.addEventListener("input", renderAdvisor);
      el.addEventListener("change", renderAdvisor);
    });
    renderAdvisor();
  }

  if (advApply && advMc && advLoader && advRam && advJava && advGpu && advGm) {
    advApply.addEventListener("click", function () {
      var res = D.evaluateSetup({
        mc: advMc.value,
        loader: advLoader.value,
        ram: advRam.value,
        java: advJava.value,
        gpu: advGpu.value,
        gamemode: advGm.checked
      });
      advJava.value = "auto";
      advRam.value = parseInt(res.recRam, 10) || 4096;
      if (advGpu.value !== "modern") advLoader.value = "Fabric + Sodium";
      advGm.checked = true;
      renderAdvisor();
    });
  }

  (function setupDonations() {
    var list = document.getElementById("donations-list");
    if (!list || window.MILWHY_REDIRECTING) return;
    var base = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "";

    function addLine(cls, text) {
      var row = document.createElement("div");
      row.className = cls;
      row.textContent = text;
      list.appendChild(row);
    }

    function showEmpty(text) {
      list.textContent = "";
      addLine("support-empty", text);
    }

    function formatAmount(amount, currency) {
      var value = Number(amount);
      if (!isFinite(value)) value = 0;
      var text;
      try {
        text = new Intl.NumberFormat("ru-RU", { maximumFractionDigits: 2 }).format(value);
      } catch (e) {
        text = String(value);
      }
      return text + " " + (currency || "RUB");
    }

    function formatDate(value) {
      var raw = String(value || "").trim();
      var m = raw.match(/^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})/);
      return m ? m[3] + "." + m[2] + " " + m[4] + ":" + m[5] : raw;
    }

    function renderItems(items) {
      list.textContent = "";
      var shown = 0;
      items.forEach(function (item) {
        if (!item || shown >= 3) return;
        var row = document.createElement("div");
        row.className = "donation-row";

        var name = document.createElement("div");
        name.className = "donation-name";
        name.textContent = String(item.username || "Аноним");

        var amount = document.createElement("div");
        amount.className = "donation-amount";
        amount.textContent = formatAmount(item.amount, item.currency);

        var message = document.createElement("div");
        message.className = "donation-message";
        message.textContent = String(item.message || "Без сообщения");

        var date = document.createElement("div");
        date.className = "donation-date";
        date.textContent = formatDate(item.created_at);

        row.appendChild(name);
        row.appendChild(amount);
        row.appendChild(message);
        row.appendChild(date);
        list.appendChild(row);
        shown += 1;
      });
      if (!shown) showEmpty("Пока нет донатов. Поддержите проект первым.");
    }

    fetch(base + "/donations/recent", { headers: { Accept: "application/json" }, cache: "no-store" })
      .then(function (res) {
        if (!res.ok) throw new Error("donations request failed");
        return res.json();
      })
      .then(function (data) {
        if (data && data.error) {
          showEmpty("Донаты временно недоступны.");
          return;
        }
        var items = data && Array.isArray(data.items) ? data.items : [];
        renderItems(items);
      })
      .catch(function () {
        showEmpty("Донаты временно недоступны.");
      });
  })();

  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape") {
      closeLightbox();
      return;
    }
    if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "SELECT" || e.target.tagName === "TEXTAREA")) {
      return;
    }
    if (e.key === "t" || e.key === "T") {
      if (themeToggle) themeToggle.click();
    }
  });
})();
