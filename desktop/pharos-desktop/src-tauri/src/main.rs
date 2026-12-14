//! release 构建为 Windows GUI 子系统：启动不分配控制台（最终用户零黑窗）；
//! debug 保留控制台子系统，开发时 println! 日志照常可见。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    nanuk_desktop_lib::run()
}
