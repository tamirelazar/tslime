//! Opt-in truecolor Braille transport. The text frame still decides coverage,
//! color, window layout and overlays. Only the final dot colors vary within a cell.
//! https://sw.kovidgoyal.net/kitty/graphics-protocol/

use super::frame_buffer::FrameBuffer;
use crate::render::palette::{oklab_to_srgb, srgb_to_oklab};
use crate::render::window::WindowLayout;
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{write::ZlibEncoder, Compression};
use std::fmt::Write as _;
use std::io::{self, Write};

const DOTS: [u8; 8] = [1, 8, 2, 16, 4, 32, 64, 128];
const ID: u32 = 0x7453_4c4d;
#[cfg(unix)]
const QUERY: &[u8] = b"\x1b_Ga=q,i=1497,s=1,v=1,f=24;AAAA\x1b\\";
#[cfg(unix)]
const OK: &[u8] = b"\x1b_Gi=1497;OK\x1b\\";

// Probe once, in raw mode before crossterm starts polling. Fail closed so
// a terminal ignoring APCs still gets the complete ANSI Braille picture.
#[cfg(unix)]
fn supported() -> io::Result<bool> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use std::io::IsTerminal;
    use std::time::{Duration, Instant};
    let input = io::stdin();
    let mut output = io::stdout().lock();
    if !input.is_terminal() || !output.is_terminal() {
        return Ok(false);
    }
    let mut fds = [PollFd::new(&input, PollFlags::IN)];
    if poll(&mut fds, Some(&Timespec::default()))? != 0 {
        return Ok(false);
    }
    output.write_all(QUERY)?;
    output.flush()?;
    let end = Instant::now() + Duration::from_millis(200);
    let mut reply = [0; 256];
    let mut n = 0;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        let wait = Timespec {
            tv_sec: 0,
            tv_nsec: left.subsec_nanos().into(),
        };
        if poll(&mut fds, Some(&wait))? == 0 {
            break;
        }
        let count = rustix::io::read(&input, &mut reply[n..])?;
        n += count;
        if count == 0 || n == reply.len() || reply[..n].ends_with(b"\x1b\\") {
            break;
        }
    }
    Ok(&reply[..n] == OK)
}

#[derive(Clone, Copy, Default)]
struct Sample {
    dots: u8,
    selected: bool,
    lab: [f32; 3],
}

#[derive(Default)]
pub(super) struct DotLayer {
    samples: Vec<Sample>,
    rgba: Vec<u8>,
    compressed: Vec<u8>,
    commands: String,
    visible: bool,
}

impl Drop for DotLayer {
    fn drop(&mut self) {
        if self.visible {
            self.commands.clear();
            self.clear();
            let mut output = io::stdout().lock();
            let _ = output.write_all(self.commands.as_bytes());
            let _ = output.flush();
        }
    }
}

impl DotLayer {
    pub(super) fn probe() -> Option<Self> {
        #[cfg(unix)]
        if supported().unwrap_or(false) {
            return Some(Self::default());
        }
        None
    }

    fn clear(&mut self) {
        if self.visible {
            write!(self.commands, "\x1b_Ga=d,d=I,i={ID},q=2;\x1b\\").unwrap();
            self.visible = false;
        }
    }

    pub(super) fn compose(
        &mut self,
        frame: &mut FrameBuffer,
        enabled: bool,
        layout: Option<&WindowLayout>,
        mask: &[bool],
    ) -> io::Result<&str> {
        self.commands.clear();
        if !enabled {
            self.clear();
            return Ok(&self.commands);
        }
        let (sx, sy, w, h) = layout.map_or((0, 0, frame.width, frame.height), |l| {
            (l.sim_x, l.sim_y, l.sim_w, l.sim_h)
        });
        // Bound scratch storage even for unusually large terminals. Each
        // cell can require 8 × 16 RGBA pixels, or 512 bytes, before compression.
        if w.saturating_mul(h) > 131_072 || w == 0 || h == 0 {
            self.clear();
            return Ok(&self.commands);
        }
        // Pad with inactive samples. Cropping the transmitted image to the
        // active bounds matters most as the ring contracts.
        let stride = w + 2;
        self.samples.clear();
        self.samples.resize(stride * (h + 2), Sample::default());
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for y in 0..h.min(frame.height.saturating_sub(sy)) {
            for x in 0..w.min(frame.width.saturating_sub(sx)) {
                let cell = &frame.cells[(sy + y) * frame.width + sx + x];
                if let ('⠁'..='⣿', Some(rgb)) = (cell.char, cell.fg_color_rgb) {
                    self.samples[(y + 1) * stride + x + 1] = Sample {
                        dots: cell.char as u8,
                        selected: mask.get(y * w + x).copied().unwrap_or(false),
                        lab: srgb_to_oklab(rgb),
                    };
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
        }
        if right <= left || bottom <= top {
            self.clear();
            return Ok(&self.commands);
        }
        let cols = right - left;
        let rows = bottom - top;
        let width = 8 * cols;
        let height = 16 * rows;
        self.rgba.clear();
        self.rgba.resize(width * height * 4, 0);
        for y in top..bottom {
            for x in left..right {
                let index = (y + 1) * stride + x + 1;
                let center = self.samples[index];
                if center.dots == 0 {
                    continue;
                }
                let cell = &mut frame.cells[(sy + y) * frame.width + sx + x];
                cell.char = ' ';
                cell.fg_color_rgb = None;
                for (dot, bit) in DOTS.iter().enumerate() {
                    if center.dots & bit == 0 {
                        continue;
                    }
                    let lab = dot_color(&self.samples, index, stride, dot);
                    let rgb = oklab_to_srgb(lab);
                    // Each 4x4 slot has a centered 2x2 square, matching the
                    // spacing of the terminal's built-in Braille shapes.
                    let px = 8 * (x - left) + 4 * (dot % 2) + 1;
                    let py = 16 * (y - top) + 4 * (dot / 2) + 1;
                    let pair = [rgb.r, rgb.g, rgb.b, 255, rgb.r, rgb.g, rgb.b, 255];
                    for row in py..py + 2 {
                        let offset = (row * width + px) * 4;
                        self.rgba[offset..offset + 8].copy_from_slice(&pair);
                    }
                }
            }
        }
        self.transmit(sx + left, sy + top, cols, rows)?;
        Ok(&self.commands)
    }

    fn transmit(&mut self, x: usize, y: usize, cols: usize, rows: usize) -> io::Result<()> {
        let (width, height) = (cols * 8, rows * 16);
        self.compressed.clear();
        let mut encoder = ZlibEncoder::new(&mut self.compressed, Compression::fast());
        encoder.write_all(&self.rgba)?;
        encoder.finish()?;
        write!(
            self.commands,
            "\x1b[{};{}H\x1b_Ga=T,f=32,o=z,s={width},v={height},c={cols},r={rows},C=1,i={ID},q=2,",
            y + 1,
            x + 1
        )
        .unwrap();
        // 3072 bytes encode to exactly 4096 base64 characters. Only the
        // first chunk carries metadata. Reuse one image id across frames.
        let mut chunks = self.compressed.chunks(3072).peekable();
        while let Some(chunk) = chunks.next() {
            self.commands.push_str(if chunks.peek().is_some() {
                "m=1;"
            } else {
                "m=0;"
            });
            STANDARD.encode_string(chunk, &mut self.commands);
            self.commands.push_str("\x1b\\");
            if chunks.peek().is_some() {
                self.commands.push_str("\x1b_G");
            }
        }
        self.visible = true;
        Ok(())
    }
}

// Interpolate at each dot center. Extend the nearest sample at the edge of
// the trail or selection so empty space and other rings cannot tint a dot.
fn dot_color(samples: &[Sample], i: usize, stride: usize, dot: usize) -> [f32; 3] {
    let center = samples[i];
    let horizontal = if dot % 2 == 0 { i - 1 } else { i + 1 };
    let (vertical, diagonal) = if dot < 4 {
        (i - stride, horizontal - stride)
    } else {
        (i + stride, horizontal + stride)
    };
    let valid = |p: Sample| p.dots != 0 && p.selected == center.selected;
    let x = samples[horizontal];
    let y = samples[vertical];
    let xy = samples[diagonal];
    let fx = if valid(x) { 0.25 } else { 0.0 };
    let fy = if valid(y) {
        [0.375, 0.125, 0.125, 0.375][dot / 2]
    } else {
        0.0
    };
    let cross = if valid(xy) { fx * fy } else { 0.0 };
    std::array::from_fn(|k| {
        let c = center.lab[k];
        c + fx * (x.lab[k] - c)
            + fy * (y.lab[k] - c)
            + cross * (xy.lab[k] - x.lab[k] - y.lab[k] + c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ColorMode;
    use crate::render::palette::RgbColor;
    use crate::terminal::frame_buffer::Cell;
    use std::io::Read;

    fn sample(l: f32, selected: bool) -> Sample {
        Sample {
            dots: 255,
            lab: [l, 0.0, 0.0],
            selected,
        }
    }

    #[test]
    fn evenly_spaced_dot_centers_bridge_cell_boundaries() {
        let mut s = [Sample::default(); 16];
        for (i, cell) in s.iter_mut().enumerate() {
            *cell = sample((i / 4) as f32 * 0.25, false);
        }
        let levels: Vec<_> = [5, 9]
            .into_iter()
            .flat_map(|i| (0..4).map(move |y| dot_color(&s, i, 4, y * 2)[0]))
            .collect();
        assert!(levels.windows(2).all(|p| p[1] - p[0] == 0.0625));
        for (i, cell) in s.iter_mut().enumerate() {
            *cell = sample((i % 4) as f32 * 0.25, false);
        }
        assert_eq!(dot_color(&s, 6, 4, 0)[0] - dot_color(&s, 5, 4, 1)[0], 0.125);
    }

    #[test]
    fn isolated_dots_and_unselected_trails_keep_their_colors() {
        let mut s = [Sample::default(); 9];
        s[4] = sample(0.7, true);
        s[5] = sample(0.4, false);
        s[8] = sample(0.1, true);
        for dot in 0..8 {
            assert_eq!(dot_color(&s, 4, 3, dot), s[4].lab);
        }
    }

    #[test]
    fn rendered_dots_preserve_coverage_text_and_background() {
        let mut layer = DotLayer::default();
        let bg = RgbColor::new(5, 10, 15);
        let fg = RgbColor::new(176, 95, 43);
        let mut frame = FrameBuffer::new(4, 3, ColorMode::TrueColor, None);
        frame.set_cell(1, 1, Cell::new('⢁').with_fg(fg).with_bg(bg));
        frame.set_cell(2, 1, Cell::new('X').with_fg(fg));
        let commands = layer.compose(&mut frame, true, None, &[]).unwrap();
        assert!(commands.starts_with("\x1b[2;2H\x1b_Ga=T,f=32,o=z,s=8,v=16,c=1,r=1,"));
        let ansi = frame.build_frame_with_graphics(false, frame.color_mode, commands);
        assert!(ansi.ends_with(&format!("{commands}\x1b[?2026l")));
        assert_eq!(frame.get_cell(1, 1).char, ' ');
        assert_eq!(frame.get_cell(1, 1).bg_color_rgb, Some(bg));
        assert_eq!(frame.get_cell(2, 1).char, 'X');
        for (i, pixel) in layer.rgba.chunks_exact(4).enumerate() {
            let (x, y) = (i % 8, i / 8);
            let on = ((1..3).contains(&x) && (1..3).contains(&y))
                || ((5..7).contains(&x) && (13..15).contains(&y));
            assert_eq!(pixel, if on { [fg.r, fg.g, fg.b, 255] } else { [0; 4] });
        }
        assert!(layer
            .compose(&mut frame, true, None, &[])
            .unwrap()
            .contains("a=d,d=I"));
        assert!(layer
            .compose(&mut frame, true, None, &[])
            .unwrap()
            .is_empty());
    }

    #[test]
    fn transfer_chunks_round_trip_and_switching_charsets_clears_the_image() {
        let mut layer = DotLayer::default();
        let mut frame = FrameBuffer::new(48, 16, ColorMode::TrueColor, None);
        for (i, cell) in frame.cells.iter_mut().enumerate() {
            *cell = Cell::new('⣿').with_fg(RgbColor::from_hex((i as u32).wrapping_mul(234567)));
        }
        let commands = layer.compose(&mut frame, true, None, &[]).unwrap();
        let chunks: Vec<_> = commands.split("\x1b_G").skip(1).collect();
        assert!(chunks.len() > 1);
        let mut bytes = Vec::new();
        for (i, chunk) in chunks.iter().enumerate() {
            let (header, payload) = chunk
                .strip_suffix("\x1b\\")
                .unwrap()
                .split_once(';')
                .unwrap();
            assert!(payload.len() <= 4096);
            assert!(header.ends_with(if i + 1 == chunks.len() { "m=0" } else { "m=1" }));
            STANDARD.decode_vec(payload, &mut bytes).unwrap();
        }
        let mut pixels = Vec::new();
        flate2::read::ZlibDecoder::new(bytes.as_slice())
            .read_to_end(&mut pixels)
            .unwrap();
        assert_eq!(pixels, layer.rgba);
        assert!(layer
            .compose(&mut frame, false, None, &[])
            .unwrap()
            .contains("a=d,d=I"));
    }
}
