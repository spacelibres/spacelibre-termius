package cn.spacelibre.ssh.preview;

import android.app.Activity;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.webkit.*;
import android.widget.*;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;

// The address page is bundled locally. The native bar always shows the selected origin.
public final class MainActivity extends Activity {
    private LinearLayout layout;
    private Button disconnect;
    private WebView web;
    private String launcher;
    private String origin;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        if (Build.VERSION.SDK_INT >= 35) {
            layout.setOnApplyWindowInsetsListener((v, insets) -> {
                android.graphics.Insets pad = insets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(pad.left, pad.top, pad.right, pad.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(layout);
        disconnect = new Button(this, null, android.R.attr.borderlessButtonStyle);
        disconnect.setAllCaps(false);
        disconnect.setOnClickListener(v -> startPage());
        layout.addView(disconnect, -1, -2);
        try (InputStream in = getAssets().open("start.html");
             Scanner s = new Scanner(in, StandardCharsets.UTF_8.name())) {
            launcher = s.useDelimiter("\\A").next();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        CookieManager.getInstance().setAcceptCookie(false);
        startPage();
    }

    private void startPage() {
        dispose();
        origin = null;
        disconnect.setVisibility(View.GONE);
        web = new WebView(this);
        web.setSaveEnabled(false);
        web.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        WebSettings options = web.getSettings();
        options.setJavaScriptEnabled(true);
        options.setDomStorageEnabled(true);
        options.setAllowFileAccess(false);
        options.setAllowContentAccess(false);
        options.setCacheMode(WebSettings.LOAD_NO_CACHE);
        options.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        web.setWebChromeClient(new WebChromeClient());
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest r) {
                if (view != web || !r.isForMainFrame()) return true;
                String url = r.getUrl().toString();
                if (origin != null) return !origin.equals(url);
                if (!url.matches("https://[a-zA-Z0-9.-]+(:[0-9]{1,5})?/") ||
                        r.getUrl().getHost() == null || r.getUrl().getPort() > 65535) return true;
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
                origin = url;
                disconnect.setText("×   " + r.getUrl().getAuthority());
                disconnect.setVisibility(View.VISIBLE);
                return false;
            }
            @Override public void onReceivedError(WebView view, WebResourceRequest r, WebResourceError e) {
                if (view == web && r.isForMainFrame() && origin != null) {
                    Toast.makeText(MainActivity.this, e.getDescription(), Toast.LENGTH_LONG).show();
                    view.post(() -> { if (view == web) startPage(); });
                }
            }
        });
        layout.addView(web, new LinearLayout.LayoutParams(-1, 0, 1));
        web.loadDataWithBaseURL(null, launcher, "text/html", "UTF-8", null);
    }

    private void dispose() {
        if (web == null) return;
        layout.removeView(web);
        web.stopLoading();
        web.destroy();
        web = null;
        WebStorage.getInstance().deleteAllData();
    }

    @Override public void onBackPressed() {
        if (origin == null) super.onBackPressed();
        else startPage();
    }

    @Override protected void onDestroy() {
        dispose();
        super.onDestroy();
    }
}
