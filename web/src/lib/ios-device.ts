/** iPhone, iPod, and iPad (including iPadOS desktop-class UA, which reports MacIntel). */
export function isIOSDevice(nav: { userAgent: string; platform?: string; maxTouchPoints?: number }) {
  if (/iP(hone|ad|od)/.test(nav.userAgent)) return true;
  return nav.platform === "MacIntel" && (nav.maxTouchPoints ?? 0) > 1;
}
