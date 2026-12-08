package fi.sujuvuusvilkku.app;

import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.PowerManager;
import android.util.Log;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.work.Constraints;
import androidx.work.ExistingPeriodicWorkPolicy;
import androidx.work.NetworkType;
import androidx.work.PeriodicWorkRequest;
import androidx.work.WorkManager;
import com.google.android.gms.location.ActivityTransition;
import com.google.android.gms.location.ActivityTransitionEvent;
import com.google.android.gms.location.ActivityTransitionResult;
import com.google.android.gms.location.DetectedActivity;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Testiversion automaattipäivitys, kayttotapaukset.md Päätetyt valinnat "Automaattipäivitys".
 * Tallennuksen aikana tarkistaa GitHub Releasesista kerran tunnissa uusimman julkaisun, jolla on liite versio.json,
 * lataa APK:n verkosta riippumatta, tarkistaa SHA-256:n ja asentaa sen PackageInstallerin istunnolla, kun liikkumisen
 * tunnistus on viimeksi ilmoittanut STILL ja näyttö on sammuksissa (päätös C). Kun tallennus ei ole päällä, ei
 * tarkisteta ajastetusti, vaan sovelluksen avautuessa tarkistetaan, ladataan ja asennetaan heti ilman STILL- ja näyttöehtoa.
 * Tuotantoversiossa (BuildConfig.TEST_BUILD false) mitään tästä ei ajeta.
 */
final class Paivitys {
    static final String TAG = "Paivitys";
    static final String RELEASES_URL = "https://api.github.com/repos/jaakkokorhonen/sujuvuusvilkku/releases?per_page=5";
    static final String WORK_NAME = "paivitys";
    static final String CHANNEL = "paivitys";
    static final int NOTIF_CONFIRM = 7001;
    static final int NOTIF_UPDATED = 7002;
    static final int NOTIF_BOOTED = 7003;
    static final String PREFS = "paivitys";
    static final String APK_FILE = "paivitys.apk";

    private static boolean initialized;
    private static final Object LOCK = new Object();
    private static volatile boolean installing;
    /** Sovelluksen avauksen tarkistusten väli. GitHubin tunnistamaton raja on 60 pyyntöä tunnissa, ja jokainen näytön avaus on onResume. */
    static final long OPEN_CHECK_INTERVAL_MS = 10 * 60 * 1000L;
    static final String KEY_OPEN = "avaus";

    private Paivitys() {}

    static SharedPreferences prefs(Context c) {
        return c.getApplicationContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    static void setStatus(Context c, String status) {
        setStatus(c, status, false);
    }

    /** asennetaan kertoo verkkonäkymälle, että tilarivin päivitysteksti voittaa muut viestit, koska teksti on käännetty. */
    static void setStatus(Context c, String status, boolean asennetaan) {
        Log.i(TAG, "tila: " + status);
        prefs(c).edit().putString("status", status).apply();
        RaakadataPlugin plugin = RaakadataPlugin.instance;
        if (plugin != null) plugin.paivitysStatus(status, asennetaan);
    }

    static String status(Context c) {
        return prefs(c).getString("status", Kieli.s(c, R.string.paivitys_ei_tarkistettu));
    }

    static long installedVersionCode(Context c) {
        try {
            PackageInfo pi = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            return pi.getLongVersionCode();
        } catch (PackageManager.NameNotFoundException e) {
            return 0;
        }
    }

    static boolean recording(Context c) {
        return prefs(c).getBoolean("tallennus", false);
    }

    /**
     * Tallennus alkoi: tunnin välein ajettava tarkistus. WorkManager valittiin, koska Androidin ohje "Task scheduling"
     * (developer.android.com/develop/background-work/background-tasks/persistent) suosittaa sitä pysyvään, ajastettuun
     * taustatyöhön, joka säilyy prosessin kuolemasta ja uudelleenkäynnistyksestä. PeriodicWorkRequestin alaraja on
     * 15 minuuttia, joten tunti kelpaa. Verkkoehto on vain CONNECTED, koska päätös on "ei. aina." eli mikä tahansa verkko.
     */
    static void recordingStarted(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        Context app = context.getApplicationContext();
        registerReceivers(app);
        prefs(app).edit().putBoolean("tallennus", true).apply();
        enqueuePeriodic(app);
    }

    static void enqueuePeriodic(Context app) {
        PeriodicWorkRequest req = new PeriodicWorkRequest.Builder(PaivitysWorker.class, 1, TimeUnit.HOURS)
            .setConstraints(constraints()).build();
        WorkManager.getInstance(app).enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, req);
    }

    /** Tallennus loppui: ajastettu tarkistus pois ja STILL-tieto nollataan, jotta vanha true ei asenna liikkeessä. */
    static void recordingStopped(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        Context app = context.getApplicationContext();
        prefs(app).edit().putBoolean("tallennus", false).remove("still").apply();
        WorkManager.getInstance(app).cancelUniqueWork(WORK_NAME);
    }

    /** MainActivityn onResume. Kun tallennus ei ole päällä, tarkistetaan ja asennetaan heti, enintään kerran 10 minuutissa. */
    static void onAppOpen(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        Context app = context.getApplicationContext();
        registerReceivers(app);
        if (recording(app)) return;
        SharedPreferences p = prefs(app);
        long now = System.currentTimeMillis();
        if (now - p.getLong("avausTarkistus", 0) < OPEN_CHECK_INTERVAL_MS) {
            // Ladattu APK asennetaan silti, jos edellinen avaus ehti ladata sen.
            tryInstall(app, true);
            return;
        }
        p.edit().putLong("avausTarkistus", now).apply();
        WorkManager.getInstance(app).enqueueUniqueWork(WORK_NAME + "-avaus", androidx.work.ExistingWorkPolicy.KEEP,
            new androidx.work.OneTimeWorkRequest.Builder(PaivitysWorker.class).setConstraints(constraints())
                .setInputData(new androidx.work.Data.Builder().putBoolean(KEY_OPEN, true).build()).build());
    }

    static Constraints constraints() {
        return new Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build();
    }

    /** Näytön sammumisen vastaanotin prosessiin, kerran. */
    static void registerReceivers(Context app) {
        synchronized (LOCK) {
            if (!initialized) {
                initialized = true;
                // ACTION_SCREEN_OFF ei toimi manifestissa, joten vastaanotin rekisteröidään prosessiin.
                app.registerReceiver(new BroadcastReceiver() {
                    @Override public void onReceive(Context c, Intent i) { tryInstall(c, false); }
                }, new IntentFilter(Intent.ACTION_SCREEN_OFF));
                createChannel(app);
            }
        }
    }

    /** Tarkistus ja lataus. Ajetaan WorkManagerin säikeessä. Virheessä odotetaan seuraavaa tunnin ajoa. */
    static boolean check(Context c, boolean appOpen) {
        if (!BuildConfig.TEST_BUILD) return true;
        // Jaksollinen ja avauksen työ voivat osua päällekkäin. Sama latauksen välitiedosto, joten vuorotellen.
        synchronized (CHECK_LOCK) { return checkLocked(c, appOpen); }
    }

    private static final Object CHECK_LOCK = new Object();

    private static boolean checkLocked(Context c, boolean appOpen) {
        try {
            setStatus(c, Kieli.s(c, R.string.paivitys_tarkistetaan));
            JSONArray releases = new JSONArray(get(RELEASES_URL));
            String versioUrl = null;
            JSONArray assets = null;
            // API palauttaa julkaisut uusimmasta alkaen. Esijulkaisut ovat mukana, toisin kuin /releases/latest.
            for (int i = 0; i < releases.length() && versioUrl == null; i++) {
                JSONObject r = releases.getJSONObject(i);
                if (r.optBoolean("draft")) continue;
                JSONArray a = r.getJSONArray("assets");
                for (int j = 0; j < a.length(); j++) {
                    if ("versio.json".equals(a.getJSONObject(j).getString("name"))) {
                        versioUrl = a.getJSONObject(j).getString("browser_download_url");
                        assets = a;
                    }
                }
            }
            if (versioUrl == null) { setStatus(c, Kieli.s(c, R.string.paivitys_ei_julkaisua)); return true; }
            JSONObject versio = new JSONObject(get(versioUrl));
            long remote = versio.getLong("versionCode");
            String remoteName = versio.getString("versionName");
            long installed = installedVersionCode(c);
            Log.i(TAG, "asennettu " + installed + ", julkaisu " + remote + " " + remoteName);
            if (remote <= installed) { clearDownload(c); setStatus(c, Kieli.s(c, R.string.paivitys_ajan_tasalla)); return true; }

            String sha = versio.getString("sha256").toLowerCase(java.util.Locale.ROOT);
            File apk = new File(c.getFilesDir(), APK_FILE);
            SharedPreferences p = prefs(c);
            if (apk.exists() && sha.equals(p.getString("sha256", null)) && sha.equals(sha256(apk))) {
                setStatus(c, Kieli.s(c, R.string.paivitys_ladattu, remoteName));
                tryInstall(c, appOpen);
                return true;
            }
            String apkUrl = null;
            for (int j = 0; j < assets.length(); j++) {
                if (versio.getString("apk").equals(assets.getJSONObject(j).getString("name"))) apkUrl = assets.getJSONObject(j).getString("browser_download_url");
            }
            if (apkUrl == null) { setStatus(c, Kieli.s(c, R.string.paivitys_apk_puuttuu)); return true; }
            setStatus(c, Kieli.s(c, R.string.paivitys_ladataan, remoteName));
            File tmp = new File(c.getFilesDir(), APK_FILE + ".osa");
            download(apkUrl, tmp);
            String got = sha256(tmp);
            if (!sha.equals(got)) {
                tmp.delete();
                Log.w(TAG, "SHA-256 ei täsmää: " + got);
                setStatus(c, Kieli.s(c, R.string.paivitys_tiiviste));
                return true;
            }
            if (!tmp.renameTo(apk)) throw new java.io.IOException("rename");
            p.edit().putString("sha256", sha).putString("versionName", remoteName).putLong("versionCode", remote).apply();
            setStatus(c, Kieli.s(c, R.string.paivitys_ladattu, remoteName));
            tryInstall(c, appOpen);
            return true;
        } catch (Exception e) {
            Log.w(TAG, "tarkistus epäonnistui", e);
            setStatus(c, Kieli.s(c, R.string.paivitys_tarkistus_epaonnistui));
            // Ei nopeaa uusintaa: tunnistamaton raja on 60 pyyntöä tunnissa, ja seuraava tunnin ajo yrittää uudelleen.
            return true;
        }
    }

    static String get(String url) throws Exception {
        HttpURLConnection conn = open(url);
        try (InputStream in = conn.getInputStream()) {
            return new String(in.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8);
        } finally { conn.disconnect(); }
    }

    static void download(String url, File to) throws Exception {
        HttpURLConnection conn = open(url);
        try (InputStream in = conn.getInputStream(); OutputStream out = new FileOutputStream(to)) {
            in.transferTo(out);
        } finally { conn.disconnect(); }
    }

    static HttpURLConnection open(String url) throws Exception {
        HttpURLConnection conn = (HttpURLConnection) new URL(url).openConnection();
        conn.setConnectTimeout(30_000);
        conn.setReadTimeout(60_000);
        conn.setRequestProperty("Accept", url.startsWith("https://api.github.com") ? "application/vnd.github+json" : "application/octet-stream");
        conn.setRequestProperty("User-Agent", "sujuvuusvilkku");
        // GitHub ohjaa liitteet toiseen https-osoitteeseen. HttpURLConnection seuraa saman protokollan uudelleenohjauksen.
        int code = conn.getResponseCode();
        if (code != 200) { conn.disconnect(); throw new java.io.IOException("HTTP " + code + " " + url); }
        return conn;
    }

    static String sha256(File f) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        try (InputStream in = new FileInputStream(f)) {
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
        }
        StringBuilder sb = new StringBuilder();
        for (byte b : md.digest()) sb.append(String.format("%02x", b));
        return sb.toString();
    }

    /** ActivityReceiver kutsuu jokaisella tuloksella. Viimeisin tila säilytetään, jotta myös uusi prosessi tuntee sen. */
    static void onActivityIntent(Context c, Intent intent) {
        if (!BuildConfig.TEST_BUILD || !ActivityTransitionResult.hasResult(intent)) return;
        ActivityTransitionResult result = ActivityTransitionResult.extractResult(intent);
        if (result == null) return;
        Boolean still = null;
        for (ActivityTransitionEvent e : result.getTransitionEvents()) {
            boolean enter = e.getTransitionType() == ActivityTransition.ACTIVITY_TRANSITION_ENTER;
            if (e.getActivityType() == DetectedActivity.STILL) still = enter;
            else if (enter) still = false;
        }
        // STILL-tietoa käytetään vain tallennuksen aikana.
        if (still == null || !recording(c)) return;
        prefs(c).edit().putBoolean("still", still).apply();
        if (still) tryInstall(c, false);
    }

    /**
     * Asentaa ladatun ja tarkistetun APK:n, jos viimeisin liikkumisen tila on STILL ja näyttö on sammuksissa
     * (PowerManager.isInteractive false). Muuten APK odottaa seuraavaa ACTION_SCREEN_OFFia tai STILL-vaihdosta.
     * Sovelluksen avauksesta (appOpen) ja tallennuksen ollessa pois asennetaan heti ilman näitä ehtoja. Ilman tallennusta
     * näytön sammuminen tai STILL ei asenna, koska silloin päivitys kuuluu vain sovelluksen avaukseen.
     */
    static void tryInstall(Context context, boolean appOpen) {
        if (!BuildConfig.TEST_BUILD) return;
        Context c = context.getApplicationContext();
        SharedPreferences p = prefs(c);
        File apk = new File(c.getFilesDir(), APK_FILE);
        if (!apk.exists() || installing) return;
        if (p.getLong("versionCode", 0) <= installedVersionCode(c)) { clearDownload(c); return; }
        if (!recording(c)) {
            if (!appOpen) return;
            installing = true;
            setStatus(c, Kieli.s(c, R.string.paivitys_paivitetaan, p.getString("versionName", "")), true);
            new Thread(() -> install(c, apk, true), "paivitys-asennus").start();
            return;
        }
        boolean still = p.getBoolean("still", false);
        boolean interactive = c.getSystemService(PowerManager.class).isInteractive();
        if (!still || interactive) {
            Log.i(TAG, "asennus odottaa: still=" + still + " näyttö päällä=" + interactive);
            return;
        }
        installing = true;
        new Thread(() -> install(c, apk, false), "paivitys-asennus").start();
    }

    /** openInstall: asennus alkoi sovelluksen avauksesta tallennuksen ollessa pois. Silloin tallennus tarkistetaan uudelleen ennen commitia. */
    private static void install(Context c, File apk, boolean openInstall) {
        try {
            String sha = prefs(c).getString("sha256", "");
            if (!sha.equals(sha256(apk))) { apk.delete(); setStatus(c, Kieli.s(c, R.string.paivitys_tiiviste)); installing = false; return; }
            PackageInstaller pi = c.getPackageManager().getPackageInstaller();
            // Vahvistusta odottava istunto pidetään, muut omat istunnot hylätään, jotta jokainen näytön sammuminen
            // ei luo uutta istuntoa.
            int pendingId = prefs(c).getInt("odottavaIstunto", -1);
            boolean pendingAlive = false;
            for (PackageInstaller.SessionInfo info : pi.getMySessions()) {
                if (info.getSessionId() == pendingId) pendingAlive = true;
                else pi.abandonSession(info.getSessionId());
            }
            if (pendingAlive) {
                Log.i(TAG, "asennus odottaa vahvistusta istunnossa " + pendingId);
                installing = false;
                return;
            }
            prefs(c).edit().remove("odottavaIstunto").apply();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(c.getPackageName());
            params.setSize(apk.length());
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
            int id = pi.createSession(params);
            try (PackageInstaller.Session s = pi.openSession(id)) {
                try (InputStream in = new FileInputStream(apk); OutputStream out = s.openWrite(APK_FILE, 0, apk.length())) {
                    in.transferTo(out);
                    s.fsync(out);
                }
                Intent result = new Intent(c, PaivitysAsennusReceiver.class);
                // FLAG_MUTABLE, koska PackageInstaller lisää tulokseen tilan ja vahvistusintentin.
                PendingIntent pending = PendingIntent.getBroadcast(c, id, result, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
                if (openInstall && recording(c)) {
                    // Käyttäjä aloitti tallennuksen latauksen aikana. Ei commitia, APK jää odottamaan STILL-tilaa ja näytön sammumista.
                    s.abandon();
                    Log.i(TAG, "tallennus alkoi ennen commitia, asennus odottaa STILL-tilaa ja sammutettua näyttöä");
                    setStatus(c, Kieli.s(c, R.string.paivitys_odottaa_ehtoa));
                    installing = false;
                    return;
                }
                if (!recording(c)) setStatus(c, Kieli.s(c, R.string.paivitys_paivitetaan, prefs(c).getString("versionName", "")), true);
                else setStatus(c, Kieli.s(c, R.string.paivitys_asennetaan, prefs(c).getString("versionName", "")));
                s.commit(pending.getIntentSender());
            }
        } catch (Exception e) {
            Log.w(TAG, "asennus epäonnistui", e);
            setStatus(c, Kieli.s(c, R.string.paivitys_asennus_epaonnistui));
            installing = false;
        }
    }

    /** PaivitysAsennusReceiver kutsuu istunnon tuloksella. */
    static void onInstallResult(Context c, Intent intent) {
        int st = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        Log.i(TAG, "asennuksen tila " + st + " " + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        int sessionId = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1);
        if (st == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            SharedPreferences p = prefs(c);
            // Sama istunto ilmoitetaan vain kerran.
            if (sessionId != -1 && sessionId == p.getInt("odottavaIstunto", -1)) { installing = false; return; }
            p.edit().putInt("odottavaIstunto", sessionId).apply();
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null) {
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                PendingIntent pi = PendingIntent.getActivity(c, 1, confirm, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
                notify(c, NOTIF_CONFIRM, Kieli.s(c, R.string.paivitys_valmis_otsikko), Kieli.s(c, R.string.paivitys_valmis_teksti), pi);
            }
            setStatus(c, Kieli.s(c, R.string.paivitys_odottaa_vahvistusta));
        } else {
            if (sessionId == prefs(c).getInt("odottavaIstunto", -1)) prefs(c).edit().remove("odottavaIstunto").apply();
            if (st != PackageInstaller.STATUS_SUCCESS) setStatus(c, Kieli.s(c, R.string.paivitys_asennus_epaonnistui));
        }
        // Onnistuessa prosessi päättyy ja PaivitettyReceiver hoitaa loput.
        installing = false;
    }

    /** Poistaa ladatun APK:n ja sen tiedot, kun julkaisu ei ole asennettua uudempi. */
    static void clearDownload(Context c) {
        new File(c.getFilesDir(), APK_FILE).delete();
        prefs(c).edit().remove("sha256").remove("versionName").remove("versionCode").remove("odottavaIstunto").apply();
    }

    static void createChannel(Context c) {
        NotificationChannel ch = new NotificationChannel(CHANNEL, Kieli.s(c, R.string.paivitys_kanava), NotificationManager.IMPORTANCE_HIGH);
        c.getSystemService(NotificationManager.class).createNotificationChannel(ch);
    }

    static void notify(Context c, int id, String title, String text, PendingIntent tap) {
        createChannel(c);
        NotificationManagerCompat nm = NotificationManagerCompat.from(c);
        // AVOIN: POST_NOTIFICATIONS on ajonaikainen lupa Android 13:sta alkaen. Sovellus ei kysy sitä itse,
        // joten ilmoitus näkyy vain, jos lupa on myönnetty aiemmin. Puuttuva lupa kirjataan lokiin.
        if (!nm.areNotificationsEnabled()) { Log.w(TAG, "ilmoitukset estetty, ei näytetä: " + text); return; }
        nm.notify(id, new NotificationCompat.Builder(c, CHANNEL)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(tap)
            .setAutoCancel(true)
            .build());
    }
}
