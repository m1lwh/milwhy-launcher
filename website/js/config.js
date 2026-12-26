window.MILWHY_API_CONFIG = {
  baseUrl:
    localStorage.getItem("milwhy_api_url") ||
    (location.hostname === "127.0.0.1" || location.hostname === "localhost"
      ? "http://127.0.0.1:8000"
      : "https://milwhy-launcher-api.onrender.com")
};
