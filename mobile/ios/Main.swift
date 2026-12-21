import UIKit
import WebKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = GatewayController()
        self.window = window
        window.makeKeyAndVisible()
        return true
    }
}

final class GatewayController: UIViewController, WKNavigationDelegate, WKUIDelegate {
    private let stack = UIStackView()
    private let close = UIButton(type: .system)
    private var web: WKWebView?
    private var origin: URL?
    private let launcher = try! String(contentsOf: Bundle.main.url(forResource: "start",
                                                                 withExtension: "html")!, encoding: .utf8)

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        stack.axis = .vertical
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: safe.topAnchor),
            stack.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: safe.trailingAnchor)
        ])
        close.addTarget(self, action: #selector(startPage), for: .touchUpInside)
        close.heightAnchor.constraint(greaterThanOrEqualToConstant: 44).isActive = true
        close.titleLabel?.lineBreakMode = .byTruncatingMiddle
        stack.addArrangedSubview(close)
        startPage()
    }

    @objc private func startPage() {
        web?.navigationDelegate = nil
        web?.uiDelegate = nil
        web?.stopLoading()
        web?.removeFromSuperview()
        origin = nil
        close.isHidden = true
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        let next = WKWebView(frame: .zero, configuration: config)
        next.navigationDelegate = self
        next.uiDelegate = self
        next.allowsLinkPreview = false
        stack.addArrangedSubview(next)
        web = next
        next.loadHTMLString(launcher, baseURL: nil)
    }

    func webView(_ view: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard view === web, action.targetFrame?.isMainFrame == true,
              let url = action.request.url else { decisionHandler(.cancel); return }
        if let origin = origin {
            decisionHandler(url == origin ? .allow : .cancel)
            return
        }
        if url.absoluteString == "about:blank" { decisionHandler(.allow); return }
        guard let host = url.host, !host.isEmpty, (1...65535).contains(url.port ?? 443),
              url.absoluteString.range(of: #"^https://[a-zA-Z0-9.-]+(:[0-9]{1,5})?/$"#,
                                       options: .regularExpression) != nil
        else { decisionHandler(.cancel); return }
        origin = url
        close.setTitle("×   " + host + (url.port.map { ":\($0)" } ?? ""), for: .normal)
        close.isHidden = false
        decisionHandler(.allow)
    }

    func webView(_ view: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                 withError error: Error) {
        guard view === web, origin != nil, (error as NSError).code != NSURLErrorCancelled else { return }
        startPage()
        let dialog = UIAlertController(title: nil, message: error.localizedDescription, preferredStyle: .alert)
        dialog.addAction(UIAlertAction(title: "OK", style: .default))
        present(dialog, animated: true)
    }

    func webView(_ view: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping (Bool) -> Void) {
        guard view === web, frame.isMainFrame, presentedViewController == nil
        else { completionHandler(false); return }
        let dialog = UIAlertController(title: origin?.host, message: message, preferredStyle: .alert)
        dialog.addAction(UIAlertAction(title: "×", style: .cancel) { _ in completionHandler(false) })
        dialog.addAction(UIAlertAction(title: "OK", style: .default) { _ in completionHandler(true) })
        present(dialog, animated: true)
    }
}
