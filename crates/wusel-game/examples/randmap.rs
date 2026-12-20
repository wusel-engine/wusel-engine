//! Random map overview: `randmap <key> <out.ppm>` draws terrain (sheared
//! like the game view), objects and start positions, one pixel per cell.
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let p = wusel_game::randmap::Params::from_key(&a[1]).expect("valid key");
    let t0 = std::time::Instant::now();
    let data = wusel_game::randmap::generate(&p);
    eprintln!("{p:?}: {} bytes in {:.2} s", data.len(), t0.elapsed().as_secs_f64());
    let m = wusel_formats::map::MapFile::parse(data)?;
    let l = m.landscape()?;
    let o = m.unpack(m.chunk(wusel_formats::map::kind::OBJECTS).unwrap())?;
    let n = l.size as usize;
    let (w, h) = (n + n / 2, n);
    let mut img = vec![0u8; w * h * 3];
    for y in 0..n {
        for x in 0..n {
            let t = l.tile(x as u32, y as u32);
            let i = y * n + x;
            let mut c: [i32; 3] = match t.terrain {
                0..=8 => [20, 60 + 10 * (8 - t.terrain as i32), 160 - 8 * t.terrain as i32],
                48 => [220, 200, 120],
                16 => [60, 150, 40],
                17 => [100, 140, 60],
                20 | 65 => [200, 170, 80],
                64 => [230, 190, 90],
                33 => [130, 120, 100],
                32 => [120, 110, 100],
                35 | 129 => [200, 200, 210],
                128 => [250, 250, 255],
                _ => [255, 0, 255],
            };
            let lit = (t.sub & 15) as i32 - 8;
            for v in c.iter_mut() { *v += lit * 8; }
            let obj = o[i * 4];
            if (1..=22).contains(&obj) { c = [10, 80, 10]; }
            if (124..=136).contains(&obj) { c = [240, 240, 240]; }
            let r = o[i * 4 + 3];
            if r != 0 && (32..=47).contains(&t.terrain) || r != 0 && t.terrain == 17 {
                c = match r >> 4 { 1 => [20, 20, 20], 2 => [180, 80, 40], 3 => [255, 215, 0], 4 => [230, 230, 60], _ => [180, 180, 190] };
            }
            let px = x + (n - y) / 2;
            let k = (y * w + px) * 3;
            for j in 0..3 { img[k + j] = c[j].clamp(0, 255) as u8; }
        }
    }
    for pl in m.players()? {
        let (x, y) = (pl.start.0 as usize, pl.start.1 as usize);
        for dy in 0..5 { for dx in 0..5 {
            let (yy, xx) = (y + dy - 2, x + dx - 2);
            let px = xx + (n - yy) / 2;
            let k = (yy * w + px) * 3;
            img[k] = 255; img[k + 1] = 0; img[k + 2] = 0;
        }}
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(&img);
    std::fs::write(&a[2], out)?;
    Ok(())
}
