//! S-04: the baseline's boards drawn by a compositor over wgpu, and compared.
//! s04 draw <data dir> <pictures dir> <out dir> [exact|own|shared] [8|16] [scale] [filter] [nobend]
mod compare;
mod gpu;
mod scene;
mod words;
use gpu::{Blur, Gpu};
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(&a[1]);
    let opt = |i: usize, d: &str| a.get(i).cloned().unwrap_or_else(|| d.to_owned());
    let boards = scene::boards(&dir.join("boards.json"));
    let blur = match opt(4, "own").as_str() {
        "exact" => Blur::Exact,
        "shared" => Blur::Shared,
        "lite" => Blur::Lite,
        _ => Blur::Own,
    };
    let format = if opt(5, "8") == "16" {
        wgpu::TextureFormat::Rgba16Float
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let scale: f32 = opt(6, "2").parse().unwrap();
    let filter = opt(7, "");
    let g = Gpu::new(format, &std::fs::read(dir.join("grain.png")).unwrap());
    let mut words = words::Words::new(std::fs::read(dir.join("manrope.ttf")).unwrap());
    eprintln!("{} {blur:?} {format:?} scale {scale}", g.name);
    if a[0] == "bench" {
        return bench(&g, &boards, &mut words, scale, blur, &filter);
    }
    let out = PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out).unwrap();
    let mut table = compare::Table::default();
    for b in boards.iter().filter(|b| b.name.contains(&filter)) {
        let r = g.ready(b, &mut words, scale, blur, opt(8, "") != "nobend");
        let mut enc = g.device.create_command_encoder(&Default::default());
        g.encode(&r, &mut enc);
        g.queue.submit([enc.finish()]);
        let (w, h, px) = g.read(&r);
        compare::write_png(
            &out.join(format!("{}.png", b.name)),
            w,
            h,
            px.iter()
                .flat_map(|p| p.map(|v| v.round().clamp(0.0, 255.0) as u8))
                .collect(),
        );
        let reference = PathBuf::from(&a[2]).join(format!("{}.png", b.name));
        if reference.exists() {
            let (rw, rh, rp) = gpu::read_png(&std::fs::read(&reference).unwrap());
            assert_eq!((w, h), (rw, rh), "{}", b.name);
            let rp: Vec<[f32; 3]> = rp
                .chunks(4)
                .map(|p| [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])])
                .collect();
            compare::write_png(
                &out.join(format!("{}.diff.png", b.name)),
                w,
                h,
                px.iter()
                    .zip(&rp)
                    .flat_map(|(a, b)| {
                        std::array::from_fn::<u8, 3, _>(|c| {
                            ((a[c].round() - b[c]).abs() * 16.0).min(255.0) as u8
                        })
                    })
                    .collect(),
            );
            table.add(b, w as usize, h as usize, scale, &px, &rp);
        }
    }
    table.print();
}

/// Whole frames back to back, nothing kept from the last one: what every pixel changing costs.
fn bench(
    g: &Gpu,
    boards: &[scene::Board],
    words: &mut words::Words,
    scale: f32,
    blur: Blur,
    filter: &str,
) {
    for b in boards.iter().filter(|b| b.name.contains(filter)) {
        let r = g.ready(b, words, scale, blur, true);
        let frames = |n: u32| {
            let start = std::time::Instant::now();
            let mut encode = std::time::Duration::ZERO;
            for _ in 0..n {
                let at = std::time::Instant::now();
                let mut enc = g.device.create_command_encoder(&Default::default());
                g.encode(&r, &mut enc);
                g.queue.submit([enc.finish()]);
                encode += at.elapsed();
            }
            g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            (
                start.elapsed().as_secs_f64() * 1000.0 / f64::from(n),
                encode.as_secs_f64() * 1000.0 / f64::from(n),
            )
        };
        frames(8);
        let mut runs: Vec<_> = (0..5).map(|_| frames(40)).collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let panes = b.ops.iter().filter(|o| o.glass.is_some()).count();
        println!(
            "{:28} {blur:?} panes {panes:3}  frame {:6.2} ms ({:.2} to {:.2})  encode {:.2} ms  textures {:.0} MB, pooled {:.0} MB",
            b.name,
            runs[2].0,
            runs[0].0,
            runs[4].0,
            runs[2].1,
            r.bytes as f64 / 1e6,
            r.pooled as f64 / 1e6
        );
    }
}
