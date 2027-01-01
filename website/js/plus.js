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
  var payBtn = document.getElementById("plus-pay-btn");
  var payModal = document.getElementById("plus-pay-modal");
  var modalNick = document.getElementById("plus-pay-modal-nick");
  var modalTier = document.getElementById("plus-pay-modal-tier");
  var modalGoBtn = document.getElementById("plus-modal-go-btn");
  var modalCancelBtn = document.getElementById("plus-modal-cancel-btn");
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
        var isUnlimited = Boolean(user.plus_lifetime || user.plus_ai_unlimited);
        var lim = Number(user.plus_ai_limit) || (user.plus_tier === "year" ? 500 : 100);
        var period = user.plus_lifetime ? "Навсегда" : user.plus_until ? "до " + formatDate(user.plus_until) : "активен";
        var quota = isUnlimited ? "безлимит" : (used + "/" + lim + " в нед.");
        statusEl.textContent = "Статус: PLUS (" + period + ") · Чат ИИ: " + quota;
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
    if (payBtn) {
      payBtn.textContent = "Перейти к оплате DonationAlerts (" + label + ": " + price + ")";
    }
    document.querySelectorAll("[data-tier-card]").forEach(function (card) {
      var active = card.getAttribute("data-tier-card") === slug;
      card.style.outline = active ? "2px solid #56ccf2" : "none";
    });
  }

  document.querySelectorAll("[data-select-tier]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      applySelectedTier(
        btn.getAttribute("data-select-tier") || "month",
        btn.getAttribute("data-tier-label") || "1 месяц",
        btn.getAttribute("data-tier-price") || "119 ₽ / $2.37"
      );
      openPayModal();
    });
  });

  function openPayModal() {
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
        modalNick.textContent = "Ваш ник Milwhy: " + currentUser.username;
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
  } else {
    document.addEventListener("click", function (ev) {
      var target = ev.target && ev.target.closest ? ev.target.closest("#plus-pay-btn") : null;
      if (target) {
        ev.preventDefault();
        ev.stopPropagation();
        openPayModal();
      }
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

  initSession();
})();
