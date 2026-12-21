import { NextRequest } from "next/server";

const API_ORIGIN = process.env.KINSENA_API_URL || "http://127.0.0.1:8081";

async function proxy(
  req: NextRequest,
  context: { params: Promise<{ path: string[] }> },
) {
  const { path } = await context.params;
  const target = new URL(`/api/v1/${path.join("/")}${req.nextUrl.search}`, API_ORIGIN);

  const origin = req.headers.get("origin");
  const incomingHost = req.headers.get("host");
  if (origin && incomingHost) {
    try {
      if (new URL(origin).host.toLowerCase() !== incomingHost.toLowerCase()) {
        return Response.json({ error: "Cross-site request blocked" }, { status: 403 });
      }
    } catch {
      return Response.json({ error: "Cross-site request blocked" }, { status: 403 });
    }
  }

  const headers = new Headers(req.headers);
  headers.delete("host");
  headers.delete("content-length");
  headers.set("host", target.host);
  if (headers.has("origin")) {
    headers.set("origin", target.origin);
  }

  const init: RequestInit = {
    method: req.method,
    headers,
    redirect: "manual",
  };

  if (req.method !== "GET" && req.method !== "HEAD") {
    init.body = await req.arrayBuffer();
  }

  const upstream = await fetch(target, init);
  const resHeaders = new Headers(upstream.headers);
  resHeaders.delete("content-encoding");
  resHeaders.delete("content-length");

  return new Response(upstream.body, {
    status: upstream.status,
    statusText: upstream.statusText,
    headers: resHeaders,
  });
}

export const GET = proxy;
export const POST = proxy;
export const PATCH = proxy;
export const PUT = proxy;
export const DELETE = proxy;
