#!/usr/bin/env node
// Copied code may only shrink (docs/changes/325). A run of WINDOW or more equal lines that stands in two places counts;
// scripts/baselines/copied-code.txt holds how many lines of each file are such copies. A file with more of them fails:
// put the shared part in one function and call it twice. Blank lines, comments, imports and lone brackets do not count,
// nor do tests.
//   --list [part of a path]   shows every copy with both places
//   --update                  after removing copies (it refuses to add or raise an entry)
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const BASELINE = join(ROOT, "scripts/baselines/copied-code.txt");
const FOLDERS = ["src-tauri/src", "frontend/src", "server/worker/src"];
const WINDOW = 8;

/** [line number, text] of the lines that carry code, without the test modules. */
export function codeLines(source, rust) {
  const all = source.split(/\r?\n/);
  const out = [];
  for (let i = 0; i < all.length; i++) {
    if (rust && /^#\[cfg\((?:all\()?test\b/.test(all[i]) && /^(?:#\[|(?:pub(?:\([^)]*\))? )?mod \w+ \{)/.test(all[i + 1] ?? "")) {
      while (i < all.length && all[i] !== "}") i++;
      continue;
    }
    const line = all[i].trim();
    if (!/[A-Za-z0-9]/.test(line) || /^(?:\/\/|\/?\*|use |pub use |import |#\[|export \{)/.test(line)) continue;
    out.push([i + 1, line]);
  }
  return out;
}

/** Every place where WINDOW equal lines start again: Map of file -> Set of copied line numbers, and the pairs. */
export function findCopies(files, window = WINDOW) {
  const first = new Map();
  const copied = new Map();
  const pairs = [];
  const mark = (file, rows) => {
    const set = copied.get(file) ?? copied.set(file, new Set()).get(file);
    for (const [n] of rows) set.add(n);
  };
  for (const [file, lines] of files) {
    for (let i = 0; i + window <= lines.length; i++) {
      const rows = lines.slice(i, i + window);
      const key = rows.map((r) => r[1]).join("\n");
      const seen = first.get(key);
      if (!seen) first.set(key, { file, rows, i });
      // a repetitive block must not match itself one line further down
      else if (seen.file !== file || i - seen.i >= window) {
        mark(file, rows);
        mark(seen.file, seen.rows);
        const last = pairs.at(-1);
        const from = [seen.rows[0][0], rows[0][0]];
        const to = [seen.rows.at(-1)[0], rows.at(-1)[0]];
        if (last && last.a === seen.file && last.b === file && from[0] <= last.to[0] && from[1] <= last.to[1] && from[0] >= last.from[0]) last.to = to;
        else pairs.push({ a: seen.file, b: file, from, to });
      }
    }
  }
  return { copied, pairs };
}

if (process.argv.includes("--selftest")) {
  const block = Array.from({ length: 8 }, (_, i) => `    step_${i}();`).join("\n");
  const count = (...sources) => {
    const { copied } = findCopies(sources.map((s, i) => [`f${i}`, codeLines(s, true)]));
    return [...copied.values()].reduce((n, set) => n + set.size, 0);
  };
  const ok =
    count(`fn a() {\n${block}\n}\nfn b() {\n${block}\n}`) === 16 &&
    count(`fn a() {\n${block}\n}`, `fn b() {\n\n    // said again\n${block}\n}`) === 16 &&
    count(`fn a() {\n${block}\n}`, `#[cfg(test)]\nmod tests {\n${block}\n}`) === 0 &&
    count(`fn a() {\n${block}\n}`, `fn b() {\n${block.replace("step_3", "other")}\n}`) === 0;
  console.log(ok ? "copied code self-test: OK" : "copied code self-test: FAILED");
  process.exit(ok ? 0 : 1);
}

const files = [];
for (const folder of FOLDERS) {
  for (const e of readdirSync(join(ROOT, folder), { withFileTypes: true, recursive: true })) {
    const path = join(e.parentPath, e.name);
    const file = relative(ROOT, path).replaceAll("\\", "/");
    if (!e.isFile() || !/\.(rs|tsx?|m?js)$/.test(file) || /\.test\.|\/(?:tests?|__tests__|node_modules)\/|_tests?\.rs$|\.d\.ts$/.test(file)) continue;
    files.push([file, codeLines(readFileSync(path, "utf8"), file.endsWith(".rs"))]);
  }
}
files.sort((a, b) => (a[0] < b[0] ? -1 : 1));
const { copied, pairs } = findCopies(files);
const now = new Map([...copied].map(([file, set]) => [file, set.size]));
const total = [...now.values()].reduce((a, b) => a + b, 0);

if (process.argv.includes("--list")) {
  const part = process.argv[process.argv.indexOf("--list") + 1] ?? "";
  for (const p of pairs.filter((p) => p.a.includes(part) || p.b.includes(part)).sort((x, y) => y.to[1] - y.from[1] - (x.to[1] - x.from[1]))) {
    console.log(`${String(p.to[1] - p.from[1] + 1).padStart(4)} lines  ${p.a}:${p.from[0]}-${p.to[0]}  =  ${p.b}:${p.from[1]}-${p.to[1]}`);
  }
  console.log(`${total} copied lines in ${now.size} files`);
  process.exit(0);
}

const text = readFileSync(BASELINE, "utf8").split(/\r?\n/);
const allowed = new Map(
  text.filter((l) => l && !l.startsWith("#")).map((l) => l.trim().split(/\s+/)).map(([size, file]) => [file, Number(size)]),
);
const problems = [...now].filter(([file, size]) => size > (allowed.get(file) ?? 0))
  .map(([file, size]) => `${file} has ${size} copied lines, ${allowed.get(file) ?? 0} allowed (node scripts/check-copied-code.mjs --list ${file})`);
if (process.argv.includes("--update") && !problems.length) {
  const rows = [...now].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)).map(([file, size]) => `${String(size).padStart(5)} ${file}`);
  writeFileSync(BASELINE, [...text.filter((l) => l.startsWith("#")), ...rows, ""].join("\n"));
}
if (problems.length) {
  console.error(`copied code: FAILED\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`copied code: OK (${total} copied lines in ${now.size} files, none new)`);
