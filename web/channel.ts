import { tr } from "../ui/i18n";
export interface Room {
  id: string;
  team: string;
  owner: string;
  control: boolean;
  mine: boolean;
  joined: boolean;
  session: string;
  target: string;
  viewers: string[];
}
export class Channel {
  private id = 0;
  private pending = new Map<
    number,
    { resolve: (r: any) => void; reject: (e: Error) => void; timer: number }
  >();
  listener?: (id: string, chunk: string, closed: boolean) => void;
  constructor(readonly socket: WebSocket) {}
  call<T = unknown>(op: string, params: Record<string, unknown> = {}) {
    return new Promise<T>((resolve, reject) => {
      if (this.socket.readyState !== WebSocket.OPEN || this.pending.size >= 128)
        throw Error(tr("Failed"));
      const rpc = ++this.id;
      const timer = window.setTimeout(
        () => {
          this.pending.delete(rpc);
          reject(Error(tr("Failed")));
        },
        op === "ai" ? 125000 : 12000,
      );
      this.pending.set(rpc, { resolve, reject, timer });
      this.socket.send(JSON.stringify({ rpc, request: { op, ...params } }));
    });
  }
  receive<T>(raw: string, update: (view: T) => void) {
    const msg = JSON.parse(raw);
    if (msg.grants) {
      update(msg.grants);
      return true;
    }
    if (msg.room) {
      this.listener?.(msg.room, msg.chunk, msg.closed);
      return true;
    }
    if (!msg.rpc) return false;
    const p = this.pending.get(msg.rpc);
    if (p) {
      clearTimeout(p.timer);
      this.pending.delete(msg.rpc);
      if (msg.error) p.reject(Error(tr("Failed")));
      else p.resolve(msg.data);
    }
    return true;
  }
  dispose() {
    this.listener = undefined;
    for (const { reject, timer } of this.pending.values()) {
      clearTimeout(timer);
      reject(Error(tr("Failed")));
    }
    this.pending.clear();
  }
}
export type Teams = Record<string, "read" | "write">;
