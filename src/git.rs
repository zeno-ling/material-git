// Git 命令封装与输出解析。所有操作调用系统 git，参数独立传入，不用 shell。
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct FileStatus {
    pub path: String,
    pub index_status: char,
    pub worktree_status: char,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub name: String,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommitLine {
    pub short_hash: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RepoState {
    pub root: String,
    pub current_branch: String,
    pub files: Vec<FileStatus>,
    pub branches: Vec<Branch>,
    pub history: Vec<CommitLine>,
}

#[derive(Debug)]
pub struct GitError {
    pub command: String,
    pub stderr: String,
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "git 命令失败：{} — {}", self.command, self.stderr.trim())
    }
}

fn run_git(repo: &Path, args: &[&str]) -> Result<String, GitError> {
    let command = format!("git -C {} {}", repo.display(), args.join(" "));
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| GitError {
            command: command.clone(),
            stderr: e.to_string(),
        })?;
    if !output.status.success() {
        return Err(GitError {
            command,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// 从给定目录向上探测仓库根目录
pub fn discover_repo(path: &Path) -> Result<String, GitError> {
    let out = run_git(path, &["rev-parse", "--show-toplevel"])?;
    Ok(out.trim().to_string())
}

/// 解析 `status --porcelain=v1 -z` 输出。条目以 NUL 分隔，改名条目后跟原始路径。
pub fn parse_status(output: &str) -> Vec<FileStatus> {
    let mut files = Vec::new();
    let mut parts = output.split('\0').filter(|s| !s.is_empty());
    while let Some(entry) = parts.next() {
        let bytes = entry.as_bytes();
        if bytes.len() < 4 {
            continue;
        }
        let index_status = bytes[0] as char;
        let worktree_status = bytes[1] as char;
        let mut path = entry[3..].to_string();
        // R 或 C 时下一个 NUL 段是原始路径，跳过
        if index_status == 'R' || index_status == 'C' {
            parts.next();
        }
        if path.starts_with('"') && path.ends_with('"') && path.len() >= 2 {
            path = path[1..path.len() - 1].to_string();
        }
        files.push(FileStatus {
            path,
            index_status,
            worktree_status,
        });
    }
    files
}

pub fn status(repo: &Path) -> Result<Vec<FileStatus>, GitError> {
    let out = run_git(
        repo,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    Ok(parse_status(&out))
}

pub fn branches(repo: &Path) -> Result<Vec<Branch>, GitError> {
    let current = current_branch(repo).unwrap_or_default();
    let out = run_git(repo, &["branch", "--format=%(refname:short)"])?;
    Ok(out
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let name = l.trim().trim_start_matches("* ").to_string();
            Branch {
                current: name == current,
                name,
            }
        })
        .collect())
}

pub fn current_branch(repo: &Path) -> Result<String, GitError> {
    let out = run_git(repo, &["branch", "--show-current"])?;
    Ok(out.trim().to_string())
}

pub fn checkout(repo: &Path, branch: &str) -> Result<(), GitError> {
    run_git(repo, &["checkout", branch]).map(|_| ())
}

pub fn stage(repo: &Path, path: &str) -> Result<(), GitError> {
    run_git(repo, &["add", "--", path]).map(|_| ())
}

pub fn unstage(repo: &Path, path: &str) -> Result<(), GitError> {
    // restore --staged 需要解析 HEAD；空仓库（无提交）时改用 rm --cached 从索引移除
    let has_head = run_git(repo, &["rev-parse", "--verify", "HEAD"]).is_ok();
    if has_head {
        run_git(repo, &["restore", "--staged", "--", path]).map(|_| ())
    } else {
        run_git(repo, &["rm", "--cached", "--quiet", "--", path]).map(|_| ())
    }
}

pub fn commit(repo: &Path, message: &str) -> Result<(), GitError> {
    run_git(repo, &["commit", "-m", message]).map(|_| ())
}

/// 解析 `log --oneline --decorate` 每行为 `<短哈希> <说明>`
pub fn parse_history(output: &str) -> Vec<CommitLine> {
    output
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let mut it = l.splitn(2, ' ');
            let hash = it.next()?.to_string();
            let msg = it.next().unwrap_or("").to_string();
            Some(CommitLine {
                short_hash: hash,
                message: msg,
            })
        })
        .collect()
}

pub fn history(repo: &Path) -> Result<Vec<CommitLine>, GitError> {
    // 用固定格式取哈希与说明，不受 --decorate 括号影响
    let out = run_git(repo, &["log", "--pretty=format:%h %s", "-n", "100"])?;
    Ok(parse_history(&out))
}

pub fn pull(repo: &Path) -> Result<String, GitError> {
    run_git(repo, &["pull"])
}

pub fn push(repo: &Path) -> Result<String, GitError> {
    run_git(repo, &["push"])
}

/// 一次性收集仓库完整状态
pub fn load_repo_state(path: &Path) -> Result<RepoState, GitError> {
    let root = discover_repo(path)?;
    let root_path = Path::new(&root);
    Ok(RepoState {
        current_branch: current_branch(root_path)?,
        files: status(root_path)?,
        branches: branches(root_path)?,
        history: history(root_path)?,
        root,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("git 运行失败");
        assert!(
            out.status.success(),
            "git {:?} 失败: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_repo() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "material-git-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        git(&dir, &["init", "-q"]);
        git(&dir, &["config", "user.email", "test@example.com"]);
        git(&dir, &["config", "user.name", "Test"]);
        dir
    }

    #[test]
    fn parse_status_handles_entries() {
        let out = "M  a.txt\0?? b.txt\0 D c.txt\0";
        let files = parse_status(out);
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].path, "a.txt");
        assert_eq!(files[0].index_status, 'M');
        assert_eq!(files[1].worktree_status, '?');
        assert_eq!(files[2].index_status, ' ');
        assert_eq!(files[2].worktree_status, 'D');
    }

    #[test]
    fn parse_history_handles_lines() {
        let out = "abc1234 first\ndef5678 second";
        let lines = parse_history(out);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].short_hash, "abc1234");
        assert_eq!(lines[1].message, "second");
    }

    #[test]
    fn discover_and_commit_flow() {
        let dir = init_repo();
        fs::write(dir.join("a.txt"), "hello\n").expect("写文件失败");
        let root = discover_repo(&dir).expect("探测仓库失败");
        assert!(root.ends_with(&*dir.file_name().unwrap().to_string_lossy()));

        let st = status(Path::new(&root)).expect("status 失败");
        assert_eq!(st.len(), 1);
        assert_eq!(st[0].worktree_status, '?');

        stage(Path::new(&root), "a.txt").expect("add 失败");
        let st = status(Path::new(&root)).expect("status 失败");
        assert_eq!(st[0].index_status, 'A');

        commit(Path::new(&root), "first commit").expect("commit 失败");
        let st = status(Path::new(&root)).expect("status 失败");
        assert!(st.is_empty());

        let hist = history(Path::new(&root)).expect("log 失败");
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].message, "first commit");

        let brs = branches(Path::new(&root)).expect("branch 失败");
        assert_eq!(brs.len(), 1);
        assert!(brs[0].current);

        // 分支切换
        git(Path::new(&root), &["checkout", "-q", "-b", "feature"]);
        let brs = branches(Path::new(&root)).expect("branch 失败");
        assert!(brs.iter().any(|b| b.name == "feature" && b.current));

        // 失败命令返回错误：切到不存在的分支
        let err = checkout(Path::new(&root), "no-such-branch").expect_err("不存在分支应失败");
        assert!(!err.stderr.is_empty());

        fs::remove_dir_all(&dir).expect("清理临时目录失败");
    }

    #[test]
    fn unstage_restores_file() {
        let dir = init_repo();
        fs::write(dir.join("b.txt"), "x\n").expect("写文件失败");
        let root = discover_repo(&dir).expect("探测仓库失败");
        stage(Path::new(&root), "b.txt").expect("add 失败");
        unstage(Path::new(&root), "b.txt").expect("restore 失败");
        let st = status(Path::new(&root)).expect("status 失败");
        // 空仓库中 rm --cached 后文件回到未跟踪状态（??）
        assert_eq!(st[0].index_status, '?');
        assert_eq!(st[0].worktree_status, '?');
        fs::remove_dir_all(&dir).expect("清理临时目录失败");
    }
}
