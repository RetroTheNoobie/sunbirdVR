# Sunbird on Meta Quest: plan

The aim is Sunbird in a Quest 3 headset as an APK people sideload, looking and
handling like Discord's own Quest app. This file says what that app is, which
way of building was picked, and what is still open. `README.md` has the steps.

## What Discord's Quest app is

Confirmed:

- Discord released it on 30 June 2026, free on the Meta Horizon Store, for
  Quest 2 and newer ([Discord][blog], [Road to VR][roadtovr],
  [store page][store]).
- It is a flat 2D app in a window, not an immersive VR scene ([UploadVR][upload]).
  Discord's own words are that friends are "a floating virtual window away".
- It does text and voice, watches and sends streams, shows system
  notifications, joins video as your Meta avatar, and can be pinned in your
  space ([Discord][blog], [UploadVR][upload]).
- In Discord's screenshots, as UploadVR reprints them, it is the tablet layout
  in a window of about 4:3: server rail on the far left, channel or DM list
  beside it, chat on the right with the composer at the bottom, the account
  bar bottom left, and sheets for emoji and for joining voice. The rail is
  near `#131117`, the lists and chat near `#1B1B23` and the accent near
  Discord's blurple (sampled from the pictures, so approximate).

Not confirmed, and not guessed at in the code:

- Its package name, and whether it is Phoenix (the native client Sunbird runs
  in), React Native or something else. Discord has not said. A search
  engine's summary of the store page gave version 357.17, which looks like
  Discord's Android numbering, and that is all there is.
- How it handles controllers and hands beyond what Horizon OS gives every
  Android app. Discord's Quest help page refuses automated readers, so it was
  not read.

`sunbird-quest inspect` answers the first point from a copy the user owns.

## What Horizon OS gives an Android app

From Meta's documentation:

- Android apps run as resizable windows. An app that does not declare
  landscape opens at 400 x 640 dp, a phone-sized window. A `<layout>` in the
  manifest sets the size instead, and people can resize between 320 x 500 and
  1600 x 960 dp ([features][features]).
- Controllers, hands, mouse and stylus arrive as ordinary Android touch and
  hover events. A trigger pull or a pinch is a tap, a thumbstick scrolls, B
  and Y are Back. Hands have no Back gesture ([features][features]).
- Keyboards and gamepads send standard Android input too
  ([features][features]), and Discord's own app uses the headset's virtual
  keyboard for typing ([heise][heise], read as a search summary only).
- `com.oculus.supportedDevices` names the headsets an app is for. Others run
  it in a compatibility mode ([porting guide][port], [Meta's samples][samples]).
- There are no Google Mobile Services ([porting guide][port]).
- Meta asks for targets of 48 dp or more, text contrast of 4.5:1, nothing
  darker than `#1A1A1A` and nothing brighter than `#DADADA`
  ([targets][targets], [color][color]).

## Two ways to build it

**(a) Patch Discord's Quest app.** The layout is already right. But Sunbird is
a mod for Phoenix, and nobody outside Discord has said Phoenix is in that app.
If it is not, there is nothing for Sunbird's runtime, themes or plugins to
attach to, and this route ends there.

**(b) Patch Discord's normal Android app so it opens as a Quest window.**
Sunbird already does everything but the window: it unlocks Phoenix, adds the
runtime and signs the APK. What a headset needs on top sits in the manifest.

**(b) is the choice.** It reaches an APK soonest, and keeps plugins, themes and
the settings pages because they are the same code as on a phone. It gives up
what Discord built for Quest alone, such as streaming the headset's view and
joining as an avatar.

(a) is not closed off. `sunbird-quest` takes either app, says what is inside,
and patches Discord's Quest app too if Phoenix turns out to be in it. A
manifest that already names headsets is left as Discord wrote it.

## What was changed

- `crates/patcher/src/manifest/headset.rs`: names the headsets, opens every
  activity as a 1024 x 768 dp window (4:3, like Discord's screenshots) that
  can shrink to 360 x 500, drops portrait locks, and keeps the app running
  when a keyboard or controller connects.
- `crates/runtime-mobile/src/discord_update.rs`: a Discord update made inside
  the app keeps that window. This only works in a runtime built from this
  repository, not in Sunbird's released one.
- Updates come from this fork. `quest/updates.sh` builds the runtime with
  `SUNBIRD_ASSETS` set to the fork's `quest-updates` branch, so Sunbird's
  existing updater, with its checksum checks, reads that instead of Sunbird's
  site. Plugins then update without a tap, as they do on desktop.
- `quest/src/installer.rs`: a window over the same code that waits for the phone,
  then the headset, and fetches `adb` from Google when there is none.
- `quest/`: the `sunbird-quest` tool and the Quest Panel theme, which is
  Discord's Quest colors moved inside Meta's limits.

## What carries over from phones

| Part | On Quest |
|---|---|
| Phoenix unlock, plugins, themes, Sunbird's settings pages | Same code, expected to work, untested |
| Tap, scroll, Back, typing | Horizon OS turns them into Android input, nothing to add |
| Going back with hands only | Discord's on-screen back arrow, there is no gesture |
| Notifications while Discord is closed | Not expected, Discord's phone app gets them through Google |
| Updating inside the app | Same code, untested on Quest, where Meta may treat installs from an app differently |
| Tablet layout at 1024 x 768 dp | Expected from Discord's phone and tablet app, untested |
| Streaming the headset view, avatar video | Not part of Discord's phone app |

## What was tested

Discord does not offer its APK for download. `quest/stand-in/` holds a small
fake with the few things in Discord's app that the patcher looks for, and the
real one comes from the mirror Sunbird uses.

- Discord 360.8 Alpha (360208) downloaded, passed the signature check, had
  Phoenix inside, and patched without a miss. That app has not been started.

- The fake goes in as splits or as one file, and Android's own tools accept the
  result: signature, alignment, manifest and arm64 libraries.
- On an Android 14 emulator it installed, started, and opened as a 1024 x 768 dp
  window in freeform mode. Sunbird's released runtime loaded inside it, then
  stopped because the fake has no Discord to hook.
- The installer ran start to finish on Linux and as the Windows program in Wine,
  with a fake `adb` playing the phone and the headset. It also fetched Google's
  real `adb`. No real device or real Windows was involved.
- The runtime change compiles for arm64 Android. It has not run.
- The theme was painted into Phoenix's color tables for all four of its base
  themes and stays inside Meta's limits.

Horizon OS is not plain Android, and only the fake has been started. That leaves:

## What only a headset can settle

1. Whether the patched app starts and stays up on a Quest 3.
2. Whether Phoenix shows lists and chat side by side at the opening size.
3. Whether every Sunbird switch and button is easy to hit with hands.
4. Microphone, voice, and what happens when the window is out of sight.
5. What `sunbird-quest inspect` says about Discord's Quest app.

[blog]: https://discord.com/blog/discord-is-now-on-meta-quest-reach-out-to-your-servers-while-in-vr
[roadtovr]: https://roadtovr.com/official-discord-meta-quest-app-release/
[store]: https://www.meta.com/experiences/discord/25956082250713643/
[upload]: https://www.uploadvr.com/discord-now-on-meta-quest-with-streaming/
[features]: https://developers.meta.com/vr/documentation/android-apps/features-overview/
[port]: https://developers.meta.com/vr/documentation/android-apps/port-an-existing-app
[heise]: https://www.heise.de/en/news/Discord-is-now-available-on-Meta-Quest-11350552.html
[samples]: https://github.com/meta-quest/horizon-android-samples
[targets]: https://developers.meta.com/vr/design/styles_inputs_hit_targets/
[color]: https://developers.meta.com/vr/design/styles_color/
