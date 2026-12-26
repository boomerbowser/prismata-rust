//! Printing (design 04 §4.5). Windows shows its own panel and gives back a
//! printer to draw on; words, pictures and a PDF's pages are drawn here.

use std::io::{self, Read as _};

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::InMemoryRandomAccessStream;
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DEFAULT_QUALITY, DIB_RGB_COLORS, DT_CALCRECT, DT_EXPANDTABS, DT_NOPREFIX,
    DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, FW_NORMAL, GetDeviceCaps, HDC, LOGPIXELSX,
    LOGPIXELSY, OUT_DEFAULT_PRECIS, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY,
    PHYSICALWIDTH, SRCCOPY, SelectObject, StretchDIBits,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, IStream};
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;
use windows::Win32::UI::Controls::Dialogs::{
    PD_ALLPAGES, PD_NOCURRENTPAGE, PD_NOPAGENUMS, PD_NOSELECTION, PD_RESULT_PRINT, PD_RETURNDC,
    PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PrintDlgExW, START_PAGE_GENERAL,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

use crate::document::{self, Access, Document};
use crate::service::{Item, Outcome, Refusal};

type Reply = core::result::Result<Outcome, Refusal>;

/// What is printed.
#[derive(Debug)]
pub(super) enum Sheet {
    Words(String),
    Picture(Vec<u8>),
    Pdf(HSTRING),
}

/// A PDF and a picture are known by how they begin and by what Windows can
/// read, because a name may say nothing.
fn sheet(file: &Document) -> io::Result<Sheet> {
    let mut bytes = Vec::new();
    document::open_file(file, Access::Read)?.read_to_end(&mut bytes)?;
    if bytes.starts_with(b"%PDF-") {
        // Windows takes a whole path only, and not in its `\\?\` form.
        let path = file.path().unwrap_or(std::path::Path::new(""));
        return Ok(Sheet::Pdf(HSTRING::from(
            std::path::absolute(path)?.as_path(),
        )));
    }
    Ok(match String::from_utf8(bytes) {
        Ok(words) => Sheet::Words(words),
        Err(not) => Sheet::Picture(not.into_bytes()),
    })
}

/// Shows Windows' panel, and prints on the printer the person chose.
pub(super) fn print(item: &Item, owner: HWND) -> Reply {
    let (name, sheet) = match item {
        Item::Text(text) | Item::Link(text) => {
            let name = text.lines().next().unwrap_or_default().to_owned();
            (name, Ok(Sheet::Words(text.clone())))
        }
        Item::File(file) => (file.name().to_owned(), sheet(file)),
    };
    let Ok(pages) = sheet.map_err(Error::from).and_then(|s| Pages::of(&s)) else {
        return Err(Refusal::NothingSetUp);
    };
    match ask(owner) {
        Ok(Some(printer)) => {
            let done = draw(&printer, &name, None, &pages);
            done.map(|()| Outcome::Done).map_err(|_| Refusal::Failed)
        }
        Ok(None) => Err(Refusal::Cancelled),
        Err(_) => Err(Refusal::Failed),
    }
}

/// A printer to draw on, given back when it goes.
#[derive(Debug)]
pub(super) struct Printer(pub(super) HDC);

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: this is the one owner of the context.
        #[allow(unsafe_code, reason = "giving back the printer")]
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

/// Windows' own panel. Nothing where the person closed it.
#[allow(unsafe_code, reason = "showing the print panel")]
fn ask(owner: HWND) -> Result<Option<Printer>> {
    let mut panel = PRINTDLGEXW {
        lStructSize: u32::try_from(size_of::<PRINTDLGEXW>()).unwrap_or(0),
        hwndOwner: owner,
        Flags: PD_RETURNDC
            | PD_ALLPAGES
            | PD_NOPAGENUMS
            | PD_NOSELECTION
            | PD_NOCURRENTPAGE
            | PD_USEDEVMODECOPIESANDCOLLATE,
        nStartPage: START_PAGE_GENERAL,
        nCopies: 1,
        ..PRINTDLGEXW::default()
    };
    // SAFETY: the structure is filled as its documentation asks, and the two
    // blocks Windows gives are freed once.
    unsafe {
        PrintDlgExW(&raw mut panel)?;
        for block in [panel.hDevMode, panel.hDevNames] {
            if block != HGLOBAL::default() {
                let _ = GlobalFree(Some(block));
            }
        }
    }
    let printer = (!panel.hDC.is_invalid()).then_some(Printer(panel.hDC));
    Ok(printer.filter(|_| panel.dwResultAction == PD_RESULT_PRINT))
}

// ------------------------------------------------------------------- pages

/// What goes on the pages, read before a printer is asked for.
#[derive(Debug)]
pub(super) enum Pages {
    Words(Vec<u16>),
    Pictures(Vec<Picture>),
}

/// A picture as rows of blue, green, red and nothing.
#[derive(Debug)]
pub(super) struct Picture {
    width: i32,
    height: i32,
    dots: Vec<u8>,
    /// Its size on paper in 96ths of an inch, where it has one.
    paper: Option<(f64, f64)>,
}

impl Pages {
    pub(super) fn of(sheet: &Sheet) -> Result<Self> {
        match sheet {
            Sheet::Words(words) => {
                // A lone line feed is no line's end to the printer.
                let words = words.replace("\r\n", "\n").replace('\n', "\r\n");
                Ok(Self::Words(words.encode_utf16().collect()))
            }
            Sheet::Picture(bytes) => {
                // SAFETY: Windows copies the bytes into a stream of its own.
                #[allow(unsafe_code, reason = "handing bytes to Windows")]
                let stream = unsafe { SHCreateMemStream(Some(bytes)) };
                let stream = stream.ok_or_else(Error::empty)?;
                Ok(Self::Pictures(vec![picture(&stream, None)?]))
            }
            Sheet::Pdf(path) => pdf(path),
        }
    }
}

#[allow(unsafe_code, reason = "Windows' own picture reader")]
fn picture(from: &IStream, paper: Option<(f64, f64)>) -> Result<Picture> {
    // SAFETY: Windows' reader over a stream it holds; the buffer is as long as
    // the rows it is asked to write.
    unsafe {
        let reader: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)?;
        let decoder =
            reader.CreateDecoderFromStream(from, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
        let plain = reader.CreateFormatConverter()?;
        plain.Initialize(
            &decoder.GetFrame(0)?,
            &GUID_WICPixelFormat32bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let plain: IWICBitmapSource = windows::core::Interface::cast(&plain)?;
        let (mut width, mut height) = (0_u32, 0_u32);
        plain.GetSize(&raw mut width, &raw mut height)?;
        let row = width.checked_mul(4).ok_or_else(Error::empty)?;
        let all = u64::from(row).saturating_mul(u64::from(height));
        let mut dots = vec![0; usize::try_from(all).map_err(|_| Error::empty())?];
        plain.CopyPixels(std::ptr::null(), row, &mut dots)?;
        Ok(Picture {
            width: i32::try_from(width).map_err(|_| Error::empty())?,
            height: i32::try_from(height).map_err(|_| Error::empty())?,
            dots,
            paper,
        })
    }
}

fn pdf(path: &HSTRING) -> Result<Pages> {
    // Dots drawn for each 96th of an inch: 288 to the inch, which small print
    // needs, at a size a page of a book fits in memory.
    const SHARP: u32 = 3;
    let file = StorageFile::GetFileFromPathAsync(path)?.join()?;
    let pdf = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let mut pages = Vec::new();
    for i in 0..pdf.PageCount()? {
        let page = pdf.GetPage(i)?;
        let size = page.Size()?;
        let how = PdfPageRenderOptions::new()?;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a page's width in dots"
        )]
        how.SetDestinationWidth((size.Width.max(1.0) as u32).saturating_mul(SHARP))?;
        let drawn = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&drawn, &how)?.join()?;
        // SAFETY: a stream made just above.
        #[allow(unsafe_code, reason = "reading what Windows drew")]
        let drawn: IStream = unsafe { CreateStreamOverRandomAccessStream(&drawn)? };
        let paper = (f64::from(size.Width), f64::from(size.Height));
        pages.push(picture(&drawn, Some(paper))?);
    }
    Ok(Pages::Pictures(pages))
}

// ----------------------------------------------------------------- drawing

/// The printer's sheet, in its own dots.
struct Paper {
    /// The whole sheet, from the corner the printer can reach.
    sheet: RECT,
    across: i32,
    down: i32,
}

impl Paper {
    fn of(printer: &Printer) -> Self {
        // SAFETY: questions about a printer that is held.
        #[allow(unsafe_code, reason = "asking about the paper")]
        let ask = |what| unsafe { GetDeviceCaps(Some(printer.0), what) };
        let (x, y) = (ask(PHYSICALOFFSETX), ask(PHYSICALOFFSETY));
        Self {
            sheet: RECT {
                left: x.saturating_neg(),
                top: y.saturating_neg(),
                right: ask(PHYSICALWIDTH).saturating_sub(x),
                bottom: ask(PHYSICALHEIGHT).saturating_sub(y),
            },
            across: ask(LOGPIXELSX),
            down: ask(LOGPIXELSY),
        }
    }

    /// What is left of the sheet with an inch at each edge, as a Mac leaves.
    fn inside(&self) -> RECT {
        RECT {
            left: self.sheet.left.saturating_add(self.across),
            top: self.sheet.top.saturating_add(self.down),
            right: self.sheet.right.saturating_sub(self.across),
            bottom: self.sheet.bottom.saturating_sub(self.down),
        }
    }
}

/// Prints the pages. `to` is a file, for a printer that writes one.
#[allow(unsafe_code, reason = "drawing on a printer")]
pub(super) fn draw(
    printer: &Printer,
    name: &str,
    to: Option<&HSTRING>,
    pages: &Pages,
) -> Result<()> {
    // A job has to have a name.
    let name = HSTRING::from(if name.is_empty() { "-" } else { name });
    let job = DOCINFOW {
        cbSize: i32::try_from(size_of::<DOCINFOW>()).unwrap_or(0),
        lpszDocName: PCWSTR(name.as_ptr()),
        lpszOutput: to.map_or(PCWSTR::null(), |to| PCWSTR(to.as_ptr())),
        ..DOCINFOW::default()
    };
    // SAFETY: the printer is held, and both texts outlive the job.
    unsafe {
        if StartDocW(printer.0, &raw const job) <= 0 {
            return Err(Error::from_thread());
        }
        let paper = Paper::of(printer);
        let drawn = match pages {
            Pages::Words(words) => draw_words(printer, &paper, words),
            Pages::Pictures(all) => all
                .iter()
                .try_for_each(|p| draw_picture(printer, &paper, p)),
        };
        if drawn.is_err() {
            let _ = AbortDoc(printer.0);
            return drawn;
        }
        if EndDoc(printer.0) <= 0 {
            return Err(Error::from_thread());
        }
    }
    Ok(())
}

fn page(printer: &Printer, draw: impl FnOnce() -> bool) -> Result<()> {
    // SAFETY: a page of the job that is open.
    #[allow(unsafe_code, reason = "starting and ending a page")]
    let done = unsafe { StartPage(printer.0) > 0 && draw() && EndPage(printer.0) > 0 };
    if done {
        Ok(())
    } else {
        Err(Error::from_thread())
    }
}

#[allow(unsafe_code, reason = "drawing words")]
fn draw_words(printer: &Printer, paper: &Paper, words: &[u16]) -> Result<()> {
    const LINE: [u16; 2] = [13, 10];
    let how = DT_WORDBREAK | DT_NOPREFIX | DT_EXPANDTABS;
    let room = paper.inside();
    let tall = room.bottom.saturating_sub(room.top);
    // SAFETY: a font made, chosen and given back here. Each text is copied,
    // because Windows may write to the one it is given.
    unsafe {
        // A sixth of an inch from line to line, and a Windows of any language
        // has this font.
        let font = CreateFontW(
            paper.down / -6,
            0,
            0,
            0,
            FW_NORMAL.0.cast_signed(),
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            DEFAULT_PITCH.0.into(),
            w!("Segoe UI"),
        );
        let _ = SelectObject(printer.0, font.into());
        let height = |text: &[u16]| {
            // Its own end would count as a second line, and nothing at all as none.
            let text = text.strip_suffix(&LINE).unwrap_or(text);
            let mut text = if text.is_empty() {
                vec![u16::from(b' ')]
            } else {
                text.to_vec()
            };
            let mut size = RECT {
                bottom: room.top,
                ..room
            };
            DrawTextW(printer.0, &mut text, &raw mut size, how | DT_CALCRECT)
        };
        // A page takes as many of the text's own lines as fit, and at least one.
        let mut lines: Vec<&[u16]> = Vec::new();
        let mut rest = words;
        while let Some(at) = rest.windows(2).position(|p| p == LINE) {
            let (line, after) = rest.split_at(at.saturating_add(LINE.len()));
            lines.push(line);
            rest = after;
        }
        lines.push(rest);
        let mut lines = lines.as_slice();
        let mut drawn = Ok(());
        while !lines.is_empty() && drawn.is_ok() {
            let mut fits = 1;
            let mut used = height(lines.first().copied().unwrap_or_default());
            for line in lines.iter().skip(1) {
                used = used.saturating_add(height(line).max(1));
                if used > tall {
                    break;
                }
                fits = usize::saturating_add(fits, 1);
            }
            let (now, after) = lines.split_at(fits);
            lines = after;
            let mut text = now.concat();
            let mut to = room;
            drawn = page(printer, || {
                text.is_empty() || DrawTextW(printer.0, &mut text, &raw mut to, how) > 0
            });
        }
        let _ = DeleteObject(font.into());
        drawn
    }
}

/// As large as it is, or as fits if that is less, in the middle.
#[allow(unsafe_code, reason = "drawing a picture")]
fn draw_picture(printer: &Printer, paper: &Paper, picture: &Picture) -> Result<()> {
    // A 96th of an inch is a dot of a picture that does not say otherwise.
    const DOTS: u8 = 96;
    let inch = f64::from(DOTS);
    // A PDF's page is a whole sheet and has margins of its own.
    let room = if picture.paper.is_some() {
        paper.sheet
    } else {
        paper.inside()
    };
    let (wide, high) = picture
        .paper
        .unwrap_or((f64::from(picture.width), f64::from(picture.height)));
    let (wide, high) = (
        wide / inch * f64::from(paper.across),
        high / inch * f64::from(paper.down),
    );
    let (across, down) = (
        f64::from(room.right.saturating_sub(room.left)),
        f64::from(room.bottom.saturating_sub(room.top)),
    );
    let fit = (across / wide).min(down / high).min(1.0);
    #[allow(clippy::cast_possible_truncation, reason = "a length in dots")]
    let dots = |v: f64| v.round() as i32;
    let (w, h) = (dots(wide * fit), dots(high * fit));
    let x = room.left.saturating_add(dots((across - wide * fit) / 2.0));
    let y = room.top.saturating_add(dots((down - high * fit) / 2.0));
    let about = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
            biWidth: picture.width,
            // From the top row down.
            biHeight: picture.height.saturating_neg(),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    page(printer, || {
        // SAFETY: rows of the size and form `about` says.
        let drawn = unsafe {
            StretchDIBits(
                printer.0,
                x,
                y,
                w,
                h,
                0,
                0,
                picture.width,
                picture.height,
                Some(picture.dots.as_ptr().cast()),
                &raw const about,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        };
        drawn != 0
    })
}

/// Prints to a file through a printer of this name, with no panel, for a test.
///
/// # Errors
///
/// Windows' own, where it has no such printer.
#[doc(hidden)]
pub fn print_to(item: &Item, printer: &str, file: &std::path::Path) -> Result<()> {
    use windows::Win32::Graphics::Gdi::CreateDCW;
    let pages = Pages::of(&match item {
        Item::Text(text) | Item::Link(text) => Sheet::Words(text.clone()),
        Item::File(file) => sheet(file)?,
    })?;
    // SAFETY: a printer asked for by its name.
    #[allow(unsafe_code, reason = "asking for a printer")]
    let context = unsafe { CreateDCW(w!("WINSPOOL"), &HSTRING::from(printer), None, None) };
    if context.is_invalid() {
        return Err(Error::from_thread());
    }
    draw(
        &Printer(context),
        "Test",
        Some(&HSTRING::from(file)),
        &pages,
    )
}
