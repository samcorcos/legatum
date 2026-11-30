/** Historical reading, separate from game rewards and from a film's artistic reconstruction.
 * Keys identify the actual subject: never substitute an older wonder for a replacement by era.
 * Sources checked 2026-11-29. The eight replacement-only entries await the core roster in #499.
 */
export interface WonderHistory {
  title: string;
  place: string;
  period: string;
  summary: string;
  sources: readonly { label: string; url: string }[];
}

export const WORLD_WONDER_HISTORY = {
  Pyramids: {
    title: 'Pyramids of Giza', place: 'Giza, Egypt', period: 'Third millennium BCE',
    summary: 'The pyramids at Giza were royal tombs, built to preserve the memory and burial of Egyptian kings. Khufu’s Great Pyramid combined immense stonework with carefully planned chambers and passages. Boats brought fine limestone for its smooth outer casing. The monument reveals how construction depended on quarrying, transport and skilled labour working together. Its scale still impresses, but the precise methods used to raise it remain debated.',
    sources: [{ label: 'Egyptian Ministry of Tourism and Antiquities', url: 'https://egymonuments.gov.eg/monuments/the-great-pyramid/' }],
  },
  GreatLibrary: {
    title: 'Library of Alexandria', place: 'Alexandria, Egypt', period: 'Third century BCE onward',
    summary: 'The Ptolemaic kings gathered books and scholars in Alexandria, linking a royal library with the Mouseion, a community devoted to learning. Scholars compared manuscripts and worked to establish reliable editions of Greek writings. Gathering texts in one place made sustained study and exchange possible. Much about the library remains uncertain, including its size, access and changing collections. Its history cannot be reduced confidently to a single fire that destroyed all ancient knowledge.',
    sources: [{ label: 'University College London', url: 'https://www.ucl.ac.uk/museums-static/digitalegypt/writing/library/alexandria.html' }],
  },
  HagiaSophia: {
    title: 'Hagia Sophia', place: 'Constantinople, now Istanbul', period: '532–537 CE',
    summary: 'Built under Emperor Justinian, Hagia Sophia brought an immense dome and a luminous interior into the heart of Constantinople. Its architects, Anthemios of Tralles and Isidoros of Miletus, created a building that influenced later churches and mosques. Its importance reaches beyond its size: it became a lasting model for organising monumental sacred space. The structure belongs to the intertwined Byzantine and Ottoman histories of the city.',
    sources: [{ label: 'UNESCO: Historic Areas of Istanbul', url: 'https://whc.unesco.org/en/list/356/' }],
  },
  GrandBazaar: {
    title: 'Grand Bazaar', place: 'Istanbul', period: 'Fifteenth century onward',
    summary: 'Istanbul’s Grand Bazaar grew from markets established under Mehmed II and expanded under later Ottoman rulers. Covered streets, vaulted trading halls, shops and inns brought many kinds of commerce together. The achievement was a working commercial district, built and rebuilt over generations, rather than a single finished monument. Fires and repairs repeatedly changed its fabric. Its long life shows how a market can remain useful as the city around it changes.',
    sources: [{ label: 'Türkiye Ministry of Culture and Tourism', url: 'https://www.ktb.gov.tr/EN-113801/grand-bazaar.html' }],
  },
  RoyalArsenal: {
    title: 'Royal Arsenal', place: 'Woolwich, Britain', period: 'Seventeenth–twentieth centuries',
    summary: 'The Royal Arsenal at Woolwich brought weapons manufacture, testing and storage together beside the Thames. By the eighteenth century, its workshops produced and inspected cannon and ammunition alongside military training institutions. War drove repeated expansion, with production reaching a vast scale during the First World War. The site shows the connection between industrial organisation and military power: skilled workers and machinery made weapons in quantities that small workshops could not match.',
    sources: [{ label: 'Visit Greenwich: Royal Arsenal history', url: 'https://www.visitgreenwich.org.uk/woolwich/royal-arsenal' }],
  },
  EiffelTower: {
    title: 'Eiffel Tower', place: 'Paris, France', period: '1887–1889',
    summary: 'Built for the Paris World’s Fair of 1889, the Eiffel Tower turned iron construction into a public demonstration of engineering. Maurice Koechlin and Émile Nouguier developed its structural design, with architectural work by Stephen Sauvestre and construction led by Gustave Eiffel’s company. Thousands of carefully designed parts were made in workshops and assembled on site. Its achievement rested on calculation, manufacturing and coordinated labour as much as its striking silhouette.',
    sources: [{ label: 'Eiffel Tower: design and construction history', url: 'https://www.toureiffel.paris/en/the-monument/history' }],
  },
  IterFusionReactor: {
    title: 'ITER', place: 'Southern France', period: 'Twenty-first-century research',
    summary: 'ITER is an international experiment designed to investigate the physics and engineering needed for fusion energy. Its research includes ways to contain hot plasma, handle intense heat and develop a fuel cycle. It is not a power station and is not designed to supply electricity. Its significance lies in testing difficult technologies together at large scale. Commercial fusion power remains a further challenge, beyond what this experimental machine is intended to demonstrate.',
    sources: [{ label: 'ITER: research goals and electricity', url: 'https://www.iter.org/faqs' }],
  },
  MaribDam: {
    title: 'Marib Dam', place: 'Marib, Yemen', period: 'First millennium BCE onward',
    summary: 'In the dry valleys of southern Arabia, the people of Saba built a dam and canals that brought water to extensive fields around Marib. Irrigation helped sustain settlements in an otherwise harsh landscape, alongside the kingdom’s wealth from the incense trade. This was more than a wall across a valley: it was a system for distributing water across farmland. Its remains show the close relationship between engineering, agriculture and organised government.',
    sources: [{ label: 'UNESCO: Landmarks of the Ancient Kingdom of Saba', url: 'https://whc.unesco.org/en/list/1700/' }],
  },
  GrandCanal: {
    title: 'Grand Canal', place: 'China', period: 'Unified under the Sui in the seventh century',
    summary: 'The Grand Canal joined waterways built over many centuries into a vast inland transport network. Grain, raw materials and troops could move between distant regions, helping supply cities and imperial administrations. Successive dynasties expanded and maintained it, while officials controlled traffic and collected taxes. Its historical power lay in connecting farms, markets and political centres. The canal made the movement of bulky supplies a foundation of government across a large territory.',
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
    sources: [{ label: 'Bletchley Park: the women of Bletchley Park', url: 'https://artsandculture.google.com/story/the-women-of-bletchley-park-bletchley-park/qgVxQIAxvdB-JA?hl=en' }],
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
} satisfies Record<string, WonderHistory>;

/** Unknown subjects have no historical substitute. Callers keep their normal card. */
export function worldWonderHistory(kind: string): WonderHistory | undefined {
  return Object.hasOwn(WORLD_WONDER_HISTORY, kind)
    ? WORLD_WONDER_HISTORY[kind as keyof typeof WORLD_WONDER_HISTORY]
    : undefined;
}
