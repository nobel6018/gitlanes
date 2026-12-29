// 하단 내장 터미널. xterm.js + rust-core의 PTY(term_* command).
// 계약: CONTRACTS.md v0.16 "내장 터미널". repoPath당 PTY 1개를 유지하고,
// visible=false에서도 언마운트하지 않는다(display:none) — 스크롤백과 셸 상태를 살려둔다.
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import type { ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { LANE_COLORS } from "../constants";
import "@xterm/xterm/css/xterm.css";
import "./terminal.css";

export interface TerminalProps {
  repoPath: string;
  visible: boolean;
  onClose: () => void;
  /**
   * PTY 세션이 열리거나 닫힐 때 그 id를 올려준다. 셸이 이 id로 `term_write`를 직접 불러
   * 인증이 필요한 git 명령을 사용자의 진짜 셸에서 실행시킨다 (CONTRACTS.md v0.18).
   * 세션이 없으면 null이 온다.
   */
  onSession?: (id: string | null) => void;
}

type Status = "idle" | "opening" | "ready" | "exited" | "unavailable";

/** PTY가 열린 직후의 출력이 listen 등록 전에 지나갔을 때 프롬프트를 다시 그리게 하는 대기시간(ms) */
const PROMPT_NUDGE_MS = 400;

/** xterm은 CSS 변수를 못 받고 oklch()도 해석하지 못한다.
 *  컨테이너에서 토큰 값을 읽고, 1x1 canvas에 칠해 sRGB hex로 바꿔 넘긴다.
 *  @see docs/design-system.md */
function toSrgbHex(color: string, fallback: string): string {
  const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  if (!ctx || color === "") {
    return fallback;
  }
  ctx.fillStyle = fallback;
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
  return `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

function readTheme(host: HTMLElement): ITheme {
  const style = getComputedStyle(host);
  const read = (name: string, fallback: string) =>
    toSrgbHex(style.getPropertyValue(name).trim(), fallback);
  const bg = read("--bg-content", "#16191D");
  const fg = read("--fg-1", "#D3D7DD");
  const accent = read("--accent", "#F2B94B");
  return {
    background: bg,
    foreground: fg,
    cursor: accent,
    cursorAccent: bg,
    selectionBackground: read("--color-select-strong", "#4A4433"),
    black: bg,
    red: read("--deleted", "#F0807A"),
    green: read("--added", "#5FCB8A"),
    yellow: read("--modified", "#D7C66F"),
    blue: LANE_COLORS[4],
    magenta: LANE_COLORS[6],
    cyan: LANE_COLORS[0],
    white: fg,
    brightBlack: read("--fg-2", "#A5A9B0"),
    brightRed: LANE_COLORS[8],
    brightGreen: LANE_COLORS[2],
    brightYellow: LANE_COLORS[5],
    brightBlue: LANE_COLORS[4],
    brightMagenta: LANE_COLORS[3],
    brightCyan: LANE_COLORS[7],
    brightWhite: read("--color-ink", "#EFF1F4"),
  };
}

/**
 * 앱이 가져가야 하는 키인가. 터미널 토글(⌃`)과 ⌘ 조합(네이티브 메뉴·셸 단축키)만 해당한다.
 * 나머지는 전부 터미널 입력이다.
 */
function isAppShortcut(event: KeyboardEvent): boolean {
  if (event.metaKey) {
    return true;
  }
  return event.ctrlKey && !event.altKey && (event.key === "`" || event.code === "Backquote");
}

export function Terminal({ repoPath, visible, onClose, onSession }: TerminalProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<XTerm | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const idRef = useRef<string | null>(null);
  // 부모가 매 렌더 새 함수를 주더라도 세션 effect를 다시 돌리지 않으려고 ref에 담아 둔다
  const onSessionRef = useRef(onSession);
  onSessionRef.current = onSession;
  /** idRef와 부모 통지를 항상 같이 움직인다. 한쪽만 바꾸면 핸드오프가 죽은 id를 쓴다 */
  const setSessionId = useCallback((id: string | null) => {
    idRef.current = id;
    onSessionRef.current?.(id);
  }, []);
  const unlistenRef = useRef<UnlistenFn[]>([]);
  const openingRef = useRef(false);
  const disposedRef = useRef(false);
  const exitedRef = useRef(false);
  const sawDataRef = useRef(false);
  const nudgeRef = useRef<number | null>(null);
  const [status, setStatus] = useState<Status>("idle");
  /** 지금 보여줘야 할 레포. 아래 repoPath effect가 갱신한다 */
  const pathRef = useRef(repoPath);
  const visibleRef = useRef(visible);
  visibleRef.current = visible;

  /** 현재 세션의 이벤트 구독을 모두 해제한다 */
  const dropListeners = useCallback(() => {
    for (const unlisten of unlistenRef.current) {
      unlisten();
    }
    unlistenRef.current = [];
  }, []);

  const closeSession = useCallback(() => {
    dropListeners();
    if (nudgeRef.current !== null) {
      window.clearTimeout(nudgeRef.current);
      nudgeRef.current = null;
    }
    const id = idRef.current;
    setSessionId(null);
    if (id !== null) {
      // 실패해도 할 수 있는 게 없다 (앱 종료 시 rust가 전부 kill 한다)
      void invoke("term_close", { id }).catch(() => undefined);
    }
  }, [dropListeners]);

  const openSession = useCallback(async () => {
    const term = termRef.current;
    if (term === null || openingRef.current || idRef.current !== null) {
      return;
    }
    openingRef.current = true;
    exitedRef.current = false;
    sawDataRef.current = false;
    setStatus("opening");
    // 세션을 여는 동안 탭의 레포가 바뀌면 이 세션은 옛 레포 디렉토리의 셸이다.
    // 그대로 채택하면 헤더는 새 레포인데 명령은 옛 레포에서 돈다 (audit-state H1 시나리오 3)
    const requested = repoPath;
    const stale = () => pathRef.current !== requested;
    let discarded = false;
    try {
      fitRef.current?.fit();
      const id = await invoke<string>("term_open", {
        path: repoPath,
        cols: term.cols,
        rows: term.rows,
      });
      if (disposedRef.current || stale()) {
        void invoke("term_close", { id }).catch(() => undefined);
        discarded = !disposedRef.current;
        return;
      }
      setSessionId(id);
      const onData = await listen<string>(`term:data:${id}`, (event) => {
        sawDataRef.current = true;
        termRef.current?.write(event.payload);
      });
      const onExit = await listen<number>(`term:exit:${id}`, (event) => {
        exitedRef.current = true;
        dropListeners();
        setSessionId(null);
        setStatus("exited");
        termRef.current?.write(
          `\r\n\x1b[2m[process exited: ${event.payload}] press Enter to restart\x1b[0m\r\n`,
        );
      });
      if (disposedRef.current || stale()) {
        // 리스너를 기다리는 사이 레포가 바뀌었다면 repoPath effect가 이미 이 id를 닫았다.
        // 여기서 리스너를 남기면 옛 세션의 늦은 exit 이벤트가 새 세션 상태를 지운다
        onData();
        onExit();
        if (idRef.current === id) {
          setSessionId(null);
        }
        void invoke("term_close", { id }).catch(() => undefined);
        discarded = !disposedRef.current;
        return;
      }
      unlistenRef.current.push(onData, onExit);
      setStatus("ready");
      // listen 등록 전에 첫 프롬프트가 지나갔을 수 있다. 아무 출력도 없으면 Enter로 한 번 깨운다
      nudgeRef.current = window.setTimeout(() => {
        nudgeRef.current = null;
        if (!sawDataRef.current && idRef.current !== null) {
          void invoke("term_write", { id: idRef.current, data: "\r" }).catch(() => undefined);
        }
      }, PROMPT_NUDGE_MS);
    } catch {
      // 하네스(비Tauri)에는 term_open이 없다
      if (!disposedRef.current) {
        setStatus("unavailable");
      }
    } finally {
      openingRef.current = false;
    }
    // 버린 세션 대신 지금 레포로 다시 연다. 열려 있는 동안 들어온 repoPath effect는
    // openingRef 때문에 새 세션을 열지 못했다
    if (discarded && visibleRef.current) {
      void openRef.current();
    }
  }, [repoPath, dropListeners]);

  // 최신 콜백을 ref로 들고 있어 xterm 인스턴스 생성 효과의 의존성을 비워 둔다
  // (repoPath가 바뀌어도 인스턴스는 유지하고 세션만 갈아 끼운다)
  const openRef = useRef(openSession);
  openRef.current = openSession;
  const closeRef = useRef(closeSession);
  closeRef.current = closeSession;

  // xterm 인스턴스는 마운트당 하나. 세션이 바뀌어도 재사용한다
  useLayoutEffect(() => {
    const host = hostRef.current;
    if (host === null) {
      return;
    }
    disposedRef.current = false;
    const term = new XTerm({
      fontFamily: 'ui-monospace, "SF Mono", SFMono-Regular, Menlo, Consolas, monospace',
      fontSize: 12.5,
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
      allowProposedApi: true,
      theme: readTheme(host),
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.loadAddon(new WebLinksAddon());
    term.open(host);
    termRef.current = term;
    fitRef.current = fit;

    // 앱 단축키(⌃`)만 xterm이 무시하게 한다. false를 돌려주면 xterm은 그 키를 처리하지 않고
    // 이벤트를 그냥 버블링시킨다 → 셸의 전역 핸들러가 받는다. 나머지 키는 전부 xterm 담당
    // (Backspace, 화살표, Ctrl+C, ⌘C/⌘V 복붙, 일반 문자 …)
    term.attachCustomKeyEventHandler((event) => !isAppShortcut(event));

    term.onData((data) => {
      const id = idRef.current;
      if (id === null) {
        // 종료된 세션에서 Enter를 누르면 새 세션을 연다
        if (exitedRef.current && (data === "\r" || data === "\n")) {
          term.reset();
          void openRef.current();
        }
        return;
      }
      void invoke("term_write", { id, data }).catch(() => undefined);
    });

    term.onResize(({ cols, rows }) => {
      const id = idRef.current;
      if (id !== null) {
        void invoke("term_resize", { id, cols, rows }).catch(() => undefined);
      }
    });

    return () => {
      disposedRef.current = true;
      closeRef.current();
      term.dispose();
      termRef.current = null;
      fitRef.current = null;
    };
  }, []);

  // 컨테이너 크기 변화 → fit (fit이 term.onResize를 거쳐 term_resize를 보낸다)
  useEffect(() => {
    const host = hostRef.current;
    if (host === null || typeof ResizeObserver === "undefined") {
      return;
    }
    const observer = new ResizeObserver(() => {
      if (host.clientHeight > 0 && host.clientWidth > 0) {
        try {
          fitRef.current?.fit();
        } catch {
          // 숨겨진 동안의 fit 실패는 무시
        }
      }
    });
    observer.observe(host);
    return () => observer.disconnect();
  }, []);

  // 보이게 되면 세션을 열고(없으면) 크기를 맞춘 뒤 포커스
  useEffect(() => {
    if (!visible) {
      return;
    }
    if (idRef.current === null && status !== "opening" && status !== "unavailable") {
      void openSession();
    }
    const raf = requestAnimationFrame(() => {
      try {
        fitRef.current?.fit();
      } catch {
        // 무시
      }
      termRef.current?.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [visible, status, openSession]);

  // repoPath가 바뀌면 이전 PTY는 버린다 (repoPath당 1개)
  useEffect(() => {
    if (pathRef.current === repoPath) {
      return;
    }
    pathRef.current = repoPath;
    closeSession();
    termRef.current?.reset();
    setStatus("idle");
  }, [repoPath, closeSession]);

  /**
   * 앱이 가로챌 키는 터미널 토글(⌃`) 하나뿐이다.
   * 이전 구현은 컨테이너 capture 단계에서 stopPropagation을 걸었는데, capture에서 전파를 끊으면
   * 이벤트가 xterm의 textarea까지 내려가지 못한다(capture는 위→아래로 흐른다).
   * 그래서 keydown으로 처리되는 Backspace/화살표/Delete가 전부 죽었다. 지금은
   * xterm이 먼저 키를 처리하게 두고(bubble 단계에서만 격리), 앱 단축키만 골라 흘려보낸다.
   */
  useEffect(() => {
    const host = hostRef.current;
    if (host === null) {
      return;
    }
    // bubble 단계: 이미 xterm(textarea)이 처리한 뒤라 터미널 입력을 방해하지 않는다.
    // preventDefault는 어디서도 부르지 않는다 (xterm의 keydown → onData 변환을 막으면 안 된다)
    const isolate = (event: KeyboardEvent) => {
      if (isAppShortcut(event)) {
        return;
      }
      event.stopPropagation();
    };
    host.addEventListener("keydown", isolate);
    return () => host.removeEventListener("keydown", isolate);
  }, []);

  return (
    <div className="term-root" style={visible ? undefined : { display: "none" }}>
      <div className="term-head">
        <span className="term-label">Terminal</span>
        <span className="term-path mono" title={repoPath}>
          {repoPath}
        </span>
        {status === "exited" && <span className="term-note">exited</span>}
        <button className="term-close" onClick={onClose} title="Close terminal" aria-label="Close terminal">
          ×
        </button>
      </div>
      {status === "unavailable" ? (
        <div className="term-unavailable">The terminal only works in the app.</div>
      ) : null}
      <div
        className={status === "unavailable" ? "term-body hidden" : "term-body"}
        ref={hostRef}
      />
    </div>
  );
}
