//! Sunbird's released Android loader, from the site its installers use. curl
//! ships with Windows 10, macOS and most Linux systems.

use std::collections::HashMap;

use misstep::{
   OptionExt,
   ResultExt,
   ensure,
};
use serde::Deserialize;
use sha2::{
   Digest as _,
   Sha256,
};

use crate::command;

/// What this fork builds (`quest/updates.sh`), then Sunbird's own site. An app
/// updates from the one its loader came from.
const FORK: [&str; 2] = [
   "https://raw.githubusercontent.com/RetroTheNoobie/SunbirdVR/quest-updates/",
   // The repository's first name.
   "https://raw.githubusercontent.com/RetroTheNoobie/sunbird/quest-updates/",
];
const SUNBIRD: &str = "https://assets.sunbird.tools/";
const LOADER: &str = "libphoenix-android-arm64.so";
const PROBE: &str = "libshadowhook_nothing-arm64.so";

#[derive(Deserialize)]
struct Version {
   loader:      String,
   loader_crcs: HashMap<String, u32>,
}

/// The splits a Quest needs. It takes any density, and the app has its texts in
/// English when a language split is missing.
const SPLITS: [&str; 4] = ["base", "config.arm64_v8a", "config.xxhdpi", "config.en"];
/// The certificate Discord signs its Android app with, as in `discord.yml`.
const DISCORD: [u8; 32] = [
   0x3C, 0x39, 0xD2, 0x3C, 0xF9, 0x36, 0x78, 0x49, 0xA5, 0xC6, 0x99, 0x39, 0x56, 0x47, 0xFE, 0x0E,
   0x5B, 0xFE, 0xA5, 0xA1, 0xF1, 0xF4, 0x0D, 0x8C, 0x71, 0x7D, 0xDC, 0x70, 0xF8, 0xBF, 0xA1, 0x13,
];
/// Small enough for a progress bar to move on a slow line.
const PIECE: usize = 16 << 20;

#[derive(Deserialize)]
struct Builds {
   android: Android,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Android {
   version_code: u32,
   version_name: String,
   url:          String,
   splits:       HashMap<String, Split>,
}

#[derive(Deserialize)]
struct Split {
   sha256: String,
   size:   usize,
}

pub fn get(site: &str, path: &str) -> misstep::Result<Vec<u8>> {
   fetch(site, path, &[])
}

fn fetch(site: &str, path: &str, more: &[&str]) -> misstep::Result<Vec<u8>> {
   let output = command("curl")
      .args([
         "--fail",
         "--location",
         "--silent",
         "--show-error",
         "--proto",
         "=https",
         "--connect-timeout",
         "20",
         "--retry",
         "3",
      ])
      .args(more)
      .arg(format!("{site}{path}"))
      .output()
      .context("curl did not start. Install curl and try again")?;
   ensure!(
      output.status.success(),
      "downloading {path}: {}",
      String::from_utf8_lossy(&output.stderr).trim()
   );
   Ok(output.stdout)
}

/// `path` from the first site that has it, and that site.
fn first(path: &str) -> misstep::Result<(&'static str, Vec<u8>)> {
   for site in FORK {
      if let Ok(bytes) = get(site, path) {
         return Ok((site, bytes));
      }
   }
   Ok((SUNBIRD, get(SUNBIRD, path)?))
}

/// The loader and its probe, the loader checked against the site's list.
pub fn runtime(say: &mut dyn FnMut(&str)) -> misstep::Result<(Vec<u8>, Vec<u8>)> {
   say("Downloading Sunbird's Android runtime...");
   let (site, version) = first("version.json")?;
   if site == SUNBIRD {
      say("note: this fork has no build yet, so the app will update from Sunbird itself");
   }
   let version = serde_json::from_slice::<Version>(&version)
      .context("Sunbird's version list is not readable")?;
   let expected = *version
      .loader_crcs
      .get(LOADER)
      .context("Sunbird's site lists no arm64 Android loader")?;
   let loader = get(site, &format!("plugins/{LOADER}"))?;
   ensure!(
      crc32fast::hash(&loader) == expected,
      "the downloaded Sunbird runtime is damaged, try again"
   );
   say(&format!("  Sunbird {}", version.loader));
   Ok((loader, get(site, &format!("plugins/{PROBE}"))?))
}

/// The Discord build Sunbird was last tested on, from the mirror its own site
/// and updater use. Only files that Sunbird listed and Discord signed pass.
pub fn discord(say: &mut dyn FnMut(&str)) -> misstep::Result<Vec<Vec<u8>>> {
   let (_, builds) = first("discord.json")?;
   let Builds { android } = serde_json::from_slice(&builds)
      .context("Sunbird's list of Discord builds is not readable")?;
   let splits = SPLITS
      .iter()
      .map(|&name| Some((name, android.splits.get(name)?)))
      .collect::<Option<Vec<_>>>()
      .context("Sunbird's list of Discord builds lacks a file a Quest needs")?;
   let total = splits.iter().map(|(_, split)| split.size).sum::<usize>() / 1_000_000;
   say(&format!(
      "Downloading Discord {} ({total} MB)...",
      android.version_name
   ));
   let mut done = 0;
   splits
      .into_iter()
      .map(|(name, split)| {
         let mut apk = Vec::new();
         while apk.len() < split.size {
            let end = split.size.min(apk.len() + PIECE) - 1;
            let range = format!("{}-{end}", apk.len());
            let piece = fetch(&android.url, name, &["--range", &range])?;
            ensure!(
               piece.len() == end + 1 - apk.len(),
               "the Discord download was cut short, try again"
            );
            done += piece.len();
            apk.extend(piece);
            say(&format!("  {} of {total} MB", done / 1_000_000));
         }
         let hash = Sha256::digest(&apk)
            .iter()
            .fold(String::new(), |hash, byte| hash + &format!("{byte:02x}"));
         ensure!(
            hash == split.sha256 && patcher::signed_by(&apk, &DISCORD)?,
            "the downloaded Discord is not the one Discord signed, so it was not used"
         );
         Ok(apk)
      })
      .collect()
}

/// Says when this Discord is not the Android build Sunbird was last tested on.
pub fn warn_untested(version_code: u32, say: &mut dyn FnMut(&str)) {
   let builds =
      get(SUNBIRD, "discord.json").and_then(|bytes| Ok(serde_json::from_slice::<Builds>(&bytes)?));
   match builds {
      Ok(Builds { android }) if android.version_code != version_code => {
         say(&format!(
            "note: Sunbird was last tested on Android Discord {} ({}). This one is \
             {version_code}, so some patches may be off.",
            android.version_name, android.version_code
         ));
      },
      Ok(_) => {},
      Err(error) => {
         say(&format!(
            "note: could not check which Discord Sunbird was tested on: {error}"
         ));
      },
   }
}
