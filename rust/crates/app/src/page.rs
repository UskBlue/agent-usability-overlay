//! `--sample` and `--picture`: the look of everything as a picture, without a window.
use overlay_menus::{draw, Facts, MenuState};
use overlay_model::Snapshot;
use overlay_ui::*;

pub fn draw_to(file: &std::path::Path, shot: Option<&Snapshot>, state: &MenuState, facts: &Facts, theme: &Theme) -> Result<(), String> {
    let clock = Clock::system();
    let mut more: Vec<El<()>> = [Menu::Walk, Menu::New, Menu::Project, Menu::Report, Menu::Mine, Menu::Settings, Menu::Saves, Menu::Sync].into_iter().map(|m| draw(m, state, facts, theme).drop_actions()).collect();
    let page = match shot {
        None => sample::page(theme, &clock, more),
        Some(shot) => {
            let mut panels = vec![column(vec![pill(shot, theme, true, false), usage(shot, &Lists::default(), theme, &clock).drop_actions().gap(4.0)]), logistics(shot, &Lists::default(), theme, &clock).drop_actions()];
            panels.append(&mut more);
            boxed(wrap(panels.into_iter().map(|p| column(vec![p]).margin(0.0, 0.0, 14.0, 14.0).down(Align::Start)).collect()).wide(1600.0), Skin { back: Color::rgb(0x1B1B1B), pad: Edges::all(12.0), ..Skin::default() })
        }
    };
    let (w, h, mut px) = picture(&Text::new(), &page, 2.0);
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
    let to = std::fs::File::create(file).map_err(|e| e.to_string())?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(to), w as u32, h as u32);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut p| p.write_image_data(&px)).map_err(|e| e.to_string())
}
