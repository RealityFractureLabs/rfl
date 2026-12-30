// Sides: who fights whom, and that nobody hurts the wrong ones.
use crate::hunt::FIGHT;
use crate::math::*;
use crate::side::*;
use crate::sim::*;

/// An open field with the player in a corner, out of it all.
fn field(seed: u64) -> Box<World> {
    let mut w = Box::new(World::new());
    w.reset(seed);
    w.start_range();
    // Neither targets nor the garrison come back.
    (w.range.wait, w.range.calm, w.range.away) = ([1e9; crate::range::TARGETS.len()], -1e9, -1e9);
    for c in w.cover.iter_mut() { c.live = false }
    for e in w.en.iter_mut() { e.live = false }
    for m in w.mates.iter_mut() { m.live = false }
    for b in w.barrels.iter_mut() { (b.p, b.fuse) = (v2(17.0, 19.0), -1.0) }
    w.rebuild_grid();
    w.god = true;
    w.pl.p = w.open_near(v2(-w.hw + 2.0, w.hh - 2.0));
    w
}
fn put(w: &mut World, kind: u8, p: V2, side: u8) -> u16 {
    let p = w.open_near(p);
    assert!(w.spawn(kind, false, Some(p)));
    let id = w.next_id.wrapping_sub(1);
    let i = w.by_id(id).unwrap();
    w.en[i].spawn = 0.0;
    if w.en[i].side != side { w.join(i, side) }
    id
}
fn run(w: &mut World, s: f32, mut done: impl FnMut(&World) -> bool) -> bool {
    for _ in 0..(s * 60.0) as i32 { if done(w) { return true } w.step(&Cmd { manual: true, ..Cmd::default() }, 1.0 / 60.0) }
    done(w)
}
fn left(w: &World, side: u8) -> usize { w.en.iter().filter(|e| e.live && e.side == side).count() }

#[test]
fn soldiers_fight_beasts_only_when_there_is_a_feud() {
    let mut fell = 0;
    for seed in 0..6 {
        for feud in [false, true] {
            let mut w = field(seed);
            if feud { w.set_feud(BASE_SIDE, BEYOND, true) }
            for k in 0..4 { put(&mut w, DRIFTER, v2(8.0 + k as f32 * 1.5, -4.0), BASE_SIDE); put(&mut w, HOUND, v2(8.0 + k as f32 * 1.5, 4.0), BEYOND); }
            let over = run(&mut w, if feud { 25.0 } else { 5.0 }, |w| left(w, BASE_SIDE) == 0 || left(w, BEYOND) == 0);
            if feud { assert!(over || left(&w, BASE_SIDE) + left(&w, BEYOND) < 8, "seed {seed}: nobody fell"); fell += over as i32 } else { assert_eq!(left(&w, BASE_SIDE), 4, "seed {seed}") }
        }
    }
    assert!(fell >= 4, "only {fell} fights were fought out");
}
#[test]
fn a_soldier_on_our_side_fights_for_us_and_spares_us() {
    let mut won = 0;
    for seed in 0..6 {
        let mut w = field(seed);
        w.god = false;
        w.pl.p = w.open_near(v2(6.0, 0.0));
        let hp = w.pl.hp;
        for k in 0..3 { put(&mut w, GUARD, v2(8.0, k as f32 * 2.0 - 2.0), TEAM_SIDE); }
        // Friends alone: nothing to fear, and nothing to aim at.
        run(&mut w, 8.0, |_| false);
        assert!(w.pl.hp == hp && left(&w, TEAM_SIDE) == 3 && w.alarm().0 == 0 && w.threat().is_none());
        assert!(w.en.iter().filter(|e| e.live).all(|e| !e.foe && (e.p - w.pl.p).len() < 12.0), "they should stay with the player");
        w.god = true;
        put(&mut w, DRIFTER, v2(-3.0, 1.0), BASE_SIDE);
        won += run(&mut w, 25.0, |w| left(w, BASE_SIDE) == 0) as i32;
    }
    assert!(won >= 5, "won {won} of 6");
}
#[test]
fn our_rounds_pass_friends_and_a_truce_holds() {
    let mut w = field(1);
    w.pl.p = w.open_near(v2(-9.0, -6.0));
    let id = put(&mut w, GUARD, v2(-5.0, -6.0), TEAM_SIDE);
    let hp = w.en[w.by_id(id).unwrap()].hp;
    for _ in 0..120 { w.step(&Cmd { gun: true, aim: v2(1.0, 0.0), manual: true, ..Cmd::default() }, 1.0 / 60.0) }
    assert_eq!(w.en[w.by_id(id).unwrap()].hp, hp, "{:?}", w.en.iter().filter(|e| e.live).map(|e| (e.kind, e.side, e.p, e.rival)).collect::<Vec<_>>());
    // Soldiers of the base stop fighting when there is peace, and start again.
    let mut w = field(2);
    w.pl.p = w.open_near(v2(-9.0, -6.0));
    let id = put(&mut w, DRIFTER, v2(-3.0, -6.0), BASE_SIDE);
    let i = w.by_id(id).unwrap();
    (w.en[i].info, w.en[i].last) = (0.0, w.pl.p);
    assert!(run(&mut w, 6.0, |w| w.orbs.iter().any(|o| o.live)));
    w.set_feud(TEAM_SIDE, BASE_SIDE, false);
    run(&mut w, 5.0, |_| false);
    assert!(!run(&mut w, 8.0, |w| w.orbs.iter().any(|o| o.live) || w.en[i].info < FIGHT));
    w.set_feud(TEAM_SIDE, BASE_SIDE, true);
    assert!(w.en[i].foe && run(&mut w, 30.0, |w| w.en[i].info < FIGHT));
}
