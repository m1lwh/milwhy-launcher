(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var accessToken = "";
  var currentUser = null;

  var noticeEl = document.getElementById("plus-notice");
  var userEl = document.getElementById("plus-username");
  var badgeEl = document.getElementById("plus-active-badge");
  var statusEl = document.getElementById("plus-status-line");
  var copyBtn = document.getElementById("plus-copy-nick");
  var checkBtn = document.getElementById("plus-check-btn");

  function showNotice(text, isError) {
    if (!noticeEl) return;
    noticeEl.textContent = text;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("is-error", Boolean(isError));
  }

  function formatDate(ts) {
    if (!ts) return "";
    try {
      return new Date(Number(ts) * 1000).toLocaleDateString("ru-RU");
    } catch (e) {
      return "";
    }
  }

  function renderUser(user) {
    currentUser = user;
    if (!user) {
      if (userEl) userEl.textContent = "Не выполнен вход";
      if (badgeEl) badgeEl.style.display = "none";
      if (copyBtn) copyBtn.style.display = "none";
      if (statusEl) {
        statusEl.textContent = "Войдите в аккаунт в разделе Аккаунт, чтобы проверить оплату.";
      }
      return;
    }
    if (userEl) userEl.textContent = user.username || "-";
    if (badgeEl) badgeEl.style.display = user.has_plus ? "inline-flex" : "none";
    if (copyBtn) copyBtn.style.display = "inline-flex";
    if (statusEl) {
      if (user.is_owner) {
        statusEl.textContent = "Статус: OWNER (полный доступ активен)";
      } else if (user.has_plus) {
        var used = Number(user.plus_ai_used) || 0;
        var lim = Number(user.plus_ai_limit) || 100;
        statusEl.textContent = "Статус: PLUS активен · Чат ИИ: " + used + "/" + lim;
      } else {
        statusEl.textContent = "Статус: PLUS пока не активен";
      }
    }
  }

  async function initSession() {
    try {
      var res = await window.MilwhySession.request(API, "refresh");
      if (!res.ok) {
        renderUser(null);
        return;
      }
      var data = await res.json().catch(function () { return {}; });
      if (!data.access_token) {
        renderUser(null);
        return;
      }
      accessToken = data.access_token;
      renderUser(data.user || null);
    } catch (e) {
      renderUser(null);
    }
  }

  if (copyBtn) {
    copyBtn.addEventListener("click", async function () {
      if (!currentUser || !currentUser.username) return;
      try {
        await navigator.clipboard.writeText(currentUser.username);
        showNotice("Ник скопирован: " + currentUser.username, false);
      } catch (e) {
        showNotice("Не удалось скопировать. Ваш ник: " + currentUser.username, false);
      }
    });
  }

  if (checkBtn) {
    checkBtn.addEventListener("click", async function () {
      if (!accessToken) {
        showNotice("Сначала войдите в свой аккаунт Milwhy на странице «Аккаунт».", true);
        return;
      }
      checkBtn.disabled = true;
      var oldLabel = checkBtn.textContent;
      checkBtn.textContent = "Проверяем...";
      try {
        var res = await fetch(API + "/plus/check-donation", {
          method: "POST",
          credentials: "include",
          headers: { Authorization: "Bearer " + accessToken }
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          showNotice(data.detail || "Ошибка проверки платежа.", true);
          return;
        }
        if (data.has_plus) {
          if (currentUser) {
            currentUser.has_plus = true;
            currentUser.plus_until = data.plus_until;
          }
          renderUser(currentUser);
          var until = data.plus_until ? " (до " + formatDate(data.plus_until) + ")" : "";
          showNotice((data.message || "Подписка PLUS активна!") + until, false);
        } else {
          showNotice(
            data.message ||
              "Такого ника не было в нике или комментарии доната. Скорее всего, вы просто поддержали проект! Спасибо!",
            true
          );
        }
      } catch (e) {
        showNotice("Нет связи с сервером. Попробуйте через минуту.", true);
      } finally {
        checkBtn.disabled = false;
        checkBtn.textContent = oldLabel;
      }
    });
  }

  initSession();
})();
