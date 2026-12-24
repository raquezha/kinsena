import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const apiDir = path.join(root, "src", "app", "api");
const stashDir = path.join(root, ".api-proxy-stash");

function moveDir(src, dest) {
  try {
    fs.renameSync(src, dest);
  } catch (err) {
    if (err && err.code === "EXDEV") {
      fs.cpSync(src, dest, { recursive: true });
      fs.rmSync(src, { recursive: true, force: true });
      return;
    }
    throw err;
  }
}

const build = crypto.randomUUID();
const hadApi = fs.existsSync(apiDir);
if (hadApi) {
  fs.rmSync(stashDir, { recursive: true, force: true });
  moveDir(apiDir, stashDir);
}

try {
  execSync("next build", {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, KINSENA_EXPORT: "1", NEXT_PUBLIC_KINSENA_BUILD: build },
  });
  fs.writeFileSync(path.join(root, "out", "build.json"), JSON.stringify({ build }));
} finally {
  if (hadApi && fs.existsSync(stashDir)) {
    fs.rmSync(apiDir, { recursive: true, force: true });
    moveDir(stashDir, apiDir);
  }
}
