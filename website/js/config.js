(function () {
  var apiOrigin = "https://milwhy-launcher-api.onrender.com";
  var isLocal = location.hostname === "127.0.0.1" || location.hostname === "localhost";
  if (location.hostname === "m1lwh.github.io") {
    var path = location.pathname.replace(/^\/milwhy-launcher(?=\/|$)/, "") || "/";
    var target = apiOrigin + path + location.search + location.hash;
    window.MILWHY_API_CONFIG = { baseUrl: apiOrigin };
    fetch(target, {
      headers: { Accept: "text/html" },
      credentials: "omit",
      cache: "no-store"
    })
      .then(function (response) {
        if (response.ok && (response.headers.get("content-type") || "").includes("text/html")) {
          location.replace(target);
        }
      })
      .catch(function () {});
    return;
  }
  window.MILWHY_API_CONFIG = {
    baseUrl: isLocal
      ? localStorage.getItem("milwhy_api_url") || "http://127.0.0.1:8000"
      : location.origin
  };
})();
