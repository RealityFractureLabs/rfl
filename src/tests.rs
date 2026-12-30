// Deterministic simulation and input tests. Run with `make test`.
use crate::input::*;
use crate::kit::*;
use crate::math::*;
use crate::perks::*;
use crate::hunt::*;
use crate::sim::*;
use crate::seek::*;
use crate::mate::*;
use crate::recon::*;
use crate::hack::*;
use crate::squad::*;
use crate::tune::*;
use crate::watch::BEATS;

fn world(seed: u64) -> Box<World> {
    let mut w = Box::new(World::new());
    w.reset(seed);
    w
}
/// An empty arena: no cover, no barrels, no director.
fn empty() -> Box<World> {
    let mut w = world(5);
    w.lab = true;
    w.god = true;
    w.barrels[0] = Barrel { live: true, p: v2(-12.0, -7.0), v: V2::ZERO, fuse: -1.0 };
    for i in 0..4 { w.spawn(DUMMY, false, Some(v2(11.5, 6.8 - i as f32 * 0.1))); }
    w
}
fn sane(w: &World) {
    let inside = |p: V2, r: f32| p.ok() && p.x.abs() <= w.hw + r && p.y.abs() <= w.hh + r;
    assert!(inside(w.pl.p, 0.01) && w.pl.v.ok(), "player {:?}", w.pl.p);
    for d in w.discs.iter().filter(|d| d.live) { assert!(inside(d.p, 0.01) && d.v.ok(), "disc {:?} {:?}", d.p, d.v) }
    for e in w.en.iter().filter(|e| e.live) { assert!(inside(e.p, 0.6) && e.v.ok() && e.z.is_finite() && e.z < 30.0, "enemy {} {:?}, speed {:?}, height {}, state {}, level {} by {}", e.kind, e.p, e.v, e.z, e.state, w.hw, w.hh) }
    for b in w.bombs.iter().filter(|b| b.live) { assert!(b.p.ok() && b.z.is_finite()) }
    let flying = w.discs.iter().filter(|d| d.live && !d.child).count() as i32;
    assert!(w.pl.ammo + w.pl.pending + flying <= w.disc_cap(), "discs were duplicated");
}

/// Plays a run. Returns (wave reached, won, seconds).
///
/// `lag` frames of reaction delay and the aim noise that comes with it turn the
/// autopilot from a machine into something closer to a person.
fn map(w: &World) {
    let (x0, x1, y0, y1) = w.span();
    for y in y0..=y1 {
        let row: String = (x0..=x1).map(|x| {
            let i = y * GW + x;
            let at = |p: V2| World::cell(p) == i;
            if at(w.pl.p) { '@' } else if w.portal.live && at(w.portal.p) { 'O' } else if let Some(e) = w.en.iter().find(|e| e.live && at(e.p)) { (b'a' + e.kind) as char }
            else if w.wall[i] { '#' } else if w.grid[i] == FAR { 'x' } else { '.' }
        }).collect();
        println!("{row}");
    }
}
fn run(seed: u64, skill: f32, dt: f32, limit: u32) -> (u32, bool, f32, u32) { run_lag(seed, skill, dt, limit, 0) }
/// How good a dog the simulated players have.
static DOG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn run_lag(seed: u64, skill: f32, dt: f32, limit: u32, lag: usize) -> (u32, bool, f32, u32) {
    let mut past = [Cmd::default(); 32];
    let mut noise = Rng::new(seed ^ 5);
    let mut w = world(seed);
    let mut pick = Rng::new(seed ^ 77);
    w.deadly = true;
    (w.pl.hp, w.pl.max_hp) = (2, 2);
    w.dog_lv = DOG.load(std::sync::atomic::Ordering::Relaxed) as u8;
    let mut kept = w.pl;
    let (mut tries, mut fell) = (3, false);
    w.start_wave(1);
    let mut stuck = 0.0;
    loop {
        past.copy_within(0..31, 1);
        past[0] = w.autopilot(skill);
        let mut c = past[lag];
        // Walking a corridor is planned ahead; only fighting waits for reactions.
        if !past[0].gun && !c.gun { c.mv = past[0].mv }
        if lag > 0 { c.aim = c.aim.rot(noise.range(-0.0125, 0.0125) * lag as f32); }
        w.step(&c, dt);
        w.ev_n = 0;
        sane(&w);
        stuck += dt;
        if stuck >= 359.0 && (stuck * 60.0) as i32 % 10 == 0 { let c = w.autopilot(1.0); println!("at {:?} v {:?} z {} wants {:?} gun {} aim {:?} portal {} {:?} weapon {} pick {} mag {} {} cd {}", w.pl.p, w.pl.v, w.pl.z, c.mv, c.gun, c.aim, w.portal.state, w.portal.p, w.pl.weapon, c.pick, w.pl.mag, w.pl.mag_t, w.pl.gun_cd) }
        if stuck >= 360.0 { map(&w); for c in w.cover.iter().filter(|c| c.live && (c.p - w.pl.p).len() < 2.5) { println!("{:?} at {:?} {} {} h {} hp {} open {}", c.surf as u8, c.p, c.hx, c.hy, c.h, c.hp, c.open) } }
        // One slow run of a hundred needs five minutes for a base and is not stuck.
        assert!(stuck < 360.0, "seed {seed}: wave {} never ended, {} alive, player {:?} z {} mag {}", w.wave, w.alive(), w.pl.p, w.pl.z, w.pl.mag);
        if !w.pl.alive {
            // As in the game: a death costs a try and starts the level again.
            tries -= 1;
            fell = true;
            for k in [w.by as usize % 8].into_iter().chain(w.behind.then_some(8)) { WHY[w.wave.min(15) as usize][k].fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
            TRIED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if tries == 0 { return (w.wave, false, w.time, w.score) }
            w.pl = kept;
            let n = w.wave;
            w.start_wave(n);
            stuck = 0.0;
        }
        if w.cleared && w.clear_t > 1.0 {
            if w.portal.live { BASES.fetch_add(1, std::sync::atomic::Ordering::Relaxed); OPENED.fetch_add(w.portal.opened as u32, std::sync::atomic::Ordering::Relaxed); }
            if w.wave >= limit { return (w.wave, true, w.time, w.score) }
            if w.wave % 5 == 0 { w.heal(3); tries = (tries + 1).min(5) } else { w.heal(1); if !fell && tries < 3 { tries += 1 } }
            fell = false;
            let o = w.load.offer(&mut w.rng);
            // Prefer a card that completes a confluence, as a player would.
            let k = o.iter().copied().find(|&k| k != 255 && w.load.completes(k as usize).is_some()).unwrap_or(o[pick.below(3)]);
            if k != 255 { w.take_perk(k as usize) }
            let n = w.wave + 1;
            kept = w.pl;
            w.start_wave(n);
            stuck = 0.0;
        }
    }
}

#[test]
fn disc_banks_and_gains_heat() {
    let mut w = empty();
    w.pl.p = v2(-6.0, 0.0);
    w.step(&Cmd { aim: v2(0.0, 1.0), fire: true, power: 1.0, ..Cmd::default() }, 1.0 / 60.0);
    let mut top = 0;
    w.pl.p = v2(6.0, -4.0);
    for _ in 0..90 { w.step(&Cmd::default(), 1.0 / 60.0); for d in w.discs.iter().filter(|d| d.live) { top = top.max(d.banks) } }
    assert!(top >= 2, "expected banks, got {top}");
}

#[test]
fn restitution_acts_along_the_normal() {
    let mut w = empty();
    w.tune.0[DISC_DRAG] = 0.0;
    w.pl.p = v2(-6.0, 5.0);
    w.step(&Cmd { aim: v2(1.0, 1.0), fire: true, power: 1.0, ..Cmd::default() }, SUBSTEP);
    let v0 = w.discs.iter().find(|d| d.live).unwrap().v;
    for _ in 0..40 { w.step(&Cmd::default(), SUBSTEP) }
    let d = w.discs.iter().find(|d| d.live).unwrap();
    assert_eq!(d.banks, 1);
    assert!((d.v.x - v0.x).abs() < 0.01, "tangential speed changed");
    assert!((d.v.y + v0.y * w.tune[RESTITUTION]).abs() < 0.05, "normal speed {} from {}", d.v.y, v0.y);
}

#[test]
fn fast_discs_never_tunnel() {
    // Fastest lab disc, worst host frame, every direction, against real layouts.
    for seed in 0..12 {
        let mut w = world(seed);
        w.tune.0[DISC_SPEED] = 44.0;
        w.tune.0[RESTITUTION] = 1.2;
        // The arena the lab uses: the only place with these discs.
        w.start_wave(5);
        w.god = true;
        for i in 0..60 {
            let a = from_angle(i as f32 * 0.37 + seed as f32);
            w.pl.ammo = 4;
            w.step(&Cmd { aim: a, fire: true, power: 1.22, ..Cmd::default() }, 0.1);
            for d in w.discs.iter().filter(|d| d.live) {
                assert!(d.p.x.abs() < w.hw && d.p.y.abs() < w.hh);
                for c in w.cover.iter().filter(|c| c.live && !c.round && !c.door()) {
                    let q = d.p - c.p;
                    assert!(q.x.abs() > c.hx - 0.02 || q.y.abs() > c.hy - 0.02, "disc inside cover");
                }
            }
            w.pl.pending = 0;
            for d in w.discs.iter_mut() { if d.age > 1.0 { d.live = false } }
        }
    }
}

#[test]
fn frame_rate_does_not_change_the_flight() {
    let end = |dt: f32| {
        let mut w = empty();
        w.pl.p = v2(-9.0, -3.0);
        w.step(&Cmd { aim: v2(1.0, 0.31), fire: true, power: 1.0, ..Cmd::default() }, SUBSTEP);
        let n = (0.9 / dt).round() as usize;
        for _ in 0..n { w.step(&Cmd::default(), dt) }
        w.discs.iter().find(|d| d.live).map(|d| d.p).unwrap()
    };
    let a = end(1.0 / 120.0);
    for hz in [30.0, 60.0, 90.0, 144.0] {
        let b = end(1.0 / hz);
        assert!((a - b).len() < 0.35, "{hz} Hz drifted {} m", (a - b).len());
    }
}

#[test]
fn lob_lands_on_target_over_cover() {
    for g in [7.0, 24.0, 60.0] {
        let mut w = empty();
        w.tune.0[GRAVITY] = g;
        w.cover[0] = Cover { live: true, p: v2(-2.0, 0.0), hx: 0.5, hy: 1.5, round: false, h: 1.15, surf: Surf::Block, hp: 0, ..C0 };
        w.pl.p = v2(-6.0, 0.0);
        w.step(&Cmd { lob: Some(v2(2.0, 0.0)), ..Cmd::default() }, SUBSTEP);
        let mut hit = None;
        for _ in 0..400 {
            w.step(&Cmd::default(), SUBSTEP);
            if let Some(e) = w.ev[..w.ev_n].iter().find(|e| e.k == EV_BLAST) { hit = Some(e.p); break }
        }
        let p = hit.expect("the lob never landed");
        assert!((p - v2(2.0, 0.0)).len() < 0.3, "gravity {g}: landed at {p:?}");
    }
}

#[test]
fn walls_block_direct_shots_at_wardens_but_banks_reach_their_back() {
    let mut e = world(1).en[0];
    e.kind = WARDEN;
    e.face = 0.0; // facing +x
    assert!(World::blocked(&e, v2(-1.0, 0.0)), "a frontal disc must clang");
    assert!(!World::blocked(&e, v2(1.0, 0.0)), "a disc in the back must land");
}

#[test]
fn slam_hurts_launched_enemies() {
    let mut w = empty();
    w.en[0].p = v2(9.0, 0.0);
    w.en[0].spawn = 0.0;
    w.en[0].v = v2(20.0, 0.0);
    w.en[0].kb = 0.6;
    let hp = w.en[0].hp;
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.en[0].hp < hp, "no slam damage");
}

#[test]
fn perks_offer_three_distinct_and_run_dry_cleanly() {
    let mut r = Rng::new(3);
    let mut l = Loadout::new();
    let mut taken = 0;
    loop {
        let o = l.offer(&mut r);
        for i in 0..3 { for j in 0..i { assert!(o[i] == 255 || o[i] != o[j]) } }
        if o[0] == 255 { break }
        l.n[o[0] as usize] += 1;
        assert!(l.n[o[0] as usize] <= PERKS[o[0] as usize].max);
        taken += 1;
    }
    assert_eq!(taken, PERKS.iter().map(|p| p.max as usize).sum::<usize>());
    for i in 0..CONFLUENCES.len() { assert!(l.con(i)) }
}

// ---- cover, jumping and fear ---

fn wall(p: V2, hx: f32, hy: f32, h: f32) -> Cover { Cover { live: true, p, hx, hy, round: false, h, surf: Surf::Wall, hp: 0, ..C0 } }

#[test]
fn a_jump_reaches_low_blocks_but_not_tall_walls() {
    for (h, up) in [(LOW, true), (HIGH, false)] {
        let mut w = empty();
        w.top = MAX_COVER;
        w.cover[0] = wall(v2(0.0, 0.0), 1.0, 1.0, h);
        w.pl.p = v2(-1.7, 0.0);
        for i in 0..90 { w.step(&Cmd { mv: if w.pl.p.x < 0.0 { v2(1.0, 0.0) } else { V2::ZERO }, jump: i == 2, ..Cmd::default() }, SUBSTEP * 2.0) }
        assert_eq!(w.pl.z > 0.5, up, "height {h}: player at {:?}, z {}", w.pl.p, w.pl.z);
    }
}

#[test]
fn a_crate_beside_a_tall_wall_is_no_way_over_it() {
    // Up on the crate, then jump at the wall: only Spring Boots get across.
    for boots in [false, true] {
        let mut w = empty();
        if boots { w.take_perk(SPRINGS) }
        w.top = MAX_COVER;
        w.cover[0] = wall(v2(0.0, 0.0), 0.5, 0.5, LOW);
        w.cover[1] = wall(v2(0.7, 0.0), 0.2, 7.5, HIGH);
        w.pl.p = v2(0.0, 0.0);
        w.pl.z = LOW;
        w.pl.ground = LOW;
        for i in 0..150 { w.step(&Cmd { mv: v2(1.0, 0.0), jump: i % 40 == 2, ..Cmd::default() }, SUBSTEP * 2.0) }
        assert_eq!(w.pl.p.x > 0.9, boots, "player at {:?}, z {}", w.pl.p, w.pl.z);
    }
}

#[test]
fn a_half_wall_saves_at_least_every_other_time() {
    for (duck, least, most) in [(true, 100, 100), (false, 45, 70)] {
        let (mut hits, n) = (0, 100);
        let mut w = empty();
        w.god = false;
        w.lab = false;
        w.top = MAX_COVER;
        w.cover[0] = wall(v2(0.8, 0.0), 0.18, 1.2, LOW);
        for _ in 0..n {
            w.pl.p = V2::ZERO;
            w.pl.v = V2::ZERO;
            (w.pl.inv, w.pl.hp, w.pl.alive) = (0.0, 6, true);
            w.orb(v2(4.0, 0.0), v2(-ENEMY_SHOT, 0.0), 999, CHEST, 0, crate::side::BASE_SIDE);
            for _ in 0..24 { w.pl.duck = duck; w.step(&Cmd::default(), SUBSTEP); w.pl.duck = duck }
            hits += (w.pl.hp < 6) as i32;
        }
        let saved = 100 * (n - hits) / n;
        assert!((least..=most).contains(&saved), "ducked {duck}: {saved}% stopped");
    }
    // Flat behind it nothing gets through, crouched half does. In the open a
    // flat body is a small target.
    for (stance, block, least, most) in [(crate::body::PRONE, true, 100, 100), (crate::body::CROUCH, true, 35, 65), (0, true, 5, 40), (crate::body::PRONE, false, 35, 65), (0, false, 0, 0)] {
        let (mut hits, n) = (0, 200);
        let mut w = empty();
        (w.god, w.lab) = (false, false);
        w.top = MAX_COVER;
        if block { w.cover[0] = wall(v2(0.8, 0.0), 0.18, 1.2, LOW) }
        w.pl.manual = true;
        for _ in 0..n {
            w.pl.p = V2::ZERO;
            w.pl.v = V2::ZERO;
            w.pl.stance = stance;
            (w.pl.inv, w.pl.hp, w.pl.alive) = (0.0, 6, true);
            w.orb(v2(4.0, 0.0), v2(-ENEMY_SHOT, 0.0), 999, CHEST, 0, crate::side::BASE_SIDE);
            for _ in 0..24 { w.step(&Cmd::default(), SUBSTEP) }
            hits += (w.pl.hp < 6) as i32;
        }
        let saved = 100 * (n - hits) / n;
        assert!((least..=most).contains(&saved), "stance {stance}, wall {block}: {saved}% stopped");
    }
    // In the open every round lands.
    let mut w = empty();
    w.god = false;
    w.lab = false;
    w.pl.inv = 0.0;
    w.orb(v2(4.0, 0.0), v2(-ENEMY_SHOT, 0.0), 999, CHEST, 0, crate::side::BASE_SIDE);
    for _ in 0..24 { w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.pl.hp, 5);
}

#[test]
fn a_wall_stops_the_pressure_wave() {
    for covered in [false, true] {
        let mut w = empty();
        w.god = false;
        w.lab = false;
        w.pl.p = V2::ZERO;
        w.pl.inv = 0.0;
        if covered { w.top = MAX_COVER;
        w.cover[0] = wall(v2(0.8, 0.0), 0.2, 1.5, HIGH) }
        let hp = w.pl.hp;
        w.throw(v2(4.0, 0.0), 0.6, v2(1.6, 0.0), 0.4, 2.5, 20.0, OWN_ENEMY, 0, false);
        for _ in 0..120 { w.step(&Cmd::default(), SUBSTEP) }
        assert_eq!(w.pl.hp == hp, covered);
    }
}

#[test]
fn covering_fire_sends_enemies_into_cover() {
    // An enemy in the open, a wall next to it, rounds passing by its ears.
    let mut hid = 0;
    for s in 0..240 {
        let mut w = world(s);
        w.god = true;
        w.start_wave(1);
        for e in w.en.iter_mut() { e.live = false }
        // Nobody to call.
        for q in w.watch.phones.iter_mut() { q.live = false }
        let me = w.pl.p;
        // Somewhere the player can see.
        let c = w.cells().filter(|&i| w.seen[i] && !w.wall[i]).map(World::centre).filter(|p| w.room_at(*p) == w.room_at(me)).max_by(|a, b| (*a - me).len().min(7.0).total_cmp(&(*b - me).len().min(7.0))).unwrap();
        w.spawn(DRIFTER, false, Some(c));
        let k = w.en.iter().position(|e| e.live).unwrap();
        w.en[k].spawn = 0.0;
        w.en[k].hp = 9999.0;
        let off = (c - me).norm().rot(0.8 / (c - me).len());
        for _ in 0..200 {
            w.step(&Cmd { aim: off, gun: true, ..Cmd::default() }, SUBSTEP * 2.0);
            if w.en[k].state == T_HIDE && !w.los(w.en[k].p, w.pl.p, 0.6, 0.0) { hid += 1; break }
        }
    }
    assert!(hid >= 172, "only {hid} of 240 went into cover");
}

#[test]
fn every_base_is_connected_guarded_and_offers_cover() {
    for s in 0..120 {
        let mut w = world(s);
        w.start_wave([1, 2, 3, 4, 6, 9, 14, 21][s as usize % 8]);
        // A long way to go, through at least one steel door.
        assert!((w.portal.p - w.pl.p).len() > 20.0, "seed {s}: too close");
        assert!(w.cover.iter().filter(|c| c.live && c.surf == Surf::Steel).count() >= 1 && w.cover.iter().any(|c| c.live && c.surf == Surf::Wall));
        assert!(!w.wall[World::cell(w.portal.p)] && w.grid[World::cell(w.portal.p)] != FAR);
        assert!(w.cover.iter().any(|c| !c.live), "seed {s}: no room for more cover");
        w.step(&Cmd::default(), SUBSTEP);
        let open = w.cells().filter(|&i| !w.wall[i]).count();
        let reached = w.cells().filter(|&i| w.grid[i] != FAR).count();
        assert!(reached * 100 >= open * 99, "seed {s}: {reached} of {open} cells reachable");
        let seen = w.cells().filter(|&i| w.seen[i]).count();
        assert!(seen * 100 < open * 45, "seed {s}: {seen} of {open} cells in plain sight");
    }
}

// ---- gestures ----------------------------------------------------------------

struct Hand { g: Gestures, tune: Tune, raw: Raw }
impl Hand {
    fn new() -> Hand { Hand { g: Gestures::new(), tune: Tune::new(), raw: Raw { w: 800.0, h: 400.0, flags: F_TOUCH | F_ACTIVE | F_POINTS, ..Raw::default() } } }
    fn at(&mut self, t: &[(u16, u16, f32, f32)]) -> Gesture {
        self.raw.nt = t.len();
        for (i, &(id, flags, x, y)) in t.iter().enumerate() { self.raw.touches[i] = Touch { id, flags, x, y } }
        self.g.step(&self.raw, 1.0 / 60.0, &self.tune)
    }
}

#[test]
fn a_flick_throws_one_disc_and_no_rounds() {
    let mut h = Hand::new();
    h.at(&[(1, 1, 600.0, 200.0)]);
    for i in 1..5 { let g = h.at(&[(1, 0, 600.0 + 14.0 * i as f32, 200.0)]); assert!(g.flick.is_none() && g.gun.is_none()) }
    let g = h.at(&[(1, 2, 670.0, 200.0)]);
    let (d, p) = g.flick.expect("no flick on release");
    assert!(d.x > 0.99 && p >= 0.8);
}

#[test]
fn a_held_push_runs_the_gun_and_follows_the_thumb() {
    let mut h = Hand::new();
    h.at(&[(1, 1, 600.0, 200.0)]);
    let mut first = 0;
    for i in 1..=20 { let g = h.at(&[(1, 0, 600.0 + (3.0 * i as f32).min(45.0), 200.0)]); if g.gun.is_some() && first == 0 { first = i } }
    assert!((1..=9).contains(&first), "the gun took {first} frames to start");
    let mut d = V2::ZERO;
    for i in 1..=20 { d = h.at(&[(1, 0, 645.0 - 4.0 * i as f32, 200.0)]).gun.unwrap_or(d) }
    assert!(d.x < -0.9, "turning around needs a short move, still {d:?}");
    assert!(h.at(&[(1, 2, 565.0, 200.0)]).flick.is_none(), "letting go of the gun threw a disc");
}

#[test]
fn a_still_thumb_does_nothing_and_a_slow_push_fires() {
    let mut h = Hand::new();
    h.at(&[(1, 1, 600.0, 200.0)]);
    for _ in 0..15 { h.at(&[(1, 0, 600.0, 200.0)]); }
    let mut shot = false;
    for i in 0..15 { let g = h.at(&[(1, 0, 600.0 + 3.0 * i as f32, 200.0)]); assert!(g.flick.is_none()); shot |= g.gun.is_some() }
    assert!(shot, "a thumb that rested first has to be able to fire");
}

#[test]
fn both_thumbs_work_at_once() {
    let mut h = Hand::new();
    h.at(&[(1, 1, 150.0, 250.0)]);
    for _ in 0..10 { h.at(&[(1, 0, 200.0, 250.0)]); }
    h.at(&[(1, 0, 200.0, 250.0), (2, 1, 600.0, 200.0)]);
    let mut shot = false;
    for i in 1..12 {
        let g = h.at(&[(1, 0, 200.0, 250.0), (2, 0, 600.0, 200.0 - 5.0 * i as f32)]);
        assert!(g.mv.x > 0.8, "aiming interrupted movement");
        shot |= g.gun.is_some();
    }
    assert!(shot);
}

#[test]
fn a_left_tap_or_swipe_only_steers_and_lost_touches_release() {
    let mut h = Hand::new();
    h.at(&[(1, 1, 150.0, 250.0)]);
    h.at(&[(1, 0, 150.0, 220.0)]);
    let g = h.at(&[(1, 2, 150.0, 190.0)]);
    assert!(g.gun.is_none() && g.flick.is_none() && g.tap.is_none());
    h.at(&[(3, 1, 100.0, 200.0)]);
    h.at(&[(3, 0, 160.0, 200.0)]);
    assert!(h.at(&[]).mv == V2::ZERO && h.g.stick().is_none(), "a vanished touch kept steering");
}

// ---- soak and balance ----------------------------------------------------------

#[test]
fn soak_every_frame_rate() {
    for (i, dt) in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 30.0, 0.1].iter().enumerate() {
        let (i, dt) = (i as u64, *dt);
        let jobs: Vec<_> = (0..6).map(|s| std::thread::spawn(move || { run(1000 + s * 7 + i, 1.0, dt, 20); })).collect();
        for j in jobs { j.join().unwrap() }
    }
}

#[test]
fn same_seed_same_run() {
    let a = run(42, 1.0, 1.0 / 60.0, 6);
    let b = run(42, 1.0, 1.0 / 60.0, 6);
    assert_eq!((a.0, a.1, a.2.to_bits(), a.3), (b.0, b.1, b.2.to_bits(), b.3));
}

#[test]
fn nobody_arrives_behind_the_player() {
    let (mut n, mut portal) = (0, 0);
    for seed in 0..12u64 {
        let mut w = world(seed + 70);
        w.start_wave([1, 3, 6, 8][seed as usize % 4]);
        for step in 0..6 {
            // Wherever the player has got to on the way in.
            let to = w.portal.p;
            let p = w.pl.p + (to - w.pl.p) * (step as f32 / 6.0);
            w.pl.p = p;
            w.map_steps();
            for _ in 0..20 {
                let q = w.free_spot(0.4, 5.0).expect("no way in");
                n += 1;
                if (q - to).len() < 1.0 { portal += 1; continue }
                assert!((q - p).dot((to - p).norm()) > 0.0, "seed {seed}: {q:?} is behind {p:?}, portal {to:?}");
                assert!((q - p).len() >= 11.0);
            }
        }
    }
    println!("{n} arrivals, {portal} of them through the portal");
}

/// What killed them, by level up to 15 and cause; the last column counts those from behind.
static WHY: [[std::sync::atomic::AtomicU32; 9]; 16] = [const { [const { std::sync::atomic::AtomicU32::new(0) }; 9] }; 16];
static TRIED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static OPENED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static BASES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn report(name: &str, n: u64, lag: usize) -> (u32, [u32; 16]) {
    let mut reach = [0u32; 16];
    let (mut wins, mut time) = (0, 0.0);
    let jobs: Vec<_> = (0..4).map(|k| std::thread::spawn(move || {
        (0..n).filter(|s| s % 4 == k).map(|s| run_lag(s * 31 + 9, 1.0, 1.0 / 60.0, FINAL_WAVE, lag)).collect::<Vec<_>>()
    })).collect();
    for (wave, won, t, _) in jobs.into_iter().flat_map(|j| j.join().unwrap()) {
        reach[wave.min(15) as usize] += 1;
        wins += won as u32;
        time += t;
    }
    println!("{} deaths so far", TRIED.load(std::sync::atomic::Ordering::Relaxed));
    println!("the portal opened in {} of {} bases so far", OPENED.load(std::sync::atomic::Ordering::Relaxed), BASES.load(std::sync::atomic::Ordering::Relaxed));
    for (k, r) in WHY.iter().enumerate().skip(1) { println!("  level {k}: shot, wall, blast, touch, laser, knife, fire, gas, behind {:?}", r.iter().map(|c| c.swap(0, std::sync::atomic::Ordering::Relaxed)).collect::<Vec<_>>()); }
    println!("{name}: {wins}/{n} wins, mean run {:.0} s, final wave histogram {:?}", time / n as f32, &reach[1..]);
    (wins, reach)
}

#[test]
fn balance_report() {
    let n = 48u32;
    let (fast, all) = report("instant autopilot", n as u64, 0);
    let (slow, reach) = report("autopilot with 200 ms reactions", n as u64, 12);
    let (loose, first) = report("autopilot with 330 ms reactions and loose aim", 4 * n as u64, 20);
    // Few fall in the first two waves, so it takes many runs to count them.
    let early = ((reach[1] + reach[2]) as f32 + (first[1] + first[2]) as f32 / 4.0) / (2 * n) as f32;
    println!("{:.1}% of the slower ones fall by wave 2", early * 100.0);
    assert!(early <= 0.05, "the opening is too hard");
    // Neighbours lie within the noise of 48 runs, so only the ends need a margin.
    // It fights with its guns alone most of the time and never sneaks, so few
    // of its runs get to the end: how far it gets is what counts.
    let mean = |r: &[u32; 16]| r.iter().enumerate().map(|(k, &x)| k as f32 * x as f32).sum::<f32>() / n as f32;
    let (a, b, c) = (mean(&all), mean(&reach), mean(&first) / 4.0);
    println!("mean level reached {a:.1}, {b:.1}, {c:.1}");
    assert!(a > b + 1.0 && b > c + 1.0, "reactions should matter");
    // Whoever reacts at once wins nine times in ten since 8.8, so
    // that tells nothing any more. Whether it is given away is up to the others.
    assert!(fast > n / 2 && slow + loose < n, "a run should be winnable but not given away");
}

/// The loose autopilot alone, for tuning: about 40 s.
#[test]
#[ignore]
fn loose_report() { report("only 330 ms", 96, 20); }
/// The same with the best robot dog.
#[test]
#[ignore]
fn dog_report() { for lv in [1, 3] { DOG.store(lv, std::sync::atomic::Ordering::Relaxed); report(if lv == 1 { "330 ms with a new dog" } else { "330 ms with the best dog" }, 48, 20); } DOG.store(0, std::sync::atomic::Ordering::Relaxed); }

/// How long the three boss waves last for a build a player would have there.
#[test]
fn boss_fights_have_length() {
    for wave in [5u32, 10, 15] {
        let mut t: Vec<f32> = (0..24u64).map(|s| {
            let mut w = world(s * 7 + 1);
            w.god = true;
            let mut pick = Rng::new(s + 40);
            for _ in 1..wave { let o = w.load.offer(&mut w.rng); let k = o[pick.below(3)]; if k != 255 { w.take_perk(k as usize) } }
            w.start_wave(wave);
            let mut t = 0.0;
            while w.boss().is_some() && t < 200.0 { let c = w.autopilot(1.0); w.step(&c, 1.0 / 60.0); w.ev_n = 0; t += 1.0 / 60.0 }
            t
        }).collect();
        t.sort_by(f32::total_cmp);
        println!("boss wave {wave}: median {:.0} s, fastest {:.0} s, slowest {:.0} s", t[12], t[0], t[23]);
        // Out of a hundred one or two take longer, so the very last is let off.
        assert!(t[12] > 20.0 && t[22] < 150.0, "boss wave {wave} length is off");
    }
}

// ---- who knows what ----------------------------------------------------------

/// A room cut in two by a tall wall; the player on one side.
fn hall() -> Box<World> {
    let mut w = empty();
    w.lab = false;
    w.god = true;
    w.budget = 0.0;
    w.portal = Portal { live: true, p: v2(11.0, 6.0), ..PORTAL0 };
    w.pl.p = v2(-8.0, 0.0);
    // Bright everywhere, for good.
    w.lum_t = 1e9;
    w.top = MAX_COVER;
        w.cover[0] = wall(v2(-3.0, 0.0), 0.2, HALF_H, HIGH);
    w.step(&Cmd::default(), SUBSTEP);
    w
}
fn put(w: &mut World, kind: u8, p: V2, radio: bool) -> usize {
    w.spawn(kind, false, Some(p));
    let id = w.next_id.wrapping_sub(1);
    let k = w.en.iter().position(|e| e.live && e.id == id).unwrap();
    w.en[k].spawn = 0.0;
    w.en[k].radio = radio;
    k
}

#[test]
fn nobody_knows_until_someone_sees() {
    let mut w = hall();
    let a = put(&mut w, DRIFTER, v2(5.0, 0.0), true);
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert!(w.en[a].info > FORGET && w.alarm().0 == 0, "it knew through a wall");
    // Behind its back is safe for a moment, in front is not.
    let b = put(&mut w, DRIFTER, v2(-4.0, 0.0), false);
    w.en[b].face = 0.0;
    for _ in 0..8 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert!(w.en[b].info > FIGHT);
    w.en[b].p = v2(-4.0, 0.0);
    w.en[b].face = 3.14;
    for _ in 0..90 { w.en[b].face = 3.14; w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert_eq!(w.alarm().0, 2, "seen in plain sight");
}

#[test]
fn word_travels_by_voice_then_by_radio() {
    let mut w = hall();
    // The scout sees the player and has no radio. One in earshot has one, and
    // calls it in: then the whole base knows.
    let scout = put(&mut w, DRIFTER, v2(-4.2, 3.0), false);
    let near = put(&mut w, DRIFTER, v2(-1.5, 3.0), true);
    let far = put(&mut w, DRIFTER, v2(9.0, -6.0), true);
    let deaf = put(&mut w, DRIFTER, v2(9.0, 0.0), false);
    let mut order = vec![];
    for _ in 0..360 {
        w.en[scout].face = (w.pl.p - w.en[scout].p).angle();
        for (k, p) in [(near, v2(-1.5, 3.0)), (far, v2(9.0, -6.0)), (deaf, v2(9.0, 0.0))] { w.en[k].p = p }
        w.step(&Cmd::default(), SUBSTEP * 2.0);
        for k in [scout, near, far, deaf] { if w.en[k].info < FORGET && !order.contains(&k) { order.push(k) } }
        if order.contains(&far) && order.contains(&deaf) { break }
    }
    assert!(order.len() == 4 && order[..2] == [scout, near] && w.watch.on > 0.0, "{order:?}");
    assert!((w.en[far].last - w.pl.p).len() < 6.0, "the word was too vague");
}

#[test]
fn killing_the_caller_stops_the_message() {
    let mut w = hall();
    let a = put(&mut w, DRIFTER, v2(-4.2, 3.0), true);
    let far = put(&mut w, DRIFTER, v2(9.0, -6.0), true);
    for _ in 0..200 {
        w.en[a].face = (w.pl.p - w.en[a].p).angle();
        w.step(&Cmd::default(), SUBSTEP * 2.0);
        if w.en[a].msg_t > 0.0 { w.en[a].live = false; break }
    }
    assert!(!w.en[a].live, "it never called");
    for _ in 0..300 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert!(w.en[far].info > FORGET);
}

#[test]
fn the_portal_opens_unless_the_engineer_is_stopped() {
    // Left alone it opens and soldiers pour out.
    let mut w = world(4);
    w.start_wave(2);
    w.god = true;
    w.pl.hp = 99;
    let mut most = 0;
    for _ in 0..(110.0 / SUBSTEP / 4.0) as i32 {
        w.step(&Cmd::default(), SUBSTEP * 4.0);
        w.ev_n = 0;
        most = most.max(w.alive());
    }
    assert!(w.portal.opened && most > 8, "opened {} most {most}", w.portal.opened);
    // Shot often enough, it closes and changes sides.
    let hp = w.portal.hp;
    w.hit_portal(hp + 1.0);
    assert_eq!(w.portal.state, P_READY);

    let mut w = world(5);
    w.start_wave(2);
    w.god = true;
    for e in w.en.iter_mut().filter(|e| e.kind == ENGINEER) { e.live = false }
    w.step(&Cmd::default(), SUBSTEP);
    assert_eq!(w.portal.state, P_READY);
    w.pl.p = w.portal.p;
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP * 4.0); w.pl.p = w.portal.p }
    assert!(!w.cleared, "it takes a while to turn round");
    for _ in 0..300 { w.step(&Cmd::default(), SUBSTEP * 4.0); if !w.cleared { w.pl.p = w.portal.p } }
    assert!(w.cleared);
}

#[test]
fn a_diagonal_press_finds_the_enemy_nearby() {
    // Up and left is 135 degrees; the target is 24 degrees off that.
    let mut w = empty();
    w.pl.p = V2::ZERO;
    let k = put(&mut w, DUMMY, from_angle(2.356 + 0.42) * 6.0, false);
    let hp = w.en[k].hp;
    for _ in 0..60 { w.step(&Cmd { aim: from_angle(2.356), gun: true, assist: 30.0, ..Cmd::default() }, SUBSTEP * 2.0) }
    assert!(w.en[k].hp < hp, "assist missed");
}

#[test]
fn shotgun_keeps_its_own_shells_and_the_big_bomb_breaks_walls() {
    let mut w = empty();
    w.pl.p = v2(-4.0, 0.0);
    w.pl.mag = 11;
    w.step(&Cmd { pick: 5, ..Cmd::default() }, SUBSTEP);
    assert_eq!((w.pl.weapon, w.pl.mag, w.pl.stash[PISTOL]), (SHOTGUN, ARMS[SHOTGUN].mag, 11));
    let k = put(&mut w, DUMMY, v2(-1.5, 0.0), false);
    let hp = w.en[k].hp;
    for _ in 0..30 { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP * 2.0) }
    assert!(hp - w.en[k].hp > 25.0, "a shell up close should hurt: {}", hp - w.en[k].hp);
    w.en[k].live = false;
    w.top = MAX_COVER;
    // Brick falls, concrete does not.
    for (surf, falls) in [(Surf::Brick, true), (Surf::Wall, false)] {
        w.cover[0] = Cover { surf, ..wall(v2(4.0, 0.0), 0.2, 2.0, HIGH) };
        (w.pl.bigs, w.pl.big_cd) = (1, 0.0);
        w.step(&Cmd { big: Some(v2(3.0, 0.0)), ..Cmd::default() }, SUBSTEP);
        for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
        assert_eq!(!w.cover[0].live, falls, "{:?}", surf as u8);
    }
}

#[test]
fn a_rocket_opens_brick_and_wood_gives_way_to_a_gun() {
    let mut w = empty();
    w.armory = true;
    w.pl.p = v2(-4.0, 0.0);
    w.top = MAX_COVER;
    w.cover[0] = Cover { surf: Surf::Brick, ..wall(v2(3.0, 0.0), 0.2, 2.0, HIGH) };
    let fire = |w: &mut World, pick: u8, n: i32| { w.step(&Cmd { pick, ..Cmd::default() }, SUBSTEP); for _ in 0..n { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP * 2.0); w.ev_n = 0 } };
    fire(&mut w, 7, 200);
    assert!(!w.cover[0].live, "brick stood against a rocket");
    w.cover[0] = Cover { surf: Surf::Wood, hp: WOOD_HP, ..wall(v2(3.0, 0.0), 0.2, 1.0, HIGH) };
    fire(&mut w, 3, 300);
    assert!(!w.cover[0].live, "wood stood against a machine gun");
    w.cover[0] = Cover { surf: Surf::Brick, hp: WOOD_HP, ..wall(v2(3.0, 0.0), 0.2, 1.0, HIGH) };
    fire(&mut w, 3, 300);
    assert!(w.cover[0].live, "brick fell to a machine gun");
}

fn ground(seed: u64) -> Box<World> {
    let mut w = world(seed);
    w.start_range();
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0 }
    w
}
#[test]
fn everything_on_the_test_ground_can_be_reached_and_nobody_dies_there() {
    let mut w = ground(3);
    w.map_walls();
    w.map_steps();
    let shut = w.cells().filter(|&c| !w.wall[c] && w.grid[c] == FAR).count();
    assert!(shut < 12, "{shut} cells nobody can get to");
    assert!((0..ARMS.len()).all(|k| w.has_arm(k)) && w.mates[..4].iter().all(|m| m.live));
    assert!(w.en.iter().filter(|e| e.live && e.kind == DUMMY).count() >= 13, "targets");
    assert!(w.en.iter().any(|e| e.live && human(e.kind)), "nobody in the house");
    // An attack on somebody who just stands there, twice.
    for _ in 0..2 { w.raid(); for _ in 0..(40.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0; sane(&w) } }
    assert!(w.pl.alive);
}
#[test]
fn orders_go_to_whoever_was_picked() {
    let mut w = ground(4);
    let wait = |w: &mut World, s: f32| for _ in 0..(s / SUBSTEP) as i32 { for e in w.en.iter_mut() { if human(e.kind) { e.live = false } } w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0 };
    let me = w.pl.p;
    w.step(&Cmd { order: Some(me + v2(5.0, -2.0)), who: 1 << 2, ..Cmd::default() }, SUBSTEP);
    wait(&mut w, 5.0);
    assert!((w.mates[2].p - me - v2(5.0, -2.0)).len() < 1.0, "went to {:?}", w.mates[2].p);
    assert!([0, 1, 3].iter().all(|&k| !w.mates[k].hold && (w.mates[k].p - me).len() < 4.0), "the others went too");
    // The engineer builds both things where they were asked for.
    let n = w.cover.iter().filter(|c| c.live).count();
    let spot = me + v2(3.0, -4.0);
    w.step(&Cmd { order: Some(spot), who: 1, job: J_WALL, ..Cmd::default() }, SUBSTEP);
    wait(&mut w, 8.0);
    assert_eq!(w.cover.iter().filter(|c| c.live).count(), n + 1, "no barricade");
    w.step(&Cmd { order: Some(me + v2(0.0, -5.0)), who: 1, job: J_GUN, ..Cmd::default() }, SUBSTEP);
    wait(&mut w, 8.0);
    let g = w.mates[MAX_MATES];
    assert!(g.live && g.kind == TURRET, "no sentry gun");
    // It shoots whoever comes, and is not one of the four.
    let k = put(&mut w, DRIFTER, g.p + v2(0.0, -7.0), false);
    for _ in 0..(4.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0 }
    assert!(!w.en[k].live || w.en[k].hp < w.en[k].max_hp, "the gun did nothing");
    // Asked to hold fire, they do, until told otherwise.
    w.step(&Cmd { order: Some(me), who: u8::MAX, job: J_QUIET, ..Cmd::default() }, SUBSTEP);
    assert!(w.mates[..4].iter().all(|m| m.hush));
    w.step(&Cmd { order: Some(me), who: u8::MAX, job: J_QUIET, ..Cmd::default() }, SUBSTEP);
    assert!(w.mates[..4].iter().all(|m| !m.hush));
}

#[test]
fn engineers_work_beside_the_portal_not_in_it() {
    let mut w = world(3);
    w.god = true;
    w.start_wave(8);
    for _ in 0..200 { w.step(&Cmd::default(), SUBSTEP * 4.0) }
    for e in w.en.iter().filter(|e| e.live && e.kind == ENGINEER) { let d = (e.p - w.portal.p).len(); assert!(d > 1.4 && d < 2.7, "{d} state {} v {:?}", e.state, e.v) }
    assert!(w.portal.k > 0.0);
}

// ---- the base ----------------------------------------------------------------

#[test]
fn the_kick_grows_with_the_gun() {
    let slide = |k: usize| {
        let mut w = empty();
        w.pl.p = V2::ZERO;
        w.step(&Cmd { pick: k as u8 + 1, ..Cmd::default() }, SUBSTEP);
        for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP) }
        // Half a second on the trigger, then come to rest.
        for _ in 0..60 { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP) }
        for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
        -w.pl.p.x
    };
    let d: Vec<f32> = [PISTOL, RIFLE, HEAVY_GUN, MAGNUM, SHOTGUN].iter().map(|&k| slide(k)).collect();
    println!("pushed back in half a second: pistol {:.2} m, machine gun {:.2}, heavy {:.2}, Magnum {:.2}, shotgun {:.2}", d[0], d[1], d[2], d[3], d[4]);
    assert!(d.windows(2).all(|p| p[0] < p[1]) && d[4] > 1.0, "{d:?}");
}

#[test]
fn doors_open_for_everybody_but_locked_ones_need_the_card() {
    let mut w = hall();
    w.cover[0].live = false;
    w.cover[1] = wall(v2(-3.0, -4.3), 0.2, 3.3, HIGH);
    w.cover[2] = wall(v2(-3.0, 4.3), 0.2, 3.3, HIGH);
    w.cover[3] = Cover { surf: Surf::Door, hp: 100, ..wall(v2(-3.0, 0.0), 0.1, 1.0, HIGH) };
    w.pl.p = v2(-6.0, 0.0);
    for _ in 0..200 { w.step(&Cmd { mv: v2(1.0, 0.0), ..Cmd::default() }, SUBSTEP * 2.0) }
    assert!(w.pl.p.x > -3.0, "a normal door stayed shut");
    w.pl.p = v2(-6.0, 0.0);
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
    w.cover[3].locked = true;
    w.locked = true;
    for _ in 0..200 { w.step(&Cmd { mv: v2(1.0, 0.0), ..Cmd::default() }, SUBSTEP * 2.0) }
    assert!(w.pl.p.x < -3.0, "walked through a locked door");
    w.cover[3].locked = false;
    w.locked = false;
    w.pl.p = v2(-10.0, 5.0);
    let k = put(&mut w, DRIFTER, v2(2.0, 0.0), false);
    let mut through = false;
    for _ in 0..400 { w.en[k].info = 99.0; w.en[k].spot = 0.0; w.en[k].state = T_SEEK; w.en[k].goal = v2(-7.0, 0.0); w.en[k].t = 1.0; w.step(&Cmd::default(), SUBSTEP * 2.0); if w.en[k].p.x < -4.0 { through = true; break } }
    assert!(through, "locked out of its own base: {:?}", w.en[k].p);
    w.en[k].live = false;
    for _ in 0..120 { w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert!(w.cover[3].live && w.cover[3].h > 1.0, "the door stayed open");
    // Nearly shot through already: a pistol takes a hundred rounds for all of it.
    w.cover[3].hp = 8;
    w.pl.p = v2(-5.0, 0.0);
    for _ in 0..120 { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP * 2.0) }
    assert!(!w.cover[3].live, "the door held {}", w.cover[3].hp);
}

#[test]
fn one_covers_while_the_other_moves_and_they_come_from_two_sides() {
    let (mut split, mut blind, mut near, mut fired, mut wide) = (0, false, 99.0f32, 0, 0.0f32);
    for seed in 2..6 {
    let mut w = world(seed);
    (w.hw, w.hh) = (20.5, 12.5);
    w.god = true;
    w.portal = Portal { live: true, p: v2(19.0, 11.0), ..PORTAL0 };
    w.wave = 3;
    // The player sits behind a half wall and does nothing.
    w.pl.p = v2(-6.0, 0.0);
    w.top = MAX_COVER;
        w.cover[0] = wall(v2(-5.2, 0.0), 0.18, 1.4, LOW);
    for (i, p) in [v2(3.0, -4.0), v2(3.0, 4.0), v2(6.0, 0.0), v2(-1.0, 7.0)].iter().enumerate() { w.cover[1 + i] = wall(*p, 0.18, 1.0, LOW) }
    w.grid_t = 0.0;
    let a = put(&mut w, DRIFTER, v2(4.0, -4.0), false);
    let b = put(&mut w, DRIFTER, v2(4.0, 4.0), false);
    let me = w.pl.p;
    for k in [a, b] { w.en[k].info = 0.0; w.en[k].last = me }
    for _ in 0..1500 {
        w.pulse_t = 9.0;
        w.budget = 0.0;
        w.step(&Cmd::default(), SUBSTEP * 2.0);
        fired += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_SPIT).count();
        w.ev_n = 0;
        let (x, y) = (w.en[a], w.en[b]);
        split += (x.role != y.role && x.role != crate::squad::R_NONE && y.role != crate::squad::R_NONE) as i32;
        blind |= x.blind || y.blind;
        near = near.min((x.p - w.pl.p).len()).min((y.p - w.pl.p).len());
        wide = wide.max(wrap_angle((x.p - w.pl.p).angle() - (y.p - w.pl.p).angle()).abs());
    }
    }
    println!("two against one behind a wall: roles split {split} of 6000 steps, {fired} rounds, blind fire {blind}, closest {near:.1} m, widest angle {:.0} deg", wide.to_degrees());
    assert!(split > 1200 && fired > 50 && near < 6.0 && wide > 0.9);
}

#[test]
fn quiet_brings_somebody_looking() {
    let mut found = 0;
    for s in 0..10 {
        let mut w = world(s + 30);
        w.god = true;
        w.start_wave(2);
        for _ in 0..(45.0 / SUBSTEP / 4.0) as i32 { w.step(&Cmd::default(), SUBSTEP * 4.0); w.ev_n = 0; if w.alarm().0 == 2 { found += 1; break } }
    }
    assert!(found >= 7, "in only {found} of 10 bases did anyone come within 45 s");
}

#[test]
fn a_commando_leaves_the_portal_to_hunt() {
    let mut w = world(8);
    w.god = true;
    w.start_wave(6);
    let c = w.portal.p;
    w.pl.p = w.open_near(c - w.plan.way * 8.0);
    let (mut out, mut far, mut held) = (0, 0.0f32, 99);
    for _ in 0..900 {
        w.step(&Cmd::default(), SUBSTEP * 4.0);
        w.ev_n = 0;
        let h: Vec<_> = w.en.iter().filter(|e| e.live && e.kind == GUARD && e.role == crate::squad::R_HUNT).collect();
        out = out.max(h.len());
        for e in &h { far = far.max((e.p - c).len()) }
        held = held.min(w.en.iter().filter(|e| e.live && e.kind == GUARD && e.role != crate::squad::R_HUNT).count());
    }
    assert!(out >= 1 && far > 4.0, "{out} went, {far:.1} m");
    assert!(held >= 1, "nobody stayed with the portal");
}

#[test]
fn the_wounded_go_for_help_and_come_back() {
    let mut mended = 0;
    for s in 0..10 {
        let mut w = world(s + 60);
        w.god = true;
        w.start_wave(3);
        w.pl.p = v2(-99.0, -99.0);
        w.pl.p = w.plan.rooms[0].mid();
        let Some(k) = w.en.iter().position(|e| e.live && human(e.kind) && !stays(e.kind)) else { continue };
        w.en[k].hp = w.en[k].max_hp * 0.3;
        w.wounded(k);
        let hp = w.en[k].hp;
        for _ in 0..(40.0 / SUBSTEP / 4.0) as i32 { w.step(&Cmd::default(), SUBSTEP * 4.0); w.ev_n = 0; if w.en[k].mended { break } }
        mended += (w.en[k].mended && w.en[k].hp > hp * 1.8) as i32;
    }
    assert!(mended >= 8, "only {mended} of 10 were patched up");
}

#[test]
fn gear_arrives_and_gets_picked_up_while_beasts_pour_in() {
    let (mut armed, mut guns) = (0, 0);
    for s in 0..8 {
        let mut w = world(s + 90);
        w.god = true;
        w.start_wave(4);
        let (mut beasts, mut arm, mut gun) = (0, false, false);
        for _ in 0..(140.0 / SUBSTEP / 4.0) as i32 {
            w.step(&Cmd::default(), SUBSTEP * 4.0);
            w.ev_n = 0;
            beasts = beasts.max(w.en.iter().filter(|e| e.live && beast(e.kind)).count());
            arm |= w.en.iter().any(|e| e.live && e.arm == 1);
            gun |= w.en.iter().any(|e| e.live && e.kind == TURRET);
        }
        assert!(w.portal.opened && beasts >= 5, "seed {s}: {beasts} beasts, portal {} at {:.2}, {} engineers, {} left", w.portal.opened, w.portal.k, w.en.iter().filter(|e| e.live && e.kind == ENGINEER).count(), w.alive());
        armed += arm as i32;
        guns += gun as i32;
    }
    println!("within 140 s: machine guns in {armed} of 8 bases, a mounted laser in {guns}");
    assert!(armed >= 6 && guns >= 2);
}

#[test]
fn a_clean_kill_raises_no_alarm() {
    let mut w = hall();
    w.cover[0].live = false;
    let a = put(&mut w, DRIFTER, v2(2.0, 0.0), false);
    let b = put(&mut w, DRIFTER, v2(4.0, 3.0), false);
    w.en[a].face = 0.0;
    w.en[b].face = 0.0;
    w.hurt(a, 999.0, S_DISC, v2(1.0, 0.0), 0);
    for _ in 0..90 { w.en[b].face = 0.0; w.step(&Cmd::default(), SUBSTEP * 2.0) }
    assert!(!w.en[a].live && w.en[b].info > FORGET, "the dead called for help");
}

// ---- version 5: every shot counts ------------------------------------------

/// A long open hall in a base, with one enemy who looks away.
fn aisle(kind: u8, at: V2) -> (Box<World>, usize) {
    let mut w = hall();
    w.cover[0].live = false;
    w.pl.face = v2(1.0, 0.0);
    w.step(&Cmd::default(), SUBSTEP);
    let i = put(&mut w, kind, at, false);
    w.en[i].face = 0.0;
    (w, i)
}

#[test]
fn two_seconds_of_steady_aim_are_dead_on() {
    let (mut w, i) = aisle(DRIFTER, v2(4.0, 0.3));
    w.en[i].hp = 60.0;
    let aim = Cmd { aim: (w.en[i].p - w.pl.p).norm(), ..Cmd::default() };
    let mut t = 0.0;
    while w.pl.focus < 1.0 && t < 5.0 { w.en[i].v = V2::ZERO; w.en[i].stun = 1.0; w.step(&aim, SUBSTEP); t += SUBSTEP }
    assert!((1.7..2.3).contains(&t), "sharp after {t} s");
    w.step(&Cmd { gun: true, ..aim }, SUBSTEP);
    assert!(w.pl.focus < 0.7, "a shot keeps the aim");
    for _ in 0..120 { w.en[i].stun = 1.0; w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.en[i].live, "a settled pistol shot at 12 m did not kill");
    // Swinging the gun round loses it, and keys alone never get all the way.
    let (mut w, _) = aisle(DRIFTER, v2(4.0, 6.0));
    for _ in 0..600 { w.step(&Cmd { aim: v2(1.0, 0.0), rough: true, ..Cmd::default() }, SUBSTEP) }
    assert!((w.pl.focus - 0.7).abs() < 0.01);
    w.step(&Cmd { aim: v2(0.0, 1.0), ..Cmd::default() }, SUBSTEP);
    assert!(w.pl.focus < 0.05);
}

#[test]
fn armor_saves_once_and_nicks_add_up() {
    let mut w = hall();
    w.god = false;
    w.deadly = true;
    (w.pl.hp, w.pl.max_hp, w.pl.inv) = (2, 2, 0.0);
    w.hurt_player(1, v2(1.0, 0.0));
    assert!(w.pl.alive && w.pl.hp == 1, "the vest did not hold");
    w.lay(w.pl.p, PK_VEST);
    w.step(&Cmd::default(), SUBSTEP);
    assert_eq!(w.pl.hp, 2, "a new vest");
    for _ in 0..3 { w.pl.inv = 0.0; w.nick(v2(1.0, 0.0), 0.34) }
    assert_eq!(w.pl.hp, 1, "three ricochets make a hit");
    w.pl.inv = 0.0;
    w.hurt_player(1, v2(1.0, 0.0));
    assert!(!w.pl.alive, "one hit without armor should kill");
}

#[test]
fn rounds_run_out_and_boxes_bring_more() {
    let mut w = hall();
    let fire = Cmd { aim: v2(-1.0, 0.0), gun: true, ..Cmd::default() };
    for _ in 0..120 * 60 { w.step(&fire, SUBSTEP) }
    assert!(w.pl.mag == 0 && w.pl.spare[PISTOL] == 0, "the pistol never ran dry");
    w.lay(w.pl.p, PK_AMMO);
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.pl.mag > 0, "a box of ammunition did not help");
    assert!(!w.has_arm(SHOTGUN));
    w.lay(w.pl.p, PK_ARM + SHOTGUN as u8);
    w.step(&Cmd::default(), SUBSTEP);
    assert!(w.pl.weapon == SHOTGUN && w.pl.mag == 6 && w.pl.spare[SHOTGUN] > 0);
}

#[test]
fn every_base_holds_a_weapon_armor_and_ammunition() {
    for seed in 0..30u64 {
        let mut w = world(seed);
        let wave = [1, 2, 3, 4, 6][seed as usize % 5];
        w.start_wave(wave);
        let n = |a: u8, b: u8| w.picks.iter().filter(|p| p.live && p.kind >= a && p.kind <= b).count();
        assert!(n(PK_AMMO, PK_AMMO) >= 2 && n(PK_VEST, PK_VEST) >= 1 && n(PK_TURNER, PK_TURNER) == 1 && n(PK_ARM, 99) >= 1, "seed {seed}");
        for p in w.picks.iter().filter(|p| p.live) { assert!(!w.wall[World::cell(p.p)] && w.grid[World::cell(p.p)] != FAR, "seed {seed}: kind {} is out of reach", p.kind) }
    }
}

#[test]
fn a_knife_from_behind_is_silent() {
    let (mut w, i) = aisle(DRIFTER, v2(-7.0, 0.0));
    let j = put(&mut w, DRIFTER, v2(-3.0, 3.0), true);
    w.en[j].face = 0.0;
    // A tap kills even with a persuader in the pocket.
    w.step(&Cmd { knife: true, ..Cmd::default() }, SUBSTEP);
    w.step(&Cmd::default(), SUBSTEP);
    assert!(!w.en[i].live, "the knife missed");
    assert!(w.en[j].info > FORGET && w.en[j].ear_t <= 0.0, "somebody heard it");
    // A leaping hound is fended off once without being asked.
    let (mut w, i) = aisle(HOUND, v2(-7.4, 0.0));
    w.god = false;
    let hp = w.pl.hp;
    for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.pl.hp == hp && !w.en[i].live, "the hound got through");
}

#[test]
fn a_held_knife_turns_one_enemy_who_then_fights_for_the_player() {
    let (mut w, i) = aisle(DRIFTER, v2(-7.0, 0.0));
    w.pl.turners = 1;
    let hold = Cmd { knife: true, ..Cmd::default() };
    for _ in 0..(TURN_HOLD / SUBSTEP) as i32 + 4 { w.step(&hold, SUBSTEP) }
    assert!(!w.en[i].live && w.mates[0].live && w.pl.turners == 0, "nobody was turned");
    // Follows, and stays where it is told.
    w.pl.p = v2(-8.0, 6.0);
    for _ in 0..360 { w.step(&Cmd::default(), SUBSTEP) }
    assert!((w.mates[0].p - w.pl.p).len() < 3.0, "left behind");
    w.step(&Cmd { order: Some(v2(0.0, 0.0)), ..Cmd::default() }, SUBSTEP);
    for _ in 0..600 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.mates[0].hold && w.mates[0].p.len() < 1.2, "did not go where it was sent: {:?}", w.mates[0].p);
    assert!(!w.mates[0].sweep.on, "still looking round at {:?} for {:?}", w.mates[0].p, w.mates[0].post);
    // Quiet while nobody is on to them, then it shoots.
    let j = put(&mut w, DRIFTER, v2(6.0, 0.0), false);
    w.en[j].face = 0.0;
    for _ in 0..120 { w.en[j].stun = 1.0; w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.en[j].hp, w.en[j].max_hp, "it gave the player away");
    w.pl.quiet = 0.0;
    for _ in 0..480 { w.pl.quiet = 0.0; w.en[j].stun = 1.0; w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.en[j].live, "the follower never helped");
}

#[test]
fn turning_reaches_a_few_steps_and_is_a_gamble_with_who_knows() {
    let go = |info: f32, wound: bool, at: f32| {
        let (mut w, i) = aisle(DRIFTER, v2(-8.0 + at, 0.0));
        assert_eq!(w.pl.turners, 1, "a run starts with one");
        (w.en[i].info, w.en[i].wound, w.en[i].face) = (info, wound, 3.14159);
        if w.turnable() == i { w.odds(&w.en[i]) } else { 0.0 }
    };
    assert!(go(99.0, false, 3.2) == 1.0, "out of reach from the front");
    assert!(go(99.0, false, 4.5) == 0.0 && (0.2..0.6).contains(&go(0.0, false, 3.0)) && go(0.0, true, 3.0) == 1.0);
}

#[test]
fn a_room_left_behind_turns_into_a_fading_memory() {
    let mut w = hall();
    w.pl.p = v2(-8.0, 0.0);
    for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP) }
    let c = World::cell(v2(-6.0, 3.0));
    assert!(w.view[c] && w.memory(c) == 1.0);
    w.pl.p = v2(8.0, 0.0);
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP) }
    let a = w.memory(c);
    for _ in 0..2400 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.view[c] && w.known[c] && a < 1.0 && a > w.memory(c) && w.memory(c) > 0.0, "{a} {}", w.memory(c));
    assert_eq!(w.memory(World::cell(v2(20.0, 20.0))).min(1.0), w.memory(World::cell(v2(20.0, 20.0))));
}

#[test]
fn somebody_sneaking_up_is_heard_and_felt() {
    let (mut w, i) = aisle(DRIFTER, v2(-13.0, 0.0));
    w.pl.face = v2(1.0, 0.0);
    (w.en[i].info, w.en[i].face) = (0.0, 0.0);
    let (mut steps, mut felt) = (0, 0);
    for _ in 0..120 {
        w.god = true;
        w.en[i].info = 0.0;
        w.en[i].v = v2(2.0, 0.0);
        w.step(&Cmd::default(), SUBSTEP);
        steps += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_STEP).count();
        felt += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_SENSE).count();
        w.ev_n = 0;
    }
    assert!(steps >= 2 && felt == 1 && w.sense > 0.3 && w.sense_dir.x < -0.9, "{steps} steps, {felt}, {}", w.sense);
}

#[test]
fn indoors_a_tall_wall_stops_a_grenade() {
    let mut w = hall();
    w.pl.nades = 3;
    let far = v2(2.0, 0.0);
    assert!(w.lob_target(far).x < -3.0, "the throw goes through the roof");
    w.step(&Cmd { lob: Some(far), ..Cmd::default() }, SUBSTEP);
    assert!(w.pl.nades == 2 && w.bombs.iter().any(|b| b.live));
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP); for b in w.bombs.iter().filter(|b| b.live) { assert!(b.p.x < -2.9, "over the wall") } }
}

#[test]
fn fog_hides_them_and_the_scanner_feels_them_move() {
    let mut w = hall();
    let i = put(&mut w, DRIFTER, v2(-1.0, 0.0), false);
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.en[i].vis == 0.0 && !w.known[World::cell(v2(6.0, 0.0))] && w.known[World::cell(v2(-6.0, 3.0))]);
    let mut pings = 0;
    for _ in 0..600 { w.en[i].v = v2(0.0, 1.5); w.ev_n = 0; w.step(&Cmd::default(), SUBSTEP); pings += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_PING).count() }
    assert!(pings >= 4 && w.blips.iter().any(|b| b.1 > 0.0), "{pings} pings");
}

#[test]
fn a_dash_sends_a_barrel_rolling() {
    let mut w = hall();
    w.barrels[0] = Barrel { live: true, p: v2(-6.8, 4.0), ..R0 };
    w.pl.p = v2(-7.9, 4.0);
    w.cover[0].live = false;
    w.step(&Cmd { dash: Some(v2(1.0, 0.0)), mv: v2(1.0, 0.0), ..Cmd::default() }, SUBSTEP);
    for _ in 0..240 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.barrels[0].p.x > -1.5, "only got to {:?}", w.barrels[0].p);
}

#[test]
fn commandos_hear_of_trouble_and_nobody_unaware_is_a_threat() {
    let (mut w, i) = aisle(DRIFTER, v2(-3.0, 0.0));
    let g = put(&mut w, GUARD, v2(9.0, 7.0), true);
    w.en[g].face = 0.0;
    for _ in 0..40 { w.en[i].stun = 1.0; w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.en[i].vis > 0.9);
    assert!(w.threat().is_none(), "would shoot somebody who knows nothing");
    w.en[i].info = 0.0;
    w.en[i].last = w.pl.p;
    for _ in 0..90 { w.en[i].info = 0.0; w.en[i].stun = 1.0; w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.threat().is_some());
    assert!(w.en[g].info < FORGET && (w.en[g].last - w.pl.p).len() < 4.0, "the commando was not told");
}

#[test]
fn a_new_base_is_unknown() {
    for wave in [1, 3, 6] {
        let mut w = world(wave as u64);
        w.start_wave(wave);
        for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
        let (n, m) = (w.known.iter().filter(|&&k| k).count(), w.cover.iter().filter(|c| c.live && c.known).count());
        println!("wave {wave}: {n} cells known, {m} of {} things", w.cover.iter().filter(|c| c.live).count());
        assert!(n < CELLS / 3, "wave {wave} starts with {n} cells known");
    }
}

#[test]
fn the_disc_locks_everybody_in_sight_and_comes_back() {
    let (mut w, i) = aisle(DRIFTER, v2(-4.5, 0.0));
    let j = put(&mut w, DRIFTER, v2(-5.0, 3.0), false);
    // Behind the wall, out of sight.
    let k = put(&mut w, DRIFTER, v2(9.0, 0.0), false);
    w.cover[0].live = true;
    w.grid_t = 0.0;
    let hold = Cmd { seek: true, ..Cmd::default() };
    let still = |w: &mut World| for e in w.en.iter_mut() { e.stun = 1.0 };
    for _ in 0..(1.3 / SUBSTEP) as i32 { still(&mut w); w.step(&hold, SUBSTEP) }
    let hidden = !w.en[k].shown;
    assert_eq!(w.seeker.n, if hidden { 2 } else { 3 });
    assert!(w.seeker.path_n >= 4 && w.en[i].live);
    for _ in 0..(3.0 / SUBSTEP) as i32 { still(&mut w); w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.en[i].live && !w.en[j].live && (!hidden || w.en[k].live), "somebody was missed");
    assert!(w.seeker.state == D_CHARGE && w.seeker.cd < CHARGE_TIME, "it never came back");
    for _ in 0..(CHARGE_TIME / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.seeker.state, D_READY);
}

#[test]
fn the_hall_opens_with_the_key_card_only() {
    let mut locked = 0;
    for seed in 0..40u64 {
        let mut w = world(seed);
        w.start_wave([1, 2, 3, 6, 9][seed as usize % 5]);
        if !w.locked { continue }
        locked += 1;
        let c = w.cover.iter().position(|c| c.live && c.locked).expect("nothing to open");
        assert!(w.picks.iter().any(|p| p.live && p.kind == PK_CARD) && w.grid[World::cell(w.card_p)] != FAR, "seed {seed}: no way to the card");
        assert!(w.en.iter().filter(|e| e.live && e.post.is_some()).count() >= 1, "seed {seed}: nobody watches the card");
        w.hit_solid(c, 9999.0);
        assert!(w.cover[c].live, "shot open");
        // At the door from outside, without and then with the card.
        for e in w.en.iter_mut() { e.live = false }
        let d = w.cover[c];
        let out = if d.hx < d.hy { v2(0.75, 0.0) } else { v2(0.0, 0.75) };
        let p = if w.place[World::cell(d.p + out)] == crate::level::HALL { d.p - out } else { d.p + out };
        for card in [false, true] {
            w.card = card;
            for _ in 0..90 { w.pl.p = p; w.pl.v = V2::ZERO; w.step_only_doors() }
            assert_eq!(w.cover[c].h < 0.5, card, "seed {seed}");
        }
    }
    assert!(locked > 30, "only {locked} of 40 have a card");
}

#[test]
fn a_jump_shows_nothing_over_the_walls() {
    let mut w = hall();
    w.pl.p = v2(-6.0, 0.0);
    w.map_sight();
    let a = w.seen.iter().filter(|&&s| s).count();
    w.pl.z = 1.3;
    w.map_sight();
    let far = w.cells().filter(|&c| w.seen[c] && !w.los(w.pl.p, World::centre(c), HIGH - 0.1, 0.0)).count();
    assert!(a > 0 && far == 0, "{far} cells seen through a wall");
}

#[test]
fn one_goes_round_and_comes_from_behind() {
    let (mut hits, mut seen) = (0, 0);
    for seed in 0..12u64 {
        let mut w = world(seed + 5);
        w.start_wave(4);
        w.god = true;
        for _ in 0..60 * 90 {
            for e in w.en.iter_mut().filter(|e| e.live && human(e.kind)) { e.info = e.info.min(8.0); e.last = w.pl.p }
            w.step(&Cmd::default(), 1.0 / 60.0);
            if w.en.iter().any(|e| e.live && e.state == T_SNEAK) { seen += 1 }
            // It strikes from close by; a blast may throw the player off after that.
            for e in w.en.iter().filter(|e| e.live && e.state == T_STAB) { hits += 1; assert!(e.t < 0.46 || (e.p - w.pl.p).len() < 4.0) }
            w.ev_n = 0;
        }
    }
    println!("creeping {seen} steps, blade out {hits}");
    assert!(seen > 500 && hits > 0, "nobody ever came from behind");
}

#[test]
fn the_beeps_get_tighter_and_the_mist_fades_first() {
    let gap = |at: f32| {
        let mut w = hall();
        w.cover[0].live = true;
        let i = put(&mut w, DRIFTER, v2(at, 0.0), false);
        let mut n = 0;
        for _ in 0..600 { w.en[i].shown = false; w.en[i].v = v2(0.0, 1.0); w.en[i].p = v2(at, 0.0); w.ev_n = 0; w.pl.p = v2(-7.0, 0.0); w.step(&Cmd::default(), SUBSTEP); n += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_PING).count() }
        n
    };
    let (far, near) = (gap(4.5), gap(0.8));
    assert!(near > far, "{near} beeps near, {far} far off");
}

#[test]
fn a_mounted_laser_watches_the_doors() {
    let (mut n, mut on, mut sees) = (0, 0, 0);
    for seed in 0..8u64 {
        let mut w = world(seed + 40);
        w.start_wave(3);
        w.god = true;
        for _ in 0..60 * 160 {
            w.step(&Cmd::default(), 1.0 / 60.0);
            w.ev_n = 0;
            for e in w.en.iter().filter(|e| e.live && e.kind == TURRET && e.info > 30.0 && e.spawn <= 0.0) {
                let (door, k) = w.watched(e.p);
                n += 1;
                sees += (k > 0) as u32;
                on += door[..k].iter().any(|d| wrap_angle((*d - e.p).angle() - e.face).abs() < 0.12) as u32;
            }
        }
    }
    println!("mounted lasers: {n} steps, {sees} with a door in view, {on} on a door");
    assert!(n > 1000 && sees * 10 > n * 9 && on * 10 > n * 7, "it looks at walls");
}

#[test]
fn they_say_where_the_player_is_and_go_round_both_sides() {
    let (mut plans, mut wide, mut count) = (0, 0.0f32, 0);
    for seed in 0..12u64 {
        let mut w = world(seed + 90);
        w.start_wave(6);
        w.god = true;
        let mut was = 0.0;
        for _ in 0..60 * 60 {
            w.step(&Cmd::default(), 1.0 / 60.0);
            w.ev_n = 0;
            if w.squad.hold > 10.0 && was <= 0.0 {
                plans += 1;
                for t in [TASK_COVER, TASK_LEFT, TASK_RIGHT] { assert!(w.en.iter().any(|e| e.live && e.task == t), "nobody for part {t}") }
            }
            if w.squad.hold < 5.0 && was >= 5.0 {
                // Half way through, how far apart are the sides they came to?
                let on = |t: u8| w.en.iter().filter(move |e| e.live && e.task == t).map(|e| (e.p - w.pl.p).angle());
                for a in on(TASK_LEFT) { for b in on(TASK_RIGHT) { wide += wrap_angle(a - b).abs(); count += 1 } }
            }
            was = w.squad.hold;
        }
    }
    println!("{plans} plans, sides {:.0} degrees apart", wide / count.max(1) as f32 * 57.3);
    assert!(plans >= 8 && wide / count.max(1) as f32 > 1.0);
}
#[test]
fn breath_runs_out_and_comes_back() {
    let mut w = empty();
    let run = Cmd { mv: v2(1.0, 0.0), sprint: true, ..Cmd::default() };
    let go = |w: &mut World, c: &Cmd, t: f32| { let mut top = 0.0f32; for _ in 0..(t / SUBSTEP) as i32 { if w.pl.p.x > 8.0 { w.pl.p.x = -8.0 } w.step(c, SUBSTEP); w.ev_n = 0; top = w.pl.v.len() } top };
    let a = go(&mut w, &run, 1.0);
    let b = go(&mut w, &run, 5.0);
    assert!(w.pl.winded && a > b * 1.4, "{a} fresh, {b} spent");
    go(&mut w, &Cmd::default(), 4.0);
    assert!(!w.pl.winded && go(&mut w, &run, 1.0) > b * 1.4);
}

#[test]
fn lamps_hang_break_and_leave_the_dark() {
    let (mut lit, mut dark) = (0, 0);
    for seed in 0..20u64 {
        let mut w = world(seed);
        w.start_wave(4);
        for r in &w.plan.rooms[..w.plan.n] {
            let l = w.lamps.iter().filter(|l| l.live && !l.broken && l.p.x > r.x0 as f32 - 1.0 && l.p.x < r.x1 as f32 + 1.0 && l.p.y > r.y0 as f32 - 1.0 && l.p.y < r.y1 as f32 + 1.0).count();
            if l > 0 { lit += 1 } else { dark += 1 }
        }
        assert!(w.exposed() > 0.4, "seed {seed}: the start is dark");
        // A shot along the wall's normal takes one out.
        let k = w.lamps.iter().position(|l| l.live && !l.broken).expect("no lamp");
        let l = w.lamps[k];
        for e in w.en.iter_mut() { e.live = false }
        w.torch = false;
        let q = l.p + l.n * 0.8;
        let before = w.lum[World::cell(q)];
        w.smash(l.p, 0.4);
        for _ in 0..20 { w.step(&Cmd::default(), SUBSTEP) }
        assert!(w.lamps[k].broken && w.lum[World::cell(q)] < before);
    }
    println!("{lit} rooms with a lamp, {dark} without");
    assert!(lit > dark * 2 && dark > lit / 10);
}
#[test]
fn the_dark_hides_people_until_the_light_finds_them() {
    let mut w = empty();
    w.portal = Portal { live: true, p: v2(11.0, 6.0), ..PORTAL0 };
    w.lab = false;
    w.budget = 0.0;
    w.hang_lamps(1);
    for l in w.lamps.iter_mut() { l.live = false }
    w.pl.p = v2(-6.0, 0.0);
    let i = put(&mut w, DUMMY, v2(1.0, 0.0), false);
    let look = |w: &mut World, d: V2, on: bool| { w.torch = on; w.pl.p = v2(-6.0, 0.0); for _ in 0..30 { w.step(&Cmd { aim: d, ..Cmd::default() }, SUBSTEP); w.ev_n = 0 } w.en[i].shown };
    assert!(!look(&mut w, v2(1.0, 0.0), false), "seen in the dark");
    assert!(look(&mut w, v2(1.0, 0.0), true), "not found by the light");
    assert!(!look(&mut w, v2(-1.0, 0.0), true), "seen behind the back");
    // A fire lights the place and burns whoever stands in it.
    let (hp, p) = (w.en[i].hp, w.en[i].p);
    let j = put(&mut w, DRIFTER, p + v2(0.0, 1.2), false);
    w.ignite(p + v2(0.0, 0.9), 5.0);
    let was = w.en[j].hp;
    for _ in 0..60 { look(&mut w, v2(-1.0, 0.0), false); if w.en[j].hp < was { break } }
    assert!(look(&mut w, v2(-1.0, 0.0), false) && w.en[j].hp < was && hp > 0.0);
}

/// Presses as the player would, inside the green or outside.
fn press(w: &mut World, inside: bool) {
    let tap = Cmd { knife: true, ..Cmd::default() };
    for _ in 0..4000 {
        w.pl.hp = w.pl.max_hp;
        w.pl.p = w.term.at;
        if !w.term.on || ((w.term.x - w.term.zone).abs() < w.term.half() * 0.8) == inside { break }
        w.step(&Cmd::default(), SUBSTEP);
    }
    w.step(&tap, SUBSTEP);
    w.step(&Cmd::default(), SUBSTEP);
    // The wires have a test of their own.
    w.term.wires.done = true;
}

#[test]
fn the_computer_gives_cameras_doors_and_the_disc() {
    let mut found = 0;
    for seed in 0..40u64 {
        let mut w = world(seed);
        w.start_wave([1, 2, 3, 6, 9][seed as usize % 5]);
        if !w.term.live { continue }
        found += 1;
        assert!(w.grid[World::cell(w.term.at)] != FAR && w.without_card()[World::cell(w.term.at)], "seed {seed}: out of reach");
        assert!((w.term.p - w.term.at).len() < 1.2, "seed {seed}: too far from the wall");
        if seed % 4 != 0 { continue }
        // Whoever stands near would take the press for themselves.
        for e in w.en.iter_mut() { e.stun = 1e6; if (e.p - w.term.at).len() < 4.0 { e.live = false } }
        w.pl.p = w.term.at;
        w.pl.v = V2::ZERO;
        w.step(&Cmd::default(), SUBSTEP);
        press(&mut w, true);
        assert!(w.term.on, "seed {seed}: it did not start");
        for k in 0..LOCKS { for _ in 0..HITS { press(&mut w, true) } assert!(w.term.done(k), "seed {seed}: lock {k}") }
        assert!(!w.term.on && !w.locked);
        for _ in 0..(5.0 / SUBSTEP) as i32 { w.pl.p = w.term.at; w.pl.hp = w.pl.max_hp; w.step(&Cmd::default(), SUBSTEP) }
        assert!(w.cover.iter().filter(|c| c.live && c.door()).all(|c| c.h < 0.5), "seed {seed}: a door is shut");
        // The disc takes everybody in the base in one flight.
        let n = w.en.iter().filter(|e| e.live).count();
        for _ in 0..(12.0 / SUBSTEP) as i32 { for e in w.en.iter_mut() { e.stun = 1.0 } w.pl.hp = w.pl.max_hp; w.step(&Cmd { seek: true, ..Cmd::default() }, SUBSTEP) }
        assert!(w.seeker.n >= n.min(20), "seed {seed}: {} of {n}", w.seeker.n);
        for _ in 0..(40.0 / SUBSTEP) as i32 { for e in w.en.iter_mut() { e.stun = 1.0 } w.pl.hp = w.pl.max_hp; w.step(&Cmd::default(), SUBSTEP); if w.seeker.state == D_CHARGE { break } }
        assert!(w.seeker.state == D_CHARGE, "seed {seed}: never came back");
        let left = w.en.iter().filter(|e| e.live && e.kind != TURRET && w.time > 60.0).count();
        assert!(w.kills as usize + 3 >= n.min(20), "seed {seed}: {} of {n}, {left} left", w.kills);
    }
    assert!(found > 34, "{found} of 40 bases have a computer");
}

#[test]
fn three_misses_at_the_computer_raise_the_alarm() {
    let mut w = world(3);
    w.start_wave(3);
    assert!(w.term.live);
    let at = w.term.at;
    for e in w.en.iter_mut() { if (e.p - at).len() < 4.0 { e.live = false } }
    w.pl.p = at;
    press(&mut w, true);
    for _ in 0..3 { assert!(w.term.on); press(&mut w, false) }
    assert!(!w.term.on && w.term.shut > 7.0 && !w.at_term());
    assert!(w.en.iter().any(|e| e.live && e.ear_t > 0.0), "nobody heard");
}

/// A base with the player in a room of it, four followers and nobody else.
fn squad(seed: u64, kinds: [u8; 4]) -> (Box<World>, V2) {
    let mut w = world(seed);
    w.start_wave(3);
    w.god = true;
    for e in w.en.iter_mut() { e.live = false }
    w.supply_t = 1e6;
    // Orders only.
    w.drive.off = true;
    let r = (2..w.plan.n).filter(|&i| w.plan.rooms[i].kind != crate::level::CORRIDOR).max_by_key(|&i| { let r = w.plan.rooms[i]; (r.x1 - r.x0) * (r.y1 - r.y0) }).unwrap();
    let to = w.open_near(w.plan.rooms[r].mid());
    w.pl.p = to;
    for k in 0..4 { w.mates[k] = Mate { live: true, kind: kinds[k], ..MATE0 } }
    w.gather_mates();
    (w, to)
}
/// Time passes with nobody new coming in.
fn alone(w: &mut World, cmd: &Cmd, secs: f32) {
    for _ in 0..(secs / SUBSTEP) as i32 { for e in w.en.iter_mut() { e.live = false } w.step(cmd, SUBSTEP); w.ev_n = 0 }
}

#[test]
fn a_squad_of_four_follows_and_holds_a_room() {
    let (mut held, mut ways, mut stood) = (0, 0, 0);
    for seed in 0..12u64 {
        let (mut w, to) = squad(seed, [DRIFTER; 4]);
        w.pl.p = w.open_near(to + v2(4.0, 0.0));
        alone(&mut w, &Cmd::default(), 4.0);
        for m in &w.mates[..4] { assert!((m.p - w.pl.p).len() < 5.5, "seed {seed}: left behind") }
        w.step(&Cmd { order: Some(to), ..Cmd::default() }, SUBSTEP);
        if !w.mates[0].hold { continue }
        alone(&mut w, &Cmd::default(), 8.0);
        for k in 0..4 {
            let m = w.mates[k];
            assert!(m.hold);
            held += 1;
            stood += ((m.p - m.post).len() < 0.8) as i32;
            for j in 0..k { assert!((w.mates[j].post - m.post).len() > 0.9, "seed {seed}: two on one spot") }
        }
        let mut seen: Vec<V2> = vec![];
        for m in &w.mates[..4] { if !seen.contains(&m.watch) { seen.push(m.watch) } }
        ways += seen.len();
    }
    println!("{stood} of {held} at their posts, {ways} ways in watched");
    assert!(held >= 32 && stood * 10 >= held * 9);
}

#[test]
fn an_engineer_builds_and_a_medic_helps() {
    let (mut built, mut open, mut covered) = (0, 0, 0);
    for seed in 0..12u64 {
        let (mut w, to) = squad(seed, [ENGINEER, MEDIC, DRIFTER, DRIFTER]);
        w.pl.p = w.open_near(to + v2(3.5, 0.0));
        let n = w.cover.iter().filter(|c| c.live).count();
        w.step(&Cmd { order: Some(to), ..Cmd::default() }, SUBSTEP);
        alone(&mut w, &Cmd::default(), 22.0);
        built += w.cover.iter().filter(|c| c.live).count() as i32 - n as i32;
        for m in &w.mates[..4] { if w.half_cover(m.post, m.watch).is_some() { covered += 1 } else { open += 1 } }
        // One is down where the player is not, and the medic gets them up.
        w.mates[2].down = 28.0;
        w.mates[2].hp = 0;
        w.pl.p = w.plan.rooms[0].mid();
        alone(&mut w, &Cmd::default(), 14.0);
        assert!(w.mates[2].live && w.mates[2].down <= 0.0, "seed {seed}: nobody helped");
    }
    println!("{built} barricades in 12 bases, {covered} posts covered and {open} open");
    assert!(built >= 6 && covered > open);
}

/// Nobody fights back: time for the squad to do its work.
fn calmly(w: &mut World, secs: f32, mut stop: impl FnMut(&World) -> bool) -> bool {
    for _ in 0..(secs / SUBSTEP) as i32 { for e in w.en.iter_mut() { e.info = 99.0; e.spot = 0.0 } w.pl.hp = w.pl.max_hp; w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0; if stop(w) { return true } }
    false
}
#[test]
fn a_scout_goes_out_comes_back_and_knows_the_way() {
    let (mut back, mut found, mut lost) = (0, 0, 0);
    for seed in 0..30u64 {
        let mut w = world(seed);
        w.start_wave(4);
        w.mates[0] = Mate { live: true, kind: DRIFTER, ..MATE0 };
        w.gather_mates();
        let before = w.known.iter().filter(|k| **k).count();
        let me = w.pl.p;
        w.step(&Cmd { order: Some(me), who: 1, job: J_SCOUT, ..Cmd::default() }, SUBSTEP);
        assert!(w.mates[0].job == J_SCOUT);
        let mut far = 0.0f32;
        if !calmly(&mut w, 100.0, |w| { far = far.max((w.mates[0].p - me).len()); !w.mates[0].live || w.mates[0].job == J_GO }) || !w.mates[0].live { lost += 1; continue }
        back += 1;
        assert!(far > 6.0 || w.recon.on || w.mates[0].loud < 20.0, "seed {seed}: never left, {far} loud {} hp {} t {}", w.mates[0].loud, w.mates[0].hp, w.mates[0].build);
        assert!(w.known.iter().filter(|k| **k).count() > before + 20, "seed {seed}: saw nothing");
        if !w.recon.on { continue }
        found += 1;
        // The route starts at the player, never crosses a wall, and gets there.
        let mut way = [V2::ZERO; TRAIL_MAX];
        let n = w.trail(&mut way);
        assert!(n > 2 && (way[0] - w.pl.p).len() < 3.0);
        for k in 1..n { assert!((way[k] - way[k - 1]).len() < 1.5 && !w.wall[World::cell(way[k])], "seed {seed}: through a wall") }
        assert!(n == TRAIL_MAX || (way[n - 1] - w.recon.goal).len() < 1.0, "seed {seed}: ends elsewhere");
    }
    println!("{back} scouts came back, {found} with a route, {lost} lost");
    // Over 150 bases 44 in 100 bring a route, with robots about and without, so
    // thirty bases bring ten at least.
    assert!(back >= 21 && found >= 10);
}
#[test]
fn a_drone_looks_and_returns_unless_it_is_shot_down() {
    let mut w = ground(6);
    let me = w.pl.p;
    let to = v2(16.0, -5.0);
    assert!(!w.known[World::cell(to)]);
    w.step(&Cmd { order: Some(to), who: 1, job: J_DRONE, ..Cmd::default() }, SUBSTEP);
    assert!(w.recon.drone.live);
    for _ in 0..(60.0 / SUBSTEP) as i32 { for e in w.en.iter_mut() { if human(e.kind) { e.live = false } } w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0; if !w.recon.drone.live { break } }
    assert!(!w.recon.drone.live && w.recon.drone.cd > 0.0 && w.known[World::cell(to)], "it did not look");
    assert!(!w.launch_drone(me, to), "it charges first");
    w.recon.drone.cd = 0.0;
    w.launch_drone(me, me + v2(0.0, -8.0));
    put(&mut w, DRIFTER, me + v2(1.0, -10.0), false);
    for m in w.mates.iter_mut() { m.live = false }
    w.pl.p = v2(-20.0, 22.0);
    for _ in 0..(12.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0 }
    assert!(!w.recon.drone.live && w.recon.drone.cd > 20.0, "nobody shot at it");
}
#[test]
fn mines_are_seen_close_by_shot_cleared_or_stepped_on() {
    let mut laid = 0;
    for seed in 0..20u64 {
        let mut w = world(seed);
        w.start_wave(7);
        for m in w.recon.mines.iter().filter(|m| m.live) { laid += 1; assert!((m.p - w.pl.p).len() >= 8.0 && !w.wall[World::cell(m.p)], "seed {seed}") }
    }
    println!("{laid} mines in 20 bases");
    assert!(laid >= 40);
    let field = || { let mut w = empty(); (w.lab, w.god) = (false, false); for e in w.en.iter_mut() { e.live = false } w.portal.live = true; w.portal.p = v2(300.0, 300.0); w.pl.p = v2(-5.0, 0.0); w.pl.face = v2(1.0, 0.0); w.lay_mine(v2(2.0, 0.0)); w.map_walls(); w };
    let mut w = field();
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.recon.mines[0].known, "seen from 7 m");
    w.pl.p = v2(-2.0, 0.0);
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.recon.mines[0].known, "not seen from 4 m");
    for _ in 0..90 { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP) }
    assert!(!w.recon.mines[0].live && w.pl.hp == w.pl.max_hp, "a shot sets it off, and nobody is hurt 4 m away");
    // Walked into, it goes off; jumped over, it does not.
    let mut w = field();
    w.pl.p = v2(1.0, 0.0);
    (w.pl.inv, w.god, w.lab) = (0.0, false, false);
    let hp = w.pl.hp;
    for _ in 0..200 { w.step(&Cmd { mv: if w.pl.p.x < 1.9 { v2(1.0, 0.0) } else { V2::ZERO }, ..Cmd::default() }, SUBSTEP) }
    assert!(!w.recon.mines[0].live && w.pl.hp < hp, "live {} hp {} of {hp} at {:?}", w.recon.mines[0].live, w.pl.hp, w.pl.p);
    // The engineer clears one that was found.
    let mut w = field();
    w.pl.p = v2(-1.0, 0.0);
    w.mates[0] = Mate { live: true, kind: ENGINEER, p: v2(-2.0, 0.0), ..MATE0 };
    for e in w.en.iter_mut() { e.live = false }
    let n = w.pl.nades;
    for _ in 0..(8.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(!w.recon.mines[0].live && w.pl.nades == n + 1 && w.pl.hp == w.pl.max_hp, "not cleared");
}
#[test]
fn the_beaten_give_up_and_can_be_taken_along() {
    let mut gave = 0;
    for seed in 0..12u64 {
        let mut w = ground(seed);
        for e in w.en.iter_mut() { e.live = false }
        w.pl.p = v2(-15.0, 20.0);
        w.pl.face = v2(1.0, 0.0);
        for m in w.mates.iter_mut() { m.hush = true }
        let k = put(&mut w, DRIFTER, v2(-10.0, 20.0), false);
        w.en[k].hp = w.en[k].max_hp * 0.3;
        w.en[k].wound = true;
        for _ in 0..(4.0 / SUBSTEP) as i32 { w.step(&Cmd { aim: v2(1.0, 0.0), ..Cmd::default() }, SUBSTEP); w.ev_n = 0; if w.en[k].state == T_GIVE { break } }
        if w.en[k].state != T_GIVE { continue }
        gave += 1;
        // Nobody of ours shoots them, and they do not shoot.
        for m in w.mates.iter_mut() { m.hush = false }
        for _ in 0..(3.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0; w.en.iter_mut().filter(|e| e.id != 0 && human(e.kind) && e.state != T_GIVE).for_each(|e| e.live = false) }
        assert!(w.en[k].live && w.en[k].state == T_GIVE, "seed {seed}: shot with their hands up");
        assert!(w.threat().is_none());
        w.mates[3].live = false;
        w.pl.p = w.en[k].p - v2(1.4, 0.0);
        let left = w.pl.turners;
        w.step(&Cmd { knife: true, ..Cmd::default() }, SUBSTEP);
        assert!(!w.en[k].live && w.mates[3].live && w.pl.turners == left, "seed {seed}: not taken along");
    }
    println!("{gave} of 12 gave up");
    assert!(gave >= 6);
}

#[test]
fn shift_goes_down_in_two_steps_and_running_gets_up() {
    let mut w = empty();
    let press = Cmd { stance: true, manual: true, ..Cmd::default() };
    for want in [1, 2, 0, 1] { for _ in 0..3 { w.step(&press, SUBSTEP) } assert_eq!(w.pl.stance, want); w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.pl.duck && w.eye() < LOW);
    w.pl.up_t = 0.0;
    assert!(w.eye() > LOW, "shooting over a wall shows the head");
    for _ in 0..30 { w.step(&Cmd { mv: v2(1.0, 0.0), sprint: true, manual: true, ..Cmd::default() }, SUBSTEP) }
    assert_eq!(w.pl.stance, 0);
    // Flat, a shot meets the half wall; crouched, it goes over.
    for (stance, over) in [(crate::body::PRONE, false), (crate::body::CROUCH, true)] {
        let mut w = empty();
        w.top = MAX_COVER;
        w.cover[0] = wall(v2(0.9, 0.0), 0.18, 1.2, LOW);
        w.pl.p = V2::ZERO;
        (w.pl.manual, w.pl.stance) = (true, stance);
        let k = put(&mut w, SPLITTER, v2(5.0, 0.0), false);
        let hp = w.en[k].hp;
        for _ in 0..60 { w.en[k].p = v2(5.0, 0.0); w.en[k].stun = 9.0; w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, manual: true, ..Cmd::default() }, SUBSTEP) }
        assert_eq!(!w.en[k].live || w.en[k].hp < hp, over, "stance {stance}");
    }
}
#[test]
fn crates_and_barrels_can_be_pushed_together() {
    let mut w = empty();
    w.lab = false;
    w.top = MAX_COVER;
    w.cover[0] = Cover { surf: Surf::Crate, hp: 9, ..wall(v2(1.5, 0.0), 0.5, 0.5, LOW) };
    w.cover[1] = wall(v2(5.0, 0.0), 0.5, 3.0, HIGH);
    w.pl.p = V2::ZERO;
    for _ in 0..600 { w.step(&Cmd { mv: v2(1.0, 0.0), manual: true, ..Cmd::default() }, SUBSTEP) }
    assert!((w.cover[0].p.x - 4.0).abs() < 0.1 && w.cover[0].p.y == 0.0, "the crate is at {:?}", w.cover[0].p);
    // Four barrels do not end up inside each other.
    let mut w = empty();
    for k in 0..4 { w.barrels[k] = Barrel { live: true, p: v2(2.0 + 0.3 * k as f32, 0.1 * k as f32), v: V2::ZERO, fuse: -1.0 } }
    w.pl.p = v2(-8.0, 5.0);
    for _ in 0..120 { w.step(&Cmd::default(), SUBSTEP) }
    for a in 0..4 { for b in 0..a { assert!((w.barrels[a].p - w.barrels[b].p).len() > 0.8, "{a} in {b}") } }
}

#[test]
fn a_flash_blinds_whoever_looks_and_smoke_hides() {
    use crate::tactics::*;
    // Looking at it, looking away, flat behind a half wall, behind a tall one.
    let blind = |face: V2, stance: u8, h: f32| {
        let mut w = empty();
        w.top = MAX_COVER;
        if h > 0.0 { w.cover[0] = wall(v2(0.9, 0.0), 0.18, 1.2, h) }
        (w.pl.p, w.pl.face, w.pl.stance, w.pl.manual, w.pl.duck) = (V2::ZERO, face, stance, true, stance > 0);
        w.go_off(v2(4.0, 0.0), FLASH, OWN_ENEMY);
        w.pl.blind
    };
    let (at, away) = (v2(1.0, 0.0), v2(-1.0, 0.0));
    assert!(blind(at, 0, 0.0) > 2.0 && blind(at, 0, LOW) > 2.0);
    assert!((0.1..0.8).contains(&blind(away, 0, 0.0)));
    assert!(blind(at, crate::body::PRONE, LOW) == 0.0 && blind(at, crate::body::CROUCH, LOW) == 0.0 && blind(at, 0, HIGH) == 0.0);
    // Thrown by the player it stuns a soldier who looks that way.
    let mut w = hall();
    w.cover[0].live = false;
    let k = put(&mut w, DRIFTER, v2(2.0, 0.0), false);
    w.en[k].face = 3.14159;
    let (mut gone, n) = (false, w.pl.flashes);
    w.step(&Cmd { lob: Some(v2(-1.0, 0.0)), kind: FLASH, ..Cmd::default() }, SUBSTEP);
    for _ in 0..240 { w.en[k].face = 3.14159; w.en[k].p = v2(2.0, 0.0); w.step(&Cmd::default(), SUBSTEP); gone |= w.en[k].stun > 2.0 }
    assert!(gone && w.pl.flashes == n - 1);
    // Smoke between two people.
    let mut w = empty();
    let (a, b) = (v2(-5.0, 0.0), v2(5.0, 0.0));
    assert!(w.sight(a, b, CHEST, 0.0));
    w.go_off(V2::ZERO, SMOKE, OWN_PLAYER);
    for _ in 0..240 { w.step_tactics(SUBSTEP) }
    assert!(!w.sight(a, b, CHEST, 0.0) && w.sight(a, v2(-5.0, 6.0), CHEST, 0.0) && w.los(a, b, CHEST, 0.0));
    for _ in 0..1800 { w.step_tactics(SUBSTEP) }
    assert!(w.sight(a, b, CHEST, 0.0), "the smoke stayed");
}
#[test]
fn they_push_boxes_into_cover_and_throw_something_before_they_go_in() {
    use crate::tactics::*;
    let (mut began, mut moved, mut thrown, mut walled) = (0, 0, [0; 4], 0);
    for seed in 0..16u64 {
        let mut w = world(seed);
        w.start_wave(if seed % 2 == 0 { 4 } else { 7 });
        w.god = true;
        // Word gets round that somebody is there, and nobody sees who.
        let me = w.pl.p;
        let open = w.shut_in();
        let start: Vec<V2> = w.cover.iter().map(|c| c.p).collect();
        let mut was = [false; MAX_ENEMIES];
        for s in 0..(40.0 / SUBSTEP) as i32 {
            if s % 240 == 0 { for e in w.en.iter_mut().filter(|e| e.live && human(e.kind)) { e.info = e.info.min(7.0); e.last = me } }
            w.step(&Cmd::default(), SUBSTEP);
            for i in 0..MAX_ENEMIES { let on = w.en[i].live && w.en[i].state == T_SHOVE; if on && !was[i] { began += 1 } was[i] = on }
            for b in w.bombs.iter().filter(|b| b.live && b.owner == OWN_ENEMY && b.t <= SUBSTEP * 1.01) { thrown[b.kind as usize] += 1 }
            w.ev_n = 0;
        }
        moved += w.cover.iter().zip(&start).filter(|(c, p)| c.live && c.surf == Surf::Crate && (c.p - **p).len() > 0.5).count();
        walled += (w.shut_in() > open) as i32;
    }
    println!("{began} boxes begun, {moved} moved in 16 bases, {walled} ways closed; thrown: {thrown:?}");
    assert!(moved >= 8 && walled == 0 && thrown[1] + thrown[2] + thrown[3] >= 4);
}

#[test]
fn the_squad_checks_corners_when_sent_into_a_room() {
    // Somebody stands still in the corner beside the door, unaware. Whoever is
    // sent in finds them before they are past.
    let (mut found, mut n, mut looked, mut corners) = (0, 0, 0, 0);
    for seed in 0..24u64 {
        let mut w = world(seed);
        w.start_wave(3);
        for e in w.en.iter_mut() { e.live = false }
        w.god = true;
        for k in 0..3 { w.mates[k] = Mate { live: true, kind: DRIFTER, p: w.pl.p, way: w.pl.p, post: w.pl.p, ..MATE0 } }
        let here = w.room_at(w.pl.p);
        let Some(r) = (0..w.plan.n).filter(|&r| Some(r) != here && !w.cut_off(w.pl.p, w.open_near(w.plan.rooms[r].mid())) && w.plan.rooms[r].kind != crate::level::HALL && { let q = w.plan.rooms[r]; q.x1 - q.x0 > 3 && q.y1 - q.y0 > 3 }).min_by(|&a, &b| (w.plan.rooms[a].mid() - w.pl.p).len2().total_cmp(&(w.plan.rooms[b].mid() - w.pl.p).len2())) else { continue };
        let q = w.plan.rooms[r];
        let Some(c) = [v2(q.x0 as f32, q.y0 as f32), v2(q.x1 as f32, q.y0 as f32), v2(q.x0 as f32, q.y1 as f32), v2(q.x1 as f32, q.y1 as f32)].into_iter().find(|c| !w.wall[World::cell(*c)]) else { continue };
        n += 1;
        let k = put(&mut w, DRIFTER, c, false);
        let to = w.open_near(q.mid());
        w.step(&Cmd { order: Some(to), who: 7, ..Cmd::default() }, SUBSTEP);
        let mut seen = [false; 4];
        for _ in 0..(25.0 / SUBSTEP) as i32 {
            let e = &mut w.en[k];
            if e.live { (e.p, e.v, e.info, e.spot, e.stun, e.fear) = (c, V2::ZERO, 99.0, 0.0, 1.0, 0.0) }
            w.step(&Cmd::default(), SUBSTEP);
            w.ev_n = 0;
            for m in w.mates[..3].iter().filter(|m| w.room_at(m.p) == Some(r)) {
                for (i, c) in [v2(q.x0 as f32, q.y0 as f32), v2(q.x1 as f32, q.y0 as f32), v2(q.x0 as f32, q.y1 as f32), v2(q.x1 as f32, q.y1 as f32)].iter().enumerate() { seen[i] |= wrap_angle((*c - m.p).angle() - m.face).abs() < 0.5 }
            }
        }
        if w.en[k].live { println!("seed {seed}: missed in corner {c:?} room {:?} mates {:?}", (q.x0, q.x1, q.y0, q.y1), w.mates[..3].iter().map(|m| (m.p, m.post, m.sweep.on)).collect::<Vec<_>>()) }
        found += !w.en[k].live as i32;
        looked += seen.iter().filter(|s| **s).count();
        corners += 4;
    }
    println!("{found} of {n} found in the corner, {looked} of {corners} corners looked into");
    assert!(n >= 12 && found * 10 >= n * 9 && looked * 10 >= corners * 9);
}

#[test]
fn nobody_stays_behind_when_sent_from_a_tight_spot() {
    // Four of them round the player, against a wall.
    let mut late = 0;
    for s in 0..20 {
        let mut w = hall();
        for e in w.en.iter_mut() { e.live = false }
        w.cover[0] = wall(v2(-3.0, -1.0), 1.0, 0.25, HIGH);
        w.pl.p = v2(-2.0, -0.35 + 0.02 * s as f32);
        for (k, d) in [v2(-0.9, 0.1), v2(-0.8, 0.6), v2(-1.0, -0.2), v2(-0.2, 0.9)].iter().enumerate() { let p = w.pl.p + *d; w.mates[k] = Mate { live: true, kind: DRIFTER, p, way: p, post: p, ..MATE0 } }
        w.step(&Cmd { order: Some(v2(4.0, -1.0 + 0.1 * s as f32)), who: 15, ..Cmd::default() }, SUBSTEP);
        for _ in 0..(6.0 / SUBSTEP) as i32 { w.step(&Cmd::default(), SUBSTEP) }
        late += w.mates[..4].iter().filter(|m| (m.p - m.post).len() > 0.8).count();
    }
    assert!(late == 0, "{late} of 80 stayed behind");
}

#[test]
fn a_room_behind_the_locked_hall_is_refused() {
    let mut n = 0;
    for seed in 0..24u64 {
        let mut w = world(seed);
        w.start_wave(3);
        for e in w.en.iter_mut() { e.live = false }
        w.mates[0] = Mate { live: true, kind: DRIFTER, p: w.pl.p, way: w.pl.p, post: w.pl.p, ..MATE0 };
        let Some(r) = (0..w.plan.n).find(|&r| w.cut_off(w.pl.p, w.open_near(w.plan.rooms[r].mid()))) else { continue };
        n += 1;
        let c = Cmd { order: Some(w.plan.rooms[r].mid()), who: 1, ..Cmd::default() };
        w.step(&c, SUBSTEP);
        assert!(!w.mates[0].hold, "sent off into a wall");
        w.card = true;
        w.step(&c, SUBSTEP);
        assert!(w.mates[0].hold, "with the card they go");
    }
    println!("{n} of 24 bases have such a room");
    assert!(n > 0);
}

#[test]
fn soldiers_walk_their_rounds() {
    let (mut walks, mut rooms) = (0, 0);
    for seed in 0..6u64 {
        let mut w = world(seed);
        w.start_wave(4);
        w.god = true;
        assert!(w.watch.beat_n >= 2, "seed {seed}: no rounds");
        // The player is not there to be found.
        let me = w.pl.p;
        let mut been = vec![std::collections::HashSet::new(); MAX_ENEMIES];
        for _ in 0..(50.0 / SUBSTEP / 2.0) as i32 {
            for e in w.en.iter_mut() { (e.info, e.spot, e.ear_t) = (99.0, 0.0, 0.0) }
            w.pl.p = me;
            w.step(&Cmd::default(), SUBSTEP * 2.0);
            w.ev_n = 0;
            for i in 0..MAX_ENEMIES { if w.en[i].live && w.en[i].beat < BEATS as u8 { if let Some(r) = w.room_at(w.en[i].p) { been[i].insert(r); } } }
        }
        for b in been.iter().filter(|b| !b.is_empty()) { walks += 1; rooms += (b.len() >= 3) as i32 }
    }
    println!("{walks} on rounds, {rooms} saw three rooms or more in 50 s");
    assert!(walks >= 10 && rooms * 10 >= walks * 7);
}

#[test]
fn walls_muffle_a_shot() {
    let mut w = hall();
    let a = put(&mut w, DRIFTER, v2(5.0, 3.0), false);
    let b = put(&mut w, DRIFTER, v2(5.0, -3.0), false);
    w.pl.p = v2(-1.0, 3.0);
    w.en[b].p = v2(-1.0, -4.0);
    for x in [-3.0f32, -1.0, 1.0] { w.add_cover(wall(v2(x, 0.0), 1.1, 0.2, HIGH)); }
    let me = w.pl.p;
    w.noise(me, 8.0);
    assert!(w.en[a].ear_t > 0.0 && w.en[b].ear_t <= 0.0, "in the open yes, behind the wall no");
    w.noise(me, 13.0);
    assert!(w.en[b].ear_t > 0.0, "a loud one goes through");
}

#[test]
fn without_a_radio_somebody_runs_to_the_telephone() {
    let (mut n, mut called, mut saved) = (0, 0, 0);
    for seed in 0..16u64 {
        let mut w = world(seed);
        w.start_wave(3);
        w.god = true;
        let Some(q) = w.watch.phones.iter().copied().find(|q| q.live) else { continue };
        n += 1;
        for cut in [false, true] {
            w.watch.on = 0.0;
            if cut { for q in w.watch.phones.iter_mut() { q.live = false } }
            for e in w.en.iter_mut() { e.live = false }
            let from = w.walk_spot(q.at, 6.0);
            let i = put(&mut w, DRIFTER, from, false);
            let me = w.pl.p;
            for _ in 0..(25.0 / SUBSTEP) as i32 {
                // They have seen the player, who keeps out of the way.
                for (j, e) in w.en.iter_mut().enumerate() { if j != i { e.live = false } }
                (w.pl.p, w.en[i].last) = (me, me);
                if w.en[i].info > 1.0 { w.en[i].info = 1.0 }
                w.step(&Cmd::default(), SUBSTEP);
                w.ev_n = 0;
                if w.watch.on > 0.0 { break }
            }
            if cut { saved += (w.watch.on <= 0.0) as i32 } else { called += (w.watch.on > 0.0) as i32 }
        }
    }
    println!("{n} bases: {called} calls went through, {saved} did not with the lines cut");
    assert!(n >= 14 && called * 10 >= n * 9 && saved == n);
}

#[test]
fn whoever_has_seen_the_player_may_say_no() {
    let (mut yes, mut sweet) = (0, 0);
    for (tongue, count) in [(0u8, &mut yes), (3, &mut sweet)] {
        for seed in 0..60u64 {
            let mut w = hall();
            w.rng = Rng::new(seed + 7);
            w.god = true;
            w.load.n[crate::perks::TONGUE] = tongue;
            w.pl.turners = 1;
            let at = w.pl.p + v2(1.8, 0.0);
            let i = put(&mut w, DRIFTER, at, false);
            for _ in 0..(1.2 / SUBSTEP) as i32 {
                if !w.en[i].live { break }
                (w.en[i].info, w.en[i].last, w.en[i].fear, w.en[i].p, w.en[i].stun) = (0.0, w.pl.p, 0.0, w.pl.p + v2(1.8, 0.0), 0.0);
                w.step(&Cmd { knife: true, aim: v2(1.0, 0.0), ..Cmd::default() }, SUBSTEP);
                if w.watch.no_t > 0.0 { break }
            }
            *count += w.mates[0].live as i32;
        }
    }
    println!("{yes} of 60 come along, {sweet} of 60 with a silver tongue");
    assert!((15..42).contains(&yes) && sweet > yes + 10);
}

#[test]
fn the_long_beam_reaches_across_a_room() {
    let mut w = hall();
    w.pl.turners = 1;
    let at = w.pl.p + v2(0.0, -6.0);
    let i = put(&mut w, DRIFTER, at, false);
    w.en[i].face = 0.0;
    w.pl.face = v2(0.0, -1.0);
    assert!(w.turnable() == usize::MAX);
    w.load.n[crate::perks::BEAM] = 1;
    assert_eq!(w.turnable(), i);
    w.pl.face = v2(0.0, 1.0);
    assert!(w.turnable() == usize::MAX, "it has to be aimed");
}

#[test]
fn own_mines_and_wires_take_soldiers_and_nobody_else() {
    use crate::traps::*;
    let (mut hit, mut shot) = (0, 0);
    for seed in 0..40u64 {
        let mut w = hall();
        w.rng = Rng::new(seed + 1);
        let me = w.pl.p;
        w.lay_trap(FLOOR, me + v2(0.0, -1.5));
        let m = w.recon.mines.iter().copied().find(|m| m.live && m.own).expect("nothing laid");
        assert!(w.pl.mines == 1 && (m.p - me).len() < 2.0);
        // The player and the squad walk over it.
        w.mates[0] = Mate { live: true, kind: DRIFTER, p: m.p, way: m.p, post: m.p, hold: true, ..MATE0 };
        w.pl.p = m.p;
        for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
        assert!(w.recon.mines.iter().any(|m| m.live && m.own), "it went off under its owner");
        w.mates[0].live = false;
        w.pl.p = v2(9.0, -6.0);
        let i = put(&mut w, DRIFTER, m.p + v2(0.0, -5.0), false);
        let id = w.en[i].id;
        let mut y = m.p.y - 5.0;
        for _ in 0..(6.0 / SUBSTEP) as i32 {
            if let Some(i) = w.by_id(id) { let e = &mut w.en[i]; if e.stun <= 0.0 { y += 2.4 * SUBSTEP; e.face = 1.5708 } e.info = 99.0; e.p = v2(m.p.x, y) }
            w.step(&Cmd::default(), SUBSTEP);
            w.ev_n = 0;
            if !w.recon.mines.iter().any(|m| m.live && m.own) { break }
        }
        for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP) }
        if w.by_id(id).is_none() { hit += 1 } else { shot += 1 }
    }
    println!("{hit} walked into it, {shot} saw it in time");
    assert!(hit >= 18 && shot >= 6);
    // A wire goes across, between two walls, and only there.
    let mut w = hall();
    let me = w.pl.p;
    assert!(w.trap_spot(WIRE, me + v2(1.0, 0.0)).is_none());
    for y in [-1.6f32, 1.6] { w.add_cover(wall(me + v2(1.2, y), 1.0, 0.3, HIGH)); }
    let (a, b) = w.trap_spot(WIRE, me + v2(1.0, 0.0)).expect("walls on both sides");
    assert!((a - b).len() > 2.0 && (a.x - b.x).abs() < 0.01);
    w.lay_trap(WIRE, me + v2(1.0, 0.0));
    let i = put(&mut w, DRIFTER, a.lerp(b, 0.5) + v2(0.6, 0.0), false);
    let id = w.en[i].id;
    for _ in 0..200 { if let Some(i) = w.by_id(id) { w.en[i].p.x -= 1.5 * SUBSTEP; w.en[i].face = 1.5 } w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.by_id(id).is_none(), "it walked through the wire");
}

#[test]
fn every_tangle_can_be_undone() {
    use crate::wires::*;
    for seed in 0..60u64 {
        let mut w = world(seed);
        w.tangle_wires();
        assert!(w.term.wires.tangled() >= 2 && !w.term.wires.done);
        // The fewest swaps, by trying them all.
        let mut open = vec![w.term.wires.at];
        let mut seen: std::collections::HashSet<_> = open.iter().copied().collect();
        let (mut best, mut depth) = (None, 0);
        while best.is_none() && depth < 5 {
            depth += 1;
            let mut next = vec![];
            for at in open { for a in 0..PINS { for b in a + 1..PINS {
                let mut t = Tangle { at, done: false, ..TANGLE0 };
                t.swap(a, b);
                if t.tangled() == 0 { best = Some(depth) }
                if seen.insert(t.at) { next.push(t.at) }
            } } }
            open = next;
        }
        assert!(best.is_some_and(|b| b <= 3), "seed {seed}: {best:?}");
    }
    let mut w = world(1);
    w.term.wires = Tangle { at: [1, 0, 2, 3, 4, 5], done: false, ..TANGLE0 };
    w.pick_pin(0);
    w.pick_pin(1);
    assert!(w.term.wires.done);
}


// ---- windows, and a squad with ideas of its own --------------------------------

use crate::drive::*;

#[test]
fn bases_have_windows_and_none_looks_into_the_hall() {
    let mut n = 0;
    for seed in 0..40u64 {
        let mut w = world(seed);
        w.start_wave([1, 3, 6, 9][seed as usize % 4]);
        let hall = w.plan.rooms[1];
        for c in w.cover.iter().filter(|c| c.live && c.surf == Surf::Window) {
            n += 1;
            assert!(c.glass() && c.h < CHEST);
            for d in [v2(1.0, 0.0), v2(-1.0, 0.0), v2(0.0, 1.0), v2(0.0, -1.0)] { let q = c.p + d; assert!(!(q.x > hall.x0 as f32 - 0.5 && q.x < hall.x1 as f32 + 0.5 && q.y > hall.y0 as f32 - 0.5 && q.y < hall.y1 as f32 + 0.5), "seed {seed}: into the hall") }
        }
    }
    println!("windows per base {}", n as f32 / 40.0);
    assert!(n >= 40);
}

#[test]
fn glass_lets_looks_through_and_breaks_under_fire() {
    let mut w = empty();
    for c in w.cover.iter_mut() { c.live = false }
    w.add_cover(Cover { live: true, p: v2(3.0, 0.0), hx: 0.18, hy: 1.0, h: LOW, surf: Surf::Window, hp: 1, ..C0 });
    w.pl.p = V2::ZERO;
    assert!(w.los(V2::ZERO, v2(6.0, 0.0), CHEST, 0.0));
    for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP) }
    assert!(w.cover.iter().any(|c| c.glass()), "broke by itself");
    w.spawn(DUMMY, false, Some(v2(6.0, 0.0)));
    let i = w.by_id(w.next_id.wrapping_sub(1)).unwrap();
    w.en[i].spawn = 0.0;
    let hp = w.en[i].hp;
    for _ in 0..90 { w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP) }
    assert!(!w.cover.iter().any(|c| c.glass()), "still whole");
    assert!(!w.en[i].live || w.en[i].hp < hp, "the round stopped at the glass");
}

/// The test ground with one of the squad, the player at `at`, nobody after them.
fn helper(kind: u8, at: V2) -> Box<World> {
    let mut w = ground(3);
    for m in w.mates.iter_mut() { m.live = false }
    for e in w.en.iter_mut() { e.live = false }
    w.pl.p = at;
    w.mates[0] = Mate { live: true, kind, p: at + v2(0.0, 1.5), way: at, post: at, ..MATE0 };
    w
}

#[test]
fn somebody_looks_through_a_window_without_being_told() {
    let mut w = helper(DRIFTER, v2(9.0, 1.0));
    let mut went = false;
    let mut said = false;
    calmly(&mut w, 14.0, |w| { went |= w.mates[0].job == J_PEEK; said |= w.says.iter().any(|q| q.2 > 0.0 && q.1 >= SAY_NOBODY && q.1 < SAY_NOBODY + 4); said });
    assert!(went, "stood about");
    assert!(said, "never said what was in there");
    assert!(w.mates[0].p.y > -2.0, "went inside");
    assert!(w.known[World::cell(v2(8.0, -5.0))], "saw nothing");
    // Told not to, nobody goes.
    let mut w = helper(DRIFTER, v2(9.0, 1.0));
    w.step(&Cmd { order: Some(w.pl.p), who: 0, job: J_OWN, ..Cmd::default() }, SUBSTEP);
    assert!(w.drive.off && !calmly(&mut w, 8.0, |w| w.mates[0].job != J_GO));
}

#[test]
fn the_engineer_cuts_lines_and_digs_in_and_an_order_comes_first() {
    let mut w = helper(ENGINEER, v2(17.0, -5.0));
    // Quiet: only the telephone, if there is one near.
    let q = w.watch.phones.iter().position(|q| q.live).expect("a telephone");
    let at = w.watch.phones[q].at;
    w.pl.p = w.open_near(at + w.watch.phones[q].d * 2.0);
    w.mates[0].p = w.pl.p;
    assert!(calmly(&mut w, 15.0, |w| !w.watch.phones[q].live), "left the line alone");
    // Looked for, and the player stays in a room: a gun and a barricade.
    let (mut guns, mut walls) = (0, 0);
    for seed in 0..12 {
        let (mut w, _) = squad(seed, [ENGINEER, DRIFTER, DRIFTER, DRIFTER]);
        w.drive.off = false;
        for q in w.watch.phones.iter_mut() { q.live = false }
        let boxes = |w: &World| w.cover.iter().filter(|c| c.live && c.surf == Surf::Crate).count();
        let before = boxes(&w);
        alone(&mut w, &Cmd::default(), 15.0);
        assert!(boxes(&w) == before && w.mates[0].guns == 1, "seed {seed}: dug in for nothing");
        for _ in 0..40 { w.watch.on = 9.0; alone(&mut w, &Cmd::default(), 1.0) }
        guns += (w.mates[0].guns == 0) as usize;
        walls += (boxes(&w) > before) as usize;
        assert!(w.mates[0].planks >= 1, "seed {seed}: nothing left for the player");
    }
    println!("dug in: guns {guns}, barricades {walls} of 12");
    assert!(guns >= 7 && walls >= 8);
    let mut w = helper(ENGINEER, v2(17.0, -5.0));
    // An order in the middle of it.
    w.mates[0].own = true;
    w.mates[0].job = J_WALL;
    w.step(&Cmd { order: Some(w.pl.p), who: 1, job: J_FOLLOW, ..Cmd::default() }, SUBSTEP);
    assert!(w.mates[0].job == J_GO && !w.mates[0].own);
}

#[test]
fn the_medic_goes_round_by_themselves() {
    let mut w = helper(MEDIC, v2(-12.0, 21.0));
    let p = w.pl.p + v2(6.0, 0.0);
    w.mates[1] = Mate { live: true, kind: DRIFTER, p, way: p, post: p, hold: true, hp: 1, ..MATE0 };
    assert!(calmly(&mut w, 30.0, |w| w.mates[1].hp == MATE_HP), "hp {}", w.mates[1].hp);
}

/// The same seeds played the same way: a number for each that changes when
/// anything in the simulation does. Compare before and after a rebuild that
/// should change nothing: `--ignored --nocapture fingerprint`.
#[test]
#[ignore]
fn fingerprint() {
    let sum = |w: &World, h: &mut u64| {
        let mut eat = |x: u32| *h = (*h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        for v in [w.pl.p.x, w.pl.p.y, w.pl.v.x, w.pl.focus] { eat(v.to_bits()) }
        for e in w.en.iter().filter(|e| e.live) { for v in [e.p.x, e.p.y, e.hp, e.face, e.info, e.fear] { eat(v.to_bits()) } eat(e.state as u32 | (e.id as u32) << 8) }
        for m in w.mates.iter().filter(|m| m.live) { eat(m.p.x.to_bits()); eat(m.p.y.to_bits()); eat(m.hp as u32) }
        for o in w.orbs.iter().filter(|o| o.live) { eat(o.p.x.to_bits()) }
        eat(w.score);
    };
    for wave in [1, 3, 5, 6, 9, 14, 15, 22, 0] {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for seed in 0..4 {
            let mut w = Box::new(World::new());
            w.reset(seed);
            w.god = true;
            if wave == 0 { w.start_site(crate::team::FIRST_TEAM); let p = w.pl.p; w.word(p); w.pl.p = w.open_near(v2(0.0, -40.0)) } else {
                w.start_wave(wave);
                for k in 0..2 { let p = w.open_near(w.pl.p + v2(1.0, k as f32)); w.mates[k] = Mate { live: true, kind: [DRIFTER, ENGINEER][k], p, way: p, post: p, ..MATE0 } }
            }
            for s in 0..60 * 40 { let c = w.autopilot(0.8); w.step(&c, 1.0 / 60.0); if s % 10 == 0 { sum(&w, &mut h) } }
        }
        println!("mark {wave} {h:016x}");
    }
}
#[test]
fn the_record_has_room_for_what_is_built() { assert!(crate::MORE + 10 + 2 * KEPT <= crate::FORGE, "{} {}", crate::MORE + 10 + 2 * KEPT, crate::FORGE) }

/// The loudest twentieth of a second of a sound in decibels, on good speakers
/// and on those of a phone, which have nothing below 400 Hz or so.
fn loudness(e: &Ev) -> (f32, f32) {
    let mut s = crate::audio::Synth::new();
    let mut out = vec![0i16; 2 * crate::audio::MAX_FRAMES];
    s.render(&mut out, 1.0, 0.0);
    s.event(e, 0.0, 1.0);
    let mut best = [0.0f32; 2];
    let (mut a, mut b) = ([[0.0f32; 2]; 2], [0.0f32; 2]);
    let k = [60.0f32, 420.0].map(|f| (-6.28319 * f / crate::audio::RATE as f32).exp());
    for _ in 0..30 {
        let n = s.render(&mut out, 0.05, 0.0);
        let mut sum = [0.0f32; 2];
        for i in 0..n {
            let x = out[i * 2] as f32 / 32_768.0;
            for d in 0..2 {
                // Two one-pole high-passes in a row.
                let y = k[d] * (a[d][0] + x - b[d]);
                let z = k[d] * (a[d][1] + y - a[d][0]);
                (a[d], b[d]) = ([y, z], x);
                sum[d] += z * z;
            }
        }
        for d in 0..2 { best[d] = best[d].max((sum[d] / n.max(1) as f32).sqrt()) }
    }
    (20.0 * best[0].max(1e-5).log10(), 20.0 * best[1].max(1e-5).log10())
}
const SOUNDS: [(&str, u8, f32, f32); 62] = [
    ("taunt", crate::chief::EV_TAUNT, 1.0, 0.0), ("voice", crate::chief::EV_TAUNT, 2.0, 0.0),
    ("own pistol", EV_GUN, PISTOL as f32, 0.0), ("own magnum", EV_GUN, MAGNUM as f32, 0.0), ("own machine gun", EV_GUN, RIFLE as f32, 0.0), ("own heavy gun", EV_GUN, HEAVY_GUN as f32, 0.0), ("own minigun", EV_GUN, MINIGUN as f32, 0.0), ("own sniper", EV_GUN, SNIPER as f32, 0.0), ("own shotgun", EV_SHOTGUN, 0.0, 0.0), ("own laser", EV_LASER, 1.0, 0.0),
    ("their shot", EV_SPIT, 0.0, 0.0), ("their laser", EV_LASER, 0.0, 0.0), ("laser warms up", EV_CHARGEUP, 0.0, 0.0), ("they see you", EV_SPOT, 0.0, 0.0), ("shout", EV_SHOUT, 0.0, 0.0), ("commando shout", EV_SHOUT, GUARD as f32, 0.0), ("radio", EV_RADIO, 0.0, 0.0), ("order", EV_ORDER, 0.0, 0.0), ("plan", EV_ORDER, 0.0, 2.0), ("growl", EV_GROWL, 0.0, 0.0),
    ("ram coming", EV_CHARGE, 0.0, 0.0), ("grenade thrown at you", EV_LOB, 1.0, 0.0), ("own grenade", EV_LOB, 0.0, 0.0), ("fuse", EV_FUSE, 0.0, 0.0), ("rocket", EV_LOB, 0.0, 2.0), ("blast", EV_BLAST, 2.5, 0.0), ("flash", EV_BLAST, 2.5, crate::tactics::BLAST_FLASH), ("smoke", EV_BLAST, 2.5, crate::tactics::BLAST_CLOUD),
    ("hit", EV_HIT, 15.0, 0.0), ("kill", EV_KILL, 0.0, 0.0), ("hurt", EV_HURT, 0.0, 0.0), ("death", EV_DEATH, 0.0, 0.0), ("graze", EV_GRAZE, 0.0, 0.0), ("round overhead", EV_DUCK, 0.0, 0.0), ("ricochet", EV_RICO, 1.0, 0.0), ("clang", EV_CLANG, 0.0, 0.0), ("knife", EV_KNIFE, 0.0, 0.0), ("quiet kill", EV_KNIFE, 1.0, 0.0),
    ("own step", EV_TREAD, 1.0, 0.0), ("step near", EV_STEP, 1.0, 0.0), ("step far", EV_STEP, 0.3, 0.0), ("sense behind", EV_SENSE, 0.0, 0.0), ("ping near", EV_PING, 1.0, 0.0), ("ping far", EV_PING, 0.0, 0.0), ("focus", EV_FOCUS, 0.0, 0.0), ("lock", EV_LOCK, 0.0, 0.0), ("disc away", EV_SEEK, 0.0, 0.0), ("disc hits", EV_SEEK, 1.0, 0.0),
    ("door slides", EV_DOOR, 0.0, 0.0), ("door broken", EV_DOOR, 2.0, 0.0), ("crate", EV_BREAK, 0.0, 0.0), ("lamp", EV_BREAK, 2.0, 0.0), ("pick up", EV_PICK, 1.0, 0.0), ("empty", EV_EMPTY, 0.0, 0.0), ("jump", EV_JUMP, 0.0, 0.0), ("dash", EV_DASH, 0.0, 0.0), ("siren", EV_DOOR, crate::watch::WT_ALERT, 0.0), ("portal opens", EV_PORTAL, 1.0, 0.0),
    ("swarm", EV_SWARM, 1.0, 0.0), ("gnawing", EV_SWARM, 1.0, 2.0), ("at the machine", EV_SWARM, 1.0, 1.0), ("hound", EV_BEAST, HOUND as f32, 0.0),
];
/// What warns the player has to be heard on a phone beside their own gun, and
/// nothing that happens all the time may drown the rest.
#[test]
fn warnings_are_heard_on_a_phone() {
    let of = |name: &str| { let s = SOUNDS.iter().find(|s| s.0 == name).unwrap(); loudness(&Ev { k: s.1, a: s.2, b: s.3, ..Ev::default() }) };
    for name in ["their shot", "laser warms up", "they see you", "shout", "radio", "ram coming", "grenade thrown at you", "commando shout", "round overhead", "siren", "step near", "taunt"] { let y = of(name).1; assert!(y > -31.5, "{name}: {y:.1} dB on a phone") }
    for name in ["own pistol", "own machine gun", "own heavy gun", "own minigun", "own laser", "hit", "kill", "own step"] { let x = of(name).0; assert!(x < -19.0, "{name}: {x:.1} dB") }
}
#[test]
#[ignore]
fn sound_report() {
    for (name, k, a, b) in SOUNDS { let (x, y) = loudness(&Ev { k, a, b, ..Ev::default() }); println!("only {name:24} {x:6.1} dB {y:6.1} on a phone"); }
}

#[test]
fn the_dog_comes_along_in_a_run() {
    let mut w = world(3);
    w.start_wave(2);
    assert!(w.dog == 0 && w.en.iter().all(|e| !e.live || e.foe), "nobody built one");
    w.dog_lv = 2;
    for wave in [2, 3, 5] {
        w.start_wave(wave);
        let i = w.by_id(w.dog).expect("a dog");
        assert!(!w.en[i].foe && (w.en[i].p - w.pl.p).len() < 3.0, "base {wave}");
        assert_eq!(w.en.iter().filter(|e| e.live && !e.foe).count(), 1);
    }
    w.god = true;
    w.start_wave(4);
    // It follows without giving anybody away.
    let from = w.pl.p;
    for _ in 0..60 * 6 { let c = w.autopilot(0.0); w.step(&Cmd { mv: c.mv, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    let i = w.by_id(w.dog).expect("still there");
    assert!((w.pl.p - from).len() > 2.0 && (w.en[i].p - w.pl.p).len() < 9.0, "{} m off", (w.en[i].p - w.pl.p).len());
}
#[test]
fn every_chief_fights_in_a_way_of_their_own() {
    use crate::chief::*;
    for who in 0..3u8 {
        let mut w = hall();
        let i = put(&mut w, GUARD, v2(4.5, 0.0), true);
        let j = put(&mut w, DRIFTER, v2(9.0, 5.0), false);
        (w.en[i].rank, w.en[i].hp, w.en[i].max_hp, w.en[i].nerve) = (CHIEF + who, 160.0, 160.0, 99.0);
        w.en[j].fear = 0.4;
        (w.lamps[0].live, w.lamps[0].p, w.lamps[0].n) = (true, v2(5.0, 3.0), v2(0.0, -1.0));
        w.lamps[0].broken = false;
        (w.chief, w.pl.p) = (CHIEF0, v2(-2.0, 0.0));
        w.chief.id = w.en[i].id;
        let (mut most, mut called) = (0, false);
        for _ in 0..60 * 9 {
            w.pl.inv = 9.0;
            // Kept where they see each other: it is not about finding the way.
            w.en[i].p = v2(4.5, 0.0);
            w.step(&Cmd::default(), 1.0 / 60.0);
            most = most.max(w.bombs.iter().filter(|b| b.live).count());
            called |= w.en[j].info < 90.0 && w.en[j].fear < 0.1;
            w.ev_n = 0;
        }
        match who { 0 => assert!(called, "nobody was called"), 1 => assert!(most >= 3, "{most} grenades"), _ => assert!(w.lamps[0].broken, "the light still burns") }
    }
}
#[test]
fn a_chief_talks_stands_much_and_leaves_a_shield() {
    use crate::chief::*;
    for (wave, robots) in [(3, 0), (4, 1), (8, 1), (13, 1)] {
        let mut w = world(wave as u64 * 3 + 1);
        w.start_wave(wave);
        let named = w.en.iter().filter(|e| e.live && e.rank >= CHIEF).count();
        assert_eq!(named, (wave % 5 == 3) as usize, "wave {wave}");
        if robots > 0 { let mut n = 0; for s in 0..6 { let mut w = world(s); w.start_wave(wave); n += w.en.iter().filter(|e| e.live && e.rank == ROBOT).count() } assert!(n >= 3, "{n} robots in six bases of wave {wave}") }
    }
    let mut w = hall();
    w.god = false;
    w.deadly = true;
    (w.pl.hp, w.pl.max_hp) = (2, 2);
    let i = put(&mut w, GUARD, v2(3.0, 0.0), true);
    (w.en[i].rank, w.en[i].hp, w.en[i].max_hp, w.en[i].nerve, w.en[i].elite) = (CHIEF, 160.0, 160.0, 99.0, true);
    (w.chief, w.chief.id) = (CHIEF0, w.en[i].id);
    w.chief.id = w.en[i].id;
    w.pl.p = v2(-1.5, 0.0);
    w.pl.inv = 99.0;
    let mut said = 0;
    for _ in 0..60 * 5 { w.pl.inv = 9.0; w.step(&Cmd::default(), 1.0 / 60.0); said += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_TAUNT).count(); w.ev_n = 0 }
    assert!(said >= 1 && w.chief.met, "not a word");
    assert_eq!(w.turnable(), usize::MAX, "nobody talks a chief round");
    // Five good hits, never one.
    for k in 0..5 { assert!(w.en[i].live, "fell after {k}"); w.hurt(i, 999.0, S_GUN, v2(1.0, 0.0), 0) }
    assert!(!w.en[i].live);
    let q = w.picks.iter().find(|q| q.live && q.kind == crate::kit::PK_SHIELD).expect("nothing left behind").p;
    for e in w.en.iter_mut() { e.live = false }
    for b in w.blasts.iter_mut() { b.live = false }
    w.pl.p = q;
    run_still(&mut w, 0.3);
    assert!(w.load.has(crate::perks::SHIELD) && w.shield_t <= 0.0, "not picked up");
    // It takes one hit, and only one until it is charged again.
    w.pl.inv = 0.0;
    w.hurt_player(1, v2(1.0, 0.0));
    assert!(w.pl.hp == 2 && w.shield_t > 20.0);
    w.pl.inv = 0.0;
    w.hurt_player(1, v2(1.0, 0.0));
    assert_eq!(w.pl.hp, 1);
    w.pl.inv = 0.0;
    run_still(&mut w, 26.0);
    w.pl.inv = 0.0;
    w.hurt_player(1, v2(1.0, 0.0));
    assert!(w.pl.alive, "not charged after 26 s");
}
fn run_still(w: &mut World, s: f32) { for _ in 0..(s * 60.0) as usize { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0 } }
#[test]
fn the_voice_shakes_them_once_in_a_while() {
    let mut w = hall();
    w.load.n[crate::perks::RESONANCE] = 1;
    w.pl.turners = 0;
    let a = put(&mut w, DRIFTER, v2(-5.0, 2.0), false);
    let b = put(&mut w, GUARD, v2(-5.0, -2.5), false);
    (w.en[a].fear, w.en[a].nerve) = (0.3, 0.45);
    w.pl.p = v2(-8.5, 0.0);
    for _ in 0..70 { w.pl.inv = 9.0; w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    assert_eq!(w.en[a].state, T_GIVE, "the shaken one still fights");
    assert!(w.en[b].stun > 0.5 && w.en[b].state != T_GIVE);
    assert!(w.chief.rest > 10.0);
}

/// How often the chiefs are met, do what only they do, and fall, against a
/// player with 330 ms reactions: about 20 s.
#[test]
#[ignore]
fn chief_report() {
    for wave in [3u32, 7, 8, 9, 13] {
        let (n, mut met, mut acts, mut fell, mut died, mut clear) = (40, 0, 0, 0, 0, 0);
        for s in 0..n {
            let mut w = world(s * 17 + 3);
            let mut pick = Rng::new(s + 40);
            for _ in 1..wave { let o = w.load.offer(&mut w.rng); let k = o[pick.below(3)]; if k != 255 { w.take_perk(k as usize) } }
            w.deadly = true;
            (w.pl.hp, w.pl.max_hp) = (2, 2);
            w.start_wave(wave);
            let id = w.chief.id;
            let mut past = [Cmd::default(); 21];
            let (mut last, mut seen) = (0.0, false);
            for _ in 0..60 * 200 {
                past.copy_within(0..20, 1);
                past[0] = w.autopilot(1.0);
                let mut c = past[20];
                if !past[0].gun && !c.gun { c.mv = past[0].mv }
                w.step(&c, 1.0 / 60.0);
                w.ev_n = 0;
                if w.chief.act_t > last + 5.0 { if seen { acts += 1 } seen = true }
                last = w.chief.act_t;
                if !w.pl.alive || w.cleared { break }
            }
            met += w.chief.met as u32;
            fell += (w.by_id(id).is_none()) as u32;
            died += !w.pl.alive as u32;
            clear += w.cleared as u32;
        }
        println!("base {wave}: of {n} met {met}, did their own thing {acts} times, fell {fell}; player died {died}, got through {clear}");
    }
}

/// Behind a half wall they are hard to hit, not impossible.
#[test]
fn somebody_behind_a_half_wall_can_be_hit() {
    for arm in [RIFLE, LASER_GUN] {
        let (mut hits, n) = (0, 300);
        let mut w = Box::new(World::new());
        w.reset(5);
        w.start_wave(1);
        w.god = true;
        for c in w.cover.iter_mut() { c.live = false }
        for e in w.en.iter_mut() { e.live = false }
        w.cover[0] = Cover { live: true, p: v2(4.4, 0.0), hx: 0.2, hy: 2.0, h: LOW, surf: Surf::Block, ..C0 };
        w.rebuild_grid();
        for _ in 0..n {
            for e in w.en.iter_mut() { e.live = false }
            w.pl.p = v2(-1.0, 0.0);
            assert!(w.spawn(DRIFTER, false, Some(v2(5.1, 0.0))));
            let i = w.en.iter().position(|e| e.live).unwrap();
            (w.en[i].p, w.en[i].spawn, w.en[i].state, w.en[i].hp) = (v2(5.1, 0.0), 0.0, T_HIDE, 500.0);
            assert!(w.low(&w.en[i], w.pl.p));
            if arm == RIFLE { w.shots[0] = Shot { live: true, p: v2(-0.7, 0.0), v: v2(SHOT_SPEED, 0.0), z: CHEST, life: 0.5, dmg: 10.0, from: w.pl.p, ..S0 }; for _ in 0..30 { let e = w.en[i]; w.step_shots(1.0 / 240.0); w.en[i].state = e.state } }
            else { let p = w.pl.p; w.ray(p, v2(1.0, 0.0), 10.0, CHEST, 0.0) }
            if w.en[i].hp < 500.0 { hits += 1 }
            w.ev_n = 0;
        }
        let k = hits as f32 / n as f32;
        assert!((0.18..0.5).contains(&k), "weapon {arm}: {k} of all rounds hit");
    }
}

// ---- version 9: shock waves, the launcher, squads that think ---------------

/// A room of open floor with the portal alive, as in a base.
fn floor() -> Box<World> { let mut w = empty(); (w.lab, w.god) = (false, false); for e in w.en.iter_mut() { e.live = false } w.portal.live = true; w.portal.p = v2(11.0, 6.5); w.deadly = true; w.wave = 5; w.pl.hp = 2; w.pl.max_hp = 2; w }

#[test]
fn a_rocket_kills_up_close_and_throws_from_further_off() {
    for (l, dies) in [(0.9f32, true), (3.4, false), (5.0, false)] {
        let mut w = floor();
        w.pl.p = v2(-4.0, 0.0);
        w.ev_n = 0;
        w.blasts[0] = Blast { live: true, t: 0.0, p: v2(-4.0 - l, 0.0), z: 0.4, r: 3.0, dmg: 95.0, owner: OWN_PLAYER, big: true, shock: 1 };
        for _ in 0..60 { w.step(&Cmd::default(), 1.0 / 60.0) }
        assert_eq!(!w.pl.alive, dies, "at {l} m");
        if !dies { assert!(w.pl.p.x + 4.0 > if l < 4.0 { 1.2 } else { 0.3 }, "at {l} m thrown {} m", w.pl.p.x + 4.0) }
    }
}
#[test]
fn a_rocket_next_to_somebody_leaves_little() {
    let mut w = floor();
    w.spawn(DRIFTER, false, Some(v2(4.0, 0.0)));
    w.spawn(DRIFTER, false, Some(v2(9.0, 0.0)));
    for e in w.en.iter_mut() { e.spawn = 0.0 }
    let far = w.en.iter().position(|e| e.live && e.p.x > 8.0).unwrap();
    w.pl.p = v2(-8.0, 0.0);
    w.ev_n = 0;
    w.blasts[0] = Blast { live: true, t: 0.0, p: v2(4.4, 0.0), z: 0.4, r: 3.0, dmg: 95.0, owner: OWN_PLAYER, big: true, shock: 1 };
    w.step(&Cmd::default(), SUBSTEP);
    assert!(w.ev[..w.ev_n].iter().any(|e| e.k == EV_GIB));
    assert!(w.en[far].live && w.en[far].v.x > 2.0 && w.en[far].stun > 0.2, "not thrown: {:?}", w.en[far].v);
}
#[test]
fn the_launcher_has_four_shells() {
    let mut w = floor();
    w.pl.own |= 1 << LAUNCHER;
    (w.pl.weapon, w.pl.mag, w.pl.p) = (LAUNCHER, 6, v2(-9.0, 0.0));
    for round in 0..4u8 {
        w.pl.round = round;
        (w.pl.gun_cd, w.ev_n) = (0.0, 0);
        let mut seen = (0, false, false, false);
        w.step(&Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() }, SUBSTEP);
        for _ in 0..360 {
            w.step(&Cmd::default(), SUBSTEP);
            for e in &w.ev[..w.ev_n] { match e.k { EV_BOUNCE => seen.0 += 1, EV_BLAST if e.b == crate::tactics::BLAST_CLOUD => seen.1 = true, EV_BLAST if e.b == crate::tactics::BLAST_FLASH => seen.2 = true, EV_BLAST => seen.3 = true, _ => {} } }
            w.ev_n = 0;
        }
        assert_eq!((seen.0 > 1, seen.1, seen.2, seen.3), (round == 1, round == 2, round == 3, round < 2), "round {round}");
    }
    // Picked again it takes the next shell, after the last the first.
    let mut got = [0u8; 5];
    w.pl.round = 0;
    for g in &mut got { w.step(&Cmd { pick: LAUNCHER as u8 + 1, ..Cmd::default() }, SUBSTEP); *g = w.pl.round }
    assert_eq!((got, w.pl.weapon), ([1, 2, 3, 0, 1], LAUNCHER));
}
#[test]
fn somebody_who_cannot_walk_is_dragged_to_cover() {
    let mut w = floor();
    w.pl.p = v2(-11.0, -6.5);
    for p in [v2(0.0, 0.0), v2(2.0, 1.0)] { w.spawn(DRIFTER, false, Some(p)); }
    for e in w.en.iter_mut() { (e.spawn, e.info) = (0.0, 60.0) }
    let i = w.en.iter().position(|e| e.live && e.p.x < 1.0).unwrap();
    { let e = &mut w.en[i]; (e.wound, e.down, e.state, e.hp, e.goal, e.n) = (true, true, T_HURT, 5.0, v2(6.0, 0.0), 0) }
    let mut held = false;
    let mut t = 0.0;
    while t < 12.0 && w.en[i].down { w.step(&Cmd::default(), SUBSTEP); w.ev_n = 0; held |= w.en[i].held > 0.0; t += SUBSTEP }
    assert!(held && !w.en[i].down && (w.en[i].p - v2(6.0, 0.0)).len() < 1.7, "after {t} s at {:?}, held {held}", w.en[i].p);
}
#[test]
fn shields_send_bullets_back() {
    let near = |l: f32| -> (usize, usize) {
        let (mut back, mut hits) = (0, 0);
        for seed in 0..40u64 {
            let mut w = floor();
            w.rng = Rng::new(seed + 3);
            w.pl.p = v2(0.0, 0.0);
            w.spawn(WARDEN, false, Some(v2(l, 0.0)));
            let e = w.en.iter_mut().find(|e| e.live).unwrap();
            (e.spawn, e.face, e.nade, e.cd) = (0.0, 3.14159, 99.0, 99.0);
            w.shots[0] = Shot { live: true, p: v2(0.4, 0.0), v: v2(SHOT_SPEED, 0.0), z: 0.6, life: 0.4, dmg: 18.0, from: V2::ZERO, ..S0 };
            for _ in 0..40 { w.step(&Cmd::default(), SUBSTEP); back += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_RICO && e.a == 1.0).count(); w.ev_n = 0 }
            hits += (w.pl.hp < 2 || w.pl.graze > 0.0) as usize;
        }
        (back, hits)
    };
    let (a, b) = (near(2.4), near(8.0));
    assert!(a.0 >= 8 && a.1 >= 5, "close by {a:?}");
    assert!(b.0 >= 8 && b.1 * 2 < a.1, "from afar {b:?} against {a:?}");
}
/// What squads do in normal bases: counted, not judged.
#[test]
#[ignore]
fn wits_report() {
    let mut n = [0u32; 7];
    for seed in 0..12u64 {
        let mut w = world(seed * 31 + 9);
        w.god = true;
        w.start_wave(4 + (seed % 6) as u32);
        let mut on = [false; 2];
        let mut said = [0.0f32; 6];
        for _ in 0..60 * 90 {
            let c = w.autopilot(1.0);
            w.step(&c, 1.0 / 60.0);
            w.ev_n = 0;
            for (k, s) in [crate::wits::T_DRAG, crate::wits::T_STACK].into_iter().enumerate() { let now = w.en.iter().any(|e| e.live && e.state == s); n[k] += (now && !on[k]) as u32; on[k] = now }
            for (k, s) in [crate::wits::SAY_BACK, crate::wits::SAY_LEADER, crate::wits::SAY_SCREEN, crate::wits::SAY_PINNED].into_iter().enumerate() {
                let q = w.says.iter().filter(|q| q.1 == s && q.2 > 0.0).map(|q| q.2).fold(0.0, f32::max);
                n[2 + k] += (q > said[k]) as u32;
                said[k] = q;
            }
            if w.cleared { break }
        }
    }
    println!("in 12 bases: dragged {}, behind a shield {}, fell back {}, leader down {}, smoke screens {}, pinned {}", n[0], n[1], n[2], n[3], n[4], n[5]);
}

// ---- fire and the laser gun ----------------------------------------------
fn plank(w: &mut World, x: f32, y: f32, surf: Surf) -> usize {
    let k = w.cover.iter().position(|c| !c.live).unwrap();
    w.cover[k] = Cover { live: true, p: v2(x, y), hx: 0.2, hy: 0.6, h: HIGH, surf, hp: 9999, ..C0 };
    w.top = w.top.max(k + 1);
    w.grid_t = 0.0;
    w.step(&Cmd::default(), SUBSTEP);
    k
}
#[test]
fn a_laser_scorches_and_wood_smolders_smokes_and_burns() {
    // How often one beam starts something, on wood and on concrete.
    let mut w = floor();
    let k = plank(&mut w, 0.0, 0.0, Surf::Wood);
    w.scorch(v2(-0.25, 0.0), v2(1.0, 0.0), 0.6, 1.0);
    let m = w.blaze.marks[0];
    assert!((w.mark_at(&m).unwrap() - v2(-0.2, 0.0)).len() < 0.01 && m.n == v2(-1.0, 0.0));
    let mut count = |surf: Surf| {
        w.cover[k].surf = surf;
        (0..1000).filter(|_| { w.blaze = crate::blaze::BLAZE0; w.scorch(v2(-0.25, 0.0), v2(1.0, 0.0), 0.6, 1.0); w.blaze.embers.iter().any(|e| e.t > 0.0) }).count()
    };
    let (wood, stone) = (count(Surf::Wood), count(Surf::Wall));
    assert!((100..200).contains(&wood) && stone < wood / 2 && count(Surf::Steel) == 0, "wood {wood}, concrete {stone}");
    // Much shooting at one place makes smoke that hides, and in time a fire.
    let (mut hid, mut lit) = (0, 0);
    for seed in 0..12 {
        let mut w = floor();
        w.rng = Rng::new(seed + 1);
        plank(&mut w, 0.0, 0.0, Surf::Wood);
        for i in 0..60 * 15 { if i % 12 == 0 && i < 480 { w.scorch(v2(-0.25, 0.0), v2(1.0, 0.0), 0.6, 1.0) } w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; if i == 520 { hid += !w.sight(v2(-1.1, -4.0), v2(-1.1, 4.0), CHEST, 0.0) as i32 } if w.fires.iter().any(|f| f.t > 0.0) { lit += 1; break } }
    }
    assert!(hid + lit >= 9 && (2..12).contains(&lit), "hidden {hid}, burning {lit}");
    // Taken away, nothing is left hanging in the air.
    let mut w = floor();
    let k = plank(&mut w, 0.0, 0.0, Surf::Wood);
    w.scorch(v2(-0.25, 0.0), v2(1.0, 0.0), 0.6, 1.0);
    w.cover[k].live = false;
    assert!(w.mark_at(&w.blaze.marks[0]).is_none());
}
#[test]
fn a_fire_spreads_along_wood_and_dies_out() {
    let mut most = 0;
    let mut spread = 0;
    for seed in 0..16 {
        let mut w = floor();
        w.pl.p = v2(-11.0, -6.0);
        w.rng = Rng::new(seed * 7 + 1);
        for i in 0..6 { plank(&mut w, 0.0, i as f32 * 1.2 - 3.0, Surf::Shelf); }
        w.ignite(v2(-0.8, 0.0), 11.0);
        let mut top = 0;
        for _ in 0..60 * 90 { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; top = top.max(w.fires.iter().filter(|f| f.t > 0.0).count()) }
        most = most.max(top);
        spread += (top > 1) as i32;
        assert_eq!(w.fires.iter().filter(|f| f.t > 0.0).count(), 0, "still burning after a minute and a half, seed {seed}");
    }
    assert!(spread >= 6 && most <= 12, "spread {spread} of 16, most at once {most}");
}
fn lasered(lv: [u8; 4], core: u8) -> Box<World> {
    let mut w = floor();
    w.pl.own |= 1 << LASER_GUN;
    w.mods[LASER_GUN] = crate::forge::Mod { lv, core };
    (w.pl.weapon, w.pl.mag, w.pl.p) = (LASER_GUN, 200, v2(-9.0, 0.0));
    (w.pl.hp, w.pl.max_hp) = (6, 6);
    w
}
#[test]
fn the_laser_gun_fires_threes_beeps_and_blows_up() {
    let mut w = lasered([0; 4], 0);
    let hold = Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() };
    // A short pull still gives three.
    w.step(&hold, SUBSTEP);
    for _ in 0..60 { w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.pl.mag, 197);
    // Held for a second: three bursts at most, with a breath between.
    for _ in 0..120 { w.step(&hold, SUBSTEP) }
    assert!((188..=192).contains(&w.pl.mag), "{}", w.pl.mag);
    let bang = |lv: [u8; 4], secs: usize| {
        let (mut beeps, mut boom, mut at) = (0, 0, 0.0);
        for seed in 0..8 {
            let mut w = lasered(lv, 0);
            w.rng = Rng::new(seed + 3);
            for i in 0..secs * 120 {
                w.step(&hold, SUBSTEP);
                for e in &w.ev[..w.ev_n] { if e.k == EV_HEAT { beeps += 1 } if e.k == EV_BLAST && e.b == OWN_BARREL as f32 { boom += 1; at += i as f32 / 120.0 } }
                w.ev_n = 0;
                if boom as u64 > seed { break }
                w.pl.mag = 200;
            }
            if boom as u64 > seed { assert!(w.pl.hp < 6 && w.pl.mag == 0) }
        }
        (beeps, boom, at / 8.0)
    };
    let (beeps, boom, at) = bang([0; 4], 14);
    assert!(beeps > 24 && boom == 8 && (4.0..10.0).contains(&at), "beeps {beeps}, blown up {boom} after {at} s");
    // The best battery takes all it gives.
    assert_eq!(bang([0, 3, 0, 0], 14).1, 0);
}
#[test]
fn the_hunter_marks_four_and_hits_them_all() {
    let mut w = lasered([0; 4], crate::forge::HUNTER);
    for k in 0..5 { let p = v2(-3.0, k as f32 * 1.4 - 2.8); w.en[k] = Enemy { live: true, id: 40 + k as u16, p, kind: DUMMY, hp: 500.0, max_hp: 500.0, r: 0.4, foe: true, spawn: 0.0, ..E0 } }
    w.lab = true;
    let hold = Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() };
    for _ in 0..130 { w.step(&hold, SUBSTEP); if w.pl.lock_n == 4 { break } }
    assert_eq!((w.pl.lock_n, w.pl.mag), (4, 200));
    for _ in 0..120 { w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.pl.mag, 188);
    assert!(w.pl.hp == 6 && w.pl.heat < 1.0);
    assert!(w.en[..5].iter().filter(|e| e.hp < 460.0).count() >= 4, "{:?}", w.en[..5].iter().map(|e| e.hp).collect::<Vec<_>>());
}

// ---- weight, jams, doors, friendly fire ------------------------------------
fn armed(k: usize) -> Box<World> {
    let mut w = floor();
    w.pl.own |= 1 << k;
    (w.pl.weapon, w.pl.mag, w.pl.p, w.pl.hp, w.pl.max_hp) = (k, ARMS[k].mag, v2(-9.0, 0.0), 6, 6);
    w
}
fn fire() -> Cmd { Cmd { aim: v2(1.0, 0.0), gun: true, ..Cmd::default() } }
#[test]
fn a_door_takes_a_hundred_pistol_rounds_and_two_shells() {
    for (k, least, most) in [(PISTOL, 85, 100), (SHOTGUN, 2, 3), (RIFLE, 50, 70)] {
        let mut w = armed(k);
        let d = plank(&mut w, -6.5, 0.0, Surf::Door);
        (w.cover[d].hp, w.cover[d].hx, w.cover[d].hy) = (100, 0.1, 0.9);
        let mut n = 0;
        while w.cover[d].live && n < 200 {
            let was = w.pl.mag;
            (w.pl.jam, w.pl.wear[k], w.pl.breath, w.pl.fall_t, w.pl.p, w.pl.v) = (0, 0.0, 1.0, 0.0, v2(-9.0, 0.0), V2::ZERO);
            w.step(&fire(), SUBSTEP);
            if w.pl.mag < was { n += 1; w.pl.mag = ARMS[k].mag }
            w.ev_n = 0;
        }
        assert!((least..=most).contains(&n), "weapon {k}: {n}");
    }
}
#[test]
fn who_is_too_weak_wanders_tires_and_falls() {
    // How far off the rounds go and how often somebody falls, by stance.
    let run = |k: usize, stance: u8, breath: f32| {
        let (mut fell, mut wide, mut n) = (0, 0.0f32, 0);
        for seed in 0..30 {
            let mut w = armed(k);
            w.rng = Rng::new(seed * 5 + 1);
            (w.pl.stance, w.pl.breath, w.pl.spin, w.pl.manual) = (stance, breath, 1.0, true);
            for _ in 0..60 {
                let was = w.pl.mag;
                w.step(&fire(), SUBSTEP);
                w.pl.breath = breath;
                if w.pl.mag < was { wide += w.pl.face.y.abs(); n += 1 }
                if w.pl.fall_t > 0.0 { fell += 1; break }
            }
        }
        (fell, wide / n.max(1) as f32)
    };
    let (up, flat) = (run(MINIGUN, 0, 1.0), run(MINIGUN, 2, 1.0));
    assert!(up.1 > 2.0 * flat.1, "minigun standing {:?}, lying {:?}", up, flat);
    assert_eq!(run(PISTOL, 0, 0.1).0, 0);
    let (fresh, spent) = (run(BAZOOKA, 0, 1.0).0, run(BAZOOKA, 0, 0.0).0);
    assert!(fresh == 0 && (4..28).contains(&spent) && run(BAZOOKA, 2, 0.0).0 == 0, "rested {fresh}, out of breath {spent}");
    // Down for a second, then up again.
    let mut w = armed(BAZOOKA);
    w.topple(v2(1.0, 0.0), 0.3);
    for _ in 0..60 { w.step(&fire(), SUBSTEP) }
    assert!(w.pl.mag == 1 && w.pl.stance == 2);
    for _ in 0..90 { w.step(&Cmd::default(), SUBSTEP) }
    assert_eq!(w.pl.stance, 0);
}
#[test]
fn worn_weapons_jam_and_the_pistol_hardly_ever() {
    let jams = |k: usize, wear: f32| {
        let mut w = armed(k);
        let mut n = 0;
        for _ in 0..8000 { w.pl.wear[k] = wear; w.pl.breath = 1.0; w.strained(0.0, v2(1.0, 0.0)); n += (w.pl.jam != 0) as i32; w.pl.jam = 0; w.ev_n = 0 }
        n
    };
    let (pistol, rifle, worn) = (jams(PISTOL, 0.0), jams(RIFLE, 0.0), jams(RIFLE, 1.0));
    assert!(pistol < 6 && rifle < 16 && worn > 25 && worn < 80, "{pistol} {rifle} {worn}");
    let mut w = armed(RIFLE);
    (w.pl.jam, w.pl.jam_t) = (1 << RIFLE, 1.5);
    for _ in 0..60 { w.step(&fire(), SUBSTEP) }
    assert!(w.pl.mag == 30 && w.is_jammed());
    // By hand it goes faster, and another weapon works meanwhile.
    for _ in 0..80 { w.step(&Cmd { reload: true, ..Cmd::default() }, SUBSTEP) }
    assert!(!w.is_jammed());
}
#[test]
fn friends_are_hit_only_when_it_is_switched_on() {
    for on in [false, true] {
        let mut w = armed(RIFLE);
        w.ff = on;
        w.mates[0] = crate::mate::Mate { live: true, kind: DRIFTER, p: v2(-5.0, 0.0), hp: 3, hold: true, post: v2(-5.0, 0.0), ..crate::mate::MATE0 };
        for _ in 0..10 { w.step(&fire(), SUBSTEP); w.mates[0].p = v2(-5.0, 0.0) }
        for _ in 0..30 { w.step(&Cmd::default(), SUBSTEP); w.mates[0].p = v2(-5.0, 0.0) }
        assert_eq!(w.mates[0].hp < 3, on);
        // They step out of the line by themselves.
        let mut w = armed(RIFLE);
        w.ff = on;
        w.mates[0] = crate::mate::Mate { live: true, kind: DRIFTER, p: v2(-3.0, 0.1), hp: 3, hold: true, post: v2(-3.0, 0.1), ..crate::mate::MATE0 };
        if on { for _ in 0..80 { w.pl.quiet = 0.0; w.step_aside(SUBSTEP) } assert!(w.mates[0].p.y > 0.7) }
    }
}

#[test]
fn an_empty_gun_clicks_until_it_is_loaded_by_hand() {
    let mut w = world(3);
    for _ in 0..60 { w.step(&Cmd::default(), 1.0 / 60.0) }
    w.god = true;
    w.pl.mag = 0; w.pl.spare[w.pl.weapon] = 60;
    let c = Cmd { gun: true, aim: v2(1.0, 0.0), by_hand: true, ..Cmd::default() };
    let mut clicks = 0;
    for _ in 0..120 { w.step(&c, 1.0 / 60.0); clicks += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_EMPTY).count(); w.ev_n = 0 }
    assert!(w.pl.mag == 0 && w.pl.mag_t <= 0.0 && clicks >= 5, "it loaded itself, {clicks} clicks");
    w.step(&Cmd { reload: true, ..c }, 1.0 / 60.0);
    for _ in 0..60 * 5 { w.step(&Cmd { by_hand: true, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    assert!(w.pl.mag > 0);
}

#[test]
fn the_floor_reaches_every_corner_of_the_screen() {
    use crate::render::*;
    use crate::view::View;
    let mut g: Box<Gfx> = unsafe { let l = std::alloc::Layout::new::<Gfx>(); Box::from_raw(std::alloc::alloc_zeroed(l) as *mut Gfx) };
    let fx: Box<crate::fx::Fx> = unsafe { Box::from_raw(std::alloc::alloc_zeroed(std::alloc::Layout::new::<crate::fx::Fx>()) as *mut _) };
    let mut w = world(3);
    w.start_stand(crate::team::FIRST_TEAM);
    for (sw, sh) in [(1280.0, 720.0), (1920.0, 860.0), (1440.0, 900.0), (2560.0, 1080.0), (390.0, 844.0), (844.0, 390.0)] { for corner in [false, true] { for deep in [false, true] { for lean in [0.0, 14.0, 30.0] {
        // Close by, from a corner and laid all the way back it sees the horizon.
        if corner && deep && lean > 20.0 { continue }
        let mut v = View::new();
        (v.corner, v.deep) = (corner, deep);
        let mut tune = w.tune; tune.0[crate::tune::CAM_TILT] = lean;
        for at in [v2(0.0, 60.0), v2(20.0, 98.0), v2(-22.0, -40.0)] {
            v.update(sw, sh, &tune, at, v2(w.hw, w.hh), V2::ZERO, 1.0);
            v.update(sw, sh, &tune, at, v2(w.hw, w.hh), V2::ZERO, 1.0);
            g.frame(&w, &fx, &v, &Guide { sel: 0, plan: None, aim: false, lob: None, send: None, sector: None, zones: [0.0; 4], kind: 0, big: false }, 0.0, 0.1);
            g.sent = false;
            for (x, y) in [(0.02, 0.02), (0.98, 0.02), (0.02, 0.98), (0.98, 0.98), (0.5, 0.98), (0.5, 0.02), (0.02, 0.5), (0.98, 0.5)] {
                let q = v.ground(v2(x * sw, y * sh), 0.0);
                let mid = v.ground(v2(sw * 0.5, sh * 0.5), 0.0);
                if (q.x - mid.x).abs() > FAR - 1.0 || (q.y - mid.y).abs() > FAR - 1.0 || (q - mid).len() > 60.0 || q.x.abs() > w.hw - 0.6 || q.y.abs() > w.hh - 0.6 { continue }
                let there = (0..g.tiles).any(|i| { let f = |k: usize| f32::from_bits(g.floor[i * 4 * crate::mesh::VW + k]); q.x >= f(0) - 0.01 && q.x <= f(0) + 1.01 && q.y >= f(2) - 0.01 && q.y <= f(2) + 1.01 });
                assert!(there, "no floor at {x},{y} of {sw}x{sh}, corner {corner} close {deep} tilt {lean}, {} tiles", g.tiles);
            }
        }
    } } } }
}

/// A run with `n` of the team, at base `wave`.
fn crewed(seed: u64, n: u8, wave: u32) -> Box<World> {
    let mut w = world(seed);
    w.deadly = true;
    w.take_crew(crate::team::FIRST_TEAM, n);
    w.start_wave(wave);
    for _ in 0..30 { w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    w
}
#[test]
fn soldiers_come_along_and_are_placed_one_by_one() {
    let mut w = crewed(5, 3, 2);
    assert_eq!(w.mates[..MAX_MATES].iter().filter(|m| m.live).count(), 3);
    assert_eq!(w.mates[2].hp, w.site.pack[3].max_hp, "each has their own body");
    w.god = true;
    let me = w.pl.p;
    let spots: Vec<V2> = (0..3).map(|k| w.open_near(me + from_angle(k as f32 * 2.1) * 3.0)).collect();
    for (k, p) in spots.iter().enumerate() {
        w.step(&Cmd { power: 1.0, order: Some(*p), who: 1 << k, ..Cmd::default() }, 1.0 / 60.0);
        assert!(w.ev[..w.ev_n].iter().any(|e| e.k == EV_DING && e.a == k as f32), "no tone of their own");
        w.ev_n = 0;
    }
    for m in &w.mates[..3] { assert!(m.hold && m.watch != V2::ZERO) }
    for e in w.en.iter_mut() { e.live = false }
    for _ in 0..60 * 5 { w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    for (m, p) in w.mates[..3].iter().zip(&spots) { assert!((m.p - *p).len() < 2.4, "{:?} is not near {:?}", m.p, p) }
    // Between them they do not all look the same way.
    let looks: Vec<f32> = w.mates[..3].iter().map(|m| (m.watch - m.post).angle()).collect();
    assert!((0..3).any(|k| wrap_angle(looks[k] - looks[(k + 1) % 3]).abs() > 0.7), "{looks:?}");
    // One stays with the player, the others where they are.
    w.step(&Cmd { power: 1.0, order: Some(me), who: 2, job: J_WITH, ..Cmd::default() }, 1.0 / 60.0);
    assert!(w.mates[1].with && !w.mates[1].hold && w.mates[0].hold && w.mates[2].hold);
    // The fallen are back for the next base.
    w.mates[0].live = false;
    w.start_wave(3);
    assert!(w.mates[0].live && w.mates[1].with && !w.mates[3].live);
}
#[test]
fn somebody_calls_when_one_comes_from_behind() {
    let mut w = crewed(5, 1, 2);
    w.god = true;
    let me = w.pl.p;
    for e in w.en.iter_mut() { e.live = false }
    let ways: Vec<V2> = (0..16).map(|k| from_angle(k as f32 * 0.3927)).filter(|d| w.reach(me, *d, 7.0, CHEST) > 6.0).collect();
    let d = ways[0];
    w.pl.face = -d;
    w.mates[0].p = w.open_near(me + d.perp() * 1.0);
    w.spawn(DRIFTER, false, Some(me + d * 5.0));
    let i = w.en.iter().position(|e| e.live).unwrap();
    (w.en[i].spawn, w.en[i].info, w.en[i].last) = (0.0, 0.0, me);
    let mut called = false;
    for _ in 0..40 { w.step(&Cmd { power: 1.0, aim: -d, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0; w.pl.face = -d; called |= w.says.iter().any(|q| q.1 == crate::wits::SAY_REAR && q.2 > 0.0) }
    assert!(called);
}
/// How far a simulated player gets with 0 to 4 along: `-- --ignored`.
#[test]
#[ignore]
fn crew_report() {
    for n in 0..5u8 { for wave in [1u32, 4, 8] {
        let (mut won, mut secs, mut lost, mut size) = (0, 0.0, 0, V2::ZERO);
        for seed in 0..12 {
            let mut w = crewed(seed + 40, n, wave);
            size = v2(w.hw * 2.0, w.hh * 2.0);
            let mut past = [Cmd::default(); 13];
            for _ in 0..60 * 150 { past.copy_within(0..12, 1); past[0] = w.autopilot(1.0); let c = past[12]; w.step(&c, 1.0 / 60.0); w.ev_n = 0; secs += 1.0 / 60.0; if w.cleared || !w.pl.alive { break } }
            won += w.cleared as i32;
            lost += n as i32 - w.mates[..n as usize].iter().filter(|m| m.live && m.down <= 0.0).count() as i32;
        }
        println!("crew {n} base {wave}: {won}/12 taken, {:.0} s each, {lost} down, {:.0} by {:.0} m", secs / 12.0, size.x, size.y);
    } }
}

#[test]
fn good_ears_hear_what_comes_from_behind() {
    let heard = |f: crate::team::Fighter| {
        let mut n = 0;
        for seed in 0..20 {
            let mut w = crewed(seed, 1, 2);
            w.god = true;
            for e in w.en.iter_mut() { e.live = false }
            w.site.team[1] = f;
            let me = w.pl.p;
            let Some(d) = (0..16).map(|k| from_angle(k as f32 * 0.3927)).find(|d| w.reach(me, *d, 7.0, CHEST) > 6.0) else { continue };
            let m = &mut w.mates[0];
            (m.p, m.post, m.hold, m.watch, m.face, m.sweep.on) = (me + d * 1.2, me + d * 1.2, true, me - d * 5.0, (-d).angle(), false);
            w.spawn(DUMMY, false, Some(me + d * 5.2));
            let i = w.en.iter().position(|e| e.live).unwrap();
            (w.en[i].kind, w.en[i].spawn) = (DRIFTER, 0.0);
            for _ in 0..60 { w.en[i].v = V2::ZERO; w.en[i].stun = 1.0; w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0; if w.mates[0].mark != 0 { n += 1; break } }
        }
        n
    };
    let (scout, tank) = (heard(crate::team::CLASSES[6].1), heard(crate::team::CLASSES[3].1));
    assert!(scout >= 11 && tank <= scout / 2, "scout {scout}, tank {tank} of 20");
}
#[test]
fn a_hacker_at_a_post_sees_to_the_computer() {
    let mut w = (0..30).map(|s| crewed(s, 2, 4)).find(|w| w.term.live).unwrap();
    w.god = true;
    for e in w.en.iter_mut() { e.live = false }
    let at = w.term.at;
    w.mates[1].p = at + w.term.d * 1.0;
    w.pl.p = (0..40).map(|k| w.open_near(at + from_angle(k as f32 * 0.7) * (3.0 + k as f32 * 0.1))).find(|p| (*p - at).len() > 2.8 && (*p - at - w.term.d * 1.2).len() > 1.5).unwrap();
    w.step(&Cmd { power: 1.0, order: Some(at + w.term.d * 1.2), who: 2, ..Cmd::default() }, 1.0 / 60.0);
    for _ in 0..60 * 20 { w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0; if w.term.open >= 0.0 { return } }
    panic!("he left it alone");
}
#[test]
fn a_wooden_wall_burns_until_the_wood_is_gone() {
    let mut gone = 0;
    for seed in 0..8 {
        let mut w = floor();
        w.pl.p = v2(-11.0, -6.0);
        w.rng = Rng::new(seed * 5 + 3);
        for i in 0..6 { let k = plank(&mut w, 0.0, i as f32 * 1.2 - 3.0, Surf::Wood); w.cover[k].hp = WOOD_HP }
        w.ignite(v2(-0.8, 0.0), 8.0);
        let mut black = 0.0f32;
        for _ in 0..60 * 240 { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; black = w.tactics.clouds.iter().filter(|c| c.live).fold(black, |m, c| m.max(c.soot)) }
        let left = (0..w.top).filter(|&k| w.cover[k].live && w.cover[k].surf == Surf::Wood).count();
        assert!(w.fires.iter().all(|f| f.t <= 0.0), "still burning after four minutes, seed {seed}");
        gone += (left == 0) as i32;
        assert!(black > 0.6, "the smoke never got black: {black}");
    }
    assert!(gone >= 6, "all gone in {gone} of 8");
}
#[test]
fn black_smoke_kills_gray_does_not_and_a_mask_or_the_floor_helps() {
    // Seconds until whoever stands in it is dead, up to 20.
    let run = |soot: f32, stance: u8, mask: bool| {
        let mut w = floor();
        w.pl.p = V2::ZERO;
        (w.pl.hp, w.pl.max_hp) = (2, 2);
        if mask { w.load.n[MASK] = 1 }
        for i in 0..60 * 20 {
            w.tactics.clouds[0] = crate::tactics::Cloud { live: true, p: w.pl.p, t: 2.0, gas: false, haze: true, size: 3.0, long: 9.0, soot };
            w.pl.stance = stance;
            w.step(&Cmd::default(), 1.0 / 60.0);
            w.ev_n = 0;
            if !w.pl.alive { assert_eq!(w.by, BY_SMOKE); return i as f32 / 60.0 }
        }
        20.0
    };
    let (black, dark, gray) = (run(1.0, 0, false), run(0.6, 0, false), run(0.2, 0, false));
    assert!((3.5..9.0).contains(&black) && dark > black && gray == 20.0, "black {black}, dark {dark}, gray {gray}");
    assert_eq!(run(1.0, 0, true), 20.0, "the mask leaks");
    assert!(run(0.7, 2, false) == 20.0, "no air on the floor");
    // An enemy in it looks for air, or falls.
    let mut w = floor();
    w.pl.p = v2(-11.0, -6.0);
    assert!(w.spawn(DRIFTER, false, Some(v2(4.0, 0.0))));
    let i = (0..MAX_ENEMIES).find(|&i| w.en[i].live).unwrap();
    w.en[i].spawn = 0.0;
    for _ in 0..60 * 14 {
        let p = w.en[i].p;
        w.tactics.clouds[0] = crate::tactics::Cloud { live: true, p, t: 2.0, gas: false, haze: true, size: 3.0, long: 9.0, soot: 1.0 };
        w.step(&Cmd::default(), 1.0 / 60.0);
        w.ev_n = 0;
        if !w.en[i].live { return }
    }
    panic!("he breathes it: {}", w.en[i].hp);
}
#[test]
fn the_wind_turns_and_carries_smoke() {
    let mut w = floor();
    let (mut least, mut most, mut turned) = (9.0f32, 0.0f32, 0.0f32);
    w.step(&Cmd::default(), 1.0 / 60.0);
    let first = w.blaze.wind;
    for i in 0..60 * 180 {
        w.step(&Cmd::default(), 1.0 / 60.0);
        w.ev_n = 0;
        let l = w.blaze.wind.len();
        (least, most) = (least.min(l), most.max(l));
        turned = turned.max(wrap_angle(w.blaze.wind.angle() - first.angle()).abs());
        if i == 0 { w.haze(V2::ZERO, 2.0, 9.0, 0.5) }
        if i == 180 { let p = w.tactics.clouds.iter().find(|c| c.live).unwrap().p; assert!(p.len() > 0.2 && p.norm().dot(first.norm()) > 0.5, "blown to {p:?} by {first:?}") }
    }
    assert!(most <= 2.4 && most > least + 0.5 && turned > 0.8, "{least} to {most}, turned {turned}");
}
#[test]
fn the_version_on_screen_is_the_one_that_is_packed() {
    assert!(include_str!("../haps.toml").contains(&format!("version = \"{}.0\"", crate::VERSION)));
    // The new name everywhere it can be seen, the old one where saves need it.
    let game = include_str!("../stage/game.json");
    assert!(game.contains("\"title\": \"RFL\"") && game.contains("\"saveFormat\": \"crossflow/v1\""));
    assert!(include_str!("../haps.toml").contains("name = \"rfl\"") && include_str!("../listings/rfl.json").contains("\"name\": \"RFL\""));
    assert!(!game.contains("CROSSFLOW") && !include_str!("../listings/rfl.json").contains("made in"));
}
#[test]
fn a_running_ninja_is_hard_to_hit() {
    // Rounds that would have hit, at a run and at a walk.
    let mut team = crate::team::FIRST_TEAM;
    team[0] = crate::team::CLASSES[0].1;
    let mut w = Box::new(World::new());
    w.reset(5);
    w.start_site(team);
    let mut past = |v: f32| (0..1000).filter(|_| { w.pl.v = v2(v, 0.0); w.sidestep(v2(0.0, 1.0)) }).count();
    assert!((580..720).contains(&past(7.0)) && past(2.0) == 0);
}
#[test]
fn some_knife_whoever_comes_close_and_a_hacker_loses_his_nerve() {
    let mut team = crate::team::FIRST_TEAM;
    (team[1], team[2]) = (crate::team::CLASSES[6].1, crate::team::CLASSES[2].1);
    let (mut stabs, mut scared, mut calm) = (0, 0, 0);
    for seed in 0..12 {
        let mut w = Box::new(World::new());
        w.reset(seed + 3);
        w.start_site(team);
        w.god = true;
        for e in w.en.iter_mut() { e.live = false }
        for k in 0..4 { if k > 1 { w.mates[k].live = false } }
        w.pl.p = w.open_near(w.pl.p + v2(0.0, -4.0));
        for k in 0..2 {
            let p = w.mates[k].p;
            assert!(w.spawn(CHARGER, false, Some(w.open_near(p + v2(if k == 0 { -1.4 } else { 1.8 }, 0.0)))));
        }
        for e in w.en.iter_mut() { (e.spawn, e.info) = (0.0, 0.0) }
        for _ in 0..60 * 6 {
            w.step(&Cmd::default(), 1.0 / 60.0);
            stabs += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_KNIFE && e.a == 1.0).count();
            w.ev_n = 0;
            if w.mates[1].panic > 0.0 { scared += 1; break }
            calm += (w.mates[0].panic > 0.0) as i32;
        }
    }
    assert!(stabs >= 4 && (3..12).contains(&scared) && calm == 0, "{stabs} stabs, {scared} of 12 hackers, {calm}");
}
#[test]
fn whoever_has_the_shortest_way_is_the_closest() {
    // Against the way they really walk: never much longer than the others'.
    let mut other = 0;
    for seed in 1..9 {
        let mut w = crewed(seed, 5, 3);
        let n = w.mates[..MAX_MATES].iter().filter(|m| m.live).count();
        for k in 0..n { w.mates[k].p = w.free_spot(0.5, 0.0).unwrap() }
        let to = w.free_spot(0.5, 0.0).unwrap();
        let k = w.closest_mate(to).unwrap();
        let walk = |w: &World, mut p: V2| { let mut l = 0.0; while (p - to).len() > 0.4 && l < 200.0 { let d = (w.route_by(p, to, 0.32, 0) - p).norm(); p += d * 0.2; l += 0.2 } l };
        let ways: Vec<f32> = (0..n).map(|k| walk(&w, w.mates[k].p)).collect();
        let best = ways.iter().copied().fold(1e9, f32::min);
        assert!(ways[k] < best * 1.25 + 1.0, "{k} of {ways:?}");
        let air = (0..n).min_by(|a, b| (w.mates[*a].p - to).len().total_cmp(&(w.mates[*b].p - to).len())).unwrap();
        other += (air != k) as i32;
        // One who always stays with the player only when nobody else is left.
        w.mates[k].with = true;
        assert!(w.closest_mate(to) != Some(k));
        for m in w.mates[..n].iter_mut() { m.with = true }
        assert_eq!(w.closest_mate(to), Some(k));
    }
    assert!(other > 0, "walls never mattered");
}
#[test]
fn a_sector_of_fire_is_kept() {
    use crate::zone::*;
    // From whichever edge it is marked, and across the seam of the angles.
    let z = Zone::new(v2(0.0, 0.0), v2(-8.0, 2.0), v2(-8.0, -2.0));
    let y = Zone::new(v2(0.0, 0.0), v2(-8.0, -2.0), v2(-8.0, 2.0));
    for z in [z, y] { assert!(z.has(v2(-5.0, 0.0)) && !z.has(v2(5.0, 0.0)) && !z.has(v2(-5.0, 3.0)) && !z.has(v2(-11.0, 0.0))) }
    let (mut hit, mut walked, mut chased, mut n) = (0, 0, 0, 0);
    for seed in 1..9 { for (inside, mood) in [(true, CALM), (false, CALM), (false, ACTIVE), (true, OFFENSIVE)] {
        let mut w = crewed(seed, 2, 2);
        w.god = true;
        for e in w.en.iter_mut() { e.live = false }
        w.mates[1].live = false;
        let p = w.open_near(w.mates[0].p);
        (w.mates[0].p, w.mates[0].post, w.mates[0].hold) = (p, p, true);
        // Open ground to one side of them, and to the other.
        let d = (0..16).map(|k| from_angle(k as f32 * 0.3927)).max_by(|a, b| w.reach(p, *a, 9.0, 0.6).min(w.reach(p, -*a, 9.0, 0.6)).total_cmp(&w.reach(p, *b, 9.0, 0.6).min(w.reach(p, -*b, 9.0, 0.6)))).unwrap();
        if w.reach(p, d, 9.0, 0.6).min(w.reach(p, -d, 9.0, 0.6)) < 7.2 { continue }
        w.pl.p = w.open_near(p + d.perp() * 2.5);
        // Nobody shoots past the player at arm's length.
        if (w.pl.p - p).dot(d.perp()).abs() < 1.2 { continue }
        n += 1;
        w.mates[0].mood = mood;
        w.step(&Cmd { power: 1.0, order: Some(p + d.rot(0.7) * 9.0), dir: p + d.rot(-0.7) * 9.0, who: 1, job: J_SECTOR, ..Cmd::default() }, 1.0 / 60.0);
        assert!(w.mates[0].zone.on && w.mates[0].hold);
        // One who only stands there, ahead of them or behind.
        let at = p + if inside { d } else { -d } * 6.6;
        w.spawn(DUMMY, false, Some(at));
        let i = w.en.iter().position(|e| e.live).unwrap();
        (w.en[i].kind, w.en[i].hp, w.en[i].spawn) = (CHARGER, 60.0, 0.0);
        let (mut looks, mut lo, mut hi) = (0, 9.0f32, -9.0f32);
        let mut hurt = false;
        for f in 0..60 * 12 {
            // Nobody else joins in.
            for (j, e) in w.en.iter_mut().enumerate() { if j != i { e.live = false } }
            if w.en[i].live { (w.en[i].p, w.en[i].v, w.en[i].stun, w.en[i].info) = (at, V2::ZERO, 1.0, 9.0) }
            hurt |= !w.en[i].live || w.en[i].hp < 60.0;
            w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0);
            w.ev_n = 0;
            let m = &w.mates[0];
            assert!((m.p - p).len() < [0.9, 2.6, 9.0][mood as usize], "seed {seed}: ran off to {:?} from {p:?}", m.p);
            let s = (m.p - p).dot(d.perp());
            (lo, hi) = (lo.min(s), hi.max(s));
            if f > 60 && mood == CALM && !inside { looks += (wrap_angle(m.face - d.angle()).abs() > 1.0) as i32 }
        }
        if inside { hit += hurt as i32 } else { assert!(!hurt && looks < 20, "seed {seed}: minds what is behind, {looks}") }
        walked += (mood == ACTIVE && hi - lo > 1.0) as i32;
        chased += (mood == OFFENSIVE && !w.en[i].live && (w.mates[0].p - p).len() < 1.0) as i32;
        // Any other order ends it, holding fire does not.
        w.step(&Cmd { power: 1.0, order: Some(p), who: 1, job: J_QUIET, ..Cmd::default() }, 1.0 / 60.0);
        w.step(&Cmd { power: 1.0, order: Some(p), who: 1, job: J_MOOD, ..Cmd::default() }, 1.0 / 60.0);
        assert!(w.mates[0].zone.on && w.mates[0].mood == (mood + 1) % 3);
        w.step(&Cmd { power: 1.0, order: Some(p), who: 1, job: J_STAY, ..Cmd::default() }, 1.0 / 60.0);
        assert!(!w.mates[0].zone.on);
    } }
    assert!(n >= 12 && hit * 2 == n && walked * 5 >= n && chased * 5 >= n, "{hit} shot at, {walked} walked, {chased} came back, of {n}");
}
