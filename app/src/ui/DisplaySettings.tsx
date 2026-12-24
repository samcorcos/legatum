import { chooseMap, gpuSupported, previewEnabled, useMapDisplay } from '../platform/mapDisplay';
import { feel } from '../feel';
import { fullscreenSupported, installApp, runningInstalled, setFullscreen, useDisplay } from '../platform/display';

/**
 * Full screen, and installing the game as an app with its own window. Each row shows only where the browser
 * can do it (platform/display.ts), so the dialog never offers a control that does nothing.
 */
export function DisplaySettings() {
  const fullscreen = useDisplay((s) => s.fullscreen);
  const canInstall = useDisplay((s) => s.installPrompt !== null);
  const canFullscreen = fullscreenSupported();
  const { desktop, enabled, failed } = useMapDisplay();
  const showMap = previewEnabled && desktop;
  if (!showMap && !canFullscreen && !(canInstall && !runningInstalled())) return null;
  const set = (on: boolean) => { feel.select(); void setFullscreen(on); };
  return <>
    {showMap && <>
      <div className="settings-row">
        <span id="map-view-label" className="lbl">Map view</span>
        <div className="seg small map-view" role="group" aria-labelledby="map-view-label"
          aria-describedby={gpuSupported ? undefined : 'map-view-support'}>
          {[false, true].map(on => <button type="button" key={String(on)} aria-pressed={enabled === on}
            className={enabled === on ? 'on' : ''} disabled={on && !gpuSupported}
            onClick={() => { feel.select(); chooseMap(on ? '3d' : '2d'); }}>{on ? '3D' : '2D'}</button>)}
        </div>
      </div>
      {!gpuSupported ? <p id="map-view-support">3D requires a browser with WebGPU.</p>
        : failed && <p role="status">3D stopped. You can keep playing in 2D, or choose 3D to try again.</p>}
    </>}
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
