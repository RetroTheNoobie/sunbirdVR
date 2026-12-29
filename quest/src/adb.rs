//! The few `adb` calls a sideload takes.

use std::{
   env,
   ffi::OsStr,
   fs,
   path::{
      Component,
      Path,
      PathBuf,
   },
};

use misstep::{
   ResultExt,
   ensure,
};
use patcher::zip;

use crate::{
   command,
   site,
};

const DISCORD: &str = "com.discord";
const THEME: &str = include_str!("../themes/quest-panel.theme.css");
const THEME_ON_HEADSET: &str = "/sdcard/Download/quest-panel.theme.css";
/// Google's own copy, since its terms let nobody else hand it out.
const TOOLS: &str = "https://dl.google.com/android/repository/";

/// `adb`, talking to one device. Without a serial it takes the only one there,
/// or the one `ANDROID_SERIAL` names.
pub struct Adb {
   program: PathBuf,
   serial:  Option<String>,
}

impl Default for Adb {
   fn default() -> Self {
      Self {
         program: PathBuf::from("adb"),
         serial:  None,
      }
   }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Device {
   serial:  String,
   allowed: bool,
   quest:   bool,
}

/// What is plugged in while waiting for the phone or the headset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sight {
   Nothing,
   /// Something that has not allowed USB debugging, so it won't say what it is.
   NotAllowed,
   /// Only the other one of the two.
   Other,
   Ready(String),
}

impl Sight {
   pub fn of(devices: &[Device], quest: bool) -> Self {
      let wanted = devices
         .iter()
         .find(|device| device.allowed && device.quest == quest);
      match wanted {
         Some(device) => Self::Ready(device.serial.clone()),
         None if devices.iter().any(|device| !device.allowed) => Self::NotAllowed,
         None if devices.is_empty() => Self::Nothing,
         None => Self::Other,
      }
   }
}

impl Adb {
   /// The `adb` this computer has, else Google's, unpacked into `dir`.
   pub fn find_or_download(dir: &Path) -> misstep::Result<Self> {
      let installed = Self::default();
      if installed.run(&["version"]).is_ok() {
         return Ok(installed);
      }
      let system = if cfg!(windows) {
         "windows"
      } else if cfg!(target_os = "macos") {
         "darwin"
      } else {
         "linux"
      };
      let archive = site::get(TOOLS, &format!("platform-tools-latest-{system}.zip"))?;
      for record in zip::read(&archive)? {
         let path = Path::new(&record.name);
         let inside = path
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
         ensure!(inside, "Google's adb download is damaged, try again");
         if record.name.ends_with('/') {
            continue;
         }
         let path = dir.join(path);
         if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
         }
         fs::write(&path, record.entry(&archive).data()?)?;
      }
      let program = dir
         .join("platform-tools")
         .join(format!("adb{}", env::consts::EXE_SUFFIX));
      #[cfg(unix)]
      {
         use std::os::unix::fs::PermissionsExt as _;
         fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
      }
      let downloaded = Self {
         program,
         serial: None,
      };
      downloaded.run(&["version"])?;
      Ok(downloaded)
   }

   #[must_use]
   pub fn on(&self, serial: String) -> Self {
      Self {
         program: self.program.clone(),
         serial:  Some(serial),
      }
   }

   fn run<A: AsRef<OsStr>>(&self, args: &[A]) -> misstep::Result<String> {
      let mut command = command(&self.program);
      if let Some(serial) = &self.serial {
         command.args(["-s", serial]);
      }
      let output = command.args(args).output().context(
         "adb did not start. Install Android's platform-tools (quest/README.md) and try again",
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

   pub fn devices(&self) -> misstep::Result<Vec<Device>> {
      Ok(devices(&self.run(&["devices", "-l"])?))
   }

   pub fn is_inside(&self, dir: &Path) -> bool {
      self.program.starts_with(dir)
   }

   /// Lets go of a downloaded `adb`, whose server otherwise keeps its files
   /// open.
   pub fn stop(&self) {
      let _ = self.run(&["kill-server"]);
   }

   /// The splits of the Discord installed on the device.
   pub fn pull_discord(&self, say: &mut dyn FnMut(&str)) -> misstep::Result<Vec<Vec<u8>>> {
      let listed = self.run(&["shell", "pm", "path", DISCORD]).context(
         "the plugged-in device has no Discord installed, or did not allow USB debugging",
      )?;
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
            say(&format!(
               "Copying {} from the device...",
               path.rsplit('/').next().unwrap_or(path)
            ));
            let local = dir.join(format!("{index}.apk"));
            self.run(&[OsStr::new("pull"), OsStr::new(path), local.as_os_str()])?;
            Ok(fs::read(&local)?)
         })
         .collect();
      let _ = fs::remove_dir_all(&dir);
      pulled
   }

   /// Installs `apk` over an earlier one, keeping its login, and leaves the
   /// Quest Panel theme in the headset's Download folder for Sunbird's Themes
   /// page to import.
   pub fn install(&self, apk: &Path, say: &mut dyn FnMut(&str)) -> misstep::Result<()> {
      ensure!(
         apk.is_file(),
         "{} does not exist, run build first",
         apk.display()
      );
      let model = self.run(&["shell", "getprop", "ro.product.model"])?;
      say(&format!(
         "Installing on {}, this takes a minute...",
         model.trim()
      ));
      self
         .run(&[OsStr::new("install"), OsStr::new("-r"), apk.as_os_str()])
         .map_err(|error| {
            let why = refusal(&format!("{error:?}"));
            error.context(why)
         })?;

      let local = env::temp_dir().join(format!("quest-panel-{}.theme.css", std::process::id()));
      fs::write(&local, THEME)?;
      let pushed = self.run(&[
         OsStr::new("push"),
         local.as_os_str(),
         OsStr::new(THEME_ON_HEADSET),
      ]);
      let _ = fs::remove_file(&local);
      pushed?;
      say("The Quest Panel theme is in the headset's Download folder.");
      Ok(())
   }

   pub fn open(&self, package: &str) -> misstep::Result<()> {
      let launcher = "android.intent.category.LAUNCHER";
      self.run(&["shell", "monkey", "-p", package, "-c", launcher, "1"])?;
      Ok(())
   }
}

/// Android's reason for not installing, in plain words.
fn refusal(output: &str) -> &'static str {
   if output.contains("INSUFFICIENT_STORAGE") {
      "the headset is out of space, remove something and try again"
   } else if output.contains("UPDATE_INCOMPATIBLE") {
      "the headset has another Sunbird with a different signature, remove that one first"
   } else {
      "the headset did not take the app"
   }
}

fn paths(listed: &str) -> Vec<&str> {
   listed
      .lines()
      .filter_map(|line| line.trim().strip_prefix("package:"))
      .collect()
}

/// `adb devices -l`: a serial, a state, then `key:value` words. The model is
/// there only once the device has allowed debugging.
fn devices(listed: &str) -> Vec<Device> {
   listed
      .lines()
      .filter(|line| !line.starts_with(['*', ' ']) && !line.starts_with("List of devices"))
      .filter_map(|line| {
         let (serial, rest) = line.trim().split_once(char::is_whitespace)?;
         let mut words = rest.split_whitespace();
         Some(Device {
            serial:  serial.to_owned(),
            allowed: words.next() == Some("device"),
            quest:   words.any(|word| word.starts_with("model:Quest")),
         })
      })
      .collect()
}

#[cfg(test)]
mod tests {
   use super::*;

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

   #[test]
   fn tells_the_phone_from_the_headset() {
      let quest = "2G0Y device usb:1-1 product:eureka model:Quest_3 device:eureka transport_id:1";
      let phone = "R5CT device usb:1-2 product:oriole model:Pixel_6 device:oriole transport_id:2";
      let locked = "R5CT unauthorized usb:1-2 transport_id:2";
      let see = |lines: &[&str], quest| {
         let listed = format!(
            "* daemon started successfully\r\nList of devices attached\r\n{}\r\n\r\n",
            lines.join("\r\n")
         );
         Sight::of(&devices(&listed), quest)
      };
      assert_eq!(see(&[], false), Sight::Nothing);
      assert_eq!(see(&[locked], false), Sight::NotAllowed);
      assert_eq!(see(&[phone, quest], false), Sight::Ready("R5CT".to_owned()));
      assert_eq!(see(&[phone, quest], true), Sight::Ready("2G0Y".to_owned()));
      assert_eq!(see(&[phone], true), Sight::Other);
      assert_eq!(see(&[quest, locked], false), Sight::NotAllowed);
   }
}
