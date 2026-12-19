import { afterEach, expect, it, vi } from 'vitest';
import { inDesktopApp, inPackagedApp } from './app';
import { speechRecognitionSupported } from '../liveFeedback';
import { filmUrl } from '../celebrate/filmManifest';

afterEach(() => vi.unstubAllGlobals());

it('is the website in a plain browser', () => {
  vi.stubGlobal('window', {});
  expect(inDesktopApp()).toBe(false);
  expect(inPackagedApp()).toBe(false);
  expect(filmUrl('opening')).toMatch(/^https:\/\/cinematics\.playlegatum\.com\//);
});

it('knows the desktop app by its bridge, and plays the films packed inside it', () => {
  vi.stubGlobal('window', { legatumDesktop: { platform: 'win32' } });
  expect(inDesktopApp()).toBe(true);
  expect(inPackagedApp()).toBe(true);
  expect(filmUrl('opening')).toMatch(/^\/cinematics\/opening\/[a-f0-9]{64}\.mp4$/);
});

it('counts the iPhone app as packaged, but not as the desktop app', () => {
  vi.stubGlobal('window', { Capacitor: { isNativePlatform: () => true } });
  expect(inDesktopApp()).toBe(false);
  expect(inPackagedApp()).toBe(true);
});

it('offers no voice feedback in the desktop app, whose Chromium has no speech service', () => {
  const Ctor = function SpeechRecognition() {};
  vi.stubGlobal('window', { webkitSpeechRecognition: Ctor });
  expect(speechRecognitionSupported()).toBe(true);
  vi.stubGlobal('window', { webkitSpeechRecognition: Ctor, legatumDesktop: { platform: 'linux' } });
  expect(speechRecognitionSupported()).toBe(false);
});
