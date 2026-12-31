// Breaks the rules of the four cursors on purpose, one at a time, in a copy, and shows that the simulation notices each.
// node break.mjs <layouts>[,<layouts>] [cases]
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const [, , layouts, cases = "60000"] = process.argv;
const full = layouts.split(",").map((l) => resolve(l)).join(",");
const BROKEN = {
  "wrong order": ["self.items[n].needs.iter().all(|b| self.items[*b].state == State::Done)", "{ let _ = n; true }"],
  "carries on after a press without effect": ['Pressed::NoEffect => State::Failed("nothing changed after the press".into())', "Pressed::NoEffect => State::Done"],
  "no stop": ["                self.stopped = Some(why);", "                let _ = why;"],
  "does not ask": ["if let Some((n, question)) = held", "if let (Some((n, question)), true) = (held"],
  "asks, but goes on meanwhile": ["if self.asked.is_some() || self.finished()", "if self.finished()"],
  "order inside a window forgotten": ["if !needs[*n].contains(before) {", "if false && !needs[*n].contains(before) {"],
  "real mouse not alone": ["if i.front && pressing ||", "if false && pressing ||"],
  "keeps the old places after a press": ["            i.spot = None;\n            i.look_at = now;\n        }\n        let i = &mut self.items[n];", "            i.look_at = now;\n        }\n        let i = &mut self.items[n];"],
  "forgets a program that hangs": ["            if hangs {\n                i.looking = false;\n            }\n", ""],
  "says done without looking": ["if done == all {", "if done <= all {"],
};
const dir = mkdtempSync(join(tmpdir(), "hands-"));
let missed = 0;
try {
  cpSync(here, join(dir, "scripts/clicking-harness"), { recursive: true, filter: (f) => !f.includes("target") && !f.endsWith(".tgz") });
  for (const f of ["click_target.rs", "control_tree.rs", "desktop_control.rs", "hands.rs", "hands_desk.rs", "risk_words.rs", "sound_match.rs", "sound_match_cmudict.txt"]) cpSync(join(root, `src-tauri/src/${f}`), join(dir, `src-tauri/src/${f}`));
  const file = join(dir, "src-tauri/src/hands.rs");
  const good = readFileSync(file, "utf8").replace(/\r\n/g, "\n");
  const run = (text) => {
    writeFileSync(file, text);
    const env = { ...process.env, CARGO_TARGET_DIR: join(dir, "target") };
    const built = spawnSync("cargo", ["build", "--release", "--bin", "plans"], { cwd: join(dir, "scripts/clicking-harness"), env, encoding: "utf8" });
    if (built.status !== 0) throw new Error(built.stderr.split("\n").filter((l) => l.startsWith("error")).join("\n"));
    const ran = spawnSync(join(dir, "target/release/plans"), ["--layouts", full, "--cases", cases, "--seed", "5"], { encoding: "utf8" });
    return { ok: ran.status === 0, what: ran.stdout.split("\n").filter((l) => /^ +\d+ {2}/.test(l)).map((l) => l.trim().replace(/ +/, "x ")).slice(0, 3).join("; ") };
  };
  console.log(`as it is: ${run(good).ok ? "nothing wrong" : "WRONG"}`);
  for (const [name, [from, to]] of Object.entries(BROKEN)) {
    if (good.split(from).length !== 2) throw new Error(`"${name}" does not fit hands.rs any more`);
    let text = good.replace(from, to);
    if (name === "does not ask") text = text.replace("costs(&self.items[*n]).map(|q| (*n, q))) {", "costs(&self.items[*n]).map(|q| (*n, q))), false) {");
    const r = run(text);
    if (r.ok) missed += 1;
    console.log(`${r.ok ? "NOT NOTICED" : "noticed"}  ${name}: ${r.what}`);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
process.exit(missed ? 1 : 0);
