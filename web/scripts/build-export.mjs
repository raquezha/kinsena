import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const apiDir = path.join(root, "src", "app", "api");
const stashDir = path.join(root, ".api-proxy-stash");

const hadApi = fs.existsSync(apiDir);
if (hadApi) {
  fs.rmSync(stashDir, { recursive: true, force: true });
  fs.renameSync(apiDir, stashDir);
}

try {
  execSync("next build", {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, KINSENA_EXPORT: "1" },
  });
} finally {
  if (hadApi && fs.existsSync(stashDir)) {
    fs.rmSync(apiDir, { recursive: true, force: true });
    fs.renameSync(stashDir, apiDir);
  }
}
