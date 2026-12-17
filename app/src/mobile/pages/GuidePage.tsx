// How to Play on a phone (docs/design/phone-native/02-spec.md, section 13): a page with the contents as rows, and each
// chapter a page of its own. The chapters' text is the Guide's own (ui/GuideContent.tsx, handed in by App.tsx, which
// may import it): nothing is rewritten here. A deep link opens its chapter, and Back from it goes back where the link
// was (it closes How to Play); a chapter opened from the contents goes back to the contents.
import { useEffect, useRef, useState, type ComponentType } from 'react';
import { Icon } from '../../ui/index';
import { Page } from '../kit/Page';
import './guide.css';

export interface GuideChapter<Id extends string = string> { id: Id; label: string }

export function GuidePage<Id extends string>({ sections, Content, section, show, close }: {
  sections: GuideChapter<Id>[];
  Content: ComponentType<{ section: Id }>;
  /** The chapter asked for (the Guide's state): the first chapter means "open the contents". */
  section: Id;
  show: (id: Id) => void;
  close: () => void;
}) {
  // A chapter asked for by a link (any but the first) opens on that chapter; How to Play opens on the contents.
  const [reading, setReading] = useState<Id | null>(() => section === sections[0]?.id ? null : section);
  // Opened by a link from elsewhere (a slip, Full rules on the faction pager), not from these contents.
  const [linked, setLinked] = useState(() => section !== sections[0]?.id);
  const ownMove = useRef(false);
  useEffect(() => {
    if (ownMove.current) { ownMove.current = false; return; }
    if (section !== sections[0]?.id) { setReading(section); setLinked(true); }
  }, [section, sections]);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => { body.current?.closest('.m-page')?.querySelector('.m-page-body')?.scrollTo?.(0, 0); }, [reading]);
  const open = (id: Id) => { ownMove.current = id !== section; show(id); setReading(id); };

  if (reading === null) {
    return (
      <Page title="How to Play" onBack={close} backLabel="Close How to Play" modal className="m-guide" testid="guide-page">
        <ul className="m-rows" aria-label="Chapters">
          {sections.map((s, i) => (
            <li key={s.id}>
              <button type="button" className="m-row" onClick={() => open(s.id)} data-testid={`guide-${s.id}`}>
                <span className="m-row-art m-emblem m-guide-num">{i + 1}</span>
                <span className="m-row-text"><span className="m-row-line"><b>{s.label}</b></span></span>
                <Icon name="ui-chevron-down" size={14} className="m-chev" />
              </button>
            </li>
          ))}
        </ul>
      </Page>
    );
  }
  const at = sections.findIndex((s) => s.id === reading);
  const chapter = sections[at]!;
  const next = sections[at + 1];
  return (
    <Page key={chapter.id} title={chapter.label} onBack={linked ? close : () => setReading(null)} backLabel={linked ? 'Back' : 'Contents'} modal className="m-guide m-guide-chapter push" testid="guide-page">
      <div ref={body} className="guide-page m-guide-text" data-chapter={chapter.id}>
        <Content section={chapter.id} />
      </div>
      {next && <button type="button" className="m-row m-guide-next" onClick={() => open(next.id)} data-testid="guide-next">
        <span className="m-row-text"><small>Next chapter</small><span className="m-row-line"><b>{next.label}</b></span></span>
        <Icon name="ui-chevron-down" size={14} className="m-chev" />
      </button>}
    </Page>
  );
}
