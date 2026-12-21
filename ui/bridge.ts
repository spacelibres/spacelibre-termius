import { tr } from "./i18n";
interface Response {
  rid: number;
  result: unknown;
  error?: string;
  progress?: number;
}
export type StreamEvent = {
  session: string;
  desktopEpoch?: number;
  chunk?: string;
  ended?: string;
};
declare global {
  interface Window {
    desktopUpdates?: boolean;
    desktopOS?: "windows" | "macos" | "linux";
    ipc?: { postMessage(msg: string): void };
    receive: (msg: Response | StreamEvent) => void;
  }
}
export const platform = window.desktopOS || "windows";
export const windows = platform === "windows";
let seq = 0;
const desktopEpochs = new Map<string, number>();
export function rendered(m: StreamEvent) {
  if (m.desktopEpoch !== undefined)
    window.ipc?.postMessage(
      JSON.stringify({
        rid: 0,
        op: "rendered",
        payload: { session: m.session, desktopEpoch: m.desktopEpoch },
      }),
    );
}
const pending = new Map<
  number,
  {
    resolve: (v: any) => void;
    reject: (e: Error) => void;
    progress?: (bytes: number) => void;
  }
>();
export const hasPending = () => pending.size > 0;
export const streams = new Map<string, (event: StreamEvent) => void>();
window.receive = (m) => {
  if ("session" in m) {
    if (
      m.desktopEpoch !== undefined &&
      m.desktopEpoch !== desktopEpochs.get(m.session)
    )
      return;
    const fn = streams.get(m.session);
    if (fn) fn(m);
    else if (m.chunk) rendered(m);
    return;
  }
  const req = pending.get(m.rid);
  if (m.progress !== undefined) {
    req?.progress?.(m.progress);
    return;
  }
  pending.delete(m.rid);
  if (m.error) req?.reject(Error(m.error));
  else req?.resolve(m.result);
};
export function call<T = void>(
  op: string,
  payload: unknown = {},
  progress?: (bytes: number) => void,
): Promise<T> {
  return new Promise((resolve, reject) => {
    if (!window.ipc) {
      reject(Error(tr("This action requires the Windows desktop app.")));
      return;
    }
    const rid = ++seq;
    if (op === "start" || op === "stop") {
      const session = (payload as { session: string }).session;
      if (op === "start") desktopEpochs.set(session, rid);
      else desktopEpochs.delete(session);
    }
    pending.set(rid, { resolve, reject, progress });
    try {
      window.ipc.postMessage(JSON.stringify({ rid, op, payload }));
    } catch (e) {
      pending.delete(rid);
      reject(e);
    }
  });
}
export const errorText = (e: unknown) =>
  e instanceof Error ? e.message : String(e);
export function notify(message: string) {
  window.dispatchEvent(new CustomEvent("notice", { detail: message }));
}
export function report(e: unknown) {
  notify(errorText(e));
}
