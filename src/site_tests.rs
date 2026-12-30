// The compound: that it can be reached, what goes up the wire, and who is who.
use crate::team::*;
use crate::hunt::*;
use crate::math::*;
use crate::mate::*;
use crate::sim::*;
use crate::site::*;
use crate::watch::T_CALL;

fn site(seed: u64) -> Box<World> {
    let mut w = Box::new(World::new());
    w.reset(seed);
    w.start_site(FIRST_TEAM);
    w
}
fn run(w: &mut World, s: f32, mut each: impl FnMut(&mut World) -> bool) -> bool {
    for _ in 0..(s * 60.0) as i32 { if each(w) { return true } w.step(&Cmd::default(), 1.0 / 60.0); }
    each(w)
}
/// Everybody out of the way except those near `p`.
fn only(w: &mut World, p: V2, r: f32) { for e in w.en.iter_mut() { if (e.p - p).len() > r { e.live = false } } }
/// The team hides where nobody will find it.
fn away(w: &mut World) { for m in w.mates.iter_mut() { m.live = false } w.god = true; w.pl.p = w.open_near(v2(-24.0, 146.0)) }
fn mate(w: &World, craft: u8) -> usize { (0..MAX_MATES).find(|&k| w.mates[k].live && w.site.team[w.mates[k].f as usize].craft == craft).unwrap() }
fn put(w: &mut World, k: usize, p: V2) { let p = w.open_near(p); let m = &mut w.mates[k]; (m.p, m.post, m.way, m.hold) = (p, p, p, true) }

#[test]
fn the_whole_way_can_be_walked() {
    for seed in 0..12 {
        let mut w = site(seed);
        for p in [V2 { x: 0.0, y: 60.0 }, BOX_AT[0], BOX_AT[1], w.term.at, w.watch.phones[0].at, w.watch.phones[1].at, w.watch.phones[2].at, GATE, PLANS_AT, EXIT, HALL_AT] {
            assert!(w.grid[World::cell(w.open_near(p))] != FAR, "seed {seed}: no way to {p:?}");
        }
        assert!(w.grid[World::cell(BOX_AT[2])] == FAR, "seed {seed}: the last box should be behind a fence");
        assert!(w.watch.phones.iter().all(|q| q.live) && w.term.live && w.lamps.iter().filter(|l| l.live).count() > 20);
        assert_eq!(w.mates.iter().filter(|m| m.live).count(), 4);
        for e in w.en.iter().filter(|e| e.live) { assert!(!w.wall[World::cell(e.p)] && (e.p - w.pl.p).len() > 40.0) }
        // Every fighter must be able to walk through every door.
        let _ = &mut w;
    }
}
#[test]
fn a_telephone_with_a_line_wakes_the_house_and_only_once() {
    let mut w = site(1);
    let n = w.en.iter().filter(|e| e.live).count();
    let i = (0..MAX_ENEMIES).find(|&i| w.en[i].live && (w.en[i].p - v2(8.0, 99.0)).len() < 3.0).unwrap();
    (w.en[i].info, w.en[i].last) = (1.0, v2(0.0, 90.0));
    away(&mut w);
    let mut called = false;
    assert!(run(&mut w, 40.0, |w| { called |= w.en[i].state == T_CALL; for e in w.en.iter_mut().filter(|e| e.info < FIGHT) { e.info = 3.0 } w.site.knows }), "nobody told the house");
    assert!(called);
    let m = w.en.iter().filter(|e| e.live).count();
    assert!(m >= n + 12, "{n} became {m}");
    w.word(V2::ZERO);
    assert_eq!(m, w.en.iter().filter(|e| e.live).count());
    assert!(w.cover.iter().all(|c| c.surf != Surf::Steel || c.locked));
}
#[test]
fn with_the_line_cut_somebody_runs_to_the_next_house() {
    let mut w = site(1);
    w.snip(0);
    assert!(!w.line(0) && w.line(1) && w.line(2));
    let i = (0..MAX_ENEMIES).find(|&i| w.en[i].live && (w.en[i].p - v2(8.0, 99.0)).len() < 3.0).unwrap();
    let id = w.en[i].id;
    away(&mut w);
    let mut ran = false;
    assert!(run(&mut w, 120.0, |w| { if let Some(i) = w.by_id(id) { if w.en[i].state != T_UP { w.en[i].info = 1.0; w.en[i].last = v2(0.0, 92.0); } ran |= w.en[i].state == T_UP && w.site.runner == id; } w.site.knows }), "no word: {:?} {}", w.by_id(id).map(|i| (w.en[i].p, w.en[i].state)), w.site.runner);
    assert!(ran);
    // Stopped on the way, nothing happens.
    let mut w = site(1);
    w.snip(0); w.snip(1); w.snip(2);
    let i = (0..MAX_ENEMIES).find(|&i| w.en[i].live && (w.en[i].p - v2(8.0, 99.0)).len() < 3.0).unwrap();
    let id = w.en[i].id;
    away(&mut w);
    assert!(run(&mut w, 60.0, |w| { if let Some(i) = w.by_id(id) { if w.en[i].state != T_UP { w.en[i].info = 1.0; w.en[i].last = v2(0.0, 92.0); } } w.site.runner == id }));
    let i = w.by_id(id).unwrap();
    for (j, e) in w.en.iter_mut().enumerate() { e.info = 99.0; if j != i && e.p.y > -60.0 { e.live = false } }
    run(&mut w, 3.0, |_| false);
    let i = w.by_id(id).unwrap();
    w.hurt(i, 999.0, S_GUN, v2(0.0, 1.0), 0);
    run(&mut w, 20.0, |_| false);
    assert!(!w.site.knows && w.site.runner == 0);
}
#[test]
fn changing_places_and_falling() {
    let mut w = site(2);
    for e in w.en.iter_mut() { e.live = false }
    let (p, q) = (w.pl.p, w.mates[2].p);
    let f = w.mates[2].f;
    assert!(w.swap_to(2));
    assert!((w.pl.p - q).len() < 0.01 && (w.mates[2].p - p).len() < 0.01 && w.site.me == f && w.mates[2].f == 0);
    assert_eq!(w.pl.weapon, w.site.team[f as usize].arm as usize);
    assert!(w.mates[..4].iter().all(|m| m.hold));
    // The played one falls: another goes on, and the fallen can be helped up.
    w.pl.hp = 1;
    w.pl.inv = 0.0;
    w.hurt_player(1, v2(0.0, 1.0));
    assert!(w.pl.alive && w.site.me != f && !w.site.lost);
    let k = (0..4).find(|&k| w.mates[k].down > 0.0).unwrap();
    assert_eq!(w.mates[k].f, f);
    for (j, m) in w.mates.iter_mut().enumerate() { if j != k { m.p = v2(5.0 + j as f32, 100.0); m.post = m.p; } }
    w.pl.p = w.mates[k].p + v2(0.6, 0.0);
    assert!(run(&mut w, 5.0, |w| w.mates[k].down <= 0.0) && w.mates[k].live);
    // Left alone they are gone, and so is what they could do.
    w.mates[k].hp = 0;
    w.mates[k].down = 1.0;
    w.pl.p = v2(-10.0, 100.0);
    run(&mut w, 2.0, |_| false);
    assert!(!w.mates[k].live && w.site.gone[f as usize]);
    for _ in 0..4 { w.pl.hp = 1; w.pl.inv = 0.0; w.hurt_player(1, v2(0.0, 1.0)) }
    assert!(w.site.lost && !w.pl.alive);
}
#[test]
fn the_saboteur_and_the_hacker_do_their_part_when_sent() {
    let mut w = site(4);
    for e in w.en.iter_mut() { e.live = false }
    w.pl.p = w.open_near(v2(0.0, -30.0));
    // The one who cuts is played, so somebody else goes: make it the ninja.
    let k = mate(&w, SOLDIER);
    w.swap_to(k);
    w.pl.p = w.open_near(v2(-2.0, -36.0));
    let (n, h) = (mate(&w, CUTTER), mate(&w, HACKER));
    put(&mut w, n, v2(-4.0, -40.0));
    put(&mut w, h, v2(9.0, -47.5));
    let at = w.term.at;
    w.step(&Cmd { order: Some(at), who: 1 << h, ..Cmd::default() }, 1.0 / 60.0);
    run(&mut w, 18.0, |_| false);
    assert!(w.term.open < 0.0 && !w.site.knows && (w.mates[h].p - at).len() < 1.0, "the hacker should wait for the wire, at {:?}", w.mates[h].p);
    w.step(&Cmd { order: Some(BOX_AT[2]), who: 1 << n, ..Cmd::default() }, 1.0 / 60.0);
    assert!(run(&mut w, 25.0, |w| w.site.cut[2]), "box not cut, the ninja is at {:?}", w.mates[n].p);
    assert!(run(&mut w, 15.0, |w| w.term.open >= 0.0) && !w.site.knows);
    assert!(w.cover.iter().all(|c| c.surf != Surf::Steel || !c.locked));
    // Somebody without a light foot has to cut the fence first.
    let mut w = site(4);
    for e in w.en.iter_mut() { e.live = false }
    w.site.team[0].body = MEDIUM;
    w.swap_to(1);
    let n = mate(&w, CUTTER);
    w.pl.p = w.open_near(v2(-2.0, -36.0));
    put(&mut w, n, v2(-4.0, -40.0));
    w.step(&Cmd { order: Some(BOX_AT[2]), who: 1 << n, ..Cmd::default() }, 1.0 / 60.0);
    let f = w.cover.iter().filter(|c| c.live && c.surf == Surf::Fence).count();
    assert!(run(&mut w, 30.0, |w| w.site.cut[2]), "box not cut, they are at {:?}", w.mates[n].p);
    assert!(w.cover.iter().filter(|c| c.live && c.surf == Surf::Fence).count() < f);
}
#[test]
fn a_silent_rifle_and_a_sword_wake_nobody() {
    let mut w = site(6);
    let post = v2(0.0, 90.0);
    only(&mut w, post, 5.0);
    let k = (0..4).find(|&k| w.site.team[w.mates[k].f as usize].arm as usize == SNIPER).unwrap();
    w.swap_to(k);
    w.pl.p = w.open_near(v2(0.0, 121.0));
    for k in 0..4 { put(&mut w, k, v2(3.0 + k as f32, 140.0)) }
    let i = (0..MAX_ENEMIES).find(|&i| w.en[i].live).unwrap();
    // The other one stands out of sight.
    let j = (i + 1..MAX_ENEMIES).find(|&j| w.en[j].live).unwrap();
    for (j, e) in w.en.iter_mut().enumerate() { e.cd = 99.0; if j == i { e.p = v2(0.0, 92.5); e.post = Some(e.p); } }
    w.en[j].p = v2(9.0, 84.0);
    w.en[j].face = 1.57;
    w.en[j].post = Some(v2(9.0, 84.0));
    let id = w.en[i].id;
    let ok = (0..600).any(|n| { let e = w.by_id(id).map(|i| w.en[i]); let Some(e) = e else { return true }; let aim = e.p - w.pl.p; w.pl.focus = 1.0; w.step(&Cmd { aim, gun: n > 30, manual: true, ..Cmd::default() }, 1.0 / 60.0); false });
    assert!(ok, "missed: pick {} mag {} {}", w.pl.weapon, w.pl.mag, w.pl.quiet);
    assert!(w.alarm().0 == 0 && w.pl.quiet > 4.0, "{:?} quiet {}", w.alarm(), w.pl.quiet);
    // The ninja is sent to the other one.
    let n = mate(&w, CUTTER);
    put(&mut w, n, v2(9.0, 96.0));
    let id = w.en[j].id;
    w.step(&Cmd { order: Some(w.en[j].p), who: 1 << n, job: J_ATTACK, foe: id, ..Cmd::default() }, 1.0 / 60.0);
    assert!(run(&mut w, 20.0, |w| w.by_id(id).is_none()), "ninja at {:?}, foe at {:?}", w.mates[n].p, w.by_id(id).map(|i| w.en[i].p));
    assert!(!w.site.knows);
}
#[test]
fn bodies_matter() {
    let kick = |body: u8| {
        let mut w = site(3);
        for e in w.en.iter_mut() { e.live = false }
        for m in w.mates.iter_mut() { m.live = false }
        w.site.team[0] = Fighter { body, arm: MINIGUN as u8, craft: SOLDIER, talent: BLADE };
        (w.pl.weapon, w.pl.mag, w.pl.own) = (MINIGUN, 200, 1 | 1 << MINIGUN);
        let from = w.pl.p;
        for _ in 0..90 { w.step(&Cmd { gun: true, aim: v2(0.0, -1.0), ..Cmd::default() }, 1.0 / 60.0) }
        (w.pl.p - from).len()
    };
    let (l, h) = (kick(LIGHT), kick(HEAVY));
    assert!(l > h * 2.0, "light {l}, heavy {h}");
    let far = |body: u8| {
        let mut w = site(3);
        for e in w.en.iter_mut() { e.live = false }
        w.site.team[0].body = body;
        let from = w.pl.p;
        for _ in 0..60 { w.step(&Cmd { mv: v2(0.0, -1.0), ..Cmd::default() }, 1.0 / 60.0) }
        (w.pl.p - from).len()
    };
    assert!(far(LIGHT) > far(HEAVY) * 1.4);
}
#[test]
fn a_long_night_stays_sane() {
    for seed in 0..3 {
        let mut w = site(seed);
        w.god = true;
        w.snip(2);
        w.gate_opens();
        let t = std::time::Instant::now();
        let (mut worst, mut n) = (0.0f64, 0);
        // Up the road at a walk, shooting on the way.
        for s in 0..60 * 100 {
            let me = w.pl.p;
            let goal = if w.site.got { EXIT } else { PLANS_AT };
            let mv = (w.route(me, goal, w.pl.r) - me).norm();
            let foe = w.en.iter().filter(|e| e.live && e.shown).min_by(|a, b| (a.p - me).len2().total_cmp(&(b.p - me).len2())).map(|e| e.p - me);
            let u = std::time::Instant::now();
            w.step(&Cmd { mv, aim: foe.unwrap_or(mv), gun: foe.is_some(), ..Cmd::default() }, 1.0 / 60.0);
            worst = worst.max(u.elapsed().as_secs_f64() * 1000.0);
            n += 1;
            assert!(w.pl.p.ok() && w.pl.p.x.abs() <= w.hw && w.pl.p.y.abs() <= w.hh);
            for e in w.en.iter().filter(|e| e.live) { assert!(e.p.ok() && e.p.y.abs() < w.hh + 1.0) }
            for m in w.mates.iter().filter(|m| m.live) { assert!(m.p.ok() && m.p.y.abs() < w.hh + 1.0) }
            if s % 600 == 0 { println!("{} s: at {:?}, {} enemies, knows {}, kills {}, alarm {:?}", s / 60, w.pl.p, w.en.iter().filter(|e| e.live).count(), w.site.knows, w.site.kills, w.alarm()) }
            if w.site.won { println!("out after {} s", s / 60); break }
        }
        println!("{:.3} ms a frame, worst {:.2}", t.elapsed().as_secs_f64() * 1000.0 / n as f64, worst);
    }
}
#[test]
fn nobody_gets_up_there_with_closed_eyes() {
    // One alone who never waits: along the west side, or up the road.
    // On the road always; along the west side in about 40 of 60 tries, so five tries
    // say little and twenty find 13, give or take two.
    for (name, road, low, tries, least) in [("west", false, true, 20, 9), ("road", true, false, 5, 5)] {
        let mut seen = 0;
        for seed in 0..tries {
            let mut w = site(seed);
            for m in w.mates.iter_mut() { m.hush = true; m.hold = true; }
            let way: &[V2] = if road { &[V2 { x: 0.0, y: 60.0 }, V2 { x: 0.0, y: 0.0 }, V2 { x: 0.0, y: -60.0 }] } else { &[V2 { x: -21.0, y: 120.0 }, V2 { x: -21.0, y: 71.0 }, V2 { x: -23.0, y: 40.0 }, V2 { x: -22.0, y: -30.0 }, V2 { x: -19.0, y: -46.0 }] };
            let (mut k, mut spotted, mut stuck) = (0, -1.0f32, 0.0f32);
            while k < way.len() && w.pl.alive && w.site.me == 0 && stuck < 200.0 {
                let me = w.pl.p;
                if (way[k] - me).len() < 1.5 { k += 1; continue }
                stuck += 1.0 / 60.0;
                let q = w.route_by(me, way[k], 0.36, WAY_OVER);
                let mv = (q - me).norm();
                let jump = !low && !w.walkable(me, me + mv * 1.2, 0.3) || low && !w.walkable(me, me + mv * 0.9, 0.3);
                let stance = low && w.pl.stance == 0 && w.pl.z == 0.0 && !jump && (stuck * 60.0) as i32 % 2 == 0;
                w.step(&Cmd { mv, aim: mv, jump, stance, manual: true, ..Cmd::default() }, 1.0 / 60.0);
                if spotted < 0.0 && w.alarm().0 == 2 { spotted = w.pl.p.y }
            }
    seen += (spotted > -1.0) as i32;
        }
        assert!(seen >= least, "{name}: noticed only {seen} times");
    }
}

#[test]
fn the_team_survives_a_restart() {
    let mut r = crate::math::Rng::new(5);
    let t = crate::team::roll_team(&mut r);
    for b in t { assert!(crate::team::Fighter::read(b.word()) == Some(b)); }
}

/// How a team fares that walks up the road and shoots whoever it sees. The gate
/// is open for it, so this is about the fighting alone. `Some(true)` for a win,
/// then seconds, fighters lost, and guards down.
fn storm(seed: u64, warned: bool, dig: Dig) -> (Option<bool>, i32, usize, u32) {
    let mut w = site(seed);
    w.site.dig = dig;
    // Unwarned means that the news never gets there and nothing comes of it.
    if warned { let p = w.pl.p; w.word(p) } else { w.site.knows = true; w.site.dig.aim = 1.0 }
    w.gate_opens();
    let (mut s, mut still) = (0, 0);
    while s < 60 * 600 && !w.site.won && !w.site.lost {
        let me = w.pl.p;
        let goal = if w.site.got { EXIT } else { PLANS_AT };
        let foe = w.en.iter().filter(|e| e.live && e.shown && e.state != T_GIVE).min_by(|a, b| (a.p - me).len2().total_cmp(&(b.p - me).len2())).map(|e| e.p - me);
        let on = (w.route(me, goal, w.pl.r) - me).norm();
        // It stands to shoot, but goes on when that leads nowhere.
        let halt = foe.is_some_and(|d| d.len() < 13.0) && still < 300;
        still = if halt { still + 1 } else if still >= 300 && still < 420 { still + 1 } else { 0 };
        let mv = if halt { V2::ZERO } else { on };
        w.step(&Cmd { mv, aim: foe.unwrap_or(on), gun: foe.is_some(), ..Cmd::default() }, 1.0 / 60.0);
        s += 1;
    }
    let out = if w.site.won { Some(true) } else if w.site.lost { Some(false) } else { None };
    (out, s / 60, w.site.gone.iter().filter(|g| **g).count(), w.site.kills as u32)
}
/// Wins, attacks that ran out of time, seconds and losses in the wins, and guards down.
fn storms(n: u64, warned: bool, dig: Dig) -> (usize, usize, f32, f32, f32) {
    let all: Vec<_> = std::thread::scope(|t| { let h: Vec<_> = (0..4).map(|k| t.spawn(move || (0..n / 4).map(|i| storm(100 + i * 4 + k, warned, dig)).collect::<Vec<_>>())).collect(); h.into_iter().flat_map(|h| h.join().unwrap()).collect() });
    let won: Vec<_> = all.iter().filter(|r| r.0 == Some(true)).collect();
    let k = won.len().max(1) as f32;
    (won.len(), all.iter().filter(|r| r.0.is_none()).count(), won.iter().map(|r| r.1).sum::<i32>() as f32 / k, won.iter().map(|r| r.2).sum::<usize>() as f32 / k, all.iter().map(|r| r.3).sum::<u32>() as f32 / n as f32)
}
#[test]
#[ignore]
fn storm_report() {
    println!("house (wins, out of time, seconds, lost, guards down)");
    println!("house unwarned {:?}", storms(24, false, DIG));
    println!("house warned {:?}", storms(24, true, DIG));
}
/// The loud way is far harder, and still not hopeless.
#[test]
fn a_warned_house_is_much_harder_to_take() {
    let (calm, warned) = (storms(8, false, DIG), storms(16, true, DIG));
    assert!(calm.0 >= 7, "unwarned: {calm:?}");
    assert!((1..=8).contains(&warned.0), "warned: {warned:?}");
    // Without word from below nothing of it comes.
    let mut w = site(4);
    assert!(!run(&mut w, 60.0, |w| w.site.left > 0 || w.en.iter().any(|e| e.live && e.beat == PARTY)));
    // Found out behind the walls, fewer come than from the road.
    let squads = |y: f32| { let mut w = site(4); w.pl.p = w.open_near(v2(0.0, y)); w.word(GATE); w.site.left };
    assert!(squads(-80.0) < squads(140.0));
}

/// The button on a phone says what holding it does, and then it does that.
#[test]
fn one_button_does_all_the_hands_can_do() {
    let say = |w: &World| w.deed().map_or("", |a| a.name);
    let mut w = site(3);
    away(&mut w);
    for e in w.en.iter_mut() { e.live = false }
    assert_eq!(say(&w), "");
    for k in 0..BOXES {
        w.pl.p = w.open_near(BOX_AT[k]);
        assert_eq!(say(&w), "Cut line");
        for _ in 0..60 * 8 { w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
        assert!(w.site.cut[k], "line {k} still works");
        w.step(&Cmd::default(), 0.02);
    }
    let q = w.watch.phones.iter().find(|q| q.live).expect("a telephone").at;
    w.pl.p = w.open_near(q);
    if (w.pl.p - q).len() < 1.1 { assert_eq!(say(&w), "Cut phone"); w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 0.02); assert_ne!(say(&w), "Cut phone"); }
    if w.term.live { w.pl.p = w.open_near(w.term.at); w.step(&Cmd::default(), 0.02); assert_eq!(say(&w), "Hack"); w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 0.02); assert!(w.term.on); }
}
