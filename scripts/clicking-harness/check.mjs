// The quick check of clicking and of the four cursors, without Windows (about a minute with the build):
//   node scripts/clicking-harness/check.mjs [cases] [seed]
// 144 windows read from real programs (programs.tgz) with spoken requests, then plans with four cursors over them. Fails
// when fewer than 97 of 100 requests end at the right control, or when one plan goes wrong.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const [, , cases = "40000", seed = "1"] = process.argv;
const layouts = mkdtempSync(join(tmpdir(), "programs-"));
const run = (cmd, args) => {
  const r = spawnSync(cmd, args, { cwd: here, stdio: "inherit" });
  if (r.status !== 0) throw new Error(`${cmd} ${args[0]} failed`);
};
try {
  // a path of Windows with its colon would be taken for another computer
  const unpacked = spawnSync("tar", ["xzf", "-", "-C", "."], { cwd: layouts, input: readFileSync(join(here, "programs.tgz")) });
  if (unpacked.status !== 0) throw new Error("programs.tgz does not open");
  run("cargo", ["run", "--locked", "--release", "--quiet", "--bin", "windows", "--", "--layouts", layouts, "--cases", cases, "--seed", seed, "--least", "97"]);
  run("cargo", ["run", "--locked", "--release", "--quiet", "--bin", "plans", "--", "--layouts", layouts, "--cases", cases, "--seed", seed]);
} catch (e) {
  console.error(e.message);
  process.exitCode = 1;
} finally {
  rmSync(layouts, { recursive: true, force: true });
}
