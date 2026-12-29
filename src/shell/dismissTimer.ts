// 토스트 자동 닫힘 타이머. 멈추면 남은 시간을 간직했다가 이어서 센다.
// React와 DOM을 모르게 두어 tests/dismiss-timer.test.mts가 가짜 시계로 돌린다.

/** 멈추는 까닭. 둘 다 풀려야 다시 돈다 */
export type HoldReason = "hover" | "focus";

export interface TimerClock {
  now: () => number;
  set: (fn: () => void, ms: number) => number;
  clear: (id: number) => void;
}

export interface DismissTimer {
  hold: (reason: HoldReason) => void;
  release: (reason: HoldReason) => void;
  dispose: () => void;
}

const browserClock: TimerClock = {
  now: () => performance.now(),
  set: (fn, ms) => window.setTimeout(fn, ms),
  clear: (id) => window.clearTimeout(id),
};

/** 만들자마자 돌기 시작한다 */
export function createDismissTimer(
  ms: number,
  onDone: () => void,
  clock: TimerClock = browserClock,
): DismissTimer {
  const holds = new Set<HoldReason>();
  let remaining = ms;
  let running: { id: number; startedAt: number } | null = null;
  let ended = false;

  const run = () => {
    if (ended || running !== null || holds.size > 0) {
      return;
    }
    const id = clock.set(() => {
      ended = true;
      running = null;
      onDone();
    }, remaining);
    running = { id, startedAt: clock.now() };
  };

  const stop = () => {
    if (running === null) {
      return;
    }
    clock.clear(running.id);
    remaining = Math.max(0, remaining - (clock.now() - running.startedAt));
    running = null;
  };

  run();
  return {
    hold: (reason) => {
      holds.add(reason);
      stop();
    },
    release: (reason) => {
      holds.delete(reason);
      run();
    },
    dispose: () => {
      ended = true;
      stop();
    },
  };
}
