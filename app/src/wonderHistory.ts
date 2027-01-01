/** Historical reading, separate from game rewards and from a film's artistic reconstruction.
 * Keys identify the actual subject: never substitute an older wonder for a replacement by era.
 * Sources for the longer readings are in docs/design/{named-building,pilot}-history-sources.md.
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
    more: [
      'What if two copies of a poem by Homer disagree? A reader with one copy might never suspect a problem. In Alexandria, scholars could lay different copies side by side and see that some lines appeared in one version and were missing from another.',
      'Zenodotus, an early head of the Library, marked lines he doubted. He also collected difficult words in Homer and explained them in a glossary. Editors who disagreed with his choices could still see where he had found a problem. Some of those disagreements have lasted for centuries.',
    ],
    sources: [
      { label: 'University College London', url: 'https://www.ucl.ac.uk/museums-static/digitalegypt/writing/library/alexandria.html' },
      { label: 'University of Massachusetts Amherst: Zenodotus and Homer', url: 'https://www.umass.edu/wsp/method/philology/gallery/zenodotus.html' },
    ],
  },
  MaribDam: {
    title: 'Marib Dam', place: 'Marib, Yemen', period: 'First millennium BCE onward',
    summary: 'In the dry valleys of southern Arabia, the people of Saba built a dam and canals that brought water to extensive fields around Marib. Irrigation helped sustain settlements in an otherwise harsh landscape, alongside the kingdom’s wealth from the incense trade. This was more than a wall across a valley: it was a system for distributing water across farmland. Its remains show the close relationship between engineering, agriculture and organised government.',
    more: [
      'How could farmers on both sides of the valley share the water? At each end of the dam a structure called a sluice controlled the flow. Canals carried water away from the sluices to the two sides of the oasis. A farmer far from the dam depended on the entire length of the canal in between.',
      'The remains of the northern sluice tell a much later story than the first building of the dam. King Abraha rebuilt it in AD 548. Archaeologists have studied the walls, the channel that carried away excess water and the basin that slowed the flow. Keeping water safely on its course took repeated repairs.',
    ],
    sources: [
      { label: 'UNESCO: Landmarks of the Ancient Kingdom of Saba', url: 'https://whc.unesco.org/en/list/1700/' },
      { label: 'ICOMOS: the two sluices and canals', url: 'https://whc.unesco.org/document/198691#page=3' },
      { label: 'German Archaeological Institute: the northern sluice', url: 'https://publications.dainst.org/journals/zaak/article/view/4186' },
    ],
  },
  GrandCanal: {
    title: 'Grand Canal', place: 'China', period: 'Unified under the Sui in the seventh century',
    summary: 'The Grand Canal joined waterways built over many centuries into a vast inland transport network. Grain, raw materials and armies could move between distant regions, helping supply cities and imperial administrations. Successive dynasties expanded and maintained it, while officials controlled traffic and collected taxes. Its historical power lay in connecting farms, markets and political centres. The canal made the movement of bulky supplies a foundation of government across a large territory.',
    more: [
      'A tax paid in grain was only useful to the court if someone could get the grain to the capital. Under the Qing dynasty, boats carried grain collected in southern China north to Beijing. Merchants sent their goods along the same route. A break in the canal could interrupt both kinds of traffic.',
      'In 1751 the Qianlong emperor made his first inspection tour of the south. One painted scroll recording the journey shows him looking at the meeting of two rivers. The muddy Yellow River and the clearer Huai are easy to tell apart. Keeping the canal open depended on managing the rivers that crossed its route.',
    ],
    sources: [
      { label: 'UNESCO: The Grand Canal', url: 'https://whc.unesco.org/en/list/1443/' },
      { label: 'Columbia University: the Qianlong emperor’s inspection tour', url: 'https://afe.easia.columbia.edu/qing/tours.html' },
    ],
  },
  VenetianArsenal: {
    title: 'Venetian Arsenal', place: 'Venice', period: 'Medieval origins; Renaissance expansion',
    summary: 'Venice’s Arsenal concentrated shipbuilding, repair and the making of naval equipment around protected basins. Carpenters, rope makers and other specialists worked in connected workshops, helping the republic maintain fleets for trade and war. Its growing facilities linked organised production to Venetian power in the Mediterranean. The Arsenal developed over centuries rather than springing from one invention. Its importance was the coordination of skilled labour, materials and waterfront space on an unusually large scale.',
    more: [
      'A ship needed long ropes to tie it to the quay. Venice set aside an entire building for making ropes and cables. Called the Corderie, it runs for 317 metres along the south side of the Arsenal. The republic rebuilt it between 1579 and 1585.',
      'At the water’s edge, two covered shipyards called the Gaggiandre opened onto a large dock. The buildings survive. Today visitors can walk through the rope works during exhibitions of art and architecture and see just how much space one trade occupied inside the shipyard.',
    ],
    sources: [
      { label: 'City of Venice: Arsenal history', url: 'https://www.comune.venezia.it/it/content/storia-dellarsenale-venezia' },
      { label: 'La Biennale di Venezia: the rope works and shipyards', url: 'https://www.labiennale.org/en/venues/arsenale' },
    ],
  },
  SuezCanal: {
    title: 'Suez Canal', place: 'Egypt', period: 'Opened in 1869',
    summary: 'The Suez Canal connected the Mediterranean and Red Sea, giving ships a route between them without sailing around Africa. Digging began in 1859, and the waterway opened ten years later. Construction relied initially on forced Egyptian labour before greater mechanisation. Its strategic position made control of the canal a source of international conflict as well as trade. Egypt’s nationalisation in 1956 became a defining struggle over sovereignty and foreign power.',
    more: [
      'For several years men digging under compulsion worked alongside machines. In 1864 forced labour on the canal ended. The company still had a channel to finish, and its engineers relied increasingly on machines to move the earth. It took another five years before the canal opened.',
      'Who would run the canal and collect the money paid by passing ships? On 26 July 1956 Egypt’s president, Gamal Abdel Nasser, announced that Egypt was taking over the Suez Canal Company. Britain and France drew up a secret plan with Israel to invade Egypt. The dispute over control of a trade route became a war.',
    ],
    sources: [
      { label: 'Suez Canal Authority: canal history', url: 'https://www.suezcanal.gov.eg/English/About/SuezCanal/Pages/CanalHistory.aspx' },
      { label: 'Oxford University Press: labour and mechanisation', url: 'https://academic.oup.com/edited-volume/55995/chapter-abstract/440961490' },
      { label: 'National Museum of American Diplomacy: canal revenues', url: 'https://diplomacy.state.gov/teacher-resources/suez-canal-crisis/' },
      { label: 'US Office of the Historian: the Suez crisis', url: 'https://history.state.gov/milestones/1953-1960/suez' },
    ],
  },
  HighlandParkFordPlant: {
    title: 'Highland Park Ford Plant', place: 'Michigan, United States', period: 'Moving assembly introduced in 1913',
    summary: 'At Highland Park, Ford’s workers assembled cars as parts moved from one task to the next. Drawing on earlier industrial methods, the moving line sharply reduced assembly time and helped lower the price of the Model T. It changed the scale on which cars could be made and bought. The gains came with repetitive, exhausting work that many employees left. This achievement transformed both manufacturing and the daily experience of factory labour.',
    more: [
      'One early assembly line made part of the Model T’s ignition system. A photograph from 1913 shows workers fitting V-shaped magnets to flywheels. The magnets were part of a device called a magneto. It generated the electricity the engine needed to ignite its fuel.',
      'Keeping enough workers on the line proved difficult. In January 1914 Ford announced a plan that allowed workers to earn five dollars a day, including a share of the profits. The company hoped more of them would stay. Meanwhile the price of a Model T fell from 850 dollars in 1908 to 490 dollars in 1914.',
    ],
    sources: [
      { label: 'Library of Congress: Ford’s moving assembly line', url: 'https://guides.loc.gov/this-month-in-business-history/October/Ford' },
      { label: 'The Henry Ford: assembly line and workforce', url: 'https://www.thehenryford.org/collections/explore/sets/detail/lesson-the-moving-assembly-line-and-work-force' },
      { label: 'The Henry Ford: photograph of the magneto line', url: 'https://www.thehenryford.org/collections/explore/artifact/31264' },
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
    more: [
      'NASA established the Launch Operations Center on Merritt Island in 1962, giving the Apollo programme room to grow beside the launch pads at Cape Canaveral. The centre took President John F. Kennedy’s name the following year.',
      'Apollo 11 made one of its journeys on the ground. A giant vehicle on tracks called a crawler carried the Saturn V rocket out to launch pad 39A on 20 May 1969. Nearly two months passed between that trip and the flight to the Moon. The crew lifted off on 16 July. The crawler later carried the Space Shuttle.',
    ],
    sources: [
      { label: 'NASA: creating the Launch Operations Center', url: 'https://www.nasa.gov/history/creating-nasas-launch-operations-center/' },
      { label: 'NASA: Apollo 11 from assembly to launch', url: 'https://www.nasa.gov/missions/apollo/apollo-11/apollo-11-mission-overview/' },
      { label: 'Smithsonian: a tread from the crawler', url: 'https://www.si.edu/object/tread-crawler-transporter-saturn-v-rocket%3Anasm_A19730875000' },
    ],
  },
  Fab18: {
    title: 'Fab 18', place: 'Tainan, Taiwan', period: '3nm volume production milestone in 2022',
    summary: 'At Fab 18, TSMC brought its 3nm chipmaking process into volume production in 2022. The advance made denser logic and lower power use possible compared with the company’s preceding 5nm process. A semiconductor fabrication plant turns intricate designs into chips that can be manufactured repeatedly at scale. Its importance lies in that productive capability, built through specialised equipment and engineering. The long-term historical significance of this recent achievement is still unfolding.',
    more: [
      'The Taiwan Semiconductor Manufacturing Company makes chips that other companies design. When it broke ground for Fab 18, it planned to make chips there using a process it called 5nm. By December 2022 the same site housed production of a newer generation called 3nm as well.',
      'What could a designer gain by changing processes? According to the company, the new process could fit more logic circuits in the same area. At the same speed, it could also use less power. The comparison describes what the factory could offer designers. The savings in a finished device depend on what they build.',
    ],
    sources: [
      { label: 'TSMC: Fab 18 production announcement', url: 'https://pr.tsmc.com/english/news/2986' },
      { label: 'TSMC: manufacturing for other companies', url: 'https://investor.tsmc.com/static/annualReports/2025/english/pdf/2025_tsmc_ar_e_ch2.pdf#page=2' },
      { label: 'TSMC: plans for Fab 18', url: 'https://pr.tsmc.com/english/news/1951' },
      { label: 'Central News Agency: the start of 3nm production', url: 'https://focustaiwan.tw/business/202212290013' },
    ],
  },
} satisfies Record<string, HistoryReading>;

/** Unknown subjects have no historical substitute. Callers keep their normal card. */
export function worldWonderHistory(kind: string): HistoryReading | undefined {
  return Object.hasOwn(WORLD_WONDER_HISTORY, kind)
    ? WORLD_WONDER_HISTORY[kind as keyof typeof WORLD_WONDER_HISTORY]
    : undefined;
}
