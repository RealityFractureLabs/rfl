// How things look, and nothing about what they do: colours by the part they
// play, sizes of type, see-through values and the shape of controls. New looks
// are made here and with pictures (`art.rs`); behaviour lives where it is used.

// ---- colours, 0xRRGGBB, by role ---------------------------------------------
/// The one colour that says "this one": first buttons, headings, health.
pub const ACCENT: u32 = 0x76e8b3;
/// Ink on the accent colour.
pub const ON_ACCENT: u32 = 0x0b1a16;
/// Worth having, or to be noticed.
pub const GOLD: u32 = 0xffdf79;
/// Something is wrong.
pub const ALARM: u32 = 0xff8093;
pub const TEXT: u32 = 0xe7eff5;
pub const SOFT: u32 = 0xb9c8d6;
pub const FAINT: u32 = 0x93a5b6;
/// Behind a whole screen, behind a panel, a control, and a control pointed at.
pub const SCRIM: u32 = 0x080d15;
pub const PANEL: u32 = 0x0b1220;
pub const CONTROL: u32 = 0x22304a;
pub const CONTROL_LIT: u32 = 0x3c5273;

// ---- the title ---------------------------------------------------------------
pub const NAME: &str = "RFL";
pub const EDITION: &str = "Alpha 01";
/// Said in the corner for as long as the title has no picture.
pub const PENDING: &str = "title art pending";

// ---- the menu round a soldier --------------------------------------------------
/// CSS pixels on a screen 720 high; `hover.rs` scales them all together.
pub struct MenuLook {
    pub row: (f32, f32), pub step: f32,
    /// From the soldier to the rows.
    pub gap: f32,
    pub type_size: f32, pub icon: f32,
    pub back: (u32, f32), pub lit: (u32, f32),
    pub ink: (u32, f32), pub ink_lit: (u32, f32),
    /// How far rows slide out from behind the soldier, and lean to the pointer.
    pub slide: f32, pub lean: f32,
}
pub const MENU: MenuLook = MenuLook { row: (134.0, 29.0), step: 34.0, gap: 48.0, type_size: 13.5, icon: 18.0, back: (0x101a2a, 0.65), lit: (0x2f8a6c, 0.85), ink: (0xd5e2ec, 0.9), ink_lit: (0xffffff, 1.0), slide: 14.0, lean: 6.0 };

// ---- something to read ---------------------------------------------------------
pub struct CardLook { pub wide: f32, pub pad: f32, pub back: (u32, f32), pub edge: u32, pub label: (u32, f32), pub head: (u32, f32), pub body: (u32, f32), pub clock: (u32, f32) }
pub const CARD: CardLook = CardLook { wide: 330.0, pad: 14.0, back: (0x121619, 0.88), edge: 0x98d5e0, label: (0x98d5e0, 11.5), head: (0xf2f5f1, 17.0), body: (0xc9d2d0, 13.5), clock: (0xe7c68b, 24.0) };
