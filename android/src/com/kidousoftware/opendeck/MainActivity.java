package com.kidousoftware.opendeck;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.DhcpInfo;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;

import org.json.JSONArray;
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
 * Appli tablette OpenDeck : écran de démarrage animé (le même que sur le PC) pendant la recherche du PC,
 * puis affichage du pupitre servi par le PC.
 * Recherche : USB (adb reverse) → dernier PC connu → appel UDP sur le Wi-Fi → analyse du réseau local.
 * Le PC est reconnu par son identifiant, pas par son IP : un changement d'adresse ne gêne pas.
 */
public class MainActivity extends Activity {
    private static final int HTTP_PORT = 8765, UDP_PORT = 8766;
    private static final String SPLASH = "file:///android_asset/splash.html";

    /** Un PC trouvé sur le réseau. */
    static final class Pc {
        final String ip, id, host;
        Pc(String ip, String id, String host) { this.ip = ip; this.id = id; this.host = host; }
    }

    private final Handler ui = new Handler(Looper.getMainLooper());
    private SharedPreferences prefs;
    private WebView web;
    private volatile boolean searching;
    private String current;                 // IP du PC affiché, null pendant la recherche
    private boolean splashReady;
    private long splashAt;
    private int failedRounds;
    private String stTitle = "Recherche du PC…", stSub = null;
    private boolean stBusy = true, manualShown;
    private List<Pc> choices = new ArrayList<>();

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        prefs = getSharedPreferences("opendeck", MODE_PRIVATE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        web = new WebView(this);
        web.setBackgroundColor(0xFF0B1016);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setTextZoom(100);
        s.setSupportZoom(false);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        s.setAllowFileAccess(true);
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onReceivedError(WebView v, WebResourceRequest req, WebResourceError err) {
                if (req.isForMainFrame() && req.getUrl().toString().startsWith("http")) lost();
            }
        });
        web.addJavascriptInterface(new Bridge(), "OpenDeckApp");
        setContentView(web);
        showSplash();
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
            manualShown = true;
            status("Déconnecté", "Recherche automatique en cours. Tu peux aussi saisir l'adresse du PC.", true);
            showSplash();
            startSearch();
        } else super.onBackPressed();
    }

    private void immersive() {
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }

    // ---------------------------------------------------------------------------------------------
    // Écran de recherche (splash.html, même animation que sur le PC)
    // ---------------------------------------------------------------------------------------------

    private void showSplash() {
        current = null;
        splashReady = false;
        splashAt = System.currentTimeMillis();
        web.loadUrl(SPLASH);
    }

    /** Met à jour le texte de l'écran de recherche (depuis n'importe quel thread). */
    private void status(final String title, final String sub, final boolean busy) {
        ui.post(() -> {
            stTitle = title;
            if (sub != null) stSub = sub;
            stBusy = busy;
            pushStatus();
        });
    }

    private void pushStatus() {
        if (current != null || !splashReady) return;
        js("setStatus(" + JSONObject.quote(stTitle) + "," + (stSub == null ? "null" : JSONObject.quote(stSub)) + "," + stBusy + ")");
        js("showManual(" + manualShown + "," + JSONObject.quote(prefs.getString("manual", "")) + ")");
        JSONArray a = new JSONArray();
        try {
            for (Pc p : choices) a.put(new JSONObject().put("host", p.host).put("ip", p.ip));
        } catch (Exception ignored) { }
        js("showChoices(" + a + ")");
    }

    private void js(String code) { web.evaluateJavascript(code, null); }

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
                Pc pref = preferred(found);
                if (found.size() == 1 || pref != null) {
                    final Pc pc = pref != null ? pref : found.get(0);
                    searching = false;
                    ui.post(() -> open(pc));
                    return;
                }
                if (found.size() > 1) {
                    searching = false;
                    ui.post(() -> {
                        choices = found;
                        status("Plusieurs PC trouvés", "Choisis celui à piloter. La tablette s'en souviendra, même si son adresse change.", false);
                    });
                    return;
                }
                failedRounds++;
                if (failedRounds == 2) ui.post(() -> { manualShown = true; pushStatus(); });
                status("PC introuvable, nouvelle recherche…", "Vérifie qu'OpenDeck est lancé sur le PC et que la tablette est sur le même réseau.", true);
                sleep(3000);
            }
        }).start();
    }

    private Pc preferred(List<Pc> found) {
        String id = prefs.getString("pc_id", "");
        for (Pc p : found) if (!id.isEmpty() && p.id.equals(id)) return p;
        return null;
    }

    /** Une passe de recherche complète ; renvoie les PC trouvés. */
    private List<Pc> find() {
        List<Pc> out = new ArrayList<>();
        status("Recherche par USB…", null, true);
        Pc usb = ping("127.0.0.1", 900);
        if (usb != null) { out.add(usb); return out; }

        String last = prefs.getString("last", null), lastId = prefs.getString("pc_id", "");
        if (last != null && !last.equals("127.0.0.1")) {
            status("Connexion au dernier PC…", null, true);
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
            status("Pas de Wi-Fi", "Branche la tablette en USB (débogage activé) ou connecte-la au Wi-Fi du PC.", true);
            return out;
        }
        status("Recherche sur le Wi-Fi…", null, true);
        out.addAll(broadcast(dhcp));
        if (!out.isEmpty()) return out;

        status("Analyse du réseau…", "Recherche du PC parmi les appareils du réseau " + prefix(dhcp) + "x", true);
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

    /** Masque du réseau (ordre normal) ; /24 par défaut si inconnu ou trop large. */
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

    /** Interroge en parallèle chaque adresse du réseau local sur le port d'OpenDeck. */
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

    private void open(Pc pc) {
        failedRounds = 0;
        manualShown = false;
        choices = new ArrayList<>();
        SharedPreferences.Editor e = prefs.edit().putString("last", pc.ip);
        if (!pc.ip.equals("127.0.0.1") && !pc.id.isEmpty()) e.putString("pc_id", pc.id);
        e.apply();
        current = pc.ip;
        // l'animation a déjà été vue en entier sur l'écran de recherche : le pupitre ne la rejoue pas
        boolean seen = System.currentTimeMillis() - splashAt > 1500;
        web.loadUrl("http://" + hostPort(pc.ip) + "/deck" + (seen ? "?nosplash" : ""));
    }

    private void lost() {
        if (current == null) return;
        status("Connexion perdue, recherche du PC…", null, true);
        showSplash();
        startSearch();
    }

    private static String hostPort(String host) {
        return host.contains(":") ? host : host + ":" + HTTP_PORT;
    }

    // ---------------------------------------------------------------------------------------------
    // Pont avec les pages (écran de recherche et pupitre)
    // ---------------------------------------------------------------------------------------------

    /** Exposé aux pages sous le nom « OpenDeckApp ». */
    final class Bridge {
        @JavascriptInterface public void splashReady() {
            ui.post(() -> { splashReady = true; pushStatus(); });
        }

        @JavascriptInterface public void connectManual(final String h) {
            status("Connexion à " + h + "…", null, true);
            new Thread(() -> {
                Pc p = ping(h.trim(), 2000);
                ui.post(() -> {
                    if (p != null) { prefs.edit().putString("manual", h.trim()).apply(); searching = false; open(p); }
                    else status("Pas d'OpenDeck à l'adresse " + h, null, false);
                });
            }).start();
        }

        @JavascriptInterface public void choose(final int i) {
            ui.post(() -> { if (i >= 0 && i < choices.size()) open(choices.get(i)); });
        }

        @JavascriptInterface public int versionCode() {
            try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionCode; } catch (Exception e) { return 0; }
        }

        @JavascriptInterface public String versionName() {
            try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception e) { return ""; }
        }

        /** Appelé par le pupitre quand le PC ne répond plus : on relance la recherche (l'IP a pu changer). */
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

    private static void sleep(long ms) { try { Thread.sleep(ms); } catch (InterruptedException ignored) { } }
}
