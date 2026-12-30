// Everything the gate mission says, in one place, so that the story is easy to
// change. Nothing here decides anything: `stand` does, by number.

pub const MISSION: &str = "The gate";
pub const BRIEF: &str = "Their base guards a portal. Fight your way into the hall and put an end to it. They will not make it easy, and not everything there is what it looks like. Whatever comes after it, be ready to hold your ground.";

/// What can be found out, in the order of `stand::CLUE_AT`: what to look at,
/// what it is called, and what it says.
pub const CLUES: [(&str, &str, &str); 4] = [
    ("V: look closer", "A dead soldier", "He was dead before you came. Claws did this, not bullets. He fell facing the hall, not the road."),
    ("V: read", "A diary", "\"Nine nights now. We keep the gate shut and nobody outside believes us. If the machine stops, they all come through.\""),
    ("V: play it", "A recording", "\"Command, the attackers do not see us. Their helmets show them monsters. Please, somebody talk to them.\""),
    ("V: look closer", "On the table", "This is what the medics cut open. It is not a soldier, and it came from the portal."),
];

/// What the commander says, and up to three answers. An answer says what it
/// needs (0 nothing, 1 two clues), and where it leads: another step, `PEACE` or
/// `WAR`.
pub struct Step { pub says: &'static str, pub answers: [(&'static str, u8, u8); 3] }
pub const PEACE: u8 = 100;
pub const WAR: u8 = 101;
pub const TALK: [Step; 3] = [
    Step { says: "\"You have been killing my people all night. Why should I listen to you?\"", answers: [
        ("We know what you are holding shut.", 1, 1),
        ("Hold your fire and we hold ours.", 0, 2),
        ("Open the hall, or die in it.", 0, WAR),
    ] },
    Step { says: "\"Then you know that we are not opening it. We are the lid. It breaks tonight, with you or without you.\"", answers: [
        ("Then we hold it together.", 0, PEACE),
        ("Our helmets lied to us. Show us the way in.", 0, PEACE),
        ("That is your problem.", 0, WAR),
    ] },
    Step { says: "\"Words. Tell me what you have seen here, or get off my radio.\"", answers: [
        ("A dead man with claw marks. Your diary.", 1, 1),
        ("Nothing yet.", 0, WAR_LATER),
        ("Enough talk.", 0, WAR),
    ] },
];
/// They hang up, but can be called again.
pub const WAR_LATER: u8 = 102;

/// Lines in the middle of the screen. The place in the list is the number.
pub const LINES: [&str; 16] = [
    "",
    "Reach the portal in the hall",
    "They have a strong line here. Look around the yard for another way",
    "You know enough now. Their radio is in the house on the right",
    "Peace. They are with you. Your helmet shows them as they are",
    "They hang up. Come back when you know more",
    "No peace. Fight on to the portal",
    "The portal is breaking open!",
    "They are coming!",
    "They dig up in the woods! South side!",
    "Something big comes through",
    "The machine is under attack!",
    "The gate is shut",
    "The machine is lost",
    "Nobody is left to send. The hall stands open",
    "Your charge tears the portal open!",
];
/// What soldiers say once they are friends: eight for the first meeting, then
/// a barricade done, the swarm coming, the machine in danger, a wound dressed.
pub const ALLIES: [&str; 12] = [
    "You see us now. Good.", "I shot at you. I'm sorry.", "My brother was at the gate.", "We thought you were them.",
    "Stay near the machine.", "They hate the light.", "Nine nights. One more.", "They come through windows too.",
    "This side is shut!", "Here they come! Hold!", "The machine! Get them off it!", "Hold still. There.",
];
pub const ACTS: [&str; 4] = ["Break into the hall", "Prepare", "Hold the machine", "It is over"];
pub const WON: [&str; 2] = ["You held it alone, with half a base in ruins.", "You held it together."];
pub const LOST: [&str; 2] = ["The machine is gone and the gate stands open.", "Nobody is left to hold the line."];
