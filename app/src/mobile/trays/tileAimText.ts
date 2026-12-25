// What the phone's aim tray says while a tile is chosen on the map (docs/design/phone-native/02-spec.md, section 8,
// Tile choices): buying a tile or placing a world wonder. Before a tap it says what to tap and, for a tile, the price
// line the city page uses; once a tile is previewed it names the tile, its price and what it adds or gives up, and the
// tray's one filled button orders it. No JSX: the tray (trays/TileAim.tsx) only lays this out.
import { yieldsText } from '../../cityProgress';
import { tileWhere } from '../../cityTileBuy';
import { costInFactionYield, itemName, theName } from '../../data';
import { heldProgress, siteOption } from '../../ui/productionChoices';
import { improvementName, improvementSites } from '../../improvements';
import { hexEq, tileIndex } from '../../hex';
import { upperFirst } from '../../plural';
import { nileYields, tileYields } from '../../resources';
import type { CityView, Hex, ImprovementKind, Order, OrderError, PlayerView } from '../../types';
import { tilePurchasePreview } from '../../ui/productionPurchases';

type Place = { city: number; building: string | null; intent: 'build' | 'queue' | 'buy' | 'tile'; preview?: Hex | null; improvement?: ImprovementKind | null };

export interface TileAim {
  /** What a tap does now, or the previewed tile. */
  title: string;
  /** The previewed tile's price in Gold, shown beside the title. */
  price: number | null;
  /** One line under it: the price line before a tile is chosen, then what the tile adds or gives up. */
  sub: string;
  /** The line is a refusal (the treasury cannot pay). */
  short: boolean;
  /** The filled button's word once a tile is previewed (Buy, Build, Queue); null before. */
  confirm: string | null;
  /** Whether the previewed tile can be ordered. */
  ready: boolean;
}

const gold = (n: number) => n.toLocaleString('en-US');
/** Yields given up, as plain amounts ("2 Food, 1 Production"): a loss carries no plus sign. */
const amounts = (y: Parameters<typeof yieldsText>[0]) => yieldsText(y).replace(/(^|, )\+/g, '$1');
const VERB = { build: 'Build', queue: 'Queue', buy: 'Buy', tile: 'Buy' } as const;

export function tileAim(view: PlayerView, city: CityView, place: Place, orders: Order[], errors: OrderError[]): TileAim {
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const at = place.preview ?? null;
  if (place.intent === 'tile') {
    const buy = tilePurchasePreview(city, view, orders, errors);
    const tag = at ? buy.tags.find((t) => hexEq(t.tile, at)) : undefined;
    if (!at || !tag) {
      return { title: 'Tap a priced tile', price: null, short: false, confirm: null, ready: false,
        sub: buy.cheapest === null ? `${gold(buy.funds)} Gold to spend` : `From ${gold(buy.cheapest)} Gold (you have ${gold(buy.funds)})` };
    }
    const tile = view.tiles[tileIndex(at, view.width, view.height)];
    const adds = tile && faction ? yieldsText(nileYields(faction, tileYields(faction, tile))) : 'no yield';
    return { title: `Buy ${tileWhere(view, city, at)}`, price: tag.price, confirm: 'Buy', ready: tag.affordable && !view.finished,
      short: !tag.affordable,
      sub: tag.affordable ? `${adds === 'no yield' ? 'No yield' : adds} · tap the tile again to buy` : `You need ${gold(tag.price - buy.funds)} more Gold` };
  }
  const verbOf = VERB[place.intent];
  if (place.improvement) {
    // A terrain improvement: its free tiles are marked; the tray names the tapped one and what it adds there.
    const what = improvementName(place.improvement, null);
    const sites = improvementSites(city, orders, place.improvement);
    const site = at ? sites.find((o) => o.item.kind === 'Improvement' && hexEq(o.item.tile, at)) : undefined;
    if (!at || !site) {
      return { title: `Tap a marked tile for ${theName(what)}`, price: null, short: false, confirm: null, ready: false,
        sub: `${verbOf} in ${city.name} · ${sites.length} ${sites.length === 1 ? 'tile' : 'tiles'} to choose from` };
    }
    const gain = site.improvement?.gain ? yieldsText(nileYields(faction, site.improvement.gain)) : 'no yield';
    return { title: `${what}: ${tileWhere(view, city, at)}`, price: null, confirm: verbOf, ready: !view.finished, short: false,
      sub: `${gain === 'no yield' ? 'Adds no yield' : `Adds ${gain}`} · tap the tile again to ${verbOf.toLowerCase()}` };
  }
  const name = place.building ? itemName({ kind: 'Building', building: place.building as never }, faction) : 'the build';
  const sites = (city.detail?.options ?? []).filter((o) => o.item.kind === 'Wonder' && o.item.building === place.building);
  const site = at ? sites.find((o) => o.item.kind === 'Wonder' && hexEq(o.item.tile, at)) : undefined;
  const verb = VERB[place.intent];
  // Progress stays with its tile, so the tray says which one holds it.
  const held = siteOption(sites, () => false, city.detail?.producing);
  const kept = held ? heldProgress(held, city.detail?.producing) : 0;
  const paid = (n: number) => costInFactionYield(faction ?? 'India', n);
  if (!at || !site) {
    return { title: `Tap a marked tile for ${theName(name)}`, price: null, short: false, confirm: null, ready: false,
      sub: held?.item.kind === 'Wonder' && kept > 0 ? `${paid(kept)} of ${paid(held.cost)} kept on ${tileWhere(view, city, held.item.tile)}`
        : `${verb} in ${city.name} · ${sites.length} ${sites.length === 1 ? 'tile' : 'tiles'} to choose from` };
  }
  const lost = site.wonder?.lost;
  const givesUp = lost && yieldsText(lost) !== 'no yield' ? `gives up ${amounts(lost)}` : 'gives up nothing';
  return { title: `${name}: ${tileWhere(view, city, at)}`, price: null, confirm: verb, ready: !view.finished, short: false,
    sub: site === held && kept > 0 ? `${paid(kept)} of ${paid(site.cost)} kept here · ${givesUp}`
      : `${upperFirst(givesUp)} · tap the tile again to ${verb.toLowerCase()}` };
}
