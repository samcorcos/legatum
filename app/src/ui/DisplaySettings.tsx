import { chooseMap, chooseQuality, chooseUnitSquads, gpuSupported, previewEnabled, useMapDisplay } from '../platform/mapDisplay';
import { feel } from '../feel';
import { inDesktopApp } from '../platform/app';
import { fullscreenSupported, installApp, runningInstalled, setFullscreen, useDisplay } from '../platform/display';

/**
 * Full screen, and installing the game as an app with its own window. Each row shows only where the browser
 * can do it (platform/display.ts), so the dialog never offers a control that does nothing.
 */
export function DisplaySettings() {
  const fullscreen = useDisplay((s) => s.fullscreen);
  const canInstall = useDisplay((s) => s.installPrompt !== null);
  const canFullscreen = fullscreenSupported();
  const { enabled, failed, quality, unitSquads } = useMapDisplay();
  if (!previewEnabled && !canFullscreen && !(canInstall && !runningInstalled())) return null;
  const set = (on: boolean) => { feel.select(); void setFullscreen(on); };
  return <>
    {previewEnabled && <div className="settings-row map-view-row">
      <span id="map-view-label" className="lbl">Map view</span>
      <div className="seg small" role="group" aria-labelledby="map-view-label"
        aria-describedby={gpuSupported ? undefined : 'map-view-support'}>
        {[false, true].map(on => <button type="button" key={String(on)} aria-pressed={enabled === on}
          className={enabled === on ? 'on' : ''} disabled={on && !gpuSupported}
          onClick={() => { feel.select(); chooseMap(on ? '3d' : '2d'); }}>{on ? '3D' : '2D'}</button>)}
      </div>
      {!gpuSupported ? <p id="map-view-support">This {inDesktopApp() ? 'computer' : 'browser'} cannot show the 3D map.</p>
        : failed && <p role="status">{failed === 'start' ? "The 3D map couldn't start. Choose 3D to try again."
          : 'The 3D map stopped. Choose 3D to try again.'}</p>}
    </div>}
    {gpuSupported && enabled && <div className="settings-row map-view-row">
      <span id="graphics-quality-label" className="lbl">Graphics quality</span>
      <div className="seg small" role="group" aria-labelledby="graphics-quality-label" aria-describedby="graphics-quality-help">
        {(['high', 'low'] as const).map(level => <button type="button" key={level} aria-pressed={quality === level}
          className={quality === level ? 'on' : ''} onClick={() => { feel.select(); chooseQuality(level); }}>
          {level === 'high' ? 'High' : 'Low'}
        </button>)}
      </div>
      <p id="graphics-quality-help">Choose Low if the map runs slowly. It shows less detail.</p>
    </div>}
    {gpuSupported && enabled && <div className="settings-row map-view-row">
      <span id="unit-squads-label" className="lbl">3D unit squads <span className="settings-beta-tag">Beta</span></span>
      <div className="seg small" role="group" aria-labelledby="unit-squads-label" aria-describedby="unit-squads-help">
        {[true, false].map(on => <button type="button" key={String(on)} aria-pressed={unitSquads === on}
          className={unitSquads === on ? 'on' : ''} onClick={() => { feel.select(); chooseUnitSquads(on); }}>
          {on ? 'On' : 'Off'}
        </button>)}
      </div>
      <p id="unit-squads-help">Show soldiers and riders as small squads instead of single figures. A squad has fewer figures when the unit is hurt.</p>
    </div>}
    {canFullscreen && <div className="settings-row">
      <span id="full-screen-label" className="lbl">Full screen</span>
      <div className="seg small" role="group" aria-labelledby="full-screen-label">
        <button type="button" className={fullscreen ? 'on' : ''} aria-pressed={fullscreen} onClick={() => set(true)}>On</button>
        <button type="button" className={fullscreen ? '' : 'on'} aria-pressed={!fullscreen} onClick={() => set(false)}>Off</button>
      </div>
    </div>}
    {canInstall && !runningInstalled() && <div className="settings-row">
      <span className="lbl">Play in its own window</span>
      <button type="button" className="btn" onClick={() => { feel.select(); void installApp(); }}>Install Legatum</button>
    </div>}
  </>;
}
