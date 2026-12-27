import { afterEach, describe, expect, it } from 'vitest';
import { ERROR_BANNER_CLASS, showErrorBanner } from './errorBanner';

describe('showErrorBanner', () => {
  afterEach(() => {
    document.body.innerHTML = '';
  });

  it('shows markup in the message as literal text', () => {
    const banner = showErrorBanner('PROMISE ERROR', '<b id="injected">boom</b>');

    expect(banner.textContent).toBe('PROMISE ERROR: <b id="injected">boom</b>');
    expect(document.getElementById('injected')).toBeNull();
    expect(banner.getAttribute('role')).toBe('alert');
  });

  it('keeps existing nodes and their listeners attached', () => {
    const button = document.createElement('button');
    let clicks = 0;
    button.addEventListener('click', () => {
      clicks += 1;
    });
    document.body.appendChild(button);

    showErrorBanner('ERROR', 'something failed');
    button.click();

    expect(document.body.contains(button)).toBe(true);
    expect(clicks).toBe(1);
    expect(document.querySelectorAll(`.${ERROR_BANNER_CLASS}`)).toHaveLength(1);
  });
});
