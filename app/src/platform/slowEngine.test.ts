import { afterEach, describe, expect, it } from 'vitest';
import { engineRunsSlow, isAppleWebKit, resetEngineSpeedCheck, settingsAppName, slowEngineNotice } from './slowEngine';

/** A clock that advances by the next step on every second read (the end of each timing). */
function clock(...steps: number[]) {
  let t = 0, reads = 0, i = 0;
  return () => (reads++ % 2 === 0 ? t : (t += steps[Math.min(i++, steps.length - 1)]));
}

const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';
const MAC_SAFARI = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15';
const MAC_CHROME = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
const ANDROID = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36';

describe('engineRunsSlow', () => {
  afterEach(() => resetEngineSpeedCheck());

  it('is false at compiled speed, after one timing', () => {
    expect(engineRunsSlow(clock(5))).toBe(false);
  });

  it('is true at interpreter speed', () => {
    expect(engineRunsSlow(clock(300))).toBe(true);
  });

  it('takes the best of three in the uncertain range', () => {
    expect(engineRunsSlow(clock(70, 90, 60))).toBe(false);
    resetEngineSpeedCheck();
    expect(engineRunsSlow(clock(90, 120, 100))).toBe(true);
  });

  it('is measured once', () => {
    expect(engineRunsSlow(clock(300))).toBe(true);
    expect(engineRunsSlow(clock(5))).toBe(true);
  });

  it('runs fast in this test runner', () => {
    expect(engineRunsSlow()).toBe(false);
  });
});

describe('isAppleWebKit', () => {
  it('is true on iPhone and Mac Safari only', () => {
    expect(isAppleWebKit(IPHONE)).toBe(true);
    expect(isAppleWebKit(MAC_SAFARI)).toBe(true);
    expect(isAppleWebKit(MAC_CHROME)).toBe(false);
    expect(isAppleWebKit(ANDROID)).toBe(false);
  });
});

describe('slowEngineNotice', () => {
  it('states the symptom and makes Lockdown Mode conditional', () => {
    expect(slowEngineNotice(IPHONE)).toMatch(/^Turns may take longer on this device\. If Lockdown Mode is on/);
  });

  it('names the Settings app of the device', () => {
    expect(slowEngineNotice(IPHONE)).toContain('in Settings >');
    expect(slowEngineNotice(MAC_SAFARI)).toContain('in System Settings >');
  });
});

describe('settingsAppName', () => {
  it('is System Settings on a Mac and Settings on iPhone', () => {
    expect(settingsAppName(MAC_SAFARI)).toBe('System Settings');
    expect(settingsAppName(IPHONE)).toBe('Settings');
  });
});
