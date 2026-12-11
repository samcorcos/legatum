import { useEffect, useState } from 'react';

export const PHONE_LAYOUT_QUERY = '(max-width: 699px)';

export function usePhoneLayout() {
  const [phone, setPhone] = useState(() => typeof window !== 'undefined' && !!window.matchMedia?.(PHONE_LAYOUT_QUERY).matches);
  useEffect(() => {
    const media = window.matchMedia(PHONE_LAYOUT_QUERY);
    const update = () => setPhone(media.matches);
    update();
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, []);
  return phone;
}
