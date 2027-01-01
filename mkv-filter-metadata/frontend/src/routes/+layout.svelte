<script lang="ts">
  import '@fontsource-variable/inter';
  import '@fontsource-variable/jetbrains-mono';
  import '../styles/app.scss';
  import { onMount } from 'svelte';
  import {
    loadConfig,
    initConfigWatcher,
    appState,
    getResolvedTheme,
    config,
    loadPresets,
    initPresetsWatcher
  } from '#lib/stores/config.svelte.ts';
  import { loadShortcuts, initShortcutWatcher } from '#lib/stores/shortcuts.svelte.ts';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import ToastContainer from '#lib/components/ToastContainer.svelte';
  import { addToast } from '#lib/stores/toast.svelte.ts';
  import { goto } from '$app/navigation';
  import CommandPalette from '#lib/components/CommandPalette.svelte';
  import { paletteState, registerCommand } from '#lib/stores/commands.svelte.ts';
  import { showErrorBanner } from '#lib/utils/errorBanner.ts';
  import { WINDOW_BACKGROUND } from '#lib/utils/windowBackground.ts';

  let { children } = $props();

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key.toLowerCase() === 'k' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      paletteState.isOpen = !paletteState.isOpen;
    }
  }

  async function applyThemeWindow(theme: 'light' | 'dark', isSystem: boolean) {
    try {
      if (!window.__TAURI_INTERNALS__?.metadata) return; // Prevent crash if Tauri is not fully initialized
      const appWindow = getCurrentWindow();
      if (isSystem) {
        await appWindow.setTheme(null);
      } else {
        await appWindow.setTheme(theme);
      }
      await appWindow.setBackgroundColor(WINDOW_BACKGROUND[theme]);
    } catch (e) {
      console.error(e);
    }
  }

  // Resolves after the page has painted a frame, so the window opens on the right theme.
  // The timeout keeps the window from staying hidden if frames don't fire while it is hidden.
  const PAINT_WAIT_TIMEOUT_MS = 150;
  const THEME_SWITCHING_CLASS = 'theme-switching';
  function waitForPaint(): Promise<void> {
    return new Promise((resolve) => {
      setTimeout(resolve, PAINT_WAIT_TIMEOUT_MS);
      requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
    });
  }

  onMount(() => {
    window.onerror = function (msg, url, lineNo, columnNo, error) {
      console.error('GLOBAL ERROR:', msg, error);
      showErrorBanner('ERROR', `${String(msg)} ${error?.stack ?? ''}`.trim());
      return false;
    };
    window.addEventListener('unhandledrejection', function (event) {
      console.error('UNHANDLED REJECTION:', event.reason);
      showErrorBanner('PROMISE ERROR', String(event.reason));
    });

    // The native surface paints before the page, so match it to the early-paint theme first.
    // A failed color call must not keep the window hidden.
    try {
      const appWindow = getCurrentWindow();
      const startTheme = document.documentElement.classList.contains('dark-mode')
        ? 'dark'
        : 'light';
      // The title bar follows Windows until a theme is set, so apply the remembered choice
      // before showing; 'system' (or nothing saved) hands control back to Windows.
      let saved: string | null = null;
      try {
        saved = localStorage.getItem('app-theme');
      } catch {
        // Storage can be unavailable; Windows decides then.
      }
      const savedTheme = saved === 'light' || saved === 'dark' ? saved : null;
      Promise.all([
        appWindow.setTheme(savedTheme),
        appWindow.setBackgroundColor(WINDOW_BACKGROUND[startTheme])
      ])
        .catch((e) => console.error('Failed to set window theme', e))
        .then(waitForPaint)
        .then(() => appWindow.show())
        .catch((e) => {
          console.error(e);
          addToast(`Failed to show window: ${e}`, 'error');
        });
    } catch (e) {
      console.error(e);
      addToast(`Failed to initialize window context: ${e}`, 'error');
    }

    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    appState.osTheme = mediaQuery.matches ? 'dark' : 'light';

    mediaQuery.addEventListener('change', (e) => {
      appState.osTheme = e.matches ? 'dark' : 'light';
    });

    // Do not await this, let it load in the background so the UI renders instantly
    Promise.all([loadConfig(), loadShortcuts(), loadPresets()])
      .catch((e) => {
        console.error('Failed to load Tauri stores (are plugins registered?):', e);
        addToast(`Failed to load saved settings: ${e}. Using defaults.`, 'warning');
      })
      .finally(() => {
        settingsSettled = true;
      });
  });

  // Until the saved settings have loaded, config.theme is only the default. Applying it would
  // flash the wrong theme and overwrite the remembered one, so the early-paint theme from
  // app.html stays in place until loading has finished (or failed).
  let settingsSettled = $state(false);

  $effect(() => {
    if (!settingsSettled) return;
    const themeToApply = getResolvedTheme();
    const isSystem = config.theme === 'system';

    // Colors would fade over 0.3 s while the native title bar flips at once, so switch without
    // transitions and restore them after the new colors have painted.
    document.documentElement.className = `${themeToApply === 'dark' ? 'dark-mode' : 'light-mode'} ${THEME_SWITCHING_CLASS}`;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => document.documentElement.classList.remove(THEME_SWITCHING_CLASS))
    );
    // Keep the early-paint colour in step with the theme, and remember the choice so the
    // next launch paints the right theme before the saved settings have loaded.
    document.documentElement.style.backgroundColor =
      WINDOW_BACKGROUND[themeToApply === 'dark' ? 'dark' : 'light'];
    try {
      localStorage.setItem('app-theme', config.theme);
    } catch {
      // Storage can be unavailable; the system theme is used then.
    }
    applyThemeWindow(themeToApply as 'light' | 'dark', isSystem);
  });

  initConfigWatcher();
  initShortcutWatcher();
  initPresetsWatcher();

  $effect(() => {
    registerCommand({
      id: 'go-home',
      label: 'Go to Dashboard',
      enabled: () => window.location.pathname !== '/',
      action: () => goto('/')
    });
    registerCommand({
      id: 'go-settings',
      label: 'Go to Settings',
      enabled: () => window.location.pathname !== '/settings',
      action: () => goto('/settings')
    });
    registerCommand({
      id: 'go-guide',
      label: 'Go to Guide',
      enabled: () => window.location.pathname !== '/guide',
      action: () => goto('/guide')
    });
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{@render children()}

<ToastContainer />
{#if paletteState.isOpen}
  <CommandPalette />
{/if}
