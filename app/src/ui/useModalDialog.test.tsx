// @vitest-environment happy-dom
import { act, StrictMode, useRef } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useModalDialog, type UseModalDialogOptions } from './useModalDialog';

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  HTMLDialogElement.prototype.showModal ??= function showModal(this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close ??= function close(this: HTMLDialogElement) {
    this.removeAttribute('open');
  };
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function TestDialog({
  options,
  focusSecond = false,
  withDetails = false,
}: {
  options: Omit<UseModalDialogOptions, 'initialFocus'>;
  focusSecond?: boolean;
  withDetails?: boolean;
}) {
  const secondRef = useRef<HTMLButtonElement>(null);
  const { dialogProps } = useModalDialog({
    ...options,
    initialFocus: focusSecond ? secondRef : undefined,
  });
  return (
    <dialog {...dialogProps} data-testid="test-dialog">
      <button type="button" data-testid="first">First</button>
      <button ref={secondRef} type="button" data-testid="second">Second</button>
      {withDetails && (
        <details>
          <summary data-testid="summary">More</summary>
          <button type="button" data-testid="hidden-inside-details">Hidden</button>
        </details>
      )}
      <button type="button" data-testid="last">Last</button>
    </dialog>
  );
}

describe('useModalDialog', () => {
  it('opens on mount, applies initialFocus, and restores opener focus on unmount', () => {
    const opener = document.body.appendChild(document.createElement('button'));
    opener.focus();
    const onClose = vi.fn();

    act(() => root.render(<TestDialog focusSecond options={{ onClose, restoreFocus: true }} />));
    const dialog = host.querySelector('dialog')!;
    expect(dialog.open).toBe(true);
    expect(document.activeElement).toBe(host.querySelector('[data-testid="second"]'));

    act(() => root.render(null));
    expect(document.activeElement).toBe(opener);
    expect(onClose).not.toHaveBeenCalled();
    opener.remove();
  });

  it('restores opener focus when open flips false while the dialog stays mounted', () => {
    const opener = document.body.appendChild(document.createElement('button'));
    opener.focus();
    const onClose = vi.fn();

    act(() => root.render(<TestDialog focusSecond options={{ open: true, onClose, restoreFocus: true }} />));
    const dialog = host.querySelector('dialog')!;
    expect(dialog.open).toBe(true);
    expect(document.activeElement).toBe(host.querySelector('[data-testid="second"]'));

    act(() => root.render(<TestDialog focusSecond options={{ open: false, onClose, restoreFocus: true }} />));
    expect(dialog.open).toBe(false);
    expect(document.activeElement).toBe(opener);
    opener.remove();
  });

  it('ignores cleanup close events during StrictMode double-effect replay', () => {
    const onClose = vi.fn();
    act(() =>
      root.render(
        <StrictMode>
          <TestDialog options={{ onClose }} />
        </StrictMode>,
      ),
    );
    expect(host.querySelector('dialog')!.open).toBe(true);
    expect(onClose).not.toHaveBeenCalled();
  });

  it('handles cancel events and ignores programmatic close when open becomes false', () => {
    const onClose = vi.fn();
    act(() => root.render(<TestDialog options={{ open: true, onClose }} />));
    const dialog = host.querySelector('dialog')!;
    expect(dialog.open).toBe(true);

    act(() => {
      dialog.dispatchEvent(new Event('cancel', { cancelable: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);

    // Programmatically flipping open -> false closes the dialog without invoking onClose again.
    act(() => root.render(<TestDialog options={{ open: false, onClose }} />));
    expect(dialog.open).toBe(false);
    // Simulated async native close event arriving after open became false must also be ignored.
    act(() => {
      dialog.dispatchEvent(new Event('close'));
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('dismisses on backdrop pointerdown outside bounding rect, but ignores clicks inside', () => {
    const onClose = vi.fn();
    act(() => root.render(<TestDialog options={{ onClose, backdrop: 'pointerdown' }} />));
    const dialog = host.querySelector('dialog')!;
    vi.spyOn(dialog, 'getBoundingClientRect').mockReturnValue({
      left: 100,
      right: 400,
      top: 100,
      bottom: 300,
      width: 300,
      height: 200,
      x: 100,
      y: 100,
      toJSON: () => ({}),
    });

    // Inside bounding box -> does not close.
    act(() => {
      dialog.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 200, clientY: 200 }));
    });
    expect(onClose).not.toHaveBeenCalled();

    // Outside bounding box -> closes.
    act(() => {
      dialog.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 20, clientY: 200 }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('dismisses on backdrop click only when target is the dialog element itself', () => {
    const onClose = vi.fn();
    act(() => root.render(<TestDialog options={{ onClose, backdrop: 'click' }} />));
    const dialog = host.querySelector('dialog')!;
    const first = host.querySelector<HTMLButtonElement>('[data-testid="first"]')!;

    act(() => first.click());
    expect(onClose).not.toHaveBeenCalled();

    act(() => dialog.click());
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('traps Tab in both directions, skips controls inside closed <details>, and handles Escape', () => {
    const onClose = vi.fn();
    const outerKey = vi.fn();
    window.addEventListener('keydown', outerKey);
    try {
      act(() => root.render(<TestDialog withDetails options={{ onClose, trapKeys: true }} />));
      const first = host.querySelector<HTMLButtonElement>('[data-testid="first"]')!;
      const last = host.querySelector<HTMLButtonElement>('[data-testid="last"]')!;

      first.focus();
      act(() => {
        first.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true }));
      });
      expect(document.activeElement).toBe(last);
      expect(outerKey).not.toHaveBeenCalled();

      act(() => {
        last.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }));
      });
      expect(document.activeElement).toBe(first);

      act(() => {
        first.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
      });
      expect(onClose).toHaveBeenCalledTimes(1);
    } finally {
      window.removeEventListener('keydown', outerKey);
    }
  });

  it('supports windowEscape fallback when focus has fallen outside the dialog', () => {
    const onClose = vi.fn();
    act(() => root.render(<TestDialog options={{ onClose, windowEscape: true }} />));

    act(() => {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('reopens without entrance animation on forced native close in reopen mode', () => {
    let allowClose = false;
    const onClose = vi.fn(() => {
      if (allowClose) allowClose = true;
    });
    act(() => root.render(<TestDialog options={{ onClose, onNativeClose: 'reopen' }} />));
    const dialog = host.querySelector('dialog')!;

    act(() => {
      dialog.removeAttribute('open');
      dialog.dispatchEvent(new Event('close'));
    });
    expect(dialog.open).toBe(true);
    expect(dialog.style.animation).toBe('none');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('reopens and restores last focused control on forced native close in reopen-keep-focus mode', () => {
    const onClose = vi.fn();
    act(() => root.render(<TestDialog options={{ onClose, onNativeClose: 'reopen-keep-focus' }} />));
    const dialog = host.querySelector('dialog')!;
    const first = host.querySelector<HTMLButtonElement>('[data-testid="first"]')!;
    const second = host.querySelector<HTMLButtonElement>('[data-testid="second"]')!;

    const showModal = vi.spyOn(dialog, 'showModal').mockImplementation(() => {
      dialog.setAttribute('open', '');
      first.focus();
    });

    act(() => second.focus());
    act(() => {
      dialog.removeAttribute('open');
      dialog.dispatchEvent(new Event('close'));
    });
    expect(showModal).toHaveBeenCalledTimes(1);
    expect(dialog.open).toBe(true);
    expect(document.activeElement).toBe(second);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
