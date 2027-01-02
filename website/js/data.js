window.MILWHY_DATA = {
  themes: [
    { id: "oled", label: "OLED Чёрная", swatch: "#000000" },
    { id: "emerald", label: "Изумрудная", swatch: "#229B62" },
    { id: "violet", label: "Фиолетовая", swatch: "#8A6BC4" },
    { id: "spring", label: "Весенняя", swatch: "#C78930" },
    { id: "blue", label: "Голубая", swatch: "#2E86B8" },
    { id: "white", label: "Белая", swatch: "#EAE4D6" }
  ],

  initialAccounts: [
    {
      id: "ely-1",
      name: "DemoFox",
      type: "ely",
      typeLabel: "Ely.by (PKCE S256)",
      elySkin: true
    },
    {
      id: "mil-1",
      name: "CraftMaster",
      type: "milwhy",
      typeLabel: "Milwhy Launcher",
      elySkin: true
    },
    {
      id: "off-1",
      name: "Builder_RU",
      type: "offline",
      typeLabel: "Пиратский",
      elySkin: true
    }
  ],

  initialBuilds: [
    {
      id: "b-fab-1214",
      name: "Fabric 1.21.4",
      mc: "1.21.4",
      loader: "Fabric",
      badge: "FAB",
      ram: 4096,
      playtimeSecs: 51720,
      date: "2026-12-20",
      mods: [
        { name: "sodium-fabric-0.6.5.jar", size: "1.2 MB" },
        { name: "lithium-fabric-0.14.3.jar", size: "0.7 MB" },
        { name: "iris-fabric-1.8.1.jar", size: "2.4 MB" }
      ]
    },
    {
      id: "b-van-12111",
      name: "Vanilla 1.21.11",
      mc: "1.21.11",
      loader: "Vanilla",
      badge: "VAN",
      ram: 2048,
      playtimeSecs: 14640,
      date: "2026-12-18",
      mods: []
    },
    {
      id: "b-neo-1211",
      name: "NeoForge 1.21.1",
      mc: "1.21.1",
      loader: "NeoForge",
      badge: "NEO",
      ram: 6144,
      playtimeSecs: 30900,
      date: "2026-12-12",
      mods: [
        { name: "ferritecore-7.0.2-neoforge.jar", size: "0.1 MB" },
        { name: "create-neoforge-6.0.jar", size: "14.8 MB" }
      ]
    },
    {
      id: "b-frg-1122",
      name: "Forge 1.12.2",
      mc: "1.12.2",
      loader: "Forge",
      badge: "FRG",
      ram: 4096,
      playtimeSecs: 78180,
      date: "2026-11-30",
      mods: [
        { name: "jei_1.12.2-4.16.1.jar", size: "0.6 MB" }
      ]
    }
  ],

  loaderCatalog: {
    Vanilla: [
      { mc: "1.21.11", ver: "release", tag: "LATEST" },
      { mc: "1.21.4", ver: "release", tag: "STABLE" },
      { mc: "1.21.1", ver: "release", tag: "STABLE" },
      { mc: "1.20.4", ver: "release", tag: "STABLE" },
      { mc: "1.20.1", ver: "release", tag: "STABLE" },
      { mc: "1.19.4", ver: "release", tag: "STABLE" },
      { mc: "1.16.5", ver: "release", tag: "STABLE" },
      { mc: "1.12.2", ver: "release", tag: "CLASSIC" },
      { mc: "1.8.9", ver: "release", tag: "PVP" },
      { mc: "b1.7.3", ver: "old_beta", tag: "BETA" }
    ],
    Fabric: [
      { mc: "1.21.11", ver: "0.16.14", tag: "STABLE" },
      { mc: "1.21.4", ver: "0.16.10", tag: "STABLE" },
      { mc: "1.21.1", ver: "0.16.9", tag: "STABLE" },
      { mc: "1.20.4", ver: "0.15.11", tag: "STABLE" },
      { mc: "1.20.1", ver: "0.15.11", tag: "STABLE" },
      { mc: "1.16.5", ver: "0.15.11", tag: "STABLE" },
      { mc: "1.14.4", ver: "0.15.11", tag: "MIN MC" }
    ],
    Forge: [
      { mc: "1.21.4", ver: "54.1.0", tag: "LATEST" },
      { mc: "1.21.1", ver: "52.0.40", tag: "REC" },
      { mc: "1.20.1", ver: "47.3.0", tag: "REC" },
      { mc: "1.19.2", ver: "43.4.0", tag: "REC" },
      { mc: "1.16.5", ver: "36.2.42", tag: "REC" },
      { mc: "1.12.2", ver: "14.23.5.2859", tag: "REC" },
      { mc: "1.7.10", ver: "10.13.4.1614", tag: "REC" }
    ],
    NeoForge: [
      { mc: "1.21.4", ver: "21.4.110-beta", tag: "BETA" },
      { mc: "1.21.1", ver: "21.1.148", tag: "STABLE" },
      { mc: "1.20.6", ver: "20.6.119", tag: "STABLE" },
      { mc: "1.20.4", ver: "20.4.237", tag: "STABLE" },
      { mc: "1.20.1", ver: "47.1.106", tag: "STABLE" }
    ],
    Quilt: [
      { mc: "1.21.4", ver: "0.28.1", tag: "STABLE" },
      { mc: "1.21.1", ver: "0.27.1", tag: "STABLE" },
      { mc: "1.20.4", ver: "0.26.4", tag: "STABLE" },
      { mc: "1.20.1", ver: "0.26.4", tag: "STABLE" },
      { mc: "1.19.4", ver: "0.25.0", tag: "STABLE" }
    ],
    OptiFine: [
      { mc: "1.21.4", ver: "HD_U J3", tag: "HD_U" },
      { mc: "1.21.1", ver: "HD_U J1", tag: "HD_U" },
      { mc: "1.20.4", ver: "HD_U I7", tag: "HD_U" },
      { mc: "1.20.1", ver: "HD_U I6", tag: "HD_U" },
      { mc: "1.16.5", ver: "HD_U G8", tag: "HD_U" },
      { mc: "1.12.2", ver: "HD_U G5", tag: "HD_U" },
      { mc: "1.8.9", ver: "HD_U M5", tag: "HD_U" }
    ]
  },

  fallbackMods: [
    {
      project_id: "AANobbMI",
      title: "Sodium",
      author: "jellysquid3",
      downloads: 48200000,
      description: "Современный движок рендера для Fabric и NeoForge с кратным приростом FPS."
    },
    {
      project_id: "gvQqBUqZ",
      title: "Lithium",
      author: "jellysquid3",
      downloads: 29400000,
      description: "Оптимизация физики, логики мобов и чанков без изменения ванильной механики."
    },
    {
      project_id: "YL57xq9U",
      title: "Iris Shaders",
      author: "coderbot",
      downloads: 34100000,
      description: "Поддержка шейдерпаков, совместимая с Sodium и современными версиями MC."
    },
    {
      project_id: "uXXizFIs",
      title: "FerriteCore",
      author: "malte0811",
      downloads: 26800000,
      description: "Снижение потребления оперативной памяти за счёт оптимизации моделей блоков."
    },
    {
      project_id: "mOgUt4GM",
      title: "Mod Menu",
      author: "Prospector",
      downloads: 31500000,
      description: "Аккуратный список установленных модов и быстрый переход к их настройкам."
    },
    {
      project_id: "NNAgCjsB",
      title: "EntityCulling",
      author: "tr7zw",
      downloads: 21300000,
      description: "Отсечение невидимых сущностей и блок-сущностей через асинхронную трассировку."
    },
    {
      project_id: "5ZwdcRci",
      title: "ImmediatelyFast",
      author: "RK_01",
      downloads: 18700000,
      description: "Ускорение отрисовки интерфейса, текста, частиц и табличек в Minecraft."
    }
  ],

  screenshots: [
    {
      id: "shot-1",
      file: "2026-12-20_18.42.11.png",
      label: "База на рассвете, чанк 14",
      sky: "#9CB4B8",
      horizon: "#C8C2AE",
      hillA: "#426348",
      hillB: "#2D4734",
      blockA: "#5A8050",
      blockB: "#7C644C",
      sun: "#E7CFA0"
    },
    {
      id: "shot-2",
      file: "2026-12-21_21.15.03.png",
      label: "Шахта и изумрудная жила",
      sky: "#1B201D",
      horizon: "#29302C",
      hillA: "#373D39",
      hillB: "#262B28",
      blockA: "#525B56",
      blockB: "#1F915A",
      sun: "#C9853E"
    },
    {
      id: "shot-3",
      file: "2026-12-22_14.08.47.png",
      label: "Терраса с водой и берёзами",
      sky: "#8CA6AA",
      horizon: "#BFC1B4",
      hillA: "#3D6143",
      hillB: "#2F5B78",
      blockA: "#4E7A4E",
      blockB: "#D6CFBC",
      sun: "#EAE4D6"
    },
    {
      id: "shot-4",
      file: "2026-12-24_23.01.55.png",
      label: "Сумерки у заставы",
      sky: "#181E1C",
      horizon: "#4A3A2E",
      hillA: "#253329",
      hillB: "#18211C",
      blockA: "#384A3B",
      blockB: "#BF7135",
      sun: "#D9914A"
    }
  ],

  architecture: [
    {
      num: "01",
      name: "Авторизация Ely.by и Milwhy",
      file: "src/core/ely.rs · src/core/milwhy_api.rs",
      desc: "Вход в Ely.by выполняется через браузер по протоколу OAuth2 с PKCE S256 и локальным callback http://127.0.0.1:24815/callback. Аккаунты Milwhy Launcher входят по логину и паролю через API проекта, пароль хешируется Argon2id. Офлайн-профили поддерживают загрузку собственной аватарки. Вход через Microsoft временно недоступен.",
      specs: [
        "Протокол Ely.by: OAuth2 + PKCE S256",
        "Скины: authlib-injector + skinsystem.ely.by",
        "Milwhy: JWT + ротация refresh-токенов",
        "Microsoft: временно недоступен",
        "Хранилище: ~/.config/milwhy-launcher/accounts.json"
      ]
    },
    {
      num: "02",
      name: "Загрузчики и фильтрация версий",
      file: "src/core/loaders.rs · src/core/mojang.rs",
      desc: "Поддержка шести веток: Vanilla, Fabric, Forge, NeoForge, Quilt и OptiFine. Каталог совместимости учитывает ограничения каждого загрузчика: например, Fabric доступен с Minecraft 1.14, поэтому невалидные пары отсекаются до запроса и не приводят к HTTP 400. Старые версии включая Alpha и Beta сохраняются в списке без обрезки.",
      specs: [
        "Mojang: официальный version_manifest_v2.json",
        "Fabric и Quilt: Meta JSON профиль",
        "Forge и NeoForge: --installClient <game_dir>",
        "OptiFine: зеркало BMCLAPI + запуск installer.jar"
      ]
    },
    {
      num: "03",
      name: "Многопоточный загрузчик ассетов",
      file: "src/core/downloader.rs",
      desc: "Параллельная загрузка библиотек, jar-клиента и объектов assets/objects с проверкой SHA-1 и распаковкой нативных библиотек под Linux, macOS и Windows. При ошибке сети файл записывается во временный .part и повторяется до трёх раз.",
      specs: [
        "Пул воркеров: от 1 до 16 потоков",
        "Контроль целостности: SHA-1",
        "Атомарная запись: .part -> rename",
        "Отмена задачи: AtomicBool без блокировок"
      ]
    },
    {
      num: "04",
      name: "Каталог Modrinth и изолированные сборки",
      file: "src/core/modrinth.rs · src/core/mods.rs",
      desc: "Поиск модов, ресурспаков и шейдеров напрямую через Modrinth API v2 с фильтрацией по загрузчику и версии игры. Для ванильных сборок вкладки модов и Modrinth полностью скрыты. Удаление мода выполняется мгновенно, а удаление всей сборки требует подтверждения.",
      specs: [
        "API: https://api.modrinth.com/v2",
        "Просмотры внутри лаунчера: логи, краши, скриншоты",
        "Кэш иконок: 48x48 RGBA в data_dir",
        "Учёт времени: playtime_secs по сборкам и всего"
      ]
    },
    {
      num: "05",
      name: "Управление Java и контроль производительности",
      file: "src/core/java.rs · src/core/perf_check.rs",
      desc: "Автоматический поиск установленных JDK в системе и встроенная загрузка Eclipse Temurin 8, 17, 21 и 25. Перед запуском срабатывает анализатор связки железа, версии Java, выделенного ОЗУ и загрузчика: если настройки снижают FPS, пользователь получает однократное предупреждение с кнопкой применения рекомендуемых параметров.",
      specs: [
        "Temurin: 8 / 17 / 21 / 25 из Adoptium API",
        "Подбор: MC <= 1.16.5 -> Java 8, 1.20.5+ -> Java 21",
        "Linux: автоматическое определение gamemoderun",
        "Выбор рабочей папки при первом запуске"
      ]
    },
    {
      num: "06",
      name: "Рендер интерфейса без браузерного движка",
      file: "src/theme.rs · src/ui/icons.rs · Cargo.toml",
      desc: "Нативный графический конвейер на eframe 0.31 и OpenGL (glow) без Chromium, Electron и WebView. Векторные иконки рисуются примитивами painter, шрифты Noto Sans встроены в бинарник через include_bytes!. В релизном профиле включены opt-level = 3, thin LTO, strip и panic = abort.",
      specs: [
        "Размер бинарника: около 23 MB (x86_64 Linux)",
        "Память VmRSS: около 50 MB в текущем замере",
        "Потоки в простое: 4",
        "Темы: 6, по умолчанию OLED Чёрная"
      ]
    },
    {
      num: "07",
      name: "Аккаунты Milwhy, друзья и GIF-плащи",
      file: "src/core/milwhy_api.rs · src/ui/friends.rs · src/ui/accounts.rs",
      desc: "Профили Milwhy Launcher с аватарками, обложками, скинами и плащами, список друзей с онлайн-статусами, заявками и показом сервера. Анимированные GIF-плащи передаются сервером как набор кадров и воспроизводятся прямо в игре без сброса скина, с PNG-фолбэком. Вход через Microsoft временно недоступен.",
      specs: [
        "Аккаунт: аватарка, обложка, статус и видимость профиля",
        "Друзья: заявки, статусы и сервер в игре",
        "GIF-плащи: кадры milwhyCapeFrames + PNG-фолбэк",
        "Скины и плащи: сервер Milwhy + authlib-injector"
      ]
    },
    {
      num: "08",
      name: "Сезонный маскот и лёгкий снегопад",
      file: "src/mascot · src/snow.rs · src/ui/settings.rs",
      desc: "Лиса и Amogus получают образы четырёх сезонов и анимируются внутри интерфейса. Персонаж перемещается по доступной области, отдыхает и реагирует на действия; головные уборы и одежда остаются на месте при ходьбе. Зимой можно включить лёгкий снегопад в боковой панели, а в компактном режиме снежинок меньше.",
      specs: [
        "Сезон определяется по локальной дате",
        "Встроенные анимации для сезонных образов",
        "Снегопад включается отдельным переключателем",
        "Ручной выбор сезона доступен владельцу в DEV"
      ]
    },
    {
      num: "09",
      name: "Обмен сборками, история и бэкапы",
      file: "src/core/builds.rs · src/core/backups.rs · src/ui/extras.rs",
      desc: "Сборкой можно поделиться с другом из списка друзей или коротким кодом: получатель видит входящую заявку и принимает либо отклоняет её. История хранит снимки сборки с откатом в один клик, а бэкапы перед обновлениями позволяют восстановить конфиги и миры. Экспорт и импорт поддерживают .mrpack, CurseForge и популярные лаунчеры.",
      specs: [
        "Обмен: друг или короткий код, принятие и отклонение",
        "История: снимки сборки и откат",
        "Бэкапы: перед обновлениями, с конфигами и мирами",
        "Импорт: .mrpack, CurseForge, Prism, MultiMC, Modrinth App"
      ]
    },
    {
      num: "10",
      name: "Здоровье модов, анализ крашей и безопасный запуск",
      file: "src/core/mod_health.rs · src/core/servers.rs",
      desc: "Проверка модов находит дубликаты, несовместимости, отсутствующие зависимости и повреждённые файлы, предлагая установить недостающее. При ошибке запуска лаунчер разбирает отчёт краша и предлагает безопасный запуск без подозрительных модов. В разделе «Серверы» хранятся избранные адреса, а друзья видят сервер, на котором вы играете.",
      specs: [
        "Проверка: дубликаты, несовместимости, зависимости, повреждения",
        "Краши: разбор отчёта и безопасный запуск",
        "Серверы: избранные адреса и подключение в один клик",
        "Друзья: статус в игре и приглашения"
      ]
    }
  ],

  changelog: [
    {
      ver: "0.1.5",
      date: "2027-01-02",
      text: "Масштабное обновление экосистемы. В лаунчере: раздел «Лента» (публичная витрина сборок с лайками, подписками, комментариями и проверкой Modrinth/CurseForge, лента активности друзей, профили и достижения, личные сообщения с офлайн-доставкой, темы сообщества с авто-аватаркой по доминирующему цвету), кооп-серверы e4mc в 1 клик, комнаты для игры (приглашения, голосование за сервер, готовность), иконка в системном трее, системные уведомления, стартовая вкладка и скрытие разделов, бейджи PLUS и чат с Milwhy AI. На сайте: онлайн-конструктор сборок, разбор краш-логов с Milwhy AI, база знаний и FAQ, страница статуса сервисов, публичная статистика, кабинет безопасности с 2FA и веб-чаты."
    },
    {
      ver: "0.1.4",
      date: "2027-01-01",
      text: "Крупное обновление. Добавлены обмен сборками с друзьями (отправка, принятие и отклонение, короткие коды установки), история сборок и откат, импорт из других лаунчеров и .mrpack / CurseForge, экспорт сборок. Появились здоровье модов с проверкой зависимостей, анализ краша и безопасный запуск, бэкапы и экспорт миров, облачная синхронизация темы и настроек, оптимизация в один клик и тест производительности. На сайте обновлены скриншоты и информация о релизе."
    },
    {
      ver: "0.1.3",
      date: "2026-12-31",
      text: "Стабильный релиз. Добавлены сезонные анимированные образы лисы и Amogus, исправлено положение головных уборов и одежды при ходьбе, добавлен переключаемый лёгкий снегопад с меньшим числом снежинок в компактном режиме. В лаунчер добавлена кнопка DonationAlerts, на сайте обновлены скриншоты и добавлен виджет последних донатов. Обновлены сборки и упаковка для Windows, Linux, Debian/Ubuntu и macOS."
    },
    {
      ver: "0.1.2",
      date: "2026-12-29",
      text: "Анимированные GIF-плащи со стабильной сменой кадров и PNG-фолбэком, аватарка Milwhy без рамки в карточке аккаунта, обновлённые аватарки и обложки профилей, друзья и статусы, 6 тем и кастомная палитра, папки сборок, модерация профилей и безопасность аккаунта. На сайте обновлены 7 скриншотов всех вкладок. Вход через Microsoft временно недоступен."
    },
    {
      ver: "0.1.0-r5",
      date: "2026-12-26",
      text: "Добавлены аккаунты Milwhy Launcher со вкладкой друзей, скин Steve по умолчанию, админ-панель пользователей и галерея реальных скриншотов на сайте."
    },
    {
      ver: "0.1.0-r4",
      date: "2026-12-26",
      text: "OLED Чёрная установлена темой по умолчанию, добавлены иконки аккаунтов Ely.by / Microsoft / Offline, обновлён учёт общего времени в игре и по каждой сборке, переименованы цветовые темы, удалены неиспользуемые модули и предупреждения компилятора."
    },
    {
      ver: "0.1.0-r3",
      date: "2026-12-25",
      text: "Добавлена встроенная галерея скриншотов, анализатор FPS при запуске, подтверждение удаления сборок, загрузка Java Temurin 8/17/21/25 и вход в Microsoft через браузер."
    },
    {
      ver: "0.1.0-r2",
      date: "2026-12-25",
      text: "Добавлены каталоги Forge, NeoForge, Quilt и OptiFine, фильтрация совместимых версий Minecraft по загрузчику, исправлена доступность старых версий."
    },
    {
      ver: "0.1.0-r1",
      date: "2026-12-25",
      text: "Первая рабочая сборка на Rust: авторизация Ely.by OAuth2 PKCE S256, Modrinth API v2, встроенные просмотрщики логов и крашей, выбор папки игры при первом запуске."
    }
  ],

  evaluateSetup: function (cfg) {
    var mc = cfg.mc;
    var loader = cfg.loader;
    var ram = Number(cfg.ram);
    var java = cfg.java;
    var gpu = cfg.gpu;
    var gamemode = Boolean(cfg.gamemode);

    var recJava = "21";
    if (mc === "1.8.9" || mc === "1.12.2") recJava = "8";
    else if (mc === "1.16.5") recJava = "8";
    else if (mc === "1.20.1") recJava = "17";

    var recRam = 4096;
    if (loader === "Forge" || loader === "NeoForge") recRam = 6144;
    if (mc === "1.8.9" || mc === "1.12.2") recRam = 3072;
    if (loader === "Vanilla") recRam = 3072;
    if (loader === "Fabric + Sodium") recRam = 4096;

    var reasons = [];
    var level = "ok";

    if (java !== "auto" && java !== recJava) {
      if (mc === "1.21.4" && (java === "8" || java === "17")) {
        level = "bad";
        reasons.push("Minecraft 1.21.4 требует Java 21. Выбранная Java " + java + " завершит запуск ошибкой класса.");
      } else if ((mc === "1.12.2" || mc === "1.8.9") && java !== "8") {
        level = "bad";
        reasons.push("Версия " + mc + " с модами нестабильна на Java " + java + ". Используйте Eclipse Temurin 8.");
      } else if (mc === "1.20.1" && java === "8") {
        level = "bad";
        reasons.push("Для Minecraft 1.20.1 требуется минимум Java 17.");
      } else if (mc === "1.16.5" && Number(java) >= 17) {
        if (level === "ok") level = "warn";
        reasons.push("Для 1.16.5 старые сборки Forge могут падать на Java " + java + ". Надёжнее Java 8 или 11.");
      }
    }

    if (ram < 2048) {
      level = "bad";
      reasons.push("Выделено меньше 2048 MB ОЗУ. Возможны частые паузы сборщика мусора и OutOfMemoryError.");
    } else if (ram < 3072 && (loader === "Forge" || loader === "NeoForge")) {
      if (level === "ok") level = "warn";
      reasons.push("Для Forge и NeoForge рекомендуется минимум 4096 MB, оптимально 6144 MB.");
    } else if (ram > 10240) {
      if (level === "ok") level = "warn";
      reasons.push("Свыше 10 GB ОЗУ увеличивают длительность сборок мусора G1GC. Для большинства сборок достаточно 4-8 GB.");
    }

    if (gpu === "igpu" && loader === "Vanilla" && (mc === "1.21.4" || mc === "1.20.1")) {
      if (level === "ok") level = "warn";
      reasons.push("На встроенной графике Vanilla работает заметно медленнее. Переключитесь на Fabric + Sodium.");
    }

    if (gpu === "old" && loader === "OptiFine" && mc === "1.21.4") {
      if (level === "ok") level = "warn";
      reasons.push("На новых версиях связка Fabric + Sodium + Iris обычно даёт выше стабильность и более ровный фреймтайм.");
    }

    if (!gamemode) {
      reasons.push("Опция GameMode отключена. На Linux gamemoderun удерживает CPU governor в режиме производительности.");
      if (level === "ok" && gpu !== "modern") level = "warn";
    }

    if (reasons.length === 0) {
      reasons.push("Совместимость Java проверена, объём heap сбалансирован, лишних узких мест не найдено.");
    }

    var fpsEstimate = "Высокий";
    if (level === "bad") fpsEstimate = "Запуск с ошибкой";
    else if (gpu === "igpu" && loader === "Fabric + Sodium") fpsEstimate = "60-110 FPS";
    else if (gpu === "igpu") fpsEstimate = "25-55 FPS";
    else if (gpu === "old" && loader === "Fabric + Sodium") fpsEstimate = "90-150 FPS";
    else if (gpu === "old") fpsEstimate = "45-85 FPS";
    else if (loader === "Fabric + Sodium") fpsEstimate = "240+ FPS";
    else fpsEstimate = "120-200 FPS";

    return {
      level: level,
      statusLabel:
        level === "ok"
          ? "ОПТИМАЛЬНО"
          : level === "warn"
            ? "ПРОСАДКИ FPS"
            : "НЕСОВМЕСТИМАЯ JAVA",
      recJava: "Java " + recJava + " (Temurin)",
      recRam: recRam + " MB",
      recLoader: gpu === "modern" ? loader : "Fabric + Sodium",
      fpsEstimate: fpsEstimate,
      gcFlag: recRam >= 4096 ? "-XX:+UseG1GC -XX:MaxGCPauseMillis=50" : "-XX:+UseG1GC",
      reasons: reasons
    };
  }
};
