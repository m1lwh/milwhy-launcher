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

  var dlTabs = document.querySelectorAll(".dl-tab[data-dl-tab]");
  var dlPanels = document.querySelectorAll("[data-dl-panel]");
  dlTabs.forEach(function (tab) {
    tab.addEventListener("click", function () {
      var id = tab.getAttribute("data-dl-tab");
      dlTabs.forEach(function (t) {
        t.classList.toggle("active", t === tab);
      });
      dlPanels.forEach(function (p) {
        p.style.display = p.getAttribute("data-dl-panel") === id ? "grid" : "none";
      });
    });
  });

  document.querySelectorAll("[data-copy-target]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var target = document.getElementById(btn.getAttribute("data-copy-target"));
      if (!target) return;
      var text = target.textContent.trim();
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () {
          var prev = btn.textContent;
          btn.textContent = "Скопировано";
          setTimeout(function () {
            btn.textContent = prev;
          }, 1500);
        });
      }
    });
  });

  document.addEventListener("keydown", function (e) {
    if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "SELECT" || e.target.tagName === "TEXTAREA")) {
      return;
    }
    if (e.key === "t" || e.key === "T") {
      if (themeToggle) themeToggle.click();
    }
  });
})();
