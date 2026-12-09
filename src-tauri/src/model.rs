//! 프론트엔드 접점 타입. `src/types.ts`와 1:1로 대응한다.
//!
//! @see CONTRACTS.md

use serde::{Deserialize, Serialize};

/// `open_repo` 응답.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    /// detached HEAD면 "HEAD"
    pub head_branch: String,
    pub head_sha: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefKind {
    LocalBranch,
    RemoteBranch,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefInfo {
    /// 표시 이름: "main", "origin/main", "v1.2.0"
    pub name: String,
    pub kind: RefKind,
    /// 현재 HEAD가 가리키는 브랜치인지
    pub is_head: bool,
}

/// row i와 row i+1 사이 구간에 그릴 선분 하나.
/// `from_lane == to_lane`이면 수직 통과선이다.
///
/// 모든 선분은 정확히 하나의 "자식 커밋 → 부모 커밋" 링크에 속한다. 통과 수직선도
/// 자기 링크의 값을 갖는다. 프론트는 이 값으로 경로 강조 대상을 판정한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from_lane: usize,
    pub to_lane: usize,
    /// LANE_COLORS 인덱스 (0..9)
    pub color: usize,
    /// 링크의 자식 커밋 행 인덱스. skip과 무관한 전역 topo 인덱스다
    pub child_row: usize,
    /// 링크의 부모 커밋 행 인덱스. 부모가 로드 범위(limit) 밖이면 -1
    pub parent_row: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRow {
    pub sha: String,
    /// 10자리 축약 sha
    pub short_sha: String,
    pub subject: String,
    pub author: String,
    pub author_email: String,
    /// unix seconds
    pub timestamp: i64,
    pub parents: Vec<String>,
    pub lane: usize,
    pub color: usize,
    pub is_head: bool,
    pub is_merge: bool,
    pub refs: Vec<RefInfo>,
    /// 이 row와 다음 row 사이 구간의 모든 엣지 (통과선 포함)
    pub edges: Vec<Edge>,
}

/// 미커밋 변경 요약. `git status --porcelain`의 항목을 센다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WipInfo {
    /// staged + unstaged + untracked를 파일 단위로 중복 제거한 수
    pub changed_files: usize,
    /// 그중 index에 올라간 수
    pub staged_files: usize,
    /// 그중 추적되지 않는 새 파일 수. v0.18에서 그래프 WIP 배지 3분할용으로 추가했다.
    ///
    /// 셋은 `changed_files`의 부분집합이고 **서로 겹칠 수 있다.** 한 파일이 staged이면서
    /// unstaged일 수 있고(`AM`), `git rm --cached`처럼 staged이면서 untracked일 수도 있다
    /// (`D ` + `??`). 그래서 셋을 더해도 `changed_files`가 되지 않는다.
    /// 프론트는 unstaged를 `changedFiles - stagedFiles`로 계산하므로 앞의 두 필드의
    /// 의미는 바꾸지 않는다.
    pub untracked_files: usize,
    /// 변경 파일들의 내용 지문(v0.15.1). 파일 수가 같아도 내용이 바뀌면 달라진다.
    ///
    /// 프론트는 이 값이 바뀌면 열린 WIP diff를 다시 읽는다. 낡은 diff로 hunk를 stage하는
    /// 사고를 막는 장치다. 값 자체에 의미는 없고 같은지만 비교한다.
    /// 5초 폴링마다 계산하므로 diff를 해시하지 않는다. 계산 방식은 commands.rs `content_token`.
    pub content_token: String,
}

/// 스태시 항목. 그래프에서 base 커밋 위에 의사 행으로 표시한다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashInfo {
    /// 스태시 커밋 sha. 실존 커밋이라 get_commit_details/get_file_diff를 그대로 쓴다
    pub sha: String,
    pub short_sha: String,
    /// "WIP on main: ..." 형태의 스태시 메시지
    pub message: String,
    /// 스태시가 만들어진 기반 커밋(첫 부모) sha
    pub base_sha: String,
    /// unix seconds
    pub timestamp: i64,
}

/// `load_graph` 응답.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphData {
    /// skip을 적용한 [skip, limit) 구간
    pub rows: Vec<CommitRow>,
    /// skip과 무관하게 레이아웃을 계산한 전체 행 수
    pub total_loaded: usize,
    pub has_more: bool,
    pub lane_count: usize,
    /// 미커밋 변경. 깨끗하면 None
    pub wip: Option<WipInfo>,
    /// refs 상태 지문. 페이징 중 값이 바뀌면 프론트가 skip=0으로 전체 리로드한다
    pub graph_token: String,
    /// 스태시 목록. skip과 무관하게 항상 전체
    pub stashes: Vec<StashInfo>,
}

/// `search_commits` 응답 항목.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    pub sha: String,
    /// load_graph와 같은 topo 순서에서의 행 인덱스.
    /// 프론트는 이 값+1 이상으로 limit을 늘려 그 행을 로드한다
    pub index: usize,
}

/// `get_repo_state` 응답. 자동 새로고침 폴링용이라 log를 읽지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoState {
    /// `GraphData.graph_token`과 같은 refs 지문
    pub graph_token: String,
    pub wip: Option<WipInfo>,
}

/// `list_refs` 응답 항목. 사이드바용이라 로드된 커밋 범위와 무관하게 전체를 담는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefEntry {
    pub name: String,
    pub kind: RefKind,
    /// 가리키는 커밋 sha (annotated tag는 역참조된 커밋)
    pub sha: String,
    pub is_head: bool,
}

/// short sha 길이. `src/types.ts`의 `shortSha` 주석과 맞춘다.
pub const SHORT_SHA_LEN: usize = 10;

/// 표시용 축약 sha. sha가 더 짧으면 그대로 둔다.
pub fn short_sha(sha: &str) -> String {
    sha.chars().take(SHORT_SHA_LEN).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FileStatus {
    #[serde(rename = "A")]
    Added,
    #[serde(rename = "M")]
    Modified,
    #[serde(rename = "D")]
    Deleted,
    #[serde(rename = "R")]
    Renamed,
    #[serde(rename = "C")]
    Copied,
    #[serde(rename = "T")]
    TypeChanged,
}

impl FileStatus {
    /// git raw diff의 상태 문자를 매핑한다. 알 수 없는 문자는 Modified로 둔다
    /// (U/X 같은 병합 충돌 표시는 읽기 전용 뷰어에서 의미가 없다).
    pub fn from_letter(letter: char) -> Self {
        match letter.to_ascii_uppercase() {
            'A' => FileStatus::Added,
            'D' => FileStatus::Deleted,
            'R' => FileStatus::Renamed,
            'C' => FileStatus::Copied,
            'T' => FileStatus::TypeChanged,
            _ => FileStatus::Modified,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    /// rename/copy일 때만 원본 경로
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub additions: u64,
    pub deletions: u64,
    /// 서브모듈 포인터(gitlink, 모드 160000) 항목이면 true (v0.19). false면 키를 뺀다
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub submodule: bool,
}

/// 쓰기 작업 결과.
///
/// git이 0이 아닌 코드로 끝나도 Err가 아니라 `ok: false`다. 인증 실패나
/// non-fast-forward는 사용자가 읽어야 하는 정상적인 결과라서 stderr를 그대로 실어 보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpResult {
    pub ok: bool,
    /// git stdout. 200줄을 넘으면 앞 20줄과 뒤 180줄만
    pub stdout: String,
    /// git stderr. 200줄을 넘으면 앞 20줄과 뒤 180줄만
    pub stderr: String,
    /// `git diff --name-only --diff-filter=U` 결과. 충돌이 없으면 빈 배열
    pub conflicts: Vec<String>,
    /// 실제로 실행한 git 인자. 프로그램명 "git"과 실행기가 붙이는 `-C <repo>`는 뺀다.
    /// 프론트가 이걸 그대로 내장 터미널에 흘려보내 사용자의 셸에서 다시 실행한다.
    pub command: Vec<String>,
    /// stderr가 인증/권한 실패로 보이면 true. 프론트가 "터미널에서 실행"을 권한다.
    /// 네트워크 명령(fetch/pull/push/ls-remote)에서만 켜진다.
    pub needs_auth: bool,
    /// 원격이 거절하며 밝힌 계정 이름. GitHub의 `Permission to <owner>/<repo>.git denied to <계정>.`
    /// 에서 뽑는다. 다른 계정으로 로그인돼 있다는 힌트다. 못 뽑으면 None
    pub denied_account: Option<String>,
}

/// `get_sync_state` 응답. 툴바의 ↑ahead ↓behind 배지와 Pop 버튼 활성 판정에 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    /// detached HEAD면 None
    pub branch: Option<String>,
    /// "origin/main" 형태. upstream이 없으면 None
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub stash_count: u32,
    /// continue/abort가 필요한 진행 중 작업. 없으면 None
    pub pending: Option<PendingOp>,
}

/// 진행 중인 작업의 종류. `.git` 안의 표식 파일로 판정한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PendingKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    /// `git am` 도중. 리베이스와 같은 `rebase-apply/`를 쓰지만 명령이 다르다
    Am,
    /// 이어갈 작업 없이 충돌만 남은 상태(squash 머지, stash pop/apply 충돌).
    /// continue/abort/skip이 없다
    Conflicts,
}

/// 진행 중이라 continue/abort가 필요한 작업.
///
/// git은 이 상태를 별도 API로 알려주지 않는다. `.git/MERGE_HEAD`처럼 작업 중에만
/// 존재하는 파일이 유일한 신호다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingOp {
    pub kind: PendingKind,
    /// 리베이스 진행도 "3/12". 알 수 없으면 None
    pub progress: Option<String>,
    pub conflict_count: u32,
    /// 리베이스 중인 브랜치 이름 등 부가 설명. 없으면 None
    pub detail: Option<String>,
}

/// 충돌 파일 하나. 어느 쪽이 지웠는지까지 구분해야 UI가 "Use ours"를 올바로 그린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictKind {
    BothModified,
    BothAdded,
    DeletedByUs,
    DeletedByThem,
    BothDeleted,
}

/// `get_conflicts` 응답 항목.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFile {
    pub path: String,
    pub kind: ConflictKind,
    /// 충돌 마커가 파일에 남아 있으면 true. 손으로 고치면 false가 된다
    pub has_markers: bool,
}

/// `list_remotes` 응답 항목. fetch와 push URL이 다를 수 있어 둘 다 싣는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

/// `list_worktrees` 응답 항목.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInfo {
    pub path: String,
    /// 체크아웃된 브랜치. detached면 None
    pub branch: Option<String>,
    pub head: String,
    /// 지금 앱이 열어 둔 워크트리 자신이면 true. UI가 이걸 지우지 못하게 막는다
    pub is_main: bool,
    /// 디렉토리가 사라져 prune 대상이면 true
    pub is_prunable: bool,
    /// `git worktree lock`으로 잠겼으면 true. 잠긴 워크트리는 --force 두 번 없이는 지울 수 없다
    pub is_locked: bool,
}

/// `find_merged_branches`가 후보로 고른 근거 (v0.25).
/// @see docs/decisions.md#머지된-브랜치-정리
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergedReason {
    /// tip이 기준 브랜치에 이미 들어 있다. 머지된 브랜치와 커밋 없이 만든 브랜치가 같이 걸린다
    InBase,
    /// 브랜치 전체 변경과 같은 커밋이 기준 브랜치에 있다
    Squashed,
    /// upstream이 원격에서 지워졌지만 머지 근거는 없다. 지우면 커밋을 잃을 수 있다
    Gone,
    /// 워크트리 폴더가 사라졌다. 기록만 걷어내고 브랜치는 건드리지 않는다
    Missing,
}

/// 후보를 지울 수 없는 이유 (v0.25)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanBlock {
    /// 워크트리에 커밋하지 않은 변경이나 untracked 파일이 있다
    Dirty,
    Locked,
    /// rebase, bisect, merge, cherry-pick, revert가 진행 중이다
    Busy,
    /// 초기화된 서브모듈이 있다. git이 워크트리 제거를 거절한다
    Submodules,
    /// 폴더가 사라진 detached 워크트리의 HEAD가 어느 브랜치, 태그, 원격에도 없다
    Unreachable,
}

/// 정리 후보 하나. 브랜치와 그 브랜치를 체크아웃한 워크트리를 한 항목으로 묶는다
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedItem {
    /// 브랜치 없이 워크트리만 지우는 항목(detached, 폴더 사라짐)이면 None
    pub branch: Option<String>,
    /// 브랜치 tip. 브랜치가 없으면 워크트리 HEAD. 정리할 때 그대로 돌려보내 움직였는지 확인한다
    pub sha: String,
    pub reason: MergedReason,
    pub worktree: Option<String>,
    pub blocked: Option<CleanBlock>,
}

/// `find_merged_branches` 응답
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedScan {
    /// 비교한 기준 브랜치("origin/main"). 못 찾으면 None이고 items는 비어 있다
    pub base: Option<String>,
    pub items: Vec<MergedItem>,
}

/// `git_clean_merged` 인자 하나. MergedItem에서 그대로 옮긴다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanTarget {
    pub branch: Option<String>,
    pub sha: String,
    pub worktree: Option<String>,
}

/// `git_rebase_interactive`의 todo 한 줄.
/// `get_rebase_steps`가 초기 목록으로 돌려줄 때도 같은 모양을 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebaseStep {
    pub sha: String,
    /// "pick" | "reword" | "edit" | "squash" | "fixup" | "drop"
    pub action: String,
    /// 화면 표시용 원본 subject. todo 주석으로만 쓴다
    #[serde(default)]
    pub subject: String,
    /// action이 "reword"일 때 쓸 새 메시지
    #[serde(default)]
    pub message: Option<String>,
}

/// `git_commit` 인자 묶음. 인자가 여섯 개라 구조체로 받는다.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitOptions {
    pub message: String,
    pub amend: bool,
    pub signoff: bool,
    pub gpg_sign: bool,
    pub allow_empty: bool,
    /// 추적 중인 파일의 변경을 전부 스테이지하고 커밋 (-a)
    pub stage_all: bool,
}

/// `get_wip_details` 응답. 세 영역은 서로 겹칠 수 있다(같은 파일이 staged와 unstaged 양쪽에).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WipDetails {
    /// 인덱스에 올라간 변경 (`git diff --cached`)
    pub staged: Vec<FileChange>,
    /// 워킹 트리 변경 중 인덱스에 안 올라간 것 (`git diff`)
    pub unstaged: Vec<FileChange>,
    /// 추적되지 않는 새 파일. status는 항상 Added, deletions는 0이다
    pub untracked: Vec<FileChange>,
}

/// diff 텍스트를 바이트에서 문자열로 바꾼 방식. 패치를 다시 바이트로 되돌릴 때 같은 값을 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffEncoding {
    Utf8,
    /// 바이트 하나가 글자 하나(U+0000~U+00FF). 어떤 바이트열이든 손실 없이 왕복한다
    Latin1,
}

impl DiffEncoding {
    /// 프론트가 보낸 encoding 인자. 모르는 값은 Err다
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "utf8" => Ok(Self::Utf8),
            "latin1" => Ok(Self::Latin1),
            other => Err(format!("Unknown patch encoding: {other}")),
        }
    }

    /// 패치 문자열을 git에 넘길 바이트로 되돌린다. latin1에서 255를 넘는 글자는 Err다
    pub fn encode(self, text: String) -> Result<Vec<u8>, String> {
        match self {
            Self::Utf8 => Ok(text.into_bytes()),
            Self::Latin1 => text
                .chars()
                .map(|c| u8::try_from(u32::from(c)).ok())
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(|| {
                    "The patch has characters outside Latin-1. Reload the diff and try again."
                        .to_string()
                }),
        }
    }
}

/// `get_wip_file_diff` 응답 (v0.16.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WipDiff {
    pub text: String,
    pub encoding: DiffEncoding,
}

impl WipDiff {
    /// UTF-8로 유효하면 그대로, 아니면 바이트마다 한 글자로 바꾼다(latin1).
    ///
    /// lossy 변환은 잘못된 바이트를 U+FFFD로 바꿔서, 그 diff로 만든 패치의 context가
    /// 원본과 맞지 않아 `git apply`가 거절한다.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        match String::from_utf8(bytes) {
            Ok(text) => Self {
                text,
                encoding: DiffEncoding::Utf8,
            },
            Err(err) => Self {
                text: err.into_bytes().into_iter().map(char::from).collect(),
                encoding: DiffEncoding::Latin1,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    pub name: String,
    pub email: String,
    /// unix seconds
    pub timestamp: i64,
}

/// `get_commit_details` 응답.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetails {
    pub sha: String,
    pub subject: String,
    /// subject를 제외한 본문. 없으면 ""
    pub body: String,
    pub author: Signature,
    pub committer: Signature,
    pub parents: Vec<String>,
    pub files: Vec<FileChange>,
}

/// `get_ref_snapshot` 응답이자 `UndoEntry`의 전후 상태. 프론트가 그대로 돌려보내므로 양방향이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefSnapshot {
    /// HEAD가 가리키는 브랜치의 전체 이름("refs/heads/main"). detached면 None
    pub head_ref: Option<String>,
    /// 커밋이 하나도 없는(unborn) 브랜치면 ""
    pub head_sha: String,
    /// 로컬 브랜치와 태그의 전체 ref 이름 → sha. annotated 태그는 태그 객체 sha다
    pub refs: std::collections::BTreeMap<String, String>,
    /// 로컬 브랜치의 전체 ref 이름 → upstream 설정. remote와 merge가 둘 다 있는 브랜치만.
    /// 바뀐 ref 판단에는 쓰지 않고 되살린 브랜치의 설정을 복원하는 데만 쓴다.
    /// 계약상 필수지만 빠진 항목이 와도 되돌리기 자체는 되도록 비어 있는 것으로 받는다
    #[serde(default)]
    pub upstreams: std::collections::BTreeMap<String, BranchUpstream>,
}

/// `branch.<x>.remote`와 `branch.<x>.merge` 원문.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchUpstream {
    /// "origin" 같은 리모트 이름. "."이면 로컬 브랜치를 추적
    pub remote: String,
    /// "refs/heads/main" 같은 리모트 쪽 ref
    pub merge: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UndoKind {
    Commit,
    Amend,
    Checkout,
    CreateBranch,
    DeleteBranch,
    RenameBranch,
    CreateTag,
    DeleteTag,
    Reset,
    /// v0.24. discard, hunk discard, clean. ref가 아니라 파일 내용을 되돌린다([`DiscardUndo`])
    Discard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// 되돌리기 스택의 한 항목. 프론트가 작업 전후에 찍은 스냅샷을 담아 `git_undo`로 넘긴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoEntry {
    pub kind: UndoKind,
    pub label: String,
    pub before: RefSnapshot,
    pub after: RefSnapshot,
    /// kind가 Reset일 때만 Some
    pub reset_mode: Option<ResetMode>,
    /// kind가 Discard일 때만 Some (v0.24). 예전 프론트가 보낸 항목에는 없다
    #[serde(default)]
    pub discard: Option<DiscardUndo>,
}

/// 파일 내용 스냅샷 (v0.24). 둘 다 git tree sha다.
///
/// `index`는 실제 인덱스를 `write-tree`한 것이고, `worktree`는 인덱스 사본에 워킹 트리의 대상 파일을
/// `add -A`한 뒤 `write-tree`한 것이다. untracked 파일도 담긴다. 어느 ref에도 걸리지 않은 객체라
/// `gc`의 유예 기간(기본 2주) 동안 남는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkSnapshot {
    pub index: String,
    pub worktree: String,
}

/// discard를 되돌리는 데 필요한 것 (v0.24). @see docs/decisions.md#discard-되돌리기
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardUndo {
    /// discard한 경로. 스냅샷과 비교, 복원 모두 이 경로로 한정한다
    pub files: Vec<String>,
    /// staged 변경까지 버린 discard("all")면 인덱스도 되돌린다
    pub restore_index: bool,
    pub before: WorkSnapshot,
    pub after: WorkSnapshot,
}

/// 비교 결과와 파일 히스토리에 쓰는 커밋 요약 (v0.18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitSummary {
    pub sha: String,
    pub short_sha: String,
    pub subject: String,
    pub author: String,
    /// unix seconds
    pub timestamp: i64,
}

/// `get_file_history`의 한 항목. types.ts에서 `CommitSummary`를 확장하므로 펼쳐서 내보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHistoryEntry {
    #[serde(flatten)]
    pub commit: CommitSummary,
    pub author_email: String,
    /// 이 커밋 시점의 경로
    pub path: String,
    /// 이 커밋에서 rename됐으면 원래 경로
    pub old_path: Option<String>,
    pub status: FileStatus,
}

/// blame의 연속 구간. 같은 커밋이 이어지는 줄을 하나로 묶는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameHunk {
    pub sha: String,
    pub short_sha: String,
    pub author: String,
    pub author_email: String,
    /// unix seconds
    pub timestamp: i64,
    pub summary: String,
    /// 결과 파일 기준 시작 줄 (1부터)
    pub start_line: u32,
    pub line_count: u32,
    /// 아직 커밋되지 않은 줄(워킹트리 blame에서만)
    pub uncommitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameResult {
    /// 파일 내용을 줄 단위로 (줄바꿈 제외)
    pub lines: Vec<String>,
    pub hunks: Vec<BlameHunk>,
}

/// `compare_refs` 결과. 파일 목록은 세 점(`base...head`) diff다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareResult {
    pub base: String,
    pub head: String,
    /// 공통 조상. 관계없는 히스토리면 None
    pub merge_base: Option<String>,
    /// head에만 있는 커밋 (`base..head`), 최신이 먼저
    pub only_in_head: Vec<CommitSummary>,
    /// base에만 있는 커밋 (`head..base`), 최신이 먼저
    pub only_in_base: Vec<CommitSummary>,
    /// only_in_head가 limit에 걸려 잘렸으면 true
    pub only_in_head_truncated: bool,
    /// only_in_base가 limit에 걸려 잘렸으면 true
    pub only_in_base_truncated: bool,
    pub files: Vec<FileChange>,
}

/// 서브모듈 상태 (v0.19). types.ts `SubmoduleState`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SubmoduleState {
    /// .gitmodules에는 있지만 체크아웃이 없다 (`submodule status`의 '-')
    Uninitialized,
    /// 서브모듈 HEAD가 상위 레포 index에 기록된 커밋과 같다
    Ok,
    /// 서브모듈 HEAD가 기록된 커밋과 다르다 ('+')
    Moved,
    /// 상위 레포에서 gitlink가 충돌 중이다 ('U')
    Conflict,
}

/// `get_submodules`의 한 항목 (v0.19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleInfo {
    /// .gitmodules의 `submodule.<name>` 이름
    pub name: String,
    /// 상위 레포 기준 상대 경로
    pub path: String,
    pub url: Option<String>,
    pub branch: Option<String>,
    /// 상위 레포 index에 기록된 커밋. 충돌 중이거나 아직 add 전이면 None
    pub recorded_sha: Option<String>,
    /// 서브모듈 체크아웃의 HEAD. uninitialized면 None
    pub head_sha: Option<String>,
    pub state: SubmoduleState,
    /// 서브모듈 안에 커밋 안 한 변경(추적 파일 수정, untracked 포함)이 있는가
    pub dirty: bool,
}

/// `get_submodule_change`에서 old/new를 어디서 읽을지 (v0.19).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SubmoduleChangeSource {
    /// 그 커밋의 첫 부모 → 그 커밋
    Commit { sha: String },
    /// HEAD → index
    Staged,
    /// index → 서브모듈 체크아웃 HEAD
    Unstaged,
    /// compare_refs와 같은 기준(merge-base → head)
    Compare { base: String, head: String },
}

/// `get_submodule_change` 결과 (v0.19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleChange {
    pub path: String,
    /// None이면 그 쪽에 서브모듈이 없다(추가 또는 삭제)
    pub old_sha: Option<String>,
    pub new_sha: Option<String>,
    /// source가 unstaged일 때 서브모듈 안에 커밋 안 한 변경이 있는가. 그 외는 false
    pub dirty: bool,
    /// 서브모듈 저장소에서 두 커밋을 읽을 수 있는가. false면 ahead, behind는 비어 있다
    pub available: bool,
    /// old..new: 새로 들어온 커밋, 최신이 먼저
    pub ahead: Vec<CommitSummary>,
    /// new..old: 포인터가 되감기며 빠진 커밋, 최신이 먼저
    pub behind: Vec<CommitSummary>,
    pub ahead_truncated: bool,
    pub behind_truncated: bool,
}

/// `git_submodule_add` 인자 (v0.20).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSubmoduleOptions {
    /// 원격 URL 또는 상대 경로("../lib"). "-"로 시작하면 거절
    pub url: String,
    /// 상위 레포 기준 상대 경로
    pub path: String,
    /// `-b <branch>`. None이면 원격 기본 브랜치
    pub branch: Option<String>,
}

/// `get_commit_template` 결과.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitTemplate {
    pub text: String,
    /// 주석 줄 접두. 프론트가 템플릿에서 온 줄 중 이 접두로 시작하는 줄만 커밋 직전에 지운다
    pub comment_prefix: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ref_kind는_types_ts의_문자열로_직렬화된다() {
        assert_eq!(
            serde_json::to_string(&RefKind::LocalBranch).unwrap(),
            "\"localBranch\""
        );
        assert_eq!(
            serde_json::to_string(&RefKind::RemoteBranch).unwrap(),
            "\"remoteBranch\""
        );
        assert_eq!(serde_json::to_string(&RefKind::Tag).unwrap(), "\"tag\"");
    }

    #[test]
    fn file_status는_한글자_문자열로_직렬화된다() {
        let all = [
            (FileStatus::Added, "\"A\""),
            (FileStatus::Modified, "\"M\""),
            (FileStatus::Deleted, "\"D\""),
            (FileStatus::Renamed, "\"R\""),
            (FileStatus::Copied, "\"C\""),
            (FileStatus::TypeChanged, "\"T\""),
        ];
        for (status, expected) in all {
            assert_eq!(serde_json::to_string(&status).unwrap(), expected);
        }
    }

    #[test]
    fn wip_diff는_인코딩을_소문자로_보낸다() {
        let utf8 = WipDiff::from_bytes("한글\n".as_bytes().to_vec());
        assert_eq!(
            serde_json::to_string(&utf8).unwrap(),
            r#"{"text":"한글\n","encoding":"utf8"}"#
        );
        let latin1 = WipDiff::from_bytes(vec![b'a', 0xe9, 0xff]);
        assert_eq!(
            serde_json::to_string(&latin1).unwrap(),
            r#"{"text":"aéÿ","encoding":"latin1"}"#
        );
    }

    #[test]
    fn latin1은_모든_바이트가_왕복한다() {
        let bytes: Vec<u8> = (0..=255).collect();
        let diff = WipDiff::from_bytes(bytes.clone());
        assert_eq!(diff.encoding, DiffEncoding::Latin1);
        assert_eq!(diff.encoding.encode(diff.text).unwrap(), bytes);
    }

    #[test]
    fn latin1로_되돌릴_수_없는_글자는_err다() {
        assert!(DiffEncoding::Latin1.encode("한".to_string()).is_err());
        assert!(DiffEncoding::Latin1.encode("\u{100}".to_string()).is_err());
        assert!(DiffEncoding::parse("euc-kr").is_err());
        assert_eq!(DiffEncoding::parse("utf8").unwrap(), DiffEncoding::Utf8);
    }

    #[test]
    fn wip_info와_ref_entry는_camel_case_키를_쓴다() {
        let wip = WipInfo {
            changed_files: 7,
            staged_files: 4,
            untracked_files: 2,
            content_token: "0123abcd".into(),
        };
        assert_eq!(
            serde_json::to_string(&wip).unwrap(),
            r#"{"changedFiles":7,"stagedFiles":4,"untrackedFiles":2,"contentToken":"0123abcd"}"#
        );

        let entry = RefEntry {
            name: "origin/main".into(),
            kind: RefKind::RemoteBranch,
            sha: "abc".into(),
            is_head: false,
        };
        assert_eq!(
            serde_json::to_string(&entry).unwrap(),
            r#"{"name":"origin/main","kind":"remoteBranch","sha":"abc","isHead":false}"#
        );
    }

    #[test]
    fn search_match와_repo_state는_camel_case_키를_쓴다() {
        let hit = SearchMatch {
            sha: "abc".into(),
            index: 42,
        };
        assert_eq!(
            serde_json::to_string(&hit).unwrap(),
            r#"{"sha":"abc","index":42}"#
        );

        let state = RepoState {
            graph_token: "deadbeef".into(),
            wip: Some(WipInfo {
                changed_files: 2,
                staged_files: 1,
                untracked_files: 0,
                content_token: "t".into(),
            }),
        };
        assert_eq!(
            serde_json::to_string(&state).unwrap(),
            r#"{"graphToken":"deadbeef","wip":{"changedFiles":2,"stagedFiles":1,"untrackedFiles":0,"contentToken":"t"}}"#
        );

        let clean = RepoState {
            graph_token: "deadbeef".into(),
            wip: None,
        };
        assert_eq!(
            serde_json::to_string(&clean).unwrap(),
            r#"{"graphToken":"deadbeef","wip":null}"#
        );
    }

    #[test]
    fn stash_info는_camel_case_키를_쓴다() {
        let stash = StashInfo {
            sha: "3505d9ec".into(),
            short_sha: "3505d9ec".into(),
            message: "WIP on main: cbbb765 base".into(),
            base_sha: "cbbb765".into(),
            timestamp: 1788225688,
        };
        let json = serde_json::to_value(&stash).unwrap();
        for key in ["sha", "shortSha", "message", "baseSha", "timestamp"] {
            assert!(json.get(key).is_some(), "{key} 키가 없다");
        }
    }

    #[test]
    fn short_sha는_10자리다() {
        assert_eq!(
            short_sha("ff362da2fa5b5d45b1b53354e085b920039aa4d8"),
            "ff362da2fa"
        );
        assert_eq!(short_sha("abc"), "abc", "짧으면 그대로 둔다");
    }

    #[test]
    fn edge는_camel_case_키로_직렬화된다() {
        let edge = Edge {
            from_lane: 1,
            to_lane: 2,
            color: 3,
            child_row: 4,
            parent_row: -1,
        };
        assert_eq!(
            serde_json::to_string(&edge).unwrap(),
            r#"{"fromLane":1,"toLane":2,"color":3,"childRow":4,"parentRow":-1}"#
        );
    }

    #[test]
    fn file_change의_old_path는_null로_직렬화된다() {
        let change = FileChange {
            path: "a.txt".into(),
            old_path: None,
            status: FileStatus::Modified,
            additions: 1,
            deletions: 2,
            submodule: false,
        };
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"path":"a.txt","oldPath":null,"status":"M","additions":1,"deletions":2}"#
        );
    }

    #[test]
    fn repo_info와_graph_data는_camel_case_키를_쓴다() {
        let info = RepoInfo {
            path: "/tmp/r".into(),
            name: "r".into(),
            head_branch: "main".into(),
            head_sha: "abc".into(),
        };
        let json = serde_json::to_value(&info).unwrap();
        for key in ["path", "name", "headBranch", "headSha"] {
            assert!(json.get(key).is_some(), "{key} 키가 없다");
        }

        let data = GraphData {
            rows: vec![],
            total_loaded: 0,
            has_more: false,
            lane_count: 1,
            wip: None,
            graph_token: "0".into(),
            stashes: vec![],
        };
        let json = serde_json::to_value(&data).unwrap();
        for key in [
            "rows",
            "totalLoaded",
            "hasMore",
            "laneCount",
            "wip",
            "graphToken",
            "stashes",
        ] {
            assert!(json.get(key).is_some(), "{key} 키가 없다");
        }
        assert!(json.get("wip").unwrap().is_null(), "깨끗하면 null이다");
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    /// 필드 이름 하나가 어긋나면 프론트에서 `undefined`가 되고, 그건 런타임에야 드러난다.
    /// serde 속성은 컴파일러가 검사하지 않으므로 직렬화 결과를 직접 본다.
    #[test]
    fn op_result가_camel_case로_나간다() {
        let json = serde_json::to_value(OpResult {
            ok: false,
            stdout: String::new(),
            stderr: "Permission denied (publickey).".to_string(),
            conflicts: vec!["a.txt".to_string()],
            command: vec!["push".to_string(), "origin".to_string()],
            needs_auth: true,
            denied_account: Some("someone".to_string()),
        })
        .unwrap();

        assert_eq!(json["ok"], false);
        assert_eq!(json["needsAuth"], true);
        assert_eq!(json["deniedAccount"], "someone");
        assert_eq!(json["command"][0], "push");
        assert_eq!(json["conflicts"][0], "a.txt");
        assert!(json.get("needs_auth").is_none(), "snake_case가 새어 나갔다");
    }

    #[test]
    fn sync_state의_pending이_계약대로_직렬화된다() {
        let json = serde_json::to_value(SyncState {
            branch: None,
            upstream: Some("origin/main".to_string()),
            ahead: 3,
            behind: 1,
            stash_count: 2,
            pending: Some(PendingOp {
                kind: PendingKind::CherryPick,
                progress: Some("3/12".to_string()),
                conflict_count: 1,
                detail: None,
            }),
        })
        .unwrap();

        assert_eq!(json["branch"], serde_json::Value::Null);
        assert_eq!(json["stashCount"], 2);
        // PendingKind는 프론트가 그대로 git_pending_action에 되돌려 보낸다
        assert_eq!(json["pending"]["kind"], "cherryPick");
        assert_eq!(json["pending"]["progress"], "3/12");
        assert_eq!(json["pending"]["conflictCount"], 1);
        assert_eq!(json["pending"]["detail"], serde_json::Value::Null);
    }

    #[test]
    fn 모든_pending_kind_이름이_계약과_같다() {
        let names: Vec<String> = [
            PendingKind::Merge,
            PendingKind::Rebase,
            PendingKind::CherryPick,
            PendingKind::Revert,
        ]
        .iter()
        .map(|kind| {
            serde_json::to_value(kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
        assert_eq!(names, ["merge", "rebase", "cherryPick", "revert"]);
    }

    #[test]
    fn 모든_conflict_kind_이름이_계약과_같다() {
        let names: Vec<String> = [
            ConflictKind::BothModified,
            ConflictKind::BothAdded,
            ConflictKind::DeletedByUs,
            ConflictKind::DeletedByThem,
            ConflictKind::BothDeleted,
        ]
        .iter()
        .map(|kind| {
            serde_json::to_value(kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
        assert_eq!(
            names,
            [
                "bothModified",
                "bothAdded",
                "deletedByUs",
                "deletedByThem",
                "bothDeleted"
            ]
        );
    }

    #[test]
    fn remote와_worktree도_camel_case로_나간다() {
        let json = serde_json::to_value(RemoteInfo {
            name: "origin".to_string(),
            fetch_url: "https://example.com/a.git".to_string(),
            push_url: "https://example.com/a.git".to_string(),
        })
        .unwrap();
        assert_eq!(json["fetchUrl"], "https://example.com/a.git");
        assert_eq!(json["pushUrl"], "https://example.com/a.git");

        let json = serde_json::to_value(WorktreeInfo {
            path: "/repo".to_string(),
            branch: Some("main".to_string()),
            head: "abc".to_string(),
            is_main: true,
            is_prunable: false,
            is_locked: false,
        })
        .unwrap();
        assert_eq!(json["isMain"], true);
        assert_eq!(json["isPrunable"], false);

        let json = serde_json::to_value(ConflictFile {
            path: "a.txt".to_string(),
            kind: ConflictKind::BothModified,
            has_markers: true,
        })
        .unwrap();
        assert_eq!(json["hasMarkers"], true);
    }

    /// tauri가 command 인자를 camelCase로 받으므로 구조체 인자도 같은 표기로 들어온다.
    #[test]
    fn commit_options를_camel_case_json에서_읽는다() {
        let options: CommitOptions = serde_json::from_str(
            r#"{"message":"제목","amend":true,"signoff":false,
                "gpgSign":true,"allowEmpty":false,"stageAll":true}"#,
        )
        .unwrap();

        assert_eq!(options.message, "제목");
        assert!(options.amend);
        assert!(options.gpg_sign);
        assert!(options.stage_all);
        assert!(!options.allow_empty);

        // snake_case로 오면 거부해야 한다. 조용히 기본값이 되면 GPG 서명이 사라진다.
        assert!(serde_json::from_str::<CommitOptions>(
            r#"{"message":"x","amend":false,"signoff":false,
                "gpg_sign":true,"allow_empty":false,"stage_all":false}"#
        )
        .is_err());
    }

    #[test]
    fn rebase_step은_subject와_message가_없어도_읽힌다() {
        let step: RebaseStep = serde_json::from_str(r#"{"sha":"abc","action":"pick"}"#).unwrap();
        assert_eq!(step.sha, "abc");
        assert_eq!(step.subject, "");
        assert_eq!(step.message, None);

        let step: RebaseStep = serde_json::from_str(
            r#"{"sha":"abc","action":"reword","subject":"원래 제목","message":"새 제목"}"#,
        )
        .unwrap();
        assert_eq!(step.message.as_deref(), Some("새 제목"));
    }
}
