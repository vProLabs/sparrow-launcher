use sparrow_launcher::ui::widgets::skin3d;
use std::io::Write;
use std::time::Instant;

fn main() {
    let (skin, w, h) = skin3d::default_steve_rgba();
    let (ow, oh) = (240u32, 320u32);
    let iterations: u32 = 25;
    let start = Instant::now();
    let mut buf = Vec::new();
    for _ in 0..iterations {
        buf = skin3d::render_skin_rgba(Some(&skin), w, h, ow, oh);
        // Keep every frame observable so the loop cannot be collapsed.
        std::hint::black_box(&buf);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(iterations);
    println!("rendered {ow}x{oh} in {ms:.3} ms/render (avg of {iterations})");

    let mut ppm = Vec::new();
    write!(ppm, "P6\n{} {}\n255\n", ow, oh).unwrap();
    for p in buf.as_chunks::<4>().0 {
        let a = p[3] as f32 / 255.0;
        for &channel in p.iter().take(3) {
            ppm.push((channel as f32 * a + 245.0 * (1.0 - a)) as u8);
        }
    }
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "skin.ppm".to_string());
    if let Some(parent) = std::path::Path::new(&out).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).unwrap();
        }
    }
    std::fs::write(&out, ppm).unwrap();
    println!("wrote {out}");
}
