import { useRef, useState } from "preact/hooks";
import { LifeBuoy, X, RefreshCw } from "lucide";
import { I, Btn } from "../ui/controls";
import { type Locale, currentLocale, tr } from "../ui/i18n";
import type { Channel } from "./channel";
const copy: Record<Locale, string> = {
  "zh-CN": "支持工单|由网关管理员处理，请勿填写密码和密钥。",
  "zh-TW": "支援工單|交由閘道管理員處理，請勿填入密碼和金鑰。",
  en: "Support tickets|Sent to the gateway administrator. Omit passwords and keys.",
  ja: "サポート|管理者宛です。パスワードや鍵を含めないでください。",
  ko: "지원 요청|관리자에게 전송됩니다. 비밀번호와 키는 제외하세요.",
  es: "Soporte|Para el administrador. Omite contraseñas y claves.",
  pt: "Suporte|Para o administrador. Não inclua senhas ou chaves.",
  fr: "Assistance|Pour l’administrateur. Ne transmettez ni mot de passe ni clé.",
  de: "Support|An die Administration. Keine Passwörter oder Schlüssel angeben.",
  it: "Assistenza|Per l’amministratore. Ometti password e chiavi.",
  ru: "Поддержка|Запрос администратору. Не указывайте пароли и ключи.",
  ar: "الدعم|للمسؤول. لا ترسل كلمات مرور أو مفاتيح.",
  hi: "सहायता|व्यवस्थापक के लिए। पासवर्ड या कुंजी न भेजें।",
  id: "Bantuan|Untuk admin. Jangan kirim sandi atau kunci.",
  vi: "Hỗ trợ|Gửi quản trị viên. Không nhập mật khẩu và khóa.",
  th: "ขอความช่วยเหลือ|ส่งถึงผู้ดูแล ห้ามใส่รหัสผ่านหรือกุญแจ",
  tr: "Destek|Yöneticiye gider. Parola veya anahtar eklemeyin.",
  nl: "Ondersteuning|Voor de beheerder. Geen wachtwoorden of sleutels.",
  pl: "Pomoc|Do administratora. Nie podawaj haseł ani kluczy.",
  fa: "پشتیبانی|برای مدیر. رمز یا کلید نفرستید.",
  uk: "Підтримка|Для адміністратора. Не вказуйте паролі або ключі.",
  he: "תמיכה|למנהל. אין לצרף סיסמאות או מפתחות.",
  sv: "Support|Till administratören. Ange inga lösenord eller nycklar.",
};
type Ticket = {
  id: number;
  created: number;
  question: string;
  reply?: string;
  closed: boolean;
};
export function Support({ channel }: { channel: Channel }) {
  const [title, hint] = copy[currentLocale()].split("|");
  const dialog = useRef<HTMLDialogElement>(null);
  const [list, set] = useState<Ticket[]>([]);
  const [error, fail] = useState(false);
  const [busy, wait] = useState(false);
  const [message, type] = useState("");
  async function fetchTickets(send = false) {
    wait(true);
    fail(false);
    try {
      const rows = await channel.call<Ticket[]>(
        send ? "ticket" : "tickets",
        send ? { question: message } : {},
      );
      set(rows.reverse());
      if (send) type("");
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  function close() {
    type("");
    set([]);
    dialog.current?.close();
  }
  return (
    <>
      <button
        class="support-button"
        onClick={() => {
          dialog.current?.showModal();
          void fetchTickets();
        }}
      >
        <I icon={LifeBuoy} />
        {title}
      </button>
      <dialog class="team-panel support" ref={dialog} onCancel={close}>
        <div class="team-row">
          <h2 class="grow">{title}</h2>
          <Btn
            icon={RefreshCw}
            title={tr("Refresh")}
            disabled={busy}
            onClick={() => void fetchTickets()}
          />
          <Btn icon={X} title={tr("Close")} onClick={close} />
        </div>
        <p>{hint}</p>
        <textarea
          name="support"
          maxLength={1024}
          disabled={busy}
          dir="auto"
          value={message}
          onInput={(e) => type(e.currentTarget.value)}
        />
        <button
          class="primary"
          onClick={() => void fetchTickets(true)}
          disabled={busy || !message.trim()}
        >
          {tr("Send")}
        </button>
        {error && <p role="alert">{tr("Failed")}</p>}
        {list.map((row) => (
          <section key={row.id} class="ticket">
            <small>
              #{row.id} ·{" "}
              {new Date(row.created * 1000).toLocaleString(currentLocale())}{" "}
              {row.closed ? "✓" : ""}
            </small>
            <div dir="auto">{row.question}</div>
            {row.reply && <blockquote dir="auto">{row.reply}</blockquote>}
          </section>
        ))}
      </dialog>
    </>
  );
}
