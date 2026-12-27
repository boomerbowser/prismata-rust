//! The library's own screen, read through AT-SPI as Orca reads it, on a bus of
//! the test's own with a pretend registry on it. Nothing of the machine is asked,
//! shown or changed.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::unused_self,
    reason = "a test: it may panic, and says what it saw"
)]

#[cfg(target_os = "linux")]
#[path = "../examples/common/shopping.rs"]
mod shopping;

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    if std::env::var_os("PRISMATA_OWN_BUS").is_none() {
        let this = std::env::current_exe().expect("this program");
        let done = std::process::Command::new("dbus-run-session")
            .args([
                "--",
                "sh",
                "-c",
                "AT_SPI_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS exec \"$0\"",
            ])
            .arg(this)
            .env("PRISMATA_OWN_BUS", "1")
            .status()
            .expect("dbus-run-session, of the package dbus");
        assert!(done.success());
        return;
    }
    asked::the_screen_is_read_and_worked();
    println!("linux_window: passed");
}

#[cfg(target_os = "linux")]
mod asked {
    use std::rc::Rc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use prismata_a11y::Source;
    use prismata_platform::linux::LinuxReader;
    use prismata_ui::access::Listened;
    use prismata_ui::{DeviceClass, Feel};
    use zbus::{Connection, OwnedObjectPath, interface};

    use super::shopping::Shown;

    const ROOT: &str = "/org/a11y/atspi/accessible/root";
    const HEADING: u32 = 83;
    const ENTRY: u32 = 79;
    const PASSWORD: u32 = 40;
    const LIST_ITEM: u32 = 32;
    type Place = (String, OwnedObjectPath);
    type Who = Arc<Mutex<Option<Place>>>;

    struct Status(bool);

    #[interface(name = "org.a11y.Status")]
    impl Status {
        #[zbus(property)]
        fn is_enabled(&self) -> bool {
            self.0
        }
    }

    /// Where an application says that it is there.
    struct Registry(Who);

    #[interface(name = "org.a11y.atspi.Socket")]
    impl Registry {
        fn embed(&self, #[zbus(connection)] bus: &Connection, plug: Place) -> (Place,) {
            *self.0.lock().unwrap() = Some(plug);
            let root = OwnedObjectPath::try_from(ROOT).unwrap();
            // One pair, and not two values, with the name that the bus gave it.
            let own = bus.unique_name().unwrap().to_string();
            ((own, root),)
        }
    }

    #[derive(Debug, Clone)]
    struct Heard {
        place: Place,
        name: String,
        /// As `atspi-constants.h` counts them.
        role: u32,
        inside: String,
    }

    enum Ask {
        Read,
        Press(Place),
    }

    /// Orca's part, on a thread of its own.
    async fn listen(asks: Receiver<Ask>, says: Sender<Vec<Heard>>) -> zbus::Result<()> {
        let who = Who::default();
        let bus = zbus::connection::Builder::session()
            .serve_at("/org/a11y/bus", Status(true))
            .serve_at(ROOT, Registry(Arc::clone(&who)))
            .name("org.a11y.Bus")
            .name("org.a11y.atspi.Registry")
            .build()
            .await?;
        let _ = says.send(Vec::new());
        loop {
            let ask = match asks.try_recv() {
                Ok(ask) => ask,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    pause().await;
                    continue;
                }
                Err(_) => return Ok(()),
            };
            let mut all = Vec::new();
            match ask {
                Ask::Press((to, path)) => {
                    let did: bool = bus
                        .call_method(
                            Some(&*to),
                            &path,
                            Some("org.a11y.atspi.Action"),
                            "DoAction",
                            &(0_i32,),
                        )
                        .await?
                        .body()
                        .deserialize()?;
                    assert!(did);
                }
                Ask::Read => {
                    let root = loop {
                        if let Some(root) = who.lock().unwrap().clone() {
                            break root;
                        }
                        pause().await;
                    };
                    read(&bus, root, &mut all).await?;
                }
            }
            let _ = says.send(all);
        }
    }

    async fn read(bus: &Connection, root: Place, all: &mut Vec<Heard>) -> zbus::Result<()> {
        const READ: Option<&str> = Some("org.a11y.atspi.Accessible");
        let mut waiting = vec![(root, String::new())];
        while let Some((place, inside)) = waiting.pop() {
            let (to, path) = (Some(place.0.as_str()), &place.1);
            // It may be gone by the time it is asked.
            let role = match bus.call_method(to, path, READ, "GetRole", &()).await {
                Ok(role) => role,
                Err(gone) => {
                    println!("  {path} is gone: {gone}");
                    continue;
                }
            };
            let role: u32 = role.body().deserialize()?;
            let name = bus
                .call_method(
                    to,
                    path,
                    Some("org.freedesktop.DBus.Properties"),
                    "Get",
                    &("org.a11y.atspi.Accessible", "Name"),
                )
                .await?;
            let name = String::try_from(name.body().deserialize::<zbus::OwnedVariant>()?)?;
            let children = bus.call_method(to, path, READ, "GetChildren", &()).await?;
            let children: Vec<Place> = children.body().deserialize()?;
            waiting.extend(children.into_iter().map(|child| (child, name.clone())));
            all.push(Heard {
                place,
                name,
                role,
                inside,
            });
        }
        Ok(())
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

    struct Bench {
        shown: Shown,
        reader: LinuxReader,
        woken: Arc<AtomicU32>,
        asks: Sender<Ask>,
        says: Receiver<Vec<Heard>>,
    }

    impl Bench {
        fn frame(&self) {
            self.reader.deliver();
            self.shown.lay_out(560.0, 440.0);
            self.reader.frame(1.0);
        }

        /// Asks, and goes on drawing until there is an answer.
        fn ask(&self, ask: Ask) -> Vec<Heard> {
            self.asks.send(ask).unwrap();
            let began = Instant::now();
            loop {
                self.frame();
                match self.says.recv_timeout(Duration::from_millis(5)) {
                    Ok(all) => return all,
                    Err(_) => assert!(began.elapsed() < Duration::from_secs(30), "no answer"),
                }
            }
        }

        /// What is read, once `there` is among it.
        fn read_with(&self, there: impl Fn(&Heard) -> bool) -> Vec<Heard> {
            let began = Instant::now();
            loop {
                let all = self.ask(Ask::Read);
                if all.iter().any(&there) {
                    return all;
                }
                assert!(
                    began.elapsed() < Duration::from_secs(20),
                    "it is not in {all:#?}"
                );
            }
        }
    }

    pub(super) fn the_screen_is_read_and_worked() {
        let ((asks, asked), (say, says)) = (channel(), channel());
        std::thread::spawn(move || {
            zbus::block_on(listen(asked, say)).expect("the pretend registry");
        });
        says.recv_timeout(Duration::from_secs(10))
            .expect("it starts");
        let shown = Shown::new(Feel::Desktop, DeviceClass::Desktop, None);
        let source: Rc<dyn Source> = Rc::new(Listened::new(&shown.screen));
        let woken = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&woken);
        let reader = LinuxReader::new(source, move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let bench = Bench {
            shown,
            reader,
            woken,
            asks,
            says,
        };
        bench.reader.focused(true);
        let all = bench.read_with(|h| h.name == "Bread");
        assert!(
            bench.woken.load(Ordering::SeqCst) > 0,
            "a frame is asked for"
        );
        for heard in &all {
            println!("  {} <{}> in <{}>", heard.role, heard.name, heard.inside);
        }
        let find = |name: &str, role: u32| {
            let is = |h: &&Heard| h.name == name && h.role == role;
            all.iter()
                .find(is)
                .unwrap_or_else(|| panic!("no {role} {name}"))
        };
        find("Shopping list", HEADING);
        find("Item name", ENTRY);
        find("Password", PASSWORD);
        assert_eq!(find("Bread", LIST_ITEM).inside, "Items");
        // What a swipe would do has a button of its own in each.
        let remove = all
            .iter()
            .find(|h| h.name == "Remove" && h.inside == "Bread")
            .expect("Remove, in Bread");
        bench.ask(Ask::Press(remove.place.clone()));
        let all = bench.read_with(|h| h.name == "Keep");
        assert!(
            all.iter().all(|h| h.name != "Add"),
            "beneath a dialog is nothing"
        );
        println!("ok reading");

        // Something that nobody asked for is a line that is read as it comes.
        bench.shown.screen.0.borrow_mut().announce("Saved", false);
        bench.read_with(|h| h.name == "Saved");
        println!("ok saying");
    }
}
