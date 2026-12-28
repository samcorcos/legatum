import { createRoot } from 'react-dom/client';
import { flushSync } from 'react-dom';
import { FACTIONS, FACTION_INFO } from '../data';
import type { Destination } from './commandDestinations';
import { GuideContent } from './GuideContent';
import { guideBlocks } from './guideExport';
import { GUIDE_SECTIONS, guideName, useGuide, type GuideSection } from './guideState';

/** Words a player may type for a part of the Guide whose heading uses others. */
export const GUIDE_ALIASES: Record<string, string> = {
  'Begin your campaign': 'ruins', 'Growth and production': 'food population yields project', 'City upkeep': 'gold', 'Map key': 'colours symbols',
  Borders: 'territory tiles', 'Improvements: resources and terrain': 'builder builders worker workers', 'Research with a purpose': 'science technology',
  'Eras and prerequisites': 'age diffusion', 'Three classes, one triangle': 'counter counters', 'Sight and terrain': 'vision fog view',
  Veterans: 'experience xp promotion promotions level', 'Rest and make space': 'heal healing stacking', 'Walls levels': 'defence defense',
  'Winning · hold the target': 'win', 'The victory race': 'vp points score', 'Diplomacy: Peace, Alliance or War': 'treaty truce',
};

const PEOPLES = new Set(FACTIONS.map((f) => FACTION_INFO[f].name));

/** The current game's Guide, one row for each chapter, heading, defined term and bold rule, so the command bar finds every rule in it. */
export function guideTopics(): Destination[] {
  const rows: Destination[] = [];
  // A document of its own: its pictures never load.
  const page = document.implementation.createHTMLDocument('').createElement('div');
  const root = createRoot(page);
  for (const { id, label } of GUIDE_SECTIONS) {
    if (id === 'credits') continue;
    flushSync(() => root.render(<GuideContent section={id} />));
    rows.push(...chapterTopics(page.cloneNode(true) as Element, id, label));
  }
  root.unmount();
  return rows;
}

const plain = (text: string) => text.replace(/\*\*/g, '').replace(/\\(.)/g, '$1');

function chapterTopics(page: Element, section: GuideSection, label: string): Destination[] {
  // `guideBlocks` leaves keys out and splits a definition made of several lines.
  for (const key of page.querySelectorAll('kbd')) key.replaceWith(key.textContent ?? '');
  for (const line of page.querySelectorAll('dd > div')) line.replaceWith((line.textContent ?? '').trim() + '. ');
  const rows: Destination[] = [];
  const add = (heading: string, detail: string): string[] => {
    const name = guideName(heading), body: string[] = [];
    rows.push({ label: name, detail, aliases: GUIDE_ALIASES[name] ?? '', topic: detail !== 'Guide', body, go: () => useGuide.getState().show(section, name) });
    return body;
  };
  let parent = label, chapter = add(label, 'Guide'), under = chapter, term: string[] | null = null;
  const keys = new Map<string[], string[]>();
  for (const { k, t } of guideBlocks(page)) {
    const text = plain(t), bold = k === 'p' || k === 'li' ? /^\*\*(.+?)\*\*[.:]?\s*/.exec(t) : null;
    if (k === 'h') { under = chapter = add(text, PEOPLES.has(text) ? 'People' : 'How to Play'); parent = guideName(text).split(' · ')[0]!; term = null; }
    // The sources under a wonder's history are links, not rules.
    else if (k === 'h4') { under = text === 'Historical sources' ? [] : add(text, parent); term = null; }
    else if (k === 'dt') {
      // A heading straight over a list of terms is explained by their names.
      if (!under.length) { keys.set(under, []); under.push(''); }
      keys.get(under)?.push(guideName(text));
      term = add(text, parent);
    }
    else if (k === 'dd' && term) term.push(text);
    else {
      // A paragraph after a list of terms goes back to the heading above the list.
      if (term) { term = null; under = chapter; }
      // A people's "Strength:" and "Price:" lines belong to that people.
      if (bold && bold[1]!.length <= 42 && /[a-z]/i.test(bold[1]!) && section !== 'factions' && !PEOPLES.has(guideName(plain(bold[1]!)))) {
        // "Bombardment. Once a city…" is explained as "Once a city…"; "Open Borders let…" needs its first words.
        const rest = plain(t.slice(bold[0].length));
        add(plain(bold[1]!), parent).push(/[.:]\s*$/.test(plain(bold[0])) ? rest.charAt(0).toUpperCase() + rest.slice(1) : text);
        if (!under.length) under.push(text);
      } else under.push(text);
    }
  }
  for (const row of rows) {
    const body = row.body!;
    if (keys.has(body)) body[0] = keys.get(body)!.join(', ') + '.';
    row.text = row.detail === 'People' ? body : [keys.has(body) ? body[0]! : body.find((p) => p.length > 60) ?? body[0]!];
  }
  return rows.filter((r) => r.body![0]);
}
