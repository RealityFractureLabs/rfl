// Input qualification against the built module: every control, on keyboard,
// mouse and raw multitouch, in three screen shapes. The one-time hint record
// in the save says which actions the game itself recognised.
import { readFileSync } from 'node:fs';
import { Game, LEFT, RIGHT, fnv } from './lib/harness.mjs';

const SHOOT = 1, MOVE = 2, LOB = 8, DASH = 16, JUMP = 32, DISC = 64, WEAPON = 256, FOCUS = 512, KNIFE = 1024;
let failed = 0, passed = 0;
function check(name, fn) {
  try { fn(); passed++; console.log('ok    ' + name); } catch (e) { failed++; console.log('FAIL  ' + name + ': ' + e.message); }
}
const want = (v, m) => { if (!v) throw Error(m); };
const did = (g, bit, m) => want(g.hints & bit, m + ' was not recognised');
const not = (g, bit, m) => want(!(g.hints & bit), m + ' fired by accident');

const SHAPES = { 'phone landscape': [844, 390], 'phone portrait': [390, 844], tablet: [1024, 768] };
const play = o => { const g = new Game(o); g.run(30); g.touch ? g.tap(...g.at('New run')) : g.click(...g.at('New run')); g.run(20); want(g.has('Base 1'), 'New run did not start'); return g; };

check('keyboard: start, move, shoot, bomb, disc, jump, sprint', () => {
  const g = new Game().run(30); g.press('Enter'); g.run(20);
  want(g.has('Base 1'), 'Enter did not start a run');
  want(g.hints === 0, 'an action fired on its own');
  g.down('D'); g.run(10); g.up('D'); did(g, MOVE, 'D');
  g.down('Up'); g.run(4); g.up('Up'); did(g, SHOOT, 'Arrow up');
  g.press('E'); did(g, LOB, 'E');
  g.down('Q'); g.run(8); g.up('Q'); did(g, DISC, 'Q held');
  g.press('Space'); did(g, JUMP, 'Space'); not(g, DASH, 'dash');
  g.run(30); g.press('D'); g.run(3); g.press('D'); did(g, DASH, 'D twice');
});
check('keyboard: both hands, every shooting key, diagonals and the I J K L choice', () => {
  // The player faces where the gun points, so aim is read from the rounds.
  for (const k of ['L', 'P', 'Ö', 'Ä', '-', 'Å']) {
    const g = play({}); g.down('D'); g.down(k); g.run(4); did(g, SHOOT, k); did(g, MOVE, 'D with ' + k);
  }
  const g = play({}); g.press('Tab'); want(g.has('Shoot: L P - Å'), 'choice not offered');
  g.click(...g.at('Shoot: L P - Å')); want(g.has('Shoot: J I K L'), 'choice did not change'); g.press('Tab'); g.run(3);
  g.down('P'); g.run(4); g.up('P'); not(g, SHOOT, 'P'); g.down('K'); g.run(4); did(g, SHOOT, 'K');
  const b = new Game(); want(b.load(g.save()), 'save refused'); b.run(30).press('Enter'); b.press('Tab'); want(b.has('Shoot: J I K L'), 'choice was forgotten');
});
check('keyboard: R reloads', () => {
  const g = play({}); g.down('Up'); g.run(30); g.up('Up'); g.press('R'); want(g.has('Reloading'), 'R did nothing');
  g.run(90); want(!g.has('Reloading') && g.has(' / 39'), 'the magazine did not fill');
});
const arm = g => { g.press('Tab'); g.touch ? g.tap(...g.at('Weapons: find them')) : g.click(...g.at('Weapons: find them')); want(g.has('Weapons: all, for testing'), 'choice did not change'); g.press('Tab'); g.run(3); };
check('keyboard: weapons are found, or all there for testing on 5 to 0 and H', () => {
  const g = play({}); want(g.has('Big bomb'), 'no big bomb'); want(g.has('Pistol 14 / 42'), 'a run starts with a pistol');
  g.press('8'); want(!g.has('Heavy gun'), 'wave 1 should not have the heavy gun');
  arm(g);
  for (const [k, name] of [['6', 'Magnum 6 / 18'], ['7', 'Machine gun 30 / 90'], ['8', 'Heavy gun 70 / 140'], ['9', 'Shotgun 6 / 18'], ['0', 'Laser gun 36 / 108'], ['H', 'Bazooka 1 / 4'], ['5', 'Pistol 14 / 42']]) { g.press(k); did(g, WEAPON, k); want(g.has(name), 'no ' + name); }
  g.press('F'); did(g, LOB, 'F'); g.run(3); want(!g.has('Big bomb'), 'the big bomb was not used up');
});
check('keyboard: H again leads to the grenade launcher and through its shells, and it is kept', () => {
  const g = play({}); arm(g); const seen = [];
  for (let k = 0; k < 6; k++) { g.press('H'); g.run(3); seen.push(['Bazooka 1', 'Impact 6', 'Bouncing 6', 'Smoke 6', 'Flash 6'].findIndex(s => g.has(s))); }
  want(seen.join() === '0,1,2,3,4,0', 'went through ' + seen);
});
check('keyboard: E held aims, let go throws; V is the knife; C and the choices are kept', () => {
  const g = play({}); g.down('E'); g.run(20); not(g, LOB, 'throw'); want(g.has('Grenades 2'), 'two grenades');
  g.up('E'); g.run(2); did(g, LOB, 'E'); want(g.has('Grenades 1'), 'the grenade was not used up');
  g.press('V'); did(g, KNIFE, 'V');
  g.press('Tab'); for (const [a, b] of [['Hits: deadly, armor saves one', 'Hits: forgiving, six'], ['Defend yourself: on', 'Defend yourself: off']]) { g.click(...g.at(a)); want(g.has(b), a + ' did not change'); }
  const b = new Game(); want(b.load(g.save()), 'save refused'); b.run(30).press('Enter'); b.press('Tab'); want(b.has('Hits: forgiving, six') && b.has('Defend yourself: off'), 'choices were forgotten');
});
check('save from version 1 starts fresh instead of failing', () => {
  const s = new Uint32Array(128); s[0] = 0x574c4643; s[1] = 1; s[3] = 9; s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30); want(g.has('New run') && !g.has('Best score'), 'old record shown');
});
check('a run saved by version 4 goes on', () => {
  const now = new Game().save(), s = new Uint32Array(128); s[0] = 0x574c4643; s[1] = 2; s[3] = 7; s[4] = 1234; s[5] = 3;
  s[10] = 1; s[11] = 6; s[12] = 3; s[13] = 7; s[17] = 1; s[17 + 24] = 1; s[17 + 28] = 30; s.set(now.subarray(58, 88), 18 + 28); s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30); want(g.has('Continue: base 6') && g.has('Best score 1234   Bases cleared 7'), 'record lost');
  g.press('Enter'); g.run(20); want(g.has('Base 6') && g.has('Pistol 20'), 'did not go on'); g.press('0'); want(g.has('Laser gun'), 'weapons of that level');
});
check('a run saved by version 5 keeps its try, weapons and follower', () => {
  const now = new Game().jump(6).save(), s = new Uint32Array(128); s.set(now); s.copyWithin(50, 57); s[1] = 3; s.fill(0, 122);
  s[17 + 32] = 1; s[17 + 33 + 30] = 2; s[17 + 33 + 30 + 8] = 1; // the last upgrade, two tries, a follower
  const f = new Float32Array(s.buffer), tilt = 17 + 33 + 22; f[tilt] = 74; // counted from the ground then
  s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30); want(g.has('Continue: base 6'), 'record lost');
  g.press('Enter'); const b = g.save(); want(b[1] === 9 && b[17 + 32] === 1 && b[17 + 33] + b[17 + 34] + b[17 + 35] + b[17 + 38] + b[17 + 39] === 0, 'upgrades moved');
  f[tilt] = 16; for (let i = 0; i < 30; i++) want(b[57 + i] === s[17 + 33 + i], `setting ${i} moved`);
});
check('a run and a workshop saved by version 8.3 go on', () => {
  const s = new Uint32Array(128); s.set(new Game().jump(6).save()); const was = s.slice();
  s.copyWithin(53, 57, 112); s.fill(0, 108, 116); s[1] = 6; s[121] = 77; s[116] = 0x41; new Float32Array(s.buffer)[75] = 74; s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30); want(g.has('Continue: base 6'), 'record lost'); const b = g.save();
  want(b[121] === 77 && b[116] === 0x41, 'the workshop was lost'); want(b.slice(57, 112).join() === was.slice(57, 112).join(), 'something moved');
});
check('a run saved by version 9.3 goes on', () => {
  const s = new Uint32Array(128); s.set(new Game().jump(6).save()); const was = s.slice();
  s.copyWithin(56, 57, 112); s[111] = 0; s[1] = 8; s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30); want(g.has('Continue: base 6'), 'record lost');
  want(g.save().slice(3).join() === was.slice(3).join(), 'something moved');
});
check('a run saved by version 6.0 keeps its rounds in six weapons', () => {
  // The same record without the last weapon.
  const s = new Uint32Array(128); s.set(new Game().jump(6).save()); s.copyWithin(51, 57); s[1] = 4; s[9] &= ~16; s.fill(0, 92);
  for (let k = 0; k < 6; k++) { s[92 + k] = 30 + k; s[98 + k] = 2 + k; } s[85] = 63; s[86] = 0; s[2] = fnv(s.subarray(3));
  const g = new Game(); want(g.load(s), 'refused'); g.run(30).press('Enter');
  const b = g.save(); want([...b.slice(98, 112)].join() === '30,31,32,33,34,35,0,2,3,4,5,6,7,0', 'rounds moved: ' + b.slice(98, 112));
});
const ground = o => { const g = new Game(o).run(30); g.touch ? g.tap(...g.at('Range')) : g.click(...g.at('Range')); g.run(20); want(g.has('Shooting range') || g.has('Outside'), 'it did not open'); return g; };
check('test ground: everything at hand, an attack on N, and it leaves no trace', () => {
  const g = ground({}); want(!g.has('Base 6'), 'called a wave');
  g.press('H'); want(g.has('Bazooka 1 / '), 'no bazooka');
  g.press('N'); g.run(5); want(g.has('Attack coming: hold your ground'), 'N did nothing');
  g.press('Tab'); g.click(...g.at('Leave test ground')); g.run(5); want(g.has('New run') && !g.has('Continue: base 6'), 'it was kept as a run');
  g.press('Enter'); g.run(20); g.press('8'); want(!g.has('Heavy gun'), 'the weapons were kept');
});
check('squad: 1 picks, 1 again or held opens the menu, a row waits for a place, Esc takes it back', () => {
  const g = ground({}); g.press('1'); want(!g.has('Follow me'), 'one press opened the menu');
  g.press('1'); want(g.has('1: engineer') && g.has('6  Sentry gun (1)'), 'no menu');
  g.press('6'); want(g.has('Click where the sentry gun should stand') && g.has('Pistol 14'), '6 did not choose the gun, or changed the weapon');
  g.press('Esc'); want(!g.has('Click where the sentry gun should stand') && !g.has('Resume'), 'Esc');
  g.press('2'); g.run(40); g.press('2'); want(g.has('2: medic') && g.has('5  Patch me up'), 'the medic');
  g.press('Esc'); g.down('3'); g.run(40); g.up('3'); want(g.has('3: soldier'), 'held'); g.press('4'); g.press('X'); g.press('X'); want(g.has('Everybody') && g.has('1  Fire at will') === false, 'everybody');
});
check('squad menu: whether they act by themselves is remembered', () => {
  const g = ground({}); g.press('X'); if (!g.has('Everybody')) g.press('X'); want(g.has('Act by themselves: on'), 'no such row');
  g.press('8'); g.run(5); g.press('X'); if (!g.has('Everybody')) g.press('X'); want(g.has('Act by themselves: off'), 'still on');
  const b = new Game(); want(b.load(g.save()) && (b.save()[9] & 256) === 256, 'forgotten');
});
check('keyboard: Z changes the throw, the key left of 1 takes everybody, R turns a barricade and does not reload', () => {
  const g = ground({}); for (const t of ['Flashes 4', 'Smoke 3', 'Mines ', 'Tripwires ', 'Grenades 4']) { g.press('Z'); want(g.has(t), t); }
  g.press('Z'); g.press('E'); g.run(5); want(g.has('Flashes 3'), 'no flash was thrown');
  g.press('§'); if (!g.has('Everybody')) g.press('§'); want(g.has('Everybody'), 'not everybody'); g.press('Esc');
  g.press('1'); g.press('1'); g.press('5'); g.down('Up'); g.run(6); g.up('Up'); g.press('R'); want(g.has('R turns it') && !g.has('Reloading'), 'R reloaded');
});
check('keyboard: Left Shift crouches, lies flat and gets up, and is no dash', () => {
  const g = ground({}); for (let i = 0; i < 3; i++) { g.press('Shift'); not(g, DASH, 'dash'); g.run(5); }
});
check('squad: scouts, the drone, and whoever gives up', () => {
  const g = ground({}); g.press('3'); g.press('3'); want(g.has('5  Scout ahead'), 'no scout'); g.press('5'); want(g.has("I'll take a look."), 'nobody went');
  g.press('1'); g.press('1'); want(g.has('7  Drone'), 'no drone'); g.press('7'); want(g.has('Click where the drone should look'), 'the drone does not ask where');
  g.mouse(900, 200); g.mouseDown(LEFT); g.run(3); g.mouseUp(LEFT); g.run(5); g.press('1'); if (!g.has('7  Drone')) g.press('1'); want(g.has('7  Drone (out)'), 'it stayed');
  g.press('Esc'); const news = ['Your scout found a way: follow the arrows', 'The drone found a way: follow the arrows', 'Not found yet: send somebody further'];
  for (let i = 0; i < 60 * 60 && !news.some(t => g.has(t)); i++) g.step();
  want(news.some(t => g.has(t)), 'nobody reported');
});
check('squad: a click in the open places what was asked for, and does not shoot', () => {
  const g = ground({}); g.press('1'); g.press('1'); g.press('5'); g.mouse(640, 200); g.mouseDown(LEFT); g.run(3); g.mouseUp(LEFT); g.run(2);
  want(!g.has('Click where the barricade should stand'), 'still waiting'); not(g, SHOOT, 'shot');
  g.run(600); g.press('1'); want(g.has('5  Barricade (2)'), 'nothing was built');
});
check('a death costs a try and starts the same base again', () => {
  const g = new Game().jump(9); g.press('Tab'); g.press('Tab');
  for (let i = 0; i < 60 * 240 && !g.has('You were hit'); i++) g.step();
  want(g.has('You were hit'), 'standing still in a base for four minutes is safe'); g.run(60);
  const b = new Game(); want(b.load(g.save()), 'save refused'); b.run(30); want(b.has('Continue: base 9'), 'the run was lost');
  g.click(...g.at('Try this base again (2 left)')); g.run(20); want(g.has('Base 9'), 'did not start again');
});
check('keyboard: pause, sliders, resume', () => {
  const g = play({}); g.press('Tab'); want(g.has('Resume'), 'Tab did not pause');
  g.press('Tab'); g.run(3); want(!g.has('Resume'), 'Tab did not resume');
});
check('keyboard: lab sliders change a value', () => {
  const g = new Game().run(30); g.click(...g.at('Lab')); g.run(10);
  want(g.has('Disc speed'), 'lab did not open');
  const speed = () => { const t = g.text(), i = t.findIndex(t => t.s === 'Disc speed'); return +t[i + 1].s; };
  const a = speed();
  for (let i = 0; i < 12 && speed() === a; i++) { g.press('Down'); g.press('Right'); }
  want(speed() > a, 'arrows did not move the slider');
});
check('mouse: holding shoots, right button only orders a follower', () => {
  const g = play({}); g.mouse(900, 300);
  g.mouseDown(LEFT); g.run(3); g.mouseUp(LEFT); g.run(2); did(g, SHOOT, 'click');
  g.mouseDown(RIGHT); g.run(15); g.mouseUp(RIGHT); g.run(2); not(g, LOB, 'a grenade');
});
check('a run with a team: how many, right click places them in turn, it goes on after a reload', () => {
  const g = new Game().run(30); g.click(...g.at('With a team')); g.run(5);
  want(g.has('2'), 'not two at first'); g.click(...g.at('+')); g.run(3); want(g.has('3'), 'no third one');
  g.click(...g.at('Start the run')); g.run(30); want(g.has('Base 1'), 'it did not start');
  const turn = () => { const t = g.text().filter(t => /^[1-4]$/.test(t.s)); return t[t.length - 1].s; };
  g.mouse(560, 380); g.run(2); const seen = [turn()];
  for (let i = 0; i < 3; i++) { g.mouseDown(RIGHT); g.run(3); g.mouseUp(RIGHT); g.run(3); seen.push(turn()); }
  want(seen.join('') === '1231', `the turn went ${seen}`);
  // Held down it is about whoever is closest: two spots far apart, and the turn stays where it was.
  g.mouse(560, 380); g.run(150); const near = [];
  for (const [x, y] of [[300, 200], [900, 560]]) { g.mouse(x, y); g.mouseDown(RIGHT); g.run(30); near.push(turn()); g.mouseUp(RIGHT); g.run(60); g.mouse(x, y); g.mouseDown(RIGHT); g.run(30); want(turn() === near.at(-1), 'the one sent there is not the closest'); g.mouseUp(RIGHT); g.run(3); }
  g.mouse(560, 380); g.press('3'); g.run(2); want(turn() === '3', '3 did not pick'); g.press('3'); g.run(3); want(g.has('Always with me: off'), 'no row for it'); g.press('5'); g.run(5);
  for (let i = 0; i < 2; i++) { g.mouseDown(RIGHT); g.run(3); g.mouseUp(RIGHT); g.run(3); }
  const s = g.save(), k = new Game(); want(k.load(s), 'refused'); k.run(30); k.click(...k.at('Continue: base 1')); k.run(30);
  want(k.text().filter(t => /^[1-4]$/.test(t.s)).length >= 4, 'the team stayed behind');
});
check('the right button drags a soldier to a place, and a click on one only picks', () => {
  const g = new Game().run(30); g.click(...g.at('With a team')); g.run(5); g.click(...g.at('Start the run')); g.run(60);
  const turn = () => { const t = g.text().filter(t => /^[1-4]$/.test(t.s)); return t[t.length - 1].s; };
  const forget = () => { g.active = false; g.run(2); g.mouseUp(RIGHT); g.active = true; g.run(3); };
  // Number 1 is next, so a drag that shows a 2 has hold of number 2. Losing focus lets go without an order.
  const find = who => {
    for (let y = 170; y < 700; y += 42) for (let x = 340; x < 960; x += 42) {
      g.mouse(x, y); g.mouseDown(RIGHT); g.step(); g.mouse(x + 40, y); g.run(2); const t = turn(); forget();
      if (t === who) return [x, y];
    }
    return null;
  };
  want(turn() === '1', 'not the first one'); const a = find('2'); want(a, 'nobody to take hold of');
  const to = [a[0] > g.w / 2 ? a[0] - 170 : a[0] + 170, a[1]];
  g.mouse(...a); g.mouseDown(RIGHT); g.run(3); g.mouse(...to); g.run(40); want(turn() === '2', 'it is about somebody else'); g.mouseUp(RIGHT); g.run(3);
  want(turn() === '1', 'the turn moved on'); g.run(150);
  const b = find('2'); want(b && Math.hypot(b[0] - to[0], b[1] - to[1]) < Math.hypot(b[0] - a[0], b[1] - a[1]), `went from ${a} to ${b}, not ${to}`);
  g.mouse(...b); g.mouseDown(RIGHT); g.run(40); g.mouseUp(RIGHT); g.run(3); want(turn() === '2', 'a long click on one did not pick'); g.run(60); want(turn() === '2', 'not picked for good');
});
check('pointing at a soldier brings a menu: it draws the pointer, the right button takes a row, it goes when the pointer leaves', () => {
  const g = new Game().run(30); g.click(...g.at('With a team')); g.run(5); g.click(...g.at('Start the run')); g.run(60);
  const row = s => g.text().find(t => t.s === s);
  let at = null;
  for (let y = 338; y < 700 && !at; y += 42) for (let x = 340; x < 960 && !at; x += 42) { g.mouse(x, y); g.run(8); if (row('Stay and guard') || row('Follow me')) at = [x, y]; }
  want(at, 'no menu anywhere'); g.run(30);
  const first = row('Stay and guard') ? 'Stay and guard' : 'Follow me', then = first === 'Follow me' ? 'Stay and guard' : 'Follow me';
  // Not quite there: well short of the row, from the soldier's side.
  const r = row(first); want(r, 'it did not stay'); const side = Math.sign(at[0] - r.x);
  g.mouse(r.x + side * 76, r.y + 8); g.run(6); want(row(first), 'gone on the way to it');
  g.mouseDown(LEFT); g.run(3); g.mouseUp(LEFT); g.run(2); did(g, SHOOT, 'the gun'); want(row(first), 'a shot closed it');
  g.mouseDown(RIGHT); g.run(3); g.mouseUp(RIGHT); g.run(20); want(!row(first), 'it stayed open');
  g.mouse(100, 100); g.run(15); want(!row('Hold fire'), 'it did not go');
  let turned = false;
  for (let y = 338; y < 700 && !turned; y += 42) for (let x = 340; x < 960 && !turned; x += 42) { g.mouse(x, y); g.run(8); turned = !!row(then); }
  want(turned, `nobody did "${first}"`);
});
check('a sector of fire: right button held on a soldier, two left clicks, without a shot; then the gun works again', () => {
  const g = new Game().run(30); g.click(...g.at('With a team')); g.run(5); g.click(...g.at('Start the run')); g.run(60);
  const ammo = () => g.text().find(t => /^Pistol/.test(t.s)).s, says = s => g.text().some(t => t.s.includes(s));
  let at = null;
  for (let y = 338; y < 700 && !at; y += 42) for (let x = 340; x < 960 && !at; x += 42) {
    g.mouse(x, y); g.mouseDown(RIGHT); g.step(); g.mouse(x + 40, y); g.run(2); if (says('first edge of a sector')) at = [x, y]; else { g.active = false; g.run(2); g.mouseUp(RIGHT); g.active = true; g.run(3); }
  }
  want(at, 'nobody to take hold of'); const full = ammo(), left = () => { g.mouseDown(LEFT); g.run(3); g.mouseUp(LEFT); g.run(3); };
  g.mouse(at[0] - 90, at[1] - 60); g.run(3); left(); want(says('the other edge'), 'no first edge');
  g.mouse(at[0] + 90, at[1] + 50); g.run(3); left(); want(says('Sector set'), 'no sector');
  g.mouseUp(RIGHT); g.run(30); want(ammo() === full, 'it fired'); want(!says('Sector set'), 'still holding');
  g.mouseDown(LEFT); g.run(6); g.mouseUp(LEFT); g.run(2); want(ammo() !== full, 'the gun stays silent');
});
check('squad menu: it can come late or not at all, and that is remembered; a pointer rushing past brings nothing', () => {
  const g = new Game().run(30); g.click(...g.at('With a team')); g.run(5); g.click(...g.at('Start the run')); g.run(60);
  const up = () => g.has('Stay and guard') || g.has('Follow me');
  let at = null;
  for (let y = 338; y < 700 && !at; y += 42) for (let x = 340; x < 960 && !at; x += 42) { g.mouse(x, y); g.run(8); if (up()) at = [x, y]; }
  want(at, 'no menu anywhere'); g.mouse(at[0] - 300, at[1]); g.run(30); want(!up(), 'it did not go');
  for (let x = -300; x <= 300; x += 30) { g.mouse(at[0] + x, at[1]); g.step(); want(!up(), 'it came up in passing'); }
  const set = s => { g.press('Tab'); g.run(5); g.click(...g.at(s)); g.run(2); g.click(...g.at('Resume')); g.run(5); };
  set('Squad menu: comes to meet you'); set('Squad menu: only up close');
  g.mouse(...at); g.run(30); want(!up(), 'it came though it is off');
  const h = new Game().run(5); want(h.load(g.save()), 'save refused'); h.click(...h.at('New run')); h.run(30); h.press('Tab'); h.run(3); want(h.has('Squad menu: number keys only'), 'forgotten');
});
check('something to read shows by itself while you stand there, takes no click, and goes when you shoot', () => {
  const g = new Game().run(30); g.click(...g.at('Range')); g.run(100); g.mouse(640, 100);
  g.down('D'); for (let i = 0; i < 90 && !g.has('Ricochet Feedback Loop'); i++) g.step(); g.up('D'); g.run(30);
  want(g.has('Ricochet Feedback Loop') && g.has('RFL-002'), 'no card'); g.run(90); want(g.save()[9] >>> 22 & 2, 'not remembered as read');
  g.mouseDown(); g.run(12); g.mouseUp(); did(g, SHOOT, 'the gun'); want(!g.has('Ricochet Feedback Loop'), 'in the way of a fight');
});
check('a save from CROSSFLOW 0.101 goes on under the new name', () => {
  const old = JSON.parse(readFileSync(new URL('./fixtures/save-0.101.json', import.meta.url))), g = new Game().run(5);
  want(g.load(Uint32Array.from(old)), 'refused'); g.run(5); const now = g.save();
  for (let i = 0; i < old.length; i++) want(i === 2 || now[i] === old[i], `word ${i} changed from ${old[i]} to ${now[i]}`);
  want(g.has('RFL') && g.has('Alpha 01') && !g.text().some(t => /crossflow/i.test(t.s)), 'wrong name on the title');
  g.click(...g.at('Continue: base 7')); g.run(30); want(g.has('Base 7'), 'does not go on');
});
check('focus loss holds a still frame and drops held input', () => {
  const g = play({}); g.active = false; g.run(2); const r = g.renders; g.run(60);
  want(g.renders === r, 'kept rendering without focus');
  g.active = true; g.run(2); want(g.renders > r, 'did not wake');
});

for (const [name, [w, h]] of Object.entries(SHAPES)) {
  const L = [w * 0.2, h * 0.72], R = [w * 0.76, h * 0.72], o = { touch: true, w, h };
  check(`touch, ${name}: a push fires at once, the Disc button is held`, () => {
    let g = play(o), at = 0;
    for (let i = 0; i < 14; i++) { g.finger(1, R[0] - Math.min(i * 6, 40), R[1]); g.step(); if (!at && g.hints & SHOOT) at = i + 1; }
    want(at, 'no fire'); want(at <= 10, `fire took ${at} frames`); not(g, DISC, 'disc'); g.lift(1); g.run(2); not(g, DISC, 'disc on release');
    g = play(o); g.finger(1, ...g.at('Disc')); g.run(8); g.lift(1); g.run(2); did(g, DISC, 'Disc button'); not(g, SHOOT, 'gun');
  });
  check(`touch, ${name}: move, shoot and bomb at the same time`, () => {
    const g = play(o);
    g.finger(0, ...L); g.step(); g.finger(0, L[0] + 30, L[1]); g.run(6); did(g, MOVE, 'stick');
    for (let i = 0; i < 12; i++) { g.finger(1, R[0], R[1] - i * 5); g.step(); }
    g.lift(1); g.run(3); did(g, SHOOT, 'gun while moving'); not(g, DASH, 'dash'); not(g, JUMP, 'jump');
    const T = g.at('Throw'); g.finger(2, ...T); g.run(16); g.finger(2, T[0] - 30, T[1] - 60); g.run(8); not(g, LOB, 'bomb');
    g.lift(2); g.run(2); did(g, LOB, 'bomb while moving');
  });
  check(`touch, ${name}: one button dodges while moving and jumps when still, the stick only steers`, () => {
    let g = play(o);
    for (let i = 0; i < 6; i++) { g.finger(0, L[0] + i * 16, L[1]); g.step(); }
    g.lift(0); g.run(2); g.tap(...L); g.run(3); not(g, DASH, 'dodge'); not(g, SHOOT, 'shot'); not(g, JUMP, 'jump');
    g.finger(0, ...L); g.step(); g.finger(0, L[0], L[1] - 40); g.run(4);
    const [a, b] = g.at('Dodge'); g.finger(3, a, b); g.step(); did(g, DASH, 'dodge on contact'); not(g, JUMP, 'jump'); g.lift(3); g.step(); g.lift(0);
    g = play(o); const [x, y] = g.at('Jump'); g.finger(3, x, y + 4); g.step(); did(g, JUMP, 'jump on contact'); not(g, SHOOT, 'shot');
  });
  check(`touch, ${name}: weapon and throw buttons`, () => {
    const g = play(o); arm(g); g.tap(...g.at('Pistol')); want(g.has('Magnum'), 'weapon button'); not(g, SHOOT, 'shot');
    g.tap(...g.at('Grenade')); want(g.has('Flash'), 'throw button'); for (const k of ['Flash', 'Smoke', 'Mine', 'Tripwire']) g.tap(...g.at(k)); want(g.has('Big bomb'), 'no big bomb'); not(g, LOB, 'bomb');
  });
  check(`touch, ${name}: squad menu`, () => {
    const g = ground(o), y = 12 + (h > w ? 100 : 11 + 62 * Math.min(1.35, Math.max(.82, Math.min(w, h * 1.5) / 560)));
    g.tap(24, y); want(g.has('1: engineer'), 'no menu');
    g.tap(...g.at('Sentry gun (1)')); const say = 'Drag it into place, then Here'; want(g.has(say), 'not chosen');
    g.tap(w * .6, h * .42); g.run(2); want(g.has(say), 'a tap alone placed it'); g.tap(...g.at('Turn')); g.tap(...g.at('Here')); want(!g.has(say), 'still waiting'); not(g, SHOOT, 'shot'); not(g, JUMP, 'jump');
  });
  check(`touch, ${name}: every upgrade card can be tapped`, () => {
    // Clear a wave from a saved run, then pick with a finger.
    const g = new Game(o).jump(1);
    // Entering the portal takes a plan, so the game's own autopilot does it.
    g.bot = true;
    for (let i = 0; i < 60 * 120 && !g.has('Choose an upgrade'); i++) g.step();
    g.bot = false;
    want(g.has('Choose an upgrade'), 'the wave was not cleared');
    g.run(40);
    const cards = g.text().filter(t => ['DISC', 'BLAST', 'VOLT', 'FORCE', 'FLOW', 'GUN'].includes(t.s));
    want(cards.length === 3, `${cards.length} cards`);
    for (const t of g.text()) want(t.x >= 0 && t.x <= w && t.y >= 0 && t.y <= h - 8, `"${t.s}" is off screen`);
    g.tap(cards[2].x + 10, cards[2].y + 30); g.run(5);
    want(g.has('Base 2'), 'the card did not start base 2');
  });
}
const compound = o => {
  const g = new Game(o).run(30), hit = s => (g.touch ? g.tap(...g.at(s)) : g.click(...g.at(s)), g.run(8));
  hit('The compound'); want(g.has('Start the mission'), 'no team screen'); g.tapOn = hit; return g;
};
check('compound: choose fighters, start, play another one, send one over the map', () => {
  const g = compound(), all = () => g.text().map(t => t.s).join('|'), was = all();
  g.tapOn('Random team'); want(all() !== was, 'the team did not change');
  const mixed = all(); g.tapOn('>'); want(all() !== mixed, 'a trait did not change');
  g.tapOn('Start the mission'); want(g.has('Nobody knows you are here'), 'it did not start');
  const s = g.save();
  const arm = () => g.text().filter(t => !/^[1-5]$/.test(t.s))[1].s; const one = arm(); let other = 0;
  for (let i = 0; i < 4; i++) { g.press('T'); g.run(20); if (arm() !== one) other++; }
  want(other > 0, 'T changed nobody');
  g.press('M'); g.run(20); want(g.has('M closes it', 0) || all().includes('M closes it'), 'no map');
  g.press('M'); g.run(20); want(!all().includes('M closes it'), 'the map stayed');
  g.press('Tab'); g.run(5); want(g.has('Paused'), 'no pause');
  want(s.slice(9, 14).join() === new Game().save().slice(9, 14).join(), 'the mission touched the run');
});
for (const [name, w, h] of [['landscape', 844, 390], ['portrait', 390, 844], ['tablet', 1024, 768]]) check(`compound, touch, ${name}: team, switch and map by hand`, () => {
  const g = compound({ w, h, touch: true });
  for (const t of g.text()) want(t.x >= 0 && t.x <= w && t.y >= 0 && t.y <= h - 8, `"${t.s}" is off screen`);
  g.tapOn('Start the mission'); want(g.has('Nobody knows you are here'), 'it did not start');
  g.tapOn('Switch'); g.tapOn('Map'); want(g.text().some(t => t.s.includes('South post')), 'no map');
});
for (const [name, o] of [['desktop', {}], ['portrait', { w: 390, h: 844, touch: true }], ['landscape', { w: 844, h: 390, touch: true }]]) check(`the gate and the workshop, ${name}`, () => {
  const g = new Game(o).run(30), { w, h } = { w: 1280, h: 720, ...o }, hit = s => (g.touch ? g.tap(...g.at(s)) : g.click(...g.at(s)), g.run(8));
  const inside = () => { for (const t of g.text()) want(t.x >= 0 && t.x <= w && t.y >= 0 && t.y <= h - 8, `"${t.s}" is off screen`); };
  hit('Workshop'); want(g.has('0 parts'), 'no workshop from the title'); inside();
  hit('Shotgun'); hit('Done'); want(g.has('New run'), 'the workshop stayed');
  hit('Workshop'); hit('Minigun'); inside(); hit('Try it out'); g.run(20); want(g.has('Minigun') || g.has('Heavy') || g.has('Outside'), 'no field to try it on');
  const f = new Game(o).run(30); Object.assign(g, f);
  hit('The gate'); want(g.has('Start the mission'), 'no team screen'); inside();
  hit('Workshop'); want(g.has('0 parts'), 'no workshop from the team'); hit('Done');
  hit('Start the mission'); g.run(20); want(g.text().some(t => t.s.startsWith('Get inside unheard')), 'it did not start');
  if (g.touch) hit('Build (6)'); else { g.press('N'); g.run(5); }
  want(g.text().some(t => t.s.includes('Barricade')), 'nothing to build');
});
for (const [name, w, h] of [['landscape', 844, 390], ['portrait', 390, 844], ['tablet', 1024, 768]]) check(`the gate, touch, ${name}: build, turn and stop with buttons only`, () => {
  const g = new Game({ w, h, touch: true }).run(30), hit = s => { const t = g.text().find(t => t.s.startsWith(s)); want(t, `no "${s}"`); g.tap(t.x + 4, t.y + 6); g.run(8); };
  hit('The gate'); hit('Start the mission'); g.run(20);
  want(g.has('Build (6)'), 'no parts'); hit('Build ('); hit('Barricade');
  want(g.has('Turn') && g.has('Done'), 'no buttons to place it with');
  // A finger on the ground takes it along, and too far says so.
  g.finger(1, w * 0.62, h * 0.42); g.run(3); g.finger(1, w * 0.62, 40); g.run(3); g.lift(1); g.run(3); want(!g.has('Too far'), 'the reach is not kept');
  // Somewhere near there is nothing in the way.
  const fits = () => g.text().find(t => t.s === 'Build');
  for (const x of [0.62, 0.56, 0.5, 0.44]) if (!fits()) { g.finger(1, w * x, h * 0.5); g.run(3); g.lift(1); g.run(3); } not(g, SHOOT, 'shot');
  hit('Turn'); hit('Turn'); const b = fits(); want(b, 'it does not fit'); g.tap(b.x + 4, b.y + 6); g.run(8);
  want(!g.has('Build (6)'), 'nothing was built'); hit('Done'); want(!g.has('Turn'), 'it did not stop');
});
check('the trial view from a corner: keys follow the screen, and it is remembered', () => {
  const g = new Game().run(30); g.click(...g.at('New run')); const eye = () => { const o = (g.u32[g.head + 3] >> 2) + 16; return [g.f32[o], g.f32[o + 2]]; };
  g.press('Esc'); g.click(...g.at('View: straight')); g.run(3); want(g.has('View: from a corner'), 'no such view');
  g.press('Esc'); g.run(60); const a = eye(); g.down('D'); g.run(70); g.up('D'); const b = eye();
  want(b[0] > a[0] + 0.3 && b[1] < a[1] - 0.3, `right on the screen went from ${a} to ${b}`);
  const n = new Game({ seed: 9 }); n.load(g.save()); want(n.save()[9] & 512, 'forgotten after a restart');
});
check('the close camera: what is near looks larger, and an old tilt is turned round', () => {
  const g = new Game().run(30); g.click(...g.at('New run')); g.run(30);
  const w = () => { const o = g.u32[g.head + 3] >> 2, m = (x, z) => g.f32[o + 3] * x + g.f32[o + 11] * z + g.f32[o + 15]; return m(0, -8) / m(0, 8); };
  const flat = w(); g.press('Esc'); for (const v of ['View: straight', 'View: from a corner', 'View: corner, close camera']) { g.click(...g.at(v)); g.run(3); }
  want(g.has('View: straight, close camera'), 'no such view'); g.press('Esc'); g.run(30);
  want(w() > flat + 0.2, `the back is ${w()} times as far, ${flat} before`);
});
check('save survives a restart and refuses damage', () => {
  const a = new Game().jump(6), s = a.save(), b = new Game({ seed: 99 });
  want(b.load(s), 'good save refused'); b.run(30); want(b.has('Continue: base 6'), 'run was not offered');
  const bad = s.slice(); bad[14] ^= 1; want(!new Game().load(bad), 'damaged save accepted');
});
console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
