//! Linux's backend against a pretend desktop, on a bus of the test's own, so
//! nothing of the machine is asked, shown or changed.
//!
//! With `PRISMATA_DESKTOP=real` it asks the desktop that is there instead, and
//! says what it reads for a while.
#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "a test: it may panic, and says what it saw"
)]
#![allow(
    clippy::unused_self,
    clippy::used_underscore_binding,
    clippy::too_many_arguments,
    reason = "the portals' own methods, as the macro takes them"
)]

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    if std::env::var("PRISMATA_DESKTOP").as_deref() == Ok("real") {
        return desktop::real();
    }
    if std::env::var_os("PRISMATA_OWN_BUS").is_none() {
        let this = std::env::current_exe().expect("this program");
        let done = std::process::Command::new("dbus-run-session")
            .arg("--")
            .arg(this)
            .env("PRISMATA_OWN_BUS", "1")
            .status()
            .expect("dbus-run-session, of the package dbus");
        assert!(done.success());
        return;
    }
    desktop::nothing_is_there_without_a_desktop();
    let pretend = desktop::Pretend::start();
    desktop::settings_are_read_and_each_change_is_told(&pretend);
    desktop::panels_answer(&pretend);
    desktop::what_the_portals_are_asked(&pretend);
    println!("linux: 4 passed");
}

#[cfg(target_os = "linux")]
mod desktop {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use prismata_platform::linux::LinuxPlatform;
    use prismata_platform::service::{Item, Outcome};
    use prismata_platform::settings::{Scheme, SystemSettings};
    use prismata_platform::{Panel, Platform, Refusal, Watcher};
    use zbus::message::Header;
    use zbus::object_server::SignalEmitter;
    use zbus::{Connection, OwnedFd, OwnedObjectPath, OwnedVariant, Variant, fdo, interface};

    const DESKTOP: &str = "/org/freedesktop/portal/desktop";
    const LOOK: &str = "org.freedesktop.appearance";
    const GNOME: &str = "org.gnome.desktop.interface";

    type Options = HashMap<String, OwnedVariant>;
    type Values = Arc<Mutex<HashMap<(String, String), OwnedVariant>>>;

    /// What the person at the pretend desktop does with the next panel, and
    /// what each panel was asked.
    #[derive(Clone, Default)]
    struct Person {
        does: Arc<Mutex<Vec<(u32, Options)>>>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Person {
        /// Answers as a portal does: a path now, and a signal there later.
        async fn request(
            &self,
            bus: &Connection,
            header: &Header<'_>,
            options: &Options,
            what: String,
        ) -> fdo::Result<OwnedObjectPath> {
            self.asked.lock().expect("a lock").push(what);
            let word = options.get("handle_token").expect("a word of its own");
            let word = String::try_from(word.clone()).expect("a text");
            let who = header.sender().expect("a sender").to_string();
            let who = who.trim_start_matches(':').replace('.', "_");
            let path = format!("{DESKTOP}/request/{who}/{word}");
            let (how, results) = self
                .does
                .lock()
                .expect("a lock")
                .pop()
                .unwrap_or((1, Options::new()));
            // At once: before the call has even come back.
            bus.emit_signal(
                header.sender().cloned(),
                path.as_str(),
                "org.freedesktop.portal.Request",
                "Response",
                &(how, results),
            )
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
            OwnedObjectPath::try_from(path).map_err(|e| fdo::Error::Failed(e.to_string()))
        }
    }

    struct Settings(Values);

    #[interface(name = "org.freedesktop.portal.Settings")]
    impl Settings {
        fn read_one(&self, space: String, key: String) -> fdo::Result<OwnedVariant> {
            let all = self.0.lock().expect("a lock");
            all.get(&(space, key))
                .cloned()
                .ok_or_else(|| fdo::Error::Failed("not found".into()))
        }

        #[zbus(signal)]
        async fn setting_changed(
            emitter: &SignalEmitter<'_>,
            space: &str,
            key: &str,
            value: Variant<'_>,
        ) -> zbus::Result<()>;
    }

    struct FileChooser(Person);

    #[interface(name = "org.freedesktop.portal.FileChooser")]
    impl FileChooser {
        #[zbus(property, name = "version")]
        fn version(&self) -> u32 {
            4
        }

        async fn open_file(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            window: String,
            _title: String,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            let on = |key| options.get(key).and_then(|v| bool::try_from(v).ok());
            let what = format!(
                "open {window} many {:?} folder {:?} filters {:?}",
                on("multiple"),
                on("directory"),
                options.get("filters").map(|f| f.to_string())
            );
            self.0.request(bus, &header, &options, what).await
        }

        async fn save_file(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            _window: String,
            _title: String,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            let name = options.get("current_name").map(|n| n.to_string());
            self.0
                .request(bus, &header, &options, format!("save {name:?}"))
                .await
        }
    }

    struct OpenUri(Person);

    #[interface(name = "org.freedesktop.portal.OpenURI")]
    impl OpenUri {
        #[zbus(property, name = "version")]
        fn version(&self) -> u32 {
            4
        }

        #[zbus(name = "OpenURI")]
        async fn open_uri(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            _window: String,
            address: String,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            self.0
                .request(bus, &header, &options, format!("link {address}"))
                .await
        }

        async fn open_file(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            _window: String,
            file: OwnedFd,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            let what = format!("file {:?}", contents(file));
            self.0.request(bus, &header, &options, what).await
        }
    }

    struct Print(Person);

    #[interface(name = "org.freedesktop.portal.Print")]
    impl Print {
        #[zbus(property, name = "version")]
        fn version(&self) -> u32 {
            3
        }

        async fn prepare_print(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            _window: String,
            title: String,
            _settings: Options,
            _paper: Options,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            self.0
                .request(bus, &header, &options, format!("prepare {title}"))
                .await
        }

        async fn print(
            &self,
            #[zbus(connection)] bus: &Connection,
            #[zbus(header)] header: Header<'_>,
            _window: String,
            _title: String,
            file: OwnedFd,
            options: Options,
        ) -> fdo::Result<OwnedObjectPath> {
            let token = options.get("token").and_then(|t| u32::try_from(t).ok());
            let what = format!("print {token:?} {:?}", contents(file));
            self.0.request(bus, &header, &options, what).await
        }
    }

    fn contents(file: OwnedFd) -> String {
        use std::io::Read as _;
        let mut said = String::new();
        std::fs::File::from(std::os::fd::OwnedFd::from(file))
            .read_to_string(&mut said)
            .expect("a file that is open");
        said
    }

    struct Power(bool);

    #[interface(name = "org.freedesktop.portal.PowerProfileMonitor")]
    impl Power {
        #[zbus(property, name = "power-saver-enabled")]
        fn saving(&self) -> bool {
            self.0
        }
    }

    struct Access(bool);

    #[interface(name = "org.a11y.Status")]
    impl Access {
        #[zbus(property)]
        fn screen_reader_enabled(&self) -> bool {
            self.0
        }
    }

    enum Do {
        Set(&'static str, &'static str, Option<OwnedVariant>),
        Save(bool),
        Speak(bool),
    }

    /// The pretend desktop, on a thread of its own.
    pub(super) struct Pretend {
        person: Person,
        change: Sender<Do>,
        changed: Receiver<()>,
    }

    impl Pretend {
        pub(super) fn start() -> Self {
            let person = Person::default();
            let (change, changes) = channel();
            let (tell, done) = channel();
            let here = person.clone();
            std::thread::spawn(move || {
                zbus::block_on(serve(here, &changes, &tell)).expect("the pretend desktop");
            });
            done
                .recv_timeout(Duration::from_secs(10))
                .expect("it starts");
            Self {
                person,
                change,
                changed: done,
            }
        }

        fn change(&self, what: Do) {
            self.change.send(what).expect("it runs");
            self.changed
                .recv_timeout(Duration::from_secs(10))
                .expect("it is done");
        }

        fn will(&self, how: u32, results: Options) {
            self.person
                .does
                .lock()
                .expect("a lock")
                .insert(0, (how, results));
        }
    }

    async fn serve(person: Person, changes: &Receiver<Do>, tell: &Sender<()>) -> zbus::Result<()> {
        const ACCESS: &str = "/org/a11y/bus";
        let values = Values::default();
        for (space, key, value) in [
            (LOOK, "color-scheme", Variant::from(2_u32)),
            (LOOK, "contrast", 0_u32.into()),
            (LOOK, "accent-color", (0.25, 0.5, 0.75).into()),
            (GNOME, "enable-animations", true.into()),
            (GNOME, "text-scaling-factor", 1.0.into()),
        ] {
            let value = OwnedVariant::try_from(value)?;
            values
                .lock()
                .expect("a lock")
                .insert((space.into(), key.into()), value);
        }
        let bus = zbus::connection::Builder::session()
            .serve_at(DESKTOP, Settings(Arc::clone(&values)))
            .serve_at(DESKTOP, FileChooser(person.clone()))
            .serve_at(DESKTOP, OpenUri(person.clone()))
            .serve_at(DESKTOP, Print(person))
            .serve_at(DESKTOP, Power(false))
            .serve_at(ACCESS, Access(false))
            .name("org.freedesktop.portal.Desktop")
            .name("org.a11y.Bus")
            .build()
            .await?;
        let _ = tell.send(());
        // The bus's work runs on this thread too, so waiting has to give way.
        loop {
            let what = match changes.try_recv() {
                Ok(what) => what,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    pause().await;
                    continue;
                }
                Err(_) => return Ok(()),
            };
            match what {
                Do::Set(space, key, value) => {
                    let which = (space.to_owned(), key.to_owned());
                    let said = value.clone().unwrap_or_else(|| {
                        OwnedVariant::try_from(Variant::from(0_u32)).expect("a number")
                    });
                    {
                        let mut all = values.lock().expect("a lock");
                        match value {
                            Some(value) => all.insert(which, value),
                            None => all.remove(&which),
                        };
                    }
                    let server = bus
                        .object_server()
                        .interface::<_, Settings>(DESKTOP)
                        .await?;
                    Settings::setting_changed(server.signal_emitter(), space, key, said.into())
                        .await?;
                }
                Do::Save(on) => {
                    let server = bus.object_server().interface::<_, Power>(DESKTOP).await?;
                    server.get_mut().await.0 = on;
                    server
                        .get()
                        .await
                        .power_saver_enabled_changed(server.signal_emitter())
                        .await?;
                }
                Do::Speak(on) => {
                    let server = bus.object_server().interface::<_, Access>(ACCESS).await?;
                    server.get_mut().await.0 = on;
                    server
                        .get()
                        .await
                        .screen_reader_enabled_changed(server.signal_emitter())
                        .await?;
                }
            }
            let _ = tell.send(());
        }
    }

    /// Gives way for a moment.
    async fn pause() {
        let began = Instant::now();
        std::future::poll_fn(|context| {
            if began.elapsed() > Duration::from_millis(5) {
                return std::task::Poll::Ready(());
            }
            std::thread::sleep(Duration::from_millis(1));
            context.waker().wake_by_ref();
            std::task::Poll::Pending
        })
        .await;
    }

    /// The library's platform, and what wakes this thread for it.
    struct Mine {
        platform: LinuxPlatform,
        woken: Receiver<()>,
    }

    impl Mine {
        fn new() -> Self {
            let (wake, woken) = channel();
            let wake = Mutex::new(wake);
            let platform = LinuxPlatform::new("x11:1a2b", move || {
                let _ = wake.lock().expect("a lock").send(());
            });
            Self { platform, woken }
        }

        /// Delivers what comes until `done`, or ten seconds.
        fn until(&self, mut done: impl FnMut() -> bool) -> bool {
            let end = Instant::now() + Duration::from_secs(10);
            while !done() {
                let left = end.saturating_duration_since(Instant::now());
                if self.woken.recv_timeout(left).is_err() {
                    return false;
                }
                self.platform.deliver();
            }
            true
        }

        fn ask(&self, panel: Panel) -> Result<Outcome, Refusal> {
            let name = format!("{panel:?}");
            let reply = Rc::new(RefCell::new(Vec::new()));
            let to = Rc::clone(&reply);
            self.platform
                .open(panel, Box::new(move |r| to.borrow_mut().push(r)));
            assert!(
                self.until(|| !reply.borrow().is_empty()),
                "{name}: no answer"
            );
            assert_eq!(reply.borrow().len(), 1, "{name}");
            reply.take().remove(0)
        }
    }

    pub(super) fn nothing_is_there_without_a_desktop() {
        let began = Instant::now();
        let mine = Mine::new();
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "{:?}",
            began.elapsed()
        );
        let has = mine.platform.capabilities();
        assert!(!has.open_file && !has.share && !has.print && !has.notify);
        assert_eq!(mine.platform.settings().read(), SystemSettings::default());
        assert_eq!(mine.ask(Panel::ChooseFolder), Err(Refusal::Unsupported));
    }

    pub(super) fn settings_are_read_and_each_change_is_told(pretend: &Pretend) {
        let mine = Mine::new();
        let now = mine.platform.settings().read();
        println!("{:?}\n{now:?}", mine.platform.capabilities());
        assert_eq!(now.scheme, Some(Scheme::Light));
        assert_eq!(
            (now.reduced_motion, now.more_contrast),
            (Some(false), Some(false))
        );
        assert_eq!(
            (now.text_scale, now.screen_reader),
            (Some(1.0), Some(false))
        );
        assert_eq!(
            (now.power_saving, now.reduced_transparency),
            (Some(false), None)
        );
        let accent = now.accent.expect("an accent colour");
        assert_eq!([accent.red, accent.green, accent.blue], [0.25, 0.5, 0.75]);

        let seen: Rc<RefCell<Vec<SystemSettings>>> = Rc::default();
        let heard = Rc::new(RefCell::new(0_u32));
        let count = Rc::clone(&heard);
        let settings = mine.platform.settings();
        let notices = settings.on_notice(Box::new(move || {
            let mut count = count.borrow_mut();
            *count = count.saturating_add(1);
        }));
        let mut watcher = Watcher::new(settings);
        let value = |v: Variant<'static>| Some(OwnedVariant::try_from(v).expect("a value"));
        let mut told = |what: &str, change: Do, want: &dyn Fn(&SystemSettings) -> bool| {
            pretend.change(change);
            let right = mine.until(|| {
                seen.borrow_mut().extend(watcher.look(settings));
                seen.borrow().last().is_some_and(want)
            });
            assert!(right, "{what}: {:?}", settings.read());
            println!("  told: {what}");
        };
        told(
            "dark",
            Do::Set(LOOK, "color-scheme", value(1_u32.into())),
            &|s| s.scheme == Some(Scheme::Dark),
        );
        told(
            "contrast",
            Do::Set(LOOK, "contrast", value(1_u32.into())),
            &|s| s.more_contrast == Some(true),
        );
        told(
            "larger text",
            Do::Set(GNOME, "text-scaling-factor", value(1.5.into())),
            &|s| s.text_scale == Some(1.5),
        );
        told(
            "GNOME's stillness",
            Do::Set(GNOME, "enable-animations", value(false.into())),
            &|s| s.reduced_motion == Some(true),
        );
        told(
            "no such setting",
            Do::Set(GNOME, "enable-animations", None),
            &|s| s.reduced_motion.is_none(),
        );
        // KDE keeps the number as text.
        let kde = "org.kde.kdeglobals.KDE";
        told(
            "KDE's stillness",
            Do::Set(kde, "AnimationDurationFactor", value("0".into())),
            &|s| s.reduced_motion == Some(true),
        );
        told(
            "no accent",
            Do::Set(LOOK, "accent-color", value((-1.0, -1.0, -1.0).into())),
            &|s| s.accent.is_none(),
        );
        told("power saving", Do::Save(true), &|s| {
            s.power_saving == Some(true)
        });
        told("a screen reader", Do::Speak(true), &|s| {
            s.screen_reader == Some(true)
        });

        drop(notices);
        let last = *heard.borrow();
        pretend.change(Do::Save(false));
        assert!(mine.until(|| settings.read().power_saving == Some(false)));
        mine.platform.deliver();
        assert_eq!(*heard.borrow(), last, "a dropped listener was called");
    }

    fn uris(all: &[&str]) -> Options {
        let all: Vec<String> = all.iter().map(|u| (*u).to_owned()).collect();
        let all = OwnedVariant::try_from(Variant::from(all)).expect("a list");
        HashMap::from([("uris".to_owned(), all)])
    }

    pub(super) fn panels_answer(pretend: &Pretend) {
        let mine = Mine::new();
        let files = |paths: &[&str]| {
            Ok(Outcome::Files(
                paths.iter().map(|p| PathBuf::from(p).into()).collect(),
            ))
        };
        let many = || Panel::OpenFile {
            kinds: vec!["image/*".into(), "text/plain".into()],
            many: true,
        };
        pretend.will(0, uris(&["file:///tmp/a%20b.png", "file:///tmp/c.txt"]));
        assert_eq!(mine.ask(many()), files(&["/tmp/a b.png", "/tmp/c.txt"]));
        pretend.will(1, Options::new());
        assert_eq!(mine.ask(many()), Err(Refusal::Cancelled));
        pretend.will(2, Options::new());
        assert_eq!(mine.ask(many()), Err(Refusal::Failed));
        pretend.will(0, uris(&["file:///tmp"]));
        assert_eq!(mine.ask(Panel::ChooseFolder), files(&["/tmp"]));
        pretend.will(
            0,
            uris(&["file:///1.png", "file:///2.png", "file:///3.png"]),
        );
        assert_eq!(
            mine.ask(Panel::ChoosePhotos { most: Some(2) }),
            files(&["/1.png", "/2.png"])
        );
        pretend.will(0, uris(&["file:///tmp/List.txt"]));
        let save = Panel::SaveFile {
            name: "List.txt".into(),
        };
        assert_eq!(mine.ask(save), files(&["/tmp/List.txt"]));

        let share = |item| Panel::Share {
            items: vec![item],
            from: None,
        };
        let dir = std::env::temp_dir().join(format!("prismata-linux-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let (list, pdf) = (dir.join("List.txt"), dir.join("List.pdf"));
        std::fs::write(&list, "Bread").expect("a file");
        std::fs::write(&pdf, "%PDF-1.7 Bread").expect("a file");
        pretend.will(0, Options::new());
        assert_eq!(
            mine.ask(share(Item::Link("https://example.com".into()))),
            Ok(Outcome::Done)
        );
        pretend.will(0, Options::new());
        assert_eq!(
            mine.ask(share(Item::File(list.clone().into()))),
            Ok(Outcome::Done)
        );
        assert_eq!(
            mine.ask(share(Item::Text("Bread".into()))),
            Err(Refusal::Unsupported)
        );

        let token = OwnedVariant::try_from(Variant::from(7_u32)).expect("a number");
        pretend.will(0, HashMap::from([("token".to_owned(), token)]));
        pretend.will(0, Options::new());
        let print = |file: PathBuf| Panel::Print {
            item: Item::File(file.into()),
        };
        assert_eq!(mine.ask(print(pdf)), Ok(Outcome::Done));
        assert_eq!(mine.ask(print(list)), Err(Refusal::Unsupported));
        std::fs::remove_dir_all(&dir).expect("the folder goes");
        let confirm = Panel::ConfirmPerson {
            reason: "To see the list".into(),
        };
        assert_eq!(mine.ask(confirm), Err(Refusal::Unsupported));
    }

    pub(super) fn what_the_portals_are_asked(pretend: &Pretend) {
        let asked = pretend.person.asked.lock().expect("a lock");
        for line in &*asked {
            println!("  asked: {line}");
        }
        let has = |parts: &[&str]| asked.iter().any(|a| parts.iter().all(|p| a.contains(p)));
        assert!(has(&[
            "open x11:1a2b",
            "many Some(true)",
            "folder Some(false)",
            "image/*",
            "text/plain"
        ]));
        assert!(has(&["open", "folder Some(true)", "filters None"]));
        assert!(has(&["save", "List.txt"]));
        assert!(has(&["link https://example.com"]) && has(&["file \"Bread\""]));
        assert!(has(&["prepare List.pdf"]) && has(&["print Some(7) \"%PDF-1.7 Bread\""]));
    }

    /// Says what the desktop that is there says, and every change, for as many
    /// seconds as `PRISMATA_SECONDS`.
    pub(super) fn real() {
        let mine = Mine::new();
        println!("{:?}", mine.platform.capabilities());
        println!("settings {:?}", mine.platform.settings().read());
        let mut watcher = Watcher::new(mine.platform.settings());
        let seconds = std::env::var("PRISMATA_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok());
        let end = Instant::now() + Duration::from_secs(seconds.unwrap_or(1));
        while Instant::now() < end {
            if mine.woken.recv_timeout(Duration::from_millis(200)).is_ok() {
                mine.platform.deliver();
                if let Some(now) = watcher.look(mine.platform.settings()) {
                    println!("changed {now:?}");
                }
            }
        }
    }
}
