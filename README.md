# Material Git

Rust + Slint 实现的 Material Design 风格 Git 桌面客户端。

- 界面：Slint 声明式 UI，`material` 样式，自动适配系统明暗配色
- Git 后端：调用系统 `git`，沿用本机 SSH、凭据助手、钩子与 LFS 配置
- 平台：Linux（其他 Slint 支持的平台理论上可用）

## 功能

- 打开本地仓库，查看工作区文件状态（暂存区/工作区两列状态码）
- 暂存、取消暂存、填写提交信息并提交
- 分支列表与切换
- 提交历史（最近 100 条）
- 拉取与推送

## 构建

依赖 Rust 1.85+ 与系统 `git`。

```bash
cargo build --release
```

## 运行

```bash
./target/release/material-git
```

启动时自动探测当前目录所在仓库；也可在左侧输入路径后点「打开」。

## 测试

```bash
cargo test
```

## 许可

AGPL-3.0，见 [LICENSE](LICENSE)。
