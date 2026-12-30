// A small stand-in for the Iris Games player, so RFL can be tried from
// one page. It serves the parts of the wasm-v1 contract the game uses: input,
// raw touch points, scene, HUD, PCM audio and saves. It is not the Iris player,
// and passing here never replaces a check in the real one.
{
const $ = id => document.getElementById(id);
const canvas = $('gl'), hudCanvas = $('hud'), root = document.documentElement;
const fail = m => { $('fail').hidden = false; $('fail').textContent = m; };

const SAVE_KEY = 'crossflow/v1'; // the old name on purpose: saves from before the new one go on
const RENDER = 1, SAVE = 4;
const IN_TOUCH = 2, IN_ACTIVE = 4, IN_SKIP = 256, IN_POINTS = 65536;

// ---- renderer ------------------------------------------------------------
const VS = `#version 300 es
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNormal; layout(location=3) in vec4 aColor;
uniform mat4 uView, uModel;
out vec4 vColor; out vec3 vNormal;
void main(){ vColor=aColor; vNormal=mat3(uModel)*aNormal; gl_Position=uView*uModel*vec4(aPos,1.0); }`;
const FS = `#version 300 es
precision highp float;
in vec4 vColor; in vec3 vNormal;
uniform vec4 uTint; uniform vec3 uSun, uSunColor, uAmbient; uniform bool uLit;
out vec4 color;
void main(){
  color=vColor*uTint;
  if(uLit){ vec3 n=normalize(vNormal); color.rgb*=uAmbient*(0.88+0.2*n.y)+uSunColor*max(dot(n,uSun),0.0); }
}`;
const SKY_VS = `#version 300 es
out float t; void main(){ vec2 p=vec2(gl_VertexID==1?3.0:-1.0,gl_VertexID==2?3.0:-1.0); t=p.y*0.5+0.5; gl_Position=vec4(p,1.0,1.0); }`;
const SKY_FS = `#version 300 es
precision mediump float; in float t; uniform vec3 uTop,uLow; out vec4 color; void main(){ color=vec4(mix(uLow,uTop,t),1.0); }`;

const gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'low-power' });
let prog, sky, u, us, meshes;
function program(vs, fs) {
  const p = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p) || 'shader failed');
  return p;
}
function setupGl() {
  prog = program(VS, FS); sky = program(SKY_VS, SKY_FS);
  u = {}; for (const n of ['uView', 'uModel', 'uTint', 'uSun', 'uSunColor', 'uAmbient', 'uLit']) u[n] = gl.getUniformLocation(prog, n);
  us = { top: gl.getUniformLocation(sky, 'uTop'), low: gl.getUniformLocation(sky, 'uLow') };
  meshes = new Map();
  gl.enable(gl.DEPTH_TEST); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
}
const rgb = c => [(c & 255) / 255, (c >> 8 & 255) / 255, (c >> 16 & 255) / 255];

function upload(ptr, len) {
  for (let o = ptr >> 2, end = (ptr + len) >> 2; o < end; o += 7) {
    if (U32[o] !== 1) throw Error('Unsupported mesh op ' + U32[o]);
    const [, id, flags, vp, vn, ip, inn] = U32.subarray(o, o + 7);
    let m = meshes.get(id);
    if (!m) {
      m = { vao: gl.createVertexArray(), vb: gl.createBuffer(), ib: gl.createBuffer(), n: 0, flags };
      meshes.set(id, m);
      gl.bindVertexArray(m.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, m.vb); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ib);
      gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 36, 0);
      gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 36, 12);
      gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, 36, 32);
    }
    gl.bindVertexArray(m.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, m.vb);
    gl.bufferData(gl.ARRAY_BUFFER, U8.subarray(vp, vp + vn * 36), gl.DYNAMIC_DRAW);
    if (inn) gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, U32.subarray(ip >> 2, (ip >> 2) + inn), gl.DYNAMIC_DRAW);
    m.indexed = inn > 0; m.n = inn || vn; m.flags = flags;
    stats.upload += vn * 36 + inn * 4;
  }
}
function render() {
  const s = U32[head + 3] >> 2, d0 = U32[head + 8] >> 2, count = U32[head + 9];
  upload(U32[head + 4], U32[head + 5]);
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.depthMask(true); gl.disable(gl.BLEND);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  if (U32[s + 19] & 2) {
    gl.disable(gl.DEPTH_TEST); gl.useProgram(sky);
    gl.uniform3fv(us.top, rgb(U32[s + 25])); gl.uniform3fv(us.low, rgb(U32[s + 26]));
    gl.drawArrays(gl.TRIANGLES, 0, 3); gl.enable(gl.DEPTH_TEST);
  }
  gl.useProgram(prog);
  gl.uniformMatrix4fv(u.uView, false, F32, s, 16);
  const sun = F32.subarray(s + 20, s + 23), l = Math.hypot(...sun) || 1;
  gl.uniform3f(u.uSun, sun[0] / l, sun[1] / l, sun[2] / l);
  gl.uniform3fv(u.uSunColor, rgb(U32[s + 28])); gl.uniform3fv(u.uAmbient, rgb(U32[s + 29]));
  const pass = blended => {
    for (let i = 0, o = d0; i < count; i++, o += 20) {
      const m = meshes.get(U32[o]); if (!m || !m.n) continue;
      const f = U32[o + 1];
      if (!!(f & 1 || m.flags & 2) !== blended) continue;
      const t = U32[o + 2] || 0xffffffff; // zero means untinted
      gl.uniform4f(u.uTint, (t & 255) / 255, (t >> 8 & 255) / 255, (t >> 16 & 255) / 255, (t >>> 24) / 255);
      gl.uniform1i(u.uLit, f & 2 || m.flags & 4 ? 0 : 1);
      if (f & 4 || m.flags & 8) gl.disable(gl.CULL_FACE); else gl.enable(gl.CULL_FACE);
      gl.uniformMatrix4fv(u.uModel, false, F32, o + 4, 16);
      gl.bindVertexArray(m.vao);
      if (m.indexed) gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0); else gl.drawArrays(gl.TRIANGLES, 0, m.n);
    }
  };
  pass(false);
  gl.enable(gl.BLEND); gl.depthMask(false); pass(true); gl.depthMask(true);
  stats.draws = count;
}

// ---- HUD -----------------------------------------------------------------
const ctx = hudCanvas.getContext('2d'), utf8 = new TextDecoder();
const css = c => `rgba(${c & 255},${c >> 8 & 255},${c >> 16 & 255},${((c >>> 24) / 255).toFixed(3)})`;
// Pictures the game made or carries: number, size, plain RGBA.
const pictures = new Map();
function pictureOps() {
  for (let o = U32[head + 6] >> 2, end = o + (U32[head + 7] >> 2); o < end; o += 4) {
    const w = U32[o + 1] & 0xffff, h = U32[o + 1] >>> 16, c = document.createElement('canvas');
    if ((U32[o] & 0xffff) !== 1 || U32[o + 2] & 8) throw Error('Unsupported picture');
    c.width = w; c.height = h;
    c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(U8.slice(U32[o + 3], U32[o + 3] + w * h * 4)), w, h), 0, 0);
    pictures.set(U32[o] >>> 16, c); hudDirty = true;
  }
}
let lastHud = new Uint32Array(0), hudDirty = true;
function hud() {
  const o0 = U32[head + 10] >> 2, n = U32[head + 11] >> 2;
  let same = !hudDirty && n === lastHud.length;
  for (let i = 0; same && i < n; i++) same = U32[o0 + i] === lastHud[i];
  if (same) return;
  lastHud = U32.slice(o0, o0 + n); hudDirty = false; stats.huds++;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.textBaseline = 'top';
  for (let o = o0; o < o0 + n;) {
    const op = U32[o], kind = op & 0xffff;
    if (kind === 1) { ctx.fillStyle = css(U32[o + 5]); ctx.fillRect(F32[o + 1], F32[o + 2], F32[o + 3], F32[o + 4]); o += 6; continue; }
    if (kind === 2) {
      // As in the player: only the alpha of the tint counts.
      const p = pictures.get(op >>> 16), [x, y, w, h, u0, v0, u1, v1] = F32.subarray(o + 1, o + 9);
      if (p) { ctx.globalAlpha = (U32[o + 9] >>> 24) / 255; ctx.imageSmoothingQuality = 'high'; ctx.drawImage(p, u0 * p.width, v0 * p.height, (u1 - u0) * p.width, (v1 - v0) * p.height, x, y, w, h); ctx.globalAlpha = 1; }
      o += 11; continue;
    }
    if (kind !== 3) throw Error('Unsupported HUD op ' + kind);
    const [x, y, size] = F32.subarray(o + 1, o + 4), flags = op >>> 24;
    const text = utf8.decode(U8.slice(U32[o + 5], U32[o + 5] + U32[o + 6]));
    ctx.font = `${flags & 1 ? 650 : 500} ${size}px Outfit, system-ui, sans-serif`;
    ctx.textAlign = ['left', 'center', 'right'][op >> 16 & 255];
    if (flags & 2) { ctx.fillStyle = '#000a'; ctx.fillText(text, x + 1.5, y + 1.5); }
    ctx.fillStyle = css(U32[o + 4]); ctx.fillText(text, x, y);
    o += 7;
  }
}
document.fonts?.ready.then(() => { hudDirty = true; });

// ---- sound: the context runs at the game's own rate, so blocks join exactly
let audio, playAt = 0;
function unlock() {
  if (!audio) try { audio = new AudioContext({ sampleRate: U32[head + 24], latencyHint: 'interactive' }); } catch { return; }
  if (audio.state === 'suspended' || audio.state === 'interrupted') {
    // Let another real gesture retry if the OS still owns the audio route.
    void audio.resume().catch(() => {});
  }
}
function sound() {
  const n = U32[head + 23];
  if (!audio || audio.state !== 'running' || !n) return;
  const buf = audio.createBuffer(2, n, audio.sampleRate), p = U32[head + 22] >> 1;
  const l = buf.getChannelData(0), r = buf.getChannelData(1);
  for (let i = 0; i < n; i++) { l[i] = I16[p + i * 2] / 32768; r[i] = I16[p + i * 2 + 1] / 32768; }
  const now = audio.currentTime;
  if (playAt < now + 0.004 || playAt > now + 0.25) playAt = now + 0.045;
  const src = audio.createBufferSource();
  src.buffer = buf; src.connect(audio.destination); src.start(playAt);
  playAt += n / audio.sampleRate;
}

// ---- input ---------------------------------------------------------------
const CODES = { KeyW: 0, KeyA: 1, KeyS: 2, KeyD: 3, Space: 4, ShiftLeft: 5, ShiftRight: 5, KeyE: 7, KeyQ: 8, KeyF: 9, Tab: 15, KeyR: 10, KeyI: 14, ArrowUp: 16, ArrowDown: 17, ArrowLeft: 18, ArrowRight: 19, Enter: 20, Escape: 21, Digit1: 22, Digit2: 23, Digit3: 24, Digit4: 25, Digit5: 26, Digit6: 27, Digit7: 28, Digit8: 29, Digit9: 30, Digit0: 31, KeyX: 32, KeyZ: 33, Backquote: 54, IntlBackslash: 54, KeyH: 35, KeyN: 37, KeyC: 11, KeyG: 12, KeyB: 13, KeyV: 34, KeyM: 36, KeyK: 38, KeyL: 39, BracketLeft: 43, KeyJ: 48, KeyP: 49, KeyT: 50, Slash: 51, Period: 52, Semicolon: 62, Quote: 63 };
const IN_WIDE_KEYS = 1 << 30; // tells the game that Ö and Ä arrive here; the Iris player drops them
const IN_BOT = /[?&]watch\b/.test(location.search) ? 1 << 29 : 0; // the game plays itself, for looking at it
const held = [0, 0], pressed = [0, 0], mouse = { x: 0, y: 0, dx: 0, dy: 0, wheel: 0, b: 0, p: 0 };
const touches = new Map();
let touch = matchMedia('(pointer: coarse)').matches || navigator.maxTouchPoints > 0 && innerWidth < 1000, open = false;
const setTouch = on => { touch = on; root.classList.toggle('touch', on); $('info').textContent = on ? '?' : 'Controls'; keysList(); };
addEventListener('keydown', e => {
  const k = CODES[e.code];
  if (open) { if (e.code === 'Escape') show(false); return; }
  if (k === undefined || e.metaKey || e.ctrlKey || e.target.closest?.('button')) return;
  e.preventDefault(); unlock();
  if (!e.repeat) pressed[k >> 5] |= 1 << (k & 31);
  held[k >> 5] |= 1 << (k & 31);
});
addEventListener('keyup', e => { const k = CODES[e.code]; if (k !== undefined) held[k >> 5] &= ~(1 << (k & 31)); });
const release = () => { held.fill(0); mouse.b = 0; for (const t of touches.values()) t.flags |= 2; };
addEventListener('blur', release);
canvas.addEventListener('pointerdown', e => {
  if (e.pointerType === 'touch') {
    if (!touch) setTouch(true);
    const used = new Set([...touches.values()].map(t => t.id));
    let id = 0; while (used.has(id)) id++;
    if (id < 10) touches.set(e.pointerId, { id, flags: 1, x: e.clientX, y: e.clientY });
  } else {
    if (touch) setTouch(false);
    move(e); buttons(e);
  }
  try { canvas.setPointerCapture(e.pointerId); } catch {}
  canvas.ownerDocument.activeElement?.blur?.();
  self.focus(); unlock();
});
// Browsers say "pointerdown" only for the first of several buttons: the others
// come as moves, and `buttons` has them all (left 1, right 2, middle 4).
function buttons(e) { const b = e.buttons & 7; mouse.p |= b & ~mouse.b; mouse.b = b; }
function move(e) { mouse.dx += e.clientX - mouse.x; mouse.dy += e.clientY - mouse.y; mouse.x = e.clientX; mouse.y = e.clientY; }
canvas.addEventListener('pointermove', e => {
  if (e.pointerType !== 'touch') { move(e); buttons(e); return; }
  const t = touches.get(e.pointerId); if (t) { t.x = e.clientX; t.y = e.clientY; }
});
for (const n of ['pointerup', 'pointercancel']) canvas.addEventListener(n, e => {
  if (n === 'pointerup') unlock();
  const t = touches.get(e.pointerId);
  if (t) { if (n === 'pointerup') { t.x = e.clientX; t.y = e.clientY; } t.flags |= 2; } else if (e.pointerType !== 'touch') buttons(e);
});
// Touch releases can be the first activation the browser accepts.
for (const name of ['touchend', 'click']) canvas.addEventListener(name, unlock, { passive: true });
canvas.addEventListener('contextmenu', e => e.preventDefault());
canvas.addEventListener('wheel', e => { mouse.wheel += e.deltaY; e.preventDefault(); }, { passive: false });

function keysList() {
  const rows = touch
    ? [['Drag left side', 'Move, hold at the edge to run'], ['Push and hold right side', 'Shoot'], ['Disc button', 'Hold to lock targets, let go to send it'], ['Throw', 'Drag toward your target. Release to throw.'], ['Bottom strips', 'Tap to cycle weapons or change what you throw.'], ['Knife button', 'Near an enemy: tap to stab, hold behind them to turn them'], ['Squad at the top', 'Tap one to pick, again for a menu of orders'], ['Jump button', 'Up on low green blocks'], ['Swipe left side', 'Dash']]
    : [['WASD', 'Move, twice to sprint'], ['L P Ö Ä', 'Shoot left, up, down, right'], ['Arrows', 'Shoot, with help aiming'], ['Mouse', 'Aim and shoot. Held on a target for 2 s it hits dead on'], ['V', 'Knife. Hold it near someone who has not seen you to turn them'], ['Left Shift', 'Crouch. Again: lie flat. Again: get up'], ['Space', 'Jump over low green walls'], ['E', 'Throw a grenade, hold to aim'], ['Z', 'Change what E throws: grenade, flashbang, smoke'], ['1 to 4', 'Pick one of your squad. Again, or held: a menu of orders'], ['X or the key left of 1', 'Pick the whole squad. Again: their menu'], ['R', 'Turn a barricade while you place it'], ['Right button', 'Send the next one, or hold for the closest. Drag a soldier to a place. Holding one, two left clicks mark his sector of fire'], ['G', 'They stay, or follow'], ['F', 'Big bomb, breaks walls'], ['Q', 'Seeker disc: hold to lock targets, let go to send it'], ['5 to 0, H or wheel', 'Pistol, Magnum, machine gun, heavy gun, shotgun, laser gun, H bazooka'], ['C', 'Motion scanner on or off'], ['B', 'Light on your weapon on or off'], ['R', 'Reload'], ['Tab', 'Pause, and choose I J K L instead'], ['T', 'Sliders in the lab'], ['M', 'Music']];
  $('keys').innerHTML = rows.map(r => `<dt>${r[0]}</dt><dd>${r[1]}</dd>`).join('');
}
function show(on) {
  open = on; $('card').hidden = !on; release();
  const n = stats.frames || 1;
  if (on) $('cost').textContent = `Last second: ${stats.fps} frames, ${stats.stepMs.toFixed(2)} ms of game code per frame, ${stats.draws} draws. Memory ${(U8.length / 1048576).toFixed(1)} MB. While this card is open the game does no work.`;
  (on ? $('back') : canvas).focus?.();
}
$('info').onclick = () => show(true);
$('back').onclick = () => show(false);

// ---- loop ----------------------------------------------------------------
let ex, head, U8, U32, F32, I16, width = 1, height = 1, dpr = 1, last = 0, lost = false;
const stats = { frames: 0, renders: 0, huds: 0, draws: 0, upload: 0, stepMs: 0, fps: 0, steps: 0, ms: 0 };
function views() {
  if (U8 && U8.buffer === ex.memory.buffer) return;
  const b = ex.memory.buffer; U8 = new Uint8Array(b); U32 = new Uint32Array(b); F32 = new Float32Array(b); I16 = new Int16Array(b);
}
function resize() {
  const w = innerWidth, h = innerHeight, r = Math.min(devicePixelRatio || 1, 2);
  if (w === width && h === height && r === dpr) return;
  width = w; height = h; dpr = r; hudDirty = true;
  for (const c of [canvas, hudCanvas]) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
}
function writeInput() {
  const i = U32[head + 2] >> 2, t = U32[head + 31] >> 2;
  U32.fill(0, i, i + 32); U32.fill(0, t, t + 32);
  U32[i] = width; U32[i + 1] = height; F32[i + 2] = dpr;
  U32[i + 3] = (touch ? IN_TOUCH : 0) | (open || lost ? 0 : IN_ACTIVE) | (lost ? IN_SKIP : 0) | IN_POINTS | IN_WIDE_KEYS | IN_BOT;
  U32[i + 4] = held[0]; U32[i + 5] = held[1]; U32[i + 6] = pressed[0]; U32[i + 7] = pressed[1];
  F32[i + 8] = mouse.dx; F32[i + 9] = mouse.dy; F32[i + 10] = mouse.x; F32[i + 11] = mouse.y; F32[i + 12] = mouse.wheel;
  U32[i + 13] = mouse.b | mouse.p << 8;
  let n = 0;
  for (const [k, p] of touches) {
    const o = t + 1 + n++ * 3;
    U32[o] = p.id | p.flags << 16; F32[o + 1] = p.x; F32[o + 2] = p.y;
    if (p.flags & 2) touches.delete(k); else p.flags = 0;
  }
  U32[t] = n;
  pressed.fill(0); mouse.dx = mouse.dy = mouse.wheel = mouse.p = 0;
}
function save() {
  const n = ex.write_save(); views();
  const p = U32[head + 20];
  try { localStorage.setItem(SAVE_KEY, btoa(String.fromCharCode(...U8.subarray(p, p + n)))); } catch {}
}
function load() {
  try {
    const s = localStorage.getItem(SAVE_KEY); if (!s) return;
    const b = Uint8Array.from(atob(s), c => c.charCodeAt(0));
    if (b.length <= U32[head + 21]) { U8.set(b, U32[head + 20]); ex.load_save(b.length); views(); }
  } catch {}
}
let tick = 0;
function frame(now) {
  requestAnimationFrame(frame);
  try {
    const dt = Math.min(now - last, 100); last = now;
    resize(); writeInput();
    const t0 = performance.now(), out = ex.step(dt);
    stats.ms += performance.now() - t0; stats.steps++; stats.frames++;
    views();
    if (now - tick > 1000) { stats.fps = Math.round(stats.steps * 1000 / (now - tick)); stats.stepMs = stats.ms / stats.steps; stats.steps = stats.ms = 0; tick = now; }
    if (out & SAVE) save();
    if (!open) sound();
    if (out & RENDER && !lost) { render(); pictureOps(); hud(); stats.renders++; }
  } catch (e) { fail('The game stopped: ' + e.message + '. Reload the page to continue.'); throw e; }
}
document.addEventListener('visibilitychange', () => { release(); if (audio) { if (document.hidden) void audio.suspend().catch(() => {}); else unlock(); } });
canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); lost = true; });
canvas.addEventListener('webglcontextrestored', () => location.reload());

(async () => {
  if (!gl) return fail('This browser has WebGL 2 turned off, which the game needs.');
  setTouch(touch); setupGl();
  const bytes = Uint8Array.from(atob(self.RFL_WASM), c => c.charCodeAt(0));
  ex = (await WebAssembly.instantiate(bytes, {})).instance.exports;
  head = ex.init(crypto.getRandomValues(new Uint32Array(1))[0], 0) >> 2;
  views(); load();
  self.rfl = { stats, ex };
  last = tick = performance.now(); requestAnimationFrame(frame);
})().catch(e => fail('The game could not start: ' + e.message));
}
