#!/usr/bin/env node
// A panic in one turn or thread must never end NEXUS (docs/changes/322). Two things would bring that back:
//   1. `panic = "abort"` in a Cargo profile: every `catch_unwind` then does nothing and the whole app dies.
//   2. `.lock().unwrap()` on a shared lock: after one panic while it was held, every later use panics too.
//      Use `.lock().unwrap_or_else(|e| e.into_inner())`.
// Test code is exempt. `--selftest` checks the rules on samples.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export const aborts = (toml) => /^\s*panic\s*=\s*["']abort["']/m.test(toml);

/** Line numbers of fragile lock calls outside comments and the file's test module. */
export function fragileLocks(source) {
  const tests = source.search(/^#\[cfg\((?:all\()?test[^\n]*\n(?:#\[[^\n]*\n)*(?:pub(?:\([^)]*\))? )?mod \w+\s*\{/m);
  const code = (tests < 0 ? source : source.slice(0, tests)).replace(/\/\/[^\n]*/g, "");
  return [...code.matchAll(/\.lock\(\)\s*\.(?:unwrap\(\)|expect\()/g)].map((m) => code.slice(0, m.index).split("\n").length);
}

function rustFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    if (e.isDirectory()) return e.name === "tests" ? [] : rustFiles(path);
    return e.name.endsWith(".rs") && !/^(tests|test_\w+|\w+_tests)\.rs$/.test(e.name) ? [path] : [];
  });
}

if (process.argv.includes("--selftest")) {
  const ok =
    aborts('[profile.release]\npanic = "abort"\n') &&
    !aborts('# panic = "abort"\npanic = "unwind"\n') &&
    fragileLocks("fn a() {\n  X.lock().unwrap();\n  X.lock()\n    .expect(\"x\");\n}\n").join() === "2,3" &&
    fragileLocks("// X.lock().unwrap()\nX.lock().unwrap_or_else(|e| e.into_inner());\n").length === 0 &&
    fragileLocks("#[cfg(test)]\nmod tests {\n  X.lock().unwrap();\n}\n").length === 0;
  console.log(ok ? "panic safety self-test: OK" : "panic safety self-test: FAILED");
  process.exit(ok ? 0 : 1);
}

const problems = [];
if (aborts(readFileSync(join(ROOT, "src-tauri/Cargo.toml"), "utf8"))) {
  problems.push('src-tauri/Cargo.toml: panic = "abort" turns any panic into a crash of the whole app');
}
for (const file of rustFiles(join(ROOT, "src-tauri/src"))) {
  for (const line of fragileLocks(readFileSync(file, "utf8"))) {
    problems.push(`${relative(ROOT, file)}:${line}: use .lock().unwrap_or_else(|e| e.into_inner())`);
  }
}
for (const p of problems) console.error(p);
console.log(problems.length ? `panic safety: ${problems.length} problem(s)` : "panic safety: OK");
process.exit(problems.length ? 1 : 0);
