package com.kidousoftware.opendeck;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.DhcpInfo;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

/**
 * Appli tablette : trouve le PC tout seul puis affiche le pupitre servi par le PC.
 * Ordre de recherche : USB (adb reverse) → dernier PC connu → diffusion UDP → analyse du réseau local.
 * Le PC est reconnu par son identifiant, pas par son IP : un changement d'adresse ne gêne pas.
 */
public class MainActivity extends Activity {
    private static final int HTTP_PORT = 8765, UDP_PORT = 8766;
    private static final int BG = 0xFF0B1016, MUTED = 0xFF8A97A3, ACCENT = 0xFF4FC3C7;

    /** Un PC trouvé sur le réseau. */
    static final class Pc {
        final String ip, id, host;
        Pc(String ip, String id, String host) { this.ip = ip; this.id = id; this.host = host; }
    }

    private final Handler ui = new Handler(Looper.getMainLooper());
    private SharedPreferences prefs;
    private WebView web;
    private LinearLayout status, manual, chooser;
    private TextView statusText, statusSub;
    private EditText hostInput;
    private volatile boolean searching;
    private String current;
    private int failedRounds;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        prefs = getSharedPreferences("opendeck", MODE_PRIVATE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(BG);

        web = new WebView(this);
        web.setBackgroundColor(BG);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setTextZoom(100);
        s.setSupportZoom(false);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView v, WebResourceRequest req, WebResourceError err) {
                if (req.isForMainFrame()) lost();
            }
            @Override public void onPageFinished(WebView v, String url) {
                if (current != null && url.startsWith("http")) status.setVisibility(View.GONE);
            }
        });
        web.addJavascriptInterface(new Bridge(), "OpenDeckApp");
        web.setVisibility(View.INVISIBLE);
        root.addView(web, new FrameLayout.LayoutParams(-1, -1));

        status = new LinearLayout(this);
        status.setOrientation(LinearLayout.VERTICAL);
        status.setGravity(Gravity.CENTER);
        status.setBackgroundColor(BG);
        TextView title = text("OpenDeck", 44, Color.WHITE);
        title.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        status.addView(title);
        statusText = text("Recherche du PC…", 20, ACCENT);
        statusText.setPadding(0, dp(18), 0, dp(6));
        status.addView(statusText);
        statusSub = text("Lance OpenDeck sur le PC, puis branche la tablette en USB ou connecte-la au même Wi-Fi.", 15, MUTED);
        statusSub.setPadding(dp(40), 0, dp(40), 0);
        status.addView(statusSub);

        chooser = new LinearLayout(this);
        chooser.setOrientation(LinearLayout.VERTICAL);
        chooser.setGravity(Gravity.CENTER);
        chooser.setPadding(0, dp(20), 0, 0);
        chooser.setVisibility(View.GONE);
        status.addView(chooser);

        manual = new LinearLayout(this);
        manual.setOrientation(LinearLayout.HORIZONTAL);
        manual.setGravity(Gravity.CENTER);
        manual.setPadding(0, dp(26), 0, 0);
        hostInput = new EditText(this);
        hostInput.setHint("Adresse du PC (ex. 192.168.0.10)");
        hostInput.setHintTextColor(0xFF55606B);
        hostInput.setTextColor(Color.WHITE);
        hostInput.setSingleLine(true);
        hostInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        hostInput.setImeOptions(EditorInfo.IME_ACTION_GO);
        hostInput.setText(prefs.getString("manual", ""));
        hostInput.setOnEditorActionListener((v, id, ev) -> { connectManual(); return true; });
        manual.addView(hostInput, new LinearLayout.LayoutParams(dp(320), ViewGroup.LayoutParams.WRAP_CONTENT));
        Button go = new Button(this);
        go.setText("Connecter");
        go.setOnClickListener(v -> connectManual());
        manual.addView(go);
        manual.setVisibility(View.GONE);
        status.addView(manual);
        root.addView(status, new FrameLayout.LayoutParams(-1, -1));

        setContentView(root);
    }

    @Override protected void onResume() {
        super.onResume();
        immersive();
        if (current == null) startSearch();
    }

    @Override protected void onPause() {
        searching = false;
        super.onPause();
    }

    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) immersive();
    }

    @Override public void onBackPressed() {
        if (current != null) {
            current = null;
            web.loadUrl("about:blank");
            web.setVisibility(View.INVISIBLE);
            status.setVisibility(View.VISIBLE);
            manual.setVisibility(View.VISIBLE);
            statusText.setText("Déconnecté");
            statusSub.setText("Recherche automatique en cours. Tu peux aussi saisir l'adresse du PC.");
            startSearch();
        } else super.onBackPressed();
    }

    private void immersive() {
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }

    // ---------------------------------------------------------------------------------------------
    // Recherche du PC
    // ---------------------------------------------------------------------------------------------

    private void startSearch() {
        if (searching) return;
        searching = true;
        new Thread(() -> {
            while (searching) {
                List<Pc> found = find();
                if (!searching) return;
                if (found.size() == 1 || (found.size() > 1 && preferred(found) != null)) {
                    final Pc pc = found.size() == 1 ? found.get(0) : preferred(found);
                    searching = false;
                    ui.post(() -> open(pc));
                    return;
                }
                if (found.size() > 1) {
                    searching = false;
                    ui.post(() -> choose(found));
                    return;
                }
                failedRounds++;
                if (failedRounds == 2) ui.post(() -> manual.setVisibility(View.VISIBLE));
                progress("PC introuvable, nouvelle recherche…", "Vérifie que OpenDeck est lancé sur le PC et que la tablette est sur le même réseau.");
                sleep(3000);
            }
        }).start();
    }

    private Pc preferred(List<Pc> found) {
        String id = prefs.getString("pc_id", "");
        for (Pc p : found) if (p.id.equals(id)) return p;
        return null;
    }

    /** Une passe de recherche complète ; renvoie les PC trouvés. */
    private List<Pc> find() {
        List<Pc> out = new ArrayList<>();
        progress("Recherche par USB…", null);
        Pc usb = ping("127.0.0.1", 900);
        if (usb != null) { out.add(usb); return out; }

        String last = prefs.getString("last", null), lastId = prefs.getString("pc_id", "");
        if (last != null && !last.equals("127.0.0.1")) {
            progress("Connexion au dernier PC…", null);
            Pc p = ping(last, 1200);
            if (p != null && (lastId.isEmpty() || p.id.equals(lastId))) { out.add(p); return out; }
        }
        String m = prefs.getString("manual", "");
        if (!m.isEmpty()) {
            Pc p = ping(m, 1200);
            if (p != null) { out.add(p); return out; }
        }

        DhcpInfo dhcp = dhcp();
        if (dhcp == null || dhcp.ipAddress == 0) {
            progress("Pas de Wi-Fi", "Branche la tablette en USB (débogage activé) ou connecte-la au Wi-Fi du PC.");
            return out;
        }

        progress("Recherche sur le Wi-Fi…", null);
        out.addAll(broadcast(dhcp));
        if (!out.isEmpty()) return out;

        progress("Analyse du réseau…", "Recherche du PC parmi les appareils du réseau " + prefix(dhcp) + "x");
        out.addAll(scan(dhcp));
        return out;
    }

    private DhcpInfo dhcp() {
        try {
            WifiManager wm = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            return wm == null || !wm.isWifiEnabled() ? null : wm.getDhcpInfo();
        } catch (Exception e) {
            return null;
        }
    }

    /** Adresses IPv4 de DhcpInfo : entier en ordre little-endian. */
    private static String ip(int a) { return (a & 0xFF) + "." + (a >> 8 & 0xFF) + "." + (a >> 16 & 0xFF) + "." + (a >>> 24); }
    private static int swap(int a) { return Integer.reverseBytes(a); }
    private static String prefix(DhcpInfo d) { String s = ip(d.ipAddress); return s.substring(0, s.lastIndexOf('.') + 1); }

    /** Masque du réseau (en ordre normal) ; /24 par défaut si inconnu ou trop large. */
    private static int mask(DhcpInfo d) {
        int m = swap(d.netmask);
        if (m == 0 || Integer.bitCount(m) < 22) m = 0xFFFFFF00;     // au plus 1022 adresses à analyser
        return m;
    }

    private List<Pc> broadcast(DhcpInfo d) {
        Map<String, Pc> found = new LinkedHashMap<>();
        WifiManager wm = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        WifiManager.MulticastLock lock = null;
        try (DatagramSocket sock = new DatagramSocket()) {
            if (wm != null) { lock = wm.createMulticastLock("opendeck"); lock.acquire(); }
            sock.setBroadcast(true);
            byte[] q = "OPENDECK?".getBytes("UTF-8");
            int me = swap(d.ipAddress), m = mask(d);
            String directed = ip(swap((me & m) | ~m));
            for (String target : new String[]{"255.255.255.255", directed}) {
                try { sock.send(new DatagramPacket(q, q.length, InetAddress.getByName(target), UDP_PORT)); } catch (Exception ignored) { }
            }
            long end = System.currentTimeMillis() + 1500;
            byte[] buf = new byte[512];
            while (System.currentTimeMillis() < end) {
                sock.setSoTimeout((int) Math.max(1, end - System.currentTimeMillis()));
                DatagramPacket p = new DatagramPacket(buf, buf.length);
                try { sock.receive(p); } catch (SocketTimeoutException e) { break; }
                try {
                    JSONObject j = new JSONObject(new String(p.getData(), 0, p.getLength(), "UTF-8"));
                    if (!"opendeck".equals(j.optString("app"))) continue;
                    String a = p.getAddress().getHostAddress();
                    found.put(j.optString("id", a), new Pc(a, j.optString("id", ""), j.optString("host", a)));
                } catch (Exception ignored) { }
            }
        } catch (Exception ignored) {
        } finally {
            if (lock != null && lock.isHeld()) lock.release();
        }
        return new ArrayList<>(found.values());
    }

    /** Interroge en parallèle chaque adresse du réseau local sur le port de OpenDeck. */
    private List<Pc> scan(DhcpInfo d) {
        int me = swap(d.ipAddress), m = mask(d), net = me & m, n = ~m;
        List<Pc> found = Collections.synchronizedList(new ArrayList<>());
        ExecutorService pool = Executors.newFixedThreadPool(48);
        for (int h = 1; h < n; h++) {
            final int addr = net | h;
            if (addr == me) continue;
            pool.execute(() -> {
                if (!searching) return;
                Pc p = ping(ip(swap(addr)), 700);
                if (p != null) found.add(p);
            });
        }
        pool.shutdown();
        try { pool.awaitTermination(30, TimeUnit.SECONDS); } catch (InterruptedException ignored) { }
        pool.shutdownNow();
        return found;
    }

    /** Vérifie qu'un OpenDeck répond à cette adresse ; renvoie son identité ou null. */
    private static Pc ping(String host, int timeout) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL("http://" + hostPort(host) + "/api/ping").openConnection();
            c.setConnectTimeout(timeout);
            c.setReadTimeout(timeout + 500);
            if (c.getResponseCode() != 200) return null;
            JSONObject j = new JSONObject(read(c.getInputStream()));
            if (!"opendeck".equals(j.optString("app"))) return null;
            return new Pc(host, j.optString("id", ""), j.optString("host", host));
        } catch (Exception e) {
            return null;
        } finally {
            if (c != null) c.disconnect();
        }
    }

    private static String read(InputStream in) throws Exception {
        ByteArrayOutputStream bo = new ByteArrayOutputStream();
        byte[] buf = new byte[1024];
        int n;
        while ((n = in.read(buf)) > 0 && bo.size() < 16384) bo.write(buf, 0, n);
        return bo.toString("UTF-8");
    }

    /** Plusieurs PC trouvés : on laisse choisir. */
    private void choose(List<Pc> pcs) {
        statusText.setText("Plusieurs PC trouvés");
        statusSub.setText("Choisis celui à piloter. La tablette s'en souviendra, même si son adresse change.");
        chooser.removeAllViews();
        for (Pc p : pcs) {
            Button b = new Button(this);
            b.setText(p.host + "   (" + p.ip + ")");
            b.setAllCaps(false);
            b.setOnClickListener(v -> { chooser.setVisibility(View.GONE); open(p); });
            chooser.addView(b, new LinearLayout.LayoutParams(dp(420), ViewGroup.LayoutParams.WRAP_CONTENT));
        }
        chooser.setVisibility(View.VISIBLE);
    }

    private void connectManual() {
        final String h = hostInput.getText().toString().trim();
        if (h.isEmpty()) return;
        statusText.setText("Connexion à " + h + "…");
        new Thread(() -> {
            Pc p = ping(h, 2000);
            ui.post(() -> {
                if (p != null) { prefs.edit().putString("manual", h).apply(); searching = false; open(p); }
                else statusText.setText("Pas de OpenDeck à l'adresse " + h);
            });
        }).start();
    }

    private void open(Pc pc) {
        current = pc.ip;
        failedRounds = 0;
        SharedPreferences.Editor e = prefs.edit().putString("last", pc.ip);
        if (!pc.ip.equals("127.0.0.1") && !pc.id.isEmpty()) e.putString("pc_id", pc.id);
        e.apply();
        statusText.setText(pc.ip.equals("127.0.0.1") ? "PC trouvé par USB" : "Connecté à " + pc.host);
        manual.setVisibility(View.GONE);
        chooser.setVisibility(View.GONE);
        web.setVisibility(View.VISIBLE);
        web.loadUrl("http://" + hostPort(pc.ip) + "/deck");
    }

    private void lost() {
        if (current == null) return;
        current = null;
        web.loadUrl("about:blank");
        web.setVisibility(View.INVISIBLE);
        status.setVisibility(View.VISIBLE);
        statusText.setText("Connexion perdue, recherche du PC…");
        startSearch();
    }

    private void progress(final String title, final String sub) {
        ui.post(() -> {
            if (current != null) return;
            statusText.setText(title);
            if (sub != null) statusSub.setText(sub);
        });
    }

    private static String hostPort(String host) {
        return host.contains(":") ? host : host + ":" + HTTP_PORT;
    }

    // ---------------------------------------------------------------------------------------------
    // Pont avec la page du pupitre : reconnexion et mise à jour de l'appli (APK fourni par le PC)
    // ---------------------------------------------------------------------------------------------

    /** Exposé à la page du pupitre sous le nom « OpenDeckApp ». */
    final class Bridge {
        @JavascriptInterface public int versionCode() {
            try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionCode; } catch (Exception e) { return 0; }
        }

        @JavascriptInterface public String versionName() {
            try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception e) { return ""; }
        }

        /** Appelé par la page quand le PC ne répond plus : on relance la recherche (l'IP a pu changer). */
        @JavascriptInterface public void reconnect() {
            ui.post(MainActivity.this::lost);
        }

        @JavascriptInterface public void install(final String path) {
            final String host = current;
            if (host == null || path == null || !path.startsWith("/api/app/apk")) return;   // seulement depuis le PC connecté
            ui.post(() -> Toast.makeText(MainActivity.this, "Téléchargement de la mise à jour…", Toast.LENGTH_SHORT).show());
            new Thread(() -> {
                File out = new File(getCacheDir(), ApkProvider.FILE);
                HttpURLConnection c = null;
                try {
                    c = (HttpURLConnection) new URL("http://" + hostPort(host) + path).openConnection();
                    c.setConnectTimeout(5000);
                    c.setReadTimeout(30000);
                    if (c.getResponseCode() != 200) throw new Exception("HTTP " + c.getResponseCode());
                    try (InputStream in = c.getInputStream(); FileOutputStream fo = new FileOutputStream(out)) {
                        byte[] buf = new byte[65536];
                        int n;
                        while ((n = in.read(buf)) > 0) fo.write(buf, 0, n);
                    }
                    ui.post(() -> {
                        Intent i = new Intent(Intent.ACTION_INSTALL_PACKAGE, ApkProvider.uri());
                        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                        startActivity(i);
                    });
                } catch (Exception e) {
                    ui.post(() -> Toast.makeText(MainActivity.this, "Mise à jour impossible : " + e.getMessage(), Toast.LENGTH_LONG).show());
                } finally {
                    if (c != null) c.disconnect();
                }
            }).start();
        }
    }

    // ---- utilitaires ----
    private TextView text(String s, int sp, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setGravity(Gravity.CENTER);
        return t;
    }

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    private static void sleep(long ms) { try { Thread.sleep(ms); } catch (InterruptedException ignored) { } }
}
