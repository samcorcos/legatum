import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { advisorOrders } from '../automation';
import { itemKey } from '../data';
import { useCombatFx } from '../feel';
import { useGame } from '../store';
import { loadedWasmModule, loadWasmModule } from '../wasmClient';
import { AdvisorRing, targetElement } from './Advisor';
import { useAdvisor } from './advisorModel';
import { usePhoneLayout } from './usePhoneLayout';

/** The city a phone's "Next: Build" just opened, until the selection moves on. */
export const usePhoneNextBuild = create<{ city: number | null }>(() => ({ city: null }));

/** Called after the phone's Next has acted: remember the city it opened, if it opened one. */
export function notePhoneNext(): void {
  const selection = useGame.getState().selection;
  usePhoneNextBuild.setState({ city: selection?.kind === 'city' ? selection.id : null });
}

/**
 * A phone's "Next: Build" lands on the build the advisor would pick: the same gilt ring, scrolled into view in the
 * sheet, as the advisor's own Build step. An active lesson for this city supplies its own ring.
 * Both paths position the whole build card, including Queue and Buy.
 */
export function PhoneNextBuildRing() {
  const phone = usePhoneLayout();
  const city = usePhoneNextBuild((s) => s.city);
  const selection = useGame((s) => s.selection);
  const view = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]);
  const showing = useAdvisor((s) => s.showing);
  // The ring is the advisor's: off when the advisor is off or silent (paused, the Guide, a takeover, a celebration).
  const quiet = useAdvisor((s) => s.quiet || !s.enabled);
  const animationsOn = useCombatFx((s) => s.enabled);
  const [, planned] = useState(0);
  const here = city !== null && selection?.kind === 'city' && selection.id === city;
  useEffect(() => { if (city !== null && !here) usePhoneNextBuild.setState({ city: null }); }, [city, here]);
  useEffect(() => {
    if (!here || loadedWasmModule()) return;
    let live = true;
    void loadWasmModule().then(() => { if (live) planned((n) => n + 1); }).catch(() => { /* No ring without the plan. */ });
    return () => { live = false; };
  }, [here]);
  const key = (() => {
    if (!phone || !here || (showing && showing !== `city:${city}`) || quiet || !view) return null;
    const c = view.cities.find((x) => x.id === city);
    const d = c?.detail;
    if (!c || !d || c.owner !== view.me || d.producing || d.production_queue?.length) return null;
    if ((orders ?? []).some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === c.id)) return null;
    const pick = advisorOrders(view)?.find((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === c.id);
    const item = pick?.type === 'SetProduction' ? pick.item : pick?.type === 'SetProductionQueue' ? pick.queue[0] : undefined;
    return item ? itemKey(item) : null;
  })();
  // The recommended card opens whole just under the sheet's pinned head (its Queue and Buy row too), with the cards
  // after it below: the ring's own reveal would leave it at the sheet's bottom edge.
  useEffect(() => {
    if (!key) return;
    const place = () => {
      const button = targetElement({ kind: 'control', name: 'build', value: key });
      const card = button?.closest<HTMLElement>('.production-choice') ?? button;
      const sheet = card?.closest<HTMLElement>('.phone-sheet-body');
      if (!card || !sheet || card.closest('.prod-picker-row:not([open])')) return;
      const head = sheet.querySelector<HTMLElement>('.cp-head');
      const edge = head && getComputedStyle(head).position === 'sticky' ? head.getBoundingClientRect().bottom : sheet.getBoundingClientRect().top;
      // A first card in its section brings its heading ("Units") with it, clear of the pinned head's rule.
      const heading = [...sheet.querySelectorAll<HTMLElement>('.cp-sub')].reverse()
        .find((h) => h.getBoundingClientRect().bottom <= card.getBoundingClientRect().top + 1);
      const gap = heading ? card.getBoundingClientRect().top - heading.getBoundingClientRect().bottom : Infinity;
      const top = heading && gap < 24 ? heading.getBoundingClientRect().top - 6 : card.getBoundingClientRect().top;
      const delta = top - edge - 8;
      if (Math.abs(delta) >= 1) sheet.scrollTop += delta;
    };
    const timers = [200, 650].map((ms) => window.setTimeout(place, ms));
    return () => timers.forEach((t) => window.clearTimeout(t));
  }, [key]);
  if (!key || showing) return null;
  return <AdvisorRing target={{ kind: 'control', name: 'build', value: key }} still={!animationsOn} />;
}
