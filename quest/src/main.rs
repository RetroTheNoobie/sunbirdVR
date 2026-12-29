//! `sunbird-quest build --from-device`, `sunbird-quest build <split.apk>...`
//! `sunbird-quest inspect ...` and `sunbird-quest install <sunbird-quest.apk>`,
//! for people who have never patched an APK. `quest/README.md` walks through
//! it.

mod adb;
mod inspect;
mod site;

use std::{
   collections::BTreeMap,
   env,
   fs,
   path::{
      Path,
      PathBuf,
   },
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

const USAGE: &str = "\
sunbird-quest build --from-device [options]     patch the Discord on the plugged-in phone or \
                     headset
sunbird-quest build [options] <split.apk>...    patch Discord APK files you already have
sunbird-quest inspect --from-device             say what kind of app Discord is there
sunbird-quest inspect <split.apk>...            say what kind of app these files are
sunbird-quest install <sunbird-quest.apk>       put the patched app on the plugged-in headset

options for build:
  --out <file.apk>       where to write the result (default: sunbird-quest.apk)
  --name <text>          the app's name in the headset (default: Sunbird)
  --package <id>         the app's id (default: com.discord.phoenix, installs beside Discord)
  --plugin <file>        put a .js or .wasm plugin in the app, repeatable
  --loader <lib> --probe <lib>
                         use your own libphoenix.so and libshadowhook_nothing.so";
const THEME: &str = include_str!("../themes/quest-panel.theme.css");
/// The probe `ShadowHook` maps, beside the loader in every Sunbird APK.
const PROBE: &str = "libshadowhook_nothing.so";

#[derive(Debug, PartialEq, Eq)]
struct Options {
   from_device: bool,
   apks:        Vec<PathBuf>,
   out:         PathBuf,
   name:        String,
   package:     String,
   plugins:     Vec<PathBuf>,
   loader:      Option<PathBuf>,
   probe:       Option<PathBuf>,
}

impl Options {
   fn parse(mut args: impl Iterator<Item = String>) -> misstep::Result<Self> {
      let mut parsed = Self {
         from_device: false,
         apks:        Vec::new(),
         out:         PathBuf::from("sunbird-quest.apk"),
         name:        "Sunbird".to_owned(),
         package:     "com.discord.phoenix".to_owned(),
         plugins:     Vec::new(),
         loader:      None,
         probe:       None,
      };
      while let Some(arg) = args.next() {
         let mut value = || {
            args
               .next()
               .with_context(|| format!("{arg} needs a value\n\n{USAGE}"))
         };
         match arg.as_str() {
            "--from-device" => parsed.from_device = true,
            "--out" => parsed.out = value()?.into(),
            "--name" => parsed.name = value()?,
            "--package" => parsed.package = value()?,
            "--plugin" => parsed.plugins.push(value()?.into()),
            "--loader" => parsed.loader = Some(value()?.into()),
            "--probe" => parsed.probe = Some(value()?.into()),
            flag if flag.starts_with("--") => bail!("unknown option {flag}\n\n{USAGE}"),
            apk => parsed.apks.push(apk.into()),
         }
      }
      ensure!(
         parsed.from_device == parsed.apks.is_empty(),
         "give either --from-device or Discord's APK files\n\n{USAGE}"
      );
      ensure!(
         parsed.loader.is_some() == parsed.probe.is_some(),
         "--loader and --probe go together\n\n{USAGE}"
      );
      Ok(parsed)
   }

   fn read_apks(&self) -> misstep::Result<Vec<Vec<u8>>> {
      if self.from_device {
         return adb::pull_discord();
      }
      self.apks.iter().map(|path| read(path)).collect()
   }
}

fn read(path: &Path) -> misstep::Result<Vec<u8>> {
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

fn main() -> misstep::Result<()> {
   misstep::install_panic_hook();
   let mut args = env::args().skip(1);
   match args.next().as_deref() {
      Some("build") => build(&Options::parse(args)?),
      Some("inspect") => {
         let apks = Options::parse(args)?.read_apks()?;
         print!("{}", Inspection::of(&apks)?);
         Ok(())
      },
      Some("install") => {
         let apk = args.next().map(PathBuf::from).context(USAGE)?;
         adb::install(&apk, THEME)
      },
      _ => {
         println!("{USAGE}");
         Ok(())
      },
   }
}

fn build(options: &Options) -> misstep::Result<()> {
   let mut apks = separate(options.read_apks()?)?;
   let found = Inspection::of(&apks)?;
   print!("{found}");
   ensure!(
      found.phoenix,
      "this Discord has no Phoenix client inside, so Sunbird cannot run in it. Use an Android \
       Discord build that has Phoenix (quest/README.md, \"Which Discord to use\")"
   );
   ensure!(
      found.arm64,
      "these files have no arm64 libraries, which Quest needs. Add config.arm64_v8a.apk"
   );

   let (loader, probe) = if let (Some(loader), Some(probe)) = (&options.loader, &options.probe) {
      (read(loader)?, read(probe)?)
   } else {
      site::warn_untested(found.version_code);
      site::runtime()?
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
      &mut |line| println!("  {line}"),
   )?
   .into_parts()
   .concat();

   ensure!(
      patcher::signed_by_sunbird(&apk)? && patcher::window(&apk)?.devices.is_some(),
      "the patched APK did not come out right, nothing was written"
   );
   fs::write(&options.out, &apk).with_context(|| format!("writing {}", options.out.display()))?;
   println!(
      "\nWrote {} ({} MB).",
      options.out.display(),
      apk.len() / 1_000_000
   );
   println!(
      "Plug in the headset, then: sunbird-quest install {}",
      options.out.display()
   );
   Ok(())
}

#[cfg(test)]
mod tests {
   use super::*;

   fn parse(args: &[&str]) -> misstep::Result<Options> {
      Options::parse(args.iter().map(|&arg| arg.to_owned()))
   }

   #[test]
   fn takes_a_device_or_files_but_not_both_or_neither() {
      assert!(parse(&["--from-device"]).unwrap().from_device);
      let files = parse(&["base.apk", "--name", "Quest", "config.apk"]).unwrap();
      assert_eq!(files.apks, [Path::new("base.apk"), Path::new("config.apk")]);
      assert_eq!(files.name, "Quest");
      assert!(parse(&[]).is_err());
      assert!(parse(&["--from-device", "base.apk"]).is_err());
   }

   #[test]
   fn refuses_what_it_does_not_know() {
      assert!(parse(&["--from-device", "--quick"]).is_err());
      assert!(parse(&["--from-device", "--out"]).is_err());
      assert!(parse(&["--from-device", "--loader", "a.so"]).is_err());
   }
}
