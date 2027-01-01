(function () {
  if (window.__milwhyAiChatReady) return;
  window.__milwhyAiChatReady = true;

  var SPARK_SVG =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path d="M12 2.5l1.8 5.2 5.2 1.8-5.2 1.8L12 16.5l-1.8-5.2L5 9.5l5.2-1.8L12 2.5z"/>' +
    '<path d="M18.5 15.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8.8-2.2z"/>' +
    '<path d="M4.5 15.5l.6 1.7 1.7.6-1.7.6-.6 1.7-.6-1.7-1.7-.6 1.7-.6.6-1.7z"/>' +
    '</svg>';

  var SEND_SVG =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path d="M21 3L10 14"/><path d="M21 3l-7 18-4-7-7-4 18-7z"/></svg>';

  var root = document.createElement("div");
  root.className = "mw-ai-widget";
  root.innerHTML =
    '<div class="mw-ai-panel" id="mw-ai-panel" role="dialog" aria-modal="false" aria-label="ИИ-помощник Milwhy">' +
      '<div class="mw-ai-head">' +
        '<div class="mw-ai-badge">' + SPARK_SVG + '</div>' +
        '<div><div class="mw-ai-title">Milwhy AI</div><div class="mw-ai-sub">Помощник по лаунчеру и Minecraft</div></div>' +
        '<button type="button" class="mw-ai-close" id="mw-ai-close" aria-label="Закрыть чат">×</button>' +
      '</div>' +
      '<div class="mw-ai-messages" id="mw-ai-messages" aria-live="polite"></div>' +
      '<div class="mw-ai-suggestions" id="mw-ai-suggestions">' +
        '<button type="button" class="mw-ai-chip" data-q="Как установить Milwhy Launcher?">Как установить?</button>' +
        '<button type="button" class="mw-ai-chip" data-q="Крашится Minecraft при запуске, что делать?">Крашится игра</button>' +
        '<button type="button" class="mw-ai-chip" data-q="Где скачать последнюю версию?">Где скачать?</button>' +
      '</div>' +
      '<form class="mw-ai-form" id="mw-ai-form" autocomplete="off">' +
        '<input class="mw-ai-input" id="mw-ai-input" type="text" maxlength="1000" placeholder="Напиши вопрос про лаунчер..." aria-label="Сообщение">' +
        '<button type="submit" class="mw-ai-send" id="mw-ai-send" aria-label="Отправить">' + SEND_SVG + '</button>' +
      '</form>' +
    '</div>' +
    '<button type="button" class="mw-ai-fab" id="mw-ai-fab" aria-label="Открыть ИИ-помощника" aria-expanded="false" title="ИИ-помощник Milwhy">' +
      SPARK_SVG +
    '</button>';
  document.body.appendChild(root);

  var panel = root.querySelector("#mw-ai-panel");
  var fab = root.querySelector("#mw-ai-fab");
  var closeBtn = root.querySelector("#mw-ai-close");
  var messages = root.querySelector("#mw-ai-messages");
  var form = root.querySelector("#mw-ai-form");
  var input = root.querySelector("#mw-ai-input");
  var sendBtn = root.querySelector("#mw-ai-send");
  var suggestions = root.querySelector("#mw-ai-suggestions");
  var busy = false;
  var greeted = false;

  function addMessage(text, kind) {
    var node = document.createElement("div");
    node.className = "mw-ai-msg " + kind;
    node.textContent = text;
    messages.appendChild(node);
    messages.scrollTop = messages.scrollHeight;
    return node;
  }

  function greet() {
    if (greeted) return;
    greeted = true;
    addMessage("Привет! Я ИИ-помощник Milwhy Launcher. Спроси про установку, запуск, краши, моды, сборки или аккаунты.", "bot");
  }

  function openChat() {
    greet();
    root.classList.add("open");
    fab.setAttribute("aria-expanded", "true");
    setTimeout(function () { input.focus(); }, 80);
  }

  function closeChat() {
    root.classList.remove("open");
    fab.setAttribute("aria-expanded", "false");
    fab.focus();
  }

  fab.addEventListener("click", function () {
    if (root.classList.contains("open")) closeChat(); else openChat();
  });
  closeBtn.addEventListener("click", closeChat);
  document.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape" && root.classList.contains("open")) closeChat();
  });

  suggestions.addEventListener("click", function (ev) {
    var btn = ev.target.closest(".mw-ai-chip");
    if (!btn || busy) return;
    input.value = btn.getAttribute("data-q") || "";
    form.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
  });

  function setBusy(value) {
    busy = value;
    input.disabled = value;
    sendBtn.disabled = value;
  }

  async function ask(text) {
    if (!text || busy) return;
    openChat();
    addMessage(text, "user");
    input.value = "";
    setBusy(true);
    var pending = addMessage("Думаю...", "bot pending");
    var api = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || "";
    try {
      var response = await fetch(api + "/ai/chat", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ message: text })
      });
      var data = await response.json().catch(function () { return {}; });
      if (!response.ok) {
        throw new Error(data.detail || "Сервис временно недоступен");
      }
      var answer = String(data.answer || "Не удалось получить ответ. Попробуй ещё раз.");
      answer = answer.replace(/\u2014|\u2013/g, "-");
      pending.classList.remove("pending");
      pending.textContent = answer;
    } catch (err) {
      pending.classList.remove("pending");
      pending.textContent = (err && err.message) ? err.message : "Не удалось связаться с помощником. Попробуй позже.";
    } finally {
      setBusy(false);
      messages.scrollTop = messages.scrollHeight;
      input.focus();
    }
  }

  form.addEventListener("submit", function (ev) {
    ev.preventDefault();
    var text = input.value.trim();
    if (!text || busy) return;
    ask(text);
  });
})();
