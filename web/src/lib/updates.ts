export const releases = "https://github.com/raquezha/kinsena/releases";
const latest = "https://api.github.com/repos/raquezha/kinsena/releases/latest";
export const build = process.env.NEXT_PUBLIC_KINSENA_BUILD;

export function compareStable(candidate: string, installed: string) {
  const parse = (version: string) => {
    if (!/^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) return null;
    const parts = version.replace(/^v/, "").split(".").map(Number);
    return parts.every(Number.isSafeInteger) ? parts : null;
  };
  const a = parse(candidate);
  const b = parse(installed);
  if (!a || !b) return null;
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return Math.sign(a[i] - b[i]);
  return 0;
}

async function read(url: string) {
  const response = await fetch(url, {
    cache: "no-store", credentials: "omit", referrerPolicy: "no-referrer",
    signal: AbortSignal.timeout(8000),
  });
  if (!response.ok) throw new Error("Unavailable");
  return response.json();
}

export async function webUpdate() {
  if (!build) return null;
  const info = await read("/build.json");
  if (typeof info.build !== "string" || !info.build) return null;
  return info.build !== build;
}

export async function serverUpdate() {
  const [health, release] = await Promise.all([read("/api/v1/health"), read(latest)]);
  if (release.prerelease || release.draft || typeof release.tag_name !== "string" ||
      typeof health.version !== "string") return null;
  const order = compareStable(release.tag_name, health.version);
  if (order === null) return null;
  return { installed: health.version, tag: release.tag_name, order };
}
