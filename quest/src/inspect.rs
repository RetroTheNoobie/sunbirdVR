//! What kind of app a set of Discord splits is, which also settles for the
//! user's own copy what Discord has not published about its Quest app.

use std::fmt;

use memchr::memmem;
use misstep::{
   OptionExt,
   ResultExt,
};
use patcher::{
   manifest::{
      Info,
      Window,
   },
   zip,
};

/// The class that picks Phoenix at launch. The library alone says little, since
/// Flutter apps have a `libapp.so` too.
const LAUNCHER: &[u8] = b"Lcom/discord/phoenix_launch/PhoenixLaunch;";
const ENGINES: [(&str, &str); 5] = [
   ("libreactnative.so", "React Native"),
   ("libhermes.so", "React Native's Hermes engine"),
   ("libunity.so", "Unity"),
   ("libUnreal.so", "Unreal"),
   ("libopenxr_loader.so", "OpenXR (immersive VR)"),
];

pub struct Inspection {
   package:          String,
   version_name:     String,
   pub version_code: u32,
   window:           Window,
   pub phoenix:      bool,
   pub arm64:        bool,
   engines:          Vec<&'static str>,
}

impl Inspection {
   pub fn of(apks: &[Vec<u8>]) -> misstep::Result<Self> {
      let mut base = None;
      let mut names = Vec::new();
      let mut launcher = false;
      for apk in apks {
         let records = zip::read(apk).context("one of the files is not an APK")?;
         // Every split has a manifest, and only the base has code.
         if records.iter().any(|record| record.name == "classes.dex") {
            base = Some((patcher::manifest_info(apk)?, patcher::window(apk)?));
         }
         for record in records {
            if patcher::is_dex(&record.name) {
               launcher |= memmem::find(&record.entry(apk).data()?, LAUNCHER).is_some();
            }
            names.push(record.name);
         }
      }
      let (
         Info {
            package,
            version_code,
            version_name,
            ..
         },
         window,
      ) = base.context("Discord's base.apk is missing from these files")?;
      let has = |library: &str| {
         names
            .iter()
            .any(|name| name.starts_with("lib/") && name.ends_with(&format!("/{library}")))
      };
      Ok(Self {
         package,
         version_name,
         version_code,
         window,
         phoenix: launcher && patcher::has_guest(&names.iter().map(String::as_str)),
         arm64: names.iter().any(|name| name.starts_with("lib/arm64-v8a/")),
         engines: ENGINES
            .into_iter()
            .filter(|(library, _)| has(library))
            .map(|(_, engine)| engine)
            .collect(),
      })
   }
}

impl fmt::Display for Inspection {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      let yes = |yes| if yes { "yes" } else { "no" };
      writeln!(out, "app:            {}", self.package)?;
      writeln!(
         out,
         "version:        {} ({})",
         self.version_name, self.version_code
      )?;
      writeln!(
         out,
         "made for Quest: {}",
         self
            .window
            .devices
            .as_deref()
            .unwrap_or("no, an ordinary Android app")
      )?;
      writeln!(
         out,
         "runs as:        {}",
         if self.window.immersive {
            "immersive VR"
         } else {
            "a flat window"
         }
      )?;
      writeln!(out, "Phoenix inside: {}", yes(self.phoenix))?;
      writeln!(out, "arm64 (Quest):  {}", yes(self.arm64))?;
      if !self.engines.is_empty() {
         writeln!(out, "also contains:  {}", self.engines.join(", "))?;
      }
      Ok(())
   }
}
