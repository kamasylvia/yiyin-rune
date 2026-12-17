use super::*;

#[test]
fn aspect_ratio_and_view_box_parsing_branches() {
    assert!(matches!(
        parse_aspect_ratio(None).unwrap(),
        AspectRatio::Meet
    ));
    assert!(matches!(
        parse_aspect_ratio(Some("  xMidYMid   meet ")).unwrap(),
        AspectRatio::Meet
    ));
    assert!(matches!(
        parse_aspect_ratio(Some("none")).unwrap(),
        AspectRatio::None
    ));
    assert!(parse_aspect_ratio(Some("xMidYMid")).is_err());
    assert!(parse_aspect_ratio(Some("xMidYMid slice")).is_err());
    assert!(parse_aspect_ratio(Some("defer xMidYMid meet")).is_err());

    assert_eq!(
        parse_view_box("0, 0, 10, 20").unwrap(),
        (0.0, 0.0, 10.0, 20.0)
    );
    assert!(parse_view_box("0 0 10").is_err());
    assert!(parse_view_box("0 0 10 20 30").is_err());
    assert!(parse_view_box("0 0 inf 20").is_err());
    assert!(parse_view_box("0 0 0 20").is_err());
    assert!(parse_view_box("0 0 10 -1").is_err());
}

#[test]
fn mapping_none_corners() {
    let mapping = Mapping::none((10.0, 20.0, 100.0, 50.0), 200.0, 100.0);
    assert_eq!(mapping.map(10.0, 20.0), (0.0, 0.0));
    assert_eq!(mapping.map(110.0, 70.0), (200.0, 100.0));
}

#[test]
fn root_tag_with_quoted_gt_and_rewrite() {
    let (start, end) =
        find_root_tag("<svg width=\"4\" data-note=\"a>b\" height=\"2\"><rect/></svg>").unwrap();
    let tag = "<svg width=\"4\" data-note=\"a>b\" height=\"2\"><rect/></svg>";
    assert_eq!(
        &tag[start..end],
        "<svg width=\"4\" data-note=\"a>b\" height=\"2\">"
    );
    assert!(find_root_tag("<svgx>").is_none());
    assert!(find_root_tag("nothing").is_none());
    let rewritten = rewrite_root(tag, start, end, 5, 3, (0.0, 0.0, 4.0, 2.0));
    assert!(rewritten.contains("data-note=\"a>b\""));
    let bool_source = "<svg hidden width=\"4\" height=\"2\"></svg>";
    let (bs, be) = find_root_tag(bool_source).unwrap();
    let bool_rewritten = rewrite_root(bool_source, bs, be, 4, 2, (0.0, 0.0, 4.0, 2.0));
    assert!(bool_rewritten.contains(" hidden"));
    assert!(rewritten.contains("preserveAspectRatio=\"none\""));
    assert!(rewritten.contains("width=\"5\""));
    let self_closing_source = "<svg width=\"4\"/>";
    let (self_start, self_end) = find_root_tag(self_closing_source).unwrap();
    let self_closing = rewrite_root(
        self_closing_source,
        self_start,
        self_end,
        4,
        2,
        (0.0, 0.0, 4.0, 2.0),
    );
    assert!(self_closing.ends_with("/>"));
}

#[test]
fn render_icon_fractional_placement_and_errors() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"><rect x=\"0\" y=\"0\" width=\"4\" height=\"2\" fill=\"#ffffff\"/></svg>";
    let patch = render_icon(svg, 1.5, 2.25, 4.0, 2.0).unwrap();
    assert_eq!((patch.left, patch.top), (1, 2));
    assert_eq!((patch.width, patch.height), (5, 3));
    assert_eq!(patch.pixels.len(), 5 * 3 * 4);
    assert!(
        patch
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 0)
    );

    let integer = render_icon(svg, 3.0, 4.0, 4.0, 2.0).unwrap();
    assert_eq!((integer.width, integer.height), (4, 2));

    assert!(render_icon(svg, 0.0, 0.0, 4.5, 2.0).is_err());
    assert!(render_icon(svg, 0.0, 0.0, 0.0, 2.0).is_err());
    assert!(render_icon("no svg", 0.0, 0.0, 4.0, 2.0).is_err());
    let sliced = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\" viewBox=\"0 0 4 2\" preserveAspectRatio=\"xMidYMid slice\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(sliced, 0.0, 0.0, 4.0, 2.0).is_err());
    let bad_view_box = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\" viewBox=\"0 0 4\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(bad_view_box, 0.0, 0.0, 4.0, 2.0).is_err());
    let none_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\" viewBox=\"0 0 8 4\" preserveAspectRatio=\"none\"><rect width=\"8\" height=\"4\" fill=\"#000000\"/></svg>";
    let none_patch = render_icon(none_svg, 0.0, 0.0, 4.0, 2.0).unwrap();
    assert!(
        none_patch
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 0)
    );
}

#[test]
fn render_icon_error_and_root_forms() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"><rect width=\"4\" height=\"2\" fill=\"#ffffff\"/></svg>";
    assert!(render_icon(svg, f64::NAN, 0.0, 4.0, 2.0).is_err());
    assert!(render_icon(svg, 0.0, f64::INFINITY, 4.0, 2.0).is_err());
    assert!(render_icon(svg, 0.0, 0.0, 1e20, 2.0).is_err());
    assert!(render_icon(svg, 1e20, 0.0, 4.0, 2.0).is_err());
    assert!(render_icon(svg, 0.0, 0.0, -4.0, 2.0).is_err());
    let self_closing = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"2\" height=\"1\"/>";
    let patch = render_icon(self_closing, 0.0, 0.0, 2.0, 1.0).unwrap();
    assert_eq!((patch.width, patch.height), (2, 1));
    assert!(patch.pixels.iter().all(|&value| value == 0));
    let single_quoted = "<svg xmlns='http://www.w3.org/2000/svg' width=4 height=2><rect width='4' height='2' fill='#ffffff'/></svg>";
    let quoted_patch = render_icon(single_quoted, 0.0, 0.0, 4.0, 2.0).unwrap();
    assert!(
        quoted_patch
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 0)
    );
    assert!(find_root_tag("<svg width=\"4\"").is_none());
    assert!(parse_aspect_ratio(Some("")).is_err());
}

#[test]
fn root_attribute_parsing_branches() {
    assert!(parse_root_attributes("").is_empty());
    assert!(parse_root_attributes("<sv").is_empty());
    assert!(parse_root_attributes("<svg   ").is_empty());
    let slash_name = parse_root_attributes("<svg a/>");
    assert_eq!(slash_name.len(), 1);
    assert_eq!(slash_name[0].name, "a");
    assert_eq!(slash_name[0].value, "");
    assert!(slash_name[0].quote.is_none());
    let spaced = parse_root_attributes("<svg a = \"x\" b= 'y' c=z>");
    assert_eq!(spaced.len(), 3);
    assert_eq!(spaced[0].value, "x");
    assert_eq!(spaced[0].quote, Some('"'));
    assert_eq!(spaced[1].value, "y");
    assert_eq!(spaced[1].quote, Some('\''));
    assert_eq!(spaced[2].value, "z");
    let eof_quote = parse_root_attributes("<svg a=\"x");
    assert_eq!(eof_quote[0].value, "x");
    let eof_plain = parse_root_attributes("<svg a=x");
    assert_eq!(eof_plain[0].value, "x");
    let eof_equals = parse_root_attributes("<svg a=");
    assert_eq!(eof_equals[0].value, "");
    let eof_equals_space = parse_root_attributes("<svg a=  ");
    assert_eq!(eof_equals_space[0].value, "");
    let slash_after = parse_root_attributes("<svg a=\"1\"/b=\"2\">");
    assert_eq!(slash_after.len(), 2);
    let close_after_name = parse_root_attributes("<svg a>");
    assert_eq!(close_after_name.len(), 1);
    assert_eq!(close_after_name[0].name, "a");
    assert!(find_root_tag("<svg").is_none());
    assert!(find_root_tag("<svg>").is_some());
    assert!(find_root_tag("<svgx<svg width=\"1\">").is_some());
    assert!(find_root_tag("text<svg/>").is_some());
}

#[test]
fn clip_coefficient_edges() {
    assert_eq!(clip_coefficient(0.0), 0);
    assert_eq!(clip_coefficient(0.25), 64);
    assert_eq!(clip_coefficient(0.5), 128);
    assert_eq!(clip_coefficient(0.75), 191);
    assert_eq!(clip_coefficient(1.0), 255);
    assert_eq!(multiply_round(255, 255), 255);
    assert_eq!(multiply_round(255, 0), 0);
    assert_eq!(multiply_round(0, 128), 0);
}

#[test]
fn clip_fractions_handles_zero_and_negative() {
    assert_eq!(clip_fractions(0.0), (1.0, 0.0));
    assert_eq!(clip_fractions(-0.25), (1.0, 0.0));
    assert_eq!(clip_fractions(0.25), (0.75, 0.25));
    assert_eq!(clip_fractions(1.0), (0.0, 1.0));
}

#[test]
fn parse_root_attributes_edge_branches() {
    let empty_name = parse_root_attributes("<svg =\"x\">");
    assert!(empty_name.is_empty());
    let empty_name_plain = parse_root_attributes("<svg =>");
    assert!(empty_name_plain.is_empty());
    let trailing_space = parse_root_attributes("<svg a=   ");
    assert_eq!(trailing_space.len(), 1);
    assert_eq!(trailing_space[0].value, "");
    let bare_name = parse_root_attributes("<svg a");
    assert_eq!(bare_name.len(), 1);
    assert_eq!(bare_name[0].name, "a");
    let slash_after_quote = parse_root_attributes("<svg a=\"1\"/>");
    assert_eq!(slash_after_quote.len(), 1);
    assert_eq!(slash_after_quote[0].value, "1");
    let quote_with_spaces = parse_root_attributes("<svg a =  'v v' b=\"2\">");
    assert_eq!(quote_with_spaces.len(), 2);
    assert_eq!(quote_with_spaces[0].value, "v v");
    assert_eq!(quote_with_spaces[0].quote, Some('\''));
    assert_eq!(quote_with_spaces[1].value, "2");
}

#[test]
fn parse_view_box_rejects_each_bad_number() {
    for bad in [
        "x 0 10 20",
        "0 x 10 20",
        "0 0 x 20",
        "0 0 10 x",
        "0 0 inf 20",
        "0 0 10 nan",
        "0 0 0 20",
        "0 0 10 -1",
        "0 0 10 20 30",
        "0 0 10",
    ] {
        assert!(parse_view_box(bad).is_err(), "{bad}");
    }
}

#[test]
fn render_icon_rejects_malformed_svgs() {
    let plain = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon("<div width=\"4\" height=\"2\"/>", 0.0, 0.0, 4.0, 2.0).is_err());
    assert!(render_icon("<svg width=\"100%\" height=\"100%\"/>", 0.0, 0.0, 4.0, 2.0).is_err());
    assert!(
        render_icon(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            0.0,
            0.0,
            4.0,
            2.0
        )
        .is_err()
    );
    assert!(
        render_icon(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\" x=\">",
            0.0,
            0.0,
            4.0,
            2.0
        )
        .is_err()
    );
    assert!(render_icon(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"2\"><rect width=\"4\" height=\"2\"/></svg>",
        0.0,
        0.0,
        4.0,
        2.0
    )
    .is_err());
    assert!(render_icon(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"0\"><rect width=\"4\" height=\"2\"/></svg>",
        0.0,
        0.0,
        4.0,
        2.0
    )
    .is_err());
    for view_box in ["x 0 4 2", "0 x 4 2", "0 0 x 2", "0 0 4 x"] {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\" viewBox=\"{view_box}\"><rect width=\"4\" height=\"2\"/></svg>"
        );
        assert!(render_icon(&svg, 0.0, 0.0, 4.0, 2.0).is_err(), "{view_box}");
    }
    assert!(
        render_icon(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"><rect",
            0.0,
            0.0,
            4.0,
            2.0
        )
        .is_err()
    );
    assert!(render_icon(plain, -1e20, 0.0, 4.0, 2.0).is_err());
    assert!(render_icon(plain, 0.0, -1e20, 4.0, 2.0).is_err());
    assert!(render_icon(plain, 0.0, 0.0, f64::NAN, 2.0).is_err());
    assert!(render_icon(plain, 0.0, 0.0, 4.0, f64::INFINITY).is_err());
}

#[test]
fn render_icon_rejects_bad_mapping_and_canvas() {
    let huge_width = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1e400\" height=\"2\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(huge_width, 0.0, 0.0, 4.0, 2.0).is_err());
    let huge_height = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"1e400\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(huge_height, 0.0, 0.0, 4.0, 2.0).is_err());
    let tiny_view_width = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1e-308 2\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(tiny_view_width, 0.0, 0.0, 4.0, 2.0).is_err());
    let tiny_view_height = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 2 1e-308\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(tiny_view_height, 0.0, 0.0, 4.0, 2.0).is_err());
    let too_big = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"><rect width=\"4\" height=\"2\"/></svg>";
    assert!(render_icon(too_big, 0.0, 0.0, f64::from(u32::MAX), f64::from(u32::MAX),).is_err());
}
