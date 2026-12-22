import { currentLocale, tr } from "../ui/i18n";
const copy: Record<string, string> = {
  en: "Register|Invitation code|User management|Invite|Revoke|Disable|Allow|Read and write|Issue token|Save this token now. It is only shown once.|Guide",
  "zh-CN":
    "注册|邀请码|用户管理|邀请|撤销|停用|授权|读写|生成令牌|请立即保存令牌，仅显示一次。|使用指南",
  "zh-TW":
    "註冊|邀請碼|使用者管理|邀請|撤銷|停用|授權|讀寫|產生權杖|請立即儲存權杖，僅顯示一次。|使用指南",
  ja: "登録|招待コード|ユーザー管理|招待|取り消す|無効にする|許可|読み書き|トークンを発行|今すぐ保存してください。表示は一度だけです。|ガイド",
  ko: "가입|초대 코드|사용자 관리|초대|철회|비활성화|허용|읽기 및 쓰기|토큰 발급|지금 토큰을 저장하세요. 한 번만 표시됩니다.|안내",
  de: "Registrieren|Einladungscode|Benutzerverwaltung|Einladen|Widerrufen|Deaktivieren|Zulassen|Lesen und schreiben|Token erstellen|Token jetzt speichern. Er wird nur einmal angezeigt.|Anleitung",
  es: "Registrarse|Código de invitación|Gestión de usuarios|Invitar|Revocar|Desactivar|Permitir|Lectura y escritura|Crear token|Guarda el token ahora. Solo se muestra una vez.|Guía",
  pt: "Cadastrar|Código de convite|Gestão de usuários|Convidar|Revogar|Desativar|Permitir|Leitura e escrita|Gerar token|Salve o token agora. Ele só aparece uma vez.|Guia",
  fr: "Inscription|Code d’invitation|Gestion des utilisateurs|Inviter|Révoquer|Désactiver|Autoriser|Lecture et écriture|Générer un jeton|Enregistrez le jeton maintenant. Il ne sera affiché qu’une fois.|Guide",
  it: "Registrati|Codice di invito|Gestione utenti|Invita|Revoca|Disattiva|Consenti|Lettura e scrittura|Genera token|Salva il token adesso. Viene mostrato una sola volta.|Guida",
  ru: "Регистрация|Код приглашения|Управление пользователями|Пригласить|Отозвать|Отключить|Разрешить|Чтение и запись|Создать токен|Сохраните токен сейчас. Он показан только один раз.|Справка",
  ar: "التسجيل|رمز الدعوة|إدارة المستخدمين|دعوة|إلغاء|تعطيل|سماح|قراءة وكتابة|إصدار رمز|احفظ الرمز الآن. لن يظهر مرة أخرى.|الدليل",
  hi: "पंजीकरण|आमंत्रण कोड|उपयोगकर्ता प्रबंधन|आमंत्रित करें|रद्द करें|अक्षम करें|अनुमति दें|पढ़ना और लिखना|टोकन बनाएँ|टोकन अभी सहेजें। यह केवल एक बार दिखेगा।|गाइड",
  id: "Daftar|Kode undangan|Kelola pengguna|Undang|Cabut|Nonaktifkan|Izinkan|Baca dan tulis|Buat token|Simpan token sekarang. Token hanya ditampilkan sekali.|Panduan",
  vi: "Đăng ký|Mã mời|Quản lý người dùng|Mời|Thu hồi|Vô hiệu hóa|Cho phép|Đọc và ghi|Tạo mã truy cập|Lưu mã ngay. Mã chỉ hiện một lần.|Hướng dẫn",
  th: "สมัครสมาชิก|รหัสเชิญ|จัดการผู้ใช้|เชิญ|เพิกถอน|ปิดใช้งาน|อนุญาต|อ่านและเขียน|สร้างโทเค็น|บันทึกโทเค็นตอนนี้ ระบบจะแสดงเพียงครั้งเดียว|คู่มือ",
  tr: "Kaydol|Davet kodu|Kullanıcı yönetimi|Davet et|İptal et|Devre dışı bırak|İzin ver|Okuma ve yazma|Belirteç oluştur|Belirteci şimdi kaydedin. Yalnızca bir kez gösterilir.|Kılavuz",
  nl: "Registreren|Uitnodigingscode|Gebruikersbeheer|Uitnodigen|Intrekken|Uitschakelen|Toestaan|Lezen en schrijven|Token maken|Bewaar het token nu. Het verschijnt maar één keer.|Gids",
  pl: "Rejestracja|Kod zaproszenia|Zarządzanie użytkownikami|Zaproś|Cofnij|Wyłącz|Zezwól|Odczyt i zapis|Utwórz token|Zapisz token teraz. Jest wyświetlany tylko raz.|Poradnik",
  fa: "ثبت‌نام|کد دعوت|مدیریت کاربران|دعوت|لغو|غیرفعال|اجازه|خواندن و نوشتن|ساخت توکن|توکن را اکنون ذخیره کنید. فقط یک بار نمایش داده می‌شود.|راهنما",
  uk: "Реєстрація|Код запрошення|Керування користувачами|Запросити|Відкликати|Вимкнути|Дозволити|Читання й запис|Створити токен|Збережіть токен зараз. Він з’явиться лише один раз.|Посібник",
  he: "הרשמה|קוד הזמנה|ניהול משתמשים|הזמנה|ביטול|השבתה|אישור|קריאה וכתיבה|הנפקת אסימון|יש לשמור את האסימון כעת. הוא יוצג פעם אחת בלבד.|מדריך",
  sv: "Registrera|Inbjudningskod|Användarhantering|Bjud in|Återkalla|Inaktivera|Tillåt|Läsa och skriva|Skapa token|Spara din token nu. Den visas bara en gång.|Guide",
};
export function hostWords() {
  return {
    title: tr("Host access"),
    request: tr("Request access"),
    connect: tr("Approve and connect"),
    pending: tr("Pending approval"),
    approved: tr("Approved"),
    decline: tr("Decline"),
    declined: tr("Declined"),
    revoked: tr("Revoked"),
    empty: tr("No requests"),
    verify: tr("Verify the requester and destination before approving."),
    operator: tr("Admin portal"),
  };
}
export function portalWords() {
  const [
    register,
    invitation,
    manage,
    invite,
    revoke,
    disable,
    allow,
    write,
    issue,
    once,
    guide,
  ] = copy[currentLocale()].split("|");
  return {
    register,
    invitation,
    manage,
    invite,
    revoke,
    disable,
    allow,
    write,
    issue,
    once,
    guide,
  };
}
