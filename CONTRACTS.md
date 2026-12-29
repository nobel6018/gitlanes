# GitLanes 접점 계약

> 병렬 개발 패키지 간 인터페이스 계약. 이 문서와 `src/types.ts`, `src/constants.ts`는 동결(frozen)이며 감독만 수정한다.

## 패키지와 소유권

| 패키지 | 소유 파일/디렉토리 | 완료 기준 |
|---|---|---|
| rust-core | `src-tauri/**` 전체 | `cargo test` + `cargo check` 통과 |
| ui-graph | `src/graph/**` | `npm run build` 통과 |
| ui-shell | `src/App.tsx`, `src/main.tsx`, `src/shell/**`, `src/theme.css`, `index.html` | `npm run build` 통과 |

- 동결 파일(누구도 수정 금지): `src/types.ts`, `src/constants.ts`, `package.json`, `package-lock.json`, `CONTRACTS.md`
- 새 npm 의존성이 필요하면 설치하지 말고 보고만 한다. 현재 설치된 것: react 19, @tauri-apps/api v2, @tauri-apps/plugin-opener, @tauri-apps/plugin-dialog, typescript, vite

## Tauri Commands (rust-core 구현, ui-shell 호출)

인자 이름은 JS에서 camelCase로 전달된다 (Tauri 2 기본 변환).

```
open_repo(path: string) -> RepoInfo            // 실패 시 Err(String): 사람이 읽을 한국어/영어 오류 메시지
load_graph(path: string, limit: number) -> GraphData
get_commit_details(path: string, sha: string) -> CommitDetails
get_file_diff(path: string, sha: string, file: string, oldFile: string | null) -> string
    // unified diff 원문. oldFile은 rename/copy일 때 FileChange.oldPath 전달
get_startup_repo() -> string | null
    // CLI 첫 위치 인자 또는 GITLANES_REPO 환경변수. ui-shell이 마운트 시 자동 오픈에 사용
list_refs(path: string) -> RefEntry[]
    // 사이드바용 전체 refs. 로드된 커밋 범위와 무관하게 모든 브랜치/태그
```

## v0.3 확장 (skip 페이징, 스태시, diff 가상화)

- `load_graph(path, limit, skip)`: 레이아웃은 항상 처음부터 limit까지 계산하되 **rows는 [skip, limit) 구간만 직렬화**해 반환한다. totalLoaded/hasMore/laneCount/wip/graphToken/stashes는 전체 기준. skip=0이 전체 로드
- 프론트 페이징 흐름: 더 보기 시 `skip=현재 rows 길이, limit=skip+COMMITS_PER_PAGE`로 호출해 **append**. 응답의 graphToken이 보관값과 다르면 append하지 않고 skip=0 전체 리로드
- `GraphData.stashes`: rust-core가 `git stash list`에서 채움 (없으면 빈 배열)
- GraphView 스태시 렌더: baseSha 행 **바로 위**에 의사 행 삽입 (WIP와 같은 display-index 방식, 삽입이 여러 개일 수 있으니 일반화). GRAPH에는 base 레인 위치에 점선 다이아몬드(또는 대시 링) + base 점까지 점선 엣지, MESSAGE는 fg-2 이탤릭 `≡ <message>`, SHA/DATE 표시. **클릭 가능**: onSelect(stash.sha) → 상세 패널이 기존 get_commit_details로 동작. baseSha가 로드 범위 밖이면 그 스태시는 표시하지 않음. WIP와 같은 커밋 위에 겹치면 WIP가 더 위
- DiffView(ui-shell): 줄 수 1,000 초과 diff는 가상 스크롤로 렌더 (고정 줄 높이, 보이는 범위 ±30줄만 DOM)

## v0.5 확장 (전체 검색, 자동 새로고침, 컬럼 리사이즈)

```
search_commits(path: string, query: string, limit: number) -> SearchMatch[]
    // subject/author명/sha prefix 대소문자 무시 부분일치. topo 순서 index 포함, 최대 500개
get_repo_state(path: string) -> RepoState
    // refs 지문 + wip 요약만 계산하는 경량 폴링용 (log 파싱 없음)
```

- 검색 흐름(ui-shell): 로컬 rows 매치는 기존대로 즉시. Enter로 마지막 로컬 매치를 넘어가는데 hasMore면 `search_commits` 호출 → 다음 매치의 index를 받아 limit을 index+1 이상으로 append 확장 후 점프. 전체에도 없으면 카운터를 "N/N (all)"로 표시
- 자동 새로고침(ui-shell): 창이 포커스/가시 상태일 때만 5초마다 `get_repo_state` 폴링. graphToken 또는 wip이 보관값과 다르면 load_graph(skip=0, 현재 깊이 유지) + list_refs 재로드. 로딩 중에는 폴링 스킵
- 컬럼 리사이즈(ui-graph): 헤더 경계 드래그로 BRANCH/AUTHOR/SHA/DATE 폭 조절(MESSAGE는 flex 유지), 최소 폭 60px, localStorage `gitlanes.columns`에 저장, 더블클릭으로 기본값 복원
- 색 배정(rust-core): 새 레인에 색을 줄 때 좌우 인접 활성 레인의 색과 겹치지 않는 후보를 우선 선택 (풀이 바닥나면 기존 규칙대로). Edge.color/CommitRow.color 의미는 불변
- `GraphViewProps`에 옵션 prop 추가: `onRowDoubleClick?: (sha: string) => void` — 커밋/스태시 행 더블클릭 시 호출 (의사 행 WIP 제외). ui-shell은 이걸로 sha 복사를 연결

## v0.7 확장 (레포 탭, 경로 강조, 컨텍스트 메뉴)

```
get_remote_url(path: string) -> string | null
    // origin remote의 웹 URL로 정규화: git@github.com:a/b.git → https://github.com/a/b
    // https URL은 .git 접미사만 제거. origin이 없으면 첫 remote, 그것도 없으면 null
```

- `GraphViewProps`에 옵션 prop 추가:
  ```ts
  /** 커밋/스태시 행 우클릭. 브라우저 기본 메뉴는 GraphView가 preventDefault */
  onRowContextMenu?: (sha: string, clientX: number, clientY: number) => void;
  ```
- 경로 강조(ui-graph 내부): selectedSha가 있으면 그 커밋의 조상 전체(부모 재귀)와 자손 전체(자식 역추적)를 계산해, 집합 밖의 행 텍스트/점/엣지를 35% 불투명도로 dim. 선택 해제 시 원상복구. 계산은 rows의 parents로 클라이언트에서 (로드 범위 내 한정)
- **Edge 링크 귀속(v0.7에서 추가)**: `Edge`에 `childRow`/`parentRow`(전역 topo 행 인덱스, 부모 미로드 시 -1)가 실린다. rust-core가 레인 상태에서 각 선분의 소속 링크를 기록해 채운다. 엣지 강조 판정은 `childRow ∈ 집합 && (parentRow === -1 ? childRow ∈ 집합 : parentRow ∈ 집합)` — band 양끝 행 기준 판정은 폐기
- 알려진 한계: append 확장 후 이전 페이지 행들의 `parentRow: -1`은 갱신되지 않는다 (경계를 넘는 링크의 강조가 자식 기준으로만 판정됨). 시각적 오차가 작고, 자동 새로고침의 skip=0 전체 리로드에서 자연히 해소된다
- 레포 탭(ui-shell): 툴바 위에 GitKraken식 탭 바. 탭마다 독립된 레포/그래프/선택/검색 상태, + 버튼으로 새 탭(웰컴 화면), 탭 close, 마지막 탭 close는 웰컴으로. 자동 새로고침 폴링은 활성 탭만. localStorage `gitlanes.tabs`에 열린 레포 경로와 활성 인덱스 저장, 시작 시 복원 (startup repo 인자가 있으면 그걸 새 탭으로)
- 컨텍스트 메뉴(ui-shell): 항목 = Copy sha, Copy message, Open on GitHub/Remote(get_remote_url 있을 때만, `<url>/commit/<sha>` 새 브라우저 — @tauri-apps/plugin-opener), 클릭 밖/Esc로 닫힘

## v0.10 확장 (네이티브 메뉴 단축키, Open Repository 버튼 제거)

- rust-core가 Tauri 네이티브 앱 메뉴를 커스터마이즈한다. File 메뉴에 다음 항목을 넣고, 각 항목은 웹뷰 전역 이벤트를 emit한다 (macOS는 Cmd, Windows/Linux는 Ctrl — `CmdOrCtrl` accelerator):
  | 메뉴 항목 | 단축키 | emit 이벤트 |
  |---|---|---|
  | New Tab | CmdOrCtrl+T | `menu:new-tab` |
  | Open Repository… | CmdOrCtrl+O | `menu:open-repo` |
  | Close Tab | CmdOrCtrl+W | `menu:close-tab` |
  | Refresh | CmdOrCtrl+R | `menu:refresh` |
  - macOS 기본 Close Window(⌘W 선점)는 ⇧⌘W로 옮기고, 나머지 기본 메뉴(App/Edit(복사·붙여넣기 유지)/Window)는 보존한다
  - payload 없음. 이벤트는 프론트가 `@tauri-apps/api/event`의 listen으로 수신
- ui-shell 동작: `menu:new-tab` → 새 탭(웰컴), `menu:open-repo` → 새 탭 생성 후 즉시 폴더 다이얼로그(이미 웰컴 탭이 활성인 경우 그 탭에서), `menu:close-tab` → 활성 탭 닫기(마지막 탭이면 웰컴 탭 하나 남김), `menu:refresh` → 활성 탭 새로고침
- 툴바의 Open Repository 버튼은 제거한다. 레포 열기는 + 새 탭/⌘O/웰컴 화면 경유로만 (활성 레포 탭을 덮어쓰는 경로 제거). 웰컴 화면의 Open 버튼과 최근 목록은 유지
- 하네스(브라우저)에서는 Tauri 이벤트가 없으므로 ⌘T/⌘R keydown 폴백을 __TAURI_INTERNALS__ 부재 시에만 등록 (⌘W는 브라우저가 선점하므로 폴백 없음)

## v0.2 확장 (WIP 행, 스크롤 타깃, 키보드)

- `GraphData.wip: WipInfo | null`: rust-core가 `git status --porcelain -z` 1회로 채운다. 깨끗하면 null
- GraphView는 wip이 있으면 **HEAD 커밋 행 바로 위에 WIP 의사 행을 삽입**해 렌더한다:
  - MESSAGE: `// WIP — N changed files (M staged)` 스타일, fg-2 이탤릭
  - GRAPH: HEAD 레인 위치에 점선 테두리 링(채움 없음), HEAD 점까지 같은 레인 색 점선 수직 엣지
  - WIP 삽입으로 그 지점 아래 행들의 y가 ROW_HEIGHT만큼 밀린다. 원래 band(headIdx-1, headIdx)의 엣지는 두 행 높이에 걸쳐 그린다
  - WIP 행은 클릭 불가(선택/상세 없음), 가상 스크롤 인덱스 계산에 포함
- `GraphViewProps`에 추가:
  ```ts
  /** nonce가 바뀔 때마다 해당 sha 행을 뷰포트 중앙으로 스크롤. 목록에 없으면 무시 */
  scrollTarget: { sha: string; nonce: number } | null;
  ```
- 키보드: GraphView 스크롤 컨테이너 포커스 시 ↑/↓로 선택을 이전/다음 행으로 이동(onSelect 호출)하고 해당 행이 보이도록 스크롤. WIP 행은 건너뜀

- 모든 응답 타입은 `src/types.ts`와 1:1 일치 (`#[serde(rename_all = "camelCase")]`)
- `load_graph`는 `git log --branches --remotes --tags HEAD --topo-order` 기준. limit개 초과 시 잘라내고 `hasMore: true`
- 레인 배치와 색상 배정(레인 종료 시 색 재활용)은 rust-core 책임. `CommitRow.edges`는 "해당 row와 다음 row 사이 구간의 모든 선분(통과 수직선 포함)"으로 계산해 내려준다. 프론트는 계산 없이 그리기만 한다
- dialog 플러그인은 rust-core가 `tauri-plugin-dialog`를 등록하고 capabilities에 `dialog:default`를 추가한다. ui-shell은 `@tauri-apps/plugin-dialog`의 `open({ directory: true })`를 그냥 호출하면 된다

## GraphView 컴포넌트 (ui-graph 구현, ui-shell 사용)

`src/graph/index.ts`가 다음을 export 한다.

```tsx
export interface GraphViewProps {
  data: GraphData;
  selectedSha: string | null;
  onSelect: (sha: string) => void;
  /** hasMore이고 스크롤이 바닥 근처면 호출 */
  onLoadMore: () => void;
  loading: boolean;
  showTags: boolean;
}
export function GraphView(props: GraphViewProps): JSX.Element;
```

- GraphView는 커밋 테이블 전체를 렌더링한다. 컬럼 구성(GitKraken과 동일):
  `BRANCH / TAG` | `GRAPH` | `MESSAGE` | `AUTHOR` | `SHA(short)` | `DATE`
- BRANCH/TAG 컬럼: refs pill을 그래프 밖 별도 컬럼에 표시 (GitKraken 방식). `showTags=false`면 tag pill 숨김
- GRAPH 컬럼: canvas에 곡선 엣지 + 커밋 점. 색은 `LANE_COLORS[color]`
- 행 높이 `ROW_HEIGHT` 고정, 가상 스크롤 필수 (5만 행에서 60fps 목표)
- 선택 행 하이라이트 배경: `var(--color-select)` (앰버를 바탕에 16% 섞은 값, 한쪽 띠 없음)
- 텍스트/배경 색은 아래 CSS 변수만 사용

## CSS 변수 (ui-shell이 src/theme.css에 정의, 모두가 참조)

v0.23(Hallmark Console 리스타일)부터 값의 출처는 `src/tokens.css`입니다.
아래 계약 이름은 그대로 유지하고, 값은 tokens.css의 OKLCH 토큰을 가리키는 별칭입니다.
새 코드는 계약 이름 또는 `--color-*` 토큰을 쓰고, 색 리터럴을 쓰지 않습니다.

```css
:root {
  --bg-window: var(--color-paper-2);
  --bg-titlebar: var(--color-paper-3);
  --bg-toolbar: var(--color-paper-2);
  --bg-content: var(--color-paper);    /* 그래프/리스트 영역 */
  --bg-panel: var(--color-paper-2);    /* 상세 패널, 팝업 */
  --border-0: var(--color-paper-3);
  --border-1: var(--color-rule);
  --fg-1: var(--color-ink-2);          /* 본문 */
  --fg-2: var(--color-muted);          /* 보조(날짜, sha) */
  --accent: var(--color-accent);       /* 앰버: 주 버튼, 포커스, 현재 항목 */
  --link: var(--color-cool);
  --added: var(--color-ok);
  --deleted: var(--color-bad);
  --modified: var(--color-changed);
}
```

- 계약 변수 값이 `oklch()`이므로 JS에서 읽어 canvas 밖으로 넘길 때(xterm 등)는 sRGB로 바꿔야 합니다. `src/shell/Terminal.tsx`의 `toSrgbHex` 참고. canvas `fillStyle`에는 그대로 넣어도 됩니다
- 폰트: UI는 Host Grotesk, sha/diff/날짜는 Atkinson Hyperlegible Mono (`src/assets/fonts`에 번들, 한글은 Apple SD Gothic Neo 대체). 기본 13px. 터미널은 시스템 monospace 유지
- 첫 렌더는 `src/fonts.ts`의 `whenFontsReady()` 뒤에 합니다. RefPills가 canvas로 pill 폭을 재고 캐시하기 때문입니다

## 앱 레이아웃 (ui-shell)

- 상단 툴바: 레포 이름 + 현재 브랜치, "Open Repository" 버튼, tag 표시 토글
- 미오픈 상태: 웰컴 화면 (Open 버튼 + 최근 레포 목록, `RECENT_REPOS_KEY` localStorage)
- 오픈 상태: 좌측(넓게) GraphView, 우측 커밋 상세 패널 (GitKraken 배치). 커밋 미선택 시 패널 숨김/빈 상태
- 상세 패널: subject/body, author/committer, parents(short sha), 파일 변경 목록(status 뱃지 + additions/deletions), 파일 클릭 시 unified diff 표시(get_file_diff)
- 오류는 토스트 또는 인라인 메시지로 표시 (open 실패 등)

## v0.11 확장 (UX 라운드: 탭·창, 키보드, 탐색·검색, 큰 기능)

### 이번 라운드 소유권 (6개 에이전트 병렬)

| 에이전트 | 소유 | 비고 |
|---|---|---|
| rust-core | `src-tauri/**` | 메뉴, 플러그인, 새 command |
| ui-graph | `src/graph/**` | GraphView 키보드/하이라이트/날짜 모드 |
| ui-shell | `src/App.tsx`, `src/shell/RepoWorkspace.tsx`, `src/shell/Toolbar.tsx`, `src/shell/api.ts`, `src/shell/shell.css`, `src/shell/devApp.tsx`, `src/shell/SearchBox.tsx`, `src/shell/WelcomeScreen.tsx` | **통합 허브**. 다른 UI 에이전트의 컴포넌트를 import해 배선 |
| ui-tabs | `src/shell/TabBar.tsx`, `src/shell/TabContextMenu.tsx`(신규), `src/shell/tabs.css`(신규) | 탭 UI 전담 |
| ui-sidebar | `src/shell/BranchSidebar.tsx`, `src/shell/SidebarContextMenu.tsx`(신규), `src/shell/sidebar.css`(신규) | 사이드바 전담 |
| ui-panels | `src/shell/CommitDetailPanel.tsx`, `src/shell/FileRow.tsx`, `src/shell/FileTree.tsx`, `src/shell/DiffView.tsx`, `src/shell/ShortcutsOverlay.tsx`(신규), `src/shell/QuickSwitcher.tsx`(신규), `src/shell/FilterResults.tsx`(신규), `src/shell/useDropZone.ts`(신규), `src/shell/panels.css`(신규) | 자족적 컴포넌트. props만으로 동작, App 상태 직접 접근 금지 |

- 새 컴포넌트의 스타일은 각자 CSS 파일(tabs.css/sidebar.css/panels.css)에 두고 컴포넌트에서 import. `shell.css`는 ui-shell만 수정. TabBar/BranchSidebar의 기존 스타일이 shell.css에 있으면 각자 CSS로 **옮기지 말고** 추가분만 새 파일에 쓴다 (shell.css의 기존 규칙과 충돌하는 것은 클래스명을 새로 붙여 회피)
- ui-shell은 아래 인터페이스를 믿고 배선한다. 다른 에이전트는 인터페이스를 정확히 이 형태로 export한다

### rust-core 추가

```
reveal_path(path: string) -> ()          // Finder/Explorer/파일관리자에서 항목 표시 (macOS: open -R)
open_in_terminal(path: string) -> ()     // 기본 터미널을 해당 디렉토리로 (macOS: open -a Terminal, Win: wt/cmd, Linux: x-terminal-emulator)
set_recent_repos(paths: string[]) -> ()  // File > Open Recent 서브메뉴 재구성 (최대 10개, 파일명만 라벨, 마지막에 구분선 + Clear Menu)
```
- 새 메뉴 이벤트: `menu:open-recent` (payload: string 경로), `menu:clear-recent` (payload 없음), `menu:toggle-sidebar`, `menu:zoom-in`, `menu:zoom-out`, `menu:zoom-reset`, `menu:shortcuts`
- View 메뉴 신설: Toggle Sidebar(CmdOrCtrl+B), 구분선, Zoom In(CmdOrCtrl+=), Zoom Out(CmdOrCtrl+-), Actual Size(CmdOrCtrl+0). Help 메뉴: Keyboard Shortcuts(CmdOrCtrl+/)
- **Shift+알파벳 조합은 네이티브 메뉴에 넣지 않는다** (muda 버그). ⌘⇧T/⌘⇧H/⌘⇧C/⌘⇧F는 웹뷰 keydown 담당
- 플러그인: `tauri-plugin-window-state`(창 크기·위치 복원) 등록 + capability. 웹뷰 줌: capability에 `core:webview:allow-set-webview-zoom` 추가 (프론트가 `getCurrentWebview().setZoom()` 호출)
- 드래그&드롭: 창 `dragDropEnabled` 유지(기본 true). 프론트가 `getCurrentWebview().onDragDropEvent` 사용. 필요한 capability(`core:webview:allow-internal-on-drop` 등 실제 식별자는 확인) 추가

### GraphView props 추가 (ui-graph)

```ts
/** 검색어. 있으면 MESSAGE/AUTHOR/SHA 셀에서 대소문자 무시 매치 구간을 <mark>로 강조 */
highlightQuery?: string;
/** 날짜 표시 모드. 기본 "absolute" */
dateMode?: "absolute" | "relative";
/** DATE 헤더 클릭 시 호출 (ui-shell이 토글·저장) */
onToggleDateMode?: () => void;
```
- 키보드 확장(스크롤 컨테이너 포커스 시): Home/⌘↑ 첫 커밋 선택+스크롤, End/⌘↓ 마지막, PageUp/PageDown 한 화면(뷰포트 행 수 - 1)만큼 선택 이동. 기존 ↑↓ 유지
- 상대 시간 포맷: "just now", "5m ago", "3h ago", "2d ago", "3w ago", 그 이상은 절대 날짜. 1분 주기로 갱신 불필요(정적)

### TabBar props (ui-tabs)

기존 props 유지 + 추가:
```ts
onReorder: (fromIndex: number, toIndex: number) => void;   // 드래그 재정렬 결과
onCloseOthers: (id: number) => void;   // TabInfo.id는 number
onCloseToRight: (id: number) => void;
onCopyPath: (id: number) => void;
onRevealInFinder: (id: number) => void;
onNewTab: () => void;                                       // 빈 영역 더블클릭 (기존 + 버튼과 동일 콜백)
```
- 드래그: HTML5 DnD 대신 pointer 이벤트(pointer capture)로 구현, 드래그 중 고스트/삽입 위치 표시, 드롭 시 onReorder 1회 호출. 탭 클릭(활성화)과 드래그 시작을 이동 거리 4px로 구분
- 우클릭 메뉴(TabContextMenu): Close, Close Others, Close Tabs to the Right, 구분선, Copy Path, Reveal in Finder. 빈 탭(path 없음)이면 Copy Path/Reveal 비활성. 바깥 클릭/Esc 닫힘
- 가운데 클릭 닫기 유지

### BranchSidebar props (ui-sidebar)

기존 props 유지 + 추가:
```ts
onCopyRefName: (name: string) => void;
onOpenRefOnRemote?: (ref: RefEntry) => void;   // remoteUrl이 있을 때만 전달됨 (없으면 undefined → 메뉴 항목 숨김)
```
- 상단 필터 입력창: placeholder "Filter branches", 대소문자 무시 부분일치로 LOCAL/REMOTE/TAGS 모두 필터, 매치 없는 섹션은 접지 말고 "No matches" 한 줄. 입력 시 매치 문자열 <mark> 강조. Esc로 클리어. 외부에서 포커스할 수 있게 `filterInputRef?: RefObject<HTMLInputElement | null>` prop (ui-shell이 ⌘⇧F 대신 **⌘⌥F**로 포커스 — Shift 회피)
- 우클릭 메뉴(SidebarContextMenu): Copy Name, Open on Remote(있을 때), Jump to Commit(기존 클릭 동작과 동일)

### ui-panels 컴포넌트

```ts
// ShortcutsOverlay: 단축키 치트시트. open=false면 null 렌더
export function ShortcutsOverlay(props: { open: boolean; onClose: () => void; platform: "mac" | "other" }): JSX.Element | null;
// 표시 목록은 컴포넌트 내부 상수 (이 계약의 최종 단축키 표 참고). ⌘/Ctrl 표기를 platform으로 분기

// QuickSwitcher (⌘P): refs를 퍼지 매치로 필터, ↑↓ 이동, Enter 선택, Esc 닫기
export function QuickSwitcher(props: { open: boolean; refs: RefEntry[]; onSelect: (ref: RefEntry) => void; onClose: () => void }): JSX.Element | null;
// 매치 점수: 접두 > 경로 세그먼트 시작 > 부분. 최근 선택 5개 상단 고정(localStorage gitlanes.quickswitch.recent)

// FilterResults (검색 필터 모드): 매치 커밋만 평면 목록. 그래프 없이 MESSAGE/AUTHOR/DATE, 클릭 시 onSelect
export function FilterResults(props: { rows: CommitRow[]; query: string; selectedSha: string | null; onSelect: (sha: string) => void; total: number; hasMore: boolean; onLoadMore: () => void }): JSX.Element;
// rows는 ui-shell이 이미 필터링해 전달. 가상 스크롤(행 30px). 매치 구간 <mark>

// useDropZone: 폴더 드래그&드롭. Tauri onDragDropEvent 구독, 브라우저(하네스)에서는 HTML5 dragover/drop 폴백
export function useDropZone(onDropPaths: (paths: string[]) => void): { isOver: boolean };
// 디렉토리가 아닌 파일이 떨어지면 부모 디렉토리로 정규화는 ui-shell(open_repo가 --show-toplevel로 해석)

// CommitDetailPanel 키보드: 파일 목록 포커스 시 ↑↓ 이동, Enter/→ diff 열기, ←/Backspace 목록 복귀. 포커스 가능 요소로 만들고 focus ring 표시
```

### ui-shell 배선과 단축키 (최종 표)

| 키 | 동작 | 처리 위치 |
|---|---|---|
| ⌘T / ⌘W / ⌘O / ⌘R | 새 탭 / 탭 닫기 / 레포 열기 / 새로고침 | 네이티브 메뉴 (기존) |
| ⌘1~8 / ⌘9 | 탭 이동 / 마지막 탭 | 네이티브 (기존) |
| ⌘⇧[ / ⌘⇧] , ⌥⌘← / → , Ctrl+Tab / Ctrl+⇧Tab | 탭 순환 | 웹뷰 keydown (Ctrl+Tab 추가) / 네이티브 |
| ⌘⇧T | 마지막으로 닫은 탭 복원 (스택, 세션 메모리, 최대 10) | 웹뷰 keydown |
| ⌘B | 사이드바 토글 | 네이티브 View 메뉴 → `menu:toggle-sidebar` |
| ⌘= / ⌘- / ⌘0 | 줌 인/아웃/초기화 (0.8~1.6, 0.1 단계, localStorage `gitlanes.zoom`, 시작 시 적용) | 네이티브 → `menu:zoom-*` → `getCurrentWebview().setZoom()` |
| ⌘/ | 단축키 치트시트 | 네이티브 Help → `menu:shortcuts` |
| ⌘⇧H | Go to HEAD (선택+중앙 스크롤). 툴바에도 버튼 | 웹뷰 keydown |
| ⌘P | 퀵 스위처 | 웹뷰 keydown |
| ⌘F / ⌘⇧F | 검색 포커스 / 검색 필터 모드 토글 (SearchBox에 토글 버튼도) | 웹뷰 (기존) / 웹뷰 |
| ⌘⌥F | 사이드바 브랜치 필터 포커스 | 웹뷰 keydown |
| ⌘C / ⌘⇧C | 선택 커밋 sha 복사 / 메시지 복사 (텍스트 선택 없고 입력창 포커스 아닐 때만) | 웹뷰 keydown |
| Esc | 열린 오버레이 닫기 → 검색 클리어 → 선택 해제(상세 패널 닫힘) 순서로 하나만 | 웹뷰 keydown |
| Home/End/PageUp/PageDown/⌘↑/⌘↓ | 그래프 이동 | GraphView |
| 폴더 드롭 | 새 탭에서 열기 (이미 열려 있으면 활성화) | useDropZone → ui-shell |
| 탭 바 빈 영역 더블클릭 | 새 탭 | TabBar |
| DATE 헤더 클릭 | 절대/상대 토글 (localStorage `gitlanes.dateMode`) | GraphView → ui-shell |

- 검색 필터 모드: 켜면 GraphView 대신 FilterResults를 같은 자리에 렌더 (rows는 기존 로컬 매치 + 전체 검색 결과를 합쳐 ui-shell이 필터). 끄면 그래프 복귀, 선택은 유지
- 툴바 레포명 우클릭 메뉴: Copy Path, Reveal in Finder, Open in Terminal (ContextMenu 재사용). File 메뉴의 Open Recent는 `set_recent_repos`로 동기화(최근 목록 변경마다)
- 하네스(devApp): 새 command mock(reveal_path/open_in_terminal/set_recent_repos는 콘솔 로그), setZoom은 try/catch로 무시, 드롭은 HTML5 폴백 경로 사용
- 오버레이 공통 규약: 모달형 오버레이(ShortcutsOverlay, QuickSwitcher 등)의 백드롭 요소는 반드시 클래스 `ov-backdrop`을 가진다. 컨텍스트 메뉴 루트는 `role="menu"`. ui-shell의 Esc 단계 사전 판정이 이 두 선택자로 "열린 오버레이 있음"을 판정하므로 이름 변경 금지
- `CommitDetailPanel` 옵션 prop: `onDiffOpenChange?: (open: boolean) => void`, `closeDiffNonce?: number` (Esc 단계의 diff→목록 복귀용)

## v0.12 확장 (GitKraken 스타일 메인 영역 diff 뷰어)

### 구조 변경
- 파일 클릭 시 diff는 **오른쪽 상세 패널 안이 아니라 왼쪽 메인 영역(GraphView 자리)에 전체 폭으로** 렌더한다 (GitKraken 방식). 오른쪽 패널은 커밋 상세 + 파일 목록을 그대로 유지하고, 열린 파일 행을 accent로 강조한다
- 닫기(× 버튼, Esc, 다른 커밋 선택)면 그래프로 복귀. 다른 파일 클릭이면 뷰어 내용만 교체

### rust-core
```
get_file_content(path: string, sha: string, file: string) -> string   // git show <sha>:<file>, 바이너리면 Err("binary")
```

### ui-panels
- `CommitDetailPanel` props 추가: `onOpenFile?: (file: FileChange) => void`, `openFilePath?: string | null`. `onOpenFile`이 주어지면 인라인 diff를 열지 않고 콜백만 호출(기존 인라인 경로는 미제공 시 폴백으로 유지). `openFilePath`와 같은 경로의 행은 accent 배경 강조. 키보드 Enter/→도 onOpenFile 경유
- **파일 목록 크기 복원(GitKraken 수준)**: 행 28px, 파일명 13px, 디렉토리 fg-2 12.5px. status는 글자 뱃지 대신 아이콘: 수정 ✎(var(--modified)), 추가 +(var(--added)), 삭제 −(var(--deleted)), 이름변경 ⇢(fg-2). 상단 요약 "N modified · N added · N deleted" 한 줄(각 색상)
- 신규 `DiffPanel` (src/shell/DiffPanel.tsx, panels.css):
  ```ts
  export interface DiffPanelProps {
    file: FileChange;
    /** unified diff 원문 (get_file_diff). 로딩 중 null */
    diffText: string | null;
    /** 커밋 시점 파일 전문 (get_file_content). File View/split에서만 필요, 미로드 시 null */
    fileText: string | null;
    /** fileText가 필요할 때 셸에 요청 */
    onRequestFileText: () => void;
    loading: boolean;
    error: string | null;   // "binary" 등
    onClose: () => void;
  }
  export function DiffPanel(props: DiffPanelProps): JSX.Element;
  ```
  - 헤더: status 아이콘 + 디렉토리(fg-2)/파일명(fg-1) + 오른쬭 × (title withKbd("Close","Esc"))
  - 툴바(중앙): `File View | Diff View` 세그먼트, hunk 이전/다음 ↑↓ 버튼(현재 hunk n/N), `Unified | Split` 세그먼트, 줄바꿈 토글. 모드는 localStorage `gitlanes.diff`에 저장
  - Diff View(unified): 각 줄에 old/new 줄번호 두 열(fg-2, 고정폭), 접두 +/−, 추가/삭제 배경(var(--added)/var(--deleted) 15%, 행 전체 폭), hunk 헤더 `@@ -a,b +c,d @@` 행(var(--link) 계열, 상단 여백)
  - Split: 좌 old / 우 new 두 컬럼, 대응 줄 정렬, 빈 쪽은 해칭 배경
  - File View: 파일 전문(fileText) + diff hunk 정보로 추가/변경 줄을 배경 강조 (삭제 줄은 표시 안 함)
  - **문법 강조**: `highlight.js/lib/core`에 kotlin, java, typescript, javascript, rust, json, yaml, markdown, css, scss, xml(html), bash, python, go, sql, swift, ruby, php, c, cpp, csharp, toml(ini) 등록. 확장자→언어 매핑. 가상 스크롤 유지: 파일 전체를 1회 하이라이트해 줄 단위 HTML 배열로 나눈 뒤(열린 span은 줄 경계에서 닫고 다음 줄에서 다시 열기) 보이는 줄만 렌더. 5,000줄 이상은 하이라이트 생략(plain)
  - 가상 스크롤(기존 DiffView 패턴), 줄 높이 20px, 폰트 12.5px 모노스페이스
  - 기존 `DiffView.tsx`는 인라인 폴백용으로 유지

### ui-shell
- RepoWorkspace: `openFile: FileChange | null` 상태. 파일 열림이면 메인 영역에 `GraphView` 대신 `DiffPanel` 렌더(사이드바/상세 패널은 유지). diffText는 get_file_diff, fileText는 onRequestFileText 시 get_file_content 호출(캐시 sha+path). 커밋 변경 시 openFile=null. Esc 단계에 "diff 패널 열려 있으면 닫기"를 diff 복귀 단계로 대체
- CommitDetailPanel에 `onOpenFile`/`openFilePath` 전달. 검색 필터 모드와 diff 패널이 동시에 켜지면 diff 패널 우선
- 툴바 상태 표시: 파일 열림 중엔 그래프 관련 단축키(Home/End 등)가 diff 패널로 가므로 충돌 없음

## v0.13 (Check for Updates 메뉴)
- rust-core: macOS App 메뉴의 About 바로 아래(구분선 포함) "Check for Updates…" 항목, Windows/Linux는 Help 메뉴에 (Keyboard Shortcuts 아래 구분선 후). 클릭 시 `menu:check-updates` emit (payload 없음, accelerator 없음)
- ui-shell: `menu:check-updates` 구독 → 기존 수동 업데이트 확인(useUpdateChecker의 manual 경로, 상단 pill 피드백) 실행. 툴바 버전 라벨 클릭과 동일 동작

## v0.14 (WIP 변경 내용 보기 — GitKraken WIP 노드)

- 사용자 요구: 파일을 수정하고 있으면 그 내용을 볼 수 있어야 한다. GitKraken처럼 WIP 행 클릭 → 오른쪽에 Staged/Unstaged/Untracked 파일 목록 → 파일 클릭 → 메인 영역 DiffPanel에 워킹 트리 diff. 읽기 전용(스테이징 조작 없음)

### 공용
- `WIP_SHA = "__WIP__"` (constants.ts): WIP 행 선택 시 `selectedSha`에 들어가는 센티널. 실제 sha와 충돌 불가
- `WipDetails`, `WipArea` (types.ts)

### rust-core
```
get_wip_details(path) -> WipDetails
   staged: git diff --cached --raw --numstat -z (기존 raw+numstat 파서 재사용)
   unstaged: git diff --raw --numstat -z
   untracked: git ls-files --others --exclude-standard -z → 각 파일 줄 수를 additions로 (바이너리/대용량은 0), status "A"
get_wip_file_diff(path, file, area: WipArea) -> string
   staged → git diff --cached -- <file> / unstaged → git diff -- <file> / untracked → git diff --no-index -- /dev/null <file> (exit code 1이 정상)
get_wip_file_content(path, file) -> string
   워킹 트리 파일을 fs로 읽음(레포 루트 밖 경로 거부: canonicalize 후 prefix 검사). 바이너리/5MB 규칙은 get_file_content와 동일
```

### ui-graph
- `GraphViewProps.onSelectWip?: () => void`. WIP 의사 행을 클릭 가능하게(커서 pointer, hover 배경) 하고 클릭 시 호출. `selectedSha === WIP_SHA`면 WIP 행에 선택 하이라이트. 키보드 ↑로 첫 커밋 위로 올라가면 WIP 행 선택(onSelectWip), WIP에서 ↓는 첫 커밋. 경로 강조는 WIP 선택 시 HEAD 기준으로(HEAD 조상 밝게)

### ui-panels
- 신규 `WipDetailPanel` (src/shell/WipDetailPanel.tsx):
  ```ts
  export interface WipDetailPanelProps {
    details: WipDetails | null;   // 로딩 중 null
    loading: boolean;
    onOpenFile: (file: FileChange, area: WipArea) => void;
    openFile: { path: string; area: WipArea } | null;   // 강조용
  }
  ```
  - 헤더 "// WIP" + 요약 "N staged · N unstaged · N untracked". 섹션 3개(STAGED / UNSTAGED / UNTRACKED, 각 개수 뱃지, 비면 섹션 숨김). 파일 행은 기존 FileRow(아이콘·±·28px) 재사용, Path|Tree 토글 공유. 키보드 탐색은 CommitDetailPanel과 동일 규칙
  - DiffPanel은 변경 없음(diffText/fileText만 받음). 단 헤더에 area 배지("staged"/"unstaged"/"untracked")를 표시할 수 있게 옵션 prop `badge?: string` 추가

### ui-shell
- WIP 선택 흐름: `onSelectWip` → `selectedSha = WIP_SHA` → 오른쪽에 CommitDetailPanel 대신 WipDetailPanel (get_wip_details 로드). 파일 열기 → get_wip_file_diff(area) → DiffPanel(badge=area), File View는 get_wip_file_content
- 자동 새로고침 폴링에서 wip 요약이 바뀌면(이미 감지 중) WIP가 선택돼 있을 때 get_wip_details 재로드 + 열린 파일 diff 재요청 (파일이 사라졌으면 DiffPanel 닫기)
- WIP_SHA는 검색/퀵스위처/scrollTarget 대상이 아님. 컨텍스트 메뉴(copy sha)는 WIP에서 비활성
- Go to HEAD, Esc 선택 해제 등 기존 동작 유지. devApp mock에 3개 command 목(staged 2, unstaged 3, untracked 1)

## v0.15 쓰기 작업 (GitKraken 툴바: Fetch·Pull·Push·Branch·Stash·Pop·Terminal)

읽기 전용 원칙을 해제한다. 대신 안전장치가 계약이다: 확인 다이얼로그, 비대화식 실행, 충돌 안내, 작업 후 자동 새로고침. Undo/Redo(reflog 기반)는 다음 라운드.

### rust-core
모든 쓰기 command는 `Result<OpResult, String>`(Err는 인자 검증 실패 같은 호출 오류만). 공통 실행 규칙:
- 환경변수 `GIT_TERMINAL_PROMPT=0`, `GIT_SSH_COMMAND=ssh -oBatchMode=yes`, `GIT_ASKPASS=` (빈 값) 로 **어떤 경우에도 프롬프트를 띄우지 않고** 실패시킨다. LANG=C로 메시지 고정
- 타임아웃 120초(네트워크 작업), 60초(로컬 작업). 초과 시 kill + ok=false, stderr="timed out"
- 작업 후 `git diff --name-only --diff-filter=U`로 충돌 파일 수집
- 브랜치/리모트/ref 이름은 `git check-ref-format --branch`로 검증, `-` 시작 거부
```
get_sync_state(path) -> SyncState                         // rev-list --left-right --count @{u}...HEAD, stash list 개수
git_fetch(path, remote: string | null, prune: bool) -> OpResult     // remote null이면 --all
git_pull(path, mode: PullMode) -> OpResult                // ff-only | merge(--no-ff 아님, 기본) | rebase
git_push(path, set_upstream: bool, force_with_lease: bool) -> OpResult   // 현재 브랜치. upstream 없고 set_upstream이면 -u origin <branch>. 일반 --force 금지
git_checkout(path, target: string) -> OpResult             // 로컬 브랜치 이름 또는 원격 브랜치("origin/x" → 로컬 x 추적 생성 후 체크아웃)
git_create_branch(path, name: string, start_point: string | null, checkout: bool) -> OpResult
git_delete_branch(path, name: string, force: bool) -> OpResult       // 로컬만. 현재 브랜치 삭제는 Err
git_merge(path, source: string) -> OpResult                // 현재 브랜치로 source 머지 (--no-edit)
git_stash_push(path, message: string | null, include_untracked: bool) -> OpResult
git_stash_pop(path) -> OpResult                            // stash@{0}
```

### ui-panels
- `ConfirmDialog({ open, title, body, confirmLabel, danger?: boolean, onConfirm, onCancel })` — 모달, Enter=확인, Esc=취소, danger면 확인 버튼 var(--deleted)
- `PromptDialog({ open, title, label, placeholder, defaultValue?, validate?: (v)=>string|null, confirmLabel, onSubmit(value), onCancel })` — 브랜치 이름/스태시 메시지 입력. validate가 문자열을 돌려주면 그 오류 표시 + 확인 비활성
- `OpResultToast` 대신 기존 Toast 사용(ui-shell). 충돌은 `ConflictBanner({ files, onDismiss })` — 툴바 아래 배너: "N개 파일 충돌 — 편집기에서 해결 후 커밋하세요" + 파일 목록(클릭 시 WIP 패널 열기 콜백 `onOpenWip`)

### ui-sidebar
- 브랜치 항목 우클릭 메뉴 확장(콜백 옵션 props, undefined면 항목 숨김): `onCheckout(ref)`, `onCreateBranchFrom(ref)`, `onDeleteBranch(ref)`(로컬만, isHead면 비활성), `onMergeIntoCurrent(ref)`(isHead면 숨김), `onPushBranch(ref)`(로컬만)
- 로컬 브랜치 **더블클릭 = checkout** (GitKraken 관례). 원격 브랜치 더블클릭도 checkout(추적 생성)
- 현재 브랜치 옆 ↑N ↓M 배지: 새 prop `syncState?: SyncState`

### ui-shell
- **툴바(GitKraken 순서)**: `Fetch ▾` (드롭다운: Fetch / Fetch & Prune / Pull (fast-forward) / Pull (merge) / Pull (rebase)), `Push`, `Branch`(+ 새 브랜치: PromptDialog → git_create_branch(checkout=true)), `Stash`(PromptDialog 메시지 선택 입력, untracked 포함 체크), `Pop`(stashCount 0이면 비활성), `Terminal`(기존 open_in_terminal). 각 버튼은 실행 중 스피너 + 비활성, 툴팁에 단축키(withKbd)
- Push/Fetch 버튼에 ↑ahead / ↓behind 배지(get_sync_state, 폴링 주기마다 갱신). upstream 없으면 Push 클릭 시 "origin에 upstream 설정하며 푸시" ConfirmDialog
- 확인이 필요한 작업: Push(항상: "origin/main으로 N개 커밋 푸시"), 브랜치 삭제(danger), force-with-lease(danger), Pop(충돌 가능 안내). Fetch/Pull ff-only/Stash/Checkout은 확인 없이
- 작업 결과: ok면 info 토스트 한 줄(git stdout 요약), 실패면 error 토스트에 stderr 그대로(여러 줄 허용, 12초 유지, 복사 버튼). conflicts 있으면 ConflictBanner
- 작업 후 `reloadFromStart()` + list_refs + get_sync_state. 워킹 트리 dirty 상태에서 checkout 실패는 stderr가 그대로 안내됨
- 그래프 행 컨텍스트 메뉴에 추가: "Create branch here…", "Checkout <branch>"(행에 로컬 브랜치 pill이 있을 때, 여러 개면 각각), "Cherry-pick"은 다음 라운드
- 단축키: Fetch ⌘⇧L? → **없음**(GitKraken도 없음). Push/Stash도 단축키 없음. 실수 방지 우선
- README/릴리스 노트의 "읽기 전용" 문구는 감독이 수정

## v0.16 (쓰기 작업 롤백 + 하단 내장 터미널)

사용자 결정: 읽기 전용으로 되돌리고, 인증이 필요한 git 작업은 앱 하단 내장 터미널에서 사용자 환경 그대로 하게 한다. (v0.15 쓰기 작업 전체 롤백)

### 롤백 (감독 + 각 소유자)
- 툴바의 Fetch▾/Push/Branch/Stash/Pop 그룹 제거(Terminal은 하단 토글로 대체). 사이드바 브랜치 우클릭의 checkout/create/merge/delete/push 제거(Copy Name/Open on Remote/Jump만 남김), 더블클릭 checkout 제거(더블클릭=Jump로). 그래프 행 메뉴의 Create branch/Checkout 제거. ConfirmDialog/PromptDialog/ConflictBanner는 파일로 남겨도 되나 미사용(정리는 감독)
- rust-core: ops.rs의 쓰기 command 10개는 파일째 삭제하지 않고 `#[cfg(feature = "write-ops")]`로 봉인 + invoke_handler 등록 해제(테스트는 유지). get_sync_state도 봉인(ahead/behind 배지 제거)
- README/웰컴/릴리스 노트: "읽기 전용" 문구 복원 + "내장 터미널" 추가
- src/types.ts의 OpResult/SyncState/PullMode는 남겨두되 미사용 주석

### 내장 터미널 (신규)
xterm.js 6(@xterm/xterm, @xterm/addon-fit, @xterm/addon-web-links 설치됨) + portable-pty 0.9(설치됨).

rust-core:
```
term_open(path: string, cols: number, rows: number) -> string   // PTY 생성, 세션 id 반환. 셸은 $SHELL(없으면 /bin/zsh→/bin/bash), cwd=path, 로그인 셸(-l)
term_write(id: string, data: string) -> ()                       // 키 입력을 PTY stdin에 씀
term_resize(id: string, cols: number, rows: number) -> ()
term_close(id: string) -> ()                                     // PTY kill + reader 정리
```
- PTY 출력은 Tauri 이벤트 `term:data:{id}` payload=string(UTF-8, lossy)로 프론트에 스트리밍. 종료는 `term:exit:{id}` payload=exitCode. 세션은 앱 상태(Mutex<HashMap>)로 관리, 앱 종료 시 전부 kill
- capability: 새 이벤트 listen은 core:event:default로 커버됨. 별도 권한 불필요

ui-panels: 신규 `Terminal.tsx`
```ts
export interface TerminalProps { repoPath: string; visible: boolean; onClose: () => void; }
export function Terminal(props: TerminalProps): JSX.Element;
```
- @xterm/xterm Terminal + FitAddon + WebLinksAddon. 다크 테마 색을 우리 팔레트로(bg var(--bg-content), fg var(--fg-1), 커서 var(--accent), 16색은 LANE_COLORS 근사). visible이 true가 될 때 term_open(아직 없으면), onData→term_write, term:data 이벤트→write, resize observer→fit+term_resize. term:exit면 "[프로세스 종료: N] — 클릭해서 재시작" 표시. 폰트는 ui-monospace 12.5px
- 세션은 repoPath당 1개 유지(탭 전환해도 살아있게 — 컴포넌트는 hidden으로 숨기고 언마운트 안 함). visible=false면 display:none(PTY는 유지)

ui-shell:
- 하단 터미널 패널: RepoWorkspace 하단에 접히는 영역(기본 접힘, 높이 기억 localStorage `gitlanes.termHeight`, 상단 경계 드래그로 높이 조절 — SplitHandle 가로 버전 또는 수평 스플리터). 툴바에 Terminal 토글 버튼(아이콘, active 상태 표시), 단축키 `⌃\`` (Ctrl+백틱, 웹뷰 keydown, 네이티브 메뉴 View에도 "Toggle Terminal" 항목은 rust-core가 추가 → menu:toggle-terminal). 열릴 때 자동 포커스, 패널 헤더에 레포 경로 + × 닫기
- 기존 툴바 open_in_terminal(외부 터미널)은 제거 (내장으로 대체). ContextMenu의 "Open in Terminal"도 제거
- rust-core에 `menu:toggle-terminal`(View 메뉴, ⌃` accelerator — 백틱은 Shift 아니라 muda 문제 없음) 요청

## v0.17 (hover 부모/자식 강조 + 설정)

- 사용자 요청: 커밋 선택이 없을 때 그래프 행에 hover하면 그 커밋의 조상/자손 경로를 강조(기존 클릭 강조와 동일 로직). 선택된 커밋이 있으면 선택이 우선하고 hover 강조는 무시. 취향차라 옵션으로, 기본값 on.
- `GraphViewProps`에 옵션 prop 추가:
  ```ts
  /** hover 시 부모/자식 경로 강조 (selectedSha가 null일 때만 동작). 기본 렌더에서 undefined면 false 취급 */
  hoverHighlight?: boolean;
  ```
- ui-graph: hoverHighlight가 true이고 selectedSha가 null이면, 마우스가 올라간 커밋 행 기준으로 기존 강조 집합(buildHighlight, 조상+자손)을 계산해 dim 적용. selectedSha가 있으면 그게 우선(hover 무시). 성능: hover 행이 바뀔 때만 재계산(sha→row Map + 이미 있는 자식 맵 재사용), 캔버스는 기존 강조 렌더 경로 그대로. WIP/스태시 의사 행 hover는 앵커 커밋 기준. 마우스가 그래프 밖으로 나가면 강조 해제. rAF/throttle로 마우스 이동당 과도한 재계산 방지(같은 행이면 skip)
- ui-shell: 설정 상태 `hoverHighlight`(localStorage `gitlanes.hoverHighlight`, 기본 true). GraphView에 전달. View 메뉴에 "Highlight on Hover" 체크 항목(rust-core가 `menu:toggle-hover-highlight` 요청) + 툴바나 설정에서 토글 가능하면 좋으나 최소 메뉴 하나. 상태 변경 시 저장.
- rust-core: View 메뉴에 "Highlight on Hover" 체크 가능 항목(CheckMenuItem, 단축키 없음) → emit `menu:toggle-hover-highlight`. 초기 체크 상태는 프론트가 관리하므로 rust는 토글 이벤트만 보냄(체크 표시는 프론트 상태와 별개로 rust가 자체 토글하거나, 단순 MenuItem으로 두고 체크는 안 해도 됨 — 판단은 rust-core)

## v0.17 확장 (Preferences 창으로 설정 통합)

사용자 결정: ⌘,로 여는 Preferences 모달을 만들고, 흩어진 설정을 성격별 탭으로 모은다. 기존 툴바/메뉴 토글은 **제거**하고 Preferences로 일원화.

### 통합 대상 설정 (현재 위치 → Preferences)
| 설정 | 현재 위치 | localStorage 키 | 탭 |
|---|---|---|---|
| Show tags in graph | 툴바 Tags 버튼 | gitlanes.showTags | Graph |
| Date absolute/relative | DATE 헤더 클릭 | gitlanes.dateMode | Graph |
| Highlight on hover | (신규, View 메뉴 예정) | gitlanes.hoverHighlight | Graph |
| Restore last repos on start | (기존 자동) | gitlanes.tabs 유지 | General |
| Check for updates on launch | (기존 자동) | gitlanes.autoUpdateCheck (신규, 기본 true) | General |
| Zoom level | ⌘=/-/0 | gitlanes.zoom | Appearance |

- 툴바에서 Tags 버튼 제거(showTags는 Preferences로). DATE 헤더 클릭 토글도 제거(dateMode는 Preferences로). ⌘=/-/0 줌 단축키는 유지(빠른 조작), Preferences의 Zoom은 슬라이더/숫자로 같은 값 조절. View 메뉴의 Highlight on Hover 항목은 넣지 않음(Preferences로 대체) — rust-core는 Highlight on Hover 메뉴 대신 아무것도 안 함, 대신 App 메뉴에 "Preferences… ⌘," 추가

### rust-core
- macOS App 메뉴(About 아래, Check for Updates 근처)에 "Preferences… " `CmdOrCtrl+,` → emit `menu:preferences`. Windows/Linux는 File 또는 Edit 메뉴에 Settings로. `,`는 Shift 없어 muda 문제 없음
- v0.17 앞 절에서 요청한 "Highlight on Hover" View 메뉴 항목은 **취소**(Preferences로 이동). 그 대신 위 Preferences 항목만.

### ui-panels: 신규 `Preferences.tsx`
```ts
export interface PreferencesProps {
  open: boolean;
  onClose: () => void;
  values: PrefValues;                        // 현재 설정 값들
  onChange: (patch: Partial<PrefValues>) => void;  // 변경 시 즉시 반영+저장은 셸이
}
export interface PrefValues {
  showTags: boolean;
  dateMode: "absolute" | "relative";
  hoverHighlight: boolean;
  autoUpdateCheck: boolean;
  zoom: number;   // 0.8~1.6
}
export function Preferences(props: PreferencesProps): JSX.Element | null;
```
- 중앙 모달(`.ov-backdrop` 필수), 좌측 세로 탭(General / Appearance / Graph / Terminal), 우측 해당 설정. 탭은 아이콘+라벨. Esc/바깥클릭/× 닫힘(오버레이 규약)
- General: "Restore repositories on launch"(정보성 표시 또는 체크), "Check for updates on launch"(체크박스 → autoUpdateCheck)
- Appearance: Zoom 슬라이더(0.8~1.6, 0.05 단계) + 현재 % 표시 + Reset(1.0) 버튼
- Graph: "Show tags"(체크), "Date format" 라디오(Absolute/Relative), "Highlight ancestors/descendants on hover"(체크, 설명 한 줄 "Applies when no commit is selected.")
- Terminal: 지금은 "Shell and font size settings are coming later." placeholder 한 줄(향후 셸/폰트). 빈 탭이라도 구조는 만들어 둠
- 각 컨트롤 변경 시 onChange 즉시 호출(적용은 실시간). 저장 버튼 없음(즉시 반영형)

### ui-shell
- 설정 상태를 한 곳(PrefValues)으로 모으고 각 localStorage 키에 저장. `menu:preferences` 이벤트 + ⌘, 웹뷰 keydown(code Comma + meta/ctrl)으로 Preferences 열기. autoUpdateCheck는 useUpdateChecker의 자동 확인을 이 값으로 게이트. showTags/dateMode/hoverHighlight/zoom을 각 소비처(GraphView, 줌 적용)에 연결. Tags 버튼/DATE 헤더 토글 제거에 맞춰 관련 prop 정리

---

# v0.18 — 쓰기 작업 전면 도입 (git client 전환)

> 사용자 결정(2026-09-14): 읽기 전용 뷰어를 접고 GitKraken/SourceGit 수준의 쓰기 기능을
> 갖춘 git 클라이언트로 간다. v0.13에서 `write-ops` cargo feature 뒤에 봉인했던 ops.rs를
> 되살리고 대폭 확장한다. **feature flag는 제거한다** — 쓰기는 이제 기본 기능이다.

## 인증 문제의 해법 (v0.13 롤백 사유의 해소)

v0.13 롤백의 유일한 이유는 인증이었다. 앱에 터미널이 없어 git이 패스프레이즈나 토큰을
물으면 프로세스가 영구히 멈추므로 `GIT_TERMINAL_PROMPT=0`으로 막았고, 그러면 ssh-agent나
credential helper가 없는 사용자는 push 자체를 못 했다.

v0.13에서 내장 PTY 터미널(`term_*`)이 들어왔으므로 답이 생겼다.

1. 기본 경로는 그대로 **비대화식**이다. 빠르고 결과가 구조화된다. 대부분의 macOS 사용자는
   ssh-agent나 osxkeychain helper가 있어 이 경로로 끝난다.
2. 실패하고 stderr가 인증 실패로 보이면 `OpResult.needsAuth = true`로 돌려준다.
3. ui-shell은 토스트에 **"터미널에서 실행"** 버튼을 띄우고, 누르면 하단 터미널을 열어
   `OpResult.command`를 `git ...` 한 줄로 조립해 `term_write(id, line + "\n")` 한다.
   사용자의 진짜 셸에서 프롬프트가 정상 동작한다.

새 Rust command가 필요 없다. 기존 `term_write` 재사용이다.

### needsAuth 판정 (rust-core)
stderr를 소문자로 내려 아래 중 하나라도 포함하면 true.
`authentication failed`, `permission denied`, `could not read username`, `could not read password`,
`terminal prompts disabled`, `host key verification failed`, `publickey`, `access denied`,
`support for password authentication was removed`, `invalid username or token`, `403 forbidden`

## 안전 계약 (전 command 공통, 어길 수 없음)

1. **비대화식 고정.** stdin=null, `GIT_TERMINAL_PROMPT=0`, `GIT_SSH_COMMAND="ssh -oBatchMode=yes"`,
   `GIT_ASKPASS=""`, `SSH_ASKPASS=""`, `GIT_EDITOR=true`, `LANG/LC_ALL=C`.
   (`git_rebase_interactive`만 예외적으로 `GIT_SEQUENCE_EDITOR`/`GIT_EDITOR`를 주입한다.)
2. **실패는 Err가 아니라 `ok=false`.** 사용자가 읽어야 하는 git 메시지는 stderr로 그대로 올린다.
   `Err(String)`은 인자 검증 실패(빈 이름, 잘못된 ref 형식 등)에만 쓴다.
3. **`--force` 금지.** push는 `--force-with-lease`만 허용한다. 코드에 `"--force"` 리터럴이
   들어가면 리뷰에서 반려한다(`--force-with-lease`, `-f`도 push에는 금지).
4. **타임아웃.** 네트워크 120초, 로컬 60초. 초과 시 kill + `ok=false`, stderr="timed out after Ns".
5. **ref 이름은 git에게 물어 검증.** `git check-ref-format`을 쓰고 정규식을 새로 짜지 않는다.
6. **파괴적 작업은 UI에서 확인을 받는다.** 아래 목록은 ConfirmDialog 필수이며, 되돌리는 방법을
   다이얼로그 본문에 한 줄로 적는다:
   `git_discard`, `git_clean`, `git_reset(mode="hard")`, `git_delete_branch(force=true)`,
   `git_delete_branch(remote=true)`, `git_stash_drop`, `git_delete_tag`, `git_push(forceWithLease=true)`,
   `git_push_tag(delete=true)`, `git_remove_worktree`, `git_pending_action(action="abort")`
7. **모든 쓰기 후 새로고침.** ui-shell이 `load_graph(skip=0)` + `list_refs` + `get_sync_state`
   + WIP 재로드를 한 번에 돌린다(`refreshAll()`). 폴링을 기다리지 않는다.

## 패키지와 소유권 (v0.18)

각 패키지는 **자기 worktree에서만** 작업한다. 남의 파일은 읽기만 하고 절대 수정하지 않는다.
동결 파일(`src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`)은 누구도 수정하지 않는다.
새 npm 의존성이 필요하면 설치하지 말고 보고한다.

| 패키지 | 소유 파일 | 완료 기준 |
|---|---|---|
| rust-ops | `src-tauri/**` 전체 | `cargo test` + `cargo clippy` 통과 |
| ui-wip | `src/shell/WipDetailPanel.tsx`, `src/shell/DiffView.tsx`, `src/shell/DiffPanel.tsx`, `src/shell/FileRow.tsx`, `src/shell/FileTree.tsx`, 신규 `src/shell/CommitBox.tsx`, `src/shell/hunks.ts`, `src/shell/wip.css` | `npm run build` 통과 |
| ui-actions | `src/shell/Toolbar.tsx`, `src/shell/Dialogs.tsx`, `src/shell/ConflictBanner.tsx`, `src/shell/Toast.tsx`, 신규 `src/shell/ActionDialogs.tsx`, `src/shell/ConflictPanel.tsx`, `src/shell/RebaseEditor.tsx`, `src/shell/actions.css` | `npm run build` 통과 |
| ui-sidebar | `src/shell/BranchSidebar.tsx`, `src/shell/SidebarContextMenu.tsx`, `src/shell/sidebar.css`, 신규 `src/shell/dnd.ts` | `npm run build` 통과 |
| ui-graph | `src/graph/**` | `npm run build` 통과 |
| ui-hub | `src/App.tsx`, `src/shell/RepoWorkspace.tsx`, `src/shell/api.ts`, `src/shell/ContextMenu.tsx`, `src/shell/shell.css`, `src/shell/panels.css`, `src/shell/devApp.tsx`, `src/shell/prefs.ts`, `src/shell/Preferences.tsx` | `npm run build` 통과 |

`src/shell/shortcuts.ts`, `src/shell/format.ts`, `src/shell/clipboard.ts`는 **읽기 전용 공용**이다.
수정이 필요하면 감독에게 요청한다.

## 공용 UI 규약

- **오버레이**: 모든 모달은 `.ov-backdrop` 안에 놓고 Esc / 바깥 클릭 / × 로 닫힌다.
- **토스트**: 쓰기 결과는 `Toast`로 알린다. 성공은 3초 자동 소멸, 실패는 수동 닫기 + stderr 펼치기 +
  needsAuth면 "터미널에서 실행" 버튼. 자동 닫힘은 마우스가 올라가 있거나 토스트 안에 키보드 포커스가
  있으면 멈추고, 벗어나면 남은 시간만큼 이어진다. 아이콘은 성공이 초록 ✓, 실패가 빨강 !, 안내(info)가
  중립색 i이고, 진행 중 안내(`busy`)는 i 대신 스피너다. 문구의 줄바꿈은 그대로 그리고, 창 높이의 34%를
  넘으면 문구 안에서 스크롤한다. 스크린 리더에는 토스트가 없어도 DOM에 남는 라이브 영역으로 알린다.
  성공과 안내는 polite, 실패는 assertive이고 보이는 토스트에는 role을 주지 않는다. 스택이
  창보다 길어지면 스택 안에서 스크롤되고, 새 토스트가 오면 끝으로 내려간다.
- **진행 중 표시**: 네트워크 작업은 버튼에 스피너를 넣고 중복 클릭을 막는다.
- **단축키 툴팁**: `withKbd(label, "Mod+K")` 헬퍼를 쓴다.

## ui-hub가 다른 패키지에 제공하는 액션 (props로 내려감)

ui-hub는 모든 쓰기 command를 감싸 refresh + 토스트 + 확인 다이얼로그까지 처리하는 단일 객체를
만들고, 이걸 각 패널에 prop으로 내린다. 다른 패키지는 `api.ts`를 직접 부르지 않는다.

```ts
// src/shell/RepoWorkspace.tsx 가 만들어 내리는 객체. 시그니처 동결.
export interface RepoActions {
  // 스테이징
  stage(files: string[]): Promise<void>;
  unstage(files: string[]): Promise<void>;
  discard(files: string[]): Promise<void>;       // 확인 다이얼로그 포함
  stageAll(): Promise<void>;
  unstageAll(): Promise<void>;
  applyPatch(patch: string, cached: boolean, reverse: boolean): Promise<void>;
  // 커밋
  commit(options: CommitOptions): Promise<void>;
  undoCommit(): Promise<void>;
  // 브랜치
  checkout(target: string, createLocal: boolean): Promise<void>;
  createBranch(name: string, startPoint: string | null, checkout: boolean): Promise<void>;
  deleteBranch(name: string, force: boolean, remote: boolean): Promise<void>;
  renameBranch(from: string, to: string): Promise<void>;
  setUpstream(branch: string, upstream: string | null): Promise<void>;
  // 네트워크
  fetch(opts?: { remote?: string; prune?: boolean; allRemotes?: boolean; tags?: boolean }): Promise<void>;
  pull(mode: PullMode): Promise<void>;
  push(opts?: { remote?: string; branch?: string; setUpstream?: boolean; forceWithLease?: boolean; tags?: boolean }): Promise<void>;
  // 히스토리
  merge(source: string, opts?: { noFf?: boolean; squash?: boolean }): Promise<void>;
  rebase(upstream: string, onto?: string | null): Promise<void>;
  rebaseInteractive(base: string, steps: RebaseStep[]): Promise<void>;
  cherryPick(shas: string[], noCommit: boolean): Promise<void>;
  revert(shas: string[], noCommit: boolean): Promise<void>;
  reset(target: string, mode: "soft" | "mixed" | "hard"): Promise<void>;
  pendingAction(action: "continue" | "abort" | "skip"): Promise<void>;
  // 태그 / 스태시 / remote / 워크트리
  createTag(name: string, target: string, message: string | null): Promise<void>;
  deleteTag(name: string): Promise<void>;
  pushTag(remote: string, name: string, del: boolean): Promise<void>;
  stashPush(opts?: { message?: string; includeUntracked?: boolean; keepIndex?: boolean; files?: string[] }): Promise<void>;
  stashApply(ref: string, drop: boolean): Promise<void>;
  stashDrop(ref: string): Promise<void>;
  stashBranch(ref: string, name: string): Promise<void>;
  addRemote(name: string, url: string): Promise<void>;
  removeRemote(name: string): Promise<void>;
  renameRemote(from: string, to: string): Promise<void>;
  setRemoteUrl(name: string, url: string): Promise<void>;
  addWorktree(dir: string, branch: string, createBranch: boolean): Promise<void>;
  removeWorktree(dir: string, force: boolean): Promise<void>;
  // 충돌
  resolveWith(file: string, side: "ours" | "theirs"): Promise<void>;
  markResolved(files: string[]): Promise<void>;
  // 공통
  /** 쓰기 작업이 진행 중인가 (버튼 비활성화용) */
  busy: boolean;
}
```

ui-hub는 각 메서드에서 다음을 한다: 확인이 필요하면 다이얼로그 → command 호출 → `ok=false`면
토스트(+needsAuth면 터미널 핸드오프) → `refreshAll()` → 충돌이 생겼으면 충돌 패널 열기.

## 패키지별 범위

### rust-ops (`src-tauri/**`)
- `Cargo.toml`에서 `[features] write-ops` 제거, `lib.rs`의 `#[cfg(feature)]` 분기 제거하고
  모든 쓰기 command를 invoke_handler에 등록.
- `ops.rs`를 확장한다. 파일이 2,000줄을 넘으면 `ops/` 모듈로 쪼갠다
  (`ops/mod.rs`, `ops/run.rs` 공통 실행기, `ops/stage.rs`, `ops/branch.rs`, `ops/network.rs`,
  `ops/history.rs`, `ops/stash.rs`, `ops/remote.rs`, `ops/conflict.rs`).
- `OpResult`에 `command: Vec<String>`, `needs_auth: bool` 추가. 공통 실행기가 항상 채운다.
- `SyncState`에 `pending: Option<PendingOp>` 추가. `.git/MERGE_HEAD`, `rebase-merge/`,
  `rebase-apply/`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` 존재 여부로 판정하고,
  `rebase-merge/msgnum`·`end`로 진행도를 만든다.
- `git_apply_patch`는 patch를 **stdin으로** 넘긴다(임시 파일 금지). `--unidiff-zero
  --whitespace=nowarn`. 현재 실행기가 stdin을 null로 막으므로 stdin 파이프를 받는 변형이 필요하다.
- `git_rebase_interactive`: 임시 디렉토리에 todo 파일과 sh 스크립트를 쓰고
  `GIT_SEQUENCE_EDITOR="sh <script> <todo>"`(todo를 대상 파일에 복사), reword가 있으면
  `GIT_EDITOR`도 같은 방식으로 메시지를 순서대로 넣는다. Windows는 `Err("unsupported on Windows")`.
- 테스트: `testrepo::TempRepo` 헬퍼로 실제 레포를 만들어 검증한다. `.`(현재 디렉토리)에
  의존하는 테스트는 CI 얕은 클론에서 깨지므로 금지. 쓰기 command마다 성공 1개 + 실패 1개가 최소선.
- 네이티브 메뉴에 쓰기 항목 추가 (menu.rs): Repository 메뉴 신설 —
  Fetch `CmdOrCtrl+Shift+F`, Pull `CmdOrCtrl+Shift+P`, Push `CmdOrCtrl+Shift+U`,
  Commit `CmdOrCtrl+Enter`, New Branch `CmdOrCtrl+Shift+N`, Stash `CmdOrCtrl+Shift+S`,
  Pop Stash `CmdOrCtrl+Shift+O`. emit 이벤트는 `menu:fetch`, `menu:pull`, `menu:push`,
  `menu:commit`, `menu:new-branch`, `menu:stash`, `menu:stash-pop`.
  (Shift 조합은 macOS muda 버그가 있으니 `fix_shift_accelerators` 경로를 확인할 것.)

### ui-wip (스테이징 + 커밋 — 가장 많이 쓰는 화면)
- `WipDetailPanel`을 GitKraken WIP 노드처럼 바꾼다: Unstaged / Staged 두 영역, 각 파일 행에
  hover 시 `+`(stage) / `−`(unstage) / `↺`(discard) 버튼, 영역 헤더에 Stage all / Unstage all.
- 체크박스 다중 선택 + Shift 범위 선택, 선택분 일괄 stage/unstage/discard.
- 파일 클릭 시 우측 diff에 **hunk 단위 스테이지** 버튼(각 hunk 헤더에 "Stage hunk" /
  "Unstage hunk" / "Discard hunk"). 줄 단위 선택(드래그로 여러 줄) 후 "Stage lines"도 지원.
  `src/shell/hunks.ts`에 unified diff 파싱 + 선택된 hunk/line으로 **최소 패치 재구성** 로직을
  둔다. 재구성 패치는 `@@ -a,b +c,d @@` 헤더를 다시 계산해야 하고, 이게 이 패키지의 핵심 난이도다.
  단위 테스트를 붙일 수 없으니(Rust만 테스트 환경) 파싱 함수는 순수 함수로 만들고
  `devApp.tsx`에서 눈으로 검증 가능하게 한다.
- 신규 `CommitBox.tsx`: WIP 패널 하단 고정. 메시지 textarea(첫 줄=subject, 50자 넘으면 옅은 경고선,
  본문은 72자 가이드), Amend 체크(체크 시 `get_last_commit_message`로 채움), Sign-off 체크,
  GPG 체크, "Commit N files" 버튼(⌘Enter). staged가 0이면 비활성 + "Stage some changes" 안내.
- 커밋 성공 시 메시지 비우고 토스트. 실패 시 메시지 보존.

### ui-actions (툴바 + 다이얼로그 + 충돌 + 리베이스 에디터)
- 툴바에 GitKraken식 액션 그룹 복원: `Fetch▾`(드롭다운: Fetch, Fetch all, Fetch with prune),
  `Pull▾`(ff-only / merge / rebase), `Push▾`(Push, Push and set upstream, Force push with lease,
  Push tags), `Branch`, `Stash▾`(Stash, Stash including untracked, Pop, Apply). 각 버튼에
  `SyncState`의 ahead/behind 배지(↑3 ↓1)를 붙인다.
- `ActionDialogs.tsx`: 재사용 가능한 폼 다이얼로그들 — 브랜치 생성(이름 + start point + 체크아웃 체크),
  브랜치 이름 변경, 태그 생성(이름/대상/annotated 메시지), 리셋(soft/mixed/hard 라디오 + 각 설명),
  merge 옵션(no-ff / squash), rebase 옵션(onto, autostash), remote 추가/편집, 워크트리 추가,
  스태시 메시지. 전부 Esc/바깥클릭 닫힘, Enter 확정.
- `ConfirmDialog`는 파괴적 작업용으로 강화: 제목, 무슨 일이 일어나는지 한 문장, **되돌리는 방법**
  한 줄, 위험 등급(빨간 버튼). hard reset과 discard는 영향 파일 수를 보여준다.
- `ConflictPanel.tsx`: `PendingOp`가 있으면 상단에 굵은 배너(무슨 작업이 몇 번째인지) + 충돌 파일 목록.
  각 파일에 "Use ours" / "Use theirs" / "Mark resolved" / "Open in editor". 전부 해결되면
  "Continue rebase/merge" 버튼 활성. Abort는 항상 보이되 확인 필요.
- `RebaseEditor.tsx`: 커밋 목록을 드래그로 재정렬하고 각 행의 액션을 pick/reword/edit/squash/fixup/drop
  으로 바꾸는 모달. reword를 고르면 인라인 메시지 입력. "Start rebase"로 `rebaseInteractive` 호출.
  (이게 GitKraken 유료 기능의 핵심이라 우선순위가 높다.)

### ui-sidebar (브랜치 트리 + DnD)
- 섹션 구성: Local / Remotes(리모트별 접힘) / Tags / Stashes / Worktrees. 각 섹션 헤더에 액션 버튼.
- 우클릭 메뉴를 전면 복원/확장:
  - 로컬 브랜치: Checkout, Merge into current, Rebase current onto this, Rename, Delete,
    Set upstream…, Push, Create branch here, Create tag here, Copy name, Open on remote
  - 원격 브랜치: Checkout(로컬 추적 생성), Merge, Delete remote branch, Copy name, Open on remote
  - 태그: Checkout, Push tag, Delete tag, Delete on remote, Copy name
  - 스태시: Apply, Pop, Drop, Create branch from stash
  - 워크트리: Open(새 탭), Remove
- **DnD (GitKraken 시그니처)**: 브랜치를 다른 브랜치 위로 드래그하면 드롭 타깃이 하이라이트되고
  놓으면 선택지 팝오버 — "Merge A into B" / "Rebase B onto A". `src/shell/dnd.ts`에 HTML5
  drag 이벤트 래퍼를 둔다(dataTransfer에 `application/x-gitlanes-ref` + 이름). 드래그 중 다른
  섹션은 흐리게. Esc로 취소.
- 현재 브랜치에 ahead/behind 배지, 체크아웃된 브랜치에 굵은 표시.

### ui-graph (그래프 캔버스)
- 커밋 행 우클릭 메뉴에 쓰기 항목이 들어갈 수 있도록 기존 `onRowContextMenu`는 그대로 두고
  (메뉴 내용은 ui-hub 소관), **드롭 타깃**만 추가한다:
  ```ts
  /** ref 드래그가 커밋 행 위에 올라왔을 때. null이면 그래프 밖 */
  onRowDragOver?: (sha: string | null) => void;
  /** 커밋 행에 ref를 놓았을 때 */
  onRowDrop?: (sha: string, payload: string) => void;
  /** 드롭 후보로 강조할 행 sha. 노란 테두리로 그린다 */
  dropTargetSha?: string | null;
  ```
  이걸로 "브랜치를 커밋 위에 놓아 reset / 브랜치 생성"을 만든다.
- HEAD 행과 WIP 행의 시각적 구분을 강화한다(WIP에 staged/unstaged 개수 배지는 이미 있음).
- 진행 중인 리베이스/머지가 있으면 해당 커밋 행에 표시(ui-hub가 `pendingSha` prop 전달):
  ```ts
  /** 진행 중인 머지/리베이스의 대상 커밋. 점 주위에 펄스 링 */
  pendingSha?: string | null;
  ```

### ui-hub (배선)
- `api.ts`에 위 쓰기 command 전부의 래퍼를 추가한다. 얇게: `invoke`만 부르고 로직은 없다.
- `RepoWorkspace.tsx`에서 `RepoActions`를 만들어 하위에 내린다. 확인 다이얼로그, 토스트,
  needsAuth 터미널 핸드오프, `refreshAll()`, 충돌 패널 열기가 전부 여기 모인다.
- `get_sync_state` 폴링을 기존 `get_repo_state` 폴링에 합친다(5초, 활성 탭만).
- 그래프 행 우클릭 메뉴 확장: Checkout this commit, Create branch here, Create tag here,
  Cherry-pick, Revert, Reset current branch here▸(soft/mixed/hard), Interactive rebase from here,
  Copy sha, Copy message, Open on remote.
- 단축키 배선: `menu:*` 이벤트 수신 + 웹뷰 keydown. ⌘Enter=commit, ⌘⇧F=fetch, ⌘⇧P=pull,
  ⌘⇧U=push, ⌘⇧N=new branch, ⌘⇧S=stash, ⌘⇧O=pop.
- `ShortcutsOverlay`에 새 단축키 추가(이 파일은 ui-actions 소유가 아니라 ui-hub가 가져간다).
- `devApp.tsx`의 mockIPC에 새 command 전부의 가짜 응답을 넣어 브라우저 QA가 계속 되게 한다.

## 우선순위 (밤새 자율 진행 시 이 순서로)

- **Tier A (필수, 여기까지는 반드시)**: 스테이징(파일+hunk), 커밋/amend, fetch/pull/push,
  브랜치 생성/체크아웃/삭제/이름변경, 머지, 스태시 push/pop/apply/drop, 충돌 해결, 토스트/확인 다이얼로그
- **Tier B**: 리베이스(+continue/abort/skip), 체리픽, 리버트, 리셋, 태그, remote 관리,
  upstream 설정, DnD 머지/리베이스, ahead/behind 배지
- **Tier C**: 인터랙티브 리베이스 에디터, 워크트리, 패치 생성/적용, 줄 단위 스테이징,
  GPG 서명, 커밋 템플릿

시간이 부족하면 Tier를 통째로 남기고 보고한다. 반쯤 된 기능을 남기지 않는다.

## README / 문구
"읽기 전용 뷰어" 문구를 전부 걷어낸다. 웰컴 화면, README, 릴리스 노트 모두. (감독이 처리)

---

# v0.15.1 - 데이터 손실 차단 + 패치 엔진 고정

> 2026-10-07 감사 결과(보고서: `~/leedo/gitlanes-audit-2026-10/`)에서 데이터 손실과 조용한 오적용 계열만 고친다.
> 기능 추가 없음. Windows CI는 추가하지 않는다(사용자 결정, Windows 정식 지원 때 추가).

## 계약 변경

- `WipInfo.contentToken: string` 추가. 변경 파일들의 내용 지문. `GraphData.wip`과 `RepoState.wip` 양쪽에 실린다.
  rust는 매 `get_repo_state` 호출이 싸게 끝나도록 만든다(전체 diff를 해시하지 말 것. `status` 목록 + 각 경로의 mtime과 size 정도).
  프론트는 이 값이 바뀌면 열린 WIP diff와 WIP 상세를 다시 읽는다.

## 원칙: 사용자의 git 설정이 우리 명령에 새어 들어오지 않게 한다

감사에서 나온 High의 다수가 같은 원인이다. 우리가 파싱하거나 그대로 되먹이는 출력, 그리고 경로 인자의 해석은
사용자 설정에 기대지 않고 명시한다.

- 경로 인자는 glob이 아니라 리터럴이다: 모든 git 실행에 `GIT_LITERAL_PATHSPECS=1`
- 패치의 원료가 되는 diff는 형식을 고정한다: `-U3 --src-prefix=a/ --dst-prefix=b/ --no-textconv --no-ext-diff`
- `git apply`는 위치 검증을 끄지 않는다: `--unidiff-zero` 제거
- ref를 받는 checkout은 `--`로 경로 해석을 막는다

## 소유권

| 패키지 | 소유 파일 | 완료 기준 |
|---|---|---|
| fix-rust | `src-tauri/**` | `cargo test` + `cargo clippy --all-targets -- -D warnings` |
| fix-ui | `src/shell/actions.ts`, `src/shell/RepoWorkspace.tsx`, `src/shell/Terminal.tsx`, `src/shell/devApp.tsx` | `npm run build` |
| fix-patch | `src/shell/hunks.ts`, `src/shell/DiffPanel.tsx`, 신규 `tests/**`, `package.json`(scripts만), `.github/workflows/ci.yml` | `npm run build` + `npm run test:patch` |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`. 새 npm 의존성 금지(테스트는 Node 내장 기능만 쓴다).

---

# v0.15.2 - 멈춤 제거 + 범위를 좁힌 새로고침

> 2026-10-07 감사 후속. 타입 변경 없음. 기능 추가 없음.

## 1. git을 실행하는 command는 메인 스레드를 떠난다

Tauri 2에서 `async`가 없는 command는 IPC 핸들러 안에서 바로 실행되고, macOS에서 그 핸들러는 메인 스레드다.
push가 최대 120초 걸리는 동안 창 전체가 멈춘다. 동기 함수에 `#[tauri::command(async)]`를 붙이면 본문은 그대로
스레드 풀에서 돈다(tauri-macros `sync_threadpool` 경로).

| 대상 | 실행 위치 | 이유 |
|---|---|---|
| `commands::*` (git 읽기), `ops::*` (git 쓰기), `term_open` | 스레드 풀 (`async`) | git이나 셸을 띄우고 기다린다 |
| `term_write`, `term_resize`, `term_close` | 메인 스레드 (그대로) | 키 입력 순서가 보장돼야 한다. 스레드 풀로 보내면 호출 순서가 뒤바뀔 수 있다 |
| `native::set_recent_repos` | 메인 스레드 (그대로) | macOS 메뉴(AppKit)를 다시 만든다 |
| `native::reveal_path`, `native::open_in_terminal` | 메인 스레드 (그대로) | 즉시 끝나고 바꿀 이유가 없다 |

## 2. 타임아웃은 프로세스 그룹 전체를 죽인다

`child.kill()`은 git만 죽인다. 훅의 셸, ssh, git-remote-https가 stdout/stderr를 상속해 쥐고 있으면 리더 스레드가
끝나지 않아 함수가 반환하지 않는다. 유닉스에서는 새 프로세스 그룹으로 띄우고 타임아웃 때 그룹 전체를 죽인다.
kill 뒤 리더 join에도 상한을 둔다.

## 3. graphToken에 체크아웃된 브랜치와 스태시 목록을 넣는다

지금은 ref(종류, 이름, sha)와 HEAD sha만 섞는다. 같은 커밋을 가리키는 다른 브랜치로 checkout하거나
`stash@{1}`을 drop하면 지문이 안 바뀐다. 각 ref의 `is_head`와 스태시 목록(sha 순서)을 함께 섞는다.
`load_graph`와 `get_repo_state`가 같은 함수로 계산한다.

## 4. 새로고침은 graphToken이 바뀔 때만 그래프를 다시 읽는다

쓰기 뒤와 폴링 모두 같은 규칙:
- `get_repo_state`를 먼저 읽는다
- `graphToken`이 바뀌었으면 그래프를 다시 읽는다(skip=0, 깊이 유지) + `list_refs`
- 안 바뀌었으면 그래프 행은 그대로 두고 `data.wip`만 새 `RepoState.wip`으로 교체한다(WIP 행 배지와 존재 여부)
- 쓰기 뒤에는 WIP 상세, 열린 WIP diff, sync, conflicts를 항상 다시 읽는다

## 5. 쓰기 도중에는 폴링하지 않는다

command가 메인 스레드를 떠나면 IPC가 동시에 돈다. 폴링이 쓰기 도중 끼어들어 리베이스 중간 상태를 읽거나
`index.lock`과 부딪친다. 쓰기가 진행 중(`busy`)이면 폴링을 건너뛴다. 쓰기가 끝나면 4번 새로고침이 어차피 돈다.

## 소유권

| 패키지 | 소유 파일 | 완료 기준 |
|---|---|---|
| async-rust | `src-tauri/**` | `cargo test` + `cargo clippy --all-targets -- -D warnings` + `cargo fmt --check` |
| async-ui | `src/shell/RepoWorkspace.tsx`, `src/shell/actions.ts`, `src/shell/devApp.tsx` | `npm run build` + `npm run test:patch` |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm 의존성 금지.
Rust 의존성은 이미 `Cargo.lock`에 있는 크레이트(`libc` 등)를 직접 의존으로 올리는 것만 허용한다.

---

# v0.16.0 - 감사 Medium/Low 일괄 수정

> 2026-10-07 감사(`~/leedo/gitlanes-audit-2026-10/`)의 남은 Medium/Low. 기능 추가 없음.
> 보고서 ID: `R-` audit-rust.md, `S-` audit-state.md, `P-` audit-patch.md. 각 항목의 재현과 수정 방향은 보고서에 있다.

## 계약 변경 (types.ts, 감독이 반영함)

- `OpResult.deniedAccount: string | null`. HTTPS 403의 `denied to <계정>`에서 뽑는다
- `PendingKind`에 `"am"`, `"conflicts"` 추가. `"conflicts"`는 이어갈 작업 없이 충돌만 남은 상태(squash 머지, stash pop/apply 충돌). 해결 UI는 보이고 continue/abort/skip은 숨긴다
- `git_stash_apply/drop/branch`에 `sha: string | null`. 오면 실행 직전 `rev-parse <ref>`와 비교하고 다르면 ok=false

낙진(리터럴 생성처): Rust `ops/run.rs`(OpResult), `ops/sync.rs`(PendingKind) / TS `devApp.tsx`, `ConflictPanel.tsx`, `actions.ts`. 전부 아래 소유자에게 있다.

## 소유권과 범위

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| v16-history | `src-tauri/src/ops/{history,interactive,conflict,sync}.rs`, `src-tauri/src/model.rs`의 **PendingKind만** | R-M1 reword 유실, R-M2 범위 밖 커밋, R-M4 squash/stash 충돌 → `"conflicts"`, R-M5 cherry-pick/revert 범위 도중 커밋, R-M6 삭제/수정 충돌, R-L6 `git am` → `"am"`, S-M4의 Rust 쪽(인터랙티브 리베이스 `--autostash`), conflict 해결용 checkout이 post-checkout 훅에 `GIT_LITERAL_PATHSPECS`를 상속하는 문제 |
| v16-paths | `src-tauri/src/ops/{stage,stash,commit,branch,tag,worktree,remote}.rs`, `src-tauri/src/commands.rs` | R-M7 untracked 디렉토리와 따옴표 파일명, R-M8 rename 반쪽 처리, R-M9 unborn HEAD, R-L1 루트 커밋 undo, R-L9 서브모듈 discard, R-L10 스태시 sha 확인, P-M2 staged rename diff(Rust가 rename 원 경로를 찾아 diff에 넣는다), `resolve_in_repo` trim |
| v16-exec | `src-tauri/src/ops/{run,network,mod}.rs`, `src-tauri/src/git.rs`, `src-tauri/src/blocking.rs`, `src-tauri/src/model.rs`의 **OpResult만**, `src-tauri/Cargo.toml` | R-M3 사용자 `core.sshCommand` 존중, R-L2 needsAuth를 네트워크 명령에만, R-L3 403 → `deniedAccount`, R-L4 출력 머리와 꼬리 보존, R-L5 `\r` 진행 표시 정리, R-L8 `@{-1}`, git 읽기 경로 타임아웃(프로세스 그룹 kill 재사용) |
| v16-ui-a | `src/shell/{actions,api}.ts`, `src/shell/{RepoWorkspace,Toast,ConflictPanel,RebaseEditor,Toolbar,BranchSidebar,SidebarContextMenu,devApp}.tsx` | S-M4 리베이스 에디터 실패 시 재오픈, S-L1 Continue 더블클릭, S-L2 토스트 타이머 리셋, 오류 토스트가 성공 토스트에 밀려 사라지는 문제, `quoteArg`의 zsh `=` 접두, `deniedAccount` 힌트 표시, 스태시 sha 배선, 새 PendingKind 표시 |
| v16-ui-b | `src/shell/{CommitBox,WipDetailPanel,DiffPanel}.tsx`, `src/shell/hunks.ts`, `tests/**`, `tsconfig*.json` | S-M3 amend 초안 유실, S-L3 다중 discard 취소 시 선택 유지, S-L4 커밋 중 입력 유실, P-M1 new/deleted 파일 부분 스테이징, P-L1 chmod 동반 스테이징, 해당 test:patch skip 해제, `tests/`를 타입 검사 범위에 포함 |

`model.rs`는 v16-history와 v16-exec가 **서로 다른 구조체만** 고친다. 다른 블록이라 머지가 겹치지 않는다.
동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`(scripts 포함). 새 npm/Rust 다운로드 금지.

## 공통 규칙
- 각 수정에 "수정 전 실패, 수정 후 통과" 테스트. Rust는 TempRepo 실레포, 프론트 로직은 Node 24 직접 실행 또는 test:patch
- 보고는 `~/leedo/gitlanes-audit-2026-10/handoff-<패키지>.md` (`/tmp` 금지)

---

# v0.16.1 - 남은 작은 버그 + 안 쓰던 기능 연결

> 2026-10-07. Windows 테스트 3개 수정(감독이 함), 오류 메시지 영어 통일, 비UTF-8 부분 스테이징, 리베이스 메뉴 로딩 상태,
> 3-way 충돌 비교 화면, 커밋 템플릿.

## 테스트 픽스처 규칙 (Windows 정식 지원 전까지, 모든 패키지)

CI는 macOS에서만 돌고 Windows는 릴리스 때 처음 테스트된다. v0.15.0, v0.15.1, v0.16.0이 모두 이 이유로 Windows 빌드를 놓쳤다.
**Windows에서 만들 수 없는 픽스처를 쓰는 테스트는 처음부터 `#[cfg(not(windows))]`를 붙이고 이유를 한 줄 적는다.**

- 파일명 금지 문자: `* ? " < > : |`, 그리고 이름 끝의 공백과 마침표(Windows가 잘라 버린다)
- 줄바꿈: 내용을 바이트로 비교하면 `core.autocrlf`에 흔들린다. TempRepo는 `autocrlf=false`로 고정돼 있다
- 경로 구분자 `\`, 대소문자 무시 파일시스템, 실행 권한 비트

같은 수정을 Windows에서도 지킬 수 있는 다른 픽스처(예: `[`는 허용)가 있으면 그쪽 테스트를 함께 둔다.

## 계약 변경 (types.ts, 감독이 반영함)

- `get_wip_file_diff -> WipDiff { text, encoding: "utf8" | "latin1" }` (기존 string에서 바뀜). 내용이 UTF-8이 아니면 latin1로 디코딩
- `git_apply_patch(path, patch, cached, reverse, encoding)`. latin1이면 Rust가 각 글자(0~255)를 바이트로 되돌려 stdin에 쓴다. 255를 넘는 글자가 있으면 Err
- 프론트 `RepoActions.applyPatch`는 5번째 **선택 인자** `encoding?`을 받는다(기본 "utf8"). DiffPanel은 `diffEncoding?` **선택 prop**을 받는다. 두 UI 패키지가 서로를 기다리지 않게 둘 다 선택으로 둔다

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust16 | `src-tauri/**` | 사용자에게 보이는 오류 문구 영어 통일(Err 문자열, 우리가 만드는 stderr), `WipDiff` 반환, `git_apply_patch` encoding |
| ui16-a | `src/shell/{api,actions}.ts`, `src/shell/{RepoWorkspace,ConflictPanel,CommitBox,devApp}.tsx`, 신규 `src/shell/ConflictCompare.tsx`, 신규 `src/shell/conflict.css` | `WipDiff` 배선, 리베이스 메뉴 로딩 상태, 3-way 충돌 비교 화면, 커밋 템플릿 |
| ui16-b | `src/shell/hunks.ts`, `src/shell/DiffPanel.tsx`, `tests/**` | latin1 diff로 부분 스테이징 허용, test:patch의 비UTF-8 skip 해제 |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm/Rust 다운로드 금지.
Rust 패키지는 하나라 공유 target 문제는 없지만, 감독도 같은 target을 쓰니 rust16은 `/Users/levit/leedo/target-rust16`을 쓴다.
보고: `~/leedo/gitlanes-audit-2026-10/handoff-<패키지>.md`. 세션이 자주 끊기니 **단계마다 커밋**한다(`wip:` 접두 가능).

---

# v0.17.0 - 자동 fetch, 작업 되돌리기, 그래프 다중 선택

> 2026-10-07. 감사 기능 공백 상위 3개. 테스트 픽스처 규칙(v0.16.1 절)은 계속 적용한다.

## 1. 자동 fetch

ahead/behind 배지가 수동 Fetch 전까지 낡아 있다. GitKraken은 기본 1분마다 fetch한다.

- 설정 `autoFetchMinutes`: 0(끔), 1, 5, 10, 15, 30. 기본 5. Preferences의 General 탭
- 활성 탭만, 창이 보일 때만. 쓰기가 진행 중이면 그 주기는 건너뛴다. 쓰기와 같은 직렬 큐로 실행해 사용자 작업과 겹치지 않게 한다
- `git_fetch(remote=null, prune=false, allRemotes=true, tags=false)`를 그대로 쓴다. 성공하면 조용히 새로고침
- 실패하면 토스트를 띄우지 않는다. `needsAuth`면 그 레포의 자동 fetch를 멈추고 툴바 Fetch 버튼에 작은 표시("Auto-fetch paused: sign-in needed")를 단다. 사용자가 수동 Fetch에 성공하면 다시 켠다. 그 밖의 실패는 3번 연속이면 같은 방식으로 표시
- Fetch 버튼 툴팁에 마지막 fetch 시각("Fetched 3 min ago")

## 2. 작업 되돌리기 (types.ts `RefSnapshot`, `UndoKind`, `UndoEntry`)

- 되돌릴 수 있는 쓰기(UndoKind)는 액션 계층이 실행 전후로 `get_ref_snapshot`을 찍어 `UndoEntry`를 탭별 스택(메모리, 최대 20)에 쌓는다. 실패한 작업은 쌓지 않는다
- 툴바에 Undo 버튼(라벨은 `entry.label`), 단축키 ⌘Z(텍스트 입력에 포커스가 없을 때만, 모달이 열려 있으면 무시). Edit 메뉴의 Undo는 텍스트 편집용이라 건드리지 않는다
- 되돌리기는 확인 없이 실행하되 결과를 토스트로 알린다. `git_undo`가 상태 불일치로 거절하면 그 항목을 스택에서 버리고 이유를 보여준다
- 레포를 바꾸면 스택을 비운다

## 3. 그래프 다중 선택

GraphViewProps에 선택 prop 추가(전부 선택, 넘기지 않으면 지금과 같다):
```ts
/** 다중 선택. 커밋 행만(WIP, 스태시 제외). selectedSha는 그대로 "주 선택"이다 */
selectedShas?: string[];
/** ⌘/Ctrl 클릭은 토글, Shift 클릭은 주 선택부터 범위. 일반 클릭은 다중 선택을 비우고 onSelect */
onSelectionChange?: (shas: string[]) => void;
```

여러 커밋을 고르면:
- 우클릭 메뉴: Cherry-pick N commits(오래된 것부터), Revert N commits(최신부터), Squash N commits, Create patch files, Copy SHAs
- Squash는 현재 브랜치에서 연속된 커밋일 때만. 가장 오래된 선택의 부모를 base로 `get_rebase_steps`를 불러, 선택 범위가 목록 안에서 연속인지 확인하고, 가장 오래된 것은 pick, 나머지는 squash로 표시해 RebaseEditor를 연다(사용자가 확인하고 실행)
- 상세 패널은 커밋 하나 대신 선택 목록(짧은 sha, 제목, 작성자)과 위 동작 버튼

`src/shell/multiSelect.ts`(ui17-b)의 공개 API (ui17-a가 배선한다):
```ts
import type { CommitRow, RebaseStep } from "../types";
/** 그래프 행 순서 기준. 오래된 것이 먼저 */
export function orderOldestFirst(shas: string[], rows: CommitRow[]): string[];
/** 최신이 먼저 */
export function orderNewestFirst(shas: string[], rows: CommitRow[]): string[];
/** 가장 오래된 선택 커밋의 첫 부모. 로드 범위 밖이거나 루트면 null */
export function squashBase(shas: string[], rows: CommitRow[]): string | null;
/** get_rebase_steps 결과에 squash 표시. 선택이 목록 안에서 연속이 아니면 { error } */
export function markSquash(steps: RebaseStep[], shas: string[]): { steps: RebaseStep[] } | { error: string };
```
`src/shell/MultiCommitPanel.tsx`(ui17-b):
```ts
export interface MultiCommitPanelProps {
  rows: CommitRow[];               // 선택된 커밋들(그래프 순서)
  busy: boolean;
  onCherryPick(): void; onRevert(): void; onSquash(): void; onCreatePatch(): void; onCopyShas(): void;
  onClear(): void;
}
```

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust17 | `src-tauri/**` | `get_ref_snapshot`, `git_undo` |
| graph17 | `src/graph/**` | 다중 선택(⌘/Shift 클릭, 선택 행 강조, 키보드 Shift+↑↓ 확장) |
| ui17-a | `src/shell/{RepoWorkspace,Toolbar,Preferences,devApp,ShortcutsOverlay}.tsx`, `src/shell/{actions,api,prefs}.ts` | 자동 fetch, 되돌리기 스택과 버튼과 ⌘Z, 다중 선택 배선(메뉴, 상세 패널 전환, squash 흐름, patch 디렉토리 선택) |
| ui17-b | 신규 `src/shell/{multiSelect.ts,MultiCommitPanel.tsx,multi.css}` | 위 공개 API와 패널, 순수 함수 단위 검증 |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm/Rust 다운로드 금지. rust17은 `/Users/levit/leedo/target-rust17`.
**세션이 자주 끊긴다. 단계마다 커밋한다.** 추가 지시를 받으면 끝났을 때 한 줄로 알린다.

---

# v0.18.0 - 파일 히스토리, blame, 비교

> 2026-10-07. 감사 기능 공백 4, 5번(서브모듈 제외). 전부 읽기 전용이다. 테스트 픽스처 규칙(v0.16.1 절) 적용.

## 화면

- **파일 히스토리**: DiffPanel 머리에 "History" 버튼(커밋 diff와 WIP diff 모두). 그 파일을 바꾼 커밋 목록(rename 따라감). 항목을 누르면 그 커밋에서의 그 파일 diff
- **blame**: DiffPanel 머리에 "Blame" 버튼. 줄마다 왼쪽에 커밋(짧은 sha, 작성자, 상대 시각)을 구간 단위로 표시. 구간을 누르면 그래프에서 그 커밋으로 이동. WIP 파일은 워킹트리 기준(커밋 안 된 줄 표시)
- **비교**: 사이드바 브랜치 우클릭 "Compare with current branch", 그래프 다중 선택이 정확히 2개일 때 "Compare these commits". 비교 화면은 양쪽에만 있는 커밋 목록 두 개와 바뀐 파일 목록. 파일을 누르면 세 점 diff
- 히스토리, blame, 비교 화면은 상세 패널 자리(오른쪽) 또는 diff 영역(가운데)에 뜬다. 배치는 ui18-a가 기존 패널 흐름에 맞춰 정한다

## 공개 API (ui18-b 부품, ui18-a 배선)

```ts
// src/shell/FileHistoryPanel.tsx
export interface FileHistoryPanelProps {
  file: string;
  entries: FileHistoryEntry[] | null;   // null이면 로딩
  error: string | null;
  selectedSha: string | null;
  onSelect(entry: FileHistoryEntry): void;
  onClose(): void;
}
// src/shell/BlameView.tsx
export interface BlameViewProps {
  file: string;
  blame: BlameResult | null;            // null이면 로딩
  error: string | null;
  dateMode: "absolute" | "relative";
  onJumpToCommit(sha: string): void;    // uncommitted 구간은 부르지 않는다
  onClose(): void;
}
// src/shell/ComparePanel.tsx
export interface ComparePanelProps {
  baseLabel: string;                    // "main", "a1b2c3d" 같은 표시용
  headLabel: string;
  result: CompareResult | null;         // null이면 로딩
  error: string | null;
  openFilePath: string | null;
  onOpenFile(file: FileChange): void;
  onSelectCommit(sha: string): void;
  onSwap(): void;                       // base와 head 맞바꾸기
  onClose(): void;
}
// src/shell/DiffPanel.tsx 에 선택 prop 추가
onShowHistory?: () => void;   // 있으면 머리에 History 버튼
onShowBlame?: () => void;     // 있으면 머리에 Blame 버튼
```

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust18 | `src-tauri/**` | `get_file_history`, `get_blame`, `compare_refs`, `get_compare_file_diff` |
| ui18-b | 신규 `src/shell/{FileHistoryPanel,BlameView,ComparePanel}.tsx`, 신규 `src/shell/history.css`, `src/shell/DiffPanel.tsx` | 위 부품과 DiffPanel 버튼 |
| ui18-a | `src/shell/{RepoWorkspace,BranchSidebar,SidebarContextMenu,devApp}.tsx`, `src/shell/api.ts` | 배선, 화면 전환, 메뉴, mock |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. rust18은 `/Users/levit/leedo/target-rust18`.
**세션이 자주 끊긴다. 단계마다 커밋하고, 추가 지시는 끝나면 한 줄로 알린다.**

---

# v0.18.1 - 기존 기능 한계 정리

> 2026-10-08. v0.17, v0.18 릴리스 노트의 "알려진 한계"와 v0.16 handoff의 범위 밖 항목. 새 화면 없음. 테스트 픽스처 규칙(v0.16.1 절) 적용.

## 계약 변경 (types.ts, 감독이 반영함)

- `RefSnapshot.upstreams: Record<string, BranchUpstream>` 필수 필드 추가. `sameSnapshot`, `still_after` 같은 "바뀐 ref" 판단에는 넣지 않는다
- `CompareResult.truncated` 삭제 → `onlyInHeadTruncated`, `onlyInBaseTruncated`
- `get_commit_template` 반환이 `string | null`에서 `CommitTemplate | null`(`text`, `commentPrefix`)로

## 항목

### Rust (rust181)

1. **되돌리기 경쟁 보호**: commit, amend, reset 되돌리기의 ref 이동을 `update-ref -m "undo (GitLanes)" <HEAD 브랜치 또는 --no-deref HEAD> <before.headSha> <after.headSha>`로 바꾼다. mixed는 이어서 `reset --mixed -q`, hard는 `reset --hard -q`(둘 다 대상 없이 HEAD 기준). soft, commit, amend는 ref 이동만(= 기존 `reset --soft`와 같은 결과). 테스트는 "검사 통과 뒤 ref가 움직이면 거절"을 옛 값 불일치로 재현한다
2. **브랜치 upstream 복원**: `get_ref_snapshot`이 `upstreams`를 채운다(`git config -z --get-regexp` 한 번, 다른 둘과 병렬). 브랜치 이름에 `.`이 있어도 키를 바르게 자른다. deleteBranch, renameBranch 되돌리기는 되살린 브랜치의 before 설정을 쓰고, 되돌리면서 지운 브랜치의 설정을 지운다. 설정 쓰기는 ref 쓰기가 성공한 뒤에만
3. **checkout 되돌리기의 추적 브랜치**: checkout 전후로 새로 생긴 로컬 브랜치가 있으면 HEAD를 돌린 뒤 옛 값 인자로 지우고 upstream 설정도 지운다. 그 브랜치가 그 사이 움직였으면 지우지 않는다(HEAD 복원은 그대로 성공, 메시지로 알림은 선택)
4. **비교 목록별 truncated**: 위 계약대로
5. **커밋 템플릿 주석 접두**: 위 계약대로. `core.commentChar=auto`는 "#"
6. **SSH 서명 실패**: `gpg.format=ssh`로 서명이 비밀번호 때문에 실패하면 gpg 실패와 같은 터미널 핸드오프 표시를 켠다. 실제 stderr 문구를 실측해서 판정하고, 테스트 픽스처는 비밀번호 걸린 ssh 키로 재현한다(ssh-keygen이 없으면 skip)

### UI (ui181)

1. **Esc 순서**: 다중 선택 상태에서 비교를 열고 Esc를 누르면 비교만 닫히고 다중 선택 패널로 돌아온다. 두 번째 Esc에서 다중 선택이 풀린다. 지금은 GraphView의 keydown과 RepoWorkspace의 window 핸들러가 같은 Esc에 둘 다 반응한다
2. **파일 히스토리 포커스**: 패널을 열면 목록(`.hp-list`)에 포커스가 가서 바로 ↑↓, Enter가 먹는다. 히스토리 항목을 골라 diff가 열려도 포커스는 목록에 남는다
3. **비교 "+more"**: 목록별 플래그로 정확히 표시(`historyModel.truncatedLists` 정리, 테스트 갱신)
4. **커밋 템플릿**: `CommitBox`가 `commentPrefix`로 주석 줄을 지운다(`stripTemplateComments` 시그니처 변경, 기존 동작은 "#"일 때와 같아야 함)
5. mock(devApp)을 새 계약에 맞춘다: `upstreams`, 비교 플래그 둘, 템플릿 객체. `?commentChar=;` 같은 쿼리로 다른 접두 확인 경로를 둔다

## 하지 않는 것

- `get_compare_file_diff`가 호출마다 merge-base를 다시 구하는 것: 수 ms라 계약을 바꿀 가치가 없다
- `test:patch`의 skip 1(낡은 diff): UI의 `contentToken`이 막는 경우라 그대로 둔다

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust181 | `src-tauri/**` | Rust 1~6 |
| ui181 | `src/shell/{RepoWorkspace,devApp,CommitBox,ComparePanel,FileHistoryPanel}.tsx`, `src/shell/{api,historyModel,actions}.ts`, `tests/history-model.test.mts`, `src/graph/GraphView.tsx`(Esc 처리만) | UI 1~5 |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm/Rust 다운로드 금지. rust181은 `/Users/levit/leedo/target-rust181`.
**세션이 자주 끊긴다. 단계마다 커밋하고, 추가 지시는 끝나면 한 줄로 알린다.**

---

# v0.19.0 - 서브모듈

> 2026-10-08. 감사 기능 공백의 마지막 항목. 최상위 서브모듈만 다룬다(중첩은 그 서브모듈을 새 탭으로 열어서 본다). 서브모듈 추가와 제거는 이번 범위가 아니다. 테스트 픽스처 규칙(v0.16.1 절) 적용.

## 화면

- **사이드바 SUBMODULES 구간**: 브랜치, 태그, 스태시 구간과 같은 모양. 서브모듈이 없으면 구간을 숨긴다. 항목은 경로와 상태 표시(uninitialized, moved, conflict, dirty). 더블클릭 또는 메뉴 "Open Submodule"은 새 탭으로 연다(uninitialized면 비활성). 메뉴 "Initialize"(uninitialized일 때) / "Update to Recorded Commit"(moved일 때), "Copy Path". 구간 머리에 "Update All"
- **서브모듈 포인터 변경 보기**: 커밋 상세, WIP(staged, unstaged), 비교의 파일 목록에서 `submodule: true` 항목을 누르면 가운데 diff 자리에 텍스트 diff 대신 SubmoduleChangePanel이 뜬다. "old → new" 짧은 sha, 새로 들어온 커밋과 되감긴 커밋 목록, unstaged면 dirty 안내, 읽을 수 없으면(available=false) 안내와 "Initialize" 버튼(uninitialized일 때만), "Open Submodule" 버튼
- **파일 행**: `submodule: true` 항목은 서브모듈 아이콘. hunk 스테이징, History, Blame 없음. 파일 단위 stage/unstage는 그대로(gitlink를 add). unstaged 서브모듈의 "Discard" 자리에는 "Update to Recorded Commit"(= `git_submodule_update([path], false)`, ConfirmDialog)
- **ConfirmDialog**: update 대상 중 moved가 있으면 "서브모듈 HEAD를 기록된 커밋으로 옮긴다. 지금 HEAD(<짧은 sha>)는 서브모듈 reflog에 남는다". dirty면 "git이 겹치는 파일은 거절한다"도 함께

## Rust (rust19)

1. `get_submodules`: `.gitmodules`(`config -f .gitmodules -z --get-regexp`), `submodule status`, 상위 `status --porcelain=v2 -z`의 서브모듈 플래그(S...)를 조합. 서브모듈 수에 비례해 git 프로세스가 늘지 않게 한다(`submodule status`가 내부에서 도는 것은 허용). `.gitmodules`가 없으면 git을 더 부르지 않고 `[]`
2. `FileChange.submodule`: `--raw`의 모드(160000)로 채운다. 커밋 상세, WIP staged/unstaged, compare_refs 모두. serde는 false면 생략해도 된다
3. `get_submodule_change`: source별 old/new는 계약 주석대로. 서브모듈 저장소 경로는 `git -C <path>/<subPath>`가 아니라 상위 레포의 `rev-parse --git-path modules/<name>` 또는 체크아웃 경로로 연다(초기화된 체크아웃이 있으면 그쪽). 커밋을 못 읽으면 available=false. limit+1로 truncated
4. `git_submodule_update`: 위 주석대로. 경로는 `validate_pathspec`을 거치고 `--` 뒤에 둔다
5. **사용자 설정 차단**: 우리가 텍스트 diff를 만드는 모든 diff 호출에 `--submodule=short`를 고정한다(`diff.submodule=log`면 출력 모양이 바뀐다). 반대로 `submodule.<name>.ignore`, `diff.ignoreSubmodules`는 레포 의도라 존중한다(status, diff에서 덮지 않는다). 무엇을 고정하고 무엇을 존중했는지 handoff에 적는다
6. 기존 `reject_submodules`(discard 거절) 문구는 "Update to Recorded Commit"을 안내하게 고친다

## 공개 API (ui19-b 부품, ui19-a 배선)

```ts
// src/shell/SubmoduleList.tsx (사이드바 구간 안쪽 내용. 구간 머리와 접기는 BranchSidebar 몫)
export interface SubmoduleListProps {
  submodules: SubmoduleInfo[];
  selectedPath: string | null;
  busy: boolean;                                   // 쓰기 중이면 버튼 비활성
  onOpen(sub: SubmoduleInfo): void;                // 새 탭. uninitialized면 부르지 않는다
  onSelect(sub: SubmoduleInfo): void;
  onContextMenu(sub: SubmoduleInfo, x: number, y: number): void;
}
// src/shell/SubmoduleChangePanel.tsx (DiffPanel 자리)
export interface SubmoduleChangePanelProps {
  path: string;
  change: SubmoduleChange | null;                  // null이면 로딩
  error: string | null;
  info: SubmoduleInfo | null;                      // get_submodules에서 찾은 항목. 없으면 null(삭제된 서브모듈 등)
  dateMode: "absolute" | "relative";
  onOpenSubmodule(): void;                         // info가 있고 uninitialized가 아닐 때만 버튼
  onInitialize(): void;                            // info.state가 uninitialized일 때만 버튼
  onClose(): void;
}
// src/shell/FileRow.tsx: file.submodule이면 아이콘만 바꾼다(props 변경 없음)
```

## 배선 (ui19-a)

- `App.tsx`: `RepoWorkspaceProps`에 `openInNewTab(path: string): void` 추가(기존 `openInTab` 재사용, 이미 열린 레포면 그 탭으로)
- `get_submodules`는 레포를 열 때, refreshAll 때, WIP 폴링 결과가 바뀔 때 다시 읽는다(useSoftLoad처럼 깜빡임 없이). 폴링 주기마다 새로 부르지 않는다
- 서브모듈 경로는 `<repo>/<sub.path>`. 탭 라벨은 기존 규칙(폴더 이름)
- devApp mock: 서브모듈 3개(ok, moved+dirty, uninitialized), 커밋 하나에 gitlink 변경, WIP unstaged에 gitlink. `?noSubmodules=1`이면 빈 배열

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust19 | `src-tauri/**` | Rust 1~6 |
| ui19-b | 신규 `src/shell/{SubmoduleList,SubmoduleChangePanel}.tsx`, 신규 `src/shell/submodule.css`, `src/shell/FileRow.tsx` | 위 부품과 아이콘 |
| ui19-a | `src/App.tsx`, `src/shell/{RepoWorkspace,BranchSidebar,SidebarContextMenu,WipDetailPanel,CommitDetailPanel,ActionDialogs,devApp}.tsx`, `src/shell/{api,actions}.ts` | 배선, 메뉴, 확인 대화상자, mock. 부품 import는 마지막 단계(단독 빌드 깨짐 허용) |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm/Rust 다운로드 금지. rust19는 `/Users/levit/leedo/target-rust19`.
**세션이 자주 끊긴다. 단계마다 커밋하고, 추가 지시는 끝나면 한 줄로 알린다.**

---

# v0.20.0 - 서브모듈 추가, 제거

> 2026-10-08. v0.19에서 뺀 서브모듈 추가와 제거. 결과는 스테이지에 남고 커밋은 사용자가 한다. 테스트 픽스처 규칙(v0.16.1 절)과 v0.19 서브모듈 픽스처 규칙(테스트 git 호출에만 `-c protocol.file.allow=always`, `-c core.autocrlf=false -c core.eol=lf`) 적용.

## 화면

- **SUBMODULES 구간은 레포가 열려 있으면 늘 보인다**(서브모듈이 없으면 기존 `empty` 문구로). 머리 버튼은 "+"(Add Submodule). "Update All"(↻)은 서브모듈이 있을 때만 두 번째 머리 버튼으로 남긴다
- **Repository 메뉴 "Add Submodule…"**: 같은 대화상자를 연다(`menu:add-submodule`)
- **AddSubmoduleDialog**: URL, Path(URL 마지막 조각에서 `.git`을 뗀 값으로 미리 채우고, 사용자가 고치면 더는 따라가지 않음), Branch(선택). 확인은 URL과 Path가 비지 않을 때만. 실행은 fetch와 같은 busy, 실패 토스트, needsAuth 터미널 핸드오프. 성공하면 "Added <path>. Commit to record it." 토스트
- **서브모듈 메뉴 "Remove Submodule…"**: ConfirmDialog(danger). 문구에 "결과는 스테이지되고 커밋해야 기록된다", "서브모듈 git 디렉토리(.git/modules)는 남는다", dirty면 "서브모듈 안의 커밋 안 한 변경은 사라진다". dirty면 force=true, 아니면 false로 부른다. Rust가 force=false에 dirty를 만나 ok=false를 주면(그 사이 생긴 변경) 그 이유를 토스트로
- 두 작업 모두 되돌리기 스택에 넣지 않는다(워킹트리를 바꾸는 작업)

## Rust (rust20)

1. `git_submodule_add`, `git_submodule_remove`: 계약 주석대로. url은 `-`로 시작하면 Err, path는 `validate_pathspec`. remove의 dirty 판정은 v0.19 `get_submodules`와 같은 기준(추적 수정 또는 untracked)
2. remove는 두 단계(deinit, rm)라 deinit 성공 뒤 rm이 실패하면 상태가 반쯤 바뀐다. 실패한 단계와 남은 상태를 OpResult stderr에 사람이 읽게 적는다. `GIT_LITERAL_PATHSPECS`는 v0.19 update와 같은 규칙
3. `menu.rs`에 `repo:add-submodule` → `menu:add-submodule` 추가(Repository 메뉴, New Branch 근처)
4. 테스트: add 후 `.gitmodules`와 gitlink가 스테이지됨, 같은 경로 재추가 거절, `-`로 시작하는 url 거절, remove 후 스테이지 상태와 `.git/modules` 보존, dirty에서 force=false 거절과 git 미실행, force=true 성공. 로컬 경로 url은 테스트 git 호출에만 protocol 허용을 주는 방식으로(제품 코드에 넣지 않음). 핵심 가드 뮤테이션 표

## UI (ui20)

1. api.ts 래퍼 2개, `RepoActions.addSubmodule`, `RepoActions.removeSubmodule`(확인 문구 포함)
2. `AddSubmoduleDialog`(ActionDialogs.tsx, 기존 대화상자 모양과 키보드 관례, Path 자동 채움 규칙은 순수 함수로 빼서 테스트)
3. 사이드바 구간 늘 표시, 머리 버튼 둘, 서브모듈 메뉴에 Remove Submodule…
4. `menu:add-submodule` 리스너(활성 탭만, 기존 Repository 메뉴 이벤트와 같은 방식)
5. devApp mock: add는 store에 서브모듈을 추가하고 WIP staged에 `.gitmodules`와 gitlink, remove는 반대. `?fail=submodule_add&auth=1` 경로

## 소유권

| 패키지 | 소유 파일 | 항목 |
|---|---|---|
| rust20 | `src-tauri/**` | Rust 1~4 |
| ui20 | `src/App.tsx`, `src/shell/{RepoWorkspace,BranchSidebar,SidebarContextMenu,ActionDialogs,devApp}.tsx`, `src/shell/{api,actions}.ts`, 신규 `src/shell/submoduleAdd.ts`, 신규 `tests/submodule-add.test.mts` | UI 1~5 |

동결: `src/types.ts`, `src/constants.ts`, `CONTRACTS.md`, `package.json`. 새 npm/Rust 다운로드 금지. rust20은 `/Users/levit/leedo/target-rust20`.
**세션이 자주 끊긴다. 단계마다 커밋하고, 추가 지시는 끝나면 한 줄로 알린다.**

# v0.24.0 - discard 되돌리기, Discard all, discard 단축키

## 되돌리기 (types.ts `UndoKind` "discard", `UndoEntry.discard`, `WorkSnapshot`, `DiscardUndo`)

- 파일 discard(`git_discard`), hunk와 줄 discard(`git_apply_patch` cached=false reverse=true), untracked 삭제(`git_clean`)는 v0.17 되돌리기 스택에 들어간다. 툴바 Undo와 ⌘Z가 그대로 쓴다
- 액션 계층이 실행 전후로 `get_ref_snapshot`에 더해 `get_work_snapshot(path, files)`를 찍는다. 둘 중 하나라도 못 찍으면 되돌리기만 포기하고 discard는 한다
- `get_work_snapshot`: 인덱스는 `write-tree`, 워킹 트리는 git 디렉토리 안 인덱스 사본에 `add -A -- <files>` 후 `write-tree`. 실제 인덱스는 움직이지 않는다. 디스크에도 인덱스에도 없는 경로는 빼고 찍는다
- `git_undo`(kind "discard"): `files`의 내용이 지금도 `after`와 같을 때만 `before`로 되돌린다(`ls-tree` 비교). 다르면 git을 실행하지 않고 ok=false. `restoreIndex`면 인덱스도 되돌린다. discard가 되살린 파일(워킹 트리에서 지웠던 파일)은 다시 지운다
- 확인창은 그대로 띄우고, undo 줄 문구만 "Undo(⌘Z)로 되살린다"로 바꾼다
- 레포를 바꾸면 스택을 비우는 규칙은 같다. tree 객체는 어느 ref에도 걸리지 않아 `gc` 유예 기간(기본 2주) 동안 남는다

## 화면

- WIP Unstaged 머리: 아무것도 고르지 않았을 때 `Stage all` 옆에 `Discard all`(서브모듈 포인터 제외, area "worktree"). 확인창은 파일 discard와 같다
- WIP 행 버튼(stage, unstage, discard, update)과 선택분 discard 버튼은 글리프 대신 `src/shell/icons.tsx` SVG
- 단축키 Delete, ⌘⌫(Ctrl+Backspace): 파일 목록에서는 고른 파일(없으면 포커스한 행)을 그 그룹의 area로, diff에서는 고른 줄(없으면 머리 n/m의 hunk)을 워킹 트리에서 버린다. 항상 확인창을 거친다. staged diff에서는 아무것도 하지 않는다

@see docs/decisions.md#discard-되돌리기

## v0.25 확장 (머지된 브랜치 정리)

```
find_merged_branches(path) -> MergedScan
git_clean_merged(path, targets: CleanTarget[]) -> OpResult
```

- 기준 브랜치는 `origin/HEAD`, 없으면 `origin/main`, `origin/master`, `main`, `master` 순서다. 못 찾으면 `base: null`, 빈 목록
- 후보에서 빼는 것: 기준 브랜치와 같은 이름의 로컬 브랜치, git의 첫 워크트리와 지금 연 워크트리에 체크아웃된 브랜치
- `MergedReason`: `inBase`(tip이 기준에 있음), `squashed`(브랜치 전체 diff의 patch-id가 기준 커밋 하나와 같음), `gone`(upstream이 지워졌지만 머지 근거 없음), `missing`(워크트리 폴더가 사라짐, 기록만 걷어냄). 여러 근거가 겹치면 이 순서로 앞의 것을 쓴다
- 다른 워크트리에 체크아웃된 브랜치는 그 워크트리를 같은 항목에 묶는다. rebase나 bisect 중이면 git 디렉토리에서 원래 브랜치를 읽는다
- `CleanBlock`: `dirty`(변경이나 untracked), `locked`, `busy`(rebase, bisect, merge, cherry-pick, revert 진행 중), `submodules`(초기화된 서브모듈), `unreachable`(폴더가 사라진 detached 워크트리의 HEAD가 어느 ref에도 없음). `git_clean_merged`도 지우기 직전에 같은 기준으로 다시 본다
- squashed는 일치한 기준 커밋이 그 브랜치의 merge-base 뒤에 있을 때만이다
- `git_clean_merged`: 인자를 전부 검사한 뒤 지운다. 항목마다 sha를 다시 확인한다. 워크트리는 `worktree remove`(--force 없음), 브랜치는 `update-ref -d <ref> <sha>` 후 `config --remove-section branch.<name>`. 남은 워크트리에 체크아웃된 브랜치는 지우지 않는다. 실패한 항목은 stderr에 `<이름>: <이유>` 한 줄씩, 그사이 지운 것은 그 아래 `Done:` 뒤에 적는다. 하나라도 실패하면 ok=false
- ui-shell: 사이드바 Local 헤더의 ✂ 버튼이 `CleanMergedDialog`를 연다. 열 때와 "Fetch and rescan" 모두 `git_fetch(prune=true)` 뒤 찾는다. 원격이 없으면 fetch를 건너뛰고, fetch가 실패해도 지금 있는 ref로 찾는다. 기본 체크는 `gone`이 아니고 막히지 않은 항목. 실행은 `deleteBranch` 종류 Undo 하나로 쌓여 지운 브랜치를 한 번에 되살린다. 일부가 실패해도 ref가 바뀌었으면 쌓는다(`RunSpec.undo.keepOnFailure`). "Select all merged"는 gone을 고르지 않는다. 걷어낸 워크트리 폴더는 되살리지 않는다
- `WorktreeInfo.isLocked` 추가
