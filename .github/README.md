<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/sunbird-dark.svg">
  <img src="assets/sunbird-light.svg" width="88" alt="">
</picture>

# SunbirdVR

Discord with plugins and themes, as a window on your Meta Quest.

[Set it up](../quest/README.md) · [What's tested](../quest/PLAN.md) · [Original Sunbird](https://github.com/sunbird-tools/sunbird) · [License](../LICENSE)

</div>

SunbirdVR takes Discord Alpha, adds [Sunbird](https://github.com/sunbird-tools/sunbird) to it, and puts it on your headset. It opens as a tablet-sized window that you can resize, and installs beside Discord's own Quest app.

> [!WARNING]
> This is experimental and has not been tried on a real headset yet. It is an unofficial mod, not made or approved by Discord or Meta. Modded clients are against Discord's terms, so use it at your own risk.

## What you get

- Sunbird's plugins and themes inside Discord on Quest
- A Quest theme with colors picked for headset screens
- Controllers, hands, and the headset's own keyboard
- Plugin updates from this repository that install by themselves

## What you need

- A Quest 3, 3S, Pro or 2 with [developer mode](../quest/README.md#1-turn-on-developer-mode) on
- A computer and a USB-C cable that carries data

## Install

1. Open the installer and press **Start**.
2. Plug in your Quest when it asks, and pick **Allow** in the headset.
3. Put on the headset and sign in on Discord's own screen.

The installer downloads Discord Alpha from the mirror Sunbird uses, which Discord doesn't run, and only accepts files that Discord signed. It can also copy Discord from an Android phone.

![The installer's screens: start, download, headset and done](assets/quest-installer.png)

[Build the installer](../quest/README.md#the-easy-way-the-installer) yourself, or [do each step by hand](../quest/README.md).

Never share the finished app, since it contains Discord's code. Never give anyone your Discord password or token.

## Add your own features

Put a plugin in `plugins/` and push it to `main`. GitHub builds it, and headsets get it the next time the app starts. [How updates work](../quest/README.md#adding-your-own-features).

## Credits

SunbirdVR is a fork of [Sunbird](https://github.com/sunbird-tools/sunbird) by its [contributors](https://github.com/sunbird-tools/sunbird/graphs/contributors), who made the mod, its plugins and the patcher this builds on. Their [README](../README.md) covers phones, desktop and writing plugins. Quest problems are this fork's own, so please don't report them there.

Licensed under the [EUPL-1.2](../LICENSE), like Sunbird. Discord and Meta Quest are trademarks of their owners.
