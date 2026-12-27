//! Says what `android::AndroidPlatform` reads, and again at every change. Run
//! by `tools/emulator.sh`, which changes the settings and checks what is said.
//! Everything goes to Android's log under `prismata`.

#[cfg(target_os = "android")]
#[path = "android/screen.rs"]
mod screen;
#[cfg(target_os = "android")]
#[path = "common/shopping.rs"]
mod shopping;

#[cfg(target_os = "android")]
mod probe {
    use std::cell::RefCell;
    use std::io::{Read as _, Write as _};
    use std::path::PathBuf;

    use jni::objects::{JClass, JObject, JString};
    use jni::{Env, EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_sig, jni_str};
    use prismata_core::haptics::Cue;
    use prismata_platform::android::AndroidPlatform;
    use prismata_platform::service::{Item, Outcome};
    use prismata_platform::settings::Notices;
    use prismata_platform::{Access, Document, Panel, Platform, Watcher};

    thread_local! {
        static KEPT: RefCell<Option<(AndroidPlatform, Watcher, Notices)>> = const { RefCell::new(None) };
    }

    type Done = jni::errors::Result<()>;

    fn say(env: &mut Env<'_>, text: &str) -> Done {
        let text = env.new_string(text)?;
        env.call_static_method(
            jni_str!("prismata/probe/Probe"),
            jni_str!("say"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[(&text).into()],
        )?;
        Ok(())
    }

    fn start(env: &mut Env<'_>, services: &JObject<'_>) -> Done {
        let platform = AndroidPlatform::new(env, services)?;
        say(env, &format!("capabilities {:?}", platform.capabilities()))?;
        say(env, &format!("settings {:?}", platform.settings().read()))?;
        let vm = env.get_java_vm()?;
        let notices = platform.settings().on_notice(Box::new(move || {
            let now = KEPT.with_borrow_mut(|kept| {
                let (platform, watcher, _) = kept.as_mut()?;
                watcher.look(platform.settings())
            });
            if let Some(now) = now {
                let _ = vm.attach_current_thread(|env| say(env, &format!("changed {now:?}")));
            }
        }));
        let watcher = Watcher::new(platform.settings());
        KEPT.set(Some((platform, watcher, notices)));
        say(env, "ready")
    }

    /// Plays every cue, a while apart, one for each call.
    fn play(env: &mut Env<'_>, which: i32) -> Done {
        let cue = usize::try_from(which).ok().and_then(|i| Cue::ALL.get(i));
        let Some(cue) = cue else {
            return say(env, "played");
        };
        let said = KEPT.with_borrow(|kept| kept.as_ref().map(|k| k.0.haptics().play(*cue)));
        say(env, &format!("cue {} {said:?}", cue.as_str()))
    }

    /// Opens a panel, says what comes back, and uses each document it brings.
    fn open(env: &mut Env<'_>, name: &str, folder: &str) -> Done {
        let own = PathBuf::from(folder).join("Own list.txt");
        let _ = std::fs::write(&own, "Bread and butter");
        let words = || Item::Text("Bread and butter".into());
        let panel = match name {
            "file" => Panel::OpenFile {
                kinds: vec!["text/plain".into()],
                many: false,
            },
            "save" => Panel::SaveFile {
                name: "List.txt".into(),
            },
            "folder" => Panel::ChooseFolder,
            "photos" => Panel::ChoosePhotos { most: Some(2) },
            "share" => Panel::Share {
                items: vec![words(), Item::File(own.into())],
                from: None,
            },
            // Enough for more than one page.
            "print" => Panel::Print {
                item: Item::Text(
                    (1..=200)
                        .map(|n| format!("{n}. Bread and butter"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            },
            "notify" => Panel::LeaveToNotify,
            _ => Panel::ConfirmPerson {
                reason: "To see the list".into(),
            },
        };
        let vm = env.get_java_vm()?;
        let name = name.to_owned();
        KEPT.with_borrow(|kept| {
            let Some((platform, ..)) = kept.as_ref() else {
                return;
            };
            let answer = Box::new(move |reply| {
                let mut lines = vec![format!("reply {name} {reply:?}")];
                if let Ok(Outcome::Files(files)) = reply {
                    KEPT.with_borrow(|kept| {
                        if let Some((platform, ..)) = kept.as_ref() {
                            lines.extend(files.iter().map(|f| used(platform, &name, f)));
                        }
                    });
                }
                let _ = vm.attach_current_thread(|env| {
                    for line in &lines {
                        say(env, line)?;
                    }
                    Done::Ok(())
                });
            });
            platform.open(panel, answer);
        });
        Ok(())
    }

    fn used(platform: &AndroidPlatform, name: &str, file: &Document) -> String {
        let done = (|| -> std::io::Result<String> {
            if name == "folder" {
                let inside = platform.list(file)?;
                let names: Vec<_> = inside.iter().map(Document::name).collect();
                return Ok(format!("holds {names:?}"));
            }
            if name == "save" {
                platform
                    .open_file(file, Access::Write)?
                    .write_all(b"Bread")?;
            }
            let mut bytes = Vec::new();
            platform
                .open_file(file, Access::Read)?
                .read_to_end(&mut bytes)?;
            let start = bytes.get(..bytes.len().min(8)).unwrap_or_default();
            Ok(format!(
                "{} bytes, {:?}",
                bytes.len(),
                String::from_utf8_lossy(start)
            ))
        })();
        format!("used {} {done:?}", file.name())
    }

    #[allow(unsafe_code, reason = "a name that Java looks up")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_prismata_probe_Probe_open<'l>(
        mut env: EnvUnowned<'l>,
        _: JClass<'l>,
        name: JString<'l>,
        folder: JString<'l>,
    ) {
        env.with_env(|env| {
            let (name, folder) = (name.try_to_string(env)?, folder.try_to_string(env)?);
            open(env, &name, &folder)
        })
        .resolve::<ThrowRuntimeExAndDefault>();
    }

    #[allow(unsafe_code, reason = "a name that Java looks up")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_prismata_probe_Probe_start<'l>(
        mut env: EnvUnowned<'l>,
        _: JClass<'l>,
        services: JObject<'l>,
    ) {
        env.with_env(|env| start(env, &services))
            .resolve::<ThrowRuntimeExAndDefault>();
    }

    #[allow(unsafe_code, reason = "a name that Java looks up")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_prismata_probe_Probe_play<'l>(
        mut env: EnvUnowned<'l>,
        _: JClass<'l>,
        which: i32,
    ) {
        env.with_env(|env| play(env, which))
            .resolve::<ThrowRuntimeExAndDefault>();
    }

    /// Stops the notices, as closing the activity would.
    #[allow(unsafe_code, reason = "a name that Java looks up")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_prismata_probe_Probe_stop<'l>(_: EnvUnowned<'l>, _: JClass<'l>) {
        KEPT.set(None);
    }
}
