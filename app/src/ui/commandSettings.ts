import { feel, useCombatFx, useHaptics, useSound } from '../feel';
import { hapticsAvailable } from '../feel/haptics';
import { fullscreenSupported, installApp, runningInstalled, setFullscreen, useDisplay } from '../platform/display';
import { chooseMap, chooseQuality, chooseUnitSquads, gpuSupported, previewEnabled, useMapDisplay } from '../platform/mapDisplay';
import { useAdvisor } from './advisorModel';
import { ASK_URL, useAskClaude } from './ask/askClaude';
import type { Destination } from './commandDestinations';
import { useReducedMotion } from './useReducedMotion';

/** The Settings dialog's switches, each shown only where the dialog shows it. Volumes stay in the dialog. */
export function useSettingRows(openSettings: () => void): Destination[] {
  const advisor = useAdvisor();
  const claude = useAskClaude();
  const haptics = useHaptics();
  const sound = useSound();
  const animations = useCombatFx();
  const reduced = useReducedMotion();
  const map = useMapDisplay();
  const display = useDisplay();
  // The bar stays open on a switch, so its row shows the new state.
  const toggle = (name: string, aliases: string, on: boolean, set: (on: boolean) => void): Destination => ({
    name, label: (on ? 'Turn off ' : 'Turn on ') + name, detail: 'Settings · ' + (on ? 'On' : 'Off'), aliases: aliases + ' turn on turn off toggle',
    stays: true, go: () => set(!on),
  });
  // A switch that can't work here opens Settings, which says why.
  const blocked = (label: string, aliases: string): Destination => ({ label, detail: 'Settings', aliases, go: openSettings });
  const rows: Destination[] = [];
  if (previewEnabled) {
    const aliases = '3d 2d map view graphics toggle';
    rows.push(gpuSupported ? {
      label: map.enabled ? 'Switch to the 2D map' : 'Switch to the 3D map', detail: 'Settings · Map view', aliases,
      go: () => { feel.select(); chooseMap(map.enabled ? '2d' : '3d'); },
    } : blocked('Map view', aliases));
  }
  if (gpuSupported && map.enabled) {
    const next = map.quality === 'high' ? 'low' : 'high';
    rows.push({
      label: 'Set graphics quality to ' + next, detail: 'Settings · 3D map', aliases: 'performance graphics quality speed detail',
      go: () => { feel.select(); chooseQuality(next); },
    });
    rows.push(toggle('3D unit squads (Beta)', 'squads formations beta 3d units figures', map.unitSquads, (on) => { feel.select(); chooseUnitSquads(on); }));
  }
  rows.push(
    // Turning him off takes a visit to Settings (Sam, 2027-01-01, #5279); hearing less, or having him back, is one press.
    ...(advisor.enabled ? [toggle('only important tips for this game', 'advisor hints tutorial quiet minimize fewer', advisor.importantOnly, advisor.setImportantOnly), blocked('Advisor settings', 'advisor hints tips tutorial')]
      : [toggle('the advisor for this game', 'advisor hints tips tutorial', false, advisor.setEnabled)]),
    toggle('sound', 'audio mute unmute', !sound.muted, (on) => sound.update({ muted: !on })),
    reduced ? blocked('Map animations', 'motion combat')
      : toggle('map animations', 'motion combat', animations.enabled, (enabled) => animations.update({ enabled })));
  // Off is one press; on goes through Settings, which says what is sent.
  if (ASK_URL) {
    const aliases = 'ask question ai anthropic privacy';
    rows.push(claude.allowed ? toggle('Claude’s answers', aliases, true, claude.allow) : { ...blocked('Claude’s answers', aliases + ' turn on'), ...(claude.unsaved === 'no' && { detail: 'Settings · Off until you close this page' }) });
  }
  if (hapticsAvailable()) rows.push(toggle('haptics', 'vibration', haptics.enabled, haptics.setEnabled));
  if (fullscreenSupported()) rows.push(toggle('full screen', 'fullscreen window', display.fullscreen, (on) => { feel.select(); void setFullscreen(on); }));
  if (display.installPrompt && !runningInstalled()) rows.push({
    label: 'Install Legatum', detail: 'Settings · Play in its own window', aliases: 'app', go: () => { feel.select(); void installApp(); },
  });
  return rows;
}
