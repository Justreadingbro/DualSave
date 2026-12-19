#[test]
fn embedded_window_icon_decodes() {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("icon.png must be a valid PNG");
    assert_eq!(icon.width, 256);
    assert_eq!(icon.height, 256);
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}

#[test]
fn ico_contains_all_required_sizes() {
    let bytes = include_bytes!("../assets/icon.ico");
    assert_eq!(&bytes[0..4], &[0, 0, 1, 0]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut sizes: Vec<u32> = (0..count)
        .map(|i| {
            let w = bytes[6 + i * 16];
            if w == 0 {
                256
            } else {
                u32::from(w)
            }
        })
        .collect();
    sizes.sort_unstable();
    assert_eq!(sizes, vec![16, 24, 32, 48, 64, 128, 256]);
}
