//! Draws the bar, the usage list and the Logistics list with made-up chats: `sample out.png [scale] [light] [more]`; `more`: also every part that the other menus use. No window is shown.
use overlay_ui::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else { eprintln!("sample out.png [scale] [light]"); std::process::exit(1) };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let theme = Theme::of(args.iter().any(|a| a == "light"));
    let page = sample::page(&theme, &Clock::system(), if args.iter().any(|a| a == "more") { sample::more(&theme) } else { vec![] });
    let (w, h, mut px) = picture(&Text::new(), &page, scale);
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
    let mut png = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out).expect("can't write there")), w as u32, h as u32);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut p| p.write_image_data(&px)).expect("can't write the picture");
    println!("{out}: {w} x {h}");
}
