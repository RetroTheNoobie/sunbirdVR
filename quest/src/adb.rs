//! The few `adb` calls a sideload takes. It must be on `PATH`, and with several
//! devices plugged in it follows `ANDROID_SERIAL`.

use std::{
   env,
   ffi::OsStr,
   fs,
   path::Path,
   process::Command,
};

use misstep::{
   ResultExt,
   ensure,
};

const DISCORD: &str = "com.discord";
const THEME_ON_HEADSET: &str = "/sdcard/Download/quest-panel.theme.css";

fn adb(args: &[&OsStr]) -> misstep::Result<String> {
   let output = Command::new("adb").args(args).output().context(
      "adb did not start. Install Android's platform-tools and make sure `adb` runs in this \
       terminal (quest/README.md, step 2)",
   )?;
   let text = String::from_utf8_lossy(&output.stdout).into_owned();
   ensure!(
      output.status.success(),
      "adb: {}{}",
      text,
      String::from_utf8_lossy(&output.stderr).trim()
   );
   Ok(text)
}

/// The splits of the Discord installed on the device.
pub fn pull_discord() -> misstep::Result<Vec<Vec<u8>>> {
   let listed = adb(&["shell", "pm", "path", DISCORD].map(OsStr::new))
      .context("the plugged-in device has no Discord installed, or did not allow USB debugging")?;
   let paths = paths(&listed);
   ensure!(
      !paths.is_empty(),
      "the plugged-in device has no Discord installed"
   );
   let dir = env::temp_dir().join(format!("sunbird-quest-{}", std::process::id()));
   fs::create_dir_all(&dir)?;
   let pulled = paths
      .iter()
      .enumerate()
      .map(|(index, path)| {
         println!(
            "Copying {} from the device...",
            path.rsplit('/').next().unwrap_or(path)
         );
         let local = dir.join(format!("{index}.apk"));
         adb(&[OsStr::new("pull"), OsStr::new(path), local.as_os_str()])?;
         Ok(fs::read(&local)?)
      })
      .collect();
   let _ = fs::remove_dir_all(&dir);
   pulled
}

fn paths(listed: &str) -> Vec<&str> {
   listed
      .lines()
      .filter_map(|line| line.trim().strip_prefix("package:"))
      .collect()
}

/// Installs `apk` over an earlier one, keeping its login, and leaves `theme`
/// in the headset's Download folder for Sunbird's Themes page to import.
pub fn install(apk: &Path, theme: &str) -> misstep::Result<()> {
   ensure!(
      apk.is_file(),
      "{} does not exist, run build first",
      apk.display()
   );
   let model = adb(&["shell", "getprop", "ro.product.model"].map(OsStr::new))?;
   println!("Installing on {}, this takes a minute...", model.trim());
   adb(&[OsStr::new("install"), OsStr::new("-r"), apk.as_os_str()])?;

   let local = env::temp_dir().join(format!("quest-panel-{}.theme.css", std::process::id()));
   fs::write(&local, theme)?;
   let pushed = adb(&[
      OsStr::new("push"),
      local.as_os_str(),
      OsStr::new(THEME_ON_HEADSET),
   ]);
   let _ = fs::remove_file(&local);
   pushed?;
   println!("Done. In the headset, open the app library and pick Unknown Sources to find it.");
   println!("The Quest Panel theme is in the headset's Download folder.");
   Ok(())
}

#[cfg(test)]
mod tests {
   use super::paths;

   #[test]
   fn reads_split_paths_from_windows_and_unix_adb() {
      let listed = "package:/data/app/~~a==/com.discord-b==/base.apk\r\npackage:/data/app/~~a==/\
                    com.discord-b==/split_config.arm64_v8a.apk\n\n";
      assert_eq!(paths(listed), [
         "/data/app/~~a==/com.discord-b==/base.apk",
         "/data/app/~~a==/com.discord-b==/split_config.arm64_v8a.apk",
      ]);
      assert_eq!(paths("error: no devices"), [""; 0]);
   }
}
