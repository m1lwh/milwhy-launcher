(function () {
  var ARTICLES = [
    {
      cat: "Установка",
      title: "Как установить Milwhy Launcher на Windows, Linux и macOS",
      steps: [
        "Скачайте свежий релиз со страницы index.html#download или GitHub Releases.",
        "Windows: запустите .exe (если появится SmartScreen, нажмите «Подробнее» и «Выполнить в любом случае»).",
        "Linux: выдайте права на запуск (chmod +x milwhy-launcher) и запустите бинарник, либо установите .deb / AppImage.",
        "macOS: перенесите приложение в «Программы» и при первом запуске разрешите открытие в настройках безопасности."
      ]
    },
    {
      cat: "Java",
      title: "Какую версию Java выбрать для Minecraft",
      steps: [
        "Minecraft 1.16.5 и ниже: используйте Java 8.",
        "Minecraft 1.17 - 1.20.4: используйте Java 17.",
        "Minecraft 1.20.5 и выше (включая 1.21+): используйте Java 21.",
        "В настройках Milwhy Launcher можно оставить «Авто» или скачать нужную Eclipse Temurin JDK в один клик."
      ]
    },
    {
      cat: "Java",
      title: "Сколько оперативной памяти (ОЗУ) выделить",
      steps: [
        "Для Vanilla и лёгкого Fabric (Sodium/Lithium): 2048 - 3072 MB.",
        "Для средних сборок (30-100 модов): 4096 MB.",
        "Для тяжёлых сборок (100+ модов и шейдеры): 6144 - 8192 MB, но не больше половины общей ОЗУ ПК."
      ]
    },
    {
      cat: "Краши",
      title: "Игра вылетает с ошибкой UnsupportedClassVersionError",
      steps: [
        "Эта ошибка означает, что выбранная Java слишком старая для версии Minecraft или одного из модов.",
        "Откройте «Настройки» → «Java» в лаунчере и выберите Java 21 (или 17 для 1.18-1.20.4).",
        "Проверьте свой лог на странице crash.html, чтобы убедиться, какой именно мод требует новую Java."
      ]
    },
    {
      cat: "Краши",
      title: "OutOfMemoryError / Java heap space",
      steps: [
        "Игре не хватило выделенной памяти. Увеличьте -Xmx в настройках лаунчера на 1-2 GB.",
        "Выключите слишком тяжёлые ресурспаки (512x/1024x) и закройте лишние вкладки браузера.",
        "При использовании старых версий Minecraft включите пресет JVM «G1GC» или «Aikar»."
      ]
    },
    {
      cat: "Моды",
      title: "Incompatible mods found / не хватает Fabric API",
      steps: [
        "Загрузите краш-лог на страницу crash.html - анализатор выделит недостающие зависимости.",
        "Для большинства Fabric-модов нужен Fabric API, скачанный под вашу точную версию Minecraft.",
        "Не смешивайте моды от Forge, NeoForge и Fabric в одной сборке."
      ]
    },
    {
      cat: "Моды",
      title: "Почему сборку не пускает в публичную витрину",
      steps: [
        "В публичную витрину можно выкладывать только моды, которые присутствуют на Modrinth или CurseForge.",
        "Если в списке есть самодельный или удалённый jar-файл, лаунчер покажет его имя - удалите его и повторите публикацию."
      ]
    },
    {
      cat: "Сборки",
      title: "Как создать сборку в браузере и установить её в лаунчере",
      steps: [
        "Откройте страницу «Конструктор» (builder.html) на сайте.",
        "Выберите версию Minecraft, загрузчик, добавьте моды, шейдеры и ресурспаки из Modrinth.",
        "Нажмите «Создать ссылку и код», скопируйте короткий код.",
        "В Milwhy Launcher откройте раздел «Сборки» → «Поделиться» → «Установить по коду»."
      ]
    },
    {
      cat: "Сборки",
      title: "Как играть с друзьями без Hamachi (кооп e4mc)",
      steps: [
        "Откройте вкладку «Друзья» в лаунчере и нажмите «Установить e4mc» для вашей сборки.",
        "Создайте кооп-комнату и отправьте другу короткий код.",
        "Запустите мир и нажмите «Открыть для сети» (Open to LAN) - адрес *.e4mc.link подхватится автоматически."
      ]
    },
    {
      cat: "Аккаунт",
      title: "Как защитить аккаунт: 2FA, коды восстановления и сессии",
      steps: [
        "Зайдите в «Аккаунт» → вкладка «Безопасность».",
        "Нажмите «Настроить 2FA», добавьте секретный ключ в Google Authenticator / Aegis / Authy и подтвердите 6-значным кодом.",
        "Сохраните 8 одноразовых кодов восстановления в надёжном месте.",
        "При подозрении на взлом нажмите «Выйти со всех устройств» и смените пароль."
      ]
    },
    {
      cat: "PLUS и Discord",
      title: "Как получить роль PLUS в Discord после покупки",
      steps: [
        "Зайдите на страницу plus.html и войдите в свой аккаунт Milwhy.",
        "До оплаты привяжите аккаунт к Milwhy Bot (через OAuth2 или командой /link КОД на нашем Discord-сервере).",
        "Оплатите выбранный тариф через DonationAlerts, указав точный ник аккаунта Milwhy в поле ника и в комментарии.",
        "Нажмите «Я оплатил - проверить платёж» - подписка и роль PLUS (1588845375677268048) активируются автоматически."
      ]
    },
    {
      cat: "PLUS и Discord",
      title: "Какие лимиты дают тарифы Milwhy PLUS",
      steps: [
        "Free: 1 сборка в витрине, 1 кооп-сервер e4mc, 1 тема сообщества.",
        "PLUS 1 месяц (119 ₽ / $2.37): 100 сообщений Milwhy AI/нед., 3 сборки, 2 e4mc-сервера, 5 тем, роль PLUS.",
        "PLUS 1 год (999 ₽ / $12): 500 сообщений Milwhy AI/нед., 10 сборок, 5 e4mc-серверов, 15 тем, роль PLUS.",
        "PLUS Навсегда (5000 ₽ / $60): безлимитный Milwhy AI, безлимит сборок, 15 e4mc-серверов, 50 тем, роль PLUS навсегда."
      ]
    }
  ];

  var cats = ["Все"].concat(ARTICLES.map(function (a) { return a.cat; }).filter(function (v, i, a) { return a.indexOf(v) === i; }));
  var activeCat = "Все";
  var searchEl = document.getElementById("docs-search");
  var catsEl = document.getElementById("docs-cats");
  var listEl = document.getElementById("docs-list");
  var emptyEl = document.getElementById("docs-empty");

  function renderCats() {
    catsEl.innerHTML = "";
    cats.forEach(function (c) {
      var b = document.createElement("button");
      b.type = "button";
      b.className = "btn btn-sm " + (c === activeCat ? "btn-primary" : "");
      b.textContent = c;
      b.addEventListener("click", function () {
        activeCat = c;
        renderCats();
        renderList();
      });
      catsEl.appendChild(b);
    });
  }

  function renderList() {
    var q = (searchEl.value || "").trim().toLowerCase();
    var filtered = ARTICLES.filter(function (a) {
      if (activeCat !== "Все" && a.cat !== activeCat) return false;
      if (!q) return true;
      var hay = (a.title + " " + a.cat + " " + a.steps.join(" ")).toLowerCase();
      return hay.indexOf(q) >= 0;
    });
    listEl.innerHTML = "";
    emptyEl.style.display = filtered.length ? "none" : "block";
    filtered.forEach(function (a) {
      var det = document.createElement("details");
      det.className = "split-pane";
      det.open = Boolean(q);
      var sum = document.createElement("summary");
      sum.style.cssText = "cursor:pointer;display:flex;align-items:center;gap:10px;flex-wrap:wrap;list-style:none;";
      var tag = document.createElement("span");
      tag.className = "dm-tag dm-tag-van";
      tag.textContent = a.cat;
      var title = document.createElement("strong");
      title.textContent = a.title;
      title.style.fontSize = "1rem";
      sum.appendChild(tag);
      sum.appendChild(title);
      det.appendChild(sum);

      var ol = document.createElement("ol");
      ol.style.cssText = "margin:12px 0 0;padding-left:20px;display:grid;gap:6px;color:var(--ink-muted);line-height:1.55;";
      a.steps.forEach(function (st) {
        var li = document.createElement("li");
        li.textContent = st;
        ol.appendChild(li);
      });
      det.appendChild(ol);
      listEl.appendChild(det);
    });
  }

  searchEl.addEventListener("input", renderList);
  renderCats();
  renderList();
})();
