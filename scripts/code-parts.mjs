#!/usr/bin/env node
// The parts of NEXUS for the clean-up of plan 328, and how each one measures. Every source file belongs to exactly one
// part: a file that fits none makes this fail, so nothing is forgotten.
//   node scripts/code-parts.mjs            the table
//   node scripts/code-parts.mjs <number>   the files of one part, and its functions over 100 lines
// "no result": places that throw away a result with `let _ =`. Tests are not counted. Python functions are not measured.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const FOLDERS = ["src-tauri/src", "frontend/src", "server", "scripts"];
const rust = (names) => new RegExp(`^src-tauri/src/(?:${names})(?:\\.rs$|/)`);
const ui = (names) => new RegExp(`^frontend/src/(?:${names})/`);

/** [name, patterns]. The first part that fits takes the file. */
const PARTS = [
  ["GitHub, projects and reviews", rust("github_\\w+|architect|reverse_engineer|app_probe|site_\\w+|locked_probe|luminance_probe|render_proxy|coderabbit\\w*|ai_review|repo_\\w+|return_review|foreground_review|pr_screen|symbol_extractor|brand_logo")],
  ["Cloud answers and keys", rust("router|thinker|task_model|gemini_live|ai_\\w+|cloud_refusals|api_keys|auth_vault|clause_stream|honest_reply|persona|pii_filter|usage_counter|worker_auth|admin_\\w+|brain_\\w+|lazy_brain|mcp_\\w+|webhook|network|improve|stream_bench|conversation|heartbeat|identity_state|telegram|x")],
  ["Speaking, sound and music", rust("tts\\w*|volume|voice_catalog|voice_queue|media_\\w+|mpris|song_resolve|spotify_web|youtube_center|speech_sync|hold_audio|alarm_ring|live_player|quiet|early_hello")],
  ["Programs, power and Windows", rust("app_registry|app_dirs|app_web_pref|command_executor|action_\\w+|power\\w*|battery_guard|keep_awake|focus_\\w+|window_\\w+|windows_settings|system_center|browser_\\w+|open_routing|laptop\\w*|device_\\w+|no_window|ram_probe|work_area|calibration|scan_window|activity_sites|reverse_scroll|diagnostics|circuit_lab|rea_browser")],
  ["Memory, mail, calendar and messages", rust("memcore|memory|google|notify\\w*|proactive_policy|reminder|voice_reminders|contacts_book|directions|location|maps_panel|place_card|fares|diary|email_brief|alert_prerender|meeting_detect|background_tasks|doc_reader|flows")],
  ["Coding agents", rust("agent_\\w+|coder|watch_\\w+|session_\\w+|typing\\w*")],
  ["Screen understanding", rust("vision|screen\\w*|ocr|local_pointer|owner_sentences|howto")],
  ["Desktop control and larger tasks", rust("ghost\\w*|live|shortcuts|desktop_\\w+|click_\\w+|control_tree|hands\\w*|hand|hand_eval|risk_words|sound_match|needs_yes|text_target|task_loop|task_desktop|task_run|remembered_steps")],
  ["Understanding sentences", rust("intent_parser|rephrase|nlu_\\w+|wordings|mode_intent|spoken_\\w+|translit|vocabulary|missed_intent_logger|unmatched|heard_commands|dictation\\w*|directed|typing_request|language")],
  ["Turn, start and windows", rust("orchestrator|center|command_center|commands|lib|main|util|boot|stage|tray|hotkey|dyn_windows|dwm_corners|panel_layout|sidebar_\\w+|live_glass|early_orb|latency|pipeline_bench")],
  ["Microphone, wake word and speech to text", rust("wake\\w*|local_wake_check|stt\\w*|lazy_stt|vad|turn_\\w+|early_\\w+|barge_\\w+|mic_\\w+|debug_mic|capture_audit|voice_\\w+|speaker_embed|acoustic_profile")],
  ["Command Hub (waits for the owner)", ui("settings-sidebar|settings")],
  ["Screens", /^frontend\/src\//],
  ["Worker, Python helpers and scripts", /^(?:server|scripts)\//],
];

const SKIP = /(?:^|\/)(?:node_modules|target|dist|__pycache__|tests?|__tests__|fixtures|\.wrangler|\.venv)\/|\.test\.|_tests?\.(?:rs|py)$|\/test_\w+\.py$|\.d\.ts$/;
const isCode = (file) => /\.(?:rs|tsx?|m?js|py)$/.test(file) && !SKIP.test(file);

function measure(file) {
  let text = readFileSync(join(ROOT, file), "utf8");
  if (file.endsWith(".rs")) text = text.split(/\n#\[cfg\((?:all\()?test\b[^\n]*\n(?:pub(?:\([^)]*\))? )?mod \w+ \{/)[0];
  const lines = text.split("\n");
  const long = [];
  lines.forEach((line, i) => {
    const m = /^(\s*)(?:pub(?:\([^)]*\))? |export (?:default )?)?(?:async )?(?:fn|function) (\w+)/.exec(line);
    const end = m ? lines.findIndex((l, j) => j > i && l === `${m[1]}}`) : -1;
    if (end - i + 1 > 100) long.push([end - i + 1, `${file}:${i + 1} ${m[2]}`]);
  });
  return { file, lines: lines.length, long, dropped: (text.match(/\blet _ =/g) ?? []).length };
}

const copied = new Map(
  readFileSync(join(ROOT, "scripts/baselines/copied-code.txt"), "utf8").split("\n").filter((l) => l && !l.startsWith("#"))
    .map((l) => l.trim().split(/\s+/)).map(([n, file]) => [file, Number(n)]),
);
const parts = PARTS.map(([name, pattern]) => ({ name, pattern, files: [] }));
const lost = [];
for (const folder of FOLDERS) {
  for (const e of readdirSync(join(ROOT, folder), { withFileTypes: true, recursive: true })) {
    const file = relative(ROOT, join(e.parentPath, e.name)).replaceAll("\\", "/");
    if (!e.isFile() || !isCode(file)) continue;
    const part = parts.find((p) => p.pattern.test(file));
    if (part) part.files.push(measure(file));
    else lost.push(file);
  }
}

const one = Number(process.argv[2]);
if (one) {
  const { name, files } = parts[one - 1];
  console.log(`${one}. ${name}`);
  for (const f of files.sort((a, b) => b.lines - a.lines)) console.log(`${String(f.lines).padStart(6)} ${f.file}`);
  for (const [n, where] of files.flatMap((f) => f.long).sort((a, b) => b[0] - a[0])) console.log(`${String(n).padStart(6)} lines long: ${where}`);
} else {
  console.log("| Part | Files | Lines | Functions over 100 lines | Copied lines | No result |\n|---|---:|---:|---:|---:|---:|");
  const sum = (files, f) => files.reduce((n, x) => n + f(x), 0);
  const row = (name, files) => console.log(`| ${name} | ${files.length} | ${sum(files, (f) => f.lines)} | ${sum(files, (f) => f.long.length)} | ${sum(files, (f) => copied.get(f.file) ?? 0)} | ${sum(files, (f) => f.dropped)} |`);
  parts.forEach((p, i) => row(`${i + 1}. ${p.name}`, p.files));
  row("All", parts.flatMap((p) => p.files));
}
if (lost.length) {
  console.error(`no part for: ${lost.join(", ")}`);
  process.exit(1);
}
