// 모서리 반경과 z-index는 src/tokens.css의 토큰으로만 쓴다. src의 CSS 선언과 TS/TSX의 인라인 스타일을 본다.
//
// 실행: node tests/style-tokens.test.mts   (Node 24+, 또는 22.18+. TS 직접 실행)
// 종료 코드: 위반이 하나라도 있으면 1.
// @see docs/design-system.md "모서리 반경", "겹침 순서 (z-index)"

import { readdirSync, readFileSync } from "node:fs";
import process from "node:process";

const TOKENS = "src/tokens.css";

/** 숫자로 두는 반경. 검색어 강조는 한 글자만 칠할 때 4px이면 타원처럼 보여 2px로 둔다 */
const RADIUS_EXCEPTIONS = [
  { path: "src/graph/graph.css", selector: ".gl-mark", value: "2px" },
  { path: "src/shell/panels.css", selector: ".qs-item mark, .fr-cell mark", value: "2px" },
  { path: "src/shell/sidebar.css", selector: ".sb-mark", value: "2px" },
];

/** 배포 번들에 들어가지 않는 개발용 하네스. 인라인 스타일 검사에서만 뺀다 */
const INLINE_EXCLUDED = ["src/graph/demo.tsx"];

/** 토큰 말고 어디서나 쓰는 값. 50%는 원, 0은 맞닿는 모서리다 */
const RADIUS_VALUE = /^(var\(--radius-[\w-]+\)|0|50%)$/;
/** 1~4는 한 화면 조각 안에서만 앞뒤를 가린다 */
const Z_VALUE = /^(var\(--z-[\w-]+\)|auto|[0-4])$/;

const failures: string[] = [];
const defined = new Set<string>();
const used = new Set<string>();
const seenExceptions = new Set<number>();
let declarations = 0;

/** 주석을 지우되 줄 번호가 밀리지 않게 줄바꿈은 남긴다 */
function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));
}

function scanCss(path: string, css: string): void {
  // 선언은 ";"나 "}"로 끝난다. 앞쪽 "{"까지가 셀렉터다
  for (const match of css.matchAll(/([\w-]+)\s*:\s*([^;{}]+)(?=[;}])/g)) {
    const property = match[1].toLowerCase();
    const value = match[2].replace(/\s*!important\s*$/i, "").trim().replace(/\s+/g, " ");
    const isRadius = /^(-webkit-)?border-([a-z]+-)*radius$/.test(property);
    if (!isRadius && property !== "z-index") continue;
    declarations += 1;

    const before = css.slice(0, match.index);
    const open = before.lastIndexOf("{");
    const start = Math.max(before.lastIndexOf("}", open), before.lastIndexOf("{", open - 1), before.lastIndexOf(";", open)) + 1;
    const selector = before.slice(start, open).trim().replace(/\s+/g, " ");
    const exception = RADIUS_EXCEPTIONS.findIndex(
      (item) => isRadius && item.path === path && item.selector === selector && item.value === value,
    );
    if (exception >= 0) {
      seenExceptions.add(exception);
      continue;
    }

    const ok = isRadius
      ? value.split(/[\s/]+/).every((part) => RADIUS_VALUE.test(part))
      : Z_VALUE.test(value);
    if (!ok) {
      const line = before.split("\n").length;
      failures.push(`${path}:${line}  ${selector} { ${property}: ${value} }  토큰을 쓴다`);
    }
  }
}

const files = readdirSync("src", { recursive: true })
  .map((name) => `src/${name.replace(/\\/g, "/")}`)
  .filter((path) => /\.(css|tsx?)$/.test(path));

for (const path of files) {
  const text = readFileSync(path).toString("utf8");
  const code = path.endsWith(".css") ? stripComments(text) : text;

  for (const match of code.matchAll(/var\(\s*(--(?:radius|z)-[\w-]+)/g)) used.add(match[1]);
  if (path === TOKENS) {
    for (const match of code.matchAll(/(--(?:radius|z)-[\w-]+)\s*:/g)) defined.add(match[1]);
  }

  if (path.endsWith(".css")) {
    scanCss(path, code);
  } else if (!INLINE_EXCLUDED.includes(path)) {
    for (const match of code.matchAll(/\b(border\w*Radius|zIndex)["']?\s*[:=]\s*["'`]?-?[\d.]+/g)) {
      const line = code.slice(0, match.index).split("\n").length;
      failures.push(`${path}:${line}  ${match[0]}  인라인 스타일도 토큰을 쓴다`);
    }
  }
}

for (const name of used) if (!defined.has(name)) failures.push(`${name}  ${TOKENS}에 정의가 없다`);
for (const name of defined) if (!used.has(name)) failures.push(`${name}  쓰는 곳이 없다`);
RADIUS_EXCEPTIONS.forEach((item, index) => {
  if (!seenExceptions.has(index)) failures.push(`${item.path} ${item.selector}  예외 목록에 있지만 선언이 없다`);
});
if (declarations === 0 || defined.size === 0) failures.push("검사할 선언이나 토큰을 찾지 못했다");

if (failures.length > 0) {
  console.error(`스타일 토큰 검사 실패 ${failures.length}건\n`);
  for (const failure of failures) console.error(`  ${failure}`);
  process.exitCode = 1;
} else {
  console.log(`스타일 토큰 검사 통과 (선언 ${declarations}개, 토큰 ${defined.size}개)`);
}
