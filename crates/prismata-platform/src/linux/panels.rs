//! The panels a desktop draws, asked through its portals (design 04 §4.5).

use std::collections::HashMap;
use std::fs::File;
use std::io::Read as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zbus::{Connection, DynamicType, Error, Fd, OwnedObjectPath, OwnedVariant, Variant};

use super::bus::{self, DESKTOP, PORTAL};
use crate::document::{self, Access, Document};
use crate::service::{Item, Outcome, Panel, Refusal};

type Reply = Result<Outcome, Refusal>;
type Options<'a> = HashMap<&'a str, Variant<'a>>;
type Results = HashMap<String, OwnedVariant>;

/// Asks, and waits for the person. On a thread of its own.
pub(super) fn ask(panel: &Panel, window: &str) -> Reply {
    zbus::block_on(async {
        let bus = bus::session().await.map_err(|e| refusal(&e))?;
        let portal = Portal { bus, window };
        match panel {
            Panel::OpenFile { kinds, many } => portal.choose(kinds, *many, false).await,
            Panel::ChooseFolder => portal.choose(&[], false, true).await,
            Panel::ChoosePhotos { most } => {
                let kinds = ["image/*".to_owned(), "video/*".to_owned()];
                let reply = portal.choose(&kinds, *most != Some(1), false).await?;
                // The portal has no limit of its own.
                Ok(match (reply, most) {
                    (Outcome::Files(mut files), Some(most)) => {
                        files.truncate(usize::try_from(*most).unwrap_or(usize::MAX));
                        Outcome::Files(files)
                    }
                    (reply, _) => reply,
                })
            }
            Panel::SaveFile { name } => portal.save(name).await,
            Panel::Share { items, .. } => portal.share(items).await,
            Panel::Print { item } => portal.print(item).await,
            Panel::LeaveToNotify | Panel::ConfirmPerson { .. } => Err(Refusal::Unsupported),
        }
    })
}

/// D-Bus's own reason, as a kind.
fn refusal(why: &Error) -> Refusal {
    let name = match why {
        Error::MethodError(name, ..) => name.as_str().to_owned(),
        Error::FDO(why) => why.to_string(),
        _ => return Refusal::Failed,
    };
    let missing = [
        "UnknownMethod",
        "UnknownInterface",
        "ServiceUnknown",
        "NameHasNoOwner",
    ];
    if missing.iter().any(|m| name.contains(m)) {
        Refusal::Unsupported
    } else {
        Refusal::Failed
    }
}

struct Portal<'a> {
    bus: Connection,
    window: &'a str,
}

impl Portal<'_> {
    /// Calls a method that opens a panel, and waits for what the person did.
    ///
    /// The answer comes as a signal at a path made from this connection's name
    /// and a word of ours. So it is listened for before the call: a panel may
    /// close before the call comes back.
    async fn request<B>(
        &self,
        interface: &str,
        method: &str,
        body: impl FnOnce(Options<'static>) -> B,
    ) -> Result<Results, Refusal>
    where
        B: serde::Serialize + DynamicType,
    {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        const REQUEST: &str = "org.freedesktop.portal.Request";
        const RESPONSE: &str = "Response";
        let failed = |e: Error| refusal(&e);
        let word = format!("prismata{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let me = self.bus.unique_name().ok_or(Refusal::Failed)?.to_string();
        let me = me.trim_start_matches(':').replace('.', "_");
        let path = format!("{DESKTOP}/request/{me}/{word}");
        let mut answers = vec![
            bus::signals(&self.bus, &path, REQUEST, RESPONSE)
                .await
                .map_err(failed)?,
        ];
        let options = HashMap::from([("handle_token", Variant::from(word))]);
        let interface = format!("org.freedesktop.portal.{interface}");
        let reply = self
            .bus
            .call_method(
                Some(PORTAL),
                DESKTOP,
                Some(interface.as_str()),
                method,
                &body(options),
            )
            .await
            .map_err(failed)?;
        // Before version 0.9 the portal chose the path itself.
        let given: OwnedObjectPath = reply.body().deserialize().map_err(failed)?;
        if given.as_str() != path {
            answers.push(
                bus::signals(&self.bus, given.as_str(), REQUEST, RESPONSE)
                    .await
                    .map_err(failed)?,
            );
        }
        let answer = bus::next(&mut answers).await.ok_or(Refusal::Failed)?;
        let (how, results): (u32, Results) = answer.body().deserialize().map_err(failed)?;
        match how {
            0 => Ok(results),
            1 => Err(Refusal::Cancelled),
            _ => Err(Refusal::Failed),
        }
    }

    async fn choose(&self, kinds: &[String], many: bool, folder: bool) -> Reply {
        let results = self
            .request("FileChooser", "OpenFile", |mut options| {
                options.insert("multiple", many.into());
                options.insert("directory", folder.into());
                if !kinds.is_empty() {
                    options.insert("filters", vec![filter(kinds)].into());
                }
                (self.window, "", options)
            })
            .await?;
        chosen(&results)
    }

    async fn save(&self, name: &str) -> Reply {
        let name = name.to_owned();
        let results = self
            .request("FileChooser", "SaveFile", |mut options| {
                options.insert("current_name", name.into());
                (self.window, "", options)
            })
            .await?;
        chosen(&results)
    }

    /// Linux has no panel for sharing. A link or a file is handed to an
    /// application the person picks; words are the component's to copy.
    async fn share(&self, items: &[Item]) -> Reply {
        let [item] = items else {
            return Err(Refusal::Unsupported);
        };
        match item {
            Item::Text(_) => return Err(Refusal::Unsupported),
            Item::Link(link) => {
                self.request("OpenURI", "OpenURI", |mut options| {
                    options.insert("ask", true.into());
                    (self.window, link.as_str(), options)
                })
                .await?;
            }
            Item::File(file) => {
                let file = document::open_file(file, Access::Read).map_err(|_| Refusal::Failed)?;
                self.request("OpenURI", "OpenFile", |mut options| {
                    options.insert("ask", true.into());
                    (self.window, Fd::from(&file), options)
                })
                .await?;
            }
        }
        Ok(Outcome::Done)
    }

    /// The portal prints a PDF. Words and pictures become one once the library
    /// can draw them (F-06).
    async fn print(&self, item: &Item) -> Reply {
        const PDF: &[u8] = b"%PDF-";
        let Item::File(document) = item else {
            return Err(Refusal::Unsupported);
        };
        let open = || document::open_file(document, Access::Read).map_err(|_| Refusal::Failed);
        let mut start = Vec::new();
        let length = u64::try_from(PDF.len()).unwrap_or(0);
        open()?
            .take(length)
            .read_to_end(&mut start)
            .map_err(|_| Refusal::Failed)?;
        if start != PDF {
            return Err(Refusal::Unsupported);
        }
        let prepared = self
            .request("Print", "PreparePrint", |options| {
                let none = Options::new;
                (self.window, document.name(), none(), none(), options)
            })
            .await?;
        let token = prepared
            .get("token")
            .and_then(|t| u32::try_from(t).ok())
            .ok_or(Refusal::Failed)?;
        let file: File = open()?;
        self.request("Print", "Print", |mut options| {
            options.insert("token", token.into());
            (self.window, document.name(), Fd::from(&file), options)
        })
        .await?;
        Ok(Outcome::Done)
    }
}

/// One filter for every kind. It is named by the kinds themselves: a word
/// would need the application's language.
fn filter(kinds: &[String]) -> (String, Vec<(u32, String)>) {
    /// The rule is a media type, and not a pattern for the name.
    const MEDIA: u32 = 1;
    (
        kinds.join(", "),
        kinds.iter().map(|kind| (MEDIA, kind.clone())).collect(),
    )
}

fn chosen(results: &Results) -> Reply {
    let addresses = results
        .get("uris")
        .and_then(|uris| Vec::<String>::try_from(uris.clone()).ok())
        .unwrap_or_default();
    let files: Vec<Document> = addresses
        .iter()
        .filter_map(|a| path(a))
        .map(Document::from)
        .collect();
    if files.is_empty() {
        Err(Refusal::Failed)
    } else {
        Ok(Outcome::Files(files))
    }
}

/// The path of a `file:` address, whose bytes may be written as `%20`.
fn path(address: &str) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;
    const HEXADECIMAL: u32 = 16;
    let rest = address.strip_prefix("file://")?;
    // A machine's name may stand before the path.
    let mut bytes = rest.get(rest.find('/')?..)?.bytes();
    let mut out = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            let pair = std::str::from_utf8(&pair).ok()?;
            out.push(u8::from_str_radix(pair, HEXADECIMAL).ok()?);
        } else {
            out.push(byte);
        }
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_becomes_a_path() {
        let read = |a| path(a).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(
            read("file:///tmp/a%20b/%C3%A9.txt").as_deref(),
            Some("/tmp/a b/é.txt")
        );
        assert_eq!(read("file://host/tmp/a").as_deref(), Some("/tmp/a"));
        for wrong in [
            "https://example.com/a",
            "file:///a%2",
            "file:///a%zz",
            "file://",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
