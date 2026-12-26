#![allow(clippy::expect_used, reason = "测试辅助函数允许 expect")]
mod common;

use std::path::Path;

use common::TempDir;
use yiyin_inbox::{OutputPathError, suggest_output_dir, suggest_output_path};

#[test]
fn output_dir_is_sibling_of_input_dir() {
    let output =
        suggest_output_dir(Path::new("/r/TIFF-PC/a.tif"), Path::new("/r")).expect("应在 root 内");
    assert_eq!(output, Path::new("/r/TIFF-PC-印框"));

    let nested =
        suggest_output_dir(Path::new("/r/x/TIFF-PC/a.tif"), Path::new("/r")).expect("应在 root 内");
    assert_eq!(nested, Path::new("/r/x/TIFF-PC-印框"));
}

#[test]
fn output_dir_for_root_level_input_is_next_to_root() {
    let output = suggest_output_dir(Path::new("/data/inbox/a.tif"), Path::new("/data/inbox"))
        .expect("应在 root 内");
    assert_eq!(output, Path::new("/data/inbox-印框"));

    let output = suggest_output_dir(Path::new("/r/a.tif"), Path::new("/r")).expect("应在 root 内");
    assert_eq!(output, Path::new("/r-印框"));
}

#[test]
fn input_outside_root_or_equal_to_root_is_rejected() {
    let outside = suggest_output_dir(Path::new("/other/TIFF-PC/a.tif"), Path::new("/r"));
    assert!(matches!(outside, Err(OutputPathError::OutsideRoot { .. })));

    let relative = suggest_output_dir(Path::new("TIFF-PC/a.tif"), Path::new("/r"));
    assert!(matches!(relative, Err(OutputPathError::OutsideRoot { .. })));

    let root_itself = suggest_output_dir(Path::new("/r"), Path::new("/r"));
    assert!(matches!(
        root_itself,
        Err(OutputPathError::OutsideRoot { .. })
    ));
}

#[test]
fn output_path_uses_existing_names_and_extension() {
    let existing = vec!["a.jpg".to_string(), "a-1.jpg".to_string()];
    let output = suggest_output_path(
        Path::new("/r/TIFF-PC/a.tif"),
        Path::new("/r"),
        &existing,
        "jpg",
    )
    .expect("应生成路径");
    assert_eq!(output, Path::new("/r/TIFF-PC-印框/a-2.jpg"));

    let fresh = suggest_output_path(Path::new("/r/TIFF-PC/b.tif"), Path::new("/r"), &[], "webp")
        .expect("应生成路径");
    assert_eq!(fresh, Path::new("/r/TIFF-PC-印框/b.webp"));

    let root_level = suggest_output_path(
        Path::new("/data/inbox/a.tif"),
        Path::new("/data/inbox"),
        &[],
        "jpg",
    )
    .expect("应生成路径");
    assert_eq!(root_level, Path::new("/data/inbox-印框/a.jpg"));
}

#[test]
fn suggest_output_path_does_not_touch_disk() {
    let dir = TempDir::new("output-no-write");
    let root = dir.path();
    let input = root.join("TIFF-PC").join("a.tif");
    let output = suggest_output_path(&input, root, &[], "jpg").expect("应生成路径");
    assert_eq!(output, root.join("TIFF-PC-印框").join("a.jpg"));
    assert!(!output.exists());
    assert!(!root.join("TIFF-PC-印框").exists());
    assert!(!input.exists());
}
