// The Guide's rendered chapters as plain blocks: for the Guide's own search, and for the Ask Claude worker, which reads
// app/public/guide/phone.json (written from GuideContent.tsx by guideExport.test.tsx). No JSX.

/**
 * One block of a chapter. `k`: `h` a heading, `h4` a subheading, `p` a paragraph, `li` a list item, `dt` a term and
 * `dd` its definition, `q` a quotation, `row` a table row (cells joined by " · "; the header row's cells bold, an empty
 * cell blank). `t`: the text, with bold as `**…**` and `*`, `_`, `` ` ``, `[`, `]` and `\` escaped with a backslash
 * (Markdown, inline only).
 */
export interface GuideBlock { k: 'h' | 'h4' | 'p' | 'li' | 'dt' | 'dd' | 'q' | 'row'; t: string }

const BLOCKS: Record<string, GuideBlock['k']> = {
  H1: 'h', H2: 'h', H3: 'h', H4: 'h4', H5: 'h4', SUMMARY: 'h4', P: 'p', LI: 'li', DT: 'dt', DD: 'dd', BLOCKQUOTE: 'q', TR: 'row', FIGCAPTION: 'p',
};
const INLINE = new Set(['B', 'STRONG', 'EM', 'I', 'A', 'SPAN', 'SMALL', 'ABBR', 'CODE', 'SUB', 'SUP', 'TIME', 'LABEL', 'KBD']);
/** Pictures and decoration say nothing in text. */
const SKIP = new Set(['SVG', 'IMG', 'FIGURE', 'SCRIPT', 'STYLE', 'PRE', 'BUTTON', 'svg']);

const escape = (s: string) => s.replace(/[\\`*_[\]]/g, (c) => `\\${c}`);
const tidy = (s: string) => s.replace(/\s+/g, ' ').replace(/\s+([.,;:!)])/g, '$1').trim();
/** A paragraph led by a bold term with no stop before the next sentence ("**Peace** You can't…") reads "**Peace**. You
 * can't…"; a bold subject (“**Make a deal** opens…”) is left alone. */
const stopAfterTerm = (s: string) => s.replace(/^(\*\*[^*]*[^*.:;!?]\*\*) (?=[A-Z0-9“"])/, '$1. ');

/** Inline Guide cross-links (`<button data-guide-link>`) read as plain inline text so phone.json stays unchanged. */
const isInlineGuideLink = (el: Element): boolean =>
  el.tagName.toUpperCase() === 'BUTTON' && el.hasAttribute('data-guide-link');
const isInlineEl = (el: Element): boolean => INLINE.has(el.tagName) || isInlineGuideLink(el);

function skipped(el: Element): boolean {
  if (isInlineGuideLink(el)) return false;
  return SKIP.has(el.tagName) || SKIP.has(el.tagName.toUpperCase()) || el.getAttribute('aria-hidden') === 'true'
    || el.classList.contains('guide-unlock-art');
}

/** An inline element's text, bold kept. */
function inline(node: Node): string {
  if (node.nodeType === 3) return escape(node.textContent ?? '');
  if (node.nodeType !== 1) return '';
  const el = node as Element;
  if (skipped(el)) return '';
  const inner = [...el.childNodes].map(inline).join('');
  if ((el.tagName === 'B' || el.tagName === 'STRONG') && inner.trim()) {
    const lead = inner.match(/^\s*/)![0], trail = inner.match(/\s*$/)![0];
    return `${lead}**${inner.trim()}**${trail}`;
  }
  // Plain text has no links: a web address is printed after its text, so a licence and its source stay
  // readable (CC BY and BY-SA attribution needs both).
  const href = el.tagName === 'A' ? el.getAttribute('href') ?? '' : '';
  if (/^https?:\/\//.test(href) && !inner.includes(href)) return inner.trim() ? `${inner} (${escape(href)})` : escape(href);
  return inner;
}

/** Whether an element holds a block element (then it is a container, not a line of text). */
function holdsBlock(el: Element): boolean {
  return [...el.children].some((c) => !skipped(c) && (!isInlineEl(c) || holdsBlock(c)));
}

/** The chapter's blocks in reading order: a block element's own text is a block; containers pass through. */
export function guideBlocks(root: Element): GuideBlock[] {
  const out: GuideBlock[] = [];
  const push = (k: GuideBlock['k'], text: string) => {
    const t = k === 'row' ? tidy(text) : stopAfterTerm(tidy(text));
    if (t && t !== '**') out.push({ k, t });
  };
  const walk = (el: Element, kind: GuideBlock['k']) => {
    if (kind === 'row') {
      const cells = [...el.children].map((cell) => {
        const t = tidy(inline(cell));
        return cell.tagName === 'TH' && t ? `**${t}**` : t;
      });
      while (cells.length && !cells[cells.length - 1]) cells.pop();
      push('row', cells.join(' · '));
      return;
    }
    let text = '';
    for (const node of [...el.childNodes]) {
      if (node.nodeType === 3) { text += escape(node.textContent ?? ''); continue; }
      if (node.nodeType !== 1) continue;
      const child = node as Element;
      if (skipped(child)) continue;
      if (isInlineEl(child) && !holdsBlock(child)) { text += inline(child); continue; }
      push(kind, text);
      text = '';
      walk(child, BLOCKS[child.tagName] ?? 'p');
    }
    push(kind, text);
  };
  walk(root, 'p');
  return out;
}
