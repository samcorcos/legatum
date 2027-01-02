import { createRoot } from 'react-dom/client';
import { flushSync } from 'react-dom';
import { FACTIONS, FACTION_INFO } from '../data';
import type { Destination } from './commandDestinations';
import { GuideContent } from './GuideContent';
import { guideContext } from './guideContext';
import { guideBlocks } from './guideExport';
import { GUIDE_SECTIONS, guideName, useGuide, type GuideSection } from './guideState';

/** Words a player may type for a part of the Guide whose heading uses others. */
export const GUIDE_ALIASES: Record<string, string> = {
  'Begin your campaign': 'ruins', 'Growth and production': 'food population yields project', 'Map key': 'colours symbols',
  Borders: 'territory tiles', 'Improvements: resources and terrain': 'builder builders worker workers', 'Research with a purpose': 'science technology',
  'Eras and prerequisites': 'age diffusion', 'Three classes, one triangle': 'counter counters', 'Sight and terrain': 'vision fog view',
  Veterans: 'experience xp promotion promotions level', 'Rest and make space': 'heal healing stacking', 'Walls levels': 'defence defense',
  'Winning · hold the target': 'win', 'The victory race': 'vp points score', 'Diplomacy: Peace, Alliance or War': 'treaty truce',
  'AI level': 'difficulty very easy normal hard', Bankruptcy: 'bankrupt debt deficit treasury negative disband', 'Aircraft (Machine Age on)': 'plane planes airplane airplanes',
  'Coming from other 4X games': 'civ religion faith culture tourism loyalty happiness amenity amenities housing spy spies espionage navy ship ships boat boats district districts',
};

const PEOPLES = new Set(FACTIONS.map((f) => FACTION_INFO[f].name));

export interface GuideTopic extends Destination {
  guideSection: GuideSection;
  guideHeading: string | null;
}

let kept: { key: string; rows: GuideTopic[] } | null = null;

/** The current game's Guide, one row for each chapter, heading, defined term and bold rule, so the command bar finds every rule in it. */
export function guideTopics(): GuideTopic[] {
  // Its text changes only with active game status, the people, the rules switched on, Steam Power (what an Iron deposit gives) and touch.
  const ctx = guideContext();
  const key = JSON.stringify([ctx.inGame, ctx.faction, ctx.ruleSwitches, ctx.industry, ctx.known.includes('SteamPower'), matchMedia('(pointer: coarse)').matches]);
  if (kept?.key === key) return kept.rows;
  const rows: GuideTopic[] = [];
  // A document of its own: its pictures never load.
  const page = document.implementation.createHTMLDocument('').createElement('div');
  const root = createRoot(page);
  for (const { id, label } of GUIDE_SECTIONS) {
    if (id === 'credits') continue;
    flushSync(() => root.render(<GuideContent section={id} />));
    rows.push(...chapterTopics(page.cloneNode(true) as Element, id, label));
  }
  root.unmount();
  // Never cache an empty index (e.g. if a caller ever invoked `guideTopics()` while React could not flush).
  if (rows.length > 0) kept = { key, rows };
  return rows;
}

const plain = (text: string) => text.replace(/\*\*/g, '').replace(/\\(.)/g, '$1');
/** A heading's own paragraphs, and the names listed under it. */
interface Part { name: string; detail: string; body: string[]; under: string[]; termsFirst?: boolean }

function chapterTopics(page: Element, section: GuideSection, label: string): GuideTopic[] {
  // The repeated disclosure labels are controls, not destinations. Keep the paragraphs searchable.
  for (const label of page.querySelectorAll('[data-history-extra] summary')) label.remove();
  // `guideBlocks` splits a definition made of several lines.
  for (const line of page.querySelectorAll('dd > div')) line.replaceWith((line.textContent ?? '').trim() + '. ');
  const parts: Part[] = [];
  const add = (heading: string, detail: string, above?: Part): Part => {
    const part: Part = { name: guideName(heading), detail, body: [], under: [] };
    above?.under.push(part.name);
    parts.push(part);
    return part;
  };
  const chapter = add(label, 'Guide');
  let head = chapter, current: Part | null = chapter, term: Part | null = null;
  const parent = () => head.name.split(' · ')[0]!;
  for (const { k, t } of guideBlocks(page)) {
    const text = plain(t), bold = k === 'p' || k === 'li' ? /^\*\*(.+?)\*\*[.:]?\s*/.exec(t) : null, lead = bold && plain(bold[1]!);
    if (k === 'h') { head = current = add(text, PEOPLES.has(text) ? 'People' : 'How to Play', chapter); term = null; }
    // The sources under a history article are links, not rules.
    else if (k === 'h4') { current = text === 'Historical sources' ? null : add(text, parent(), head); term = null; }
    else if (k === 'dt') {
      if (current && !current.body.length) current.termsFirst = true;
      term = add(text, parent(), current ?? head);
    } else if (k === 'dd' && term) term.body.push(text);
    else {
      // A paragraph after a list of terms goes back to the heading above the list.
      if (term) { term = null; current = head; }
      // A people's "Strength:" and "Price:" lines belong to that people, and "In the game" to its article.
      if (lead && lead.length <= 42 && /[a-z]/i.test(lead) && section !== 'factions' && section !== 'history' && !PEOPLES.has(guideName(lead))) {
        // "Bombardment. Once a city…" is explained as "Once a city…"; "Open Borders let…" needs its first words.
        const rest = plain(t.slice(bold![0].length));
        add(lead, parent(), current ?? head).body.push(/[.:]\s*$/.test(plain(bold![0])) ? rest.charAt(0).toUpperCase() + rest.slice(1) : text);
        if (current && !current.body.length) current.body.push(text);
      } else current?.body.push(text);
    }
  }
  // A heading over pictures alone explains nothing.
  return parts.filter(({ body, under }) => body.length || under.length).map(({ name, detail, body, under, termsFirst }) => {
    const names = under.join(', ') + '.';
    return {
      label: name, detail, aliases: GUIDE_ALIASES[name] ?? '', topic: detail !== 'Guide', body,
      text: termsFirst || !body.length ? [names] : detail === 'People' ? body : [body.find((p) => p.length > 60) ?? body[0]!],
      guideSection: section,
      guideHeading: detail === 'Guide' ? null : name,
      go: () => useGuide.getState().show(section, detail === 'Guide' ? undefined : name),
    };
  });
}
