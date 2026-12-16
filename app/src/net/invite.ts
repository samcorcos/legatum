import { BUILD_ID, buildUrl, newestUrl } from '../platform/versions';

/** The link that opens this build's Multiplayer and joins the room: the same version, so a friend never lands on a newer one. */
export function inviteLink(room: string): string {
  return BUILD_ID ? buildUrl(BUILD_ID, { join: room }) : newestUrl({ join: room });
}
