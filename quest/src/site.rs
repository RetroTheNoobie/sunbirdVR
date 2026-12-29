//! Sunbird's released Android loader, from the site its installers use. curl
//! ships with Windows 10, macOS and most Linux systems.

use std::collections::HashMap;

use misstep::{
   OptionExt,
   ResultExt,
   ensure,
};
use serde::Deserialize;

use crate::command;

/// What this fork builds (`quest/updates.sh`), then Sunbird's own site. An app
/// updates from the one its loader came from.
const FORK: &str = "https://raw.githubusercontent.com/RetroTheNoobie/SunbirdVR/quest-updates/";
const SUNBIRD: &str = "https://assets.sunbird.tools/";
const LOADER: &str = "libphoenix-android-arm64.so";
const PROBE: &str = "libshadowhook_nothing-arm64.so";

#[derive(Deserialize)]
struct Version {
   loader:      String,
   loader_crcs: HashMap<String, u32>,
}

#[derive(Deserialize)]
struct Builds {
   android: Android,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Android {
   version_code: u32,
   version_name: String,
}

pub fn get(site: &str, path: &str) -> misstep::Result<Vec<u8>> {
   let output = command("curl")
      .args([
         "--fail",
         "--location",
         "--silent",
         "--show-error",
         "--proto",
         "=https",
      ])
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

/// The loader and its probe, the loader checked against the site's list.
pub fn runtime(say: &mut dyn FnMut(&str)) -> misstep::Result<(Vec<u8>, Vec<u8>)> {
   say("Downloading Sunbird's Android runtime...");
   let (site, version) = if let Ok(version) = get(FORK, "version.json") {
      (FORK, version)
   } else {
      say("note: this fork has no build yet, so the app will update from Sunbird itself");
      (SUNBIRD, get(SUNBIRD, "version.json")?)
   };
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
