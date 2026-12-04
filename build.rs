// 编译 Slint 界面，固定 Material 样式
use slint_build::CompilerConfiguration;

fn main() {
    let config = CompilerConfiguration::new().with_style("material".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint 编译失败");
}
