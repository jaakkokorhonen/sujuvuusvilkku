package fi.sujuvuusvilkku.app;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothManager;
import android.bluetooth.le.BluetoothLeScanner;
import android.bluetooth.le.ScanCallback;
import android.bluetooth.le.ScanRecord;
import android.bluetooth.le.ScanResult;
import android.bluetooth.le.ScanSettings;
import android.content.BroadcastReceiver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.location.GnssAutomaticGainControl;
import android.location.GnssClock;
import android.location.GnssMeasurement;
import android.location.GnssMeasurementsEvent;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.ParcelUuid;
import android.os.PowerManager;
import android.util.Log;
import android.util.SparseArray;
import com.google.android.gms.location.ActivityRecognition;
import com.google.android.gms.location.ActivityRecognitionClient;
import com.google.android.gms.location.ActivityRecognitionResult;
import com.google.android.gms.location.ActivityTransition;
import com.google.android.gms.location.ActivityTransitionEvent;
import com.google.android.gms.location.ActivityTransitionRequest;
import com.google.android.gms.location.ActivityTransitionResult;
import com.google.android.gms.location.DetectedActivity;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentLinkedQueue;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Raakadatan keruu sovelluksen prosessissa, kun tallennus on päällä. Issue 13 vaiheet 5–7, päätös B:
 * taustasijaintiliitännäisen etualapalvelu pitää prosessin elossa. Jokainen lähde kirjoittaa vain, jos sen
 * suodatinavain on päällä SharedPreferencesissä (CapacitorStorage). Sarakkeet ovat tietomallin taulukosta.
 * Rivit kerätään jonoon ja kirjoitetaan omassa HandlerThreadissa yhdessä transaktiossa, jotta käyttöliittymän
 * säie ei esty nopeiden anturien takia.
 */
class RaakadataCollector {

    /**
     * Kirjoitus- ja tapahtumaväli 100 ms. AVOIN: lähde puuttuu. Perustelu: lokinäkymä näyttää vain näytölle mahtuvat
     * rivit, ja ihmissilmä ei erota yli kymmentä päivitystä sekunnissa luettavana tekstinä, joten JS:lle lähetetään
     * enintään uusin rivi jokaisesta lähteestä 100 ms välein. Taulut saavat silti kaikki rivit.
     */
    static final long FLUSH_MS = 100;

    /** Activity Recognition -arvioiden väli. 0 = nopein, "raakadatana aluksi kaikki mitä sieltä tulee sellaisenaan". */
    static final long ACTIVITY_INTERVAL_MS = 0;

    static final String ACTION_TRANSITION = "fi.sujuvuusvilkku.app.ACTIVITY_TRANSITION";
    static final String ACTION_RECOGNITION = "fi.sujuvuusvilkku.app.ACTIVITY_RECOGNITION";

    /** Activity Recognition -vaihdokset tietomallin mukaan: IN_VEHICLE, ON_BICYCLE, STILL, WALKING ja RUNNING, ENTER ja EXIT. */
    static final int[] TRANSITION_ACTIVITIES = {
        DetectedActivity.IN_VEHICLE, DetectedActivity.ON_BICYCLE, DetectedActivity.STILL, DetectedActivity.WALKING, DetectedActivity.RUNNING,
    };

    static final class Row {
        final String table;
        final String sourceKey;
        final ContentValues values;
        Row(String table, String sourceKey, ContentValues values) {
            this.table = table;
            this.sourceKey = sourceKey;
            this.values = values;
        }
    }

    /** Nykyinen liitännäinen tapahtumia varten, null kun aktiviteettia ei ole. */
    private volatile RaakadataPlugin plugin;
    private final Context context;
    private final ConcurrentLinkedQueue<Row> queue = new ConcurrentLinkedQueue<>();
    private HandlerThread thread;
    private volatile Handler handler;
    private volatile boolean running;
    /** Issue 27: paikallaan GPS-pisteitä ei kirjoiteta tauluun location. */
    volatile boolean paikalla;
    /** Lähteet, joiden käynnistys epäonnistui, tilarivin tekstiä varten. */
    /**
     * Tilarivin ongelma. Lähde on keräyslähde, tila "ei" kun lähde ei kerää, "rajoitettu" kun järjestelmä
     * rajoittaa keruuta ja "tiedote" kaatumistiedolle. Syy on tekninen tunniste, ja JS kääntää tekstin.
     * Toiminto nimeää asetuksen, jonka tilarivin painike avaa, tai on null. Suunnitelma tilarivi-ongelmat-suunnitelma.md.
     */
    static final class Ongelma {
        final String lahde, tila, syy, toiminto;
        Ongelma(String lahde, String tila, String syy, String toiminto) {
            this.lahde = lahde; this.tila = tila; this.syy = syy; this.toiminto = toiminto;
        }
    }

    /** Avain on lähde ja syy, joten sama ongelma ei toistu ja se voidaan poistaa, kun syy poistuu. */
    final java.util.Map<String, Ongelma> ongelmat = java.util.Collections.synchronizedMap(new java.util.LinkedHashMap<>());

    void ongelma(String lahde, String tila, String syy, String toiminto) {
        ongelmat.put(lahde + "/" + syy, new Ongelma(lahde, tila, syy, toiminto));
        emitProblems();
    }

    void poista(String lahde, String syy) {
        if (ongelmat.remove(lahde + "/" + syy) != null) emitProblems();
    }

    void poistaLahde(String lahde) {
        boolean muuttui;
        synchronized (ongelmat) { muuttui = ongelmat.keySet().removeIf(k -> k.startsWith(lahde + "/")); }
        if (muuttui) emitProblems();
    }

    /** Lista tilariville, kopiona, jotta lähetys ei pidä lukkoa. */
    List<Ongelma> ongelmaLista() {
        synchronized (ongelmat) { return new ArrayList<>(ongelmat.values()); }
    }
    /** Virransäästö sammuttaa GPS:n näytön ollessa pimeänä; tilarivi näyttää asetuspainikkeen. */

    private final List<LocationListener> locationListeners = new ArrayList<>();
    private GnssMeasurementsEvent.Callback gnssCallback;
    private final List<SensorEventListener> sensorListeners = new ArrayList<>();
    private ScanCallback scanCallback;
    private PendingIntent transitionIntent;
    private PendingIntent recognitionIntent;
    private boolean bleStarted;
    /** Viimeksi tallennetun askelmittari- ja vaihdostapahtuman oma aika, toistojen ohittamiseen. */
    private Long lastStepTime;
    private Long lastTransitionTime;
    /** Edellisen osamatkan loppu, jotta päällekkäinen aika kuuluu vain ensimmäiseen osamatkaan (issue 20). */
    private Long lastLegEnd;
    private Long lastLegTime;

    /** Osamatka 10 minuuttia ennen ja 60 minuuttia jälkeen. Päätös 5.12.2026, tietomalli.md, osio Osamatkat ja kulkutavan vaihdot. */
    static final long LEG_BEFORE_MS = 10 * 60 * 1000L;
    static final long LEG_AFTER_MS = 60 * 60 * 1000L;

    /**
     * Osamatka ENTER-vaihdoksesta, issue 20. Päällekkäinen aika kuuluu vain ensimmäiseen osamatkaan.
     * Päätös 5.12.2026, tietomalli.md, osio Osamatkat ja kulkutavan vaihdot.
     */
    private void leg(ContentValues transition) {
        if (!enabled("leg")) return;
        // Toistettu vaihdos tunnistetaan taulun leg viimeisimmästä rivistä, joten tunnistus ei riipu suodattimesta
        // (tietomalli.md "Katselmoinnin korjaukset 5.12.2026").
        // Vertailu seinäkellon time-sarakkeella, koska elapsedRealtime nollautuu laitteen uudelleenkäynnistyksessä.
        long time = transition.getAsLong("time");
        if (lastLegTime == null) lastLegTime = RaakadataPlugin.lastValue("leg", "time");
        if (lastLegTime != null && time <= lastLegTime) return;
        lastLegTime = time;
        if (lastLegEnd == null) lastLegEnd = RaakadataPlugin.lastValue("leg", "end_timestamp");
        long start = time - LEG_BEFORE_MS;
        long end = time + LEG_AFTER_MS;
        if (lastLegEnd != null && start < lastLegEnd) start = Math.min(lastLegEnd, end);
        ContentValues v = new ContentValues();
        v.put("time", time);
        v.put("elapsedRealTimeNanos", transition.getAsLong("elapsedRealTimeNanos"));
        v.put("activityType", transition.getAsInteger("activityType"));
        v.put("start_timestamp", start);
        v.put("end_timestamp", end);
        lastLegEnd = end;
        enqueue("leg", "leg", v);
    }

    private final SharedPreferences prefs;
    /** Suodattimen muutos käynnistää lähteet uudelleen. Vahva viite, koska SharedPreferences pitää kuuntelijan heikkona. */
    private final SharedPreferences.OnSharedPreferenceChangeListener prefsListener = (p, key) -> {
        // Vain suodattimen avaimet käynnistävät lähteet uudelleen. Muut asetukset, kuten säilytysaika ja näkymä, eivät
        // saa katkaista keruuta (tietomalli.md Raakadata: asetusten avaimet ovat taulujen nimet ja anturiruuduissa
        // taulun nimi ja anturityyppi).
        Handler h = handler;
        if (isSourceKey(key) && h != null) h.post(this::restartSources);
    };

    private static boolean isSourceKey(String key) {
        if (key == null) return false;
        if (key.startsWith("sensor_event ")) return true;
        for (String[] t : RaakadataPlugin.TABLES) if (t[0].equals(key) && !key.equals("sensor_event")) return true;
        return false;
    }

    /**
     * Äänitiedostojen poisto kerran tunnissa (issue 19: "mekanismi poistaa vanhin") ja raakadatan säilytyspoisto kerran
     * vuorokaudessa keruun säikeessä, joten ne jatkuvat aktiviteetin tuhouduttua (tietomalli.md "Katselmoinnin
     * korjaukset 5.12.2026").
     */
    private final Runnable hourly = new Runnable() {
        @Override
        public void run() {
            RaakadataPlugin.deleteExpiredAudio(context);
            Kojelautakamera.deleteExpired(context);
            Handler h = handler;
            if (h != null) h.postDelayed(this, RaakadataPlugin.HOUR_MS);
        }
    };
    private final Runnable daily = new Runnable() {
        @Override
        public void run() {
            RaakadataPlugin.deleteExpired(context);
            Handler h = handler;
            if (h != null) h.postDelayed(this, RaakadataPlugin.DAY_MS);
        }
    };

    /** Mikrofonin lupa annettiin. Mikrofonipalvelu käynnistyy heti, jos äänen ruutu on päällä. */
    void audioPermissionGranted() {
        Handler h = handler;
        if (h != null) h.post(() -> {
            if (running && (enabled(MicrophoneService.CLASSIFIER_TABLE) || enabled(MicrophoneService.RECORD_TABLE))) startAudio();
        });
    }

    private final Runnable flusher = new Runnable() {
        @Override
        public void run() {
            flush();
            viimeisinKirjoitus = System.currentTimeMillis();
            Handler h = handler;
            if (h != null) h.postDelayed(this, FLUSH_MS);
        }
    };

    RaakadataCollector(RaakadataPlugin plugin, Context context) {
        this.plugin = plugin;
        this.context = context.getApplicationContext();
        this.prefs = this.context.getSharedPreferences(RaakadataPlugin.PREFS_GROUP, Context.MODE_PRIVATE);
        reportPermissions();
        reportSavedStack();
        reportLastCrash();
        reportLastStop();
        installCrashHandler();
    }

    /**
     * Koko keruun pysäytyksen syy talteen. Todennettu 8.12.2026: 7.12. klo 22.14 kaikki lähteet pysähtyivät samalla
     * sekunnilla elävässä prosessissa, eikä logcat ulottunut sinne. Syy säilyy SharedPreferencesissä logcatin
     * kiertämisen yli ja näkyy tiedotteena seuraavassa käynnistyksessä.
     */
    private static final String PYSAYTYS = "keruun_pysaytys";
    private static final String JUMI = "keruun_jumi";
    /** Keruusäie on jumissa, jos kirjoitusta ei ole ollut tämän ajan. FLUSH_MS on paljon lyhyempi. */
    private static final long JUMI_MS = 60_000;
    private volatile long viimeisinKirjoitus;
    private boolean jumiKirjattu;
    private final Handler vahti = new Handler(android.os.Looper.getMainLooper());
    private final Runnable vahtiAjo = new Runnable() {
        @Override
        public void run() {
            if (!running) return;
            long ika = System.currentTimeMillis() - viimeisinKirjoitus;
            if (ika > JUMI_MS && !jumiKirjattu) {
                jumiKirjattu = true;
                HandlerThread t = thread;
                StringBuilder sb = new StringBuilder("keruusäie jumissa " + ika / 1000 + " s");
                if (t != null) for (StackTraceElement el : t.getStackTrace()) sb.append("\n  at ").append(el);
                Log.w("Raakadata", sb.toString());
                prefs.edit().putString(JUMI, new java.util.Date() + ": " + sb).commit();
            } else if (ika <= JUMI_MS && jumiKirjattu) {
                jumiKirjattu = false;
                Log.i("Raakadata", "keruusäie jatkoi");
            }
            vahti.postDelayed(this, JUMI_MS / 2);
        }
    };

    private void reportLastStop() {
        String pysaytys = prefs.getString(PYSAYTYS, null);
        String jumi = prefs.getString(JUMI, null);
        if (pysaytys != null) ongelma("pysaytys", "tiedote", pysaytys, null);
        if (jumi != null) ongelma("jumi", "tiedote", jumi, null);
        prefs.edit().remove(PYSAYTYS).remove(JUMI).apply();
    }

    /** Puuttuvat luvat näkyvät ongelmana, koska etualapalvelu kaatuu ilman niitä. */
    private void reportPermissions() {
        java.util.List<String> missing = missingPermissions();
        lastMissing = missing;
        if (!missing.isEmpty()) ongelma("luvat", "ei", String.join(", ", missing), "luvat");
    }

    private volatile java.util.List<String> lastMissing = new java.util.ArrayList<>();

    /**
     * Lähteet käynnistetään uudelleen, kun luvat muuttuvat keruun aikana. Ilman tätä asetuksista keruun jo
     * käydessä myönnetty lupa ei käynnistä sijaintia, koska requestLocationUpdates kaatui aiemmin
     * SecurityExceptioniin eikä yritystä uusittu. Todennettu 8.12.2026: lupa myönnettiin klo 3.42.01, mutta
     * keruu alkoi vasta sovelluksen uudelleenkäynnistyksen jälkeen. startSources tarkistaa luvat uudelleen.
     */
    synchronized void recheckPermissions() {
        if (missingPermissions().equals(lastMissing)) return;
        if (!running || handler == null) return;
        handler.post(this::restartSources);
    }

    private java.util.List<String> missingPermissions() {
        java.util.List<String> missing = new java.util.ArrayList<>();
        String[] perms = Build.VERSION.SDK_INT >= 33
                ? new String[]{android.Manifest.permission.RECORD_AUDIO, android.Manifest.permission.CAMERA,
                        android.Manifest.permission.POST_NOTIFICATIONS, android.Manifest.permission.ACCESS_FINE_LOCATION}
                : new String[]{android.Manifest.permission.RECORD_AUDIO, android.Manifest.permission.CAMERA,
                        android.Manifest.permission.ACCESS_FINE_LOCATION};
        for (String perm : perms) {
            if (context.checkSelfPermission(perm) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                missing.add(perm.substring(perm.lastIndexOf('.') + 1));
            }
        }
        return missing;
    }

    private static final String CRASH_STACK = "kaatumisen_pino";

    /** Kaatumisen koko pino talteen seuraavaa käynnistystä varten; R8-pinon purku julkaisun mapping-tiedostolla. */
    private void installCrashHandler() {
        Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        if (previous instanceof CrashSaver) return;
        Thread.setDefaultUncaughtExceptionHandler(new CrashSaver(prefs, previous));
    }

    private static final class CrashSaver implements Thread.UncaughtExceptionHandler {
        private final SharedPreferences prefs;
        private final Thread.UncaughtExceptionHandler previous;

        CrashSaver(SharedPreferences prefs, Thread.UncaughtExceptionHandler previous) {
            this.prefs = prefs;
            this.previous = previous;
        }

        @Override
        public void uncaughtException(Thread t, Throwable e) {
            java.io.StringWriter w = new java.io.StringWriter();
            e.printStackTrace(new java.io.PrintWriter(w));
            prefs.edit().putString(CRASH_STACK, w.toString()).commit();
            if (previous != null) previous.uncaughtException(t, e);
        }
    }

    private void reportSavedStack() {
        String stack = prefs.getString(CRASH_STACK, null);
        if (stack == null) return;
        prefs.edit().remove(CRASH_STACK).apply();
        ongelma("kaatuminen", "tiedote", stack, null);
    }

    /**
     * Edellisen kaatumisen syy näkyy ongelmana, jotta kaatuvasta puhelimesta saa syyn ilman kaapelia.
     * Rivillä ovat versio, Android ja malli, jolloin vanha versio erottuu heti.
     */
    private void reportLastCrash() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return;
        try {
            android.app.ActivityManager am = context.getSystemService(android.app.ActivityManager.class);
            java.util.List<android.app.ApplicationExitInfo> exits =
                    am.getHistoricalProcessExitReasons(context.getPackageName(), 0, 1);
            if (exits.isEmpty()) return;
            android.app.ApplicationExitInfo e = exits.get(0);
            int r = e.getReason();
            if (r != android.app.ApplicationExitInfo.REASON_CRASH
                    && r != android.app.ApplicationExitInfo.REASON_CRASH_NATIVE
                    && r != android.app.ApplicationExitInfo.REASON_ANR) return;
            long version = context.getPackageManager().getPackageInfo(context.getPackageName(), 0).getLongVersionCode();
            ongelma("kaatuminen", "tiedote", new java.util.Date(e.getTimestamp()) + ": " + e.getDescription()
                    + " (versio " + version + ", Android " + Build.VERSION.RELEASE + ", " + Build.MODEL + ")", null);
        } catch (Exception ex) {
            android.util.Log.w("Raakadata", "exit reason", ex);
        }
    }

    void attach(RaakadataPlugin p) { plugin = p; }

    void detach(RaakadataPlugin p) { if (plugin == p) plugin = null; }

    private void emitProblems() {
        RaakadataPlugin p = plugin;
        if (p != null) p.emitProblems(ongelmaLista());
    }

    boolean enabled(String key) {
        // Tuotantoversio ei tallenna raakadataa, kayttotapaukset.md "Tuotantoversio". Activity Recognitionin
        // vaihdokset pyydetään silti, koska kulkutavan tunnistus käyttää niitä.
        if (!BuildConfig.TEST_BUILD) return false;
        // Oletuksena päällä, vain "false" kytkee pois (app/raakadata-asetukset.ts parseEnabled). Äänen luokittelu on
        // oletuksena pois, vain "true" kytkee päälle (issue 18).
        String value = prefs.getString(key, null);
        if (MicrophoneService.CLASSIFIER_TABLE.equals(key) || MicrophoneService.RECORD_TABLE.equals(key)) return "true".equals(value);
        return !"false".equals(value);
    }


    synchronized void start() {
        if (running) return;
        running = true;
        Log.i("Raakadata", "keruu käynnistetty");
        viimeisinKirjoitus = System.currentTimeMillis();
        jumiKirjattu = false;
        vahti.postDelayed(vahtiAjo, JUMI_MS / 2);
        thread = new HandlerThread("raakadata");
        thread.start();
        handler = new Handler(thread.getLooper());
        prefs.registerOnSharedPreferenceChangeListener(prefsListener);
        handler.post(this::startSources);
        handler.postDelayed(flusher, FLUSH_MS);
        handler.postDelayed(hourly, RaakadataPlugin.HOUR_MS);
        handler.postDelayed(daily, RaakadataPlugin.DAY_MS);
        context.registerReceiver(btReceiver, new IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED), null, handler);
        context.registerReceiver(powerSaveReceiver, new IntentFilter(android.os.PowerManager.ACTION_POWER_SAVE_MODE_CHANGED), null, handler);
    }

    synchronized void stop(String syy) {
        if (!running) return;
        running = false;
        vahti.removeCallbacks(vahtiAjo);
        Log.i("Raakadata", "keruu pysäytetty: " + syy);
        prefs.edit().putString(PYSAYTYS, new java.util.Date() + ": " + syy).commit();
        prefs.unregisterOnSharedPreferenceChangeListener(prefsListener);
        try { context.unregisterReceiver(btReceiver); } catch (IllegalArgumentException ignored) { }
        try { context.unregisterReceiver(powerSaveReceiver); } catch (IllegalArgumentException ignored) { }
        Handler h = handler;
        HandlerThread t = thread;
        h.post(() -> {
            stopSources();
            bleStarted = false;
            flush();
            t.quitSafely();
        });
        h.removeCallbacks(flusher);
        h.removeCallbacks(hourly);
        h.removeCallbacks(daily);
        handler = null;
        thread = null;
    }

    void enqueue(String table, String sourceKey, ContentValues v) {
        queue.add(new Row(table, sourceKey, v));
    }

    /** Kirjoittaa jonon yhdessä transaktiossa ja lähettää uusimman rivin lähteittäin lokinäkymälle. */
    void flush() {
        if (queue.isEmpty()) return;
        Map<String, Row> latest = new LinkedHashMap<>();
        Map<String, Long> added = new LinkedHashMap<>();
        List<Row> batch = new ArrayList<>();
        Row r;
        while ((r = queue.poll()) != null) {
            batch.add(r);
            latest.put(r.sourceKey, r);
            Long n = added.get(r.sourceKey);
            added.put(r.sourceKey, n == null ? 1 : n + 1);
        }
        RaakadataPlugin.insertBatch(batch);
        // Rivilaskuri laskee kaikki lisätyt rivit lähteittäin, myös ne, joita ei lähetetä tapahtumana.
        RaakadataPlugin p = plugin;
        for (Row row : latest.values()) {
            long count = RaakadataPlugin.countRows(row.sourceKey, added.get(row.sourceKey));
            if (p != null) p.emitRow(row.table, row.values, count);
        }
    }

    private void restartSources() {
        stopSources();
        startSources();
    }

    private void startSources() {
        // Kaatumistiedote säilyy, muut ongelmat tarkistetaan uudelleen.
        synchronized (ongelmat) { ongelmat.values().removeIf(o -> !"tiedote".equals(o.tila)); }
        // Luvat tarkistetaan uudelleen, koska tyhjennys poisti konstruktorin lupailmoituksen.
        reportPermissions();
        if (enabled("location")) startLocation();
        if (enabled("gnss_clock") || enabled("gnss_measurement") || enabled("gnss_agc")) startGnss();
        startSensors();
        // Kulkutavan tunnistus tarvitsee vaihdokset suodattimesta riippumatta, joten startActivity pyytää ne aina.
        startActivity();
        if (enabled("ble_scan") || enabled("ble_record")) startBle();
        if (enabled(MicrophoneService.CLASSIFIER_TABLE) || enabled(MicrophoneService.RECORD_TABLE)) startAudio();
        startDevice();
        emitProblems();
    }

    private void stopSources() {
        LocationManager lm = context.getSystemService(LocationManager.class);
        for (LocationListener l : locationListeners) lm.removeUpdates(l);
        locationListeners.clear();
        if (gnssCallback != null) lm.unregisterGnssMeasurementsCallback(gnssCallback);
        gnssCallback = null;
        SensorManager sm = context.getSystemService(SensorManager.class);
        for (SensorEventListener l : sensorListeners) sm.unregisterListener(l);
        sensorListeners.clear();
        ActivityRecognitionClient ar = ActivityRecognition.getClient(context);
        try {
            if (transitionIntent != null) ar.removeActivityTransitionUpdates(transitionIntent);
            if (recognitionIntent != null) ar.removeActivityUpdates(recognitionIntent);
        } catch (SecurityException ignored) {
            // Lupa evätty, päivityksiä ei ollut.
        }
        transitionIntent = null;
        recognitionIntent = null;
        stopBle();
        MicrophoneService.stop(context);
        stopDevice();
    }

    // ---------------- laite: battery_changed, battery_property, thermal_status ----------------

    /**
     * Mittarien lukuväli. Oma ehdotus: Viimeisimmät päivittää kerran sekunnissa, ja getThermalHeadroom antaa NaN,
     * jos sitä kutsutaan tiheämmin kuin kerran sekunnissa (PowerManager-ohje).
     */
    static final long DEVICE_POLL_MS = 1000;
    private boolean batteryRegistered = false;
    private boolean batteryKeysLogged = false;
    private PowerManager.OnThermalStatusChangedListener thermalListener;

    private final BroadcastReceiver batteryReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            if (!running || !enabled("battery_changed")) return;
            Bundle b = i.getExtras();
            if (b != null && !batteryKeysLogged) {
                // Valmistajan lisäkentät selvitetään lokista ennen kuin niille tehdään sarakkeita.
                batteryKeysLogged = true;
                StringBuilder sb = new StringBuilder();
                for (String k : b.keySet()) sb.append(k).append('=').append(b.get(k)).append(' ');
                Log.i("Raakadata", "ACTION_BATTERY_CHANGED extras: " + sb);
            }
            ContentValues v = new ContentValues();
            v.put("time", System.currentTimeMillis());
            v.put("level", i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1));
            v.put("scale", i.getIntExtra(BatteryManager.EXTRA_SCALE, -1));
            v.put("status", i.getIntExtra(BatteryManager.EXTRA_STATUS, -1));
            v.put("health", i.getIntExtra(BatteryManager.EXTRA_HEALTH, -1));
            v.put("plugged", i.getIntExtra(BatteryManager.EXTRA_PLUGGED, -1));
            v.put("present", i.getBooleanExtra(BatteryManager.EXTRA_PRESENT, false));
            v.put("voltage", i.getIntExtra(BatteryManager.EXTRA_VOLTAGE, -1));
            v.put("temperature", i.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Integer.MIN_VALUE));
            v.put("technology", i.getStringExtra(BatteryManager.EXTRA_TECHNOLOGY));
            if (Build.VERSION.SDK_INT >= 34 && i.hasExtra(BatteryManager.EXTRA_CYCLE_COUNT))
                v.put("cycle_count", i.getIntExtra(BatteryManager.EXTRA_CYCLE_COUNT, -1));
            if (i.hasExtra("android.os.extra.CHARGING_STATUS"))
                v.put("charging_status", i.getIntExtra("android.os.extra.CHARGING_STATUS", -1));
            if (i.hasExtra("current_event")) v.put("current_event", i.getIntExtra("current_event", 0));
            if (i.hasExtra("hv_charger")) v.put("hv_charger", i.getBooleanExtra("hv_charger", false));
            enqueue("battery_changed", "battery_changed", v);
        }
    };

    private final Runnable devicePoll = new Runnable() {
        @Override
        public void run() {
            if (!running) return;
            long now = System.currentTimeMillis();
            if (enabled("battery_property")) {
                BatteryManager bm = context.getSystemService(BatteryManager.class);
                ContentValues v = new ContentValues();
                v.put("time", now);
                int currentNow = bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW);
                putProperty(v, "current_now", currentNow);
                putProperty(v, "current_average", bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_AVERAGE));
                putProperty(v, "charge_counter", bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CHARGE_COUNTER));
                long energy = bm.getLongProperty(BatteryManager.BATTERY_PROPERTY_ENERGY_COUNTER);
                if (energy != Long.MIN_VALUE) v.put("energy_counter", energy);
                putProperty(v, "capacity", bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY));
                // Sticky-ilmoitus palautuu ilman vastaanotinta, joten jännite luetaan samalla hetkellä kuin virta.
                Intent sticky = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
                int voltage = sticky == null ? -1 : sticky.getIntExtra(BatteryManager.EXTRA_VOLTAGE, -1);
                if (voltage > 0) {
                    v.put("voltage", voltage);
                    // µA × mV = nW, joten watteina jaetaan 10⁹:llä.
                    if (currentNow != Integer.MIN_VALUE) v.put("power", (double) currentNow * voltage / 1e9);
                }
                v.put("power_save_mode", context.getSystemService(PowerManager.class).isPowerSaveMode());
                enqueue("battery_property", "battery_property", v);
            }
            if (Build.VERSION.SDK_INT >= 29 && enabled("thermal_status")) enqueueThermal(context.getSystemService(PowerManager.class).getCurrentThermalStatus());
            Handler h = handler;
            if (h != null) h.postDelayed(this, DEVICE_POLL_MS);
        }
    };

    /** Integer.MIN_VALUE tarkoittaa, ettei laite tue ominaisuutta (BatteryManager-ohje), joten sarake jää tyhjäksi. */
    private static void putProperty(ContentValues v, String key, int value) {
        if (value != Integer.MIN_VALUE) v.put(key, value);
    }

    private void enqueueThermal(int status) {
        ContentValues v = new ContentValues();
        v.put("time", System.currentTimeMillis());
        v.put("status", status);
        if (Build.VERSION.SDK_INT >= 30) {
            float headroom = context.getSystemService(PowerManager.class).getThermalHeadroom(0);
            if (!Float.isNaN(headroom)) v.put("headroom", headroom);
        }
        enqueue("thermal_status", "thermal_status", v);
    }

    private void startDevice() {
        if (enabled("battery_changed") && !batteryRegistered) {
            context.registerReceiver(batteryReceiver, new IntentFilter(Intent.ACTION_BATTERY_CHANGED), null, handler);
            batteryRegistered = true;
        }
        if (Build.VERSION.SDK_INT >= 29 && enabled("thermal_status") && thermalListener == null) {
            thermalListener = status -> {
                Handler h = handler;
                if (running && h != null && enabled("thermal_status")) h.post(() -> enqueueThermal(status));
            };
            context.getSystemService(PowerManager.class).addThermalStatusListener(context.getMainExecutor(), thermalListener);
        }
        if (enabled("battery_property") || enabled("thermal_status")) handler.postDelayed(devicePoll, DEVICE_POLL_MS);
    }

    private void stopDevice() {
        if (batteryRegistered) {
            try { context.unregisterReceiver(batteryReceiver); } catch (IllegalArgumentException ignored) { }
            batteryRegistered = false;
        }
        if (Build.VERSION.SDK_INT >= 29 && thermalListener != null) context.getSystemService(PowerManager.class).removeThermalStatusListener(thermalListener);
        thermalListener = null;
        Handler h = handler;
        if (h != null) h.removeCallbacks(devicePoll);
    }

    // ---------------- mikrofoni: audio_classifier ja audio_record ----------------

    /** Issues 18 ja 19. Mikrofonipalvelua ei voi luoda taustalla, joten epäonnistuminen näkyy tilarivillä. */
    private void startAudio() {
        try {
            MicrophoneService.start(context);
        } catch (RuntimeException e) {
            ongelma("mikrofoni", "rajoitettu", "nakyvyys", "luvat");
        }
    }

    // ---------------- location ----------------

    @SuppressLint("MissingPermission")
    private void startLocation() {
        LocationManager lm = context.getSystemService(LocationManager.class);
        // Virransäästön sijaintitila voi sammuttaa GPS:n näytön ollessa pimeänä. Todennettu 6.12.2026:
        // virransäästön location_mode=1, ja kävelyn GPS-aukot osuivat kohtiin, joissa puhelin oli
        // taskussa, vaikka satelliittimittauksia tallentui. Sovellus ei voi ohittaa tilaa, joten se
        // näkyy tilarivillä kuten mikrofonin estyminen.
        tarkistaVirransaasto();
        for (String provider : lm.getAllProviders()) {
            // passive välittää muiden lähteiden pisteet, joita kuunnellaan jo suoraan, ja jokainen
            // piste tallentui kahdesti. Todennettu 6.12.2026: 5.12. location-taulun jokainen rivi
            // oli kahteen kertaan, ja dumpsys location näytti sovelluksella pyynnön Request[PASSIVE].
            if (LocationManager.PASSIVE_PROVIDER.equals(provider)) continue;
            LocationListener l = new LocationListener() {
                @Override public void onLocationChanged(Location loc) { enqueueLocation(loc); }
                @Override public void onStatusChanged(String p, int s, Bundle b) {}
                @Override public void onProviderEnabled(String p) {}
                @Override public void onProviderDisabled(String p) {}
            };
            try {
                // minTime 0 ja minDistance 0: kaikki mitä lähde antaa.
                lm.requestLocationUpdates(provider, 0L, 0f, l, handler.getLooper());
                locationListeners.add(l);
            } catch (SecurityException | IllegalArgumentException e) {
                ongelma("sijainti", "ei", provider, e instanceof SecurityException ? "luvat" : "sijainti");
            }
        }
    }

    /** Kutsutaan sijainnin käynnistyessä ja virransäästön tilan vaihtuessa, jolloin ongelma poistuu syyn poistuessa. */
    void tarkistaVirransaasto() {
        android.os.PowerManager pm = context.getSystemService(android.os.PowerManager.class);
        if (enabled("location") && pm != null && pm.isPowerSaveMode()
                && pm.getLocationPowerSaveMode() != android.os.PowerManager.LOCATION_MODE_NO_CHANGE) {
            ongelma("sijainti", "rajoitettu", "virransaasto", "virransaasto");
        } else {
            poista("sijainti", "virransaasto");
        }
    }

    private final BroadcastReceiver powerSaveReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent intent) {
            if (running) tarkistaVirransaasto();
        }
    };

    void enqueueLocation(Location l) {
        if (paikalla) return;
        ContentValues v = new ContentValues();
        v.put("provider", l.getProvider());
        v.put("time", l.getTime());
        v.put("elapsedRealtimeNanos", l.getElapsedRealtimeNanos());
        if (Build.VERSION.SDK_INT >= 29 && l.hasElapsedRealtimeUncertaintyNanos()) v.put("elapsedRealtimeUncertaintyNanos", l.getElapsedRealtimeUncertaintyNanos());
        v.put("latitude", l.getLatitude());
        v.put("longitude", l.getLongitude());
        if (l.hasAccuracy()) v.put("accuracy", l.getAccuracy());
        if (l.hasAltitude()) v.put("altitude", l.getAltitude());
        if (l.hasVerticalAccuracy()) v.put("verticalAccuracyMeters", l.getVerticalAccuracyMeters());
        if (Build.VERSION.SDK_INT >= 34 && l.hasMslAltitude()) v.put("mslAltitudeMeters", l.getMslAltitudeMeters());
        if (Build.VERSION.SDK_INT >= 34 && l.hasMslAltitudeAccuracy()) v.put("mslAltitudeAccuracyMeters", l.getMslAltitudeAccuracyMeters());
        if (l.hasSpeed()) v.put("speed", l.getSpeed());
        if (l.hasSpeedAccuracy()) v.put("speedAccuracyMetersPerSecond", l.getSpeedAccuracyMetersPerSecond());
        if (l.hasBearing()) v.put("bearing", l.getBearing());
        if (l.hasBearingAccuracy()) v.put("bearingAccuracyDegrees", l.getBearingAccuracyDegrees());
        v.put("isMock", (Build.VERSION.SDK_INT >= 31 ? l.isMock() : l.isFromMockProvider()) ? 1 : 0);
        enqueue("location", "location", v);
    }

    // ---------------- GNSS ----------------

    @SuppressLint("MissingPermission")
    private void startGnss() {
        LocationManager lm = context.getSystemService(LocationManager.class);
        gnssCallback = new GnssMeasurementsEvent.Callback() {
            @Override
            public void onGnssMeasurementsReceived(GnssMeasurementsEvent event) {
                enqueueGnss(event);
            }
        };
        try {
            if (!lm.registerGnssMeasurementsCallback(gnssCallback, handler)) {
                gnssCallback = null;
                ongelma("gnss", "ei", "", null);
            }
        } catch (SecurityException e) {
            gnssCallback = null;
            ongelma("gnss", "ei", "", null);
        }
    }

    /**
     * SatellitePvt on järjestelmärajapintaa (@SystemApi), joten se luetaan reflektiolla. Sarakkeiden nimet ovat
     * getterien polut ilman get-etuliitettä. Puuttuva metodi tai arvo jättää sarakkeen tyhjäksi
     * (tietomalli.md, päätös 8.12.2026).
     */
    private static void putSatellitePvt(GnssMeasurement m, ContentValues v) {
        try {
            if (!(Boolean) call(m, "hasSatellitePvt")) return;
            Object pvt = call(m, "getSatellitePvt");
            if (pvt == null) return;
            boolean pvc = (Boolean) call(pvt, "hasPositionVelocityClockInfo");
            boolean iono = (Boolean) call(pvt, "hasIono");
            boolean tropo = (Boolean) call(pvt, "hasTropo");
            v.put("hasPositionVelocityClockInfo", pvc);
            v.put("hasIono", iono);
            v.put("hasTropo", tropo);
            if (pvc) {
                Object pos = call(pvt, "getPositionEcef");
                v.put("positionEcefXMeters", (Double) call(pos, "getXMeters"));
                v.put("positionEcefYMeters", (Double) call(pos, "getYMeters"));
                v.put("positionEcefZMeters", (Double) call(pos, "getZMeters"));
                v.put("positionEcefUreMeters", (Double) call(pos, "getUreMeters"));
                Object vel = call(pvt, "getVelocityEcef");
                v.put("velocityEcefXMetersPerSecond", (Double) call(vel, "getXMetersPerSecond"));
                v.put("velocityEcefYMetersPerSecond", (Double) call(vel, "getYMetersPerSecond"));
                v.put("velocityEcefZMetersPerSecond", (Double) call(vel, "getZMetersPerSecond"));
                v.put("velocityEcefUreRateMetersPerSecond", (Double) call(vel, "getUreRateMetersPerSecond"));
                Object clock = call(pvt, "getClockInfo");
                v.put("hardwareCodeBiasMeters", (Double) call(clock, "getHardwareCodeBiasMeters"));
                v.put("timeCorrectionMeters", (Double) call(clock, "getTimeCorrectionMeters"));
                v.put("clockDriftMetersPerSecond", (Double) call(clock, "getClockDriftMetersPerSecond"));
            }
            if (iono) v.put("ionoDelayMeters", (Double) call(pvt, "getIonoDelayMeters"));
            if (tropo) v.put("tropoDelayMeters", (Double) call(pvt, "getTropoDelayMeters"));
            // Androidin 14 kentät. Vanhemmassa järjestelmässä metodia ei ole, ja aiemmin luetut sarakkeet säilyvät.
            if ((Boolean) call(pvt, "hasTimeOfClockSeconds")) v.put("timeOfClockSeconds", (Long) call(pvt, "getTimeOfClockSeconds"));
            if ((Boolean) call(pvt, "hasTimeOfEphemerisSeconds")) v.put("timeOfEphemerisSeconds", (Long) call(pvt, "getTimeOfEphemerisSeconds"));
            if ((Boolean) call(pvt, "hasIssueOfDataClock")) v.put("issueOfDataClock", (Integer) call(pvt, "getIssueOfDataClock"));
            if ((Boolean) call(pvt, "hasIssueOfDataEphemeris")) v.put("issueOfDataEphemeris", (Integer) call(pvt, "getIssueOfDataEphemeris"));
            v.put("ephemerisSource", (Integer) call(pvt, "getEphemerisSource"));
        } catch (ReflectiveOperationException | RuntimeException e) {
            reportSatellitePvtFailure(e);
        }
    }

    private static Object call(Object o, String method) throws ReflectiveOperationException {
        return o.getClass().getMethod(method).invoke(o);
    }

    private static volatile boolean satellitePvtFailureLogged;

    private static void reportSatellitePvtFailure(Exception e) {
        if (satellitePvtFailureLogged) return;
        satellitePvtFailureLogged = true;
        android.util.Log.w("RaakadataCollector", "SatellitePvt ei luettavissa", e);
    }

    void enqueueGnss(GnssMeasurementsEvent event) {
        GnssClock c = event.getClock();
        // time: saman mittauskerran GnssClock.getElapsedRealtimeNanos, jos se puuttuu, vastaanottohetki.
        long time = Build.VERSION.SDK_INT >= 29 && c.hasElapsedRealtimeNanos()
            ? RaakadataPlugin.timeFromElapsedNanos(c.getElapsedRealtimeNanos())
            : System.currentTimeMillis();
        long timeNanos = c.getTimeNanos();
        if (enabled("gnss_clock")) {
            ContentValues v = new ContentValues();
            v.put("time", time);
            v.put("timeNanos", timeNanos);
            v.put("hardwareClockDiscontinuityCount", c.getHardwareClockDiscontinuityCount());
            if (Build.VERSION.SDK_INT >= 29 && c.hasElapsedRealtimeNanos()) v.put("elapsedRealtimeNanos", c.getElapsedRealtimeNanos());
            if (Build.VERSION.SDK_INT >= 29 && c.hasElapsedRealtimeUncertaintyNanos()) v.put("elapsedRealtimeUncertaintyNanos", c.getElapsedRealtimeUncertaintyNanos());
            if (c.hasTimeUncertaintyNanos()) v.put("timeUncertaintyNanos", c.getTimeUncertaintyNanos());
            if (c.hasLeapSecond()) v.put("leapSecond", c.getLeapSecond());
            if (c.hasFullBiasNanos()) v.put("fullBiasNanos", c.getFullBiasNanos());
            if (c.hasBiasNanos()) v.put("biasNanos", c.getBiasNanos());
            if (c.hasBiasUncertaintyNanos()) v.put("biasUncertaintyNanos", c.getBiasUncertaintyNanos());
            if (c.hasDriftNanosPerSecond()) v.put("driftNanosPerSecond", c.getDriftNanosPerSecond());
            if (c.hasDriftUncertaintyNanosPerSecond()) v.put("driftUncertaintyNanosPerSecond", c.getDriftUncertaintyNanosPerSecond());
            if (Build.VERSION.SDK_INT >= 30) {
                if (c.hasReferenceConstellationTypeForIsb()) v.put("referenceConstellationTypeForIsb", c.getReferenceConstellationTypeForIsb());
                if (c.hasReferenceCarrierFrequencyHzForIsb()) v.put("referenceCarrierFrequencyHzForIsb", c.getReferenceCarrierFrequencyHzForIsb());
                if (c.hasReferenceCodeTypeForIsb()) v.put("referenceCodeTypeForIsb", c.getReferenceCodeTypeForIsb());
            }
            enqueue("gnss_clock", "gnss_clock", v);
        }
        if (enabled("gnss_measurement")) {
            for (GnssMeasurement m : event.getMeasurements()) {
                ContentValues v = new ContentValues();
                v.put("time", time);
                v.put("timeNanos", timeNanos);
                v.put("svid", m.getSvid());
                v.put("constellationType", m.getConstellationType());
                v.put("state", m.getState());
                v.put("timeOffsetNanos", m.getTimeOffsetNanos());
                v.put("receivedSvTimeNanos", m.getReceivedSvTimeNanos());
                v.put("receivedSvTimeUncertaintyNanos", m.getReceivedSvTimeUncertaintyNanos());
                v.put("cn0DbHz", m.getCn0DbHz());
                if (Build.VERSION.SDK_INT >= 30 && m.hasBasebandCn0DbHz()) v.put("basebandCn0DbHz", m.getBasebandCn0DbHz());
                if (m.hasSnrInDb()) v.put("snrInDb", m.getSnrInDb());
                v.put("pseudorangeRateMetersPerSecond", m.getPseudorangeRateMetersPerSecond());
                v.put("pseudorangeRateUncertaintyMetersPerSecond", m.getPseudorangeRateUncertaintyMetersPerSecond());
                v.put("accumulatedDeltaRangeState", m.getAccumulatedDeltaRangeState());
                v.put("accumulatedDeltaRangeMeters", m.getAccumulatedDeltaRangeMeters());
                v.put("accumulatedDeltaRangeUncertaintyMeters", m.getAccumulatedDeltaRangeUncertaintyMeters());
                v.put("multipathIndicator", m.getMultipathIndicator());
                if (m.hasCarrierFrequencyHz()) v.put("carrierFrequencyHz", m.getCarrierFrequencyHz());
                if (Build.VERSION.SDK_INT >= 29 && m.hasCodeType()) v.put("codeType", m.getCodeType());
                if (Build.VERSION.SDK_INT >= 30) {
                    if (m.hasFullInterSignalBiasNanos()) v.put("fullInterSignalBiasNanos", m.getFullInterSignalBiasNanos());
                    if (m.hasFullInterSignalBiasUncertaintyNanos()) v.put("fullInterSignalBiasUncertaintyNanos", m.getFullInterSignalBiasUncertaintyNanos());
                    if (m.hasSatelliteInterSignalBiasNanos()) v.put("satelliteInterSignalBiasNanos", m.getSatelliteInterSignalBiasNanos());
                    if (m.hasSatelliteInterSignalBiasUncertaintyNanos()) v.put("satelliteInterSignalBiasUncertaintyNanos", m.getSatelliteInterSignalBiasUncertaintyNanos());
                }
                if (Build.VERSION.SDK_INT >= 33) putSatellitePvt(m, v);
                enqueue("gnss_measurement", "gnss_measurement", v);
            }
        }
        // GnssAutomaticGainControl on API-tasolta 33.
        if (Build.VERSION.SDK_INT >= 33 && enabled("gnss_agc")) {
            for (GnssAutomaticGainControl a : event.getGnssAutomaticGainControls()) {
                ContentValues v = new ContentValues();
                v.put("time", time);
                v.put("timeNanos", timeNanos);
                v.put("constellationType", a.getConstellationType());
                v.put("carrierFrequencyHz", a.getCarrierFrequencyHz());
                v.put("levelDb", a.getLevelDb());
                enqueue("gnss_agc", "gnss_agc", v);
            }
        }
    }

    // ---------------- anturit ----------------

    private void startSensors() {
        SensorManager sm = context.getSystemService(SensorManager.class);
        registerSensor(sm, Sensor.TYPE_ACCELEROMETER, "sensor_event TYPE_ACCELEROMETER");
        registerSensor(sm, Sensor.TYPE_GYROSCOPE, "sensor_event TYPE_GYROSCOPE");
        registerSensor(sm, Sensor.TYPE_STEP_DETECTOR, "step_detector");
        registerSensor(sm, Sensor.TYPE_STEP_COUNTER, "step_counter");
    }

    private void registerSensor(SensorManager sm, int type, String key) {
        if (!enabled(key)) return;
        Sensor s = sm.getDefaultSensor(type);
        if (s == null) {
            ongelma("anturit", "ei", key, null);
            return;
        }
        SensorEventListener l = new SensorEventListener() {
            @Override public void onSensorChanged(SensorEvent e) { enqueueSensor(e, key); }
            @Override public void onAccuracyChanged(Sensor sensor, int accuracy) {}
        };
        // SENSOR_DELAY_FASTEST: "raakadatana aluksi kaikki mitä sieltä tulee sellaisenaan". Yli 200 Hz vaatii HIGH_SAMPLING_RATE_SENSORS.
        if (sm.registerListener(l, s, SensorManager.SENSOR_DELAY_FASTEST, handler)) sensorListeners.add(l);
        else ongelma("anturit", "ei", key, null);
    }

    void enqueueSensor(SensorEvent e, String key) {
        ContentValues v = new ContentValues();
        v.put("time", RaakadataPlugin.timeFromElapsedNanos(e.timestamp));
        v.put("timestamp", e.timestamp);
        int type = e.sensor.getType();
        if (type == Sensor.TYPE_STEP_DETECTOR) {
            // Arvo on aina 1.0, joten sitä ei tallenneta.
            enqueue("step_detector", key, v);
        } else if (type == Sensor.TYPE_STEP_COUNTER) {
            // Rekisteröinti toistaa viimeisimmän tapahtuman, joten jokainen lähteiden uudelleenkäynnistys lisäisi
            // saman, tunteja vanhan rivin uudelleen. Sama timestamp on sama tapahtuma.
            // Vertailu seinäkellon time-sarakkeella, koska SensorEvent.timestamp nollautuu uudelleenkäynnistyksessä.
            long stepTime = v.getAsLong("time");
            if (lastStepTime == null) lastStepTime = RaakadataPlugin.lastValue("step_counter", "time");
            if (lastStepTime != null && stepTime <= lastStepTime) return;
            lastStepTime = stepTime;
            v.put("steps", e.values[0]);
            enqueue("step_counter", key, v);
        } else {
            v.put("sensorType", type);
            v.put("x", e.values[0]);
            v.put("y", e.values[1]);
            v.put("z", e.values[2]);
            v.put("accuracy", e.accuracy);
            if (Build.VERSION.SDK_INT >= 34) v.put("firstEventAfterDiscontinuity", e.firstEventAfterDiscontinuity ? 1 : 0);
            enqueue("sensor_event", key, v);
        }
    }

    // ---------------- Activity Recognition ----------------

    private PendingIntent activityIntent(String action, int requestCode) {
        Intent i = new Intent(context, ActivityReceiver.class).setAction(action);
        // FLAG_MUTABLE: Play-palvelut lisäävät tuloksen intentin extroihin.
        return PendingIntent.getBroadcast(context, requestCode, i, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
    }

    @SuppressLint("MissingPermission")
    private void startActivity() {
        ActivityRecognitionClient ar = ActivityRecognition.getClient(context);
        try {
            {
                List<ActivityTransition> list = new ArrayList<>();
                for (int a : TRANSITION_ACTIVITIES) {
                    list.add(new ActivityTransition.Builder().setActivityType(a).setActivityTransition(ActivityTransition.ACTIVITY_TRANSITION_ENTER).build());
                    list.add(new ActivityTransition.Builder().setActivityType(a).setActivityTransition(ActivityTransition.ACTIVITY_TRANSITION_EXIT).build());
                }
                transitionIntent = activityIntent(ACTION_TRANSITION, 1);
                ar.requestActivityTransitionUpdates(new ActivityTransitionRequest(list), transitionIntent)
                    .addOnFailureListener(e -> ongelma("liikkuminen", "ei", "activity_transition", "luvat"));
            }
            if (enabled("activity_recognition")) {
                recognitionIntent = activityIntent(ACTION_RECOGNITION, 2);
                ar.requestActivityUpdates(ACTIVITY_INTERVAL_MS, recognitionIntent)
                    .addOnFailureListener(e -> ongelma("liikkuminen", "ei", "activity_recognition", "luvat"));
            }
        } catch (SecurityException e) {
            ongelma("liikkuminen", "ei", "lupa", "luvat");
        }
    }

    /** ActivityReceiver kutsuu, kun Play-palvelut lähettävät tuloksen. */
    void onActivityIntent(Intent intent) {
        if (!running) return;
        if (ActivityTransitionResult.hasResult(intent)) {
            boolean write = enabled("activity_transition");
            ActivityTransitionResult result = ActivityTransitionResult.extractResult(intent);
            // Pyynnön uusiminen toistaa viimeisimmän vaihdoksen. Aiemmin tallennettua aikaa vanhempi tai yhtä vanha
            // vaihdos on toisto. Saman tuloksen vaihdoksilla voi olla sama aika, joten raja otetaan ennen silmukkaa.
            // Vertailu seinäkellon time-sarakkeella, koska elapsedRealtime nollautuu uudelleenkäynnistyksessä.
            if (lastTransitionTime == null) lastTransitionTime = RaakadataPlugin.lastValue("activity_transition", "time");
            Long seen = lastTransitionTime;
            if (result != null) for (ActivityTransitionEvent e : result.getTransitionEvents()) {
                long eventTime = RaakadataPlugin.timeFromElapsedNanos(e.getElapsedRealTimeNanos());
                if (seen != null && eventTime <= seen) continue;
                if (lastTransitionTime == null || eventTime > lastTransitionTime) lastTransitionTime = eventTime;
                ContentValues v = new ContentValues();
                v.put("time", eventTime);
                v.put("elapsedRealTimeNanos", e.getElapsedRealTimeNanos());
                v.put("activityType", e.getActivityType());
                v.put("transitionType", e.getTransitionType());
                // Rivi tauluun vain suodattimen mukaan, tapahtuma kulkutavan tunnistukselle aina.
                if (write) enqueue("activity_transition", "activity_transition", v);
                if (e.getTransitionType() == ActivityTransition.ACTIVITY_TRANSITION_ENTER) leg(v);
                // Vaiheen 9 kulkutavan vaihtoa varten jokainen vaihdos myös heti omana tapahtumanaan.
                RaakadataPlugin p = plugin;
                if (p != null) p.emitTransition(v);
            }
        }
        if (ActivityRecognitionResult.hasResult(intent) && enabled("activity_recognition")) {
            ActivityRecognitionResult result = ActivityRecognitionResult.extractResult(intent);
            if (result != null) for (DetectedActivity d : result.getProbableActivities()) {
                ContentValues v = new ContentValues();
                v.put("time", result.getTime());
                v.put("elapsedRealtimeMillis", result.getElapsedRealtimeMillis());
                v.put("type", d.getType());
                v.put("confidence", d.getConfidence());
                enqueue("activity_recognition", "activity_recognition", v);
            }
        }
    }

    // ---------------- Bluetooth LE ----------------

    /** Käynnistysten ajat Androidin rajaa varten: enintään viisi skannauksen käynnistystä 30 sekunnissa. */
    private final java.util.ArrayDeque<Long> bleStarts = new java.util.ArrayDeque<>();
    static final int BLE_START_LIMIT = 5;
    static final long BLE_WINDOW_MS = 30_000;

    /** Bluetoothin päälle kytkeytyminen kesken tallennuksen käynnistää skannauksen, pois kytkeytyminen merkitsee sen loppuneeksi. */
    private final BroadcastReceiver btReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent intent) {
            if (!running) return;
            int state = intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR);
            if (state == BluetoothAdapter.STATE_ON) {
                if (!(enabled("ble_scan") || enabled("ble_record"))) return;
                poistaLahde("bluetooth");
                long now = android.os.SystemClock.elapsedRealtime();
                while (!bleStarts.isEmpty() && now - bleStarts.peekFirst() >= BLE_WINDOW_MS) bleStarts.pollFirst();
                if (bleStarts.size() >= BLE_START_LIMIT) {
                    Handler h = handler;
                    if (h != null) h.postDelayed(() -> onReceive(c, intent), BLE_WINDOW_MS - (now - bleStarts.peekFirst()));
                    return;
                }
                startBle();
            } else if (state == BluetoothAdapter.STATE_OFF) {
                scanCallback = null;
                bleStarted = false;
                ongelma("bluetooth", "ei", "pois", "bluetooth");
            }
        }
    };

    @SuppressLint("MissingPermission")
    private void startBle() {
        // Yksi käynnistys tallennusta kohden: Android rajoittaa sovelluksen viiteen skannauksen käynnistykseen
        // 30 sekunnissa. Suodattimen muutos ei käynnistä skannausta uudelleen, vaan kuuntelija tarkistaa avaimet.
        if (bleStarted) return;
        BluetoothManager bm = context.getSystemService(BluetoothManager.class);
        BluetoothLeScanner scanner = bm == null || bm.getAdapter() == null ? null : bm.getAdapter().getBluetoothLeScanner();
        if (scanner == null) {
            ongelma("bluetooth", "ei", "pois", "bluetooth");
            return;
        }
        scanCallback = new ScanCallback() {
            @Override public void onScanResult(int callbackType, ScanResult result) { enqueueBle(result); }
            @Override public void onBatchScanResults(List<ScanResult> results) { for (ScanResult r : results) enqueueBle(r); }
            @Override public void onScanFailed(int errorCode) {
                ongelma("bluetooth", "ei", String.valueOf(errorCode), null);
            }
        };
        // setLegacy(false): myös laajennetut mainokset. AVOIN: skannaustila SCAN_MODE_LOW_LATENCY valittu, koska
        // "kaikki mitä sieltä tulee", lähdettä tai mitattua virrankulutusta ei ole.
        ScanSettings settings = new ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).setLegacy(false).build();
        try {
            scanner.startScan(null, settings, scanCallback);
            bleStarted = true;
            bleStarts.addLast(android.os.SystemClock.elapsedRealtime());
        } catch (SecurityException e) {
            scanCallback = null;
            ongelma("bluetooth", "ei", "lupa", "luvat");
        }
    }

    @SuppressLint("MissingPermission")
    private void stopBle() {
        // Pysäytetään vain, kun tallennus loppuu (bleStarted nollataan stopissa) tai molemmat ruudut ovat pois.
        if (scanCallback == null || (running && (enabled("ble_scan") || enabled("ble_record")))) return;
        BluetoothManager bm = context.getSystemService(BluetoothManager.class);
        try {
            BluetoothLeScanner scanner = bm.getAdapter().getBluetoothLeScanner();
            if (scanner != null) scanner.stopScan(scanCallback);
        } catch (SecurityException ignored) {
            // Lupa poistettu kesken.
        }
        scanCallback = null;
        bleStarted = false;
    }

    void enqueueBle(ScanResult r) {
        long time = RaakadataPlugin.timeFromElapsedNanos(r.getTimestampNanos());
        String address = r.getDevice().getAddress();
        if (enabled("ble_scan")) {
            ContentValues v = new ContentValues();
            v.put("time", time);
            v.put("timestampNanos", r.getTimestampNanos());
            v.put("address", address);
            v.put("rssi", r.getRssi());
            v.put("txPower", r.getTxPower());
            v.put("isLegacy", r.isLegacy() ? 1 : 0);
            v.put("isConnectable", r.isConnectable() ? 1 : 0);
            v.put("dataStatus", r.getDataStatus());
            v.put("primaryPhy", r.getPrimaryPhy());
            v.put("secondaryPhy", r.getSecondaryPhy());
            v.put("advertisingSid", r.getAdvertisingSid());
            v.put("periodicAdvertisingInterval", r.getPeriodicAdvertisingInterval());
            enqueue("ble_scan", "ble_scan", v);
        }
        ScanRecord rec = r.getScanRecord();
        if (rec != null && enabled("ble_record")) {
            ContentValues v = new ContentValues();
            v.put("time", time);
            v.put("timestampNanos", r.getTimestampNanos());
            v.put("address", address);
            v.put("advertiseFlags", rec.getAdvertiseFlags());
            v.put("deviceName", rec.getDeviceName());
            v.put("txPowerLevel", rec.getTxPowerLevel());
            // AVOIN: tietomalli ei määrää kokoelmien tallennusmuotoa. Ne tallennetaan JSON-tekstinä, UUIDt merkkijonoina
            // ja tavut base64-muodossa, samassa muodossa kuin BLOB siirtyy sillan yli.
            v.put("serviceUuids", uuids(rec.getServiceUuids()));
            if (Build.VERSION.SDK_INT >= 29) v.put("serviceSolicitationUuids", uuids(rec.getServiceSolicitationUuids()));
            v.put("manufacturerSpecificData", manufacturer(rec.getManufacturerSpecificData()));
            v.put("serviceData", serviceData(rec.getServiceData()));
            v.put("bytes", rec.getBytes());
            enqueue("ble_record", "ble_record", v);
        }
    }

    static String b64(byte[] b) {
        return b == null ? null : android.util.Base64.encodeToString(b, android.util.Base64.NO_WRAP);
    }

    static String uuids(List<ParcelUuid> list) {
        if (list == null) return null;
        JSONArray a = new JSONArray();
        for (ParcelUuid u : list) a.put(u.toString());
        return a.toString();
    }

    static String manufacturer(SparseArray<byte[]> data) {
        if (data == null) return null;
        JSONObject o = new JSONObject();
        try {
            for (int i = 0; i < data.size(); i++) o.put(String.valueOf(data.keyAt(i)), b64(data.valueAt(i)));
        } catch (org.json.JSONException ignored) {
            // Avaimet ovat merkkijonoja, ei voi tapahtua.
        }
        return o.toString();
    }

    static String serviceData(Map<ParcelUuid, byte[]> data) {
        if (data == null) return null;
        JSONObject o = new JSONObject();
        try {
            for (Map.Entry<ParcelUuid, byte[]> e : data.entrySet()) o.put(e.getKey().toString(), b64(e.getValue()));
        } catch (org.json.JSONException ignored) {
            // Avaimet ovat merkkijonoja, ei voi tapahtua.
        }
        return o.toString();
    }
}
