import { currentLocale, type Locale } from "../ui/i18n";
const copy: Record<Locale, string> = {
  "zh-CN":
    "账号|访问令牌|登录|退出登录|登录失败，请检查账号和令牌。|管理员尚未为此账号分配主机。|连接已断开，请重新登录。|已授权主机",
  "zh-TW":
    "帳號|存取權杖|登入|登出|登入失敗，請檢查帳號與權杖。|管理員尚未為此帳號分配主機。|連線已中斷，請重新登入。|已授權主機",
  en: "Account|Access token|Sign in|Sign out|Sign-in failed. Check your account and token.|No hosts have been assigned to this account.|Disconnected. Please sign in again.|Authorized hosts",
  ja: "アカウント|アクセストークン|ログイン|ログアウト|アカウントとトークンを確認してください。|ホストが割り当てられていません。|切断されました。再ログインしてください。|許可されたホスト",
  ko: "계정|액세스 토큰|로그인|로그아웃|계정과 토큰을 확인하세요.|할당된 호스트가 없습니다.|연결이 끊어졌습니다. 다시 로그인하세요.|허용된 호스트",
  es: "Cuenta|Token de acceso|Iniciar sesión|Cerrar sesión|Comprueba la cuenta y el token.|No hay hosts asignados.|Vuelve a iniciar sesión.|Hosts autorizados",
  pt: "Conta|Token de acesso|Entrar|Sair|Verifique a conta e o token.|Nenhum host atribuído.|Conexão encerrada. Entre novamente.|Hosts autorizados",
  fr: "Compte|Jeton d’accès|Se connecter|Se déconnecter|Vérifiez le compte et le jeton.|Aucun hôte attribué.|Connexion interrompue. Reconnectez-vous.|Hôtes autorisés",
  de: "Konto|Zugriffstoken|Anmelden|Abmelden|Konto und Token prüfen.|Keine Hosts zugewiesen.|Verbindung getrennt. Bitte erneut anmelden.|Zugelassene Hosts",
  it: "Account|Token di accesso|Accedi|Esci|Verifica account e token.|Nessun host assegnato.|Disconnesso. Accedi di nuovo.|Host autorizzati",
  ru: "Учётная запись|Токен доступа|Войти|Выйти|Проверьте имя и токен.|Нет назначенных хостов.|Соединение закрыто. Войдите снова.|Доступные хосты",
  ar: "الحساب|رمز الوصول|تسجيل الدخول|تسجيل الخروج|تحقق من الحساب ورمز الوصول.|لا توجد مضيفات مخصصة لهذا الحساب.|انقطع الاتصال. سجل الدخول مجددًا.|المضيفون المصرح بهم",
  hi: "खाता|एक्सेस टोकन|साइन इन करें|साइन आउट करें|खाता और टोकन जाँचें।|कोई होस्ट असाइन नहीं किया गया।|कनेक्शन बंद हुआ। फिर साइन इन करें।|अनुमत होस्ट",
  id: "Akun|Token akses|Masuk|Keluar|Periksa akun dan token.|Belum ada host yang ditetapkan.|Terputus. Silakan masuk lagi.|Host yang diizinkan",
  vi: "Tài khoản|Mã truy cập|Đăng nhập|Đăng xuất|Kiểm tra tài khoản và mã truy cập.|Chưa được gán máy chủ.|Đã ngắt kết nối. Vui lòng đăng nhập lại.|Máy chủ được phép",
  th: "บัญชี|โทเค็นการเข้าถึง|เข้าสู่ระบบ|ออกจากระบบ|ตรวจสอบบัญชีและโทเค็น|ยังไม่ได้กำหนดโฮสต์|ขาดการเชื่อมต่อ โปรดเข้าสู่ระบบอีกครั้ง|โฮสต์ที่ได้รับอนุญาต",
  tr: "Hesap|Erişim belirteci|Giriş yap|Çıkış yap|Hesabı ve erişim belirtecini kontrol edin.|Atanmış sunucu yok.|Bağlantı kesildi. Tekrar giriş yapın.|İzinli sunucular",
  nl: "Account|Toegangstoken|Aanmelden|Afmelden|Controleer account en token.|Geen hosts toegewezen.|Verbinding verbroken. Meld u opnieuw aan.|Toegestane hosts",
  pl: "Konto|Token dostępu|Zaloguj się|Wyloguj się|Sprawdź konto i token.|Brak przypisanych hostów.|Rozłączono. Zaloguj się ponownie.|Dozwolone hosty",
  fa: "حساب|توکن دسترسی|ورود|خروج|حساب و توکن را بررسی کنید.|میزبانی اختصاص نیافته است.|ارتباط قطع شد. دوباره وارد شوید.|میزبان‌های مجاز",
  uk: "Обліковий запис|Токен доступу|Увійти|Вийти|Перевірте дані входу й токен.|Немає призначених хостів.|З’єднання розірвано. Увійдіть знову.|Доступні хости",
  he: "חשבון|אסימון גישה|כניסה|יציאה|יש לבדוק את החשבון והאסימון.|אין מארחים משויכים.|החיבור נותק. יש להיכנס שוב.|מארחים מורשים",
  sv: "Konto|Åtkomsttoken|Logga in|Logga ut|Kontrollera konto och token.|Inga värdar tilldelade.|Frånkopplad. Logga in igen.|Tillåtna värdar",
};
export function words() {
  const [account, token, login, logout, invalid, empty, disconnected, hosts] =
    copy[currentLocale()].split("|");
  return { account, token, login, logout, invalid, empty, disconnected, hosts };
}
