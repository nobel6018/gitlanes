# 디자인 시스템

GitLanes의 색, 폰트, 상태 표현 규칙입니다. 2026-11 Hallmark restyle(Console 테마, graphite)로 정했습니다.
레이아웃은 그대로 두고 시스템만 바꿨습니다.

## 파일 위치

| 무엇 | 어디 |
|------|------|
| 토큰 (색, 폰트, 모션, 반경, z-index) | `src/tokens.css` |
| 계약 변수 별칭, 전역 규칙 | `src/theme.css` (CONTRACTS.md의 변수 이름 유지) |
| 번들 폰트 | `src/assets/fonts/*.woff2` |
| 폰트 로드 대기 | `src/fonts.ts` `whenFontsReady()` (`src/main.tsx`, `src/shell/devApp.tsx`에서 호출) |
| 레인 색 | `src/constants.ts` `LANE_COLORS` |
| xterm 색 변환 | `src/shell/Terminal.tsx` `toSrgbHex()`, `readTheme()` |
| SVG 아이콘 | `src/shell/icons.tsx` |

## 색의 의미

바탕은 흑연색 3단계입니다. 탭바(`--color-paper-3`)가 가장 어둡고, 그래프(`--color-paper`)가 그 위, 사이드바와 패널(`--color-paper-2`)이 한 단계 밝습니다. 그림자 대신 이 명도 차이로 층을 나눕니다.

앰버(`--color-accent`)는 사람이 지금 하는 일에만 씁니다.

- 주 버튼 (Commit, 다이얼로그 확인, Open)
- 포커스 링
- 선택된 행 (앰버를 바탕에 16% 섞은 `--color-select`, 글자는 `--color-ink`)
- 활성 탭의 윗선

차가운 파랑(`--color-cool`)은 git이 쓴 값에 씁니다. sha, 링크, 켜진 토글(Diff View, Unified, Path)이 여기에 해당합니다.

초록과 빨강, 노랑(`--color-ok`, `--color-bad`, `--color-changed`)은 diff와 파일 상태에만 씁니다.

토스트는 초록과 빨강의 예외입니다. 성공은 `--color-ok`, 실패는 `--color-bad`를 16px 아이콘 바탕과 1px 테두리에 쓰고, 복사가 끝난 Copy 버튼은 `--color-ok`로 바뀝니다. 16px 아이콘이 성공과 실패의 색을 나르기 때문이고, 근거는 `src/theme.css` 위쪽의 `answered F5` 주석입니다. 안내와 진행 중 토스트는 중립색(`--color-rule-2`, `--color-ink`)이고 노랑은 토스트에 쓰지 않습니다.

### 하지 않는 것

- 앰버 바탕에 밝은 글자를 얹지 않습니다. 앰버 위의 글자는 항상 `--color-accent-ink`입니다
- 개수 배지(Pull/Push 개수 등)는 앰버가 아니라 중립색(`--color-rule-2` 바탕, `--color-ink` 글자)입니다
- 선택이나 포커스를 행 한쪽의 색 띠로 표시하지 않습니다. 행 전체 배경이나 전체 외곽선으로 표시합니다
- 메뉴 hover를 앰버로 칠하지 않습니다. `--color-rule` 바탕으로 한 단계만 올립니다
- 색 리터럴을 CSS에 쓰지 않습니다. 필요한 색은 `tokens.css`에 이름을 붙여 추가합니다

## 글자

| 역할 | 폰트 |
|------|------|
| UI, 커밋 메시지, 라벨 | Host Grotesk (한글은 Apple SD Gothic Neo, Noto Sans KR로 대체) |
| sha, 날짜, diff, 코드, 숫자 | Atkinson Hyperlegible Mono (`tabular-nums`, `slashed-zero`) |
| 터미널 | 시스템 monospace (프롬프트 글리프 호환) |

라벨, 컬럼 헤더, 섹션 제목은 대문자 변환이나 자간을 쓰지 않습니다. 본문보다 한 단계 작게, weight 500으로 씁니다. 기능 글자는 11px 아래로 내리지 않습니다.

화면 문구(토스트, 툴팁, aria-label, 빈 상태, 확인 창)는 영어로 씁니다. 주석과 문서는 한국어 그대로입니다. `npm run test:ui-copy`가 `src`의 한글 문자열을 막습니다.

예외가 하나 있습니다. ref pill(`.gl-pill`, `.gl-pill-more`)의 크기와 weight는 `src/graph/RefPills.tsx`의 canvas 측정 상수와 같아야 합니다. 한쪽만 바꾸면 "+N" 넘침 판정이 틀어집니다.

## 모서리 반경

| 토큰 | 값 | 쓰는 곳 |
|------|----|---------|
| `--radius-card` | 8px | 창과 떠 있는 카드. 다이얼로그, Preferences, 단축키 창, 빠른 전환, 토스트, 드롭 안내 |
| `--radius-pill` | 6px | 메뉴와 팝오버, 창이나 화면 안에서 목록을 감싸는 틀 |
| `--radius-chip` | 4px | 버튼, 입력칸, 메뉴 항목, 목록 행, 네모 배지, 안내 상자 |
| `--radius-round` | 999px | 양 끝이 반원인 것. 개수 배지, 브랜치 ref pill, 업데이트 pill, 스크롤바, 탭 놓을 자리 막대 |

이름과 달리 알약 모양에는 `--radius-pill`이 아니라 `--radius-round`를 씁니다. 버튼은 나란히 놓이는 입력칸과 모서리를 맞추려고 4px입니다. 안쪽 요소의 반경은 바깥보다 크게 하지 않습니다. 반원 모양 배지만 예외입니다.

숫자로 두는 값은 셋입니다.

- `50%`: 가로세로가 같은 원(아바타, 토스트 아이콘, 스피너)
- `0`: 붙어 있는 버튼의 맞닿는 모서리(`.act-main`, `.act-caret`)
- `2px`: 검색어 강조(`.gl-mark`, `.sb-mark`, `.qs-item mark`, `.fr-cell mark`). 한 글자만 칠할 때 4px이면 배경이 타원처럼 보입니다

## 겹침 순서 (z-index)

아래로 갈수록 앞에 옵니다.

| 토큰 | 값 | 쓰는 곳 |
|------|----|---------|
| `--z-popover` | 50 | ref 목록 팝오버 |
| `--z-scrim` | 60 | 다이얼로그 딤, 드롭 안내 |
| `--z-toolbar-menu` | 80 | 툴바 메뉴 |
| `--z-toast` | 100 | 토스트 |
| `--z-update-pill` | 150 | 업데이트 pill |
| `--z-tab-menu` | 180 | 탭 목록 메뉴 |
| `--z-context-menu` | 200 | 컨텍스트 메뉴, 탭 우클릭 메뉴 |

한 화면 조각 안에서만 앞뒤를 가리는 1~4(고정 헤더, 크기 조절 손잡이, 행 위 버튼)는 숫자로 씁니다. 5 이상은 토큰만 씁니다.

`npm run test:style-tokens`가 토큰 밖의 반경과 z-index 숫자, 정의가 없는 토큰, 쓰이지 않는 토큰을 막습니다. 예외를 더하려면 `tests/style-tokens.test.mts`의 `RADIUS_EXCEPTIONS`와 위 목록을 같이 고칩니다.

## 좁은 툴바

자리가 모자라면 툴바는 아래 순서로 하나씩 줄어듭니다. 버튼은 숨기거나 메뉴로 옮기지 않고, 높이와 줄 수도 그대로입니다.

1. 검색창 (320px에서 260px까지)
2. 커밋 개수
3. 레포와 브랜치 이름 말줄임 (짧은 이름은 그대로 두고 긴 이름부터, 64px까지)
4. 긴 Undo 문구 (200px에서 96px로)
5. HEAD, Refresh 글자
6. git 버튼 글자 (아이콘, 배지, ▾는 남음)
7. 여백, "no upstream" 힌트, 업데이트 배지의 버전. 이름도 64px 아래로 줄어듭니다
8. 검색창 (152px까지). 확대를 크게 켠 최소 창에서만 씁니다

필요한 폭이 이름과 배지에 따라 달라서 고정 폭으로 나누지 않습니다. `src/shell/Toolbar.tsx`의 `fitToolbar()`가 들어맞는 첫 단계를 `data-fit`에 적고, 모양은 `src/shell/shell.css`의 "좁은 툴바"에 있습니다. 글자가 접히는 버튼에는 `title`과 `aria-label`을 둡니다.

## 레인 색

`LANE_COLORS` 10개는 OKLCH 명도 76%, 채도 0.125로 맞춘 뒤 hex로 변환한 값입니다(파랑만 sRGB 범위 때문에 0.11). 색상 순서는 이전 팔레트와 같습니다. canvas와 `layout.ts`의 rgba 파싱이 hex를 전제하므로 hex로 둡니다.

## 상태

- 비활성: `opacity: 0.55`, `--color-muted` 글자, `cursor: not-allowed`, 그리고 네이티브 `disabled` 속성
- 포커스: `:focus-visible`에 2px `--color-focus` 외곽선, 바로 나타남. 입력창 테두리 색을 바꾸는 방식은 쓰지 않습니다
- 모션: `--dur-micro`, `--dur-short`만 씁니다. `prefers-reduced-motion`이면 전부 끕니다
