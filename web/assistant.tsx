import { useRef, useState } from "preact/hooks";
import { Sparkles, X, Copy, TextSelect } from "lucide";
import { Btn, I } from "../ui/controls";
import { currentLocale, tr, type Locale } from "../ui/i18n";
import { selectedText } from "../ui/terminal";
import type { Channel } from "./channel";

const privacy: Record<Locale, string> = {
  "zh-CN": "下方文字会发送至所示模型。请删去敏感信息，并核对回答。",
  "zh-TW": "下方文字會傳送至所示模型。請移除機密資訊並核對回答。",
  en: "The text below goes to this model. Remove secrets and check the answer.",
  ja: "下の文章をこのモデルに送信します。機密情報を削除し、回答を確認してください。",
  ko: "아래 텍스트가 이 모델에 전송됩니다. 기밀 정보를 지우고 답변을 확인하세요.",
  es: "El texto se enviará a este modelo. Elimina datos sensibles y revisa la respuesta.",
  pt: "O texto será enviado a este modelo. Remova segredos e confira a resposta.",
  fr: "Le texte sera envoyé à ce modèle. Retirez les données sensibles et vérifiez la réponse.",
  de: "Der Text geht an dieses Modell. Geheimnisse entfernen und Antwort prüfen.",
  it: "Il testo sarà inviato a questo modello. Rimuovi i dati sensibili e verifica la risposta.",
  ru: "Текст будет отправлен этой модели. Удалите секреты и проверьте ответ.",
  ar: "سيصل النص إلى هذا النموذج. احذف الأسرار وتحقق من الإجابة.",
  hi: "यह पाठ इस मॉडल को भेजा जाएगा। गोपनीय जानकारी हटाएँ और उत्तर जाँचें।",
  id: "Teks akan dikirim ke model ini. Hapus rahasia dan periksa jawabannya.",
  vi: "Văn bản sẽ được gửi đến mô hình này. Xóa thông tin mật và kiểm tra câu trả lời.",
  th: "ข้อความจะถูกส่งไปยังโมเดลนี้ ลบข้อมูลลับและตรวจสอบคำตอบ",
  tr: "Metin bu modele gönderilir. Gizli bilgileri kaldırın ve yanıtı kontrol edin.",
  nl: "De tekst gaat naar dit model. Verwijder geheimen en controleer het antwoord.",
  pl: "Tekst trafi do tego modelu. Usuń poufne dane i sprawdź odpowiedź.",
  fa: "متن به این مدل ارسال می‌شود. اسرار را حذف و پاسخ را بررسی کنید.",
  uk: "Текст буде надіслано цій моделі. Видаліть секрети й перевірте відповідь.",
  he: "הטקסט יישלח למודל זה. הסירו מידע סודי ובדקו את התשובה.",
  sv: "Texten skickas till denna modell. Ta bort hemligheter och kontrollera svaret.",
};
export type Model = { provider: "ollama" | "openai"; model: string };
export function Assistant({
  channel,
  active,
  model,
}: {
  channel: Channel;
  active: string;
  model: Model;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const seq = useRef(0);
  const [prompt, set] = useState(""),
    [answer, show] = useState(""),
    [busy, wait] = useState(false),
    [error, fail] = useState(false);
  function close() {
    seq.current++;
    dialog.current?.close();
    set("");
    show("");
    wait(false);
    fail(false);
  }
  async function ask() {
    if (!prompt.trim() || busy) return;
    const id = ++seq.current;
    wait(true);
    fail(false);
    show("");
    try {
      const r = await channel.call<string>("ai", { prompt });
      if (id === seq.current) show(r);
    } catch {
      if (id === seq.current) fail(true);
    } finally {
      if (id === seq.current) wait(false);
    }
  }
  return (
    <>
      <button class="ai-button" onClick={() => dialog.current?.showModal()}>
        <I icon={Sparkles} />
        AI · {model.provider === "openai" ? "OpenAI" : "Ollama"}
      </button>
      <dialog ref={dialog} onCancel={close} class="team-panel assistant">
        <div class="team-row">
          <h2 class="grow" dir="auto">
            AI · {model.model}
          </h2>
          <Btn icon={X} title={tr("Close")} onClick={close} />
        </div>
        <p>
          <b dir="ltr">
            {model.provider === "openai"
              ? "api.openai.com"
              : "Ollama · 127.0.0.1"}
          </b>{" "}
          · {privacy[currentLocale()]}
        </p>
        <textarea
          autoFocus
          name="ai-prompt"
          dir="auto"
          value={prompt}
          disabled={busy}
          maxLength={4096}
          onInput={(e) => set(e.currentTarget.value)}
        />
        <div class="team-row">
          {active && (
            <button
              disabled={busy}
              onClick={() =>
                set(
                  (prompt + "\n" + selectedText(active)).trim().slice(0, 4096),
                )
              }
            >
              <I icon={TextSelect} />
              {tr("Copy selection")}
            </button>
          )}
          <button
            class="grow primary"
            onClick={ask}
            disabled={busy || !prompt.trim()}
          >
            {busy ? tr("Connecting…") : tr("Send")}
          </button>
        </div>
        {error && <p role="alert">{tr("Failed")}</p>}
        {answer && (
          <div class="ai-reply">
            <pre dir="auto">{answer}</pre>
            <Btn
              icon={Copy}
              title={tr("Copy selection")}
              onClick={() =>
                navigator.clipboard.writeText(answer).catch(() => fail(true))
              }
            />
          </div>
        )}
      </dialog>
    </>
  );
}
