/** What this computer's keyboard calls the Alt key: Option on a Mac. */
export function altKeyName(ua: string = navigator.userAgent): 'Option' | 'Alt' {
  return /Macintosh/.test(ua) ? 'Option' : 'Alt';
}
