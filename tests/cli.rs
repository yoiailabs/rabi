use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

struct Repo {
    home: TempDir,
    root: PathBuf,
}

fn checked(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

impl Repo {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().canonicalize().unwrap().join("example project");
        fs::create_dir(&root).unwrap();
        let repo = Self { home, root };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.name", "Fixture"]);
        repo.git(&["config", "user.email", "fixture@example.invalid"]);
        repo.commit("main");
        repo
    }

    fn cmd(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        cmd.current_dir(&self.root)
            .env("HOME", self.home.path())
            .env("XDG_DATA_HOME", self.home.path().join("local data"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE");
        cmd
    }

    fn git(&self, args: &[&str]) -> String {
        checked(self.cmd("git").args(args).output().unwrap())
            .trim_end()
            .to_owned()
    }

    fn commit(&self, text: &str) {
        fs::write(self.root.join("file"), text).unwrap();
        self.git(&["add", "file"]);
        self.git(&["commit", "-qm", text]);
    }

    fn phantom(&self) -> Command {
        self.cmd(env!("CARGO_BIN_EXE_phantom"))
    }

    fn fails(&self, args: &[&str], status: i32, contains: &str) {
        let out = self.phantom().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(status), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(contains),
            "{out:?}"
        );
    }

    fn ok(&self, args: &[&str]) -> String {
        checked(self.phantom().args(args).output().unwrap())
            .trim_end_matches('\n')
            .to_owned()
    }
}

#[test]
fn help_starts_from_workspaces_not_provider_setup() {
    let exe = env!("CARGO_BIN_EXE_phantom");
    let out = Command::new(exe).arg("--help").output().unwrap();
    let help = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(
        help.contains("phantom") && help.contains("workspace"),
        "{help}"
    );
    assert!(!help.contains("rabi") && !help.contains("provider"));
}

#[test]
fn create_starts_from_origin_default_not_the_invoking_branch() {
    let r = Repo::new();
    r.git(&["switch", "-qc", "trunk"]);
    r.commit("default");
    r.git(&["update-ref", "refs/remotes/origin/trunk", "HEAD"]);
    r.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
    ]);
    r.git(&["switch", "-qc", "other"]);
    r.commit("other");
    fs::write(r.root.join("file"), "local changes").unwrap();
    let path = r.ok(&["create", "fix/login"]);
    let ws = Path::new(&path);
    assert!(ws.is_absolute() && !ws.starts_with(&r.root));
    assert!(ws.join(".git").is_file());
    assert_eq!(fs::read_to_string(ws.join("file")).unwrap(), "default");
    assert_eq!(r.git(&["-C", &path, "status", "--porcelain"]), "");
    assert!(r
        .git(&["-C", &path, "branch", "--show-current"])
        .starts_with("phantom/fix/login-"));
    assert_eq!(r.git(&["branch", "--show-current"]), "other");
    assert_eq!(
        fs::read_to_string(r.root.join("file")).unwrap(),
        "local changes"
    );
}

#[test]
fn local_default_is_not_an_agent_topic() {
    let r = Repo::new();
    r.git(&["switch", "-qc", "busy"]);
    r.commit("topic");
    let path = r.ok(&["create", "test"]);
    assert_eq!(
        fs::read_to_string(Path::new(&path).join("file")).unwrap(),
        "main"
    );
    r.git(&["branch", "-m", "main", "production"]);
    r.git(&["switch", "-q", "production"]);
    let second = r.ok(&["create", "test2"]);
    assert_eq!(
        r.git(&["-C", &second, "rev-parse", "HEAD"]),
        r.git(&["rev-parse", "production"])
    );
}

#[test]
fn base_selects_exact_local_or_tracking_branches_not_tags_or_revisions() {
    let r = Repo::new();
    r.git(&["switch", "-qc", "release"]);
    r.commit("next");
    r.git(&["tag", "tag-only"]);
    r.git(&["update-ref", "refs/remotes/origin/next", "HEAD"]);
    r.git(&["switch", "-q", "main"]);
    r.git(&["tag", "release"]);
    for base in [
        "missing",
        "tag-only",
        "main~1",
        "main^{tree}",
        "--help",
        "HEAD",
        "@{-1}",
    ] {
        r.fails(&["create", "bad", &format!("--base={base}")], 2, "base");
    }
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 1);
    for (name, base) in [("side", "release"), ("remote", "origin/next")] {
        let path = r.ok(&["create", name, "--base", base]);
        assert_eq!(
            fs::read_to_string(Path::new(&path).join("file")).unwrap(),
            "next"
        );
    }
}

#[test]
fn repo_config_yields_to_explicit_base_and_can_be_reset() {
    let r = Repo::new();
    r.git(&["switch", "-qc", "develop"]);
    r.commit("develop");
    r.git(&["switch", "-q", "main"]);
    assert_eq!(r.ok(&["config", "get", "base"]), "main");
    r.ok(&["config", "set", "base", "develop"]);
    r.fails(&["config", "set", "base", "typo"], 2, "base");
    assert_eq!(r.ok(&["config", "get", "base"]), "develop");
    let path = r.ok(&["create", "new"]);
    assert_eq!(
        fs::read_to_string(Path::new(&path).join("file")).unwrap(),
        "develop"
    );
    let path = r.ok(&["create", "old", "--base", "main"]);
    assert_eq!(
        fs::read_to_string(Path::new(&path).join("file")).unwrap(),
        "main"
    );
    assert_eq!(r.ok(&["config", "get", "base"]), "develop");
    let other = Repo::new();
    assert_eq!(other.ok(&["config", "get", "base"]), "main");
    r.git(&["branch", "-D", "develop"]);
    r.fails(&["create", "missing"], 2, "base");
    r.ok(&["config", "unset", "base"]);
    assert_eq!(r.ok(&["config", "get", "base"]), "main");
    r.fails(&["config", "set", "other", "main"], 2, "base");
}

#[test]
fn names_are_repo_local_durable_and_only_select_managed_workspaces() {
    let r = Repo::new();
    let manual = r.home.path().join("manual");
    r.git(&["worktree", "add", "-qb", "manual", manual.to_str().unwrap()]);
    assert!(r.ok(&["list"]).is_empty());
    let path = r.ok(&["create", "ui/button"]);
    let another = r.ok(&["create", "api"]);
    assert_eq!(r.ok(&["path", "ui/button"]), path);
    let names = r.ok(&["list"]);
    let names: Vec<_> = names
        .lines()
        .map(|line| line.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(names, ["api", "ui/button"]);
    assert!(!r.ok(&["show", "api"]).contains(&path));
    assert!(r.ok(&["show", "api"]).contains(&another));
    let from_ws = checked(
        r.phantom()
            .current_dir(&path)
            .args(["path", "."])
            .output()
            .unwrap(),
    );
    assert_eq!(from_ws.trim_end(), path);
    assert_eq!(
        checked(
            r.phantom()
                .current_dir(&path)
                .args(["path", "api"])
                .output()
                .unwrap()
        )
        .trim_end(),
        another
    );
    r.fails(&["create", "api"], 4, "already exists");
    for name in ["manual", "does-not-exist", ".", "main"] {
        r.fails(&["path", name], 3, "not found");
    }
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 4);
    let other = Repo::new();
    assert!(other.ok(&["list"]).is_empty());
    assert_ne!(other.ok(&["create", "api"]), another);
}

#[test]
fn invalid_names_cannot_create_reserved_or_path_like_selectors() {
    let r = Repo::new();
    for name in [
        ".",
        "..",
        "",
        "a/../b",
        "./x",
        "/abs",
        "a//b",
        "-a",
        "a.lock",
        "a.",
        "a..b",
        "a/.hidden",
        "a/",
        "a b",
        "a\nline",
        "a;cmd",
        "a\\b",
        &"x".repeat(220),
    ] {
        r.fails(&["create", "--", name], 2, "name");
    }
    assert!(r.ok(&["list"]).is_empty());
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 1);
    assert_eq!(
        r.ok(&["create", "調査/認証-1"]),
        r.ok(&["path", "調査/認証-1"])
    );
}

#[test]
fn exec_passes_exact_argv_streams_and_status_without_switching_the_caller() {
    use std::io::Write;
    use std::process::Stdio;
    let r = Repo::new();
    let path = r.ok(&["create", "fix"]);
    let mut child = r.phantom().args(["exec", "fix", "--", "sh", "-c",
        r#"read -r line; printf '%s\n' "$PHANTOM_WORKSPACE" "$PHANTOM_WORKSPACE_PATH" "$line" "$@"; printf diagnostic >&2; printf changed >file; exit 37"#,
        "sh", "a b", "$(touch oops)", "", "--help", "--", "--json"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"input\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(37), "{output:?}");
    assert_eq!(output.stderr, b"diagnostic");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("fix\n{path}\ninput\na b\n$(touch oops)\n\n--help\n--\n--json\n")
    );
    assert!(!Path::new(&path).join("oops").exists());
    assert_eq!(fs::read_to_string(r.root.join("file")).unwrap(), "main");
    assert_eq!(
        fs::read_to_string(Path::new(&path).join("file")).unwrap(),
        "changed"
    );
    let out = r
        .phantom()
        .env("GIT_DIR", r.root.join(".git"))
        .env("GIT_WORK_TREE", &r.root)
        .env("GIT_INDEX_FILE", r.root.join(".git/index"))
        .args(["exec", "fix", "--", "git", "rev-parse", "--show-toplevel"])
        .output()
        .unwrap();
    assert_eq!(checked(out).trim_end(), path);
    r.fails(&["exec", "fix", "echo", "hello"], 2, "--");
    r.fails(&["exec", "fix", "--"], 2, "--");
    r.fails(&["exec", "unknown", "--", "true"], 3, "not found");
    r.fails(
        &["exec", "fix", "--", "no-such-phantom-program"],
        127,
        "no-such-phantom-program",
    );
}

#[test]
fn exec_does_not_follow_replaced_directories_gitfiles_or_registration_links() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let path = PathBuf::from(r.ok(&["create", "one"]));
    let second = PathBuf::from(r.ok(&["create", "two"]));
    let saved = r.home.path().join("saved");
    let reject = || {
        r.fails(&["exec", "one", "--", "touch", "bad"], 4, "registration");
        r.fails(&["path", "one"], 4, "registration");
        for dir in [&r.root, &path, &second] {
            assert!(!dir.join("bad").exists());
        }
    };
    fs::rename(&path, &saved).unwrap();
    symlink(&r.root, &path).unwrap();
    reject();
    fs::remove_file(&path).unwrap();
    fs::rename(&saved, &path).unwrap();
    let gitfile = fs::read(path.join(".git")).unwrap();
    fs::copy(second.join(".git"), path.join(".git")).unwrap();
    reject();
    fs::write(path.join(".git"), gitfile).unwrap();
    let admin = PathBuf::from(r.git(&[
        "-C",
        path.to_str().unwrap(),
        "rev-parse",
        "--absolute-git-dir",
    ]));
    let back = fs::read(admin.join("gitdir")).unwrap();
    fs::write(
        admin.join("gitdir"),
        second.join(".git").as_os_str().as_encoded_bytes(),
    )
    .unwrap();
    reject();
    fs::write(admin.join("gitdir"), back).unwrap();
    assert_eq!(r.ok(&["exec", "one", "--", "pwd"]), path.to_str().unwrap());
}

#[test]
fn remove_retires_only_the_named_checkout_and_never_its_history() {
    let r = Repo::new();
    let path = r.ok(&["create", "fix"]);
    let branch = r.git(&["-C", &path, "branch", "--show-current"]);
    r.ok(&[
        "exec",
        "fix",
        "--",
        "git",
        "commit",
        "--allow-empty",
        "-qm",
        "local work",
    ]);
    let tip = r.git(&["-C", &path, "rev-parse", "HEAD"]);
    let sibling = r.ok(&["create", "keep"]);
    assert!(r.ok(&["remove", "fix", "--dry-run"]).contains(&branch));
    assert_eq!(r.ok(&["path", "fix"]), path);
    assert!(r.ok(&["remove", "fix"]).contains(&branch));
    assert!(!Path::new(&path).exists());
    assert_eq!(r.git(&["rev-parse", &branch]), tip);
    assert!(!r.git(&["worktree", "list"]).contains(&path));
    assert_eq!(r.ok(&["path", "keep"]), sibling);
    assert_eq!(r.git(&["branch", "--show-current"]), "main");
    r.fails(&["remove", "fix"], 3, "not found");
    assert_ne!(r.ok(&["create", "fix"]), path);
    assert_eq!(r.git(&["rev-parse", &branch]), tip);
}

#[test]
fn removal_preflight_protects_edits_even_when_git_normally_hides_them() {
    let r = Repo::new();
    fs::write(r.root.join(".gitignore"), ".env\nbuild/\n").unwrap();
    r.git(&["add", ".gitignore"]);
    r.git(&["commit", "-qm", "ignore"]);
    r.git(&["config", "status.showUntrackedFiles", "no"]);
    let path = PathBuf::from(r.ok(&["create", "dirty"]));
    let protected = |name: &str| {
        r.fails(&["remove", "dirty", "--dry-run"], 4, "files");
        r.fails(&["remove", "dirty"], 4, "files");
        assert_eq!(fs::read_to_string(path.join(name)).unwrap(), "keep");
    };
    for name in ["new", ".env", "build/output"] {
        let file = path.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "keep").unwrap();
        protected(name);
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(path.join("build")).unwrap();
    fs::write(path.join("file"), "keep").unwrap();
    protected("file");
    r.ok(&["exec", "dirty", "--", "git", "add", "file"]);
    protected("file");
    r.fails(&["remove", "dirty", "--force"], 2, "--force");
}

#[test]
fn removal_rejects_current_unmanaged_locked_and_detached_checkouts() {
    let r = Repo::new();
    let manual = r.home.path().join("manual");
    r.git(&["worktree", "add", "-qb", "manual", manual.to_str().unwrap()]);
    r.fails(&["remove", "main"], 3, "not found");
    r.fails(&["remove", "manual"], 3, "not found");
    r.fails(&["remove", manual.to_str().unwrap()], 3, "not found");
    let path = r.ok(&["create", "busy"]);
    for name in ["busy", "."] {
        let out = r
            .phantom()
            .current_dir(&path)
            .args(["remove", name])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(4), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("current"));
    }
    r.git(&["worktree", "lock", &path]);
    r.fails(&["remove", "busy", "--dry-run"], 4, "locked");
    r.fails(&["remove", "busy"], 4, "locked");
    r.git(&["worktree", "unlock", &path]);
    r.git(&["-C", &path, "switch", "--detach"]);
    r.git(&["-C", &path, "commit", "--allow-empty", "-qm", "only here"]);
    r.fails(&["remove", "busy"], 4, "branch");
    r.git(&["-C", &path, "switch", "-c", "other"]);
    r.fails(&["remove", "busy"], 4, "branch");
    assert!(manual.join("file").is_file());
    assert!(r.root.join("file").is_file());
    assert!(Path::new(&path).join("file").is_file());
}

#[test]
fn concurrent_exec_allows_other_commands_but_pins_the_workspace() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let r = Repo::new();
    let path = r.ok(&["create", "api"]);
    let mut running = r
        .phantom()
        .args([
            "exec",
            "api",
            "--",
            "sh",
            "-c",
            "echo ready; cat >/dev/null",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut ready = String::new();
    BufReader::new(running.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready, "ready\n");
    assert_eq!(r.ok(&["exec", "api", "--", "pwd"]), path);
    let result = r.phantom().args(["remove", "api"]).output().unwrap();
    drop(running.stdin.take());
    assert!(running.wait().unwrap().success());
    assert_eq!(result.status.code(), Some(4), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("in use"));
    assert_eq!(r.ok(&["path", "api"]), path);
    r.ok(&["remove", "api"]);
}

#[test]
fn notes_explain_why_without_changing_files_or_surviving_recreation() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new();
    let path = r.ok(&[
        "create",
        "cache",
        "--note",
        "期限切れを調査\nStart with the clock.",
    ]);
    r.ok(&["create", "ui"]);
    let list = r.ok(&["list"]);
    assert_eq!(list.lines().count(), 2);
    assert!(list.lines().next().unwrap().contains("期限切れを調査"));
    assert!(!list.contains("Start with"));
    assert!(r
        .ok(&["show", "cache"])
        .contains("期限切れを調査\nStart with the clock."));
    let inside = checked(
        r.phantom()
            .current_dir(&path)
            .args(["note", "."])
            .output()
            .unwrap(),
    );
    assert_eq!(inside, "期限切れを調査\nStart with the clock.\n");
    r.ok(&["note", "cache", "--append", "Checked TTL"]);
    assert_eq!(
        r.ok(&["note", "cache"]),
        "期限切れを調査\nStart with the clock.\nChecked TTL"
    );
    r.ok(&["note", "cache", "New plan"]);
    assert_eq!(r.ok(&["note", "cache"]), "New plan");
    assert_eq!(r.ok(&["note", "ui"]), "");
    assert_eq!(
        r.git(&["-C", &path, "status", "--porcelain", "--ignored"]),
        ""
    );
    assert_eq!(r.git(&["status", "--porcelain", "--ignored"]), "");
    let admin = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    assert_eq!(
        fs::metadata(admin.join("phantom.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o077,
        0
    );
    r.ok(&["note", "cache", "--clear"]);
    assert_eq!(r.ok(&["note", "cache"]), "");
    r.ok(&["note", "cache", "old"]);
    r.ok(&["remove", "cache"]);
    assert!(!admin.exists());
    r.ok(&["create", "cache"]);
    assert_eq!(r.ok(&["note", "cache"]), "");
}

#[test]
fn piped_notes_are_bounded_and_a_failed_write_keeps_the_previous_text() {
    use std::io::Write;
    use std::process::Stdio;
    let r = Repo::new();
    let pipe = |args: &[&str], body: &[u8]| {
        let mut child = r
            .phantom()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(body).unwrap();
        child.wait_with_output().unwrap()
    };
    checked(pipe(&["create", "db", "--note", "-"], b"schema\n"));
    assert_eq!(
        checked(pipe(
            &["note", "db", "--append", "-"],
            b"- run migrations\n"
        )),
        "schema\n- run migrations\n"
    );
    for bad in [&b""[..], b"\x1b[2J", &vec![b'a'; 65537]] {
        let out = pipe(&["note", "db", "-"], bad);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(r.ok(&["note", "db"]), "schema\n- run migrations");
    }
    let too_long = pipe(&["note", "db", "--append", "-"], &vec![b'a'; 65536]);
    assert_eq!(too_long.status.code(), Some(2));
    assert_eq!(r.ok(&["note", "db"]), "schema\n- run migrations");
    r.fails(&["note", "db", "--append"], 2, "TEXT");
    r.fails(&["note", "db", "oops", "--clear"], 2, "--clear");
    r.fails(&["create", "new", "--note", "\x1b[2J"], 2, "note");
    r.fails(&["path", "new"], 3, "not found");
}

#[test]
fn json_is_one_document_and_never_wraps_child_output() {
    use serde_json::{json, Value};
    let r = Repo::new();
    let json = |args: &[&str]| serde_json::from_str::<Value>(&r.ok(args)).unwrap();
    let record = json(&["create", "db", "--note", "line\n\"2\"", "--json"]);
    assert_eq!(record["name"], "db");
    assert_eq!(record["base"], "main");
    assert_eq!(record["note"], "line\n\"2\"");
    assert_eq!(json(&["--json", "list"]), json!([record]));
    assert_eq!(json(&["show", "--json", "db"]), record);
    assert_eq!(
        json(&["path", "db", "--json"]),
        json!({"path": record["path"]})
    );
    assert_eq!(
        json(&["note", "db", "new", "--json"]),
        json!({"name":"db", "note":"new"})
    );
    assert_eq!(
        json(&["config", "get", "base", "--json"]),
        json!({"base":"main"})
    );
    assert_eq!(
        r.ok(&["--json", "exec", "db", "--", "printf", "%s", "--json"]),
        "--json"
    );
    let out = r
        .phantom()
        .args(["show", "unknown", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    let err: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(err["code"], 3);
    assert!(err["error"].as_str().unwrap().contains("not found"));
    assert_eq!(
        json(&["remove", "db", "--dry-run", "--json"])["removed"],
        false
    );
    assert_eq!(
        json(&["remove", "db", "--json"]),
        json!({"name":"db", "branch":record["branch"],"removed":true})
    );
    assert_eq!(json(&["list", "--json"]), json!([]));
}

#[test]
fn oversized_input_cannot_be_truncated_into_an_apparently_successful_write() {
    use std::io::Write;
    use std::process::Stdio;
    let r = Repo::new();
    r.ok(&["create", "log", "--note", "before"]);
    let mut child = r
        .phantom()
        .args(["note", "log", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut data = "a\r\n".repeat(21845);
    data.push_str("suffix");
    let _ = child.stdin.take().unwrap().write_all(data.as_bytes());
    assert_eq!(child.wait().unwrap().code(), Some(2));
    assert_eq!(r.ok(&["note", "log"]), "before");
}

#[test]
fn skill_is_an_embedded_reference_installable_without_a_repository() {
    let r = Repo::new();
    let skill = |args: &[&str]| {
        checked(
            r.phantom()
                .current_dir(r.home.path())
                .arg("skill")
                .args(args)
                .output()
                .unwrap(),
        )
    };
    let text = skill(&["show"]);
    assert!(text.starts_with("---\nname: phantom\ndescription: "));
    for cmd in [
        "create",
        "list",
        "show",
        "note",
        "exec",
        "path",
        "remove",
        "config",
        "skill install",
    ] {
        assert!(text.contains(&format!("phantom {cmd}")), "{cmd} missing");
    }
    let file = r.home.path().join(".agents/skills/phantom/SKILL.md");
    assert!(!file.exists());
    let output = skill(&["install"]);
    assert_eq!(
        Path::new(output.trim()).canonicalize().unwrap(),
        file.canonicalize().unwrap()
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    skill(&["install"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    let json: serde_json::Value =
        serde_json::from_str(&skill(&["install", "--dir", "custom skills", "--json"])).unwrap();
    let custom = r.home.path().join("custom skills/phantom/SKILL.md");
    assert_eq!(
        Path::new(json["path"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        custom.canonicalize().unwrap()
    );
    assert_eq!(fs::read_to_string(custom).unwrap(), text);
}

#[test]
fn installing_the_manual_never_follows_a_link_or_clobbers_custom_edits() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let file = r.home.path().join(".agents/skills/phantom/SKILL.md");
    let dir = file.parent().unwrap();
    fs::create_dir_all(dir).unwrap();
    fs::write(&file, "custom").unwrap();
    r.fails(&["skill", "install"], 4, "--force");
    assert_eq!(fs::read_to_string(&file).unwrap(), "custom");
    r.ok(&["skill", "install", "--force"]);
    assert_eq!(
        fs::read_to_string(&file).unwrap().trim_end(),
        r.ok(&["skill", "show"])
    );
    let unrelated = r.home.path().join("outside");
    fs::create_dir(&unrelated).unwrap();
    let target = unrelated.join("other");
    fs::write(&target, "important").unwrap();
    fs::remove_file(&file).unwrap();
    symlink(&target, &file).unwrap();
    r.fails(&["skill", "install", "--force"], 4, "regular file");
    assert_eq!(fs::read_to_string(&target).unwrap(), "important");
    fs::remove_file(&file).unwrap();
    fs::remove_dir(dir).unwrap();
    symlink(&unrelated, dir).unwrap();
    r.fails(&["skill", "install", "--force"], 4, "directory");
    assert!(!unrelated.join("SKILL.md").exists());
}

#[test]
fn version_identifies_the_phantom_source_build() {
    let out = checked(
        Command::new(env!("CARGO_BIN_EXE_phantom"))
            .arg("--version")
            .output()
            .unwrap(),
    );
    assert!(out.starts_with(concat!("phantom v", env!("CARGO_PKG_VERSION"), "+dev")));
    let rev = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output()
        .unwrap();
    if rev.status.success() {
        assert!(
            out.contains(String::from_utf8_lossy(&rev.stdout).trim_end()),
            "{out}"
        );
    }
}

#[test]
fn a_non_origin_clone_uses_the_remote_default_even_if_a_local_main_exists() {
    let r = Repo::new();
    r.git(&["switch", "-qc", "trunk"]);
    r.commit("real default");
    let clone = r.home.path().join("clone");
    r.git(&[
        "clone",
        "-q",
        "--origin",
        "upstream",
        "--branch",
        "main",
        ".",
        clone.to_str().unwrap(),
    ]);
    let out = checked(
        r.phantom()
            .current_dir(&clone)
            .args(["create", "read"])
            .output()
            .unwrap(),
    );
    assert_eq!(
        fs::read_to_string(Path::new(out.trim_end()).join("file")).unwrap(),
        "real default"
    );
}

#[test]
fn workspace_and_skill_roots_refuse_unexpected_redirections_before_writing() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let data = r.home.path().join("local data");
    fs::create_dir_all(data.join("phantom")).unwrap();
    let outside = r.home.path().join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, data.join("phantom/workspaces")).unwrap();
    r.fails(&["create", "wrong"], 4, "directory");
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 1);
    symlink(&outside, r.home.path().join(".agents")).unwrap();
    r.fails(&["skill", "install"], 4, "directory");
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
    let out = r
        .phantom()
        .env("XDG_DATA_HOME", &r.root)
        .args(["create", "nested"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert!(r.git(&["status", "--porcelain"]).is_empty());
}

#[test]
fn records_are_not_redirected_or_trusted_as_workspace_identity() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let path = r.ok(&["create", "safe", "--note", "text"]);
    let dir = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    let record = dir.join("phantom.json");
    let other = dir.join("copy");
    fs::rename(&record, &other).unwrap();
    symlink(&other, &record).unwrap();
    r.fails(&["remove", "safe"], 4, "record");
    r.fails(&["list"], 4, "record");
    fs::remove_file(&record).unwrap();
    for (field, value) in [
        ("name", "alias"),
        ("branch", "main"),
        ("note", "\x1b[2J"),
        ("base", "branch\nforged"),
    ] {
        let mut data: serde_json::Value =
            serde_json::from_slice(&fs::read(&other).unwrap()).unwrap();
        data[field] = serde_json::json!(value);
        fs::write(&record, serde_json::to_vec(&data).unwrap()).unwrap();
        r.fails(&["list"], 4, "record");
    }
    fs::rename(&other, &record).unwrap();
    assert_eq!(r.ok(&["note", "safe"]), "text");
}

#[test]
fn removal_cannot_lose_changes_concealed_by_index_flags_or_git_operations() {
    let r = Repo::new();
    let path = r.ok(&["create", "critical"]);
    let file = Path::new(&path).join("file");
    for flag in ["assume-unchanged", "skip-worktree"] {
        r.git(&["-C", &path, "update-index", &format!("--{flag}"), "file"]);
        fs::write(&file, "do not lose").unwrap();
        assert_eq!(r.git(&["-C", &path, "status", "--porcelain"]), "");
        r.fails(&["remove", "critical"], 4, "index");
        assert_eq!(fs::read_to_string(&file).unwrap(), "do not lose");
        fs::write(&file, "main").unwrap();
        r.git(&["-C", &path, "update-index", &format!("--no-{flag}"), "file"]);
    }
    let admin = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    for marker in [
        "index.lock",
        "MERGE_HEAD",
        "REVERT_HEAD",
        "CHERRY_PICK_HEAD",
        "BISECT_START",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "modules",
    ] {
        fs::write(admin.join(marker), "busy").unwrap();
        r.fails(&["remove", "critical", "--dry-run"], 4, "Git state");
        fs::remove_file(admin.join(marker)).unwrap();
    }
    r.ok(&["remove", "critical"]);
}

#[test]
fn parallel_agents_do_not_lose_checkpoints_or_race_to_claim_a_name() {
    use std::process::Stdio;
    let r = Repo::new();
    let spawn = |args: &[&str]| {
        r.phantom()
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let creators: Vec<_> = (0..4).map(|_| spawn(&["create", "fix"])).collect();
    let mut codes: Vec<_> = creators
        .into_iter()
        .map(|child| child.wait_with_output().unwrap().status.code().unwrap())
        .collect();
    codes.sort_unstable();
    assert_eq!(codes, [0, 4, 4, 4]);
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 2);
    let writers: Vec<_> = (0..8)
        .map(|i| spawn(&["note", "fix", "--append", &format!("checkpoint-{i}")]))
        .collect();
    for child in writers {
        checked(child.wait_with_output().unwrap());
    }
    let text = r.ok(&["note", "fix"]);
    let mut notes: Vec<_> = text.lines().collect();
    notes.sort_unstable();
    assert_eq!(
        notes,
        (0..8)
            .map(|i| format!("checkpoint-{i}"))
            .collect::<Vec<_>>()
    );
    let long = "先".repeat(150);
    r.ok(&["note", "fix", &long]);
    let summary = r.ok(&["list"]);
    assert!(
        summary.ends_with('…') && summary.chars().count() < 130,
        "{summary}"
    );
    assert_eq!(r.ok(&["note", "fix"]), long);
}

#[test]
fn rejected_data_roots_leave_the_checkout_untouched_and_never_print_controls() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let link = r.home.path().join("alias");
    symlink(&r.root, &link).unwrap();
    for parent in [&r.root, &link] {
        let out = r
            .phantom()
            .env("XDG_DATA_HOME", parent.join("unexpected/data"))
            .args(["create", "nested"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(4), "{out:?}");
        assert!(!r.root.join("unexpected").exists());
    }
    for component in ["extra\nrow", "color\x1b[2J"] {
        let data = r.home.path().join(component);
        let out = r
            .phantom()
            .env("XDG_DATA_HOME", &data)
            .args(["create", "unsafe"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty() && !out.stderr.contains(&0x1b));
        assert!(!data.exists());
    }
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 1);
}

#[test]
fn skill_rejects_unsafe_output_paths_before_installing_and_allows_relative_paths() {
    let r = Repo::new();
    let unsafe_dir = "extra\nline";
    r.fails(&["skill", "install", "--dir", unsafe_dir], 2, "control");
    assert!(!r.root.join(unsafe_dir).exists());
    let safe_path = r.ok(&["skill", "install", "--dir", "custom directory/skills"]);
    assert_eq!(
        Path::new(&safe_path),
        r.root.join("custom directory/skills/phantom/SKILL.md")
    );
}

#[test]
fn the_checkout_and_its_notes_are_created_private_even_under_a_shared_data_root() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new();
    let root = r.home.path().join("local data/phantom/workspaces");
    fs::create_dir_all(&root).unwrap();
    let ws = r.ok(&["create", "mine", "--note", "one"]);
    let admin = PathBuf::from(r.git(&["-C", &ws, "rev-parse", "--absolute-git-dir"]));
    let private = |path: &Path| {
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
    };
    private(Path::new(&ws));
    private(&admin.join("phantom.json"));
    r.ok(&["note", "mine", "--append", "two"]);
    private(&admin.join("phantom.json"));
}

#[test]
fn invalid_repository_paths_are_rejected_before_registering_a_checkout() {
    let r = Repo::new();
    let renamed = r.home.path().join("checkout\nextra");
    fs::rename(&r.root, &renamed).unwrap();
    let out = r
        .phantom()
        .current_dir(&renamed)
        .args(["create", "check"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(!renamed.join(".git/worktrees").exists());
}

fn assert_removal_refused(r: &Repo) {
    let dry_run = r
        .phantom()
        .args(["remove", "guarded", "--dry-run"])
        .output()
        .unwrap();
    let remove = r.phantom().args(["remove", "guarded"]).output().unwrap();
    assert_eq!(
        [dry_run.status.code(), remove.status.code()],
        [Some(4), Some(4)],
        "{dry_run:?} {remove:?}"
    );
    assert!(dry_run.stdout.is_empty() && remove.stdout.is_empty());
}

#[test]
fn removal_guards_case_distinct_untracked_file_with_ignore_case_enabled() {
    use std::io::{ErrorKind, Write};
    let r = Repo::new();
    r.git(&["config", "core.ignoreCase", "true"]);
    let path = r.ok(&["create", "guarded"]);
    let hidden = Path::new(&path).join("FILE");
    match fs::File::create_new(&hidden) {
        Ok(mut file) => file.write_all(b"keep").unwrap(),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            // Case-insensitive checkout: FILE aliases the tracked file.
            assert_eq!(fs::read(&hidden).unwrap(), b"main");
            return;
        }
        Err(e) => panic!("{e}"),
    }
    assert_eq!(r.git(&["-C", &path, "status", "--porcelain", "-uall"]), "");
    assert_removal_refused(&r);
    assert_eq!(fs::read(&hidden).unwrap(), b"keep");
    assert_eq!(fs::read(Path::new(&path).join("file")).unwrap(), b"main");
}

fn commit_gitlink(r: &Repo, link: &str) {
    let commit = r.git(&["rev-parse", "HEAD"]);
    r.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        "160000",
        &commit,
        link,
    ]);
    r.git(&["commit", "-qm", "record uninitialized submodule"]);
}

#[test]
fn removal_guards_plain_files_under_uninitialized_gitlinks() {
    let r = Repo::new();
    let link = "vendor/dep\twith a\nnewline";
    r.git(&["config", "-f", ".gitmodules", "submodule.dep.path", link]);
    r.git(&["config", "-f", ".gitmodules", "submodule.dep.url", "../dep"]);
    r.git(&["add", ".gitmodules"]);
    commit_gitlink(&r, link);
    let path = r.ok(&["create", "guarded"]);
    let admin = r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]);
    assert!(!Path::new(&admin).join("modules").try_exists().unwrap());
    let hidden = Path::new(&path).join(link).join("notes");
    fs::write(&hidden, "keep").unwrap();
    assert_eq!(
        r.git(&[
            "-C",
            &path,
            "status",
            "--porcelain",
            "--ignore-submodules=none"
        ]),
        ""
    );
    assert_removal_refused(&r);
    assert_eq!(fs::read(&hidden).unwrap(), b"keep");
    fs::remove_file(hidden).unwrap();
    r.ok(&["remove", "guarded", "--dry-run"]);
    r.ok(&["remove", "guarded"]);
    assert!(!Path::new(&path).exists());
}

#[test]
fn removal_guards_against_symlinks_at_or_above_a_gitlink() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    commit_gitlink(&r, "vendor/dep");
    let path = PathBuf::from(r.ok(&["create", "guarded"]));
    let outside = r.home.path().join("outside");
    for relative in ["vendor/dep", "vendor"] {
        let dir = path.join(relative);
        fs::rename(&dir, &outside).unwrap();
        symlink(&outside, &dir).unwrap();
        // Some Git versions reject the symlink during status itself.
        for args in [
            &["remove", "guarded", "--dry-run"][..],
            &["remove", "guarded"],
        ] {
            let out = r.phantom().args(args).output().unwrap();
            assert!(matches!(out.status.code(), Some(1 | 4)), "{out:?}");
            assert_eq!(fs::read_link(&dir).unwrap(), outside);
        }
        fs::remove_file(&dir).unwrap();
        fs::rename(&outside, dir).unwrap();
    }
}

#[test]
fn removal_guards_files_in_nested_dot_git_directories() {
    let r = Repo::new();
    let path = PathBuf::from(r.ok(&["create", "guarded"]));
    let dir = path.join("directory/.git");
    fs::create_dir_all(&dir).unwrap();
    let hidden = dir.join("data");
    fs::write(&hidden, "keep").unwrap();
    assert_removal_refused(&r);
    assert_eq!(fs::read(hidden).unwrap(), b"keep");
}

#[test]
fn removal_guards_plain_nested_dot_git_files() {
    let r = Repo::new();
    let path = PathBuf::from(r.ok(&["create", "guarded"]));
    fs::create_dir(path.join("untracked")).unwrap();
    let hidden = path.join("untracked/.git");
    fs::write(&hidden, "keep").unwrap();
    assert_removal_refused(&r);
    assert_eq!(fs::read(hidden).unwrap(), b"keep");
}

#[test]
fn removal_guards_untracked_fifos() {
    use std::os::unix::fs::FileTypeExt;
    let r = Repo::new();
    let path = PathBuf::from(r.ok(&["create", "guarded"]));
    let fifo = path.join("extra");
    checked(r.cmd("mkfifo").arg(&fifo).output().unwrap());
    assert_removal_refused(&r);
    assert!(fs::symlink_metadata(fifo).unwrap().file_type().is_fifo());
}

#[test]
fn removal_accepts_tracked_unusual_names_and_does_not_follow_tracked_links() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let outside = r.home.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("data"), "keep").unwrap();
    symlink(&outside, r.root.join("link")).unwrap();
    fs::write(r.root.join("tab\tand\nnewline"), "tracked").unwrap();
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let raw = std::ffi::OsStr::from_bytes(b"raw\xff");
        fs::write(r.root.join(raw), "tracked").unwrap();
    }
    r.git(&["add", "-A"]);
    r.git(&["commit", "-qm", "tracked files and link"]);
    let path = r.ok(&["create", "guarded"]);
    r.ok(&["remove", "guarded", "--dry-run"]);
    r.ok(&["remove", "guarded"]);
    assert!(!Path::new(&path).exists());
    assert_eq!(fs::read(outside.join("data")).unwrap(), b"keep");
}

#[test]
fn base_with_c1_control_cannot_replace_an_override() {
    let r = Repo::new();
    let bad = "topic\u{85}next";
    r.git(&["branch", bad]);
    r.ok(&["config", "set", "base", "main"]);
    r.fails(&["config", "set", "base", bad], 2, "base");
    assert_eq!(
        r.git(&["config", "--local", "phantom.base"]),
        "refs/heads/main"
    );
}

#[test]
fn base_with_c1_control_cannot_poison_workspace_records() {
    let r = Repo::new();
    let bad = "topic\u{85}next";
    r.git(&["branch", bad]);
    let path = r.ok(&["create", "safe"]);
    r.fails(&["create", "unsafe", "--base", bad], 2, "base");
    r.git(&["config", "phantom.base", bad]);
    r.fails(&["create", "configured"], 2, "base");
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 2);
    assert_eq!(r.ok(&["path", "safe"]), path);
}

#[test]
fn base_with_c1_control_is_rejected_during_automatic_detection() {
    let r = Repo::new();
    let bad = "refs/remotes/origin/topic\u{85}next";
    r.git(&["update-ref", bad, "HEAD"]);
    r.git(&["symbolic-ref", "refs/remotes/origin/HEAD", bad]);
    r.fails(&["create", "unsafe"], 2, "base");
    r.fails(&["config", "get", "base"], 2, "base");
    assert!(!r.home.path().join("local data").exists());
    assert_eq!(r.git(&["worktree", "list"]).lines().count(), 1);
    assert!(r.ok(&["list"]).is_empty());
}

#[test]
fn unset_base_preserves_the_override_without_an_automatic_default() {
    let r = Repo::new();
    r.git(&["branch", "-m", "trunk"]);
    r.git(&["switch", "--detach"]);
    r.ok(&["config", "set", "base", "trunk"]);
    let before = r.git(&["config", "--local", "--list"]);
    r.fails(&["config", "unset", "base"], 2, "base");
    assert_eq!(r.git(&["config", "--local", "--list"]), before);
    assert_eq!(r.ok(&["config", "get", "base"]), "trunk");
}

#[test]
fn unset_base_checks_the_automatic_ref_before_removing_the_override() {
    let r = Repo::new();
    r.ok(&["config", "set", "base", "main"]);
    r.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/missing",
    ]);
    r.fails(&["config", "unset", "base"], 2, "base");
    assert_eq!(r.ok(&["config", "get", "base"]), "main");
}

#[test]
fn base_label_in_config_keeps_a_shadowed_remote_ref() {
    let r = Repo::new();
    let remote = "refs/remotes/origin/develop";
    r.git(&["update-ref", remote, "HEAD"]);
    r.git(&["symbolic-ref", "refs/remotes/origin/HEAD", remote]);
    assert_eq!(r.ok(&["config", "get", "base"]), "origin/develop");
    r.commit("local");
    r.git(&["branch", "origin/develop"]);
    assert_eq!(r.ok(&["config", "set", "base", remote]), remote);
    assert_eq!(r.ok(&["config", "get", "base"]), remote);
    assert_eq!(
        r.ok(&["config", "set", "base", "origin/develop"]),
        "origin/develop"
    );
    assert_eq!(
        r.git(&["config", "phantom.base"]),
        "refs/heads/origin/develop"
    );
    assert_eq!(r.ok(&["config", "unset", "base"]), remote);
}

#[test]
fn base_label_in_workspace_replays_the_same_branch() {
    let r = Repo::new();
    let remote = "refs/remotes/origin/develop";
    r.git(&["update-ref", remote, "HEAD"]);
    r.commit("local");
    r.git(&["branch", "origin/develop"]);
    r.ok(&["create", "first", "--base", remote]);
    let ws: serde_json::Value = serde_json::from_str(&r.ok(&["show", "first", "--json"])).unwrap();
    let label = ws["base"].as_str().unwrap();
    let path = r.ok(&["create", "replay", "--base", label]);
    assert_eq!(
        r.git(&["-C", &path, "rev-parse", "HEAD"]),
        r.git(&["rev-parse", remote])
    );
    assert_eq!(label, remote);
}

#[test]
fn base_label_keeps_full_refs_when_short_names_are_reserved() {
    let r = Repo::new();
    for reference in [
        "refs/heads/refs/heads/main",
        "refs/heads/-topic",
        "refs/heads/HEAD",
    ] {
        r.git(&["update-ref", reference, "HEAD"]);
        assert_eq!(r.ok(&["config", "set", "base", reference]), reference);
    }
}

#[test]
fn delayed_note_input_pins_only_the_original_workspace() {
    use std::io::Write;
    use std::process::{Child, Stdio};
    use std::time::{Duration, Instant};

    fn wait_until(child: &mut Child, ready: impl Fn(&mut Child) -> bool, what: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !ready(child) {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("timed out waiting for {what}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    let r = Repo::new();
    let spawn = |args: &[&str]| {
        r.phantom()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let finish = |mut child: Child| {
        drop(child.stdin.take());
        wait_until(&mut child, |c| c.try_wait().unwrap().is_some(), "exit");
        child.wait_with_output().unwrap()
    };
    r.ok(&["create", "other"]);
    for (args, expected) in [
        (&["note", "api", "-"][..], "late"),
        (&["note", "api", "--append", "-"], "initial\nduring\nlate"),
    ] {
        let path = r.ok(&["create", "api", "--note", "initial"]);
        let admin =
            fs::File::open(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"])).unwrap();
        let mut pending = spawn(args);
        pending.stdin.as_mut().unwrap().write_all(b"late").unwrap();
        // Keep EOF pending. Contention, not elapsed time, signals the lease.
        wait_until(
            &mut pending,
            |child| {
                assert!(child.try_wait().unwrap().is_none());
                match admin.try_lock() {
                    Ok(()) => admin.unlock().unwrap(),
                    Err(fs::TryLockError::WouldBlock) => return true,
                    Err(e) => panic!("{e}"),
                }
                false
            },
            "note to lease the workspace before EOF",
        );
        checked(finish(spawn(&["note", "other", "working"])));
        checked(finish(spawn(&["note", "api", "--append", "during"])));
        let removal = finish(spawn(&["remove", "api"]));
        let result = finish(pending);
        assert_eq!(removal.status.code(), Some(4), "{removal:?}");
        assert!(String::from_utf8_lossy(&removal.stderr).contains("in use"));
        assert_eq!(checked(result), format!("{expected}\n"));
        assert_eq!(r.ok(&["note", "api"]), expected);
        r.ok(&["remove", "api"]);
    }
    r.ok(&["create", "api"]);
    assert_eq!(r.ok(&["note", "api"]), "");
}

#[test]
fn unrelated_worktree_lock_text_does_not_prevent_creation() {
    use std::os::unix::ffi::OsStrExt;
    let r = Repo::new();
    let other = r.home.path().join("manual");
    let path = other.to_str().unwrap();
    r.git(&["worktree", "add", "--detach", path]);
    checked(
        r.cmd("git")
            .args(["worktree", "lock", "--reason"])
            .arg(std::ffi::OsStr::from_bytes(b"manual-\xff"))
            .arg(&other)
            .output()
            .unwrap(),
    );
    r.ok(&["create", "safe"]);
    r.ok(&["remove", "safe"]);
    assert!(other.join("file").exists());
    let out = r
        .phantom()
        .env("XDG_DATA_HOME", other.join("data"))
        .args(["create", "nested"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert!(!other.join("data").exists());
}

fn check_stat_cached_edit(r: &Repo, path: &str, name: &str, original: &[u8], edited: &[u8]) {
    use std::time::{Duration, UNIX_EPOCH};
    let file = Path::new(path).join(name);
    let admin = PathBuf::from(r.git(&["-C", path, "rev-parse", "--absolute-git-dir"]));
    let index = admin.join("index");
    assert_eq!(fs::read(&file).unwrap(), original);
    assert_eq!(original.len(), edited.len());

    // Cache a timestamp well before the index write so Git's racy-clean
    // protection doesn't depend on the timing of the test.
    let old = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let set_time = || fs::File::open(&file).unwrap().set_modified(old).unwrap();
    set_time();
    r.git(&["-C", path, "update-index", "--refresh"]);
    let before = fs::read(&index).unwrap();
    r.ok(&["remove", "guarded", "--dry-run"]);
    assert_eq!(fs::read(&index).unwrap(), before);
    assert_eq!(fs::read(&file).unwrap(), original);

    fs::write(&file, edited).unwrap();
    set_time();
    assert_eq!(
        r.git(&["-C", path, "--no-optional-locks", "status", "--porcelain"]),
        ""
    );
    assert_removal_refused(r);
    assert_eq!(fs::read(&file).unwrap(), edited);
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), old);
    assert_eq!(fs::read(&index).unwrap(), before);
    assert_eq!(r.ok(&["path", "guarded"]), path);

    fs::write(&file, original).unwrap();
    r.ok(&["remove", "guarded"]);
    assert!(!Path::new(path).exists());
}

#[test]
fn removal_detects_same_size_edits_with_cached_mtime_and_clean_git_status() {
    let r = Repo::new();
    r.git(&["config", "core.trustctime", "false"]);
    r.git(&["config", "core.checkStat", "minimal"]);
    fs::write(r.root.join(".gitattributes"), "file text eol=crlf\n").unwrap();
    r.git(&["add", ".gitattributes"]);
    r.commit("main\n");
    let path = r.ok(&["create", "guarded"]);
    check_stat_cached_edit(&r, &path, "file", b"main\r\n", b"keep\r\n");
}

#[test]
fn removal_accepts_clean_symlink_fallback_files_but_protects_edited_targets() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    symlink("file", r.root.join("link")).unwrap();
    r.git(&["add", "link"]);
    r.git(&["commit", "-qm", "tracked symlink"]);
    r.git(&["config", "core.symlinks", "false"]);
    r.git(&["config", "core.trustctime", "false"]);
    let path = r.ok(&["create", "guarded"]);
    assert!(r
        .git(&["-C", &path, "ls-files", "--stage", "link"])
        .starts_with("120000 "));
    assert!(fs::symlink_metadata(Path::new(&path).join("link"))
        .unwrap()
        .is_file());
    check_stat_cached_edit(&r, &path, "link", b"file", b"keep");
}

#[test]
fn notes_merge_conflict_preserves_manual_resolution_until_abort() {
    let r = Repo::new();
    let path = r.ok(&["create", "guarded"]);
    let admin = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    let head = r.git(&["-C", &path, "rev-parse", "HEAD"]);
    r.git(&["notes", "--ref=ours", "add", "-m", "base", &head]);
    r.git(&["update-ref", "refs/notes/theirs", "refs/notes/ours"]);
    for side in ["ours", "theirs"] {
        r.git(&[
            "notes",
            &format!("--ref={side}"),
            "add",
            "-f",
            "-m",
            side,
            &head,
        ]);
    }
    let merge = r
        .cmd("git")
        .current_dir(&path)
        .args(["notes", "--ref=ours", "merge", "-s", "manual", "theirs"])
        .output()
        .unwrap();
    assert_eq!(merge.status.code(), Some(1), "{merge:?}");
    let resolution = admin.join("NOTES_MERGE_WORKTREE").join(head);
    let conflict = fs::read_to_string(&resolution).unwrap();
    assert!(conflict.contains("ours") && conflict.contains("theirs"));
    fs::write(&resolution, "hand-edited resolution\n").unwrap();
    assert_eq!(r.git(&["-C", &path, "status", "--porcelain"]), "");
    let registered = r.git(&["worktree", "list", "--porcelain"]);
    assert_removal_refused(&r);
    assert_eq!(fs::read(&resolution).unwrap(), b"hand-edited resolution\n");
    assert_eq!(r.git(&["worktree", "list", "--porcelain"]), registered);
    r.git(&["-C", &path, "notes", "--ref=ours", "merge", "--abort"]);
    r.ok(&["remove", "guarded", "--dry-run"]);
    r.ok(&["remove", "guarded"]);
    assert!(!Path::new(&path).exists());
}

#[test]
fn notes_merge_markers_individually_block_removal_even_as_dangling_links() {
    use std::os::unix::fs::symlink;
    let r = Repo::new();
    let path = r.ok(&["create", "guarded"]);
    let admin = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    for marker in [
        "NOTES_MERGE_WORKTREE",
        "NOTES_MERGE_PARTIAL",
        "NOTES_MERGE_REF",
    ] {
        let entry = admin.join(marker);
        symlink("missing", &entry).unwrap();
        assert_removal_refused(&r);
        assert_eq!(fs::read_link(&entry).unwrap(), Path::new("missing"));
        fs::remove_file(&entry).unwrap();
        let file = if marker == "NOTES_MERGE_WORKTREE" {
            fs::create_dir(&entry).unwrap();
            entry.join("resolution")
        } else {
            entry.clone()
        };
        fs::write(&file, "keep").unwrap();
        assert_removal_refused(&r);
        assert_eq!(fs::read(&file).unwrap(), b"keep");
        fs::remove_file(file).unwrap();
    }
    r.ok(&["remove", "guarded"]);
}

#[test]
fn invalid_record_diagnostics_escape_admin_directory_controls() {
    let r = Repo::new();
    let path = r.ok(&["create", "safe"]);
    let admin = PathBuf::from(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"]));
    let malformed = admin.with_file_name("phantom-\x1b[2J\r\nforged\u{9b}");
    fs::rename(&admin, &malformed).unwrap();
    for args in [&["list"][..], &["list", "--json"]] {
        let out = r.phantom().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(4), "{out:?}");
        assert!(out.stdout.is_empty());
        let stderr = String::from_utf8(out.stderr).unwrap();
        let body = stderr.strip_suffix('\n').unwrap();
        assert!(!body.chars().any(char::is_control), "{body:?}");
        assert!(body.contains("Invalid workspace record") && body.contains("phantom.json"));
        if args.contains(&"--json") {
            let err: serde_json::Value = serde_json::from_str(body).unwrap();
            assert!(!err["error"].as_str().unwrap().chars().any(char::is_control));
        }
    }
}

#[test]
fn delayed_note_input_refuses_a_name_reused_after_external_removal() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    fn locked(file: &fs::File) -> bool {
        match file.try_lock() {
            Ok(()) => {
                file.unlock().unwrap();
                false
            }
            Err(fs::TryLockError::WouldBlock) => true,
            Err(e) => panic!("{e}"),
        }
    }

    let r = Repo::new();
    let common = fs::File::open(r.root.join(".git")).unwrap();
    for args in [&["note", "api", "-"][..], &["note", "api", "--append", "-"]] {
        let path = r.ok(&["create", "api", "--note", "original"]);
        let admin =
            fs::File::open(r.git(&["-C", &path, "rev-parse", "--absolute-git-dir"])).unwrap();
        let mut writer = r
            .phantom()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writer.stdin.as_mut().unwrap().write_all(b"late").unwrap();
        // Hold EOF until only the original worktree, not the repository, is leased.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !locked(&admin) || locked(&common) {
            assert!(writer.try_wait().unwrap().is_none());
            if Instant::now() >= deadline {
                let _ = writer.kill();
                let _ = writer.wait();
                panic!("timed out waiting for the note lease");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        r.git(&["worktree", "remove", "--", &path]);
        let replacement = r.ok(&["create", "api", "--note", "new context"]);
        assert_ne!(replacement, path);
        let record = PathBuf::from(r.git(&["-C", &replacement, "rev-parse", "--absolute-git-dir"]))
            .join("phantom.json");
        let before = fs::read(&record).unwrap();
        drop(writer.stdin.take());
        let out = writer.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(4), "{out:?}");
        assert!(out.stdout.is_empty());
        assert_eq!(fs::read(record).unwrap(), before);
        assert_eq!(r.ok(&["path", "api"]), replacement);
        assert_eq!(r.ok(&["note", "api"]), "new context");
        r.ok(&["remove", "api"]);
    }
}
