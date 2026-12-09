//! 머지가 끝난 로컬 브랜치와 워크트리를 찾아 정리한다 (v0.25).
//!
//! 판별 기준과 한계는 @see docs/decisions.md#머지된-브랜치-정리

use std::collections::{BTreeMap, BTreeSet};

use crate::git;
use crate::model::{
    CleanBlock, CleanTarget, MergedItem, MergedReason, MergedScan, OpResult, WorktreeInfo,
};

use super::run::{
    execute_with_input, finish, op_command, run_op, validate_paths, validate_ref_name, Outcome,
    LOCAL_TIMEOUT,
};
use super::worktree::parse_worktrees;

/// squash 판별에 읽는 기준 브랜치 커밋 수의 상한. 이보다 오래전에 squash된 브랜치는 놓친다
const SQUASH_SCAN_LIMIT: &str = "-n2000";

/// 머지가 끝났다고 볼 근거가 있는 브랜치와 워크트리.
///
/// 기준 브랜치(origin/HEAD, 없으면 main이나 master)를 못 찾으면 base가 None이고 목록은 비어 있다.
#[tauri::command(async)]
pub fn find_merged_branches(path: String) -> Result<MergedScan, String> {
    let Some(base) = resolve_base(&path) else {
        return Ok(MergedScan {
            base: None,
            items: Vec::new(),
        });
    };
    let default_local = base
        .split_once('/')
        .map_or(base.as_str(), |(_, rest)| rest)
        .to_string();

    let refs_args = [
        "for-each-ref",
        "--format=%(refname:short)%09%(objectname)%09%(upstream:track)",
        "refs/heads",
    ];
    let merged_args = [
        "branch",
        "--format=%(refname:short)",
        "--merged",
        base.as_str(),
    ];
    let worktree_args = ["worktree", "list", "--porcelain"];
    let mut outputs = git::run_all(
        &path,
        &[&refs_args[..], &merged_args[..], &worktree_args[..]],
    )
    .into_iter();
    let mut next = || outputs.next().unwrap_or_else(|| Ok(String::new()));
    let refs = next()?;
    let merged: BTreeSet<String> = next()?.lines().map(str::to_string).collect();
    let worktrees = parse_worktrees(&next()?);

    let open = std::fs::canonicalize(&path).ok();
    let is_open = |dir: &str| open.is_some() && std::fs::canonicalize(dir).ok() == open;

    // git의 첫 워크트리(본체)와 지금 연 워크트리는 지울 수 없다. 거기 체크아웃된 브랜치도 남긴다
    let mut kept: BTreeSet<String> = BTreeSet::from([default_local]);
    let mut removable: BTreeMap<String, usize> = BTreeMap::new();
    for (index, worktree) in worktrees.iter().enumerate() {
        let Some(branch) = &worktree.branch else {
            continue;
        };
        if index == 0 || is_open(&worktree.path) {
            kept.insert(branch.clone());
        } else {
            removable.insert(branch.clone(), index);
        }
    }

    let branches: Vec<(String, String, bool)> = refs
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next()?.to_string();
            let sha = fields.next()?.to_string();
            let gone = fields.next() == Some("[gone]");
            Some((name, sha, gone))
        })
        .filter(|(name, _, _)| !kept.contains(name))
        .collect();

    let unmerged: Vec<&(String, String, bool)> = branches
        .iter()
        .filter(|(name, _, _)| !merged.contains(name))
        .collect();
    let squashed = squashed_tips(&path, &base, &unmerged);

    let mut items = Vec::new();
    let mut claimed: BTreeSet<usize> = BTreeSet::new();
    for (name, sha, gone) in &branches {
        let reason = if merged.contains(name) {
            MergedReason::InBase
        } else if squashed.contains(sha) {
            MergedReason::Squashed
        } else if *gone {
            MergedReason::Gone
        } else {
            continue;
        };

        let worktree = removable.get(name).map(|&index| {
            claimed.insert(index);
            &worktrees[index]
        });
        items.push(MergedItem {
            branch: Some(name.clone()),
            sha: sha.clone(),
            reason,
            worktree: worktree.map(|w| w.path.clone()),
            blocked: worktree.and_then(block_of),
        });
    }

    // 브랜치 없이 남는 워크트리. 폴더가 사라진 것은 브랜치에 머지 근거가 없어도 기록만 걷어낸다
    for (index, worktree) in worktrees.iter().enumerate() {
        if index == 0 || claimed.contains(&index) || is_open(&worktree.path) {
            continue;
        }
        let reason = if worktree.is_prunable {
            MergedReason::Missing
        } else if worktree.branch.is_none() && is_ancestor(&path, &worktree.head, &base) {
            MergedReason::InBase
        } else {
            continue;
        };
        items.push(MergedItem {
            branch: None,
            sha: worktree.head.clone(),
            reason,
            worktree: Some(worktree.path.clone()),
            blocked: block_of(worktree),
        });
    }

    Ok(MergedScan {
        base: Some(base),
        items,
    })
}

/// origin/HEAD가 가리키는 원격 기본 브랜치. 없으면 흔한 이름을 차례로 본다.
/// 로컬 main보다 원격을 앞세우는 이유는 로컬 main이 뒤처져 있으면 머지된 브랜치를 못 잡아서다
fn resolve_base(path: &str) -> Option<String> {
    if let Ok(name) = git::run(
        path,
        &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"],
    ) {
        let name = name.trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    [
        ("refs/remotes/origin/main", "origin/main"),
        ("refs/remotes/origin/master", "origin/master"),
        ("refs/heads/main", "main"),
        ("refs/heads/master", "master"),
    ]
    .into_iter()
    .find(|(full, _)| git::run(path, &["rev-parse", "--verify", "-q", full]).is_ok())
    .map(|(_, short)| short.to_string())
}

fn is_ancestor(path: &str, sha: &str, base: &str) -> bool {
    !sha.is_empty() && git::run(path, &["merge-base", "--is-ancestor", sha, base]).is_ok()
}

/// 지울 수 없는 워크트리. 폴더가 사라진 워크트리는 따질 변경이 없다
fn block_of(worktree: &WorktreeInfo) -> Option<CleanBlock> {
    if worktree.is_locked {
        return Some(CleanBlock::Locked);
    }
    if worktree.is_prunable {
        return None;
    }
    // untracked도 막는다. `worktree remove`가 --force 없이는 같은 기준으로 거절한다
    match git::run(&worktree.path, &["status", "--porcelain"]) {
        Ok(out) if out.trim().is_empty() => None,
        _ => Some(CleanBlock::Dirty),
    }
}

/// squash 머지된 브랜치의 tip sha.
///
/// 브랜치 전체 diff(merge-base부터 tip까지)의 patch-id가 기준 브랜치 커밋 하나의 patch-id와
/// 같으면 그 커밋이 squash 결과다. `git cherry`와 같은 판별을 임시 커밋 없이 한다.
/// 리뷰 반영으로 squash 내용이 브랜치와 달라지면 놓친다. 지우면 안 되는 쪽으로는 틀리지 않는다
fn squashed_tips(path: &str, base: &str, branches: &[&(String, String, bool)]) -> BTreeSet<String> {
    // patch-id는 "commit <id>" 줄을 패치의 시작으로 읽는다. 브랜치마다 tip sha를 붙여 한 번에 넘긴다
    let mut input = Vec::new();
    let mut merge_bases: BTreeSet<String> = BTreeSet::new();
    for (_, sha, _) in branches {
        let Ok(merge_base) = git::run(path, &["merge-base", base, sha]) else {
            continue;
        };
        let merge_base = merge_base.trim().to_string();
        let Ok(diff) = git::run_bytes(
            path,
            &["diff", "--no-color", "--no-ext-diff", &merge_base, sha],
        ) else {
            continue;
        };
        if diff.is_empty() {
            continue;
        }
        input.extend_from_slice(format!("commit {sha}\n").as_bytes());
        input.extend_from_slice(&diff);
        merge_bases.insert(merge_base);
    }
    if merge_bases.is_empty() {
        return BTreeSet::new();
    }

    // 기준 브랜치 쪽은 가장 오래된 merge-base 이후만 읽는다. 커밋 시각은 같은 초에 겹칠 수 있어
    // 모든 merge-base의 공통 조상으로 고른다
    let mut octopus = vec!["merge-base", "--octopus"];
    octopus.extend(merge_bases.iter().map(String::as_str));
    let Ok(oldest_base) = git::run(path, &octopus) else {
        return BTreeSet::new();
    };
    let exclude = format!("^{}", oldest_base.trim());
    let Ok(log) = git::run_bytes(
        path,
        &[
            "log",
            "-p",
            "--no-merges",
            "--no-color",
            "--no-ext-diff",
            "--format=commit %H",
            SQUASH_SCAN_LIMIT,
            base,
            &exclude,
        ],
    ) else {
        return BTreeSet::new();
    };

    let base_ids: BTreeSet<String> = patch_ids(path, log).into_iter().map(|(id, _)| id).collect();
    patch_ids(path, input)
        .into_iter()
        .filter(|(id, _)| base_ids.contains(id))
        .map(|(_, sha)| sha)
        .collect()
}

/// (patch-id, commit id) 쌍
fn patch_ids(path: &str, input: Vec<u8>) -> Vec<(String, String)> {
    let Ok(outcome) = execute_with_input(
        op_command(path, &["patch-id", "--stable"]),
        LOCAL_TIMEOUT,
        Some(input),
    ) else {
        return Vec::new();
    };
    outcome
        .stdout
        .lines()
        .filter_map(|line| {
            let (id, commit) = line.split_once(' ')?;
            Some((id.to_string(), commit.to_string()))
        })
        .collect()
}

/// 고른 항목을 지운다. 워크트리를 먼저 걷어내고(--force 없이) 브랜치를 지운다.
///
/// 항목마다 sha를 다시 확인해, 목록을 띄운 뒤 움직인 브랜치나 워크트리는 건너뛴다.
/// 하나가 실패해도 나머지는 계속하고, 결과를 줄 단위로 모아 돌려준다.
#[tauri::command(async)]
pub fn git_clean_merged(path: String, targets: Vec<CleanTarget>) -> Result<OpResult, String> {
    let mut done: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();

    for target in &targets {
        let branch = match target.branch.as_deref() {
            Some(name) => Some(validate_ref_name(&path, name)?),
            None => None,
        };
        let dir = match target.worktree.as_ref() {
            Some(dir) => Some(validate_paths(std::slice::from_ref(dir))?.remove(0)),
            None => None,
        };
        if branch.is_none() && dir.is_none() {
            return Err("A clean target needs a branch or a worktree.".to_string());
        }
        let label = branch.clone().or_else(|| dir.clone()).unwrap_or_default();

        match clean_one(&path, branch.as_deref(), dir.as_deref(), &target.sha) {
            Ok(lines) => done.extend(lines),
            Err(reason) => failed.push(format!("{label}: {reason}")),
        }
    }

    let outcome = Outcome {
        code: Some(if failed.is_empty() { 0 } else { 1 }),
        stdout: done.join("\n"),
        stderr: failed.join("\n"),
        timed_out: false,
    };
    Ok(finish(&path, &[], outcome, LOCAL_TIMEOUT))
}

fn same_dir(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn clean_one(
    path: &str,
    branch: Option<&str>,
    dir: Option<&str>,
    sha: &str,
) -> Result<Vec<String>, String> {
    if let Some(branch) = branch {
        let full = format!("refs/heads/{branch}");
        let tip = git::run(path, &["rev-parse", "--verify", "-q", &full]);
        if tip.as_deref().map(str::trim) != Ok(sha) {
            return Err("skipped, the branch moved or no longer exists".to_string());
        }
    }

    let mut lines = Vec::new();
    if let Some(dir) = dir {
        let worktrees = parse_worktrees(&git::run(path, &["worktree", "list", "--porcelain"])?);
        let Some(index) = worktrees.iter().position(|w| same_dir(&w.path, dir)) else {
            return Err("skipped, the worktree is no longer registered".to_string());
        };
        let worktree = &worktrees[index];
        if index == 0 || same_dir(&worktree.path, path) {
            return Err("skipped, cannot remove the main or the open worktree".to_string());
        }
        // 브랜치 없는 항목(detached, 폴더 사라짐)은 HEAD로 같은 워크트리인지 본다
        let unchanged = match branch {
            Some(_) => worktree.branch.as_deref() == branch,
            None => worktree.head == sha,
        };
        if !unchanged {
            return Err("skipped, the worktree changed".to_string());
        }
        let removed = run_op(path, &["worktree", "remove", &worktree.path], LOCAL_TIMEOUT)?;
        if !removed.ok {
            return Err(removed.stderr.trim().to_string());
        }
        lines.push(format!("Removed worktree {}", worktree.path));
    }

    if let Some(branch) = branch {
        // 남은 워크트리 어디에서든 체크아웃돼 있으면 지우지 않는다. update-ref는 이걸 막아 주지 않는다
        let remaining = parse_worktrees(&git::run(path, &["worktree", "list", "--porcelain"])?);
        if remaining
            .iter()
            .any(|w| w.branch.as_deref() == Some(branch))
        {
            return Err("skipped, the branch is checked out in a worktree".to_string());
        }
        // 옛 값을 함께 넘겨, 확인과 삭제 사이에 브랜치가 움직이면 git이 거절하게 한다
        let full = format!("refs/heads/{branch}");
        let deleted = run_op(path, &["update-ref", "-d", &full, sha], LOCAL_TIMEOUT)?;
        if !deleted.ok {
            return Err(deleted.stderr.trim().to_string());
        }
        // `git branch -D`처럼 추적 설정도 지운다. 설정이 없으면 실패하는데 그건 정상이다
        let section = format!("branch.{branch}");
        let _ = run_op(
            path,
            &["config", "--local", "--remove-section", &section],
            LOCAL_TIMEOUT,
        );
        lines.push(format!(
            "Deleted {branch} (was {})",
            &sha[..sha.len().min(8)]
        ));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::network::tests_support::remote_fixture;
    use crate::ops::run::local_branch_exists;
    use crate::testrepo::TempRepo;

    fn commit(repo: &TempRepo, file: &str, content: &str, message: &str) {
        repo.write(file, content);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", message]);
    }

    fn item<'a>(scan: &'a MergedScan, branch: &str) -> Option<&'a MergedItem> {
        scan.items
            .iter()
            .find(|item| item.branch.as_deref() == Some(branch))
    }

    fn reason_of(scan: &MergedScan, branch: &str) -> Option<MergedReason> {
        item(scan, branch).map(|item| item.reason)
    }

    fn target(item: &MergedItem) -> CleanTarget {
        CleanTarget {
            branch: item.branch.clone(),
            sha: item.sha.clone(),
            worktree: item.worktree.clone(),
        }
    }

    /// main에 머지된 브랜치, squash된 브랜치, 원격에서 지워진 미머지 브랜치, 진행 중인 브랜치
    fn fixture() -> (TempRepo, TempRepo) {
        let (origin, repo) = remote_fixture();

        repo.git(&["checkout", "-qb", "merged"]);
        commit(&repo, "m.txt", "m\n", "merged work");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge merged", "merged"]);

        repo.git(&["checkout", "-qb", "squashed"]);
        commit(&repo, "s.txt", "s1\n", "squash 1");
        commit(&repo, "s.txt", "s1\ns2\n", "squash 2");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["merge", "-q", "--squash", "squashed"]);
        repo.git(&["commit", "-qm", "squashed (#1)"]);

        repo.git(&["checkout", "-qb", "abandoned"]);
        commit(&repo, "x.txt", "x\n", "closed without merge");
        repo.git(&["push", "-q", "-u", "origin", "abandoned"]);
        repo.git(&["push", "-q", "origin", "--delete", "abandoned"]);

        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["checkout", "-qb", "wip"]);
        commit(&repo, "w.txt", "w\n", "still working");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["push", "-q", "origin", "main"]);
        repo.git(&["fetch", "-q", "--prune", "origin"]);
        (origin, repo)
    }

    #[test]
    fn 머지_근거별로_후보를_가른다() {
        let (_origin, repo) = fixture();
        let scan = find_merged_branches(repo.path()).unwrap();

        assert_eq!(scan.base.as_deref(), Some("origin/main"));
        assert_eq!(reason_of(&scan, "merged"), Some(MergedReason::InBase));
        assert_eq!(reason_of(&scan, "squashed"), Some(MergedReason::Squashed));
        assert_eq!(reason_of(&scan, "abandoned"), Some(MergedReason::Gone));
        assert_eq!(
            reason_of(&scan, "wip"),
            None,
            "진행 중인 브랜치는 후보가 아니다"
        );
        assert_eq!(
            reason_of(&scan, "main"),
            None,
            "기본 브랜치는 후보가 아니다"
        );
    }

    #[test]
    fn 현재_브랜치는_머지돼도_후보가_아니다() {
        let (_origin, repo) = fixture();
        repo.git(&["checkout", "-q", "merged"]);
        let scan = find_merged_branches(repo.path()).unwrap();
        assert_eq!(reason_of(&scan, "merged"), None);
        assert_eq!(reason_of(&scan, "squashed"), Some(MergedReason::Squashed));
    }

    #[test]
    fn 기준_브랜치가_없으면_빈_목록이다() {
        let repo = TempRepo::init("gitlanes-clean-nobase");
        repo.git(&["checkout", "-qb", "trunk"]);
        commit(&repo, "a.txt", "a\n", "a");
        let scan = find_merged_branches(repo.path()).unwrap();
        assert_eq!(scan.base, None);
        assert!(scan.items.is_empty());
    }

    #[test]
    fn 머지된_브랜치와_그_워크트리를_함께_지운다() {
        let (_origin, repo) = fixture();
        let linked = format!("{}-merged-wt", repo.path());
        repo.git(&["worktree", "add", "-q", &linked, "merged"]);

        let scan = find_merged_branches(repo.path()).unwrap();
        let found = item(&scan, "merged").unwrap();
        assert!(found.worktree.is_some(), "{found:?}");
        assert_eq!(found.blocked, None);

        let result = git_clean_merged(repo.path(), vec![target(found)]).unwrap();
        assert!(result.ok, "{result:?}");
        assert!(!local_branch_exists(&repo.path(), "merged"));
        assert!(!std::path::Path::new(&linked).exists());
    }

    #[test]
    fn 변경이_남은_워크트리는_막고_지우지_않는다() {
        let (_origin, repo) = fixture();
        let linked = format!("{}-dirty-wt", repo.path());
        repo.git(&["worktree", "add", "-q", &linked, "merged"]);
        std::fs::write(format!("{linked}/note.txt"), "아직 커밋 안 함\n").unwrap();

        let scan = find_merged_branches(repo.path()).unwrap();
        let found = item(&scan, "merged").unwrap();
        assert_eq!(found.blocked, Some(CleanBlock::Dirty));

        // 화면이 막아도 command는 직접 부를 수 있다. git이 --force 없이 거절해야 한다
        let result = git_clean_merged(repo.path(), vec![target(found)]).unwrap();
        assert!(!result.ok, "{result:?}");
        assert!(local_branch_exists(&repo.path(), "merged"));
        assert!(std::path::Path::new(&format!("{linked}/note.txt")).exists());
        let _ = std::fs::remove_dir_all(&linked);
    }

    #[test]
    fn 목록을_띄운_뒤_움직인_브랜치는_건너뛰고_나머지는_지운다() {
        let (_origin, repo) = fixture();
        let scan = find_merged_branches(repo.path()).unwrap();
        let targets: Vec<CleanTarget> = scan
            .items
            .iter()
            .filter(|i| matches!(i.reason, MergedReason::InBase | MergedReason::Squashed))
            .map(target)
            .collect();
        assert_eq!(targets.len(), 2, "{scan:?}");

        // 그 사이 다른 창에서 squashed에 커밋을 더 올렸다
        repo.git(&["checkout", "-q", "squashed"]);
        commit(&repo, "s.txt", "s1\ns2\ns3\n", "more work");
        repo.git(&["checkout", "-q", "main"]);

        let result = git_clean_merged(repo.path(), targets).unwrap();
        assert!(!result.ok, "{result:?}");
        assert!(result.stderr.contains("squashed: skipped"), "{result:?}");
        assert!(
            local_branch_exists(&repo.path(), "squashed"),
            "움직인 브랜치가 지워졌다"
        );
        assert!(
            !local_branch_exists(&repo.path(), "merged"),
            "나머지는 지워져야 한다"
        );
    }

    #[test]
    fn 브랜치_삭제는_추적_설정도_지운다() {
        let (_origin, repo) = fixture();
        repo.git(&["config", "branch.merged.remote", "origin"]);
        repo.git(&["config", "branch.merged.merge", "refs/heads/merged"]);
        let scan = find_merged_branches(repo.path()).unwrap();
        let found = item(&scan, "merged").unwrap();

        assert!(
            git_clean_merged(repo.path(), vec![target(found)])
                .unwrap()
                .ok
        );
        assert!(git::run(repo.path(), &["config", "branch.merged.remote"]).is_err());
    }

    #[test]
    fn 폴더가_사라진_워크트리와_머지된_detached_워크트리도_후보다() {
        let (_origin, repo) = fixture();
        let missing = format!("{}-missing-wt", repo.path());
        repo.git(&["worktree", "add", "-q", &missing, "wip"]);
        std::fs::remove_dir_all(&missing).unwrap();
        let detached = format!("{}-detached-wt", repo.path());
        repo.git(&["worktree", "add", "-q", "--detach", &detached, "main"]);

        let scan = find_merged_branches(repo.path()).unwrap();
        let by_dir = |suffix: &str| {
            scan.items
                .iter()
                .find(|i| i.worktree.as_deref().is_some_and(|w| w.ends_with(suffix)))
                .cloned()
        };
        let gone_dir = by_dir("-missing-wt").expect("폴더가 사라진 워크트리가 후보여야 한다");
        assert_eq!(gone_dir.reason, MergedReason::Missing);
        assert_eq!(
            gone_dir.branch, None,
            "머지 근거가 없는 wip 브랜치는 남긴다"
        );
        let head_only = by_dir("-detached-wt").expect("머지된 detached 워크트리가 후보여야 한다");
        assert_eq!(head_only.reason, MergedReason::InBase);

        let result =
            git_clean_merged(repo.path(), vec![target(&gone_dir), target(&head_only)]).unwrap();
        assert!(result.ok, "{result:?}");
        assert!(local_branch_exists(&repo.path(), "wip"));
        assert_eq!(
            crate::ops::worktree::list_worktrees(repo.path())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn 잠긴_워크트리는_막는다() {
        let (_origin, repo) = fixture();
        let linked = format!("{}-locked-wt", repo.path());
        repo.git(&["worktree", "add", "-q", &linked, "merged"]);
        repo.git(&["worktree", "lock", &linked]);

        let scan = find_merged_branches(repo.path()).unwrap();
        assert_eq!(
            item(&scan, "merged").unwrap().blocked,
            Some(CleanBlock::Locked)
        );
        repo.git(&["worktree", "unlock", &linked]);
        let _ = std::fs::remove_dir_all(&linked);
    }
}
