//! A window without a graphics processor: `prismata-render` draws on the processor, and
//! the system is handed the pixels.

use std::num::NonZeroU32;

use prismata_render::compositor::Size;
use prismata_render::picture::Drawing;
use prismata_render::software::Software;

use crate::host::Surface;

/// A window that is handed pixels.
pub(crate) struct Plain {
    surface: softbuffer::Surface<Surface, Surface>,
    software: Software,
}

impl Plain {
    pub(crate) fn new(window: &Surface) -> Result<Self, String> {
        let context = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&context, window.clone());
        Ok(Self {
            surface: surface.map_err(|e| e.to_string())?,
            software: Software::default(),
        })
    }

    /// Draws a picture and puts it on the window. Gives what it lacks.
    pub(crate) fn draw(&mut self, size: Size, drawing: &Drawing) -> Option<String> {
        let (width, height) = size.in_pixels();
        let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return None;
        };
        let shown = self.show(size, (width, height), drawing);
        let lacks = self.software.trouble().map(str::to_owned);
        shown.err().map(|e| e.to_string()).or(lacks)
    }

    fn show(
        &mut self,
        size: Size,
        (width, height): (NonZeroU32, NonZeroU32),
        drawing: &Drawing,
    ) -> Result<(), softbuffer::SoftBufferError> {
        self.surface.resize(width, height)?;
        let pixels = self.software.draw(size, &drawing.paints);
        // The system may give back another of its buffers than the last, so all of it is
        // written.
        let mut buffer = self.surface.buffer_mut()?;
        for (to, [red, green, blue, _]) in buffer.iter_mut().zip(pixels.as_chunks::<4>().0) {
            *to = u32::from_be_bytes([0, *red, *green, *blue]);
        }
        buffer.present()
    }

    pub(crate) fn empty(&mut self) {
        self.software.empty();
    }
}
