import type { NextConfig } from "next";

const isExport = process.env.KINSENA_EXPORT === "1";
const apiOrigin = process.env.KINSENA_API_URL || "http://127.0.0.1:8081";

const nextConfig: NextConfig = {
  ...(isExport
    ? {
        output: "export" as const,
        trailingSlash: true,
        images: { unoptimized: true },
      }
    : {}),
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
  ...(isExport
    ? {}
    : {
        async rewrites() {
          return [
            {
              source: "/docs/:path*",
              destination: `${apiOrigin}/docs/:path*`,
            },
            {
              source: "/openapi.json",
              destination: `${apiOrigin}/openapi.json`,
            },
          ];
        },
      }),
};

export default nextConfig;
