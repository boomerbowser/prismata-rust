# prismata-platform

What the operating system knows and does for a Prismata application (design 04 §4 and §5).

- **Settings.** `SystemSettings` is everything the person set that Prismata follows, read at one moment. `None` means that the system has no such setting, which is not the same as its being off. `over` puts it on top of the product's preferences: the person can ask for less movement or transparency, and never for more than the product gives.
- **Changes.** A notice says that something may have changed, and never what. `Watcher` reads every setting again and compares.
- **Panels.** `Platform::open` tries a panel and calls back once, with what was chosen or with a `Refusal`. A refusal is a kind and never the system's own sentence.
- **Tests.** `NullPlatform` answers as a test tells it to. With nothing written it has no services at all, and every component must still work.

macOS's settings are read (`apple::MacSettings`). Its panels, and the other systems, follow.
