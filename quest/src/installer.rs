//! The install as a window, for people who have never opened a terminal.
//! `setup::run` does the work on a thread of its own and tells this what to
//! show.
#![windows_subsystem = "windows"]

use std::{
   sync::mpsc::{
      self,
      Receiver,
   },
   thread,
   time::{
      Duration,
      Instant,
   },
};

use eframe::egui::{
   self,
   Align,
   Align2,
   Button,
   Color32,
   CornerRadius,
   FontId,
   Frame,
   Layout,
   Margin,
   ProgressBar,
   RichText,
   ScrollArea,
   Sense,
   Stroke,
   TextStyle,
   TextureHandle,
   Ui,
   ViewportBuilder,
   Visuals,
   pos2,
   vec2,
};
use sunbird_quest::{
   adb::Sight,
   setup::{
      self,
      Event,
      From,
      Stage,
   },
};

const LOGO: &[u8] = include_bytes!("../../crates/ui-desktop/src/tools.sunbird.Sunbird.png");
const SIZE: [f32; 2] = [540.0, 680.0];
const MARGIN: i8 = 28;

const BACKGROUND: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x23);
const CARD: Color32 = Color32::from_rgb(0x25, 0x25, 0x2D);
const RAISED: Color32 = Color32::from_rgb(0x34, 0x34, 0x3F);
const TEXT: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xF0);
const MUTED: Color32 = Color32::from_rgb(0xA9, 0xAA, 0xB4);
const SUN: Color32 = Color32::from_rgb(0xF2, 0xB0, 0x4E);
const GOOD: Color32 = Color32::from_rgb(0x5F, 0xC9, 0x8B);
const BAD: Color32 = Color32::from_rgb(0xF0, 0x7A, 0x7A);

const STEPS: [&str; 4] = ["Discord", "Build", "Headset", "Install"];
/// How long a cable gets before the tips for one that isn't seen.
const PATIENCE: Duration = Duration::from_secs(20);

const DEVELOPER_MODE: &str =
   "https://developers.meta.com/horizon/documentation/native/android/mobile-device-setup/";
const ALPHA: &str = "https://support.discord.com/hc/en-us/articles/360035675191";
const HEADSET_DRIVER: &str =
   "https://developers.meta.com/horizon/downloads/package/oculus-adb-drivers/";
const PHONE_DRIVER: &str = "https://developer.android.com/studio/run/oem-usb";

enum Message {
   Stage(Stage),
   Detail(String),
   Failed(String),
}

enum Screen {
   Welcome,
   Working(Stage),
   Failed(String),
}

struct Installer {
   logo:   TextureHandle,
   screen: Screen,
   inbox:  Option<Receiver<Message>>,
   /// How full the bar is, from 0 to 1.
   filled: f32,
   log:    Vec<String>,
   since:  Instant,
}

/// The step a stage belongs to, and the part of the bar it fills.
const fn place(stage: &Stage) -> (usize, f32, f32) {
   match stage {
      Stage::Tools => (0, 0.02, 0.1),
      Stage::Download => (0, 0.1, 0.5),
      Stage::Phone(_) => (0, 0.1, 0.1),
      Stage::Build => (1, 0.15, 0.7),
      Stage::Headset(_) => (2, 0.7, 0.7),
      Stage::Install => (3, 0.75, 0.97),
      Stage::Done(_) => (STEPS.len(), 1.0, 1.0),
   }
}

impl Installer {
   fn new(context: &egui::Context) -> Self {
      context.set_theme(egui::Theme::Dark);
      context.all_styles_mut(|style| {
         style.visuals = Visuals::dark();
         style.visuals.panel_fill = BACKGROUND;
         style.visuals.override_text_color = Some(TEXT);
         style.visuals.hyperlink_color = SUN;
         style.interaction.selectable_labels = false;
         for (text, size) in [
            (TextStyle::Body, 16.0),
            (TextStyle::Button, 17.0),
            (TextStyle::Small, 13.0),
         ] {
            style.text_styles.insert(text, FontId::proportional(size));
         }
      });
      let logo = eframe::icon_data::from_png_bytes(LOGO).unwrap_or_default();
      let logo = egui::ColorImage::from_rgba_unmultiplied(
         [logo.width as usize, logo.height as usize],
         &logo.rgba,
      );
      Self {
         logo:   context.load_texture("logo", logo, egui::TextureOptions::LINEAR),
         screen: Screen::Welcome,
         inbox:  None,
         filled: 0.0,
         log:    Vec::new(),
         since:  Instant::now(),
      }
   }

   fn start(&mut self, from: From, context: &egui::Context) {
      let (outbox, inbox) = mpsc::channel();
      self.inbox = Some(inbox);
      self.log.clear();
      self.filled = 0.0;
      self.enter(Stage::Tools);
      let context = context.clone();
      thread::spawn(move || {
         let send = |message| {
            // The window is gone when nobody receives, and the process with it.
            let _ = outbox.send(message);
            context.request_repaint();
         };
         let finished = setup::run(from, &mut |event| {
            send(match event {
               Event::Stage(stage) => Message::Stage(stage),
               Event::Detail(line) => Message::Detail(line.to_owned()),
            });
         });
         if let Err(error) = finished {
            send(Message::Detail(format!("{error:?}")));
            send(Message::Failed(error.to_string()));
         }
      });
   }

   fn enter(&mut self, stage: Stage) {
      self.filled = self.filled.max(place(&stage).1);
      self.since = Instant::now();
      self.screen = Screen::Working(stage);
   }

   fn read_inbox(&mut self) {
      while let Some(message) = self.inbox.as_ref().and_then(|inbox| inbox.try_recv().ok()) {
         match message {
            Message::Stage(stage) => self.enter(stage),
            Message::Detail(line) => {
               if let Screen::Working(stage) = &self.screen {
                  let left = (place(stage).2 - self.filled).max(0.0);
                  self.filled = left.mul_add(0.12, self.filled);
               }
               self.log.push(line);
            },
            Message::Failed(why) => {
               self.screen = Screen::Failed(why);
            },
         }
      }
   }

   fn header(&self, ui: &mut Ui) {
      ui.horizontal(|ui| {
         ui.image((self.logo.id(), vec2(48.0, 48.0)));
         ui.add_space(6.0);
         ui.vertical(|ui| {
            ui.label(RichText::new("Sunbird for Quest").size(22.0));
            small(ui, "Unofficial mod, not made by Discord or Meta");
         });
      });
   }

   fn working(&self, ui: &mut Ui, stage: &Stage) {
      steps(ui, place(stage).0);
      ui.add_space(22.0);
      let slow = self.since.elapsed() > PATIENCE;
      card(ui, |ui| {
         match stage {
            Stage::Tools => {
               title(ui, "Getting ready");
               ui.label("Fetching Google's tool for talking to phones and headsets.");
               busy(ui, "Downloading...");
            },
            Stage::Download => {
               title(ui, "Downloading Discord");
               ui.label("Getting Discord Alpha and checking that Discord signed it.");
               ui.label("You can plug in your Quest already.");
               busy(
                  ui,
                  self.log.last().map_or("Starting...", |line| line.trim()),
               );
            },
            Stage::Phone(sight) => phone(ui, sight, slow),
            Stage::Build => {
               title(ui, "Building your app");
               ui.label("Adding Sunbird to Discord. Leave everything plugged in.");
               busy(ui, "This can take a few minutes...");
            },
            Stage::Headset(sight) => headset(ui, sight, slow),
            Stage::Install => {
               title(ui, "Installing on your Quest");
               ui.label("Keep the headset plugged in and awake.");
               busy(ui, "Almost there...");
            },
            Stage::Done(opened) => done(ui, *opened),
         }
      });
      ui.add_space(22.0);
      let filled = ui
         .ctx()
         .animate_value_with_time(ui.scope_id().with("bar"), self.filled, 0.4);
      ui.add(
         ProgressBar::new(filled)
            .desired_height(12.0)
            .corner_radius(6.0)
            .fill(if filled < 1.0 { SUN } else { GOOD }),
      );
   }

   fn details(&self, ui: &mut Ui) {
      if self.log.is_empty() {
         return;
      }
      ui.add_space(10.0);
      ui.collapsing(RichText::new("Details").small().color(MUTED), |ui| {
         ScrollArea::vertical()
            .max_height(110.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
               for line in &self.log {
                  small(ui, line);
               }
            });
      });
   }
}

fn small(ui: &mut Ui, text: &str) {
   ui.label(RichText::new(text).small().color(MUTED));
}

fn title(ui: &mut Ui, text: &str) {
   ui.label(RichText::new(text).size(26.0));
   ui.add_space(8.0);
}

fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
   Frame::new()
      .fill(CARD)
      .corner_radius(16.0)
      .inner_margin(Margin::same(24))
      .show(ui, |ui| {
         ui.set_width(ui.available_width());
         ui.set_min_height(300.0);
         ui.spacing_mut().item_spacing.y = 8.0;
         contents(ui);
      });
}

/// What to do, one numbered line each.
fn numbered(ui: &mut Ui, lines: &[&str]) {
   for (number, line) in (1..).zip(lines) {
      ui.horizontal_top(|ui| {
         let (circle, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
         ui.painter().circle_filled(circle.center(), 12.0, RAISED);
         ui.painter().text(
            circle.center(),
            Align2::CENTER_CENTER,
            number,
            FontId::proportional(13.0),
            SUN,
         );
         ui.add_space(4.0);
         ui.add(egui::Label::new(*line).wrap());
      });
   }
}

fn busy(ui: &mut Ui, text: &str) {
   ui.add_space(12.0);
   ui.horizontal(|ui| {
      ui.add(egui::Spinner::new().size(20.0).color(SUN));
      ui.label(RichText::new(text).color(SUN));
   });
}

fn main_button(ui: &mut Ui, text: &str) -> bool {
   let label = RichText::new(text).size(18.0).color(BACKGROUND);
   ui.add(
      Button::new(label)
         .fill(SUN)
         .corner_radius(CornerRadius::same(12))
         .min_size(vec2(ui.available_width(), 50.0)),
   )
   .clicked()
}

/// The way that needs no phone, and above it the one for when the mirror fails.
fn choices(ui: &mut Ui, text: &str) -> Option<From> {
   ui.spacing_mut().item_spacing.y = 10.0;
   if main_button(ui, text) {
      return Some(From::Mirror);
   }
   ui.link("Use the Discord on an Android phone instead")
      .clicked()
      .then_some(From::Phone)
}

/// The four steps as dots on a line, those before `current` ticked.
fn steps(ui: &mut Ui, current: usize) {
   let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
   let painter = ui.painter();
   let width = area.width() / 4.0;
   let mut from = None;
   for (index, name) in STEPS.into_iter().enumerate() {
      let center = pos2(
         width.mul_add(
            f32::from(u8::try_from(index).unwrap_or(0)) + 0.5,
            area.left(),
         ),
         area.top() + 14.0,
      );
      let color = match index.cmp(&current) {
         std::cmp::Ordering::Less => GOOD,
         std::cmp::Ordering::Equal => SUN,
         std::cmp::Ordering::Greater => RAISED,
      };
      if let Some(from) = from {
         let line = [from + vec2(20.0, 0.0), center - vec2(20.0, 0.0)];
         painter.line_segment(line, Stroke::new(2.0, color));
      }
      from = Some(center);
      painter.circle_filled(center, 13.0, color);
      if index < current {
         let tick = [vec2(-5.0, 0.0), vec2(-1.5, 4.0), vec2(5.5, -4.0)];
         painter.line(
            tick.map(|offset| center + offset).to_vec(),
            Stroke::new(2.5, BACKGROUND),
         );
      } else {
         painter.text(
            center,
            Align2::CENTER_CENTER,
            index + 1,
            FontId::proportional(14.0),
            if index == current { BACKGROUND } else { MUTED },
         );
      }
      painter.text(
         center + vec2(0.0, 28.0),
         Align2::CENTER_CENTER,
         name,
         FontId::proportional(13.0),
         if index == current { TEXT } else { MUTED },
      );
   }
}

fn phone(ui: &mut Ui, sight: &Sight, slow: bool) {
   title(ui, "Plug in your phone");
   numbered(ui, &[
      "Get Discord Alpha on an Android phone. Open its Settings, then About phone. Tap Build \
       number seven times.",
      "Go back and open Developer options (often under System). Turn on USB debugging.",
      "Connect the phone to this computer with the cable.",
      "Tap Allow when the phone asks.",
   ]);
   ui.hyperlink_to("How to get Discord Alpha", ALPHA);
   match sight {
      Sight::NotAllowed => busy(ui, "Found it. Now tap Allow on the phone's screen."),
      Sight::Other => busy(ui, "That's the headset. Plug in the phone first."),
      Sight::Nothing | Sight::Ready(_) => {
         busy(ui, "Looking for your phone...");
         if slow {
            tips(ui, "Get the phone's driver", PHONE_DRIVER);
         }
      },
   }
}

fn headset(ui: &mut Ui, sight: &Sight, slow: bool) {
   title(ui, "Plug in your Quest");
   numbered(ui, &[
      "Turn the headset on and connect it to this computer with the cable.",
      "Put it on. When it asks about USB debugging, pick Always allow.",
   ]);
   match sight {
      Sight::NotAllowed => busy(ui, "Found it. Put the headset on and pick Allow."),
      Sight::Other | Sight::Nothing | Sight::Ready(_) => {
         busy(ui, "Looking for your headset...");
         if slow {
            tips(ui, "Get the headset's driver", HEADSET_DRIVER);
            ui.hyperlink_to("Is developer mode on?", DEVELOPER_MODE);
         }
      },
   }
}

fn tips(ui: &mut Ui, driver: &str, link: &str) {
   small(
      ui,
      "Still nothing? Try another cable, since some only charge, and another USB port.",
   );
   if cfg!(windows) {
      ui.hyperlink_to(driver, link);
   }
}

fn done(ui: &mut Ui, opened: bool) {
   title(ui, "All done");
   numbered(ui, &[
      if opened {
         "Put on the headset. Sunbird is already open."
      } else {
         "Put on the headset. Open the app library, then Unknown Sources, then Sunbird."
      },
      "Sign in on Discord's own screen, like on a new phone.",
      "For the Quest colors, open Settings, Sunbird, Themes and import quest-panel from Download.",
   ]);
   ui.add_space(6.0);
   small(
      ui,
      "To open it later: app library, Unknown Sources, Sunbird.",
   );
   small(
      ui,
      "Never give anyone your password or token, not even whoever sent you this.",
   );
}

fn welcome(ui: &mut Ui) {
   title(ui, "Discord with Sunbird, on your Quest");
   ui.label("You only do this once. Have these ready:");
   ui.add_space(4.0);
   numbered(ui, &[
      "Your Quest, with developer mode on",
      "A USB-C cable that can carry data",
   ]);
   ui.add_space(4.0);
   ui.hyperlink_to("How to turn on developer mode", DEVELOPER_MODE);
   ui.add_space(4.0);
   small(
      ui,
      "Start downloads Discord Alpha from tracker.vendetta.rocks, the mirror Sunbird uses. It \
       isn't run by Discord, so the installer only accepts files that Discord signed.",
   );
   small(
      ui,
      "Modded Discord apps are against Discord's terms, and Meta can limit accounts that use \
       developer mode for anything but development. Use it at your own risk.",
   );
}

fn failed(ui: &mut Ui, why: &str) {
   ui.label(RichText::new("That didn't work").size(26.0).color(BAD));
   ui.add_space(8.0);
   ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
      ui.label(why);
   });
   ui.add_space(8.0);
   small(
      ui,
      "Check the cable and try again. If it keeps failing, send the details to whoever gave you \
       this.",
   );
}

impl eframe::App for Installer {
   fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
      self.read_inbox();
      // Keeps the clock behind the tips running while nothing else happens.
      ui.ctx().request_repaint_after(Duration::from_secs(1));
      let frame = Frame::new()
         .fill(BACKGROUND)
         .inner_margin(Margin::same(MARGIN));
      egui::CentralPanel::default().frame(frame).show(ui, |ui| {
         self.header(ui);
         ui.add_space(24.0);
         let mut start = None;
         match &self.screen {
            Screen::Welcome => {
               card(ui, welcome);
               ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                  start = choices(ui, "Start");
               });
            },
            Screen::Working(stage) => {
               self.working(ui, stage);
               if matches!(stage, Stage::Done(_)) {
                  ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                     if main_button(ui, "Close") {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                     }
                  });
               } else {
                  self.details(ui);
               }
            },
            Screen::Failed(why) => {
               card(ui, |ui| failed(ui, why));
               ui.add_space(12.0);
               if ui.button("Copy details").clicked() {
                  ui.ctx().copy_text(self.log.join("\n"));
               }
               ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                  start = choices(ui, "Try again");
               });
            },
         }
         if let Some(from) = start {
            self.start(from, ui.ctx());
         }
      });
   }
}

fn main() {
   let icon = eframe::icon_data::from_png_bytes(LOGO).unwrap_or_default();
   let options = eframe::NativeOptions {
      viewport: ViewportBuilder::default()
         .with_inner_size(SIZE)
         .with_min_inner_size(SIZE)
         .with_icon(icon),
      centered: true,
      ..eframe::NativeOptions::default()
   };
   let ran = eframe::run_native(
      "Sunbird for Quest",
      options,
      Box::new(|creation| Ok(Box::new(Installer::new(&creation.egui_ctx)))),
   );
   if let Err(error) = ran {
      no_window(&format!(
         "The window could not open: {error}\n\nUpdate your graphics driver and try again."
      ));
   }
}

#[cfg(windows)]
fn no_window(why: &str) {
   #[link(name = "user32")]
   unsafe extern "system" {
      fn MessageBoxW(window: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
   }
   let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
   let (text, title) = (wide(why), wide("Sunbird for Quest"));
   // SAFETY: both strings end in a zero and outlive the call.
   unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10) };
}

#[cfg(not(windows))]
fn no_window(why: &str) {
   eprintln!("{why}");
}
