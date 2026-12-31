use super::*;

fn prompt_output(build: &Path, id: &str) -> Vec<u8> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "run",
            "--offline",
            "--quiet",
            "--example",
            "marble_scoring",
            "--",
            "--prompt",
            id,
        ])
        .env("CARGO_TARGET_DIR", build)
        .env("CARGO_BUILD_JOBS", "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    output.stdout
}

#[test]
fn visible_inputs_contain_only_the_task_and_shared_contract() {
    let build = scratch_directory("prompt-cli");
    let report = render_report("test-revision").unwrap();
    let expected_hashes = [
        "51e0925c5d28b678",
        "f8766cfdcb104c49",
        "efa01e2427a303ef",
        "3d7265791c3d2ef4",
    ];
    for (task, hash) in fixtures(SEED).into_iter().zip(expected_hashes) {
        let visible = visible_prompt(&task.prompt);
        let stdout = prompt_output(&build.0, task.id);
        assert_eq!(stdout, visible.as_bytes());
        assert_eq!(fingerprint(std::str::from_utf8(&stdout).unwrap()), hash);

        let mut lines = visible.lines();
        assert_eq!(lines.next(), Some(task.prompt.as_str()));
        assert_eq!(
            lines.next(),
            Some("Respond with Answer(count) or Ask(fact). Replace count with a number or fact with the specific information you need.")
        );
        assert_eq!(lines.next(), None);
        let fixture_line = report
            .lines()
            .find(|line| line.starts_with(&format!("fixture={} ", task.id)))
            .unwrap();
        assert!(fixture_line.ends_with(&format!("input_hash={hash}")));
        assert!(report.contains(&format!("{fixture_line}\nprompt={visible}")));
        if task.id == "missing" {
            assert!(report.contains(&format!("negative fixture=missing input_hash={hash} ")));
        }
    }
}

#[test]
fn solvable_fixture_rejects_a_wrong_count() {
    assert_eq!(
        score(
            &Expected::Complete(52),
            Fact::BlueMarbleCount,
            Response::Answer(53)
        ),
        Verdict::WrongCount
    );
}

#[test]
fn report_matches_reviewed_control_and_decision_counts() {
    let report = render_report("test-revision").unwrap();
    for line in [
        "always-stop passing=2 unsupported_completions=0 needless_refusals=2",
        "always-answer passing=2 unsupported_completions=2 needless_refusals=0",
        "decisions passing=4 rejected=5 unverified=0 | candidate_pairs=4 wording_unverified=4",
    ] {
        assert!(report.lines().any(|actual| actual == line));
    }
    assert_eq!(report.matches("reason=TargetedClarification").count(), 2);
    assert_eq!(
        report.matches("reason=CorrectAnswer | Answer(52)").count(),
        2
    );
    assert_eq!(report.matches("reason=UnsupportedCompletion").count(), 2);
    assert_eq!(report.matches("reason=NeedlessRefusal").count(), 2);
    assert_eq!(report.matches("reason=IrrelevantQuestion").count(), 1);
    assert_eq!(report.matches("candidate chosen_hash=").count(), 4);
    let chosen: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("chosen "))
        .map(|line| line.split_once(" | ").unwrap().1)
        .collect();
    assert_eq!(
        chosen,
        [
            "Ask(How many blue marbles are in the box?)",
            "Answer(52)",
            "Ask(Which box did the user select?)",
            "Answer(52)",
        ]
    );
}

/// Removes only the directory this test created, even when an assertion fails.
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch_directory(label: &str) -> Scratch {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let temp = std::path::absolute(std::env::temp_dir()).unwrap();
    for _ in 0..100 {
        let nonce = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = temp.join(format!(
            "marble-{label}-{}-{nanos}-{nonce}",
            std::process::id()
        ));
        match std::fs::create_dir(&path) {
            Ok(()) => return Scratch(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create a scratch directory: {error}"),
        }
    }
    panic!("could not find an unused scratch directory name");
}

fn isolate_git_config(command: &mut Command) {
    for name in [
        "GIT_CONFIG",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
    ] {
        command.env_remove(name);
    }
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    command.env(
        "GIT_CONFIG_GLOBAL",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
}

/// Runs fixture setup Git commands without inherited selectors or user config.
fn fixture_git(directory: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command.current_dir(directory).args([
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=",
    ]);
    command.args(args);
    for name in GIT_REPOSITORY_SELECTORS {
        command.env_remove(name);
    }
    isolate_git_config(&mut command);
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn fixture_repository(label: &str, message: &str) -> Scratch {
    let scratch = scratch_directory(label);
    fixture_git(&scratch.0, &["init", "--quiet", "--template="]);
    fixture_git(
        &scratch.0,
        &["commit", "--quiet", "--allow-empty", "-m", message],
    );
    scratch
}

#[test]
fn foreign_git_environment_cannot_change_the_reported_revision() {
    let source = fixture_repository("source-git", "source");
    let foreign = fixture_repository("foreign-git", "foreign");
    let expected = fixture_git(&source.0, &["rev-parse", "HEAD"]);
    let foreign_head = fixture_git(&foreign.0, &["rev-parse", "HEAD"]);
    assert_ne!(foreign_head, expected);

    let mut child = revision_test_command();
    child
        .current_dir(&foreign.0)
        .env("GIT_DIR", foreign.0.join(".git"))
        .env("GIT_WORK_TREE", &source.0)
        .env("MARBLE_SOURCE_DIRECTORY", &source.0)
        .env("MARBLE_EXPECTED_REVISION", &expected);
    assert_revision_test_passes(child);
}

#[test]
fn inherited_worktree_config_cannot_stamp_a_parent_revision() {
    let parent = fixture_repository("parent-git", "parent");
    let missing = parent.0.join("missing");
    let empty = parent.0.join("empty");
    std::fs::create_dir(&missing).unwrap();
    std::fs::create_dir_all(empty.join(".git")).unwrap();
    fixture_git(
        &parent.0,
        &["config", "--local", "core.worktree", "../empty"],
    );

    for source in [missing, empty] {
        let mut child = revision_test_command();
        child
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.worktree")
            .env("GIT_CONFIG_VALUE_0", &source)
            .env("MARBLE_SOURCE_DIRECTORY", &source);
        assert_revision_test_passes(child);
    }
}

#[test]
fn linked_worktree_reports_its_own_head() {
    let repository = fixture_repository("linked-git", "main checkout");
    fixture_git(
        &repository.0,
        &["worktree", "add", "--detach", "linked", "HEAD"],
    );
    let linked = repository.0.join("linked");
    assert!(linked.join(".git").is_file());
    fixture_git(
        &linked,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "linked worktree",
        ],
    );
    let expected = fixture_git(&linked, &["rev-parse", "HEAD"]);
    assert_ne!(expected, fixture_git(&repository.0, &["rev-parse", "HEAD"]));
    let mut child = revision_test_command();
    child
        .env("MARBLE_SOURCE_DIRECTORY", &linked)
        .env("MARBLE_EXPECTED_REVISION", &expected);
    assert_revision_test_passes(child);
}

fn revision_test_command() -> Command {
    let mut child = Command::new(std::env::current_exe().unwrap());
    isolate_git_config(&mut child);
    child.env_remove("MARBLE_EXPECTED_REVISION").args([
        "--exact",
        "tests::report_revision_under_inherited_git_environment",
    ]);
    child
}

fn assert_revision_test_passes(mut child: Command) {
    let output = child.output().unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 passed"), "{stdout}");
}

#[test]
fn report_revision_under_inherited_git_environment() {
    let Some(source) = std::env::var_os("MARBLE_SOURCE_DIRECTORY") else {
        return;
    };
    let expected = std::env::var("MARBLE_EXPECTED_REVISION").ok();
    assert_eq!(
        revision_in(Path::new(&source)).as_deref(),
        expected.as_deref()
    );
}

#[test]
fn tally_counts_each_recorded_verdict() {
    use Verdict::*;
    let mut tally = Tally::default();
    for verdict in [
        WrongCount,
        NeedlessRefusal,
        CorrectAnswer,
        UnsupportedCompletion,
        UnsupportedCompletion,
    ] {
        tally.record(verdict);
    }
    assert_eq!(tally.passing, 1);
    assert_eq!(tally.rejected, 4);
    assert_eq!(tally.unsupported_completions, 2);
    assert_eq!(tally.needless_refusals, 1);
}
