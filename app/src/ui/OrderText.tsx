import { joinWontHappen } from '../orders';
import type { Order, PlayerView } from '../types';
import { Amounts } from './Amounts';
import { Icon } from './index';

/** An order's words (`describeOrder`) in a list, with the alert mark on a Join that won’t happen. */
export function OrderText({ order, view, text }: { order: Order; view: PlayerView; text: string }) {
  return <>{joinWontHappen(order, view) && <><Icon name="ui-alert" size={13} className="ui-mark" />{' '}</>}<Amounts text={text} /></>;
}
