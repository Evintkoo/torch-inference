// Copyright (c) 2026 Torviello.
// Asks again and again, one question at a time, and not while the page is hidden.

export function poll(ask: () => Promise<void>, pause: () => number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let running: Promise<void> | null = null;
  let again = false;
  let stopped = false;

  async function run(): Promise<void> {
    clearTimeout(timer);
    do {
      again = false;
      await ask();
    } while (again && !stopped);
    running = null;
    if (!stopped && !document.hidden) timer = setTimeout(now, pause());
  }

  /** Asks at once; the answer it waits for was asked after this call. */
  function now(): Promise<void> {
    if (stopped) return Promise.resolve();
    again = running !== null;
    return (running ??= run());
  }

  const onvisibility = () => (document.hidden ? clearTimeout(timer) : void now());
  document.addEventListener("visibilitychange", onvisibility);
  if (!document.hidden) void now();

  return {
    now,
    stop() {
      stopped = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", onvisibility);
    },
  };
}
