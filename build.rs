//! build 脚本：显式声明 cargo 重编触发条件（覆盖默认「包目录任一文件变更即重编」的粗粒度行为）。
//! release：跟踪 ui/dist，保证内嵌前端永远随最新构建刷新（防止 cargo 缓存钉死旧资源）。
//! debug：rust-embed 默认运行时读盘，内嵌资源不参与构建，无需跟踪。
fn main() {
    println!("cargo:rerun-if-changed=src");
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rerun-if-changed=ui/dist");
    }
}
