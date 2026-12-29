//! Patches the Discord a user already has into a Sunbird app for Meta Quest.
//! `main.rs` is the command line and `installer.rs` the window over it.

pub mod adb;
pub mod inspect;
pub mod setup;
pub mod site;

use std::{
   collections::BTreeMap,
   ffi::OsStr,
   fs,
   path::{
      Path,
      PathBuf,
   },
   process::Command,
};

use misstep::{
   OptionExt,
   ResultExt,
   bail,
   ensure,
};
use patcher::{
   Bundled,
   LOADER,
   Library,
   PackageName,
   Payload,
   Runtime,
   zip,
};

use crate::inspect::Inspection;

/// The probe `ShadowHook` maps, beside the loader in every Sunbird APK.
const PROBE: &str = "libshadowhook_nothing.so";

/// What to build, and where to put it.
#[derive(Debug, PartialEq, Eq)]
pub struct Options {
   pub out:     PathBuf,
   pub name:    String,
   pub package: String,
   pub plugins: Vec<PathBuf>,
   /// The user's own loader and probe, else the released ones.
   pub runtime: Option<(PathBuf, PathBuf)>,
}

impl Default for Options {
   fn default() -> Self {
      Self {
         out:     PathBuf::from("sunbird-quest.apk"),
         name:    "Sunbird".to_owned(),
         package: "com.discord.phoenix".to_owned(),
         plugins: Vec::new(),
         runtime: None,
      }
   }
}

/// `program`, without the console Windows opens for one a window starts.
fn command(program: impl AsRef<OsStr>) -> Command {
   #[cfg_attr(not(windows), expect(unused_mut, reason = "only Windows changes it"))]
   let mut command = Command::new(program);
   #[cfg(windows)]
   {
      use std::os::windows::process::CommandExt as _;
      const CREATE_NO_WINDOW: u32 = 0x0800_0000;
      command.creation_flags(CREATE_NO_WINDOW);
   }
   command
}

pub fn read(path: &Path) -> misstep::Result<Vec<u8>> {
   Ok(fs::read(path).with_context(|| format!("reading {}", path.display()))?)
}

/// A Discord shipped as one APK cut into the base and ABI splits the patcher
/// takes. Splits pass through as they are.
fn separate(apks: Vec<Vec<u8>>) -> misstep::Result<Vec<Vec<u8>>> {
   let mut out = Vec::with_capacity(apks.len() + 1);
   for apk in apks {
      let entries = zip::read(&apk)?
         .iter()
         .map(|record| record.entry(&apk))
         .collect::<Vec<_>>();
      let whole = entries.iter().any(|entry| entry.name == "classes.dex")
         && patcher::has_guest(&entries.iter().map(|entry| entry.name.as_str()));
      if !whole {
         drop(entries);
         out.push(apk);
         continue;
      }
      let (libraries, base) = entries
         .into_iter()
         .partition::<Vec<_>, _>(|entry| entry.name.starts_with("lib/"));
      let arm64 = libraries
         .into_iter()
         .filter(|entry| entry.name.starts_with("lib/arm64-v8a/"))
         .collect();
      for half in [base, arm64] {
         out.push(zip::write(half)?.parts.concat());
      }
   }
   Ok(out)
}

/// Patches Discord's `apks` and writes the finished app, telling `say` each
/// step.
pub fn build(
   apks: Vec<Vec<u8>>,
   options: &Options,
   say: &mut dyn FnMut(&str),
) -> misstep::Result<()> {
   let mut apks = separate(apks)?;
   let found = Inspection::of(&apks)?;
   say(found.to_string().trim_end());
   ensure!(
      found.phoenix,
      "this Discord has no Phoenix client inside, so Sunbird cannot run in it. Sunbird is tested \
       on Discord's Alpha for Android"
   );
   ensure!(
      found.arm64,
      "these files have no arm64 libraries, which Quest needs. Add config.arm64_v8a.apk"
   );

   let (loader, probe) = if let Some((loader, probe)) = &options.runtime {
      (read(loader)?, read(probe)?)
   } else {
      site::warn_untested(found.version_code, say);
      site::runtime(say)?
   };
   let mut plugins = BTreeMap::new();
   for path in &options.plugins {
      let name = path
         .file_stem()
         .and_then(|stem| stem.to_str())
         .context("a plugin's file name is not readable text")?;
      let plugin = match path.extension().and_then(|extension| extension.to_str()) {
         Some("wasm") => Bundled::Wasm(read(path)?),
         Some("js") => {
            Bundled::Js(
               String::from_utf8(read(path)?).with_context(|| format!("{name} is not text"))?,
            )
         },
         _ => bail!("{} is not a .js or .wasm plugin", path.display()),
      };
      plugins.insert(name.to_owned(), plugin);
   }

   let prepared = Payload {
      runtime: Some(Runtime {
         libraries: vec![Library::new(LOADER, loader)?, Library::new(PROBE, probe)?],
         plugins,
      }),
      headset: true,
      ..Payload::default()
   }
   .prepare()?;
   let apk = patcher::merge(
      &mut apks,
      &prepared,
      &options.package.parse::<PackageName>()?,
      Some(&options.name),
      None,
      &mut |line| say(&format!("  {line}")),
   )?
   .into_parts()
   .concat();

   ensure!(
      patcher::signed_by_sunbird(&apk)? && patcher::window(&apk)?.devices.is_some(),
      "the patched APK did not come out right, nothing was written"
   );
   fs::write(&options.out, &apk).with_context(|| format!("writing {}", options.out.display()))?;
   say(&format!(
      "Wrote {} ({} MB).",
      options.out.display(),
      apk.len() / 1_000_000
   ));
   Ok(())
}
