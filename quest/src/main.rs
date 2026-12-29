//! `sunbird-quest build --from-device`, `sunbird-quest build <split.apk>...`
//! `sunbird-quest inspect ...` and `sunbird-quest install <sunbird-quest.apk>`,
//! for people who have never patched an APK. `quest/README.md` walks through
//! it.

use std::{
   env,
   path::PathBuf,
};

use misstep::{
   OptionExt,
   bail,
   ensure,
};
use sunbird_quest::{
   Options,
   adb::Adb,
   build,
   inspect::Inspection,
   read,
   site,
};

const USAGE: &str = "\
sunbird-quest build --download [options]        download Discord Alpha and patch it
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

#[derive(Debug, Default)]
struct Args {
   download:    bool,
   from_device: bool,
   apks:        Vec<PathBuf>,
   options:     Options,
}

impl Args {
   fn parse(mut args: impl Iterator<Item = String>) -> misstep::Result<Self> {
      let mut parsed = Self::default();
      let (mut loader, mut probe) = (None, None);
      while let Some(arg) = args.next() {
         let mut value = || {
            args
               .next()
               .with_context(|| format!("{arg} needs a value\n\n{USAGE}"))
         };
         match arg.as_str() {
            "--download" => parsed.download = true,
            "--from-device" => parsed.from_device = true,
            "--out" => parsed.options.out = value()?.into(),
            "--name" => parsed.options.name = value()?,
            "--package" => parsed.options.package = value()?,
            "--plugin" => parsed.options.plugins.push(value()?.into()),
            "--loader" => loader = Some(value()?.into()),
            "--probe" => probe = Some(value()?.into()),
            flag if flag.starts_with("--") => bail!("unknown option {flag}\n\n{USAGE}"),
            apk => parsed.apks.push(apk.into()),
         }
      }
      ensure!(
         [parsed.download, parsed.from_device, !parsed.apks.is_empty()]
            .into_iter()
            .filter(|&given| given)
            .count()
            == 1,
         "give one of --download, --from-device or Discord's APK files\n\n{USAGE}"
      );
      ensure!(
         loader.is_some() == probe.is_some(),
         "--loader and --probe go together\n\n{USAGE}"
      );
      parsed.options.runtime = loader.zip(probe);
      Ok(parsed)
   }

   fn read_apks(&self) -> misstep::Result<Vec<Vec<u8>>> {
      if self.download {
         return site::discord(&mut say);
      }
      if self.from_device {
         return Adb::default().pull_discord(&mut say);
      }
      self.apks.iter().map(|path| read(path)).collect()
   }
}

fn say(line: &str) {
   println!("{line}");
}

fn main() -> misstep::Result<()> {
   misstep::install_panic_hook();
   let mut args = env::args().skip(1);
   match args.next().as_deref() {
      Some("build") => {
         let args = Args::parse(args)?;
         build(args.read_apks()?, &args.options, &mut say)?;
         say(&format!(
            "Plug in the headset, then: sunbird-quest install {}",
            args.options.out.display()
         ));
      },
      Some("inspect") => {
         let apks = Args::parse(args)?.read_apks()?;
         print!("{}", Inspection::of(&apks)?);
      },
      Some("install") => {
         let apk = args.next().map(PathBuf::from).context(USAGE)?;
         Adb::default().install(&apk, &mut say)?;
         say("Done. In the headset, open the app library and pick Unknown Sources to find it.");
      },
      _ => {
         println!("{USAGE}");
      },
   }
   Ok(())
}

#[cfg(test)]
mod tests {
   use std::path::Path;

   use super::*;

   fn parse(args: &[&str]) -> misstep::Result<Args> {
      Args::parse(args.iter().map(|&arg| arg.to_owned()))
   }

   #[test]
   fn takes_a_device_or_files_but_not_both_or_neither() {
      assert!(parse(&["--from-device"]).unwrap().from_device);
      let files = parse(&["base.apk", "--name", "Quest", "config.apk"]).unwrap();
      assert_eq!(files.apks, [Path::new("base.apk"), Path::new("config.apk")]);
      assert_eq!(files.options.name, "Quest");
      assert!(parse(&[]).is_err());
      assert!(parse(&["--from-device", "base.apk"]).is_err());
      assert!(parse(&["--download"]).unwrap().download);
      assert!(parse(&["--download", "--from-device"]).is_err());
   }

   #[test]
   fn refuses_what_it_does_not_know() {
      assert!(parse(&["--from-device", "--quick"]).is_err());
      assert!(parse(&["--from-device", "--out"]).is_err());
      assert!(parse(&["--from-device", "--loader", "a.so"]).is_err());
   }
}
