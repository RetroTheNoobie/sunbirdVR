# Sunbird on Meta Quest

This makes a Discord app for Quest 3 (also 3S, Pro and 2) with Sunbird's
plugins and themes in it. It patches a copy of Discord that you already have,
opens as a tablet-sized window, and installs beside Discord's own Quest app.

It is an unofficial mod. It is not made or approved by Discord or Meta, and
modded clients are against Discord's terms, so use it at your own risk.

**It has not been tried on a real headset yet.** [PLAN.md](PLAN.md) lists what
was tested and what was not.

## What you need

- A Quest and a USB-C cable that carries data
- A Windows, macOS or Linux computer

## 1. Turn on developer mode

1. Create a developer team at <https://developers.meta.com/horizon/manage/organizations/create/>.
   Meta asks you to be 18 or older and to verify your account.
2. Open the Meta Horizon app on your phone.
3. Tap the headset icon, pick your headset, then **Headset Settings** → **Developer Mode**.
4. Turn it on and restart the headset.

Meta says developer mode is for development, and that other uses can lead to
limits on the account or its suspension.

## The easy way: the installer

Turn on developer mode (step 1), then open `Sunbird-Quest-Installer.exe` and
press **Start**. It downloads Discord, says when to plug in the headset, and
does steps 2 to 5 itself. It isn't signed, so Windows may warn about it: **More
info**, then **Run anyway**.

To make the installer from this repository (on macOS and Linux too):

```sh
cargo build --release --locked --features window --bin sunbird-quest-installer
```

It lands in `target/release`. It holds no Discord code, so you can send it to
others, unlike the app it makes. The steps below do the same by hand.

## 2. Install adb

`adb` is the program that copies apps to the headset.

1. Download Platform-Tools from <https://developer.android.com/tools/releases/platform-tools>.
2. Unzip it and open a terminal in the `platform-tools` folder.
3. On Windows, also install the Oculus ADB Drivers from
   <https://developers.meta.com/horizon/downloads/package/oculus-adb-drivers/>.

## 3. Get `sunbird-quest`

Install Rust from <https://rustup.rs>, then in this repository run:

```sh
cargo install --locked --path quest
```

## 4. Build the app

```sh
sunbird-quest build --download
```

This downloads the Discord Alpha that Sunbird was last tested on from
`tracker.vendetta.rocks`, the mirror Sunbird's own site uses. Discord doesn't
run it, so a file is only used when it is on Sunbird's list and Discord signed
it. The command then adds Sunbird's runtime and writes `sunbird-quest.apk`.

To copy Discord from an Android phone with
[Discord Alpha](https://support.discord.com/hc/en-us/articles/360035675191) instead:

1. On the phone, turn on USB debugging (**Settings** → **About phone**, tap
   **Build number** seven times, then **Developer options** → **USB debugging**).
2. Plug the phone in and tap **Allow**. Leave the headset unplugged.
3. Run:

```sh
sunbird-quest build --from-device
```

## 5. Put it on the headset

1. Unplug any phone and plug in the headset.
2. Put the headset on and choose **Allow** when it asks about USB debugging.
3. Run:

```sh
sunbird-quest install sunbird-quest.apk
```

4. In the headset, open the app library, choose **Unknown Sources**, then **Sunbird**.
5. Sign in on Discord's own screen. Nobody needs your password or token anywhere else.

## Using it

- Tap: point and pull the trigger, or pinch.
- Scroll: push the thumbstick, or pinch and drag.
- Back: **B** or **Y**, or the arrow on screen when using hands.
- Type: select a text box and the headset's keyboard opens.
- Size: drag a corner of the window.
- Plugins and settings: **Settings** → **Sunbird**.
- Quest colors: **Sunbird** → **Themes** → import `quest-panel.theme.css` from **Download**.

## Which Discord to use

The Discord you copy has to have Phoenix, Discord's new native client, inside.
`build` checks and says so if it does not. To look at an app without building:

```sh
sunbird-quest inspect --from-device
```

With the headset plugged in, this looks at Discord's own Quest app, if its
package is `com.discord` (unconfirmed). If it says `Phoenix inside: yes`,
`build --from-device` works on that app too.

You can also pass APK files yourself. Use only files from your own devices,
and don't share them or the finished APK, since both contain Discord's code:

```sh
sunbird-quest build base.apk split_config.arm64_v8a.apk split_config.xxhdpi.apk split_config.en.apk
```

## Updating and removing

- The app checks this repository for updates each time it starts.
  - Changed plugins install by themselves.
  - A new Sunbird runtime shows a banner. Tap it, then **Install**. Android
    does not let an app replace itself without that tap, and the first time it
    also asks you to allow installs from Sunbird.
- A new Discord: run the installer again, or steps 4 and 5. You stay signed in.
- If a build says `this fork has no build yet`, the app follows Sunbird's own
  site instead. Build again once the fork has one. Until then don't update
  Discord inside the app, since that brings back the phone-sized window.
- Remove it like any other app, from the headset's app library.

## Adding your own features

1. Turn on Actions once, in the repository's **Actions** tab on GitHub.
2. Change something and push it to `main`:
   - A feature that can be a plugin goes in `plugins/<name>/`. Raise its
     `version`, or installed copies keep the old one. New plugins show up in
     Sunbird's plugin catalog.
   - Anything else goes in `crates/`, and reaches headsets as a runtime update.
3. The `quest-updates` workflow builds it and puts it on the `quest-updates`
   branch. Headsets pick it up the next time the app starts.

Everyone with an app built from this repository gets what lands there, so
treat pushing to `main` as releasing.

## When something goes wrong

| It says or does | Try |
|---|---|
| `adb did not start` | Run the command from the `platform-tools` folder, or add that folder to `PATH` |
| `no devices/emulators found` | Another cable, then unplug, replug and choose **Allow** in the headset |
| `more than one device` | Unplug the phone or the headset |
| `this Discord has no Phoenix client inside` | Sunbird is tested on Discord's Alpha builds for Android, other builds may not have Phoenix |
| `last tested on Android Discord ...` | A warning only. If the app then misbehaves, wait for a Sunbird update |
| `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | An app with the same id and another signature is there, remove it first |
| The app closes at once | `adb logcat -s phoenix` shows why. Remove names and messages before sharing it |

## Building without a headset

`sh quest/stand-in/test.sh` patches a small fake Discord and checks the result
with Android's own tools. The first lines of the script say what it needs.

## License

Sunbird is EUPL-1.2, and so is this folder. Credit for Sunbird goes to its
authors at [sunbird-tools/sunbird](https://github.com/sunbird-tools/sunbird).
Discord and Meta Quest are trademarks of their owners.
