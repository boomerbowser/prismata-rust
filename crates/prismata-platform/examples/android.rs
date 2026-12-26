//! Says what `android::AndroidPlatform` reads, and again at every change. Run
//! by `tools/emulator.sh`, which changes the settings and checks what is said.
//! Everything goes to Android's log under `prismata`.

#[cfg(target_os = "android")]
mod probe {
    use std::cell::RefCell;

    use jni::objects::{JClass, JObject};
    use jni::{Env, EnvUnowned, errors::ThrowRuntimeExAndDefault, jni_sig, jni_str};
    use prismata_core::haptics::Cue;
    use prismata_platform::android::AndroidPlatform;
    use prismata_platform::settings::Notices;
    use prismata_platform::{Platform, Watcher};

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
