// 토스트 자동 닫힘 타이머(src/shell/dismissTimer.ts) 단위 테스트. 가짜 시계로 돌려 기다리지 않는다.
//
// 실행: node tests/dismiss-timer.test.mts   (Node 24+, 또는 22.18+. TS 직접 실행)
// 종료 코드: 실패가 하나라도 있으면 1.

import process from "node:process";
import { createDismissTimer, type TimerClock } from "../src/shell/dismissTimer.ts";

let assertions = 0;
const failures: string[] = [];

function eq(actual: unknown, expected: unknown, what: string): void {
  assertions += 1;
  if (actual !== expected) {
    failures.push(`${what}\n    expected ${String(expected)}\n    actual   ${String(actual)}`);
  }
}

function fakeClock() {
  let time = 0;
  let seq = 0;
  const pending = new Map<number, { at: number; fn: () => void }>();
  const clock: TimerClock = {
    now: () => time,
    set: (fn, ms) => {
      seq += 1;
      pending.set(seq, { at: time + ms, fn });
      return seq;
    },
    clear: (id) => {
      pending.delete(id);
    },
  };
  const advance = (ms: number) => {
    time += ms;
    for (const [id, job] of [...pending]) {
      if (job.at <= time) {
        pending.delete(id);
        job.fn();
      }
    }
  };
  return { clock, advance, pending };
}

function setup(ms: number) {
  const { clock, advance, pending } = fakeClock();
  const state = { closed: 0 };
  const timer = createDismissTimer(ms, () => (state.closed += 1), clock);
  return { timer, advance, pending, state };
}

{
  const { advance, state } = setup(3000);
  advance(2999);
  eq(state.closed, 0, "수명 전에는 닫지 않는다");
  advance(1);
  eq(state.closed, 1, "수명이 되면 한 번 닫는다");
}
{
  const { timer, advance, state } = setup(3000);
  advance(1000);
  timer.hold("hover");
  advance(60_000);
  eq(state.closed, 0, "멈춘 동안에는 닫지 않는다");
  timer.release("hover");
  advance(1999);
  eq(state.closed, 0, "풀리면 남은 2초를 이어서 센다");
  advance(1);
  eq(state.closed, 1, "남은 시간이 지나면 닫는다");
}
{
  const { timer, advance, state } = setup(3000);
  timer.hold("hover");
  timer.hold("focus");
  timer.release("hover");
  advance(10_000);
  eq(state.closed, 0, "포커스가 남아 있으면 마우스가 벗어나도 멈춰 있다");
  timer.release("focus");
  advance(3000);
  eq(state.closed, 1, "둘 다 풀리면 닫는다");
}
{
  const { timer, advance, pending, state } = setup(3000);
  timer.release("focus");
  timer.release("hover");
  eq(pending.size, 1, "멈춘 적 없이 풀어도 타이머가 겹치지 않는다");
  advance(3000);
  eq(state.closed, 1, "멈춘 적 없이 풀어도 제때 한 번 닫는다");
}
{
  const { timer, advance, pending, state } = setup(3000);
  timer.hold("hover");
  timer.dispose();
  timer.release("hover");
  eq(pending.size, 0, "정리한 뒤에는 풀어도 다시 돌지 않는다");
  advance(3000);
  eq(state.closed, 0, "정리한 뒤에는 닫지 않는다");
}

for (const f of failures) console.log(`FAIL ${f}`);
console.log(`${assertions - failures.length}/${assertions} assertions passed`);
if (failures.length > 0) process.exitCode = 1;
