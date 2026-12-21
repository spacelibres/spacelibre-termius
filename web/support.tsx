import { useRef, useState } from "preact/hooks";
import { LifeBuoy, X, RefreshCw } from "lucide";
import { I, Btn } from "../ui/controls";
import { type Locale, currentLocale, tr } from "../ui/i18n";
import type { Channel } from "./channel";
const copy: Record<Locale, string> = {
  "zh-CN": "支持工单|管理员和获授权的客服可以查看工单，请勿填写密码和密钥。",
  "zh-TW": "支援工單|管理員和獲授權的客服可查看工單，請勿填入密碼和金鑰。",
  en: "Support tickets|Visible to administrators and authorized support staff. Omit passwords and keys.",
  ja: "サポート|管理者とサポート担当者が閲覧します。パスワードや鍵を含めないでください。",
  ko: "지원 요청|관리자와 지원 담당자에게 전송됩니다. 비밀번호와 키는 제외하세요.",
  es: "Soporte|Para administración y soporte. Omite contraseñas y claves.",
  pt: "Suporte|Para administração e suporte. Não inclua senhas ou chaves.",
  fr: "Assistance|Pour l’administration et le support. Ne transmettez ni mot de passe ni clé.",
  de: "Support|Für Administration und Support. Keine Passwörter oder Schlüssel angeben.",
  it: "Assistenza|Per amministratori e assistenza. Ometti password e chiavi.",
  ru: "Поддержка|Для администраторов и поддержки. Не указывайте пароли и ключи.",
  ar: "الدعم|للمسؤول وفريق الدعم. لا ترسل كلمات مرور أو مفاتيح.",
  hi: "सहायता|व्यवस्थापक और सहायता टीम के लिए। पासवर्ड या कुंजी न भेजें।",
  id: "Bantuan|Untuk admin dan tim dukungan. Jangan kirim sandi atau kunci.",
  vi: "Hỗ trợ|Gửi quản trị viên và nhóm hỗ trợ. Không nhập mật khẩu và khóa.",
  th: "ขอความช่วยเหลือ|ส่งถึงผู้ดูแลและทีมสนับสนุน ห้ามใส่รหัสผ่านหรือกุญแจ",
  tr: "Destek|Yönetici ve destek ekibine gider. Parola veya anahtar eklemeyin.",
  nl: "Ondersteuning|Voor beheerders en ondersteuning. Geen wachtwoorden of sleutels.",
  pl: "Pomoc|Do administratora i zespołu wsparcia. Nie podawaj haseł ani kluczy.",
  fa: "پشتیبانی|برای مدیر و پشتیبانی. رمز یا کلید نفرستید.",
  uk: "Підтримка|Для адміністратора та підтримки. Не вказуйте паролі або ключі.",
  he: "תמיכה|למנהל ולצוות התמיכה. אין לצרף סיסמאות או מפתחות.",
  sv: "Support|Till administratörer och support. Ange inga lösenord eller nycklar.",
};
const labels: Record<Locale, string> = {
  "zh-CN": "待处理队列|我的工单|认领|退回队列|重新打开|超时|优先级|回复",
  "zh-TW": "待處理佇列|我的工單|認領|退回佇列|重新開啟|逾時|優先順序|回覆",
  en: "Open queue|My tickets|Claim|Unassign|Reopen|Overdue|Priority|Reply",
  ja: "対応待ち|自分のチケット|担当する|担当解除|再開|期限超過|優先度|返信",
  ko: "대기열|내 문의|담당|담당 해제|다시 열기|기한 초과|우선순위|답변",
  es: "Cola|Mis solicitudes|Asignarme|Desasignar|Reabrir|Vencida|Prioridad|Responder",
  pt: "Fila|Meus chamados|Assumir|Desatribuir|Reabrir|Em atraso|Prioridade|Responder",
  fr: "File ouverte|Mes demandes|Prendre|Libérer|Rouvrir|En retard|Priorité|Répondre",
  de: "Warteschlange|Meine Tickets|Übernehmen|Freigeben|Wieder öffnen|Überfällig|Priorität|Antworten",
  it: "Coda|Le mie richieste|Prendi in carico|Rilascia|Riapri|Scaduto|Priorità|Rispondi",
  ru: "Очередь|Мои заявки|Взять|Вернуть|Открыть снова|Просрочено|Приоритет|Ответить",
  ar: "الطلبات المفتوحة|طلباتي|استلام|إلغاء الإسناد|إعادة فتح|متأخر|الأولوية|رد",
  hi: "कतार|मेरे अनुरोध|लेना|छोड़ें|फिर खोलें|विलंबित|प्राथमिकता|जवाब",
  id: "Antrean|Tiket saya|Ambil|Lepaskan|Buka kembali|Terlambat|Prioritas|Balas",
  vi: "Hàng đợi|Yêu cầu của tôi|Nhận|Trả lại|Mở lại|Quá hạn|Ưu tiên|Trả lời",
  th: "คิวงาน|คำขอของฉัน|รับงาน|คืนงาน|เปิดอีกครั้ง|เกินกำหนด|ความสำคัญ|ตอบ",
  tr: "Kuyruk|Taleplerim|Üstlen|Bırak|Yeniden aç|Gecikti|Öncelik|Yanıtla",
  nl: "Wachtrij|Mijn tickets|Toewijzen|Vrijgeven|Heropenen|Te laat|Prioriteit|Antwoord",
  pl: "Kolejka|Moje zgłoszenia|Przejmij|Zwolnij|Otwórz ponownie|Po terminie|Priorytet|Odpowiedz",
  fa: "صف درخواست‌ها|درخواست‌های من|پذیرش|بازگرداندن|بازگشایی|سررسید گذشته|اولویت|پاسخ",
  uk: "Черга|Мої звернення|Взяти|Повернути|Відкрити знову|Прострочено|Пріоритет|Відповісти",
  he: "תור פתוח|הפניות שלי|קבלה|שחרור|פתיחה מחדש|באיחור|עדיפות|תגובה",
  sv: "Kö|Mina ärenden|Ta ärende|Släpp|Öppna igen|Försenat|Prioritet|Svara",
};
type Ticket = {
  id: number;
  owner: string;
  created: number;
  question: string;
  closed: boolean;
  priority: number;
  assigned?: string;
  due?: number;
  overdue: boolean;
  thread: { text: string; at: number; actor: string }[];
};
export function Support({
  channel,
  account,
  agent,
}: {
  channel: Channel;
  account: string;
  agent: boolean;
}) {
  const [title, hint] = copy[currentLocale()].split("|");
  const [queue, mine, claim, release, reopen, overdue, urgency, reply] =
    labels[currentLocale()].split("|");
  const dialog = useRef<HTMLDialogElement>(null);
  const [list, set] = useState<Ticket[]>([]);
  const [error, fail] = useState(false),
    [busy, wait] = useState(false);
  const [message, type] = useState(""),
    [priority, rank] = useState(2);
  const [team, filter] = useState(false),
    [page, move] = useState(0);
  const [draft, edit] = useState<Record<string, string>>({});
  const generation = useRef(0);
  const key = (t: Ticket) => t.owner + "-" + t.id;
  const date = (n: number) =>
    new Date(n * 1000).toLocaleString(currentLocale());
  async function load(work = team, num = page, task?: () => Promise<void>) {
    const seq = ++generation.current;
    wait(true);
    fail(false);
    try {
      await task?.();
      if (seq !== generation.current) return;
      const rows = await channel.call<Ticket[]>(work ? "queue" : "tickets", {
        page: num,
      });
      if (seq !== generation.current) return;
      set(rows);
      filter(work);
      move(num);
    } catch {
      if (seq === generation.current) fail(true);
    } finally {
      if (seq === generation.current) wait(false);
    }
  }
  function change(t: Ticket, action: string) {
    const k = key(t);
    void load(team, page, async () => {
      const params =
        action === "reply" ? { action, text: draft[k] } : { action };
      await channel.call("update_ticket", {
        owner: t.owner,
        id: t.id,
        change: params,
      });
      if (action === "reply") edit((d) => ({ ...d, [k]: "" }));
    });
  }
  function close() {
    generation.current++;
    wait(false);
    fail(false);
    type("");
    edit({});
    rank(2);
    set([]);
    filter(false);
    move(0);
    dialog.current?.close();
  }
  return (
    <>
      <button
        class="support-button"
        onClick={() => {
          dialog.current?.showModal();
          void load(false, 0);
        }}
      >
        <I icon={LifeBuoy} />
        {title}
      </button>
      <dialog class="team-panel support" ref={dialog} onCancel={close}>
        <div class="team-row">
          <h2 class="grow">{team ? queue : title}</h2>
          <Btn
            icon={RefreshCw}
            title={tr("Refresh")}
            disabled={busy}
            onClick={() => void load()}
          />
          <Btn icon={X} title={tr("Close")} onClick={close} />
        </div>
        {agent && (
          <button
            class="queue-mode"
            disabled={busy}
            onClick={() => void load(!team, 0)}
          >
            {team ? mine : queue}
          </button>
        )}
        {!team && (
          <>
            <p>{hint}</p>
            <textarea
              name="support"
              maxLength={1024}
              disabled={busy}
              dir="auto"
              value={message}
              onInput={(e) => type(e.currentTarget.value)}
            />
            <div class="team-row ticket-actions">
              <label>
                {urgency}
                <select
                  name="priority"
                  value={priority}
                  onChange={(e) => rank(Number(e.currentTarget.value))}
                >
                  {[1, 2, 3].map((p) => (
                    <option value={p}>P{p}</option>
                  ))}
                </select>
              </label>
              <button
                class="primary grow"
                onClick={() =>
                  void load(false, 0, async () => {
                    await channel.call("ticket", {
                      question: message,
                      priority,
                    });
                    type("");
                    rank(2);
                  })
                }
                disabled={busy || !message.trim()}
              >
                {tr("Send")}
              </button>
            </div>
          </>
        )}
        {error && <p role="alert">{tr("Failed")}</p>}
        {list.map((row) => {
          const id = key(row),
            own = row.owner === account,
            assigned = row.assigned === account;
          return (
            <section key={id} class="ticket">
              <small dir="auto">
                {row.owner} · #{row.id} · P{row.priority} · {date(row.created)}{" "}
                {row.closed ? "✓" : ""}
              </small>
              {row.due && (
                <small class={row.overdue ? "late" : ""}>
                  SLA · {date(row.due)} {row.overdue ? overdue : ""}
                </small>
              )}
              {row.assigned && <small dir="auto">@{row.assigned}</small>}
              <div dir="auto">{row.question}</div>
              {row.thread.map((entry) => (
                <blockquote dir="auto">
                  <small>
                    {entry.actor} {entry.at ? date(entry.at) : ""}
                  </small>
                  {entry.text}
                </blockquote>
              ))}
              {!row.closed && (own || assigned) && (
                <textarea
                  name="answer"
                  aria-label={reply}
                  placeholder={reply}
                  dir="auto"
                  maxLength={1024}
                  value={draft[id] || ""}
                  onInput={(e) =>
                    edit({ ...draft, [id]: e.currentTarget.value })
                  }
                />
              )}
              <div class="team-row ticket-actions">
                {row.closed ? (
                  own && (
                    <button
                      class="reopen"
                      disabled={busy}
                      onClick={() => change(row, "reopen")}
                    >
                      {reopen}
                    </button>
                  )
                ) : (
                  <>
                    {team && !own && !row.assigned && (
                      <button
                        class="claim"
                        disabled={busy}
                        onClick={() => change(row, "claim")}
                      >
                        {claim}
                      </button>
                    )}
                    {assigned && (
                      <button
                        disabled={busy}
                        onClick={() => change(row, "release")}
                      >
                        {release}
                      </button>
                    )}
                    {(own || assigned) && (
                      <>
                        <button
                          class="finish"
                          disabled={busy}
                          onClick={() => change(row, "close")}
                        >
                          {tr("Close")}
                        </button>
                        <button
                          class="answer"
                          disabled={busy || !draft[id]?.trim()}
                          onClick={() => change(row, "reply")}
                        >
                          {reply}
                        </button>
                      </>
                    )}
                  </>
                )}
              </div>
            </section>
          );
        })}
        {(page > 0 || list.length === 6) && (
          <div class="team-row">
            <button
              disabled={busy || !page}
              onClick={() => void load(team, page - 1)}
            >
              ←
            </button>
            {page + 1}
            <button
              disabled={busy || list.length < 6}
              onClick={() => void load(team, page + 1)}
            >
              →
            </button>
          </div>
        )}
      </dialog>
    </>
  );
}
