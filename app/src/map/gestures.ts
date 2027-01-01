import type { Area } from './wholeMap';
import { panned, worldToScreen, zoomed, type Camera, type Point, type Size, type Table } from './view';

export type { Point } from './view';
export const MIN_ZOOM = 0.28;
/** Lower zoom floor used when fitting an entire large map into a viewport. */
export const FIT_MIN_ZOOM = 0.12;
export const MAX_ZOOM = 2.4;
/** Desktop inspection is available only on a presented interactive 3D map. */
export const INSPECTION_ZOOM = 4.8;
export const LONG_PRESS_MS = 550;

export type WorldBounds = { minX: number; maxX: number; minY: number; maxY: number };

/** Compute a camera that fits the entire world bounds inside `area` of the screen (all of it by default) with padding, as the 3D `table` stands if it is on screen. */
export function fitWorldCamera(bounds: WorldBounds, size: Size, padding = 24, table?: Table, area: Area = { left: 0, top: 0, right: size.w, bottom: size.h }): Camera {
  const worldW = Math.max(1, bounds.maxX - bounds.minX);
  const worldH = Math.max(1, bounds.maxY - bounds.minY);
  const availW = Math.max(1, area.right - area.left - padding * 2);
  const availH = Math.max(1, area.bottom - area.top - padding * 2);
  const fit = Math.min(availW / worldW, availH / worldH);
  const zoom = Math.max(FIT_MIN_ZOOM, Math.min(MAX_ZOOM, fit));
  const to = { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
  const flat = {
    x: (bounds.minX + bounds.maxX) / 2 - (to.x - size.w / 2) / zoom,
    y: (bounds.minY + bounds.maxY) / 2 - (to.y - size.h / 2) / zoom,
    zoom,
  };
  return table ? fitTable({ ...flat, table }, bounds, size, availW, availH, to) : flat;
}

/** A leaned table narrows with distance, so the view that holds its four corners is found in steps, each closer than the last. */
function fitTable(cam: Camera, b: WorldBounds, size: Size, availW: number, availH: number, to: Point): Camera {
  const corners = [[b.minX, b.minY], [b.maxX, b.minY], [b.minX, b.maxY], [b.maxX, b.maxY]] as const;
  for (let step = 0; step < 12; step++) {
    const at = corners.map(([x, y]) => worldToScreen(cam, size.w, size.h, x, y));
    const xs = at.map((p) => p.x), ys = at.map((p) => p.y);
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const by = Math.max(0.5, Math.min(2, availW / (right - left), availH / (bottom - top)));
    const middle = { x: Math.max(0, Math.min(size.w, (left + right) / 2)), y: Math.max(0, Math.min(size.h, (top + bottom) / 2)) };
    const zoom = Math.max(FIT_MIN_ZOOM, Math.min(MAX_ZOOM, cam.zoom * by));
    if (Math.abs(zoom / cam.zoom - 1) < 0.002 && Math.hypot(middle.x - to.x, middle.y - to.y) < 0.5) break;
    cam = { ...cam, ...panned(cam, size, middle, to), zoom };
  }
  return cam;
}

/** Keep `c` on the world, moving it in place. */
export function clampCamera(c: Camera, b: WorldBounds, { w, h }: Size) {
  if (c.table) {
    // The middle of the screen stays on the land: a leaned view already sees past it.
    c.x = Math.max(b.minX, Math.min(b.maxX, c.x));
    c.y = Math.max(b.minY, Math.min(b.maxY, c.y));
    return;
  }
  const halfW = w / 2 / c.zoom;
  const halfH = h / 2 / c.zoom;
  const clamp = (v: number, lo: number, hi: number) => (lo > hi ? (lo + hi) / 2 : Math.max(lo, Math.min(hi, v)));
  // Allow panning a bit past the edge so edge tiles can be centered under panels.
  c.x = clamp(c.x, b.minX - halfW * 0.6 + 40, b.maxX + halfW * 0.6 - 40);
  c.y = clamp(c.y, b.minY - halfH * 0.6 + 40, b.maxY + halfH * 0.6 - 40);
}

/** Keep the world point under `from` anchored under `to`, including at the zoom limits. */
export function zoomCamera(camera: Camera, size: Size, from: Point, to: Point, factor: number, minZoom = MIN_ZOOM, maxZoom = MAX_ZOOM): Camera {
  const zoom = Math.max(minZoom, Math.min(maxZoom, camera.zoom * factor));
  return { ...camera, zoom, ...zoomed(camera, size, from, to, zoom) };
}

type Contact = { id: number; point: Point; origin: Point; kind: string; button: number; pathDrag: boolean };
export type Gesture = {
  contacts: Contact[];
  phase: 'pending' | 'pan' | 'path' | 'pinch' | 'held';
  pinch?: { camera: Camera; midpoint: Point; distance: number };
};
export type GestureEvent =
  | { type: 'down'; id: number; point: Point; kind: string; button: number; pathDrag: boolean }
  | { type: 'move' | 'up'; id: number; point: Point }
  | { type: 'cancel'; id: number }
  | { type: 'hold' };
type Intent = { type: 'tap' | 'path' | 'context'; point: Point; kind: string };
export const emptyGesture = (): Gesture => ({ contacts: [], phase: 'pending' });
const gap = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const midpoint = (a: Point, b: Point): Point => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

/** Pointer bookkeeping is independent of React, hex selection and orders. Cancellation never commits. */
export function gestureStep(state: Gesture, event: GestureEvent, camera: Camera, size: Size, minZoom = MIN_ZOOM, maxZoom = MAX_ZOOM): { state: Gesture; camera: Camera; intent?: Intent } {
  if (event.type === 'down') {
    const contact = { ...event, origin: event.point };
    const contacts = [...state.contacts.filter((p) => p.id !== event.id), contact];
    if (contacts.length === 1) return { state: { contacts, phase: 'pending' }, camera };
    if (contacts.length === 2) {
      const [a, b] = contacts.map((p) => p.point);
      return { state: { contacts, phase: 'pinch', pinch: { camera: { ...camera }, midpoint: midpoint(a, b), distance: Math.max(1, gap(a, b)) } }, camera };
    }
    return { state: { ...state, contacts }, camera };
  }
  const first = state.contacts[0];
  if (event.type === 'hold') {
    if (state.phase !== 'pending' || state.contacts.length !== 1 || first.kind === 'mouse' || first.button !== 0) return { state, camera };
    return { state: { ...state, phase: 'held' }, camera, intent: { type: 'context', point: first.point, kind: first.kind } };
  }
  const contact = state.contacts.find((p) => p.id === event.id);
  if (!contact) return { state, camera };
  if (event.type === 'cancel') {
    // Keep other captured fingers inert until lifted, even when a third finger interrupted a pinch.
    const contacts = state.contacts.filter((p) => p.id !== event.id);
    return { state: contacts.length ? { contacts, phase: 'held' } : emptyGesture(), camera };
  }
  let next = { ...state, contacts: state.contacts.map((p) => p.id === event.id ? { ...p, point: event.point } : p) };
  if (state.phase === 'pinch' && state.pinch && next.contacts.length >= 2) {
    const [a, b] = next.contacts.map((p) => p.point);
    camera = zoomCamera(state.pinch.camera, size, state.pinch.midpoint, midpoint(a, b), gap(a, b) / state.pinch.distance, minZoom, maxZoom);
  } else if (next.contacts.length === 1 && state.phase !== 'held') {
    if (state.phase === 'pending' && gap(contact.origin, event.point) > (contact.kind === 'mouse' ? 5 : 8)) {
      next.phase = contact.pathDrag && contact.kind === 'mouse' ? 'path' : 'pan';
    }
    if (next.phase === 'pan' && (contact.button === 0 || contact.button === 1)) {
      const from = state.phase === 'pending' ? contact.origin : contact.point;
      camera = { ...camera, ...panned(camera, size, from, event.point) };
    }
  }
  if (event.type !== 'up') return { state: next, camera };
  const intent: Intent | undefined = next.phase === 'pending' && contact.button === 0 ? { type: 'tap', point: event.point, kind: contact.kind }
    : next.phase === 'path' ? { type: 'path', point: event.point, kind: contact.kind } : undefined;
  next = { contacts: next.contacts.filter((p) => p.id !== event.id), phase: 'held' };
  return { state: next.contacts.length ? next : emptyGesture(), camera, intent };
}

/** Two clicks or taps this close in time, in ms, are one double click. */
export const DOUBLE_MS = 300;
export type Tap = { point: Point; time: number };
export function isDoubleTap(previous: Tap | null, next: Tap): boolean {
  return !!previous && next.time >= previous.time && next.time - previous.time <= DOUBLE_MS && gap(previous.point, next.point) <= 24;
}
