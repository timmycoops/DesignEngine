// The bridge's names (review of 10 Dec, structure item 5): every command the app calls is one the shell answers, and
// every command the shell has is registered and called. A name that drifts fails here, not as "command not found" in
// the running app. What a command takes and gives back is not checked here. Run with `pnpm test`.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

/** The shell's files that hold commands, and the name each goes by in `main.rs`. */
const SHELL = { commands: 'src-tauri/src/commands.rs', licence: 'src-tauri/src/licence.rs' };

/** Every `#[tauri::command]` function in the shell, as `module::name`. */
function written() {
  const names = [];
  for (const [module, path] of Object.entries(SHELL)) {
    for (const m of read(path).matchAll(/#\[tauri::command[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*pub(?:\([a-z]+\))?\s+(?:async\s+)?fn\s+([a-z0-9_]+)/g)) names.push(`${module}::${m[1]}`);
  }
  return names;
}

/** Every command `main.rs` registers, as `module::name`. */
function registered() {
  const main = read('src-tauri/src/main.rs');
  const list = main.match(/generate_handler!\[([\s\S]*?)\]/);
  assert.ok(list, 'main.rs has one generate_handler! list');
  return [...list[1].matchAll(/([a-z0-9_]+)::([a-z0-9_]+)/g)].map((m) => `${m[1]}::${m[2]}`);
}

/** The bridge with its comments taken out, so a name in a comment is not a call. */
function bridge() {
  return read('src/bridge.ts')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/^\s*\/\/.*$/gm, '');
}

/** Every name the bridge calls, in the order written. A call is `invoke('name'` or `invoke<Reply>('name'`. */
function called() {
  return [...bridge().matchAll(/\binvoke\s*(?:<[\s\S]*?>)?\(\s*'([a-z0-9_]+)'/g)].map((m) => m[1]);
}

const bare = (name) => name.split('::')[1];
const twice = (names) => [...new Set(names.filter((n, i) => names.indexOf(n) !== i))];

test('the shell has commands, and the readers below found them', () => {
  assert.ok(written().length > 100, `only ${written().length} commands found in the shell`);
  assert.ok(registered().length > 100, `only ${registered().length} commands found in main.rs`);
  assert.ok(called().length > 100, `only ${called().length} calls found in the bridge`);
});

test('every command written in the shell is registered, and every one registered is written', () => {
  const have = new Set(written());
  const listed = new Set(registered());
  assert.deepEqual([...have].filter((n) => !listed.has(n)), [], 'written with #[tauri::command] but missing from generate_handler!');
  assert.deepEqual([...listed].filter((n) => !have.has(n)), [], 'in generate_handler! but not a #[tauri::command] in that file');
  assert.deepEqual(twice(registered()), [], 'registered twice');
});

test('no two commands share a name, since the app calls them by name alone', () => {
  assert.deepEqual(twice(registered().map(bare)), []);
});

test('every command the app calls is one the shell answers', () => {
  const answered = new Set(registered().map(bare));
  assert.deepEqual([...new Set(called())].filter((n) => !answered.has(n)), []);
});

test('every command the shell answers is called by the app', () => {
  const asked = new Set(called());
  assert.deepEqual(registered().map(bare).filter((n) => !asked.has(n)), []);
});

test('every call in the bridge names its command in plain words, so none is missed above', () => {
  const calls = [...bridge().matchAll(/\binvoke\s*[<(]/g)].length;
  assert.equal(called().length, calls, 'a call to invoke whose command is not a plain quoted name');
});

test('the bridge is the only file that calls the shell', () => {
  const found = [];
  const walk = (dir) => {
    for (const entry of readdirSync(new URL(`../${dir}/`, import.meta.url), { withFileTypes: true })) {
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) walk(path);
      else if (/\.tsx?$/.test(entry.name) && path !== 'src/bridge.ts' && /from '@tauri-apps\/api\/core'/.test(read(path))) found.push(path);
    }
  };
  walk('src');
  assert.deepEqual(found, []);
});
