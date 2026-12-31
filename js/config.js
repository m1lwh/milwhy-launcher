(function () {
  var canonicalOrigin = "https://milwhy.lol";
  var host = location.hostname.toLowerCase();
  var isLocal = host === "127.0.0.1" || host === "localhost";
  var legacyHosts = {
    "m1lwh.github.io": true,
    "milwhy-launcher-api.onrender.com": true,
    "www.milwhy.lol": true
  };
  var shouldRedirect = !isLocal && (
    Object.prototype.hasOwnProperty.call(legacyHosts, host) ||
    (host === "milwhy.lol" && location.protocol !== "https:")
  );
  if (shouldRedirect) {
    var path = location.pathname;
    if (host === "m1lwh.github.io") {
      path = path.replace(/^\/milwhy-launcher(?=\/|$)/, "") || "/";
    }
    window.MILWHY_API_CONFIG = { baseUrl: canonicalOrigin };
    window.MILWHY_REDIRECTING = true;
    location.replace(canonicalOrigin + path + location.search + location.hash);
    return;
  }

  var localApi = null;
  if (isLocal) {
    try { localApi = localStorage.getItem("milwhy_api_url"); } catch (e) {}
  }
  window.MILWHY_API_CONFIG = {
    baseUrl: isLocal ? localApi || "http://127.0.0.1:8000" : location.origin
  };

  var workerReady;
  function getWorker(api) {
    if (!window.isSecureContext || !("serviceWorker" in navigator) ||
        new URL(api, location.href).origin !== location.origin) return Promise.resolve(null);
    if (!workerReady) {
      var root = new URL("./", location.href);
      workerReady = navigator.serviceWorker.register(new URL("auth-worker.js?v=2", root).href, {
        scope: root.href
      }).then(function (registration) {
        if (registration.active) return registration.active;
        var installing = registration.installing || registration.waiting;
        if (!installing) return null;
        return new Promise(function (resolve) {
          function check() {
            if (installing.state === "activated") {
              installing.removeEventListener("statechange", check);
              resolve(registration.active || installing);
            } else if (installing.state === "redundant") {
              installing.removeEventListener("statechange", check);
              resolve(null);
            }
          }
          installing.addEventListener("statechange", check);
          check();
        });
      }).catch(function () { return null; });
    }
    return workerReady;
  }

  function result(status, data) {
    return {
      status: status,
      ok: status >= 200 && status < 300,
      json: function () { return Promise.resolve(data); }
    };
  }

  function withSessionLock(task) {
    return navigator.locks && navigator.locks.request
      ? navigator.locks.request("milwhy-auth-session", task) : task();
  }

  async function request(api, operation, body, accessToken) {
    if (["refresh", "login", "register", "logout", "change-password"].indexOf(operation) < 0) {
      throw new Error("Unknown session operation");
    }
    return withSessionLock(async function () {
      var worker = await getWorker(api);
      if (worker) {
        return new Promise(function (resolve, reject) {
          var channel = new MessageChannel();
          channel.port1.onmessage = function (event) {
            channel.port1.close();
            if (event.data.error) reject(new Error("Session request failed"));
            else resolve(result(event.data.status, event.data.data));
          };
          channel.port1.onmessageerror = function () {
            channel.port1.close();
            reject(new Error("Session response failed"));
          };
          worker.postMessage({ operation: operation, body: body, accessToken: accessToken }, [channel.port2]);
        });
      }

      var headers = { "Content-Type": "application/json" };
      if (operation === "change-password" && accessToken) headers.Authorization = "Bearer " + accessToken;
      var response = await fetch(api + "/auth/" + operation, {
        method: "POST", credentials: "include", cache: "no-store", keepalive: true,
        headers: headers, body: JSON.stringify(body || {})
      });
      return result(response.status, await response.json().catch(function () { return {}; }));
    });
  }
  window.MilwhySession = { request: request };
})();
