#[path = "../windows_resources.rs"]
mod windows_resources;
#[path = "assets/characters/parts.rs"]
mod parts;

use std::{env, fs, path::PathBuf};

//编辑器内嵌内容与桌面发行包使用同一份官方教程清单。
fn main() {
    windows_resources::main();
    println!("cargo:rerun-if-changed=../../tutorials/official.txt");
    let manifest = include_str!("../../tutorials/official.txt");
    let mut packs = String::from("&[\n");
    for name in manifest.lines() {
        let path = format!("/../../tutorials/{name}");
        packs.push_str(&format!("({name:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {path:?}))),\n"));
    }
    packs.push(']');
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo 未提供构建输出目录"));
    fs::write(output.join("official_tutorials.rs"), packs).expect("写入内嵌教程清单失败");
    parts::pack(&output);
}
