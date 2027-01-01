/** Historical reading, separate from game rewards and from a film's artistic reconstruction.
 * Keys identify the actual subject: never substitute an older wonder for a replacement by era.
 * Sources checked 2026-11-29. The nine subjects match the core roster landed in #661.
 */
export interface HistoryReading {
  title: string;
  place: string;
  period: string;
  summary: string;
  more?: readonly string[];
  related?: readonly string[];
  sources: readonly { label: string; url: string }[];
}

export const WORLD_WONDER_HISTORY = {
  GreatLibrary: {
    title: 'Library of Alexandria', place: 'Alexandria, Egypt', period: 'Third century BCE onward',
    summary: 'The Ptolemaic kings gathered books and scholars in Alexandria, linking a royal library with the Mouseion, a community devoted to learning. Scholars compared manuscripts and worked to establish reliable editions of Greek writings. Gathering texts in one place made sustained study and exchange possible. Much about the library remains uncertain, including its size, access and changing collections. Its history cannot be reduced confidently to a single fire that destroyed all ancient knowledge.',
    sources: [{ label: 'University College London', url: 'https://www.ucl.ac.uk/museums-static/digitalegypt/writing/library/alexandria.html' }],
  },
  MaribDam: {
    title: 'Marib Dam', place: 'Marib, Yemen', period: 'First millennium BCE onward',
    summary: 'In the dry valleys of southern Arabia, the people of Saba built a dam and canals that brought water to extensive fields around Marib. Irrigation helped sustain settlements in an otherwise harsh landscape, alongside the kingdom’s wealth from the incense trade. This was more than a wall across a valley: it was a system for distributing water across farmland. Its remains show the close relationship between engineering, agriculture and organised government.',
    sources: [{ label: 'UNESCO: Landmarks of the Ancient Kingdom of Saba', url: 'https://whc.unesco.org/en/list/1700/' }],
  },
  GrandCanal: {
    title: 'Grand Canal', place: 'China', period: 'Unified under the Sui in the seventh century',
    summary: 'The Grand Canal joined waterways built over many centuries into a vast inland transport network. Grain, raw materials and armies could move between distant regions, helping supply cities and imperial administrations. Successive dynasties expanded and maintained it, while officials controlled traffic and collected taxes. Its historical power lay in connecting farms, markets and political centres. The canal made the movement of bulky supplies a foundation of government across a large territory.',
    sources: [{ label: 'UNESCO: The Grand Canal', url: 'https://whc.unesco.org/en/list/1443/' }],
  },
  VenetianArsenal: {
    title: 'Venetian Arsenal', place: 'Venice', period: 'Medieval origins; Renaissance expansion',
    summary: 'Venice’s Arsenal concentrated shipbuilding, repair and the making of naval equipment around protected basins. Carpenters, rope makers and other specialists worked in connected workshops, helping the republic maintain fleets for trade and war. Its growing facilities linked organised production to Venetian power in the Mediterranean. The Arsenal developed over centuries rather than springing from one invention. Its importance was the coordination of skilled labour, materials and waterfront space on an unusually large scale.',
    sources: [{ label: 'City of Venice: Arsenal history', url: 'https://www.comune.venezia.it/it/content/storia-dellarsenale-venezia' }],
  },
  SuezCanal: {
    title: 'Suez Canal', place: 'Egypt', period: 'Opened in 1869',
    summary: 'The Suez Canal connected the Mediterranean and Red Sea, giving ships a route between them without sailing around Africa. Digging began in 1859, and the waterway opened ten years later. Construction relied initially on forced Egyptian labour before greater mechanisation. Its strategic position made control of the canal a source of international conflict as well as trade. Egypt’s nationalisation in 1956 became a defining struggle over sovereignty and foreign power.',
    sources: [
      { label: 'Suez Canal Authority: canal history', url: 'https://www.suezcanal.gov.eg/English/About/SuezCanal/Pages/CanalHistory.aspx' },
      { label: 'Oxford University Press: labour and mechanisation', url: 'https://academic.oup.com/edited-volume/55995/chapter-abstract/440961490' },
    ],
  },
  HighlandParkFordPlant: {
    title: 'Highland Park Ford Plant', place: 'Michigan, United States', period: 'Moving assembly introduced in 1913',
    summary: 'At Highland Park, Ford’s workers assembled cars as parts moved from one task to the next. Drawing on earlier industrial methods, the moving line sharply reduced assembly time and helped lower the price of the Model T. It changed the scale on which cars could be made and bought. The gains came with repetitive, exhausting work that many employees left. This achievement transformed both manufacturing and the daily experience of factory labour.',
    sources: [
      { label: 'Library of Congress: Ford’s moving assembly line', url: 'https://guides.loc.gov/this-month-in-business-history/October/Ford' },
      { label: 'The Henry Ford: assembly line and workforce', url: 'https://www.thehenryford.org/collections/explore/sets/detail/lesson-the-moving-assembly-line-and-work-force' },
    ],
  },
  BletchleyPark: {
    title: 'Bletchley Park', place: 'Buckinghamshire, Britain', period: 'Second World War',
    summary: 'At Bletchley Park, codebreakers and a much larger supporting workforce turned intercepted messages into intelligence for the Allied war effort. Women formed most of the staff, operating machinery, handling communications, translating and analysing information. Machines such as Colossus helped process the enormous volume of work. The achievement depended on organised teams and information moving between them, not one solitary genius. Secrecy concealed much of their contribution during the war and afterwards.',
    more: [
      'Bletchley Park was Britain’s wartime centre for reading secret enemy messages. In October 1942 a team there began to build up a picture of the German defences in France. What it learnt week by week helped the Allies plan their invasion.',
      'On D-Day the commanders needed to know how the Germans were responding as the landings took place. In some cases, less than three hours passed between the interception of a German message and the moment Bletchley Park sent out a translated report.',
      'The work also brought electronic computing to Bletchley Park. In early February 1944 the first Colossus was running there. Rachel Hockenhull, who operated a Colossus later that year, remembered a big brown machine that reminded her of a telephone switchboard. She knew what her team was trying to do but at the time she had no idea where the results went.',
    ],
    related: ['History of Electronics'],
    sources: [
      { label: 'Bletchley Park: the women of Bletchley Park', url: 'https://artsandculture.google.com/story/the-women-of-bletchley-park-bletchley-park/qgVxQIAxvdB-JA?hl=en' },
      { label: 'Bletchley Park: planning the D-Day landings', url: 'https://bletchleypark.org.uk/wp-content/uploads/2024/10/FINAL-Bletchley-Parks-once-secret-D-Day-role-to-be-highlighted-on-D-Day-80.pdf' },
      { label: 'The National Museum of Computing: Colossus', url: 'https://www.tnmoc.org/colossus' },
    ],
  },
  KennedySpaceCenter: {
    title: 'Kennedy Space Center', place: 'Florida, United States', period: 'Established in 1962',
    summary: 'Kennedy Space Center brought together the buildings, test facilities and launch pads needed to send Apollo missions towards the Moon. On Merritt Island, enormous assembly spaces and coordinated ground operations turned spacecraft and rockets into vehicles ready for flight. The centre was one part of a much wider programme of research, manufacturing and mission control. Its contribution was the demanding final preparation and launch of machines that carried people beyond Earth.',
    sources: [{ label: 'NASA: Kennedy Space Center history', url: 'https://www.nasa.gov/kennedy/kennedy-space-center-history/' }],
  },
  Fab18: {
    title: 'Fab 18', place: 'Tainan, Taiwan', period: '3nm volume production milestone in 2022',
    summary: 'At Fab 18, TSMC brought its 3nm chipmaking process into volume production in 2022. The advance made denser logic and lower power use possible compared with the company’s preceding 5nm process. A semiconductor fabrication plant turns intricate designs into chips that can be manufactured repeatedly at scale. Its importance lies in that productive capability, built through specialised equipment and engineering. The long-term historical significance of this recent achievement is still unfolding.',
    sources: [{ label: 'TSMC: Fab 18 production announcement', url: 'https://pr.tsmc.com/english/news/2986' }],
  },
} satisfies Record<string, HistoryReading>;

/** Unknown subjects have no historical substitute. Callers keep their normal card. */
export function worldWonderHistory(kind: string): HistoryReading | undefined {
  return Object.hasOwn(WORLD_WONDER_HISTORY, kind)
    ? WORLD_WONDER_HISTORY[kind as keyof typeof WORLD_WONDER_HISTORY]
    : undefined;
}
