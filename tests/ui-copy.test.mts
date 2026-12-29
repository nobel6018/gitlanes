// 화면 문구는 영어로 쓴다. src의 .ts, .tsx에서 주석을 뺀 코드에 한글이 있으면 실패한다.
// 정규식으로 주석을 걷어내면 URL의 "//"나 여러 줄 JSX 텍스트에서 틀리므로 TypeScript 파서로 토큰을 본다.
//
// 실행: node tests/ui-copy.test.mts   (Node 24+, 또는 22.18+. TS 직접 실행)
// 종료 코드: 한글이 하나라도 있으면 1.
// @see docs/design-system.md "글자"

import { existsSync, readdirSync, readFileSync } from "node:fs";
import process from "node:process";
import ts from "typescript";

/** 배포 번들에 들어가지 않는 개발용 mock과 하네스. 앱 파일은 여기에 넣지 않는다 */
const EXCLUDED = [
  "src/graph/mock.ts",
  "src/graph/demo.tsx",
  "src/devMock.tsx",
  "src/shell/devApp.tsx",
];

const HANGUL = /[\u1100-\u11ff\u3130-\u318f\ua960-\ua97f\uac00-\ud7ff]/;

const failures: string[] = [];

function scan(path: string): void {
  const text = readFileSync(path).toString("utf8");
  const kind = path.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
  const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, kind);

  function visit(node: ts.Node): void {
    ts.forEachChild(node, visit);
    // 토큰만 본다. 빈 블록 같은 묶음 노드는 getText에 안쪽 주석이 딸려 온다
    const token = ts.isToken(node) ? node.getText(source) : "";
    const at = token.search(HANGUL);
    if (at >= 0) {
      const { line } = source.getLineAndCharacterOfPosition(node.getStart(source) + at);
      failures.push(`${path}:${line + 1}  ${token.trim()}`);
    }
  }
  visit(source);
}

for (const path of EXCLUDED) {
  if (!existsSync(path)) failures.push(`${path}  제외 목록에 있지만 파일이 없다`);
}

const files = readdirSync("src", { recursive: true })
  .map((name) => `src/${name.replace(/\\/g, "/")}`)
  .filter((path) => /\.tsx?$/.test(path) && !EXCLUDED.includes(path));

if (files.length === 0) failures.push("src에서 검사할 파일을 찾지 못했다");
files.forEach(scan);

if (failures.length > 0) {
  console.error(`화면 문구 검사 실패 ${failures.length}건. 화면 문구는 영어로 쓴다\n`);
  for (const failure of failures) console.error(`  ${failure}`);
  process.exitCode = 1;
} else {
  console.log(`화면 문구 검사 통과 (파일 ${files.length}개)`);
}
