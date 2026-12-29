// The browser rotates its refresh cookie on the server. Keep all cookie
// changing requests in order even if a tab navigates away during a request.
let queue = Promise.resolve();
const operations = new Set(["refresh", "login", "register", "logout", "change-password"]);

self.addEventListener("install", function (event) {
  event.waitUntil(self.skipWaiting());
});

self.addEventListener("activate", function (event) {
  event.waitUntil(self.clients.claim());
});

self.addEventListener("message", function (event) {
  const port = event.ports && event.ports[0];
  const message = event.data || {};
  if (!port || !event.source || !event.source.url ||
      new URL(event.source.url).origin !== self.location.origin ||
      !operations.has(message.operation)) return;

  const task = queue.then(async function () {
    const headers = { "Content-Type": "application/json" };
    if (message.operation === "change-password" && typeof message.accessToken === "string") {
      headers.Authorization = "Bearer " + message.accessToken;
    }
    const response = await fetch("/auth/" + message.operation, {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      headers: headers,
      body: JSON.stringify(message.body || {})
    });
    const data = await response.json().catch(function () { return {}; });
    return { status: response.status, data: data };
  });
  queue = task.then(function () {}, function () {});
  event.waitUntil(task.then(function (result) {
    port.postMessage(result);
  }, function () {
    port.postMessage({ error: true });
  }));
});
