// Sets the theme before the first paint so a saved Light choice does not flash dark.
// Runs outside the app bundle (the CSP allows only same-origin scripts), so the storage key
// and values must match src/lib/theme.ts.
(function () {
  try {
    var saved = localStorage.getItem('file-finder-theme');
    var theme = 'dark';
    if (saved === 'light') theme = 'light';
    else if (saved === 'system' && window.matchMedia('(prefers-color-scheme: light)').matches) {
      theme = 'light';
    }
    document.documentElement.dataset.theme = theme;
  } catch {
    // Storage blocked: keep the default theme from app.html.
  }
})();
