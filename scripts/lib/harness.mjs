// Runs stage/game.wasm without a browser, through the same wasm-v1 contract
// the Iris player uses. Shared by scripts/perf.mjs and scripts/input.mjs.
import { readFileSync } from 'node:fs';

export const wasmPath = new URL('../../stage/game.wasm', import.meta.url);
export const RENDER = 1, SAVE = 4, POINTS = 128;
export const KEY = { W: 0, A: 1, S: 2, D: 3, Space: 4, Shift: 5, E: 7, Q: 8, F: 9, R: 10, I: 14, Tab: 15, Up: 16, Down: 17, Left: 18, Right: 19, Enter: 20, Esc: 21, '1': 22, '2': 23, '3': 24, '4': 25, '5': 26, '6': 27, '7': 28, '8': 29, '9': 30, '0': 31, X: 32, Z: 33, '§': 54, H: 35, N: 37, C: 11, G: 12, V: 34, M: 36, K: 38, L: 39, Å: 43, J: 48, P: 49, T: 50, '-': 51, Ö: 62, Ä: 63 };
export const LEFT = 1, RIGHT = 2;

const module = new WebAssembly.Module(readFileSync(wasmPath));
const utf8 = new TextDecoder();

// Offsets into the save record; see write_save in src/game.rs.
const S = { hints: 7, flags: 9, live: 10, wave: 11, hp: 12, max: 13, perks: 17, perkCount: 56, tunes: 57 };
const PERK_MAX = [3, 2, 1, 2, 3, 1, 1, 1, 2, 2, 2, 1, 2, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 3, 1, 0, 2, 2, 2, 2, 1, 0, 0, 0, 0, 0, 0];

export class Game {
  constructor({ seed = 7, touch = false, w = 1280, h = 720, wasm = module } = {}) {
    this.ex = new WebAssembly.Instance(wasm, {}).exports;
    this.head = this.ex.init(seed, 0) >> 2;
    this.view();
    Object.assign(this, { w, h, touch, active: true, held: [0, 0], hit: [0, 0], mx: w / 2, my: h / 2, btn: 0, btnHit: 0, pts: new Map(), upload: 0, uploadPeak: 0, frames: 0, renders: 0, pcm: 0, draws: 0, saves: 0 });
  }
  view() {
    const b = this.ex.memory.buffer;
    if (this.u32?.buffer === b) return;
    this.u8 = new Uint8Array(b); this.u32 = new Uint32Array(b); this.f32 = new Float32Array(b);
  }
  down(k) { const b = KEY[k]; this.held[b >> 5] |= 1 << (b & 31); this.hit[b >> 5] |= 1 << (b & 31); }
  up(k) { const b = KEY[k]; this.held[b >> 5] &= ~(1 << (b & 31)); }
  press(k) { this.down(k); this.step(); this.up(k); this.step(); }
  mouse(x, y) { this.mx = x; this.my = y; }
  mouseDown(b = LEFT) { this.btn |= b; this.btnHit |= b; }
  mouseUp(b = LEFT) { this.btn &= ~b; }
  click(x, y) { this.mouse(x, y); this.step(); this.mouseDown(); this.step(); this.mouseUp(); this.step(); }
  finger(id, x, y) { const p = this.pts.get(id); this.pts.set(id, { x, y, flags: p ? p.flags : 1 }); }
  lift(id) { this.pts.get(id).flags |= 2; }
  tap(x, y) { this.finger(0, x, y); this.run(5); this.lift(0); this.run(2); }

  step(dt = 1000 / 60) {
    const { u32, f32 } = this, i = u32[this.head + 2] >> 2, t = u32[this.head + 31] >> 2;
    u32.fill(0, i, i + 32); u32.fill(0, t, t + 32);
    u32[i] = this.w; u32[i + 1] = this.h; f32[i + 2] = 1;
    u32[i + 3] = (this.touch ? 2 : 0) | (this.active ? 4 : 0) | 65536 | (this.bot ? 1 << 29 : 0);
    u32[i + 4] = this.held[0]; u32[i + 5] = this.held[1]; u32[i + 6] = this.hit[0]; u32[i + 7] = this.hit[1];
    f32[i + 10] = this.mx; f32[i + 11] = this.my; u32[i + 13] = this.btn | this.btnHit << 8;
    let n = 0;
    for (const [id, p] of this.pts) {
      const o = t + 1 + n++ * 3;
      u32[o] = id | p.flags << 16; f32[o + 1] = p.x; f32[o + 2] = p.y;
      if (p.flags & 2) this.pts.delete(id); else p.flags = 0;
    }
    u32[t] = n; this.hit = [0, 0]; this.btnHit = 0;
    const t0 = performance.now();
    const out = this.ex.step(dt);
    const ms = performance.now() - t0;
    this.view();
    this.frames++;
    this.pcm += this.u32[this.head + 23];
    if (!(out & POINTS)) throw Error('raw touch points were dropped');
    if (out & SAVE) this.saves++;
    if (out & RENDER) {
      this.renders++;
      let bytes = 0;
      for (let o = this.u32[this.head + 4] >> 2, e = o + (this.u32[this.head + 5] >> 2); o < e; o += 7) bytes += this.u32[o + 4] * 36 + this.u32[o + 6] * 4;
      this.upload += bytes;
      if (this.renders > 1) this.uploadPeak = Math.max(this.uploadPeak, bytes);
      this.draws = Math.max(this.draws, this.u32[this.head + 9]);
    }
    return ms;
  }
  run(n, dt) { for (let i = 0; i < n; i++) this.step(dt); return this; }

  /** Every string on the HUD. */
  text() {
    const out = [];
    for (let o = this.u32[this.head + 10] >> 2, e = o + (this.u32[this.head + 11] >> 2); o < e;) {
      const kind = this.u32[o] & 0xffff;
      if (kind !== 3) { o += kind === 1 ? 6 : 11; continue; }
      const p = this.u32[o + 5];
      out.push({ s: utf8.decode(this.u8.subarray(p, p + this.u32[o + 6])), x: this.f32[o + 1], y: this.f32[o + 2] });
      o += 7;
    }
    return out;
  }
  has(s) { return this.text().some(t => t.s.includes(s)); }
  /** Centre of a labelled button, for clicking it as a person would. */
  at(s) { const t = this.text().find(t => t.s === s); if (!t) throw Error(`no "${s}" on screen: ${this.text().map(t => t.s).join(' | ')}`); return [t.x + 4, t.y + 6]; }

  save() { const n = this.ex.write_save(); this.view(); const p = this.u32[this.head + 20] >> 2; return this.u32.slice(p, p + (n >> 2)); }
  load(words) { this.u32.set(words, this.u32[this.head + 20] >> 2); return this.ex.load_save(words.length * 4); }
  get hints() { return this.save()[S.hints]; }

  /** Loads a save that stands at `wave` with a full build, then continues it. */
  jump(wave, tune = {}) {
    const s = this.save();
    s[S.live] = 1; s[S.wave] = wave; s[S.hp] = s[S.max] = 12; s[S.hints] = 8191; s[S.flags] |= 16; // every weapon
    PERK_MAX.forEach((n, i) => { s[S.perks + i] = n; });
    const f = new Float32Array(s.buffer);
    for (const [i, v] of Object.entries(tune)) f[S.tunes + +i] = v;
    s[2] = fnv(s.subarray(3));
    if (!this.load(s)) throw Error('crafted save was refused');
    this.run(30).press('Enter');
    if (!this.has(`Base ${wave}`)) throw Error('did not continue at wave ' + wave);
    return this;
  }
}
export function fnv(w) { let h = 0x811c9dc5; for (const x of w) h = Math.imul(h ^ x, 16777619) >>> 0; return h; }
