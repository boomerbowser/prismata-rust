//! The panels Android draws, asked through `Panels.java` and `Printing.java`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read as _};
use std::os::fd::{FromRawFd as _, IntoRawFd as _, RawFd};

use jni::objects::{JClass, JObject, JObjectArray, JString};
use jni::sys::{jint, jlong};
use jni::{Env, EnvUnowned, jni_sig, jni_str};

use super::{Asked, Java};
use crate::document::{self, Access, Document};
use crate::service::{Answer, Item, Outcome, Panel, Refusal};

type Texts<'l> = JObjectArray<'l, JString<'l>>;

thread_local! {
    static WAITING: RefCell<HashMap<jlong, Answer>> = RefCell::default();
    static NEXT: Cell<jlong> = const { Cell::new(0) };
}

fn wait(answer: Answer) -> jlong {
    let ticket = NEXT.get();
    NEXT.set(ticket.wrapping_add(1));
    WAITING.with_borrow_mut(|w| w.insert(ticket, answer));
    ticket
}

/// Answers. A second answer is not heard.
fn answer(ticket: jlong, reply: Result<Outcome, Refusal>) {
    let waiting = WAITING.with_borrow_mut(|w| w.remove(&ticket));
    if let Some(waiting) = waiting {
        waiting(reply);
    }
}

fn texts<'l>(env: &mut Env<'l>, list: &[String]) -> Asked<Texts<'l>> {
    let empty = env.new_string("")?;
    let out = Texts::new(env, list.len(), &empty)?;
    for (i, text) in list.iter().enumerate() {
        let text = env.new_string(text)?;
        out.set_element(env, i, &text)?;
    }
    Ok(out)
}

fn strings<'l>(env: &mut Env<'l>, list: &Texts<'l>) -> Asked<Vec<String>> {
    let mut out = Vec::new();
    for i in 0..list.len(env)? {
        out.push(list.get_element(env, i)?.try_to_string(env)?);
    }
    Ok(out)
}

/// The Java object that opens panels.
fn panels<'l>(env: &mut Env<'l>, services: &JObject<'_>) -> Asked<JObject<'l>> {
    env.call_method(
        services,
        jni_str!("panels"),
        jni_sig!("()Lprismata/platform/Panels;"),
        &[],
    )?
    .l()
}

/// Opens `panel`; `answer` is called once.
pub(super) fn open(java: &Java, panel: &Panel, answer_to: Answer) {
    let ticket = wait(answer_to);
    if let Panel::Print { item } = panel {
        return print(java, ticket, item);
    }
    let asked = java.ask(|env, services| ask(env, services, ticket, panel));
    if asked.is_none() {
        answer(ticket, Err(Refusal::Failed));
    }
}

fn ask(env: &mut Env<'_>, services: &JObject<'_>, ticket: jlong, panel: &Panel) -> Asked<()> {
    let to = panels(env, services)?;
    match panel {
        Panel::OpenFile { kinds, many } => {
            let kinds = texts(env, kinds)?;
            env.call_method(
                &to,
                jni_str!("openFile"),
                jni_sig!("(J[Ljava/lang/String;Z)V"),
                &[ticket.into(), (&kinds).into(), (*many).into()],
            )?;
        }
        Panel::SaveFile { name } => {
            let name = env.new_string(name)?;
            env.call_method(
                &to,
                jni_str!("saveFile"),
                jni_sig!("(JLjava/lang/String;)V"),
                &[ticket.into(), (&name).into()],
            )?;
        }
        Panel::ChooseFolder => {
            env.call_method(
                &to,
                jni_str!("chooseFolder"),
                jni_sig!("(J)V"),
                &[ticket.into()],
            )?;
        }
        Panel::ChoosePhotos { most } => {
            let most = most.map_or(0, |n| jint::try_from(n).unwrap_or(jint::MAX));
            env.call_method(
                &to,
                jni_str!("choosePhotos"),
                jni_sig!("(JI)V"),
                &[ticket.into(), most.into()],
            )?;
        }
        Panel::Share { items, .. } => {
            let mut words = Vec::new();
            let mut files = Vec::new();
            for item in items {
                match item {
                    Item::Text(text) | Item::Link(text) => words.push(text.as_str()),
                    Item::File(file) => files.push(address(env, &to, file)?),
                }
            }
            let words = env.new_string(words.join("\n"))?;
            let files = texts(env, &files)?;
            env.call_method(
                &to,
                jni_str!("share"),
                jni_sig!("(JLjava/lang/String;[Ljava/lang/String;)V"),
                &[ticket.into(), (&words).into(), (&files).into()],
            )?;
        }
        Panel::LeaveToNotify => {
            env.call_method(
                &to,
                jni_str!("leaveToNotify"),
                jni_sig!("(J)V"),
                &[ticket.into()],
            )?;
        }
        Panel::ConfirmPerson { reason } => {
            let reason = env.new_string(reason)?;
            env.call_method(
                &to,
                jni_str!("confirmPerson"),
                jni_sig!("(JLjava/lang/String;)V"),
                &[ticket.into(), (&reason).into()],
            )?;
        }
        // Printing reads its file first, and goes by `print`.
        Panel::Print { .. } => {}
    }
    Ok(())
}

/// Where another application may read `file`.
fn address(env: &mut Env<'_>, panels: &JObject<'_>, file: &Document) -> Asked<String> {
    if let Some(address) = file.address() {
        return Ok(address.to_owned());
    }
    let path = file.path().unwrap_or(std::path::Path::new(""));
    let path = env.new_string(path.to_string_lossy())?;
    let lent = env
        .call_method(
            panels,
            jni_str!("lend"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            &[(&path).into()],
        )?
        .l()?;
    env.cast_local::<JString<'_>>(lent)?.try_to_string(env)
}

// ---------------------------------------------------------------- printing

/// What is printed: words, or a file the system draws.
enum Sheet {
    Words(String),
    File(File, &'static str),
}

/// A PDF and a picture are known by how they begin, because a document's name
/// may say nothing.
fn sheet(mut file: File) -> io::Result<Option<Sheet>> {
    const PDF: &[u8] = b"%PDF-";
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let kind = if bytes.starts_with(PDF) {
        "application/pdf"
    } else if let Ok(words) = String::from_utf8(bytes) {
        return Ok(Some(Sheet::Words(words)));
    } else {
        "image/*"
    };
    io::Seek::rewind(&mut file)?;
    Ok(Some(Sheet::File(file, kind)))
}

fn print(java: &Java, ticket: jlong, item: &Item) {
    let (name, sheet) = match item {
        Item::Text(text) | Item::Link(text) => {
            let name = text.lines().next().unwrap_or_default().to_owned();
            (name, Ok(Some(Sheet::Words(text.clone()))))
        }
        Item::File(file) => (
            file.name().to_owned(),
            open_file(java, file, Access::Read).and_then(sheet),
        ),
    };
    let Ok(Some(sheet)) = sheet else {
        return answer(ticket, Err(Refusal::NothingSetUp));
    };
    let asked = java.ask(|env, services| {
        // A job has to have a name.
        let name = env.new_string(if name.is_empty() { "-" } else { &name })?;
        let (words, file, kind) = match sheet {
            Sheet::Words(words) => (env.new_string(words)?, -1, ""),
            // The descriptor is Java's from here on.
            Sheet::File(file, kind) => (JString::null(), file.into_raw_fd(), kind),
        };
        let kind = env.new_string(kind)?;
        env.call_method(
            services,
            jni_str!("print"),
            jni_sig!("(JLjava/lang/String;Ljava/lang/String;ILjava/lang/String;)V"),
            &[
                ticket.into(),
                (&name).into(),
                (&words).into(),
                file.into(),
                (&kind).into(),
            ],
        )?;
        Ok(())
    });
    if asked.is_none() {
        answer(ticket, Err(Refusal::Failed));
    }
}

// --------------------------------------------------------------- documents

fn unreachable_now() -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        "Android no longer gives this document",
    )
}

pub(super) fn open_file(java: &Java, file: &Document, access: Access) -> io::Result<File> {
    let Some(address) = file.address() else {
        return document::open_file(file, access);
    };
    let descriptor: RawFd = java
        .ask(|env, services| {
            let to = panels(env, services)?;
            let address = env.new_string(address)?;
            // "t" leaves nothing of what was there.
            let mode = env.new_string(match access {
                Access::Read => "r",
                Access::Write => "wt",
            })?;
            env.call_method(
                &to,
                jni_str!("open"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)I"),
                &[(&address).into(), (&mode).into()],
            )?
            .i()
        })
        .ok_or_else(unreachable_now)?;
    // SAFETY: Java detached this descriptor from its own object just now, so
    // it is open and nothing else closes it.
    #[allow(unsafe_code, reason = "taking over a descriptor")]
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

pub(super) fn list(java: &Java, folder: &Document) -> io::Result<Vec<Document>> {
    let Some(address) = folder.address() else {
        return document::list(folder);
    };
    let found = java
        .ask(|env, services| {
            let to = panels(env, services)?;
            let address = env.new_string(address)?;
            let found = env
                .call_method(
                    &to,
                    jni_str!("list"),
                    jni_sig!("(Ljava/lang/String;)[Ljava/lang/String;"),
                    &[(&address).into()],
                )?
                .l()?;
            let found = env.cast_local::<Texts<'_>>(found)?;
            strings(env, &found)
        })
        .ok_or_else(unreachable_now)?;
    let mut rows = found.into_iter();
    let mut out = Vec::new();
    while let (Some(name), Some(address)) = (rows.next(), rows.next()) {
        out.push(Document::at_address(name, address));
    }
    out.sort_by(|a, b| a.name().cmp(b.name()));
    Ok(out)
}

// ------------------------------------------------------------- the answers

/// `Panels.reply(long, int, String[], String[])`. Java finds it by this name.
#[allow(unsafe_code, reason = "a name that Java looks up")]
#[unsafe(no_mangle)]
extern "system" fn Java_prismata_platform_Panels_reply<'l>(
    mut env: EnvUnowned<'l>,
    _: JClass<'l>,
    ticket: jlong,
    said: jint,
    names: Texts<'l>,
    addresses: Texts<'l>,
) {
    env.with_env(|env| -> Asked<()> {
        let reply = match said {
            0 => {
                let names = strings(env, &names)?;
                let addresses = strings(env, &addresses)?;
                Ok(Outcome::Files(
                    names
                        .into_iter()
                        .zip(addresses)
                        .map(|(name, address)| Document::at_address(name, address))
                        .collect(),
                ))
            }
            1 => Ok(Outcome::Done),
            2 => Err(Refusal::Cancelled),
            3 => Err(Refusal::Denied),
            4 => Err(Refusal::Undeclared),
            5 => Err(Refusal::NothingSetUp),
            7 => Err(Refusal::Unsupported),
            _ => Err(Refusal::Failed),
        };
        answer(ticket, reply);
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}
