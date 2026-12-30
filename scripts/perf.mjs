// Repeatable performance gate. Prints a table and exits 1 when a limit breaks.
//   node scripts/perf.mjs            all scenes, about 20 s
//   node scripts/perf.mjs --json     the same numbers for a machine
// Limits on time are several times above a healthy laptop, so they catch a
// regression and not a busy machine. Counts are exact and have tight limits.
import { statSync } from 'node:fs';
import { Game, wasmPath, LEFT } from './lib/harness.mjs';

const FLOOR_LIGHT = 24;
const FRAMES = 60 * 60;

/** Plays without sense but without rest: sweeps, throws, lobs and dashes. */
function thrash(g, i) {
  const a = i * 0.031;
  g.mouse(g.w / 2 + Math.cos(a) * 420, g.h / 2 + Math.sin(a * 1.3) * 240);
  if (i % 14 === 0) g.mouseDown(LEFT);
  if (i % 14 === 9) g.mouseUp(LEFT);
  if (i % 60 === 30) g.down('Q');
  if (i % 60 === 31) g.up('Q');
  if (i % 100 === 50) g.down('E');
  if (i % 100 === 51) g.up('E');
  if (i % 300 === 80) g.down('F');
  if (i % 300 === 81) g.up('F');
  if (i % 240 === 0) g.down(i % 480 ? '5' : '6');
  if (i % 240 === 1) { g.up('5'); g.up('6'); }
  if (i % 130 === 20) g.down('Space');
  if (i % 130 === 21) g.up('Space');
  const k = ['W', 'D', 'S', 'A'][i / 45 & 3];
  if (i % 45 === 0) { for (const q of 'WASD') g.up(q); g.down(k); }
}
const SCENES = {
  'title at rest': { make: () => new Game().run(60 * 17), idle: true },
  'paused': { make: () => { const g = new Game().run(30); g.press('Enter'); g.run(60); g.press('Tab'); return g.run(150); }, idle: true, says: 'Paused' },
  'host overlay open': { make: () => { const g = new Game().run(60); g.active = false; return g.run(5); }, idle: true, silent: true },
  'wave 1': { wave: 1 },
  'wave 14, full build': { wave: 14 },
  'wave 14, light off': { wave: 14, tune: { [FLOOR_LIGHT]: 0 } },
  'wave 15 boss': { wave: 15 },
  'wave 9, played through': { wave: 9, bot: true },
  'test ground, attacked': { ground: true },
  'the compound': { site: 'The compound' },
  'the gate': { site: 'The gate' },
  'wave 30, 30 fps': { wave: 30, dt: 1000 / 30 },
};
const LIMITS = { p50: 1.0, p99: 3.0, uploadKB: 330, peakKB: 560, draws: 200, idleP50: 0.05, wasmKB: 1200, memMB: 5 };

const pct = (a, q) => a[Math.min(a.length - 1, a.length * q | 0)];
const rows = [], broken = [];
const gate = (scene, what, v, max) => { if (!(v <= max)) broken.push(`${scene}: ${what} is ${v}, limit ${max}`); };

function warm() { const g = new Game({ seed: 3 }).jump(14); for (let i = 0; i < 1500; i++) thrash(g, i); }
warm();
for (const [name, s] of Object.entries(SCENES)) {
  if (process.argv[2] && !name.includes(process.argv[2])) continue;
  const dt = s.dt ?? 1000 / 60, ms = [];
  let renders = 0, upload = 0, peak = 0, draws = 0, pcm = 0, mem = 0, restarts = -1;
  const n = s.idle ? 1800 : FRAMES;
  let g, seed = 11;
  for (let i = 0; i < n; i++) {
    // A run that ends starts again, so every sample is live play.
    if (g && !s.idle && i % 30 === 0 && g.has('Choose an upgrade')) g.press('1');
    if (!g || (!s.idle && i % 30 === 0 && !s.ground && !(s.site && !g.has('Same team again') && !g.has('Start the mission') && !g.has('New run')) && (!g.has('Base ') || g.has('You were hit')))) {
      if (g) { renders += g.renders; upload += g.upload; peak = Math.max(peak, g.uploadPeak); draws = Math.max(draws, g.draws); pcm += g.pcm; }
      g = s.idle ? s.make() : s.ground || s.site ? new Game({ seed: seed++ }).run(30) : new Game({ seed: seed++ }).jump(s.wave, s.tune);
      if (s.ground && i) throw Error('the test ground ended');
      if (s.ground) { g.click(...g.at('Range')); g.run(20); }
      if (s.site) { g.click(...g.at(s.site)); g.run(5); g.click(...g.at('Start the mission')); g.run(20); }
      if (s.says && !g.has(s.says)) throw Error(`${name}: scene did not open`);
      g.renders = g.upload = g.uploadPeak = g.draws = g.pcm = 0; restarts++;
    }
    if (s.ground && i % 900 === 60) g.press('N');
    if (s.bot) g.bot = true; else if (!s.idle) thrash(g, i);
    ms.push(g.step(dt));
  }
  renders += g.renders; upload += g.upload; peak = Math.max(peak, g.uploadPeak); draws = Math.max(draws, g.draws); pcm += g.pcm;
  mem = g.u8.length / 1048576;
  const mean = ms.reduce((a, b) => a + b) / n;
  ms.sort((a, b) => a - b);
  const r = { scene: name, frames: n, p50: +pct(ms, 0.5).toFixed(3), p95: +pct(ms, 0.95).toFixed(3), p99: +pct(ms, 0.99).toFixed(3), max: +ms[n - 1].toFixed(2), corePct: +(mean / dt * 100).toFixed(2), renders, uploadKB: Math.round(upload / Math.max(renders, 1) / 1024), peakKB: Math.round(peak / 1024), draws, audioPct: +(pcm / (n * dt * 24) * 100).toFixed(1), memMB: +mem.toFixed(2), restarts };
  rows.push(r);
  if (s.idle) { gate(name, 'renders', renders, 0); gate(name, 'p50 ms', r.p50, LIMITS.idleP50); if (s.silent) gate(name, 'audio %', r.audioPct, 0); }
  else {
    gate(name, 'p50 ms', r.p50, LIMITS.p50); gate(name, 'p99 ms', r.p99, LIMITS.p99);
    gate(name, 'mean upload KB', r.uploadKB, LIMITS.uploadKB); gate(name, 'peak upload KB', r.peakKB, LIMITS.peakKB);
    gate(name, 'draws', draws, LIMITS.draws); gate(name, 'audio drift %', Math.abs(r.audioPct - 100), s.bot ? 3 : 1);
  }
  gate(name, 'memory MB', r.memMB, LIMITS.memMB);
}
const wasmKB = +(statSync(wasmPath).size / 1024).toFixed(1);
gate('module', 'size KB', wasmKB, LIMITS.wasmKB);
if (process.argv.includes('--json')) console.log(JSON.stringify({ wasmKB, limits: LIMITS, rows, broken }, null, 1));
else { console.table(Object.fromEntries(rows.map(({ scene, ...r }) => [scene, r]))); console.log(`module ${wasmKB} KB`); }
if (broken.length) { console.error('FAILED\n  ' + broken.join('\n  ')); process.exit(1); }
console.log('all limits held');
