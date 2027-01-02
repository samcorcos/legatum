// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { ActivePlayClock, currentOnlineTurnSeconds, onlinePlayTimeKey, resetActivePlayTurn, startActivePlayClock, takeOnlineTurnSeconds } from './activePlayTime';

describe('active play clock', () => {
  it('counts focused time and caps an idle gap at three minutes', () => {
    const clock = new ActivePlayClock(true);
    clock.input(0);
    expect(clock.seconds(600_000)).toBe(180);
    clock.input(600_000);
    expect(clock.seconds(615_000)).toBe(195);
  });

  it('stops on blur and resumes on focus only while activity is recent', () => {
    const clock = new ActivePlayClock(true);
    clock.input(0);
    clock.setFocused(false, 10_000);
    clock.input(80_000);
    expect(clock.seconds(100_000)).toBe(10);
    clock.setFocused(true, 100_000);
    expect(clock.seconds(110_000)).toBe(20);
    clock.setFocused(false, 120_000);
    clock.setFocused(true, 400_000);
    expect(clock.seconds(410_000)).toBe(30);
  });

  it('starts a fresh turn total while keeping recent focused activity alive', () => {
    const clock = new ActivePlayClock(true);
    clock.input(0);
    expect(clock.seconds(35_000)).toBe(35);
    clock.reset(35_000);
    expect(clock.seconds(40_000)).toBe(5);
  });
});

it('restores online play for the same game and seat, excluding disconnected time', () => {
  let now = 0;
  const timer = vi.spyOn(performance, 'now').mockImplementation(() => now);
  const focus = vi.spyOn(document, 'hasFocus').mockReturnValue(true);
  const key = onlinePlayTimeKey('game', 2);
  localStorage.removeItem(key);
  const input = () => window.dispatchEvent(new Event('pointerdown'));
  const clock = startActivePlayClock(key);
  try {
    input();
    now = 10_000;
    expect(clock.seconds()).toBe(0);
    clock.setPlaying(true);
    input();
    now = 50_000;
    clock.setPlaying(false);
    input();
    now = 95_000;
    expect(clock.seconds()).toBe(40);
    // Repeated reads on the same turn (e.g. guest un-ready / re-ready) keep the cumulative turn total.
    expect(currentOnlineTurnSeconds()).toBe(40);
    expect(currentOnlineTurnSeconds()).toBe(40);
    expect(takeOnlineTurnSeconds()).toBe(40);
    expect(currentOnlineTurnSeconds()).toBe(0);
    clock.setPlaying(true);
    input();
    resetActivePlayTurn();
    now = 135_000;
    window.dispatchEvent(new Event('pagehide'));
    expect(clock.seconds()).toBe(80);
    expect(currentOnlineTurnSeconds()).toBe(40);
    expect(takeOnlineTurnSeconds()).toBe(40); // This turn's part of the 80.
    expect(takeOnlineTurnSeconds()).toBe(0);
    expect(localStorage.getItem(key)).toBe('80');
  } finally {
    clock.dispose();
    focus.mockRestore();
    timer.mockRestore();
  }

  const restored = startActivePlayClock(key);
  const otherSeat = startActivePlayClock(onlinePlayTimeKey('game', 1));
  const newGame = startActivePlayClock(onlinePlayTimeKey('next-game', 2));
  try {
    expect(restored.seconds()).toBe(80);
    expect(otherSeat.seconds()).toBe(0);
    expect(newGame.seconds()).toBe(0);
    expect(takeOnlineTurnSeconds()).toBe(0);
  } finally {
    restored.dispose();
    otherSeat.dispose();
    newGame.dispose();
    localStorage.removeItem(key);
  }
});
