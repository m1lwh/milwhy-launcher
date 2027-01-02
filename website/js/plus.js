(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var accessToken = "";
  var currentUser = null;
  var discordState = { linked: false, oauth_configured: false, bot_configured: false, discord_username: "", plus_role_id: "1588845375677268048" };

  var noticeEl = document.getElementById("plus-notice");
  var userEl = document.getElementById("plus-username");
  var badgeEl = document.getElementById("plus-active-badge");
  var statusEl = document.getElementById("plus-status-line");
  var copyBtn = document.getElementById("plus-copy-nick");
  var checkBtn = document.getElementById("plus-check-btn");
  var payBtn = document.getElementById("plus-pay-btn");
  var payModal = document.getElementById("plus-pay-modal");
  var modalNick = document.getElementById("plus-pay-modal-nick");
  var modalTier = document.getElementById("plus-pay-modal-tier");
  var modalGoBtn = document.getElementById("plus-modal-go-btn");
  var modalCancelBtn = document.getElementById("plus-modal-cancel-btn");

  var gateEl = document.getElementById("plus-discord-gate");
  var gateTitle = document.getElementById("discord-gate-title");
  var gateDesc = document.getElementById("discord-gate-desc");
  var oauthBtn = document.getElementById("discord-oauth-btn");
  var codeBtn = document.getElementById("discord-code-btn");
  var recheckBtn = document.getElementById("discord-recheck-btn");
  var syncRoleBtn = document.getElementById("discord-sync-role-btn");
  var loginLink = document.getElementById("discord-login-link");
  var codeBox = document.getElementById("discord-code-box");
  var codeCmdEl = document.getElementById("discord-code-cmd");
  var copyCmdBtn = document.getElementById("discord-copy-cmd");

  var payTimer = null;
  var payUrl = "https://www.donationalerts.com/r/m1lwh";
  var selectedTier = { slug: "month", label: "1 месяц", price: "119 ₽ / $2.37" };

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

  function canPurchase() {
    return Boolean(currentUser && discordState && discordState.linked);
  }

  function updatePurchaseButtons() {
    var allowed = canPurchase();
    if (payBtn) {
      payBtn.disabled = !allowed;
      payBtn.style.opacity = allowed ? "1" : "0.6";
      payBtn.style.cursor = allowed ? "pointer" : "not-allowed";
      if (!currentUser) {
        payBtn.textContent = "Войдите в аккаунт Milwhy для оплаты";
      } else if (!allowed) {
        payBtn.textContent = "Сначала привяжите Discord к Milwhy Bot";
      } else {
        payBtn.textContent = "Перейти к оплате DonationAlerts (" + selectedTier.label + ": " + selectedTier.price + ")";
      }
    }
    document.querySelectorAll("[data-select-tier]").forEach(function (btn) {
      btn.disabled = !allowed;
      btn.style.opacity = allowed ? "1" : "0.55";
      btn.style.cursor = allowed ? "pointer" : "not-allowed";
      btn.title = allowed ? "" : "Сначала войдите и привяжите Discord к Milwhy Bot";
    });
  }

  function renderDiscordGate() {
    if (!gateEl) return;
    if (!currentUser) {
      if (gateTitle) gateTitle.textContent = "Шаг 1: Войдите в аккаунт Milwhy и привяжите Discord";
      if (gateDesc) gateDesc.textContent = "Перед покупкой PLUS нужно войти в аккаунт и привязать Discord к Milwhy Bot, чтобы автоматически получить роль PLUS.";
      if (loginLink) loginLink.style.display = "inline-flex";
      if (oauthBtn) oauthBtn.style.display = "none";
      if (codeBtn) codeBtn.style.display = "none";
      if (recheckBtn) recheckBtn.style.display = "none";
      if (syncRoleBtn) syncRoleBtn.style.display = "none";
      if (codeBox) codeBox.style.display = "none";
      updatePurchaseButtons();
      return;
    }

    if (loginLink) loginLink.style.display = "none";
    if (discordState.linked) {
      gateEl.style.borderColor = "rgba(34,197,94,0.6)";
      if (gateTitle) gateTitle.textContent = "Discord привязан: " + (discordState.discord_username || discordState.discord_user_id || "OK");
      if (gateDesc) {
        gateDesc.textContent = "Отлично! Кнопки покупки разблокированы. После активации подписки роль PLUS (" + (discordState.plus_role_id || "1588845375677268048") + ") выдаётся автоматически.";
      }
      if (oauthBtn) oauthBtn.style.display = "none";
      if (codeBtn) codeBtn.style.display = "none";
      if (recheckBtn) recheckBtn.style.display = "none";
      if (syncRoleBtn) syncRoleBtn.style.display = currentUser.has_plus ? "inline-flex" : "none";
      if (codeBox) codeBox.style.display = "none";
    } else {
      gateEl.style.borderColor = "rgba(114,137,218,0.75)";
      if (gateTitle) gateTitle.textContent = "Привяжите Discord к Milwhy Bot, чтобы открыть покупку PLUS";
      if (gateDesc) {
        gateDesc.textContent = "После покупки подписки Milwhy Bot автоматически выдаст вам роль PLUS (ID: " + (discordState.plus_role_id || "1588845375677268048") + ").";
      }
      if (oauthBtn) oauthBtn.style.display = discordState.oauth_configured ? "inline-flex" : "none";
      if (codeBtn) codeBtn.style.display = "inline-flex";
      if (recheckBtn) recheckBtn.style.display = "inline-flex";
      if (syncRoleBtn) syncRoleBtn.style.display = "none";
    }
    updatePurchaseButtons();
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
      renderDiscordGate();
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
        var isUnlimited = Boolean(user.plus_lifetime || user.plus_ai_unlimited);
        var lim = Number(user.plus_ai_limit) || (user.plus_tier === "year" ? 500 : 100);
        var period = user.plus_lifetime ? "Навсегда" : user.plus_until ? "до " + formatDate(user.plus_until) : "активен";
        var quota = isUnlimited ? "безлимит" : (used + "/" + lim + " в нед.");
        statusEl.textContent = "Статус: PLUS (" + period + ") · Чат Milwhy AI: " + quota;
      } else {
        statusEl.textContent = "Статус: PLUS пока не активен";
      }
    }
    renderDiscordGate();
  }

  async function refreshDiscordStatus() {
    if (!accessToken) return;
    try {
      var res = await fetch(API + "/discord/status", {
        credentials: "include",
        headers: { Authorization: "Bearer " + accessToken }
      });
      if (!res.ok) return;
      discordState = await res.json().catch(function () { return discordState; });
      renderDiscordGate();
    } catch (e) {}
  }

  async function initSession() {
    var params = new URLSearchParams(location.search);
    var dFlag = params.get("discord");
    if (dFlag === "linked") {
      showNotice("Аккаунт Discord успешно привязан! Теперь можно оплатить PLUS.", false);
    } else if (dFlag === "already_used") {
      showNotice("Этот Discord уже привязан к другому аккаунту Milwhy.", true);
    } else if (dFlag && dFlag !== "linked") {
      showNotice("Не удалось привязать Discord через OAuth2. Попробуйте привязку по коду через Milwhy Bot.", true);
    }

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
      await refreshDiscordStatus();
    } catch (e) {
      renderUser(null);
    }
  }

  if (oauthBtn) {
    oauthBtn.addEventListener("click", async function () {
      if (!accessToken) return;
      try {
        var res = await fetch(API + "/discord/link/start", {
          headers: { Authorization: "Bearer " + accessToken }
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok || !data.url) {
          showNotice(data.detail || "OAuth2 пока недоступен. Используйте код для Milwhy Bot.", true);
          return;
        }
        location.href = data.url;
      } catch (e) {
        showNotice("Ошибка связи с сервером.", true);
      }
    });
  }

  if (codeBtn) {
    codeBtn.addEventListener("click", async function () {
      if (!accessToken) return;
      codeBtn.disabled = true;
      try {
        var res = await fetch(API + "/discord/link/code", {
          method: "POST",
          headers: { Authorization: "Bearer " + accessToken }
        });
        var data = await res.json().catch(function () { return {}; });
        if (!res.ok || !data.command) {
          showNotice(data.detail || "Не удалось получить код привязки.", true);
          return;
        }
        if (codeCmdEl) codeCmdEl.textContent = data.command;
        if (codeBox) codeBox.style.display = "block";
        showNotice("Введите команду " + data.command + " боту Milwhy Bot в Discord.", false);
      } catch (e) {
        showNotice("Ошибка связи с сервером.", true);
      } finally {
        codeBtn.disabled = false;
      }
    });
  }

  if (copyCmdBtn) {
    copyCmdBtn.addEventListener("click", async function () {
      var cmd = codeCmdEl ? codeCmdEl.textContent : "";
      if (!cmd) return;
      try {
        await navigator.clipboard.writeText(cmd);
        showNotice("Команда скопирована: " + cmd, false);
      } catch (e) {
        showNotice("Скопируйте вручную: " + cmd, false);
      }
    });
  }

  if (recheckBtn) {
    recheckBtn.addEventListener("click", async function () {
      await refreshDiscordStatus();
      if (discordState.linked) {
        showNotice("Discord привязан! Покупка PLUS разблокирована.", false);
      } else {
        showNotice("Привязка ещё не обнаружена. Введите команду /link боту Milwhy Bot.", true);
      }
    });
  }

  if (syncRoleBtn) {
    syncRoleBtn.addEventListener("click", async function () {
      if (!accessToken) return;
      syncRoleBtn.disabled = true;
      try {
        var res = await fetch(API + "/discord/sync-role", {
          method: "POST",
          headers: { Authorization: "Bearer " + accessToken }
        });
        var data = await res.json().catch(function () { return {}; });
        if (data.sync && data.sync.ok) {
          showNotice("Роль PLUS в Discord успешно обновлена!", false);
        } else {
          showNotice("Статус синхронизации роли: " + ((data.sync && data.sync.reason) || data.detail || "ошибка"), true);
        }
      } catch (e) {
        showNotice("Ошибка связи с сервером.", true);
      } finally {
        syncRoleBtn.disabled = false;
      }
    });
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
            currentUser.plus_lifetime = Boolean(data.plus_lifetime);
            currentUser.plus_until = data.plus_until;
          }
          renderUser(currentUser);
          var until = data.plus_lifetime
            ? " (Навсегда)"
            : data.plus_until
            ? " (до " + formatDate(data.plus_until) + ")"
            : "";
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

  function applySelectedTier(slug, label, price) {
    selectedTier = { slug: slug, label: label, price: price };
    updatePurchaseButtons();
    document.querySelectorAll("[data-tier-card]").forEach(function (card) {
      var active = card.getAttribute("data-tier-card") === slug;
      card.style.outline = active ? "2px solid #56ccf2" : "none";
    });
  }

  document.querySelectorAll("[data-select-tier]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      if (!canPurchase()) {
        showNotice("Сначала войдите в аккаунт и привяжите Discord к Milwhy Bot!", true);
        return;
      }
      applySelectedTier(
        btn.getAttribute("data-select-tier") || "month",
        btn.getAttribute("data-tier-label") || "1 месяц",
        btn.getAttribute("data-tier-price") || "119 ₽ / $2.37"
      );
      openPayModal();
    });
  });

  function openPayModal() {
    if (!canPurchase()) {
      showNotice("Сначала войдите в аккаунт и привяжите Discord к Milwhy Bot!", true);
      return;
    }
    if (!payModal || !modalGoBtn || !modalCancelBtn) return;
    if (payTimer) {
      clearInterval(payTimer);
      payTimer = null;
    }
    if (modalTier) {
      modalTier.textContent = "Тариф: " + selectedTier.label + " - отправьте точную сумму: " + selectedTier.price;
    }
    if (modalNick) {
      if (currentUser && currentUser.username) {
        modalNick.textContent = "Ваш ник Milwhy: " + currentUser.username + " | Discord: " + (discordState.discord_username || "привязан");
        modalNick.style.display = "block";
      } else {
        modalNick.style.display = "none";
      }
    }
    var left = 3;
    modalGoBtn.disabled = true;
    modalCancelBtn.disabled = true;
    modalGoBtn.style.opacity = "0.65";
    modalGoBtn.style.cursor = "not-allowed";
    modalCancelBtn.style.opacity = "0.55";
    modalCancelBtn.style.cursor = "not-allowed";
    modalGoBtn.textContent = "Подождите " + left + "...";
    payModal.style.display = "flex";

    payTimer = setInterval(function () {
      left -= 1;
      if (left > 0) {
        modalGoBtn.textContent = "Подождите " + left + "...";
      } else {
        clearInterval(payTimer);
        payTimer = null;
        modalGoBtn.disabled = false;
        modalCancelBtn.disabled = false;
        modalGoBtn.style.opacity = "1";
        modalGoBtn.style.cursor = "pointer";
        modalCancelBtn.style.opacity = "1";
        modalCancelBtn.style.cursor = "pointer";
        modalGoBtn.textContent = "Перейти к оплате DonationAlerts";
      }
    }, 1000);
  }

  function closePayModal() {
    if (!payModal || (modalCancelBtn && modalCancelBtn.disabled)) return;
    if (payTimer) {
      clearInterval(payTimer);
      payTimer = null;
    }
    payModal.style.display = "none";
  }

  if (payBtn) {
    payBtn.addEventListener("click", function (ev) {
      ev.preventDefault();
      ev.stopPropagation();
      openPayModal();
    });
  }
  if (modalGoBtn) {
    modalGoBtn.addEventListener("click", function () {
      if (modalGoBtn.disabled) return;
      if (payModal) payModal.style.display = "none";
      window.open(payUrl, "_blank", "noopener,noreferrer");
    });
  }
  if (modalCancelBtn) {
    modalCancelBtn.addEventListener("click", closePayModal);
  }
  document.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape") closePayModal();
  });

  updatePurchaseButtons();
  initSession();
})();
