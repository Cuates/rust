/** Test id and class used to find banners in the DOM. */
export const ERROR_BANNER_CLASS = 'global-error-banner';

const BANNER_STYLE = {
  position: 'fixed',
  top: '0',
  left: '0',
  right: '0',
  zIndex: '9999',
  background: '#b91c1c',
  color: '#ffffff',
  padding: '10px',
  fontSize: '14px',
  whiteSpace: 'pre-wrap'
} as const;

/**
 * Show an error banner without touching existing nodes. The text is set with
 * `textContent`, so markup in an error message is displayed literally and the
 * app's rendered tree and event listeners stay attached.
 */
export function showErrorBanner(label: string, detail: string): HTMLElement {
  const banner = document.createElement('div');
  banner.className = ERROR_BANNER_CLASS;
  banner.setAttribute('role', 'alert');
  Object.assign(banner.style, BANNER_STYLE);
  banner.textContent = `${label}: ${detail}`;
  document.body.appendChild(banner);
  return banner;
}
