// The gate mission: the ways through it, and what the swarm does.
use crate::math::*;
use crate::mate::*;
use crate::side::*;
use crate::sim::*;
use crate::stand::*;
use crate::story;
use crate::swarm::*;
use crate::team::FIRST_TEAM;

fn begin(seed: u64) -> Box<World> {
    let mut w = Box::new(World::new());
    w.reset(seed);
    w.deadly = true;
    w.start_stand(FIRST_TEAM);
    for _ in 0..30 { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0 }
    w
}
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.0) as i32 { w.step(&Cmd { power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 } }
/// Finds out two things and calls them.
fn befriend(w: &mut World) {
    w.god = true;
    for k in 0..2 { w.pl.p = CLUE_AT[k]; assert_eq!(w.handy(), H_CLUE + k as u8); w.handled(H_CLUE + k as u8) }
    w.handled(H_RADIO);
    w.answer(0);
    assert_eq!(w.stand.talk, 2, "they listen to whoever knows");
    w.answer(0);
}

#[test]
fn everything_can_be_reached() {
    for seed in 1..6 {
        let mut w = begin(seed);
        w.map_walls();
        w.map_steps();
        for p in [RADIO_AT, BENCH_AT, CLUE_AT[0], CLUE_AT[1], CLUE_AT[2], CLUE_AT[3], v2(0.0, -37.0)] {
            let near = (-2..=2).any(|y| (-2..=2).any(|x| { let q = p + v2(x as f32 * 0.7, y as f32 * 0.7); (q - p).len() < 1.6 && w.grid[World::cell(q)] < 60000 }));
            assert!(near, "seed {seed}: no way to {} {}", p.x, p.y);
        }
        w.map_flow();
        for p in HOLES.iter().chain([&PORTAL_AT]) { assert!(w.swarm.flow.iter().all(|f| f[World::cell(*p)] < 250), "seed {seed}: no way from {} {}", p.x, p.y) }
    }
}
#[test]
fn nobody_listens_without_a_clue() {
    let mut w = begin(3);
    w.handled(H_RADIO);
    w.answer(0);
    assert_eq!(w.stand.talk, 1);
    w.answer(1);
    w.answer(0);
    assert_eq!(w.stand.talk, 3);
    w.answer(1);
    assert!(w.stand.talk == 0 && !w.stand.peace && w.stand.act == ATTACK);
}
#[test]
fn peace_brings_the_soldiers_over() {
    let mut w = begin(4);
    befriend(&mut w);
    assert!(w.stand.peace && w.stand.act == PREPARE);
    let n = w.en.iter().filter(|e| e.live && e.side == TEAM_SIDE).count();
    assert!(n >= 14, "{n} of them");
    assert!(!w.en.iter().any(|e| e.live && e.foe));
    let hp = w.mates.iter().map(|m| m.hp).sum::<i32>();
    run(&mut w, 12.0);
    assert!(w.mates.iter().map(|m| m.hp).sum::<i32>() == hp && w.en.iter().filter(|e| e.live).count() >= n);
}
#[test]
fn the_portal_bursts_for_whoever_fights_through() {
    let mut w = begin(5);
    w.god = true;
    w.pl.p = PORTAL_AT + v2(0.0, 2.0);
    assert_eq!(w.handy(), H_CHARGE);
    for _ in 0..500 { w.step(&Cmd { power: 1.0, knife: true, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0; if w.stand.act == PREPARE { break } }
    assert!(w.stand.act == PREPARE && !w.stand.peace && w.stand.t > RULES.rush - 1.0);
}
#[test]
fn the_swarm_eats_its_way_to_the_machine() {
    let mut w = begin(6);
    w.god = true;
    w.pl.p = v2(0.0, 55.0);
    for e in w.en.iter_mut() { e.live = false }
    for m in w.mates.iter_mut() { m.live = false }
    w.stand.squads = 0;
    (w.stand.act, w.stand.t) = (SWARM, 0.0);
    for _ in 0..90 { w.step(&Cmd::default(), 0.5); w.ev_n = 0; for _ in 0..4 { w.step(&Cmd::default(), 0.1) } if w.site.lost { break } }
    assert!(w.site.lost, "engine {} after {} s, {} there", w.stand.engine, w.stand.t, w.swarm.n);
}
#[test]
fn barricades_hold_for_a_while() {
    let mut w = begin(7);
    w.god = true;
    for e in w.en.iter_mut() { e.live = false }
    w.stand.squads = 0;
    w.stand.act = PREPARE;
    w.stand.t = 99.0;
    w.stand.parts = 40;
    w.pl.p = v2(0.0, -12.0);
    assert!(w.build(J_OWN_WALL, v2(3.0, -14.0), v2(0.0, -1.0)));
    assert_eq!(w.stand.parts, 40 - WALL_COST);
    assert!(!w.build(J_OWN_WALL, v2(3.0, -14.0), v2(0.0, -1.0)), "not two in one place");
    assert!(w.build(J_OWN_GUN, v2(-3.0, -11.0), v2(0.0, -1.0)));
    let i = w.cover.iter().position(|c| c.live && c.hp == WALL_HP).unwrap();
    for k in 0..12 { w.swarm.add(v2(2.5 + 0.1 * k as f32, -15.2), SMALL, 0.1 * k as f32) }
    w.mates[MAX_MATES].live = false;
    w.pl.p = v2(3.0, -9.0);
    run(&mut w, 1.5);
    assert!(w.cover[i].hp < WALL_HP, "they gnaw at it");
}
#[test]
fn shots_blasts_and_guns_kill_them() {
    let mut w = begin(8);
    for e in w.en.iter_mut() { e.live = false }
    for m in w.mates.iter_mut() { m.live = false }
    w.stand.squads = 0;
    w.god = true;
    w.pl.p = v2(0.0, -9.0);
    for k in 0..80 { w.swarm.add(v2(-4.0 + 0.1 * k as f32, -30.0), SMALL, 0.02 * k as f32) }
    w.step(&Cmd::default(), 0.02);
    w.blast(0.0, v2(0.0, -30.0), 0.2, 1.0, 60.0, OWN_PLAYER);
    w.step(&Cmd::default(), 0.02);
    assert!(w.swarm.n < 80 && w.swarm.n > 0, "{} left", w.swarm.n);
    w.stand.parts = 20;
    let left = w.swarm.n;
    assert!(w.build(J_OWN_GUN, v2(0.0, -12.0), v2(0.0, -1.0)));
    run(&mut w, 5.0);
    assert!(w.swarm.n + 5 < left, "{} of {left} left", w.swarm.n);
}
#[test]
fn the_texts_fit_the_steps() {
    for s in &story::TALK { for (_, needs, to) in s.answers { assert!(needs < 2 && ((to as usize) < story::TALK.len() || (100..103).contains(&to))) } }
}

#[test]
fn what_is_built_counts() {
    use crate::forge::*;
    let mut w = begin(9);
    let k = w.pl.weapon;
    assert_eq!((MOD0.dmg(), MOD0.gap(), MOD0.mag(), MOD0.grip(), MOD0.loud()), (1.0, 1.0, 1.0, 1.0, 1.0));
    let m = Mod { lv: [3, 2, 1, 0], core: STORM };
    assert_eq!(Mod::read(m.word()), m);
    assert!(m.word() < 1 << 11);
    let _ = k;
    let was = w.cap_of(RIFLE);
    w.mods[RIFLE] = m;
    assert!(w.cap_of(RIFLE) > was);
    // A record that is broken gives no core that does not exist.
    assert_eq!(Mod::read(7 << 8).core, PLAIN);
    // They stay when the next mission starts.
    w.reset(4);
    assert_eq!(w.mods[RIFLE], m);
}
#[test]
fn a_needle_goes_through_and_a_storm_jumps() {
    use crate::forge::*;
    for (core, least) in [(PLAIN, 1), (NEEDLE, 3), (STORM, 3)] {
        let mut w = begin(12);
        for e in w.en.iter_mut() { e.live = false }
        for m in w.mates.iter_mut() { m.live = false }
        w.stand.squads = 0;
        w.god = true;
        w.pl.p = v2(0.0, -20.0);
        w.pl.own = 0x3ff;
        (w.pl.weapon, w.pl.mag) = (MAGNUM, 6);
        w.mods[MAGNUM].core = core;
        w.portal.p = v2(300.0, 300.0);
        for k in 0..3 { assert!(w.spawn(DRIFTER, false, Some(v2(0.0, -26.0 - 1.3 * k as f32)))) }
        for e in w.en.iter_mut() { e.spawn = 0.0; e.hp = 200.0; e.max_hp = 200.0; e.stun = 9.0 }
        for t in 0..40 { w.step(&Cmd { power: 1.0, gun: t < 3, aim: v2(0.0, -1.0), ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
        let hurt = 3 - w.en.iter().filter(|e| e.live && e.hp >= 199.0).count();
        assert!(hurt >= least && (core != PLAIN || hurt == 1), "core {core}: {hurt}");
    }
}
#[test]
fn the_dog_keeps_up_and_bites() {
    let mut w = Box::new(World::new());
    w.reset(11);
    w.dog_lv = 1;
    w.start_stand(FIRST_TEAM);
    w.god = true;
    let i = w.by_id(w.dog).expect("a dog");
    assert!(w.en[i].side == TEAM_SIDE);
    for e in w.en.iter_mut().filter(|e| e.kind != HOUND) { e.live = false }
    w.stand.squads = 0;
    // It has the whole of the woods to come.
    w.pl.p = v2(0.0, 36.0);
    run(&mut w, 26.0);
    assert!((w.en[i].p - w.pl.p).len() < 3.0, "{} m off", (w.en[i].p - w.pl.p).len());
    let p = w.pl.p;
    for k in 0..6 { w.swarm.add(p + v2(3.0, k as f32 * 0.3), SMALL, 0.1) }
    for m in w.mates.iter_mut() { m.live = false }
    run(&mut w, 5.0);
    assert!(w.swarm.n < 6, "none bitten");
}

/// Somebody who stays by the machine, shoots at the nearest and steps back
/// from whatever comes close.
fn bot(w: &World) -> Cmd {
    let me = w.pl.p;
    let mut c = Cmd { power: 1.0, ..Cmd::default() };
    let mut go = v2(0.0, -8.5) - me;
    if go.len() < 2.0 { go = V2::ZERO }
    if let Some(k) = w.nearest_bug(me, 15.0, None) {
        let d = w.swarm.bugs[k].p - me;
        c.aim = d.norm().rot(((w.t * 3.0).sin()) * 0.05);
        c.gun = true;
        if d.len() < 3.5 { go = (d.norm() * -1.0).rot(0.7); c.knife = d.len() < 1.0 }
        if d.len() > 5.0 && (w.t as i32) % 5 == 0 { c.lob = Some(me + d) }
    }
    for e in w.en.iter().filter(|e| e.live && e.foe && (e.p - me).len() < 12.0) { c.aim = (e.p - me).norm(); c.gun = w.los(me, e.p, 0.9, 0.1) }
    c.mv = go.norm();
    if go == V2::ZERO { c.mv = go }
    c
}
#[test]
#[ignore]
fn attack_report() {
    for crept in [true, false] { for seed in 1..9 {
        let mut w = begin(seed * 7);
        // One who got through the woods unheard, or one who runs straight at everything.
        if crept { w.pl.p = v2(0.0, 28.0); for k in 0..MAX_MATES { w.mates[k].p = w.open_near(v2(k as f32 * 1.5 - 3.0, 31.5)) } for e in w.en.iter_mut() { if e.p.y > 31.0 { e.live = false } } }
        // Reactions of a third of a second and a loose aim, as in the balance report.
        let (mut n, mut past, mut noise) = (0, [Cmd::default(); 21], Rng::new(seed));
        while w.stand.act == ATTACK && !w.site.lost && n < 60 * 400 { n += 1; past.copy_within(0..20, 1); past[0] = w.autopilot(1.0); let mut c = past[20]; if !past[0].gun && !c.gun { c.mv = past[0].mv } c.aim = c.aim.rot(noise.range(-0.25, 0.25)); if (w.pl.p - PORTAL_AT).len() < 2.8 { c.knife = true; c.mv = V2::ZERO } if n % 600 == 0 { c.job = J_FOLLOW; c.who = u8::MAX; c.order = Some(w.pl.p) } w.step(&c, 1.0 / 60.0); w.ev_n = 0 }
        println!("only attack crept {crept} seed {seed}: lost {} act {} after {} s, at y {:.0}, squads left {}, kills {}, mates {} parts {}", w.site.lost, w.stand.act, n / 60, w.pl.p.y, w.stand.squads, w.site.kills, w.mates[..MAX_MATES].iter().filter(|m| m.live && m.down <= 0.0).count(), w.stand.parts);
    } }
}
/// How the mission goes for a simulated player: `cargo test gate_report -- --ignored`.
#[test]
#[ignore]
fn gate_report() {
    for peace in [true, false] { for seed in 1..5 {
        let mut w = begin(seed * 11);
        if peace { befriend(&mut w); w.god = false } else { w.god = true; w.pl.p = PORTAL_AT + v2(0.0, 3.0); w.handled(H_CHARGE); w.step(&Cmd::default(), 0.1); w.god = false; for e in w.en.iter_mut() { if e.p.y > 0.0 { e.live = false } } }
        w.pl.p = v2(0.0, -8.0);
        for k in 0..MAX_MATES { let p = w.open_near(v2(k as f32 * 3.0 - 4.5, -9.0)); w.mates[k].p = p; w.mates[k].post = p; w.mates[k].hold = true; w.mates[k].watch = v2(p.x, -30.0) }
        // Builds what a player would.
        w.stand.parts = 48;
        for (j, x, y) in [(J_OWN_WALL, -2.0, -14.0), (J_OWN_GUN, -5.0, -9.0), (J_OWN_GUN, 5.0, -9.0), (J_OWN_WALL, 0.0, -14.0), (J_OWN_WALL, 2.0, -14.0), (J_OWN_GUN, -2.0, -10.0), (J_OWN_GUN, 2.0, -10.0), (J_OWN_GUN, 0.0, 1.0), (J_OWN_GUN, 4.0, 1.0), (J_OWN_GUN, -4.0, 1.0)] { let me = w.pl.p; w.pl.p = v2(x, y - 1.5); let d = crate::works::heading(w.plan_dir(j, v2(x, y))); w.build(j, v2(x, y), d); w.pl.p = me }
        let (mut most, mut n) = (0, 0);
        while !w.site.won && !w.site.lost && n < 60 * 330 { n += 1; let c = bot(&w); w.step(&c, 1.0 / 60.0); w.ev_n = 0; most = most.max(w.swarm.n); }
        println!("only peace {peace} seed {seed}: won {} t {:.0} engine {:.0} killed {} most {most} soldiers {} mates {}", w.site.won, w.stand.t, w.stand.engine, w.stand.killed, w.en.iter().filter(|e| e.live && e.side != BEYOND).count(), w.mates[..MAX_MATES].iter().filter(|m| m.live && m.down <= 0.0).count());
    } }
}
#[test]
#[ignore]
fn gate_map() {
    let mut w = begin(1);
    w.map_walls(); w.map_steps();
    for y in -57..151 { let l: String = (-26..27).map(|x| { let q = v2(x as f32, y as f32); let c = World::cell(q); if CLUE_AT.iter().chain([&RADIO_AT, &BENCH_AT]).any(|k| (*k - q).len() < 0.7) { '?' } else if w.cover.iter().any(|k| k.live && k.door() && (k.p - q).len() < 0.8) { 'D' } else if w.wall[c] { '#' } else if w.grid[c] == u16::MAX { '!' } else { '.' } }).collect(); println!("map {y:4} {l}"); }
}

#[test]
fn a_lost_swarm_can_be_tried_again() {
    for peace in [true, false] {
        let mut w = begin(5);
        w.hold_again(FIRST_TEAM, peace, 33);
        assert!(w.stand.act == PREPARE && w.stand.peace == peace && w.stand.parts == 33);
        assert_eq!(w.en.iter().filter(|e| e.live && e.foe).count(), 0, "somebody still fights the team");
        assert_eq!(w.en.iter().any(|e| e.live && human(e.kind)), peace);
        w.god = true;
        for _ in 0..60 * 100 { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; if w.stand.act == SWARM { break } }
        assert_eq!(w.stand.act, SWARM);
    }
}
#[test]
fn friends_build_and_dress_wounds() {
    let mut w = begin(4);
    befriend(&mut w);
    w.god = false;
    w.pl.p = w.open_near(v2(0.0, -4.0));
    (w.pl.max_hp, w.pl.hp) = (4, 1);
    let walls = |w: &World| w.cover.iter().filter(|c| c.live && c.surf == Surf::Crate && c.hp > 20).count();
    let (before, parts) = (walls(&w), w.stand.parts);
    let mut spoke = false;
    for _ in 0..60 * 80 { w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; spoke |= w.says.iter().any(|s| s.2 > 0.0 && s.1 >= crate::allies::SAY_ALLY) }
    assert!(walls(&w) >= before + 5, "only {} barricades", walls(&w) - before);
    assert_eq!(w.stand.parts, parts, "they used the player's parts");
    assert!(w.pl.hp >= 3, "nobody dressed the wound");
    assert!(spoke);
    assert_eq!(crate::story::ALLIES.len(), crate::allies::ALLY_SAYS as usize);
}

#[test]
fn the_button_names_what_is_there() {
    let say = |w: &World| w.deed().map_or("", |a| a.name);
    let mut w = begin(6);
    for e in w.en.iter_mut() { e.live = false }
    for m in w.mates.iter_mut() { m.live = false }
    (w.stand.squads, w.god) = (0, true);
    for (p, name) in [(CLUE_AT[0], "Look"), (BENCH_AT, "Workshop")] { w.pl.p = w.open_near(p); assert_eq!(say(&w), name) }
    // A gun that stands there is turned to where the player looks.
    w.stand.parts = 20;
    w.pl.p = v2(0.0, -12.0);
    assert!(w.build(J_OWN_GUN, v2(0.0, -13.0), v2(0.0, -1.0)));
    assert_eq!(say(&w), "Turn");
    w.pl.face = v2(1.0, 0.0);
    for _ in 0..40 { w.step(&Cmd { knife: true, aim: v2(1.0, 0.0), power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    let m = w.mates[MAX_MATES];
    assert!((m.watch - m.p).norm().x > 0.9, "it still looks {:?}", (m.watch - m.p).norm());
    // A barricade that was gnawed at can be mended for a part.
    assert!(w.build(J_OWN_WALL, v2(5.0, -12.0), v2(0.0, -1.0)));
    let i = w.cover.iter().position(|c| c.live && c.made && c.hp == WALL_HP).unwrap();
    w.cover[i].hp = 10;
    w.pl.p = v2(5.0, -11.0);
    assert_eq!(say(&w), "Mend");
    let parts = w.stand.parts;
    for _ in 0..70 { w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    assert!(w.cover[i].hp > 10 && w.stand.parts < parts);
}

// ---- the way up ------------------------------------------------------------
fn alone(w: &mut World) { for m in w.mates.iter_mut() { m.live = false } for e in w.en.iter_mut() { if e.beat != crate::woods::BUNKER { e.live = false } } }
#[test]
fn the_woods_can_be_crossed_and_nobody_sees_the_start() {
    use crate::woods::*;
    for seed in 1..6 {
        let mut w = begin(seed);
        w.map_walls();
        w.map_steps();
        for p in [WOOD_BOXES[0], WOOD_BOXES[1], WAY_IN, BUNKERS[0], BUNKERS[1], w.watch.phones[0].at] {
            let near = (-2..=2).any(|y| (-2..=2).any(|x| { let q = p + v2(x as f32 * 0.7, y as f32 * 0.7); (q - p).len() < 1.6 && w.grid[World::cell(q)] < 60000 }));
            assert!(near, "seed {seed}: no way to {p:?}");
        }
        assert_eq!(w.en.iter().filter(|e| e.live && e.beat == BUNKER).count(), 2);
        run(&mut w, 20.0);
        assert!(!w.site.knows && w.en.iter().all(|e| !e.live || e.info > 5.0), "seed {seed}: found at once");
    }
}
#[test]
fn a_bunker_is_hard_to_hit_and_wakes_up() {
    use crate::woods::*;
    // Rounds at the slit, from outside and from behind.
    let mut w = begin(3);
    alone(&mut w);
    let i = w.en.iter().position(|e| e.live).unwrap();
    let e = w.en[i];
    let out = (0..1000).filter(|_| !w.in_slit(&e, e.p + v2(1.0, 9.0))).count();
    let back = (0..1000).filter(|_| !w.in_slit(&e, e.p - v2(0.0, 2.0))).count();
    assert!((100..200).contains(&out) && back == 1000, "{out} {back}");
    // What they fire at somebody in the open, before the base knows and after.
    let mut fired = [0, 0];
    for k in 0..2 {
        let mut w = begin(4);
        alone(&mut w);
        w.god = true;
        w.stand.squads = 0;
        w.site.cut[1] = true;
        w.site.knows = k == 1;
        w.pl.p = v2(-11.0, 53.0);
        for _ in 0..60 * 12 { w.pl.p = v2(-11.0, 53.0); w.pl.manual = true; w.step(&Cmd::default(), 1.0 / 60.0); fired[k] += w.ev[..w.ev_n].iter().filter(|e| e.k == EV_SPIT).count(); w.ev_n = 0 }
        assert_eq!(w.site.knows, k == 1, "a cut line carries nothing");
        assert!(w.en.iter().filter(|e| e.live && e.beat == BUNKER).all(|e| (e.p - e.post.unwrap()).len() < 0.8));
    }
    assert!(fired[0] > 25 && fired[1] > fired[0] * 3 / 2, "{fired:?}");
    // With the line whole they telephone.
    let mut w = begin(4);
    alone(&mut w);
    w.god = true;
    for _ in 0..60 * 12 { w.pl.p = v2(-11.0, 53.0); w.pl.manual = true; w.step(&Cmd::default(), 1.0 / 60.0); w.ev_n = 0; if w.site.knows { break } }
    assert!(w.site.knows);
    assert!(w.en.iter().filter(|e| e.live && e.beat == crate::site::PARTY).count() >= 3, "nobody comes");
}
#[test]
fn whoever_gets_in_unheard_meets_half_of_them() {
    for knows in [false, true] {
        let mut w = begin(5);
        w.god = true;
        alone(&mut w);
        for e in w.en.iter_mut() { e.live = false }
        w.site.knows = knows;
        w.pl.p = v2(0.0, 29.0);
        run(&mut w, 0.2);
        assert_eq!(w.stand.squads, if knows { RULES.squads } else { RULES.squads / 2 });
    }
    // A box is cut by hand here as well, and a fence.
    let mut w = begin(6);
    alone(&mut w);
    w.pl.p = w.open_near(crate::woods::WOOD_BOXES[0]);
    assert_eq!(w.handy(), 1);
    for _ in 0..360 { w.step(&Cmd { knife: true, power: 1.0, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0 }
    assert!(w.site.cut[0] && !w.line(0) && w.line(1));
}
#[test]
fn nobody_just_runs_past_the_bunkers() {
    // Down the middle of the road at a run, with nobody else about.
    // Or low and slow along the edge of the woods, in the dark.
    let mut hit = [0, 0, 0];
    for (k, knows) in [false, true, false].into_iter().enumerate() { for seed in 0..24 {
        let mut w = begin(seed + 1);
        alone(&mut w);
        w.stand.squads = 0;
        w.site.knows = knows;
        (w.pl.hp, w.pl.max_hp) = (20, 20);
        // Not with the sword out: that one steps aside.
        w.pl.weapon = PISTOL;
        let slow = k == 2;
        w.pl.p = v2(0.0, 72.0);
        for _ in 0..60 * if slow { 24 } else { 9 } { if slow { w.pl.stance = 1 } w.step(&Cmd { mv: v2(0.0, -1.0), sprint: !slow, manual: true, ..Cmd::default() }, 1.0 / 60.0); w.ev_n = 0; if w.pl.p.y < 40.0 { break } }
        hit[k] += 20 - w.pl.hp;
    } }
    println!("bunker hits {hit:?} in 24 runs each");
    assert!(hit[1] >= 36 && hit[1] >= hit[0] && hit[2] * 2 < hit[0], "hits in 24 runs each: {hit:?}");
}
#[test]
fn close_beside_a_rock_you_still_see() {
    let mut w = begin(1);
    let rocks: Vec<Cover> = w.cover.iter().filter(|c| c.live && c.round && c.surf == Surf::Rock && c.h > CHEST).copied().collect();
    assert!(rocks.len() >= 9);
    let (mut spots, mut blind, mut stuck) = (0, 0, 0);
    for r in &rocks { for k in 0..48 {
        let out = from_angle(k as f32 * std::f32::consts::TAU / 48.0);
        let p = r.p + out * (r.hx + 0.36);
        // Only where somebody fits, by the shape that stops who walks.
        if p.x.abs() > w.hw - 1.0 || w.cover.iter().any(|c| c.live && if c.round { (p - c.p).len() < c.hx + 0.35 } else { (p.x - c.p.x).abs() < c.hx + 0.35 && (p.y - c.p.y).abs() < c.hy + 0.35 }) { continue }
        spots += 1;
        w.pl.p = p;
        w.map_sight();
        if w.seen.iter().filter(|s| **s).count() < 40 { blind += 1 }
        // And can be shot at from outside, but not through the rock.
        if !w.los(p, p + out * 0.8, CHEST, 0.1) { stuck += 1 }
        assert!(!w.los(p, r.p - out * (r.hx + 1.0), CHEST, 0.0));
    } }
    println!("{spots} spots, {blind} blind, {stuck} stuck");
    assert!(spots > 100 && blind == 0 && stuck == 0, "{spots} spots, {blind} blind, {stuck} stuck");
}
#[test]
fn it_is_dark_before_the_gate_and_the_lights_give_you_away() {
    let mut w = begin(4);
    alone(&mut w);
    w.god = true;
    (w.stand.squads, w.site.cut[1]) = (0, true);
    // In the beam of a searchlight somebody standing is plain to see, beside it hardly.
    let (mut lit, mut dark) = (0.0f32, 1.0f32);
    for _ in 0..60 * 14 {
        w.pl.p = v2(-11.0, 60.5);
        (w.pl.manual, w.pl.quiet) = (true, 9.0);
        w.step(&Cmd::default(), 1.0 / 60.0);
        w.ev_n = 0;
        let l = w.light_at(w.pl.p);
        (lit, dark) = (lit.max(l), dark.min(l));
    }
    assert!(lit > 0.35 && dark < 0.1, "from {dark} to {lit}");
    // Shot out, it stays dark.
    for k in 0..2 { w.hit_glass(World::glass_at(k)) }
    assert!(w.en.iter().all(|e| w.beam_of(e).is_none()));
    // Low is harder to see, flat much harder, and a tree helps.
    let mut w = begin(4);
    alone(&mut w);
    w.pl.quiet = 9.0;
    let tree = w.cover.iter().find(|c| c.live && c.surf == Surf::Tree && c.p.y > 105.0 && w.leafy(c.p + v2(0.7, 0.0))).unwrap().p;
    let show = |w: &mut World, p: V2, s: u8| { w.pl.p = p; w.pl.stance = s; w.site_exposed() };
    let open = v2(0.0, 134.0);
    let (up, low, flat) = (show(&mut w, open, 0), show(&mut w, open, 1), show(&mut w, open, 2));
    assert!(low < up * 0.8 && flat < up * 0.4, "{up} {low} {flat}");
    assert!(show(&mut w, tree + v2(0.7, 0.0), 0) < show(&mut w, open, 0));
}
#[test]
fn a_patrol_in_the_deep_woods_runs_for_the_telephone() {
    let mut called = 0;
    for seed in 1..5 {
        let mut w = begin(seed);
        for m in w.mates.iter_mut() { m.live = false }
        for e in w.en.iter_mut() { if e.beat != 7 { e.live = false } }
        assert_eq!(w.en.iter().filter(|e| e.live).count(), 2);
        assert_eq!(w.en.iter().filter(|e| w.beam_of(e).is_some()).count(), 1, "one of them has the lantern");
        w.god = true;
        w.stand.squads = 0;
        for i in 0..60 * 70 {
            // Seen once, then gone.
            if i < 240 { let e = *w.en.iter().find(|e| e.live).unwrap(); w.pl.p = w.open_near(e.p + from_angle(e.face) * 4.0) } else { w.pl.p = v2(-22.0, 146.0) }
            w.step(&Cmd::default(), 1.0 / 60.0);
            w.ev_n = 0;
            if w.site.knows { called += 1; break }
        }
    }
    assert!(called >= 3, "the base heard of it {called} times in 4");
}
#[test]
fn the_bunkers_burn_down_the_trees_somebody_hides_behind() {
    let (mut felled, mut fires) = (0, 0);
    for seed in 1..5 {
        let mut w = begin(seed);
        alone(&mut w);
        w.god = true;
        (w.stand.squads, w.site.knows) = (0, true);
        let trees = |w: &World| w.cover.iter().filter(|c| c.live && c.surf == Surf::Tree).count();
        let was = trees(&w);
        let at = w.open_near(v2(-14.0, 61.0));
        for _ in 0..60 * 45 {
            w.pl.p = at;
            for e in w.en.iter_mut().filter(|e| e.live) { (e.info, e.last) = (3.0, at) }
            w.step(&Cmd::default(), 1.0 / 60.0);
            w.ev_n = 0;
            fires += w.fires.iter().any(|f| f.t > 0.0) as i32;
        }
        felled += was - trees(&w);
    }
    assert!(felled >= 8 && fires > 600, "{felled} trees, {fires}");
}
