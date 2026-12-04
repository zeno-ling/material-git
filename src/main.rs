// Slint 界面与 Git 后端桥接
mod git;

use git::RepoState;
use slint::{SharedString, VecModel};
use std::path::PathBuf;

slint::include_modules!();

fn refresh(app: &slint::Weak<App>, message: &str) {
    let app = app.upgrade().expect("应用实例已释放");
    let root = app.get_repo_root().to_string();
    if root.is_empty() {
        return;
    }
    let state = match git::load_repo_state(&PathBuf::from(&root)) {
        Ok(s) => s,
        Err(e) => {
            app.set_status_message(SharedString::from(e.to_string()));
            return;
        }
    };
    apply_state(&app, &state);
    app.set_status_message(SharedString::from(message));
}

fn apply_state(app: &App, state: &RepoState) {
    app.set_repo_root(SharedString::from(state.root.clone()));
    app.set_current_branch(SharedString::from(state.current_branch.clone()));

    let file_rows: VecModel<FileRow> = state
        .files
        .iter()
        .map(|f| FileRow {
            path: SharedString::from(f.path.clone()),
            index_status: SharedString::from(f.index_status.to_string()),
            worktree_status: SharedString::from(f.worktree_status.to_string()),
            staged: f.index_status != ' ' && f.index_status != '?',
        })
        .collect();
    app.set_files(std::rc::Rc::new(file_rows).into());

    let branch_rows: VecModel<BranchRow> = state
        .branches
        .iter()
        .map(|b| BranchRow {
            name: SharedString::from(b.name.clone()),
            current: b.current,
        })
        .collect();
    app.set_branch_list(std::rc::Rc::new(branch_rows).into());

    let commit_rows: VecModel<CommitRow> = state
        .history
        .iter()
        .map(|c| CommitRow {
            hash: SharedString::from(c.short_hash.clone()),
            message: SharedString::from(c.message.clone()),
        })
        .collect();
    app.set_history_list(std::rc::Rc::new(commit_rows).into());
}

fn main() {
    let app = App::new().expect("创建界面失败");

    // 启动时尝试打开当前目录所在仓库
    let cwd = std::env::current_dir().expect("读取当前目录失败");
    if let Ok(state) = git::load_repo_state(&cwd) {
        apply_state(&app, &state);
        app.set_repo_input(SharedString::from(state.root.clone()));
        app.set_status_message(SharedString::from("已打开仓库"));
    } else {
        app.set_repo_input(SharedString::from(cwd.to_string_lossy().into_owned()));
        app.set_status_message(SharedString::from("未打开仓库，请输入路径"));
    }

    let weak = app.as_weak();
    let weak_clone = weak.clone();
    app.on_open_repo(move || {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let path = app.get_repo_input().to_string();
        if path.trim().is_empty() {
            app.set_status_message(SharedString::from("路径为空"));
            return;
        }
        match git::load_repo_state(&PathBuf::from(&path)) {
            Ok(state) => {
                apply_state(&app, &state);
                app.set_status_message(SharedString::from("已打开仓库"));
            }
            Err(e) => {
                app.set_status_message(SharedString::from(e.to_string()));
            }
        }
    });

    let weak_clone = weak.clone();
    app.on_stage_file(move |path| {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        match git::stage(&PathBuf::from(&root), &path) {
            Ok(()) => refresh(&weak_clone, "已暂存"),
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    let weak_clone = weak.clone();
    app.on_unstage_file(move |path| {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        match git::unstage(&PathBuf::from(&root), &path) {
            Ok(()) => refresh(&weak_clone, "已取消暂存"),
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    let weak_clone = weak.clone();
    app.on_commit_changes(move |message| {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        let message = message.trim().to_string();
        if message.is_empty() {
            app.set_status_message(SharedString::from("提交信息为空"));
            return;
        }
        match git::commit(&PathBuf::from(&root), &message) {
            Ok(()) => refresh(&weak_clone, "提交成功"),
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    let weak_clone = weak.clone();
    app.on_checkout_branch(move |branch| {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        match git::checkout(&PathBuf::from(&root), &branch) {
            Ok(()) => refresh(&weak_clone, &format!("已切换到 {branch}")),
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    let weak_clone = weak.clone();
    app.on_pull(move || {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        match git::pull(&PathBuf::from(&root)) {
            Ok(out) => {
                let msg = if out.trim().is_empty() {
                    "拉取完成".to_string()
                } else {
                    format!("拉取完成：{}", out.trim())
                };
                refresh(&weak_clone, &msg);
            }
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    let weak_clone = weak.clone();
    app.on_push(move || {
        let app = weak_clone.upgrade().expect("应用实例已释放");
        let root = app.get_repo_root().to_string();
        if root.is_empty() {
            return;
        }
        match git::push(&PathBuf::from(&root)) {
            Ok(out) => {
                let msg = if out.trim().is_empty() {
                    "推送完成".to_string()
                } else {
                    format!("推送完成：{}", out.trim())
                };
                refresh(&weak_clone, &msg);
            }
            Err(e) => app.set_status_message(SharedString::from(e.to_string())),
        }
    });

    app.run().expect("界面运行失败");
}
