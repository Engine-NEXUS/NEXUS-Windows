#!/usr/bin/env node
// Long Rust functions may only shrink (docs/changes/322). A function over LIMIT lines must be listed in
// scripts/baselines/long-functions.txt with its size; a new one, or one that grew, fails.
// After making one shorter: node scripts/check-function-size.mjs --update (it refuses to add or raise an entry).
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const SRC = join(ROOT, "src-tauri/src");
const BASELINE = join(ROOT, "scripts/baselines/long-functions.txt");
const LIMIT = 300;

/** [name, lines] of every function longer than `limit`. A function ends at the `}` with the indent of its `fn`. */
export function longFunctions(source, limit = LIMIT) {
  const lines = source.split(/\r?\n/);
  const found = [];
  lines.forEach((line, i) => {
    const m = /^(\s*)(?:pub(?:\([^)]*\))? )?(?:const )?(?:async )?(?:unsafe )?(?:extern "[^"]*" )?fn (\w+)/.exec(line);
    if (!m || /[;}]\s*$/.test(line)) return;
    const end = lines.findIndex((l, j) => j > i && (l === `${m[1]}}` || (l.startsWith(`${m[1]})`) && l.endsWith(";"))));
    if (end - i + 1 > limit) found.push([m[2], end - i + 1]);
  });
  return found;
}

if (process.argv.includes("--selftest")) {
  const body = "    x();\n".repeat(5);
  const ok =
    JSON.stringify(longFunctions(`pub async fn big() {\n${body}}\nfn one() {}\nfn small() {\n}\n`, 5)) === '[["big",7]]' &&
    longFunctions(`trait T {\n    fn a(&self);\n}\n${body}`, 2).length === 0;
  console.log(ok ? "function size self-test: OK" : "function size self-test: FAILED");
  process.exit(ok ? 0 : 1);
}

const now = new Map();
for (const e of readdirSync(SRC, { withFileTypes: true, recursive: true })) {
  if (!e.isFile() || !e.name.endsWith(".rs")) continue;
  const path = join(e.parentPath, e.name);
  const file = relative(ROOT, path).replaceAll("\\", "/");
  for (const [name, size] of longFunctions(readFileSync(path, "utf8"))) {
    const key = `${file}::${name}`;
    now.set(key, Math.max(size, now.get(key) ?? 0));
  }
}
const allowed = new Map(
  readFileSync(BASELINE, "utf8").split(/\r?\n/).filter((l) => l && !l.startsWith("#"))
    .map((l) => l.trim().split(/\s+/)).map(([size, key]) => [key, Number(size)]),
);

const problems = [];
for (const [key, size] of now) {
  if (!allowed.has(key)) problems.push(`${key} has ${size} lines; new functions stay under ${LIMIT}`);
  else if (size > allowed.get(key)) problems.push(`${key} grew from ${allowed.get(key)} to ${size} lines`);
}
if (process.argv.includes("--update") && !problems.length) {
  const rows = [...now].sort((a, b) => b[1] - a[1]).map(([key, size]) => `${String(size).padStart(5)} ${key}`);
  const head = readFileSync(BASELINE, "utf8").split(/\r?\n/).filter((l) => l.startsWith("#"));
  writeFileSync(BASELINE, [...head, ...rows, ""].join("\n"));
}
for (const p of problems) console.error(p);
console.log(problems.length ? `function size: ${problems.length} problem(s)` : `function size: OK (${now.size} long functions left)`);
process.exit(problems.length ? 1 : 0);
