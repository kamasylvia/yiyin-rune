use framing_core::exif::normalize::{
    exposure_program_name, metering_mode_name, white_balance_name,
};

#[test]
fn enum_names_match_exiftool() {
    assert_eq!(white_balance_name(0), "Auto");
    assert_eq!(white_balance_name(1), "Manual");
    assert_eq!(white_balance_name(2), "Unknown (2)");

    let programs = [
        "Not Defined",
        "Manual",
        "Program AE",
        "Aperture-priority AE",
        "Shutter speed priority AE",
        "Creative (Slow speed)",
        "Action (High speed)",
        "Portrait",
        "Landscape",
        "Bulb",
    ];
    for (value, expected) in programs.iter().enumerate() {
        assert_eq!(
            exposure_program_name(u32::try_from(value).expect("遍历值在 u32 内")),
            *expected
        );
    }
    assert_eq!(exposure_program_name(42), "Unknown (42)");

    let modes = [
        "Unknown",
        "Average",
        "Center-weighted average",
        "Spot",
        "Multi-spot",
        "Multi-segment",
        "Partial",
        "Unknown (7)",
    ];
    for (value, expected) in modes.iter().enumerate() {
        assert_eq!(
            metering_mode_name(u32::try_from(value).expect("遍历值在 u32 内")),
            *expected
        );
    }
    assert_eq!(metering_mode_name(255), "Other");
    assert_eq!(metering_mode_name(99), "Unknown (99)");
}
