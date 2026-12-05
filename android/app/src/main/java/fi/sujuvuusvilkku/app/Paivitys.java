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
 * Tarkistaa GitHub Releasesista kerran tunnissa ja käynnistyessä uusimman julkaisun, jolla on liite versio.json,
 * lataa APK:n verkosta riippumatta, tarkistaa SHA-256:n ja asentaa sen PackageInstallerin istunnolla, kun liikkumisen
 * tunnistus on viimeksi ilmoittanut STILL ja näyttö on sammuksissa (päätös C).
 * Tuotantoversiossa (BuildConfig.TEST_BUILD false) mitään tästä ei ajeta.
 */
final class Paivitys {
    static final String TAG = "Paivitys";
    static final String RELEASES_URL = "https://api.github.com/repos/jaakkokorhonen/sujuvuusvilkku/releases?per_page=5";
    static final String WORK_NAME = "paivitys";
    static final String CHANNEL = "paivitys";
    static final int NOTIF_CONFIRM = 7001;
    static final int NOTIF_UPDATED = 7002;
    static final String PREFS = "paivitys";
    static final String APK_FILE = "paivitys.apk";

    private static boolean initialized;
    private static final Object LOCK = new Object();
    private static volatile boolean installing;

    private Paivitys() {}

    static SharedPreferences prefs(Context c) {
        return c.getApplicationContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    static void setStatus(Context c, String status) {
        Log.i(TAG, "tila: " + status);
        prefs(c).edit().putString("status", status).apply();
    }

    static String status(Context c) {
        return prefs(c).getString("status", "ei tarkistettu");
    }

    static long installedVersionCode(Context c) {
        try {
            PackageInfo pi = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            return pi.getLongVersionCode();
        } catch (PackageManager.NameNotFoundException e) {
            return 0;
        }
    }

    /**
     * Käynnistää tunnin välein ajettavan tarkistuksen ja yhden tarkistuksen heti. Kutsutaan sovelluksen käynnistyessä.
     * WorkManager valittiin, koska Androidin ohje "Task scheduling" (developer.android.com/develop/background-work/background-tasks/persistent)
     * suosittaa sitä pysyvään, ajastettuun taustatyöhön, joka säilyy prosessin kuolemasta ja uudelleenkäynnistyksestä.
     * Handler toimisi vain prosessin eläessä, ja prosessi elää vain tallennuksen aikana. PeriodicWorkRequestin alaraja
     * on 15 minuuttia, joten tunti kelpaa. Verkkoehto on vain CONNECTED, koska päätös on "ei. aina." eli mikä tahansa verkko.
     */
    static void init(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        Context app = context.getApplicationContext();
        registerReceivers(app);
        Constraints constraints = new Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build();
        PeriodicWorkRequest req = new PeriodicWorkRequest.Builder(PaivitysWorker.class, 1, TimeUnit.HOURS)
            .setConstraints(constraints).build();
        WorkManager wm = WorkManager.getInstance(app);
        wm.enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, req);
        // Käynnistyksen tarkistus yksilöllisenä, jotta peräkkäiset käynnistykset eivät kasaa töitä.
        wm.enqueueUniqueWork(WORK_NAME + "-heti", androidx.work.ExistingWorkPolicy.KEEP,
            new androidx.work.OneTimeWorkRequest.Builder(PaivitysWorker.class).setConstraints(constraints).build());
    }

    /** Näytön sammumisen vastaanotin prosessiin, kerran. */
    static void registerReceivers(Context app) {
        synchronized (LOCK) {
            if (!initialized) {
                initialized = true;
                // ACTION_SCREEN_OFF ei toimi manifestissa, joten vastaanotin rekisteröidään prosessiin.
                app.registerReceiver(new BroadcastReceiver() {
                    @Override public void onReceive(Context c, Intent i) { tryInstall(c); }
                }, new IntentFilter(Intent.ACTION_SCREEN_OFF));
                createChannel(app);
            }
        }
    }

    /** Tarkistus ja lataus. Ajetaan WorkManagerin säikeessä. Virheessä odotetaan seuraavaa tunnin ajoa. */
    static boolean check(Context c) {
        if (!BuildConfig.TEST_BUILD) return true;
        // Jaksollinen ja käynnistyksen työ voivat osua päällekkäin. Sama latauksen välitiedosto, joten vuorotellen.
        synchronized (CHECK_LOCK) { return checkLocked(c); }
    }

    private static final Object CHECK_LOCK = new Object();

    private static boolean checkLocked(Context c) {
        try {
            setStatus(c, "tarkistetaan");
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
            if (versioUrl == null) { setStatus(c, "ei julkaisua"); return true; }
            JSONObject versio = new JSONObject(get(versioUrl));
            long remote = versio.getLong("versionCode");
            String remoteName = versio.getString("versionName");
            long installed = installedVersionCode(c);
            Log.i(TAG, "asennettu " + installed + ", julkaisu " + remote + " " + remoteName);
            if (remote <= installed) { setStatus(c, "ajan tasalla"); return true; }

            String sha = versio.getString("sha256").toLowerCase(java.util.Locale.ROOT);
            File apk = new File(c.getFilesDir(), APK_FILE);
            SharedPreferences p = prefs(c);
            if (apk.exists() && sha.equals(p.getString("sha256", null)) && sha.equals(sha256(apk))) {
                setStatus(c, "päivitys ladattu " + remoteName);
                tryInstall(c);
                return true;
            }
            String apkUrl = null;
            for (int j = 0; j < assets.length(); j++) {
                if (versio.getString("apk").equals(assets.getJSONObject(j).getString("name"))) apkUrl = assets.getJSONObject(j).getString("browser_download_url");
            }
            if (apkUrl == null) { setStatus(c, "APK puuttuu julkaisusta"); return true; }
            setStatus(c, "ladataan " + remoteName);
            File tmp = new File(c.getFilesDir(), APK_FILE + ".osa");
            download(apkUrl, tmp);
            String got = sha256(tmp);
            if (!sha.equals(got)) {
                tmp.delete();
                Log.w(TAG, "SHA-256 ei täsmää: " + got);
                setStatus(c, "tiiviste ei täsmää");
                return true;
            }
            if (!tmp.renameTo(apk)) throw new java.io.IOException("rename");
            p.edit().putString("sha256", sha).putString("versionName", remoteName).putLong("versionCode", remote).apply();
            setStatus(c, "päivitys ladattu " + remoteName);
            tryInstall(c);
            return true;
        } catch (Exception e) {
            Log.w(TAG, "tarkistus epäonnistui", e);
            setStatus(c, "tarkistus epäonnistui");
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
        if (still == null) return;
        prefs(c).edit().putBoolean("still", still).apply();
        if (still) tryInstall(c);
    }

    /**
     * Asentaa ladatun ja tarkistetun APK:n, jos viimeisin liikkumisen tila on STILL ja näyttö on sammuksissa
     * (PowerManager.isInteractive false). Muuten APK odottaa seuraavaa ACTION_SCREEN_OFFia tai STILL-vaihdosta.
     */
    static void tryInstall(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        Context c = context.getApplicationContext();
        SharedPreferences p = prefs(c);
        File apk = new File(c.getFilesDir(), APK_FILE);
        if (!apk.exists() || installing) return;
        if (p.getLong("versionCode", 0) <= installedVersionCode(c)) { apk.delete(); return; }
        boolean still = p.getBoolean("still", false);
        boolean interactive = c.getSystemService(PowerManager.class).isInteractive();
        if (!still || interactive) {
            Log.i(TAG, "asennus odottaa: still=" + still + " näyttö päällä=" + interactive);
            return;
        }
        installing = true;
        new Thread(() -> install(c, apk), "paivitys-asennus").start();
    }

    private static void install(Context c, File apk) {
        try {
            String sha = prefs(c).getString("sha256", "");
            if (!sha.equals(sha256(apk))) { apk.delete(); setStatus(c, "tiiviste ei täsmää"); return; }
            PackageInstaller pi = c.getPackageManager().getPackageInstaller();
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
                setStatus(c, "asennetaan " + prefs(c).getString("versionName", ""));
                s.commit(pending.getIntentSender());
            }
        } catch (Exception e) {
            Log.w(TAG, "asennus epäonnistui", e);
            setStatus(c, "asennus epäonnistui");
            installing = false;
        }
    }

    /** PaivitysAsennusReceiver kutsuu istunnon tuloksella. */
    static void onInstallResult(Context c, Intent intent) {
        int st = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        Log.i(TAG, "asennuksen tila " + st + " " + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        if (st == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null) {
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                PendingIntent pi = PendingIntent.getActivity(c, 1, confirm, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
                notify(c, NOTIF_CONFIRM, "Sujuvuusvilkun päivitys valmis", "Napauta asentaaksesi päivityksen", pi);
            }
            setStatus(c, "odottaa vahvistusta");
        } else if (st != PackageInstaller.STATUS_SUCCESS) {
            setStatus(c, "asennus epäonnistui");
        }
        // Onnistuessa prosessi päättyy ja PaivitettyReceiver hoitaa loput.
        installing = false;
    }

    static void createChannel(Context c) {
        NotificationChannel ch = new NotificationChannel(CHANNEL, "Päivitykset", NotificationManager.IMPORTANCE_HIGH);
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
