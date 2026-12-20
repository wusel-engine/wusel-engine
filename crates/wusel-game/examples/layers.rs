//! Shadow/opaque pixel counts of a building's .dil layers: layers <set> <building>
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let dir = wusel_formats::install::find().unwrap().join("Gfx");
    let g = wusel_formats::gfx::GfxFile::open(&dir, a[1].parse()?)?;
    let b: usize = a[2].parse()?;
    for slot in g.building_layers(b).into_iter().flatten() {
        let Some((img, n)) = g.layer_frames(slot) else { continue };
        let im = g.image_for(img, 0)?;
        let (mut sh, mut op) = (0, 0);
        for p in im.rgba.chunks(4) {
            if p[3] == 128 { sh += 1 } else if p[3] == 255 { op += 1 }
        }
        println!("slot {slot} img {img} x{n} {}x{} left {} top {} shadow {sh} opaque {op}", im.width, im.height, im.left, im.top);
    }
    Ok(())
}
