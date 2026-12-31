//! 通过 pkg-config 定位 libheif 并链接；HEIC 导出依赖它自带的 HEVC 编码器（x265）。
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let Ok(output) = Command::new("pkg-config")
        .args(["--libs-only-L", "--libs-only-l", "libheif"])
        .output()
    else {
        eprintln!("framing-core 需要通过 pkg-config 定位 libheif，但本机没有 pkg-config。");
        std::process::exit(1);
    };
    if !output.status.success() {
        eprintln!(
            "framing-core 找不到 libheif：请先安装（macOS: brew install libheif；Debian: libheif-dev）。\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        std::process::exit(1);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut linked = false;
    for token in text.split_whitespace() {
        if let Some(path) = token.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        } else if let Some(name) = token.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={name}");
            linked = true;
        }
    }
    if !linked {
        eprintln!("pkg-config 返回的 libheif 链接项里没有 -l 标志：{text}");
        std::process::exit(1);
    }
}
