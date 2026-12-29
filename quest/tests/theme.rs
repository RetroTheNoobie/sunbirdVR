//! The Quest Panel theme painted into Phoenix mobile's color tables, held to
//! the limits Meta gives for headset displays.

use phoenix_themes::{
   Color,
   mobile::{
      Base,
      Confidence,
      LISTS,
      SlotMap,
      from_rgba,
   },
};

const THEME: &str = include_str!("../themes/quest-panel.theme.css");
const BACKGROUNDS: [&str; 5] = [
   "background_base_lowest",
   "background_base_lower",
   "background_base_low",
   "background_surface_high",
   "background_surface_highest",
];
const TEXTS: [&str; 6] = [
   "text_strong",
   "text_default",
   "text_subtle",
   "text_muted",
   "interactive_text_default",
   "interactive_text_active",
];

#[test]
fn stays_inside_the_headset_limits() {
   let theme = phoenix_themes::import::prepare("quest-panel.theme.css", THEME.as_bytes())
      .expect("Sunbird imports it");
   let slots = LISTS.last().expect("a list");
   let stock = Base::ALL.map(|base| {
      slots
         .iter()
         .map(|slot| {
            slot.stock[base.index()]
               .to_be_bytes()
               .map(|byte| f32::from(byte) / 255.0)
         })
         .collect::<Vec<_>>()
   });
   let anchors = slots
      .iter()
      .enumerate()
      .filter(|(_, slot)| slot.confidence == Confidence::Anchor)
      .map(|(at, slot)| (slot.name, at * 16))
      .collect::<Vec<_>>();
   let map = SlotMap::validate(slots.len(), &anchors, stock.each_ref().map(Vec::as_slice))
      .expect("the stock tables fit");
   let painted = map.paint(&[theme.spec]);
   let darkest = Color::rgb(0x1A, 0x1A, 0x1A).relative_luminance();
   let brightest = Color::rgb(0xDA, 0xDA, 0xDA).relative_luminance();
   for base in Base::ALL {
      let color =
         |name: &str| from_rgba(painted.tables[base.index()][map.slot_of(name).expect(name)]);
      for background in BACKGROUNDS.map(color) {
         assert!(
            background.relative_luminance() >= darkest - 0.0005,
            "{base:?} {}",
            background.to_hex()
         );
         for text in TEXTS.map(color) {
            assert!(text.relative_luminance() <= brightest, "{}", text.to_hex());
            assert!(
               text.contrast_ratio(background) >= 4.5,
               "{} on {}",
               text.to_hex(),
               background.to_hex()
            );
         }
      }
   }
}
