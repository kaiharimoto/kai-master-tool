package rs.neue.preview;

import android.app.Activity;
import android.os.Bundle;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.util.Collections;
import java.util.Map;

/**
 * A guide's page as its reader sees it ({@code GuidePreviewActivity}): the page the app wrote and its artwork's tuner beside
 * it, and nothing else. No network, no file and no way back into the app: a page may hold somebody else's HTML.
 */
public final class GuideActivity extends Activity {
    /** Where the page to open is. */
    static final String PAGE = "page";

    private static final String GUIDE = "guide.html";
    private static final String TUNER = "tuner.html";
    /** The one address there is: a name nothing on the network has. */
    private static final String HOST = "guide.invalid";
    /** What either page may do, said by the app beside what the page says of itself: what it carries, and no network. */
    private static final String POLICY =
            "default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; media-src data: blob:; "
                    + "worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; "
                    + "script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'; webrtc 'block'";

    private WebView view;
    private File folder;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        String page = getIntent().getStringExtra(PAGE);
        if (page == null) {
            finish();
            return;
        }
        File file = new File(page);
        folder = file.getParentFile();
        view = new WebView(this);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setAllowFileAccess(false);
        view.getSettings().setAllowContentAccess(false);
        view.getSettings().setBlockNetworkLoads(true);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                return answer(request);
            }
        });
        setContentView(StartActivity.between(this, view));
        view.loadUrl("https://" + HOST + "/" + (TUNER.equals(file.getName()) ? TUNER : GUIDE));
    }

    /** One of the two pages; nothing for any other address. */
    private WebResourceResponse answer(WebResourceRequest request) {
        String path = request.getUrl().getPath();
        for (String page : new String[] {GUIDE, TUNER}) {
            if ("https".equals(request.getUrl().getScheme()) && HOST.equals(request.getUrl().getHost()) && ("/" + page).equals(path)) {
                try {
                    Map<String, String> said = Collections.singletonMap("Content-Security-Policy", POLICY);
                    return new WebResourceResponse("text/html", "utf-8", 200, "OK", said, new FileInputStream(new File(folder, page)));
                } catch (IOException e) {
                    Say.line(NeueActivity.ASK, "guide: " + page + " is not there");
                }
            }
        }
        return new WebResourceResponse("text/plain", "utf-8", new ByteArrayInputStream(new byte[0]));
    }

    @Override
    protected void onDestroy() {
        if (view != null) {
            view.destroy();
        }
        // Turned, it is made again and reads them again.
        if (isFinishing() && folder != null) {
            for (String page : new String[] {GUIDE, TUNER}) {
                File gone = new File(folder, page);
                if (gone.exists() && !gone.delete()) {
                    Say.line(NeueActivity.ASK, "guide: " + page + " was not deleted");
                }
            }
        }
        super.onDestroy();
    }
}
