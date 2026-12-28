// Engraved line icons for the phone's menu rows and medallion: ink strokes on a 24 px grid, coloured by the control.
const PATHS = {
  menu: 'M5 7.5h14M5 12h14M5 16.5h14',
  settings: 'M10.3 2.5h3.4l.5 2.6 1.6.7 2.2-1.5 2.4 2.4-1.5 2.2.7 1.6 2.6.5v3.4l-2.6.5-.7 1.6 1.5 2.2-2.4 2.4-2.2-1.5-1.6.7-.5 2.6h-3.4l-.5-2.6-1.6-.7-2.2 1.5-2.4-2.4 1.5-2.2-.7-1.6-2.6-.5v-3.4l2.6-.5.7-1.6-1.5-2.2 2.4-2.4 2.2 1.5 1.6-.7zM12 8.8a3.2 3.2 0 1 0 0 6.4 3.2 3.2 0 1 0 0-6.4z',
  guide: 'M12 6.5C10 5 7.5 4.5 4.5 4.8v13c3-.3 5.5.2 7.5 1.7 2-1.5 4.5-2 7.5-1.7v-13c-3-.3-5.5.2-7.5 1.7zM12 6.5v13',
  earlier: 'M5.5 8.5A7.5 7.5 0 1 1 4.5 12.5M5.5 4v4.5H10M12 8v4.5l3 2',
  save: 'M12 4v10M8 10l4 4 4-4M5 15.5v4h14v-4',
  load: 'M12 15V5M8 9l4-4 4 4M5 15.5v4h14v-4',
  history: 'M7 3.5h8l3 3v14H7zM15 3.5v3h3M10 11h5M10 14h5M10 17h3',
  account: 'M12 4a4 4 0 1 0 0 8 4 4 0 1 0 0-8zM4.5 20c.8-3.8 3.8-6 7.5-6s6.7 2.2 7.5 6',
  more: 'M6 12h.01M12 12h.01M18 12h.01',
  exit: 'M14 4.5H6v15h8M10.5 12H20M16.5 8.5 20 12l-3.5 3.5',
  turns: 'M7 3.5h10M7 20.5h10M8 3.5c0 4.5 8 4.5 8 8.5s-8 4-8 8.5M16 3.5c0 4.5-8 4.5-8 8.5s8 4 8 8.5',
  grow: 'M10 4a3.5 3.5 0 1 0 0 7 3.5 3.5 0 1 0 0-7zM3.5 20c.7-3.6 3.3-5.5 6.5-5.5s5.8 1.9 6.5 5.5M19 7.5v6M16 10.5h6',
  back: 'M15 5l-7 7 7 7',
  up: 'M6 15l6-6 6 6',
  sort: 'M8 19V5M4.5 8.5 8 5l3.5 3.5M16 5v14M12.5 15.5 16 19l3.5-3.5',
  listed: 'M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 1 0 0-17zM3.5 12h17M12 3.5c-2.5 2.5-3.5 5.3-3.5 8.5s1 6 3.5 8.5c2.5-2.5 3.5-5.3 3.5-8.5s-1-6-3.5-8.5z',
  map: 'M3.5 6.5l5-2 7 2 5-2v13l-5 2-7-2-5 2zM8.5 4.5v13M15.5 6.5v13',
  layers: 'M12 4l8.5 4.5L12 13 3.5 8.5zM3.5 12.5 12 17l8.5-4.5M3.5 16.5 12 21l8.5-4.5',
  pause: 'M8.5 5v14M15.5 5v14',
  play: 'M8 5l11 7-11 7z',
  mic: 'M12 3.5a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0v-5a3 3 0 0 0-3-3zM6.5 11.5a5.5 5.5 0 0 0 11 0M12 17v3.5M9 20.5h6',
  feedback: 'M4.5 5h15v11h-9l-4 3.5V16h-2zM8 9h8M8 12h5',
  ping: 'M12 3.5a5 5 0 0 1 5 5c0 3.6-5 8.5-5 8.5s-5-4.9-5-8.5a5 5 0 0 1 5-5zM12 7v3M4 19.5c2-1.3 4.8-2 8-2s6 .7 8 2',
} as const;

export type LineIconName = keyof typeof PATHS;

export function LineIcon({ name, size = 20 }: { name: LineIconName; size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" focusable="false">
      <path d={PATHS[name]} fill="none" stroke="currentColor" strokeWidth={name === 'more' ? 2.6 : name === 'back' || name === 'up' ? 1.8 : 1.5} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
