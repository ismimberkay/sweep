(function () {
  try {
    var root = document.documentElement;
    var theme = window.localStorage.getItem("sweep.theme");
    if (theme === "light" || theme === "dark") {
      root.dataset.theme = theme;
    }
    var locale = window.localStorage.getItem("sweep.locale");
    if (locale === "en" || locale === "tr") {
      root.lang = locale;
    }
  } catch (_) {
    // Ignore storage access errors in restricted webviews.
  }
})();
