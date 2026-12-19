// 在 Windows 发布构建中隐藏额外的控制台黑框
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ffxiv_punch_lib::run();
}
