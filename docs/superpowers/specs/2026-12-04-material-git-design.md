# Material Git Desktop Client 设计

日期：2026-12-04

## 意图

用 Rust 开发一个 Material Design 风格的 Git 桌面端，本机 Linux 桌面可运行。界面与 Git 操作都由 Rust 进程完成，Git 行为沿用本机已安装的 git 及其配置。

## 目标

- 使用 Slint 声明式界面，启用 Material 样式，自动适配系统明暗配色。
- 打开本地 Git 仓库，查看文件状态、暂存与取消暂存、填写提交信息并提交。
- 查看分支列表、切换分支、查看提交历史、执行拉取与推送。
- Git 操作通过 `std::process::Command` 调用系统 `git`。
- 错误信息显示在界面状态栏，不静默失败。

## 非目标

- 不实现冲突编辑器、图形化 rebase 与逐行暂存。
- 不实现 GitHub 与 GitLab 的拉取请求界面。
- 不内置认证或令牌管理，凭据交给系统 git、SSH 与 credential helper。
- 不把工作区其他目录初始化为 Git 仓库；本项目自身作为独立仓库发布到 GitHub。

## 约束

- 工作区位于 `/home/eve/Documents/dsh`，遵守其中的 `AGENTS.md`。
- Rust 工具链为 1.100.1，项目 edition 2021，二进制目标在 `Cargo.toml` 显式声明。
- 系统已有 git 2.56.1、glib 2.90.2、gtk 3.24.52、webkit2gtk 4.1 54.4。
- Slint crate 当前版本为 1.19.1，Material 样式由 `SLINT_STYLE=material` 启用。
- 依赖限定为 `slint` 与 `slint-build`，Git 逻辑只用标准库调用外部命令。
- 全部错误用 `Result` 向上传播，界面层把错误写到状态栏。

## 方案取舍

考虑过四种界面路线：

1. Tauri 2 配 React 与 MUI。Material 组件最完整，界面运行在 WebView，Rust 只做后端。与用户选择的 Slint 路线不符。
2. Iced 纯 Rust 自绘。无 WebView，Material 观感需要自行实现，样式与组件代码量较大。
3. GPUI 纯 Rust。性能高，Drift 已验证适合 Git 客户端，但应用接口仍在变动，资料较少。
4. Slint 声明式。Rust 后端配 `.slint` 界面文件，内置 Material 样式与 Palette，正好满足 Material 风格与纯 Rust 逻辑的要求。

采用方案 4。该选择由用户明确指定。

Git 后端考虑过 git2 crate 与直接调用系统 git。采用直接调用系统 git，因为凭证助手、SSH、钩子与 LFS 都能沿用本机现有配置，符合用户选择。

## 设计说明

### 目录

- `Cargo.toml`：包定义与显式二进制目标。
- `build.rs`：调用 `slint_build::compile_with_config`，将样式设为 `material`。
- `ui/app.slint`：窗口、导航、文件列表、提交区、历史列表、状态栏与回调声明。
- `src/git.rs`：Git 命令封装与输出解析。
- `src/main.rs`：Slint 界面与 Git 后端桥接。
- `tests/git.rs`：在临时仓库中验证状态解析与提交流程。

### Git 后端接口

`src/git.rs` 暴露以下能力与对应命令：

- `discover_repo(path)`：`git -C <path> rev-parse --show-toplevel`
- `status(repo)`：`git -C <repo> status --porcelain=v1 -z --untracked-files=all`
- `branches(repo)`：`git -C <repo> branch --format=%(refname:short)`
- `current_branch(repo)`：`git -C <repo> branch --show-current`
- `checkout(repo, branch)`：`git -C <repo> checkout <branch>`
- `stage(repo, path)`：`git -C <repo> add -- <path>`
- `unstage(repo, path)`：`git -C <repo> restore --staged -- <path>`
- `commit(repo, message)`：`git -C <repo> commit -m <message>`
- `history(repo)`：`git -C <repo> log --oneline -n 100 --decorate`
- `pull(repo)`：`git -C <repo> pull`
- `push(repo)`：`git -C <repo> push`

所有命令捕获标准输出与错误输出，退出码非零时返回带命令与错误文本的错误。不调用 shell，参数作为独立进程参数传入，避免路径与提交信息中的特殊字符引发问题。

### 数据结构

- `FileStatus`：`path`、`index_status`、`worktree_status`，由 porcelain 的两字符状态码解析。
- `Branch`：分支名与是否当前分支。
- `CommitLine`：提交短哈希与说明文字。
- `AppState`：当前仓库、状态列表、分支列表、提交历史、状态栏消息。

### 界面行为

- 启动时尝试打开当前目录所在仓库；找不到则显示“未打开仓库”与目录输入。
- 打开仓库后显示文件状态、分支与历史。
- 文件行提供暂存与取消暂存按钮，操作后自动刷新状态。
- 提交区包含主题输入框与提交按钮，提交成功后清空输入框并刷新状态与历史。
- 分支列表点击非当前分支时切换分支。
- 工具栏提供拉取与推送按钮，完成后刷新状态与历史。
- 状态栏显示最近一次操作的成功或失败信息。

### Material 表现

- `build.rs` 固定 `SLINT_STYLE=material`，系统明暗设置由 Slint 自动适配。
- 界面组件使用 Slint 标准控件：`Button`、`LineEdit`、`ListView`、`TabWidget`、`ScrollView`。
- 配色通过 `Palette` 取值，保证边框、强调色、选中项与 Material 样式一致。
- 布局使用 Material 常见的工具栏、导航区与内容卡片结构，间隔取 `StyleMetrics.layout-padding` 的整数倍。

## 验证

- `cargo fmt` 通过。
- `cargo clippy --all-targets -- -D warnings` 通过。
- `cargo test` 通过，包括临时仓库中的状态解析与提交测试。
- 启动应用，加载测试仓库，人工确认界面显示、暂存、提交与历史刷新可用。
