# prismata-platform

What the operating system knows and does for a Prismata application (design 04 §4 and §5).

- **Settings.** `SystemSettings` is everything the person set that Prismata follows, read at one moment. `None` means that the system has no such setting, which is not the same as its being off. `over` puts it on top of the product's preferences: the person can ask for less movement or transparency, and never for more than the product gives.
- **Changes.** A notice says that something may have changed, and never what. `Watcher` reads every setting again and compares.
- **Panels.** `Platform::open` tries a panel and calls back once, with what was chosen or with a `Refusal`. A refusal is a kind and never the system's own sentence.
- **Tests.** `NullPlatform` answers as a test tells it to. With nothing written it has no services at all, and every component must still work.

- **Touch.** `Haptics::play` takes one of core's cues and plays what core says this system plays for it.
- **Menus.** `SystemMenus` puts the application's menus in a bar outside its windows. Where a system has none, the `menubar` component draws the same menus.

Here so far: macOS (`apple::MacPlatform`), except its photo picker; and iPhone, iPad and Apple TV (`apple::TouchPlatform`), except the iPad's keyboard menu. `tools/simulator.sh` checks the second. Android and Android TV (`android::AndroidPlatform`) are checked by `tools/emulator.sh`. Windows (`windows::WindowsPlatform`) is here except touch. Linux (`linux::LinuxPlatform`) goes through the desktop's portals, except touch, and prints PDFs only.

## On Android

An application makes a `prismata.platform.Services` for its activity and hands it to `AndroidPlatform::new`. It declares what it uses:

| For | In the manifest |
|---|---|
| Core's own haptic patterns | `VIBRATE`. Without it the view's constants play |
| Leave to notify | `POST_NOTIFICATIONS` |
| Confirming the person | `USE_BIOMETRIC` |
| Sharing files of its own | The `prismata.platform.Lender` provider, with the authority `<package>.prismata.lender`, not exported, granting URI permissions |
