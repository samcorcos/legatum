import {
  useEffect,
  useLayoutEffect,
  useRef,
  type DialogHTMLAttributes,
  type FocusEvent,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type RefObject,
  type SyntheticEvent,
} from 'react';
import { closeTips } from './Tip';

const DEFAULT_TAB_STOPS =
  'button:not(:disabled):not([tabindex="-1"]), input:not(:disabled):not([tabindex="-1"]), select:not(:disabled):not([tabindex="-1"]), a[href]:not([tabindex="-1"]), summary:not([tabindex="-1"]), [tabindex="0"]';

/** Excludes elements inside hidden/inert ancestors or closed <details> (except their own top summary). */
export function isDialogTabStopVisible(el: HTMLElement): boolean {
  if (el.closest('[hidden], [inert]')) return false;
  const shut = el.closest('details:not([open])');
  return !shut || (el.tagName === 'SUMMARY' && el.parentElement === shut && !shut.parentElement?.closest('details:not([open])'));
}

const openModal = (el: HTMLDialogElement) => {
  if (typeof el.showModal === 'function') { if (!el.open) el.showModal(); } else el.setAttribute('open', '');
};
const closeModal = (el: HTMLDialogElement) => {
  if (typeof el.close === 'function') { if (el.open) el.close(); } else el.removeAttribute('open');
};

export interface DialogTrapKeysOptions {
  /** Handle Escape inside onKeyDown (default true). Set false when onCancel or a custom handler owns Escape. */
  escape?: boolean;
  tabFilter?: (el: HTMLElement) => boolean;
  /** Runs after stopPropagation(), before built-in Escape/Tab handling. Return true to skip built-in handling. */
  onKeyDown?: (e: KeyboardEvent<HTMLDialogElement>) => boolean | void;
}

export interface UseModalDialogOptions {
  open?: boolean;
  onClose: () => void;
  /** Optional key that re-runs modal setup (initialFocus/onOpen) when content swaps while open. */
  reopenKey?: unknown;
  initialFocus?: RefObject<HTMLElement | null>;
  restoreFocus?: boolean;
  onOpen?: (el: HTMLDialogElement) => void;
  /** Backdrop dismissal: `'pointerdown'` checks outside bounding rect; `'click'` checks `target === currentTarget`. */
  backdrop?: 'pointerdown' | 'click';
  /** Native browser `close` handling (ignored during React cleanup): `'close'` | `'reopen'` | `'reopen-keep-focus'`. */
  onNativeClose?: 'close' | 'reopen' | 'reopen-keep-focus';
  /** Also close on window Escape when focus has fallen outside the open dialog. */
  windowEscape?: boolean;
  /** Stop game-shortcut propagation and wrap Tab inside the dialog. */
  trapKeys?: boolean | DialogTrapKeysOptions;
  onCancel?: (e: SyntheticEvent<HTMLDialogElement>) => void;
}

export type ModalDialogProps = DialogHTMLAttributes<HTMLDialogElement> & { ref: RefObject<HTMLDialogElement | null> };

/** Shared lifecycle for native modal `<dialog>` elements: showModal/close, focus, backdrop, and keyboard trapping. */
export function useModalDialog(options: UseModalDialogOptions): { ref: RefObject<HTMLDialogElement | null>; dialogProps: ModalDialogProps } {
  const { open = true, reopenKey, backdrop, onNativeClose = 'close', windowEscape = false, trapKeys } = options;
  const ref = useRef<HTMLDialogElement>(null);
  const closing = useRef(false);
  const focusedRef = useRef<HTMLElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const opts = useRef(options);
  opts.current = options;

  useLayoutEffect(() => {
    const el = ref.current;
    if (!open) {
      // Run after commitMutationEffects / resetAfterCommit so React's selection restoration cannot
      // pull focus back into a still-mounted closed <dialog> (e.g. in happy-dom or exit transitions).
      const opener = openerRef.current;
      openerRef.current = null;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
      return;
    }
    if (!el) return;
    const { restoreFocus, initialFocus, onOpen } = opts.current;
    const opener = restoreFocus && document.activeElement instanceof HTMLElement ? document.activeElement : null;
    openerRef.current = opener;
    closeTips();
    openModal(el);
    initialFocus?.current?.focus({ preventScroll: true });
    onOpen?.(el);
    return () => {
      // Cleanup (including StrictMode replay) is not a user dismissal.
      closing.current = true;
      closeModal(el);
      closing.current = false;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, [open, reopenKey]);

  useEffect(() => {
    if (!open || !windowEscape) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || ref.current?.contains(e.target as Node)) return;
      e.preventDefault();
      opts.current.onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, windowEscape]);

  const handleCancel = (e: SyntheticEvent<HTMLDialogElement>) => {
    if (opts.current.onCancel) return opts.current.onCancel(e);
    e.preventDefault();
    opts.current.onClose();
  };

  const handleClose = (e: SyntheticEvent<HTMLDialogElement>) => {
    if (closing.current || !(opts.current.open ?? true) || e.currentTarget.open) return;
    if (onNativeClose === 'reopen') {
      e.currentTarget.style.animation = 'none';
      openModal(e.currentTarget);
    } else if (onNativeClose === 'reopen-keep-focus') {
      const had = focusedRef.current;
      openModal(e.currentTarget);
      // A control that is disabled by now can't take focus: clear Back so nothing steals it.
      (document.activeElement as HTMLElement | null)?.blur();
      had?.focus({ preventScroll: true });
      focusedRef.current = had;
    }
    opts.current.onClose();
  };

  const handlePointerDown = (e: PointerEvent<HTMLDialogElement>) => {
    if (e.target !== e.currentTarget) return;
    const r = e.currentTarget.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) opts.current.onClose();
  };

  const handleClick = (e: MouseEvent<HTMLDialogElement>) => {
    if (e.target === e.currentTarget) opts.current.onClose();
  };

  const handleFocus = (e: FocusEvent<HTMLDialogElement>) => {
    focusedRef.current = e.target as HTMLElement;
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDialogElement>) => {
    e.stopPropagation();
    const cfg = typeof opts.current.trapKeys === 'object' ? opts.current.trapKeys : undefined;
    if (cfg?.onKeyDown?.(e) === true) return;
    if (cfg?.escape !== false && e.key === 'Escape') { e.preventDefault(); opts.current.onClose(); return; }
    if (e.key !== 'Tab') return;
    const stops = [...e.currentTarget.querySelectorAll<HTMLElement>(DEFAULT_TAB_STOPS)].filter(cfg?.tabFilter ?? isDialogTabStopVisible);
    const first = stops[0], last = stops.at(-1);
    if (!first || !last) return;
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  };

  const dialogProps: ModalDialogProps = {
    ref,
    onCancel: handleCancel,
    onClose: handleClose,
    ...(backdrop === 'pointerdown' ? { onPointerDown: handlePointerDown } : {}),
    ...(backdrop === 'click' ? { onClick: handleClick } : {}),
    ...(onNativeClose === 'reopen-keep-focus' ? { onFocus: handleFocus } : {}),
    ...(trapKeys ? { onKeyDown: handleKeyDown } : {}),
  };

  return { ref, dialogProps };
}
