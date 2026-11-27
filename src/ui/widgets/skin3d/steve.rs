pub fn default_steve_rgba() -> (Vec<u8>, u32, u32) {
    let (w, h) = (64u32, 64u32);
    let mut d = vec![0u8; (w * h * 4) as usize];
    let skin = [198u8, 139, 102, 255];
    let hair = [66u8, 40, 24, 255];
    let shirt = [20u8, 130, 130, 255];
    let pants = [55u8, 60, 150, 255];
    let shoe = [55u8, 55, 55, 255];
    let eye = [235u8, 235, 235, 255];
    let pupil = [45u8, 70, 150, 255];
    let fill = |d: &mut [u8], x0: u32, y0: u32, rw: u32, rh: u32, c: [u8; 4]| {
        for y in y0..(y0 + rh).min(h) {
            for x in x0..(x0 + rw).min(w) {
                let i = ((y * w + x) * 4) as usize;
                d[i..i + 4].copy_from_slice(&c);
            }
        }
    };
    // Head: base skin, hair cap/back, fringe, face.
    fill(&mut d, 0, 0, 32, 16, skin);
    fill(&mut d, 8, 0, 8, 8, hair); // top
    fill(&mut d, 24, 8, 8, 8, hair); // back
    fill(&mut d, 0, 8, 8, 2, hair); // right fringe
    fill(&mut d, 8, 8, 8, 2, hair); // front fringe
    fill(&mut d, 16, 8, 8, 2, hair); // left fringe
    fill(&mut d, 10, 12, 2, 1, eye);
    fill(&mut d, 13, 12, 2, 1, eye);
    fill(&mut d, 11, 12, 1, 1, pupil);
    fill(&mut d, 14, 12, 1, 1, pupil);
    fill(&mut d, 11, 14, 2, 1, [140, 80, 70, 255]);
    // Body: shirt.
    fill(&mut d, 16, 16, 24, 16, shirt);
    fill(&mut d, 20, 20, 8, 12, [16, 110, 110, 255]); // front panel
                                                      // Right arm: skin with a short sleeve and top cap.
    fill(&mut d, 40, 16, 16, 16, skin);
    fill(&mut d, 44, 16, 4, 4, shirt);
    fill(&mut d, 40, 20, 16, 4, shirt);
    // Right leg.
    fill(&mut d, 0, 16, 16, 16, pants);
    fill(&mut d, 0, 28, 16, 4, shoe);
    // Left leg.
    fill(&mut d, 16, 48, 16, 16, pants);
    fill(&mut d, 16, 60, 16, 4, shoe);
    // Left arm.
    fill(&mut d, 32, 48, 16, 16, skin);
    fill(&mut d, 36, 48, 4, 4, shirt);
    fill(&mut d, 32, 52, 16, 4, shirt);
    (d, w, h)
}
