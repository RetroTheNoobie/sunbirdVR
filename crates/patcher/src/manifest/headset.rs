//! Makes Discord's phone manifest open as a tablet-sized window on Meta Quest.
//!
//! Horizon OS opens a phone app 400 x 640 dp unless its activities carry a
//! `<layout>`, and runs one that names no headset in
//! `com.oculus.supportedDevices` in compatibility mode.

use super::{
   ATTR_NAME,
   ATTR_VALUE,
   Element,
   NO_STRING,
   RES_STRING_POOL,
   RES_XML_END_ELEMENT,
   RES_XML_RESOURCE_MAP,
   RES_XML_START_ELEMENT,
   TYPE_BOOLEAN,
   TYPE_INT_DEC,
   TYPE_STRING,
   chunks,
   resource_map,
};
use crate::{
   Error,
   arsc::Pool,
   bytes::{
      Bytes,
      le32,
   },
};

const SUPPORTED_DEVICES: &str = "com.oculus.supportedDevices";
const DEVICES: &str = "quest2|questpro|quest3|quest3s";
/// Discord's own Quest app shows its tablet layout in a 4:3 window. Horizon OS
/// lets users resize from 320 x 500 dp to 1600 x 960 dp.
const WINDOW: [(u32, &str, u32); 4] = [
   // Android reads an element's attributes in ascending id order.
   (0x0101_013F, "minWidth", 360),
   (0x0101_0140, "minHeight", 500),
   (0x0101_04F4, "defaultWidth", 1024),
   (0x0101_04F5, "defaultHeight", 768),
];
const ATTR_SCREEN_ORIENTATION: u32 = 0x0101_001E;
const ATTR_CONFIG_CHANGES: u32 = 0x0101_001F;
const ATTR_RESIZEABLE: u32 = 0x0101_04F6;
const UNSPECIFIED: u32 = 0xFFFF_FFFF;
/// `keyboard|keyboardHidden|navigation`, which change as the user moves between
/// hands, controllers and a Bluetooth keyboard.
const INPUT_CHANGES: u32 = 0x10 | 0x20 | 0x40;
const TYPE_DIMENSION: u8 = 0x05;
const TYPE_INT_LAST: u8 = 0x1F;
const UNIT_DP: u32 = 1;

/// How an app's manifest says it runs on Quest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
   /// `com.oculus.supportedDevices`, which only a headset build has.
   pub devices:   Option<String>,
   /// An activity asks for VR, so the app is not only a flat window.
   pub immersive: bool,
}

pub fn read(source: &[u8]) -> Result<Window, Error> {
   let mut window = Window::default();
   Document::parse(source)?.elements(|_, element| {
      if element.is("meta-data") && element.names(SUPPORTED_DEVICES)? {
         for &attribute in &element.attributes {
            if element.resource(attribute)? == Some(ATTR_VALUE) {
               window.devices = element.value(attribute)?;
            }
         }
      }
      window.immersive |=
         element.is("category") && element.names("com.oculus.intent.category.VR")?;
      Ok(())
   })?;
   Ok(window)
}

/// Adds the headset list and every activity's window, and lifts fixed
/// orientations and sizes. A manifest that already names headsets stays as its
/// authors made it.
pub fn patch(source: &[u8]) -> Result<Vec<u8>, Error> {
   if read(source)?.devices.is_some() {
      return Ok(source.to_vec());
   }
   let document = Document::parse(source)?;
   let bytes = document.bytes;

   let mut namespace = None;
   let mut inserts = Vec::new();
   let mut edits = Vec::new();
   document.elements(|index, element| {
      for &attribute in &element.attributes {
         let id = element.resource(attribute)?;
         let kind = bytes.u8(attribute + 15)?;
         let value = bytes.u32(attribute + 16)?;
         let number = (TYPE_INT_DEC..=TYPE_INT_LAST).contains(&kind);
         let new = match id {
            Some(ATTR_NAME) => {
               namespace.get_or_insert(bytes.u32(attribute)?);
               continue;
            },
            Some(ATTR_RESIZEABLE) if kind == TYPE_BOOLEAN => u32::MAX,
            Some(ATTR_SCREEN_ORIENTATION) if number => UNSPECIFIED,
            Some(ATTR_CONFIG_CHANGES) if number => value | INPUT_CHANGES,
            _ => continue,
         };
         if element.is("activity") || element.is("application") {
            edits.push((attribute + 16, new));
         }
      }
      if element.is("application") {
         inserts.push((index, Insert::Devices));
      } else if element.is("activity") {
         inserts.push((index, Insert::Window));
      }
      Ok(())
   })?;
   let namespace = namespace.ok_or_else(|| Error::Manifest("no android:name".into()))?;
   if !inserts.iter().any(|(_, insert)| *insert == Insert::Window) {
      return Err(Error::Manifest("no activity to give a window".into()));
   }

   let mut names = Names {
      pool: Pool::parse(bytes.slice(document.pool.clone())?)?,
      ids:  document.resource_ids.clone(),
   };
   let name = names.attribute(ATTR_NAME, "name")?;
   let value = names.attribute(ATTR_VALUE, "value")?;
   let devices = [names.push(SUPPORTED_DEVICES)?, names.push(DEVICES)?];
   let devices = element(names.push("meta-data")?, namespace, &[
      (name, devices[0], TYPE_STRING, devices[0]),
      (value, devices[1], TYPE_STRING, devices[1]),
   ])?;
   let mut sizes = Vec::new();
   for (id, size, dp) in WINDOW {
      let size = names.attribute(id, size)?;
      sizes.push((size, NO_STRING, TYPE_DIMENSION, dp << 8 | UNIT_DP));
   }
   let window = element(names.push("layout")?, namespace, &sizes)?;

   let mut edited = source.to_vec();
   for (at, new) in edits {
      edited[at..at + 4].copy_from_slice(&new.to_le_bytes());
   }
   let mut out = bytes.slice(0..usize::from(bytes.u16(2)?))?.to_vec();
   for (index, chunk) in document.chunks.iter().enumerate() {
      match chunk.kind(bytes)? {
         RES_STRING_POOL => {
            out.extend(names.pool.build()?);
            out.extend(names.map()?);
         },
         RES_XML_RESOURCE_MAP => {},
         _ => out.extend_from_slice(&edited[chunk.at..chunk.at + chunk.size]),
      }
      match inserts.iter().find(|(at, _)| *at == index) {
         Some((_, Insert::Devices)) => out.extend_from_slice(&devices),
         Some((_, Insert::Window)) => out.extend_from_slice(&window),
         None => {},
      }
   }
   let total = le32(out.len())?;
   out[4..8].copy_from_slice(&total);
   Ok(out)
}

#[derive(PartialEq, Eq)]
enum Insert {
   Devices,
   Window,
}

struct Document<'a> {
   bytes:        Bytes<'a>,
   chunks:       Vec<super::Chunk>,
   pool:         std::ops::Range<usize>,
   resource_ids: Vec<u32>,
}

impl<'a> Document<'a> {
   fn parse(source: &'a [u8]) -> Result<Self, Error> {
      let bytes = Bytes(source);
      let chunks = chunks(bytes, source.len())?;
      let mut pool = None;
      let mut resource_ids = Vec::new();
      for chunk in &chunks {
         match chunk.kind(bytes)? {
            RES_STRING_POOL => pool = Some(chunk.at..chunk.at + chunk.size),
            RES_XML_RESOURCE_MAP => resource_ids = resource_map(bytes, *chunk)?,
            _ => {},
         }
      }
      Ok(Self {
         bytes,
         chunks,
         pool: pool.ok_or_else(|| Error::Manifest("manifest has no string pool".into()))?,
         resource_ids,
      })
   }

   /// Calls `visit` with each start element and its chunk's index.
   fn elements(
      &self,
      mut visit: impl FnMut(usize, &Element<'_>) -> Result<(), Error>,
   ) -> Result<(), Error> {
      let strings = Pool::parse(self.bytes.slice(self.pool.clone())?)?;
      for (index, chunk) in self.chunks.iter().enumerate() {
         if chunk.kind(self.bytes)? == RES_XML_START_ELEMENT {
            visit(
               index,
               &Element::parse(self.bytes, chunk.at, &strings, &self.resource_ids)?,
            )?;
         }
      }
      Ok(())
   }
}

/// The string pool and the resource ids of its first strings.
struct Names<'a> {
   pool: Pool<'a>,
   ids:  Vec<u32>,
}

impl Names<'_> {
   fn push(&mut self, string: &str) -> Result<u32, Error> {
      self.pool.push(string)?;
      u32::try_from(self.pool.raws.len() - 1).map_err(|_| Error::Overflow)
   }

   /// The string naming attribute `id`, added when the manifest lacks it. Ids
   /// go by string index, so the strings before a new one get id 0, none.
   fn attribute(&mut self, id: u32, name: &str) -> Result<u32, Error> {
      if let Some(at) = self.ids.iter().position(|&other| other == id) {
         return u32::try_from(at).map_err(|_| Error::Overflow);
      }
      let at = self.push(name)?;
      self.ids.resize(at as usize, 0);
      self.ids.push(id);
      Ok(at)
   }

   fn map(&self) -> Result<Vec<u8>, Error> {
      let mut out = RES_XML_RESOURCE_MAP.to_le_bytes().to_vec();
      out.extend(8u16.to_le_bytes());
      out.extend(le32(8 + 4 * self.ids.len())?);
      out.extend(self.ids.iter().flat_map(|id| id.to_le_bytes()));
      Ok(out)
   }
}

/// An element with no children: its start and end chunks. Attributes are the
/// string naming each, its raw string, its type and its value.
fn element(tag: u32, namespace: u32, attributes: &[(u32, u32, u8, u32)]) -> Result<Vec<u8>, Error> {
   let head = |kind: u16, size: usize| -> Result<Vec<u8>, Error> {
      let mut out = kind.to_le_bytes().to_vec();
      out.extend(16u16.to_le_bytes());
      out.extend(le32(size)?);
      // Line 1, no comment, no element namespace.
      for word in [1, NO_STRING, NO_STRING, tag] {
         out.extend(word.to_le_bytes());
      }
      Ok(out)
   };
   let mut out = head(RES_XML_START_ELEMENT, 36 + 20 * attributes.len())?;
   let count = u16::try_from(attributes.len()).map_err(|_| Error::Overflow)?;
   for half in [20, 20, count, 0, 0, 0] {
      out.extend(half.to_le_bytes());
   }
   for &(name, raw, kind, value) in attributes {
      for word in [namespace, name, raw] {
         out.extend(word.to_le_bytes());
      }
      out.extend([8, 0, 0, kind]);
      out.extend(value.to_le_bytes());
   }
   out.extend(head(RES_XML_END_ELEMENT, 24)?);
   Ok(out)
}

#[cfg(test)]
mod tests {
   use super::*;
   use crate::arsc::tests::pool;

   const ANDROID: &str = "http://schemas.android.com/apk/res/android";
   const PORTRAIT: u32 = 1;
   const SCREEN_SIZE: u32 = 0x400;

   /// `<application resizeableActivity="false">` around a portrait
   /// `<activity>`, then a provider, without the elements' end chunks.
   fn phone() -> Vec<u8> {
      let first = pool(&["name"]);
      let mut names = Names {
         pool: Pool::parse(&first).unwrap(),
         ids:  vec![ATTR_NAME],
      };
      let orientation = names
         .attribute(ATTR_SCREEN_ORIENTATION, "screenOrientation")
         .unwrap();
      let changes = names
         .attribute(ATTR_CONFIG_CHANGES, "configChanges")
         .unwrap();
      let resizeable = names
         .attribute(ATTR_RESIZEABLE, "resizeableActivity")
         .unwrap();
      let android = names.push(ANDROID).unwrap();
      let class = names.push("com.discord.main.MainActivity").unwrap();
      let mut open = |tag: &str, attributes: &[(u32, u32, u8, u32)]| {
         let tag = names.push(tag).unwrap();
         let mut chunks = element(tag, android, attributes).unwrap();
         chunks.truncate(chunks.len() - 24);
         chunks
      };
      let body = [
         open("application", &[(resizeable, NO_STRING, TYPE_BOOLEAN, 0)]),
         open("activity", &[
            (0, class, TYPE_STRING, class),
            (orientation, NO_STRING, TYPE_INT_DEC, PORTRAIT),
            (changes, NO_STRING, 0x11, SCREEN_SIZE),
         ]),
         open("provider", &[(
            orientation,
            NO_STRING,
            TYPE_INT_DEC,
            PORTRAIT,
         )]),
      ]
      .concat();
      let parts = [names.pool.build().unwrap(), names.map().unwrap(), body].concat();
      let size = le32(8 + parts.len()).unwrap();
      [&[3, 0, 8, 0], &size[..], &parts].concat()
   }

   /// Each element's tag and its attributes' ids and values.
   fn shape(source: &[u8]) -> Vec<(String, Vec<(u32, u32)>)> {
      let mut out = Vec::new();
      Document::parse(source)
         .unwrap()
         .elements(|_, element| {
            let attributes = element
               .attributes
               .iter()
               .map(|&at| {
                  let id = element.resource(at).unwrap().unwrap();
                  (id, element.bytes.u32(at + 16).unwrap())
               })
               .collect();
            out.push((element.tag.clone().unwrap(), attributes));
            Ok(())
         })
         .unwrap();
      out
   }

   #[test]
   fn a_phone_manifest_gains_a_window_and_loses_its_locks() {
      let phone = phone();
      assert_eq!(read(&phone).unwrap(), Window::default());
      let patched = patch(&phone).unwrap();
      assert_eq!(read(&patched).unwrap().devices.as_deref(), Some(DEVICES));

      let shape = shape(&patched);
      let tags = shape
         .iter()
         .map(|(tag, _)| tag.as_str())
         .collect::<Vec<_>>();
      assert_eq!(tags, [
         "application",
         "meta-data",
         "activity",
         "layout",
         "provider"
      ]);
      assert_eq!(shape[0].1, [(ATTR_RESIZEABLE, u32::MAX)]);
      assert_eq!(shape[2].1[1..], [
         (ATTR_SCREEN_ORIENTATION, UNSPECIFIED),
         (ATTR_CONFIG_CHANGES, SCREEN_SIZE | INPUT_CHANGES),
      ]);
      // 0x0004_0001 is what aapt2 writes for 1024dp.
      assert_eq!(shape[3].1, [
         (0x0101_013F, 360 << 8 | 1),
         (0x0101_0140, 500 << 8 | 1),
         (0x0101_04F4, 0x0004_0001),
         (0x0101_04F5, 768 << 8 | 1),
      ]);
      // Only activities lose their orientation.
      assert_eq!(shape[4].1, [(ATTR_SCREEN_ORIENTATION, PORTRAIT)]);
   }

   #[test]
   fn a_headset_manifest_stays_as_it_is() {
      let patched = patch(&phone()).unwrap();
      assert_eq!(patch(&patched).unwrap(), patched);
   }

   #[test]
   fn damaged_manifests_never_panic() {
      let phone = phone();
      for at in 0..phone.len() {
         let _ = patch(&phone[..at]);
         let mut flipped = phone.clone();
         flipped[at] ^= 0xFF;
         let _ = patch(&flipped);
      }
      assert!(patch(&phone[..phone.len() - 1]).is_err());
   }
}
