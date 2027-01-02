(function () {
  var API = (window.MILWHY_API_CONFIG && window.MILWHY_API_CONFIG.baseUrl) || location.origin;
  var form = document.getElementById("cr-form");
  var fileEl = document.getElementById("cr-file");
  var textEl = document.getElementById("cr-text");
  var submitBtn = document.getElementById("cr-submit-btn");
  var clearBtn = document.getElementById("cr-clear-btn");
  var noticeEl = document.getElementById("cr-notice");
  var placeholderEl = document.getElementById("cr-placeholder");
  var resultEl = document.getElementById("cr-result");
  var sevEl = document.getElementById("cr-sev-badge");
  var srcEl = document.getElementById("cr-src-badge");
  var summaryEl = document.getElementById("cr-summary");
  var causeEl = document.getElementById("cr-cause");
  var detEl = document.getElementById("cr-detected");
  var stepsEl = document.getElementById("cr-steps");

  function notice(text, isError) {
    noticeEl.textContent = text;
    noticeEl.style.display = "block";
    noticeEl.classList.toggle("is-error", Boolean(isError));
  }

  function renderResult(data) {
    placeholderEl.style.display = "none";
    resultEl.style.display = "block";

    var sevMap = {
      high: ["КРИТИЧНО", "rgba(239,68,68,0.22)", "#ff8080"],
      medium: ["СРЕДНЕ", "rgba(245,158,11,0.22)", "#fbbf24"],
      low: ["НИЗКО", "rgba(34,197,94,0.22)", "#4ade80"]
    };
    var sev = sevMap[data.severity] || sevMap.medium;
    sevEl.textContent = sev[0];
    sevEl.style.background = sev[1];
    sevEl.style.color = sev[2];

    srcEl.textContent = (data.source === "milwhy_ai" || data.source === "gemini") ? "Milwhy AI" : "Базовый анализатор";
    summaryEl.textContent = data.summary || "Разбор краш-лога";
    causeEl.textContent = data.cause || "";

    detEl.innerHTML = "";
    (data.detected || []).forEach(function (d) {
      var sp = document.createElement("span");
      sp.className = "dm-tag dm-tag-van";
      sp.textContent = d;
      detEl.appendChild(sp);
    });

    stepsEl.innerHTML = "";
    (data.steps || []).forEach(function (s) {
      var li = document.createElement("li");
      li.textContent = s;
      stepsEl.appendChild(li);
    });
  }

  form.addEventListener("submit", async function (e) {
    e.preventDefault();
    noticeEl.style.display = "none";
    var file = fileEl.files && fileEl.files[0];
    var txt = textEl.value.trim();
    if (!file && txt.length < 15) {
      notice("Загрузите файл лога или вставьте текст ошибки (минимум 15 символов).", true);
      return;
    }

    submitBtn.disabled = true;
    submitBtn.textContent = "Анализируем...";
    try {
      var resp;
      if (file) {
        var fd = new FormData();
        fd.append("file", file);
        resp = await fetch(API + "/crash/analyze", { method: "POST", body: fd });
      } else {
        resp = await fetch(API + "/crash/analyze", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ text: txt })
        });
      }
      var data = await resp.json().catch(function () { return {}; });
      if (!resp.ok) {
        notice(data.detail || "Не удалось разобрать лог.", true);
        return;
      }
      renderResult(data);
    } catch (err) {
      notice("Ошибка связи с сервером.", true);
    } finally {
      submitBtn.disabled = false;
      submitBtn.textContent = "Разобрать с Milwhy AI";
    }
  });

  clearBtn.addEventListener("click", function () {
    fileEl.value = "";
    textEl.value = "";
    resultEl.style.display = "none";
    placeholderEl.style.display = "block";
    noticeEl.style.display = "none";
  });
})();
