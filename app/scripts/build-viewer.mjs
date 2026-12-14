import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

// The Windows installer templates read the viewer beside the main executable:
//   syndocal.exe.viewer          -> syndocal-3d.exe
//   syndocal.exe.viewer-notices  -> licenses/Syndocal-3D-THIRD-PARTY.txt
// It is not a Tauri resource: those are pinned by hash and must exist before
// every compile, while the viewer is built from this source at bundle time.
export const viewerStagedSuffix = ".viewer";
export const viewerNoticesStagedSuffix = ".viewer-notices";

function run(command, args, cwd) {
  const result = spawnSync(command, args, { cwd, stdio: "inherit", windowsHide: true });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} ${args[0]} failed while preparing Syndocal 3D (${result.status}).`);
}

export function buildViewer() {
  if (process.platform !== "win32") return;
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
  const targetRoot = resolve(root, process.env.CARGO_TARGET_DIR || "target");
  const triple = process.env.TAURI_ENV_TARGET_TRIPLE;
  run("cargo", ["build", "--release", "--locked", "-p", "visualizer", "--features", "viewer", "--bin", "syndocal-3d"], root);
  const notices = mkdtempSync(join(tmpdir(), "syndocal-3d-notices-"));
  try {
    run("python", [join(root, "crates/visualizer/package.py"), "--notices", notices], root);
    // Tauri may bundle from the host-triple directory, as runtime staging does.
    for (const release of [join(targetRoot, "release"), ...(triple ? [join(targetRoot, triple, "release")] : [])]) {
      mkdirSync(release, { recursive: true });
      const main = join(release, "syndocal.exe");
      copyFileSync(join(targetRoot, "release", "syndocal-3d.exe"), main + viewerStagedSuffix);
      copyFileSync(join(notices, "THIRD_PARTY.txt"), main + viewerNoticesStagedSuffix);
    }
  } finally {
    rmSync(notices, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) buildViewer();
