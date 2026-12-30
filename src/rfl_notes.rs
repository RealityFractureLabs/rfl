// Alternate captions on existing finds. The position, art index and save bit
// still belong to the parent find. Nothing here consumes a simulation tick.
use super::Place;

pub(crate) type Caption = (&'static str, &'static str, &'static str);

const TERMINAL: &[Caption] = &[
    ("Lab book", "Reality Fracture Laser", "Test 01. The pencil line on the wall continues across the sky."), // 01
    ("Work order", "Rift Formation Laser", "Please send a second ruler. Both ends of this one now read zero."), // 03
    ("Lab receipt", "Relativistic Flux Laser", "Delivered Monday. Signed for last Thursday by the same driver."), // 08
    ("Letterhead", "Reality Fracture Laboratory", "All six floors deny ordering the seventh lift button."), // 11
    ("Test 12", "Reality Feedback Loop", "A voice on the tape says to stop recording. It is mine. I did."), // 12
    ("Night log", "Rift Frequency Lock", "At 03:17 the tuning fork stopped. The windows kept humming."), // 13
    ("Survey map", "Reality Fault Line", "The surveyor drew the boundary through his own kitchen table."), // 15
    ("Visitor log", "Restricted Fusion Laboratory", "One badge came back warm. Its owner is still waiting at reception."), // 16
    ("Floor plan", "Rift Field Laboratory", "The evacuation arrows point to a stairwell we took out in May."), // 17
    ("Microscope", "Recursive Fractal Lab", "At maximum magnification I can see our building. My light is on."), // 18
    ("Staff pass", "Research Facility Lambda", "The photograph is yours. The date is thirty years ago."), // 20
    ("Return slip", "Return From Limbo", "My dog knew me. My key still worked. Another me had fed him."), // 31
    ("Duty board", "Reinforcements From Limbo", "The relief squad knew our names. They wanted their boots back."), // 32
    ("Photo back", "Return From Light", "We stood very still for the picture. One shadow waved."), // 33
    ("Service tag", "Resurrection Feedback Loop", "The heart monitor kept my rhythm for a week after I went home."), // 34
    ("Case notes", "Repeating Fatal Loop", "Take the left stair this time. Underneath, in your hand: I did."), // 35
    ("Thread reel", "Recursive Fate Loop", "I tied a knot for every trip back. The whole reel is knots."), // 36
    ("Lab book", "Reality Failure Loop", "Test 01. The pencil line on the sky continues across the wall."), // 37
    ("Lift panel", "Reality Fracture Level", "Between floors 14 and 15, the lift stops for a breath of sea air."), // 38
    ("Library card", "Return For Life", "Every book is due on your birthday. One is already in your pocket."), // 40
    ("Exit sign", "Run For Light", "The arrows went dark one by one. The last one pointed at my torch."), // 49
    ("Mirror note", "Refuse False Light", "I covered the lamp with my coat. The reflection stayed bright."), // 50
];

const RANGE: &[Caption] = &[
    ("Target 8", "Reflected Fusion Laser", "Front of target clean. Scorch marks on the back of the firing line."), // 06
    ("Range log", "Remote Firing Laser", "Somebody in the next valley just scored a ten. We closed an hour ago."), // 10
    ("Score sheet", "Rogue Fighter League", "First prize was a week off. Nobody has won since they told us."), // 29
    ("Helmet rim", "Run. Fight. Live.", "Three words scratched into the paint. The last one twice as deep."), // 41
    ("Charity bib", "Run For Life", "Number 15. There's a bullet hole through the sponsor's logo."), // 42
    ("Locker door", "Run. Fire. Loot.", "A fourth word has been scrubbed off. The soap is still here."), // 43
    ("Ear defenders", "Reload. Fire. Laugh.", "The instructor drew a smile on the inside of each ear cup."), // 44
    ("Chalk drill", "Run. Flank. Live.", "The chalk line curves round the dummy and heads for the canteen."), // 45
    ("Leave pass", "Ready. Fire. Leave.", "Ready for your leave? Catch the last bus right before close."), // 46
    ("Sewn label", "Resist. Fight. Live.", "Hand washed a hundred times. The blood is gone. The ink held."), // 48
];

const COMPOUND: &[Caption] = &[
    ("Gatehouse", "Restricted Facility Lockdown", "Last shift out, leave a lamp on. We count the windows from the hill."), // 21
    ("Duty log", "Red Flag Lockdown", "The flag went up at noon. No wind. It pointed straight down the well."), // 22
    ("Postcard", "Remote Forward Location", "Dear Mum, I can see the house from here. Please take the washing in."), // 23
    ("Field radio", "Right Flank Lost", "We still have the map. Who took the whole hill?"), // 24
    ("Dispatch", "Reinforcement Failure Log", "Five seats on the truck. Six sets of wet boots in the back."), // 25
    ("Sleeve patch", "Renegade Freedom Legion", "Under the stitching is the same badge in the other side's colours."), // 26
    ("Stencil", "Rebel Forces Liberation", "Someone added a question mark. Someone else painted over just the dot."), // 27
    ("Muster roll", "Resistance Front Legion", "Every name is in a different hand. Every signature is the same."), // 28
    ("Packing list", "Resistance Field Logistics", "Five bedrolls. One kettle. A doorbell with forty metres of wire."), // 30
    ("Recruitment poster", "Recruit. Fight. Liberate.", "Somebody cut out the soldier's face. You can see the hill through it."), // 47
];

const WORKSHOP: &[Caption] = &[
    ("Repair tag", "Reset From Last", "The reset button has two sets of prints."), // 39
    ("Tuning slip", "Resonant Frequency Laser", "Tuned by ear. Please find a new pianist."), // 04
    ("Lens case", "Radiation Focused Laser", "The dust has burned its own little stars."), // 05
    ("Bench log", "Recursive Feedback Laser", "Echo still firing. Lunch postponed."), // 07
    ("Test tag", "Rapid Fire Laser", "One squeeze. Three holes. One apology."), // 02
    ("Filter tin", "Red Frequency Laser", "Lens 5. The red one. They are all red."), // 09
    ("Optics", "Resonant Field Lens", "Count the reflections. We ordered two."), // 14
    ("Dial plate", "Resonance Field Limiter", "Pencilled in: Personal Skill Limiter."), // 19
];

// One page per visit. Page zero retains the original catalogue caption.
// The bench uses the currently selected arm. No timer or input hook.
pub(crate) fn pick(place: Place, key: u32) -> Option<Caption> {
    let pages = match place {
        Place::Terminal => TERMINAL,
        Place::Range => RANGE,
        Place::Compound => COMPOUND,
        Place::Workshop => WORKSHOP,
        Place::Nowhere | Place::RangeHut => return None,
    };
    let slot = key as usize % (pages.len() + 1);
    slot.checked_sub(1).map(|i| pages[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fifty_different_captions_without_new_save_slots() {
        let mut heads = std::collections::BTreeSet::new();
        for (place, count) in [(Place::Terminal, 22u32), (Place::Range, 10),
                               (Place::Compound, 10), (Place::Workshop, 8)] {
            assert_eq!(pick(place, 0), None);
            for key in 1..=count {
                let (label, head, body) = pick(place, key).unwrap();
                assert!(heads.insert(head));
                assert!(label.is_ascii() && head.is_ascii() && body.is_ascii());
                assert!(head.len() < 32 && body.len() < 100);
                assert_eq!(pick(place, key), pick(place, key + count + 1));
            }
            assert_eq!(pick(place, count + 1), None);
        }
        assert_eq!(heads.len(), 50);
        assert!(pick(Place::RangeHut, 1).is_none());
        assert!(pick(Place::Nowhere, 1).is_none());
        assert_eq!(pick(Place::Workshop, crate::sim::LASER_GUN as u32).unwrap().1, "Rapid Fire Laser");
    }
}
