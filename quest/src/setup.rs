//! The whole install as one run that waits for each device, for the window in
//! `installer.rs`.

use std::{
   env,
   fs,
   path::PathBuf,
   thread,
   time::{
      Duration,
      SystemTime,
      UNIX_EPOCH,
   },
};

use crate::{
   Options,
   adb::{
      Adb,
      Sight,
   },
   build,
};

const LOOK_AGAIN: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
   Tools,
   Phone(Sight),
   Build,
   Headset(Sight),
   Install,
   /// Whether the app also opened in the headset.
   Done(bool),
}

pub enum Event<'a> {
   Stage(Stage),
   Detail(&'a str),
}

/// A folder for the downloads and the finished app, gone when the run ends.
struct Workspace(PathBuf);

impl Workspace {
   fn new() -> misstep::Result<Self> {
      let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
      let dir = env::temp_dir().join(format!("sunbird-quest-setup-{now}"));
      fs::create_dir(&dir)?;
      Ok(Self(dir))
   }
}

impl Drop for Workspace {
   fn drop(&mut self) {
      let _ = fs::remove_dir_all(&self.0);
   }
}

pub fn run(tell: &mut dyn FnMut(Event<'_>)) -> misstep::Result<()> {
   tell(Event::Stage(Stage::Tools));
   let workspace = Workspace::new()?;
   let adb = Adb::find_or_download(&workspace.0)?;
   let installed = install(&adb, &workspace, tell);
   if adb.is_inside(&workspace.0) {
      adb.stop();
   }
   tell(Event::Stage(Stage::Done(installed?)));
   Ok(())
}

fn install(
   adb: &Adb,
   workspace: &Workspace,
   tell: &mut dyn FnMut(Event<'_>),
) -> misstep::Result<bool> {
   let phone = wait(adb, false, Stage::Phone, tell)?;
   tell(Event::Stage(Stage::Build));
   let options = Options {
      out: workspace.0.join("sunbird-quest.apk"),
      ..Options::default()
   };
   let say = &mut |line: &str| tell(Event::Detail(line));
   build(phone.pull_discord(say)?, &options, say)?;

   let headset = wait(adb, true, Stage::Headset, tell)?;
   tell(Event::Stage(Stage::Install));
   headset.install(&options.out, &mut |line| tell(Event::Detail(line)))?;
   Ok(headset.open(&options.package).is_ok())
}

fn wait(
   adb: &Adb,
   quest: bool,
   stage: fn(Sight) -> Stage,
   tell: &mut dyn FnMut(Event<'_>),
) -> misstep::Result<Adb> {
   let mut last = None;
   loop {
      let sight = Sight::of(&adb.devices()?, quest);
      if let Sight::Ready(serial) = sight {
         return Ok(adb.on(serial));
      }
      if last.as_ref() != Some(&sight) {
         tell(Event::Stage(stage(sight.clone())));
         last = Some(sight);
      }
      thread::sleep(LOOK_AGAIN);
   }
}
