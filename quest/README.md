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
- An Android phone with Discord on it, to copy Discord from

## 1. Turn on developer mode

1. Create a developer team at <https://developers.meta.com/horizon/manage/organizations/create/>.
   Meta asks you to be 18 or older and to verify your account.
2. Open the Meta Horizon app on your phone.
3. Tap the headset icon, pick your headset, then **Headset Settings** → **Developer Mode**.
4. Turn it on and restart the headset.

Meta says developer mode is for development, and that other uses can lead to
limits on the account or its suspension.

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

## 4. Build the app from your phone's Discord

1. On the phone, turn on USB debugging (**Settings** → **About phone**, tap
   **Build number** seven times, then **Developer options** → **USB debugging**).
2. Plug the phone in and tap **Allow**. Leave the headset unplugged.
3. Run:

```sh
sunbird-quest build --from-device
```

It downloads Sunbird's runtime and writes `sunbird-quest.apk`.

## 5. Put it on the headset

1. Unplug the phone and plug in the headset.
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

- Update Discord or Sunbird: do steps 4 and 5 again. You stay signed in.
- Don't use the update button inside the app yet. Sunbird's released runtime
  would bring back the phone-sized window.
- Remove it like any other app, from the headset's app library.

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
