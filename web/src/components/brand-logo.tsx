/** The Kinsena mark: bold Bricolage 15 with Fraunces 30 badge on deep forest. */
export function BrandLogo({ size = 32 }: { size?: number }) {
  return (
    /* eslint-disable-next-line @next/next/no-img-element */
    <img
      src="/icon-192.png"
      width={size}
      height={size}
      alt=""
      aria-hidden="true"
      className="block shrink-0 rounded-[24%]"
    />
  );
}
