package fi.sujuvuusvilkku.app;

import android.content.Context;
import android.content.SharedPreferences;
import android.database.Cursor;
import java.io.File;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import com.getcapacitor.JSArray;
import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.PermissionState;
import com.getcapacitor.annotation.CapacitorPlugin;
import com.getcapacitor.annotation.Permission;
import com.getcapacitor.annotation.PermissionCallback;
import java.util.List;

/**
 * Raakadata: oma natiivi liitännäinen, joka omistaa raakadatatiedoston raakadataSQLite.db.
 * Lähde: tietomalli.md, osio "Raakadata", kohdat "Tiedosto ja keruu", "Tyhjennys" ja "Säilytys",
 * ja issue 13 vaihe 2. Rekisteröinti: Capacitorin ohje "Custom Native Android Code", MainActivity.
 */
@CapacitorPlugin(
    name = "Raakadata",
    permissions = {
        // Issue 13 vaihe 6: askelanturit ja Activity Recognition vaativat ACTIVITY_RECOGNITION, Bluetooth LE BLUETOOTH_SCAN.
        // HIGH_SAMPLING_RATE_SENSORS on asennusaikainen lupa, joten sitä ei kysytä.
        @Permission(alias = "activity", strings = { android.Manifest.permission.ACTIVITY_RECOGNITION }),
        @Permission(alias = "bluetooth", strings = { android.Manifest.permission.BLUETOOTH_SCAN }),
        // Issue 18: äänen luokittelu.
        @Permission(alias = "microphone", strings = { android.Manifest.permission.RECORD_AUDIO }),
        // Issue 24: kojelautakamera tallentaa videon äänen kanssa.
        @Permission(alias = "camera", strings = { android.Manifest.permission.CAMERA }),
        // Taustasijainti pyydetään erikseen käytön aikaisen sijaintiluvan jälkeen. Android 11+ ohjaa pyynnön asetussivulle
        // (developer.android.com/develop/sensors-and-location/location/permissions/background).
        @Permission(alias = "taustasijainti", strings = { android.Manifest.permission.ACCESS_BACKGROUND_LOCATION }),
    }
)
public class RaakadataPlugin extends Plugin {

    static final String DB_NAME = "raakadataSQLite.db";

    /**
     * Taulut ja sarakkeet tietomallin taulukosta. SQL-tyypit tulevat rajapinnan getterin Java-tyypistä:
     * long, int ja boolean INTEGER, double ja float REAL, String TEXT ja byte[] BLOB (tietomalli.md, Raakadata).
     * Kentät timeNanos taulussa gnss_agc ja gnss_measurement ovat GnssClock.getTimeNanos (long).
     * AVOIN: ble_record-sarakkeilla serviceUuids, serviceSolicitationUuids, manufacturerSpecificData ja serviceData
     * getterin tyyppi on kokoelma (List, SparseArray, Map), jolle tietomalli ei anna SQL-tyyppiä, joten ne ovat tyypittä.
     */
    static final String[][] TABLES = {
        { "fused", "time INTEGER, latitude REAL, longitude REAL, accuracy REAL, altitude REAL, altitudeAccuracy REAL, speed REAL, bearing REAL, simulated INTEGER" },
        { "location", "provider TEXT, time INTEGER, elapsedRealtimeNanos INTEGER, elapsedRealtimeUncertaintyNanos REAL, latitude REAL, longitude REAL, accuracy REAL, altitude REAL, verticalAccuracyMeters REAL, mslAltitudeMeters REAL, mslAltitudeAccuracyMeters REAL, speed REAL, speedAccuracyMetersPerSecond REAL, bearing REAL, bearingAccuracyDegrees REAL, isMock INTEGER" },
        { "gnss_clock", "time INTEGER, timeNanos INTEGER, hardwareClockDiscontinuityCount INTEGER, elapsedRealtimeNanos INTEGER, elapsedRealtimeUncertaintyNanos REAL, timeUncertaintyNanos REAL, leapSecond INTEGER, fullBiasNanos INTEGER, biasNanos REAL, biasUncertaintyNanos REAL, driftNanosPerSecond REAL, driftUncertaintyNanosPerSecond REAL, referenceConstellationTypeForIsb INTEGER, referenceCarrierFrequencyHzForIsb REAL, referenceCodeTypeForIsb TEXT" },
        { "gnss_measurement", "time INTEGER, timeNanos INTEGER, svid INTEGER, constellationType INTEGER, state INTEGER, timeOffsetNanos REAL, receivedSvTimeNanos INTEGER, receivedSvTimeUncertaintyNanos INTEGER, cn0DbHz REAL, basebandCn0DbHz REAL, snrInDb REAL, pseudorangeRateMetersPerSecond REAL, pseudorangeRateUncertaintyMetersPerSecond REAL, accumulatedDeltaRangeState INTEGER, accumulatedDeltaRangeMeters REAL, accumulatedDeltaRangeUncertaintyMeters REAL, multipathIndicator INTEGER, carrierFrequencyHz REAL, codeType TEXT, fullInterSignalBiasNanos REAL, fullInterSignalBiasUncertaintyNanos REAL, satelliteInterSignalBiasNanos REAL, satelliteInterSignalBiasUncertaintyNanos REAL, hasPositionVelocityClockInfo INTEGER, hasIono INTEGER, hasTropo INTEGER, positionEcefXMeters REAL, positionEcefYMeters REAL, positionEcefZMeters REAL, positionEcefUreMeters REAL, velocityEcefXMetersPerSecond REAL, velocityEcefYMetersPerSecond REAL, velocityEcefZMetersPerSecond REAL, velocityEcefUreRateMetersPerSecond REAL, hardwareCodeBiasMeters REAL, timeCorrectionMeters REAL, clockDriftMetersPerSecond REAL, ionoDelayMeters REAL, tropoDelayMeters REAL, timeOfClockSeconds INTEGER, timeOfEphemerisSeconds INTEGER, issueOfDataClock INTEGER, issueOfDataEphemeris INTEGER, ephemerisSource INTEGER" },
        { "gnss_agc", "time INTEGER, timeNanos INTEGER, constellationType INTEGER, carrierFrequencyHz INTEGER, levelDb REAL" },
        { "ble_scan", "time INTEGER, timestampNanos INTEGER, address TEXT, rssi INTEGER, txPower INTEGER, isLegacy INTEGER, isConnectable INTEGER, dataStatus INTEGER, primaryPhy INTEGER, secondaryPhy INTEGER, advertisingSid INTEGER, periodicAdvertisingInterval INTEGER" },
        { "ble_record", "time INTEGER, timestampNanos INTEGER, address TEXT, advertiseFlags INTEGER, deviceName TEXT, txPowerLevel INTEGER, serviceUuids, serviceSolicitationUuids, manufacturerSpecificData, serviceData, bytes BLOB" },
        { "sensor_event", "time INTEGER, timestamp INTEGER, sensorType INTEGER, x REAL, y REAL, z REAL, accuracy INTEGER, firstEventAfterDiscontinuity INTEGER" },
        { "step_detector", "time INTEGER, timestamp INTEGER" },
        { "step_counter", "time INTEGER, timestamp INTEGER, steps REAL" },
        { "activity_transition", "time INTEGER, elapsedRealTimeNanos INTEGER, activityType INTEGER, transitionType INTEGER" },
        { "activity_recognition", "time INTEGER, elapsedRealtimeMillis INTEGER, type INTEGER, confidence INTEGER" },
        // Issue 18, MediaPipe Audio Classifier: Category.index on SQL:n varattu sana, joten se on lainausmerkeissä.
        { "audio_classifier", "time INTEGER, timestampMs INTEGER, headIndex INTEGER, headName TEXT, \"index\" INTEGER, score REAL, categoryName TEXT, displayName TEXT" },
        // Issue 19: yksi rivi on yksi kymmenen minuutin FLAC-tiedosto. Kentät AudioTimestamp-oliosta ja AudioRecordista.
        { "audio_record", "time INTEGER, framePosition INTEGER, nanoTime INTEGER, audioSource INTEGER, sampleRate INTEGER, file TEXT" },
        // Issue 20: osamatka on yhden kulkutavan aikaväli, merkintä jatkuvasti kerättyyn dataan. start_timestamp ja
        // end_timestamp samalla kirjoitusasulla kuin taulun segment aikasarakkeet.
        { "leg", "time INTEGER, elapsedRealTimeNanos INTEGER, activityType INTEGER, start_timestamp INTEGER, end_timestamp INTEGER" },
        // Issue 20: kaikki kulkutavan vaihdot, sekä käyttäjän että puhelimen tekemät. mode on app/main.ts:n Mode.
        { "mode_switch", "time INTEGER, mode TEXT, source TEXT" },
        // Akku: ACTION_BATTERY_CHANGED-ilmoituksen BatteryManager.EXTRA_*-kentät. voltage millivoltteina,
        // temperature celsiuksen kymmenyksinä. cycle_count on API 34:stä alkaen. charging_status on ilmoituksen
        // android.os.extra.CHARGING_STATUS. current_event ja hv_charger ovat Samsungin lisäkenttiä samoilla nimillä.
        { "battery_changed", "time INTEGER, level INTEGER, scale INTEGER, status INTEGER, health INTEGER, plugged INTEGER, present INTEGER, voltage INTEGER, temperature INTEGER, technology TEXT, cycle_count INTEGER, charging_status INTEGER, current_event INTEGER, hv_charger INTEGER" },
        // Akun mittarit: BatteryManager.getIntProperty ja getLongProperty. Virrat mikroampeereina, positiivinen latautuu.
        // voltage on viimeisimmän ACTION_BATTERY_CHANGED-ilmoituksen EXTRA_VOLTAGE millivoltteina. power on akun teho
        // watteina, current_now × voltage, positiivinen latautuu. power_save_mode on PowerManager.isPowerSaveMode.
        { "battery_property", "time INTEGER, current_now INTEGER, current_average INTEGER, charge_counter INTEGER, energy_counter INTEGER, capacity INTEGER, voltage INTEGER, power REAL, power_save_mode INTEGER" },
        // Lämpökuristus: PowerManager.getCurrentThermalStatus ja getThermalHeadroom(0).
        { "thermal_status", "time INTEGER, status INTEGER, headroom REAL" },
    };

    /**
     * Tapahtuman oikea aika Unix-millisekunteina käynnistyksestä mitatusta ajasta. Tietomalli, osio "Raakadata":
     * time = System.currentTimeMillis() − (SystemClock.elapsedRealtimeNanos() − tapahtuman nanosekunnit) / 1 000 000.
     */
    static long timeFromElapsedNanos(long eventNanos) {
        return timeFromElapsedNanos(System.currentTimeMillis(), SystemClock.elapsedRealtimeNanos(), eventNanos);
    }

    static long timeFromElapsedNanos(long nowMs, long nowElapsedNanos, long eventNanos) {
        return nowMs - (nowElapsedNanos - eventNanos) / 1_000_000L;
    }

    /**
     * Skeeman versio SQLiteOpenHelperille. Versio 2 lisäsi sarakkeen time kaikkiin tauluihin ja versio 3 SQL-tyypit.
     * onUpgrade pudottaa ja luo raakadatataulut uudelleen. Se on hyväksyttävää vain siksi, että
     * aiemmat versiot olivat testivaiheen skeemoja, jonka taulut olivat tyhjiä fused-taulua lukuun ottamatta.
     */
    static final int DB_VERSION = 3;

    static void createTables(SQLiteDatabase db) {
        for (String[] t : TABLES) {
            db.execSQL("CREATE TABLE IF NOT EXISTS " + t[0] + " (" + t[1] + ")");
            addMissingColumns(db, t[0], t[1]);
            db.execSQL("CREATE INDEX IF NOT EXISTS " + t[0] + "_time ON " + t[0] + " (time)");
        }
    }

    /**
     * Lisää olemassa olevaan tauluun sarakkeet, jotka TABLES-määrittelyssä on mutta tiedostossa ei, jotta jo kerätty
     * data säilyy uuden kentän tullessa. Sarakemäärittely jaetaan pilkuista, eikä yhdessäkään sarakkeessa ole pilkkua.
     */
    static void addMissingColumns(SQLiteDatabase db, String table, String columns) {
        java.util.Set<String> have = new java.util.HashSet<>();
        try (android.database.Cursor c = db.rawQuery("PRAGMA table_info(" + table + ")", null)) {
            while (c.moveToNext()) have.add(c.getString(1));
        }
        for (String col : columns.split(",")) {
            String def = col.trim();
            String name = def.split("\\s+")[0].replace("\"", "");
            if (!have.contains(name)) db.execSQL("ALTER TABLE " + table + " ADD COLUMN " + def);
        }
    }

    /**
     * SharedPreferences-tiedosto ja avain, joihin @capacitor/preferences kirjoittaa.
     * node_modules/@capacitor/preferences/android/src/main/java/com/capacitorjs/plugins/preferences/:
     * PreferencesConfiguration.java "DEFAULTS.group = \"CapacitorStorage\"" ja Preferences.java
     * "context.getSharedPreferences(configuration.group, Activity.MODE_PRIVATE)"; avain tallentuu
     * sellaisenaan ja arvo merkkijonona (preferences.getString(key, null)).
     * Avain on sama kuin app/raakadata-asetukset.ts RETENTION_KEY.
     */
    static final String PREFS_GROUP = "CapacitorStorage";
    static final String RETENTION_KEY = "sailytysaika";
    static final int RETENTION_MIN = 1;
    static final int RETENTION_MAX = 730;
    static final int RETENTION_DEFAULT = 30;
    static final long DAY_MS = 24L * 60 * 60 * 1000;
    /**
     * Äänitallenteen säilytys tunteina, issue 19. Säilytys on 1–720 tuntia, oletus 72, ja käyttäjä asettaa sen.
     * Päätös 5.12.2026, tietomalli.md, osio Äänitallenne. Avain on sama kuin app/raakadata-asetukset.ts AUDIO_RETENTION_KEY.
     */
    static final String AUDIO_RETENTION_KEY = "aanen_sailytysaika";
    static final int AUDIO_RETENTION_MIN = 1;
    static final int AUDIO_RETENTION_MAX = 720;
    static final int AUDIO_RETENTION_DEFAULT = 72;
    static final long HOUR_MS = 60L * 60 * 1000;

    /**
     * Tiedosto ja keruu ovat prosessin laajuisia (päätös B, tietomalli.md "Tiedosto ja keruu"): keruu on päällä
     * täsmälleen silloin, kun tallennus on, eikä aktiviteetin tuhoutuminen pysäytä sitä prosessin eläessä.
     * Uudelleen luotu liitännäinen liittyy käynnissä olevaan keruuseen. Kaikki tiedoston käsittely lukitaan DB_LOCK:lla.
     */
    private static SQLiteDatabase db;
    static final Object DB_LOCK = new Object();
    /** Käynnissä oleva keruu, ActivityReceiverin käyttöön. Vain JS:n start ja stop käynnistävät ja pysäyttävät sen. */
    static volatile RaakadataCollector collector;
    /** Viimeksi ladattu liitännäinen, jotta automaattipäivityksen tila näkyy tilarivillä tapahtumana paivitys. */
    static volatile RaakadataPlugin instance;
    private final Handler handler = new Handler(Looper.getMainLooper());

    @Override
    public void load() {
        synchronized (DB_LOCK) {
        if (db == null) db = new SQLiteOpenHelper(getContext(), DB_NAME, null, DB_VERSION) {
            @Override
            public void onCreate(SQLiteDatabase d) {
                // Versio 0 voi olla vaiheiden 1–2 skeema ilman SQLiteOpenHelperia ja saraketta time, jolloin
                // CREATE INDEX ... (time) kaatuisi ja liitännäinen ei latautuisi. Testivaiheen taulut pudotetaan, ks. DB_VERSION.
                for (String[] t : TABLES) d.execSQL("DROP TABLE IF EXISTS " + t[0]);
                createTables(d);
            }

            @Override
            public void onUpgrade(SQLiteDatabase d, int oldVersion, int newVersion) {
                // Vain testivaiheen taulut pudotetaan, ks. DB_VERSION.
                for (String[] t : TABLES) d.execSQL("DROP TABLE IF EXISTS " + t[0]);
                createTables(d);
            }

            @Override
            public void onOpen(SQLiteDatabase d) {
                // Uudet taulut, kuten audio_classifier (issue 18), luodaan olemassa olevaan tiedostoon ilman
                // versionnostoa, koska onUpgrade pudottaisi jo kerätyn raakadatan.
                createTables(d);
            }
        }.getWritableDatabase();
        }
        instance = this;
        RaakadataCollector c = collector;
        if (c != null) c.attach(this);
        // Säilytyspoisto sovelluksen käynnistyessä. Keruun aikana keruun säie poistaa kerran vuorokaudessa ja
        // äänitiedostot kerran tunnissa (tietomalli.md "Katselmoinnin korjaukset 5.12.2026").
        Context ctx = getContext();
        handler.post(() -> deleteExpired(ctx));
        // Keskeneräiset .part-tiedostot jäävät, jos prosessi kuolee kesken tiedoston. Ne poistetaan, kun mikrofoni ei tallenna.
        if (!MicrophoneService.running) {
            File[] parts = FlacRecorder.dir(getContext()).listFiles((d, n) -> n.endsWith(".part"));
            if (parts != null) for (File f : parts) f.delete();
        }
        handler.post(() -> deleteExpiredAudio(ctx));
        handler.post(() -> Kojelautakamera.deleteExpired(ctx));
    }

    @Override
    protected void handleOnResume() {
        // Käyttäjä voi myöntää luvan asetuksista keruun jo käydessä.
        RaakadataCollector c = collector;
        if (c != null) c.recheckPermissions();
    }

    @Override
    protected void handleOnDestroy() {
        handler.removeCallbacksAndMessages(null);
        if (instance == this) instance = null;
        // Keruu jatkuu prosessissa. Rivit kirjoitetaan edelleen, tapahtumat pudotetaan, kunnes uusi liitännäinen liittyy.
        RaakadataCollector c = collector;
        if (c != null) c.detach(this);
    }

    /**
     * Käynnistää keruun tallennuksen alkaessa. Kysyy ensin luvat ACTIVITY_RECOGNITION ja BLUETOOTH_SCAN ja palauttaa
     * niiden tilat, jotta evätty lupa näkyy tilarivillä. Keruu käynnistyy myös, jos lupa evätään, ja lähteet ilman lupaa
     * jäävät pois.
     */
    @PluginMethod
    public void start(PluginCall call) {
        // Mikrofonin lupa kysytään vain, kun äänen luokittelu tai äänitallenne on valittu suodattimessa (issues 18 ja 19).
        SharedPreferences sp = getContext().getSharedPreferences(PREFS_GROUP, Context.MODE_PRIVATE);
        boolean audio = "true".equals(sp.getString(MicrophoneService.CLASSIFIER_TABLE, null))
            || "true".equals(sp.getString(MicrophoneService.RECORD_TABLE, null));
        java.util.List<String> aliases = new java.util.ArrayList<>(java.util.Arrays.asList("activity", "bluetooth"));
        // Kojelautakamera vaatii kameran ja mikrofonin, vain kehitysversiossa, issue 24.
        if (audio || BuildConfig.TEST_BUILD) aliases.add("microphone");
        if (BuildConfig.TEST_BUILD) aliases.add("camera");
        requestPermissionForAliases(aliases.toArray(new String[0]), call, "permissionsAnswered");
    }

    @PermissionCallback
    private void permissionsAnswered(PluginCall call) {
        synchronized (RaakadataPlugin.class) {
            // Idempotentti: uudelleenkäynnistyksen tallennustilan palautus ei käynnistä toista keruuta.
            if (collector == null) collector = new RaakadataCollector(this, getContext());
            else collector.attach(this);
            collector.start();
        }
        Paivitys.recordingStarted(getContext());
        JSObject ret = new JSObject();
        ret.put("activity", getPermissionState("activity") == PermissionState.GRANTED);
        ret.put("bluetooth", getPermissionState("bluetooth") == PermissionState.GRANTED);
        call.resolve(ret);
    }

    /**
     * Mikrofonin lupa, kun äänen ruutu kytketään päälle Raakadata-ikkunassa (tietomalli.md "Katselmoinnin korjaukset
     * 5.12.2026"). Luvan saatuaan mikrofonipalvelu käynnistyy heti, jos tallennus on päällä.
     */
    @PluginMethod
    public void microphone(PluginCall call) {
        requestPermissionForAlias("microphone", call, "microphoneAnswered");
    }

    @PermissionCallback
    private void microphoneAnswered(PluginCall call) {
        boolean granted = getPermissionState("microphone") == PermissionState.GRANTED;
        RaakadataCollector c = collector;
        if (granted && c != null) c.audioPermissionGranted();
        JSObject ret = new JSObject();
        ret.put("granted", granted);
        call.resolve(ret);
    }

    /** Versio ja automaattipäivityksen tila ⋮-valikkoon. */
    @PluginMethod
    public void paivitys(PluginCall call) {
        JSObject ret = new JSObject();
        ret.put("versionName", BuildConfig.VERSION_NAME);
        ret.put("testBuild", BuildConfig.TEST_BUILD);
        ret.put("status", BuildConfig.TEST_BUILD ? Paivitys.status(getContext()) : "");
        call.resolve(ret);
    }

    /** Automaattipäivityksen tilan muutos tapahtumana paivitys. */
    void paivitysStatus(String status, boolean asennetaan) {
        JSObject event = new JSObject();
        event.put("status", status);
        event.put("asennetaan", asennetaan);
        notifyListeners("paivitys", event);
    }

    /** Issue 27: Paikalla-kulkutapa. Paikallaan keruu ei kirjoita taulua location. */
    @PluginMethod
    public void paikalla(PluginCall call) {
        RaakadataCollector c = collector;
        if (c != null) c.paikalla = Boolean.TRUE.equals(call.getBoolean("paikalla", false));
        call.resolve();
    }

    @PluginMethod
    public void stop(PluginCall call) {
        synchronized (RaakadataPlugin.class) {
            if (collector != null) collector.stop(call.getString("syy", "tuntematon"));
            collector = null;
        }
        Paivitys.recordingStopped(getContext());
        call.resolve();
    }

    /** Keruun rivit yhdessä transaktiossa. Kutsutaan keruun HandlerThreadista. */
    static void insertBatch(List<RaakadataCollector.Row> rows) {
        synchronized (DB_LOCK) {
        db.beginTransaction();
        try {
            for (RaakadataCollector.Row r : rows) db.insert(r.table, null, r.values);
            db.setTransactionSuccessful();
        } finally {
            db.endTransaction();
        }
        }
    }

    static JSObject toJs(android.content.ContentValues values) {
        JSObject row = new JSObject();
        for (String column : values.keySet()) {
            Object v = values.get(column);
            // Varattu sana on lainausmerkeissä SQL:ää varten, JS saa sarakkeen nimen ilman niitä.
            String key = column.startsWith("\"") ? column.substring(1, column.length() - 1) : column;
            if (v instanceof byte[]) row.put(key, android.util.Base64.encodeToString((byte[]) v, android.util.Base64.NO_WRAP));
            else row.put(key, v == null ? JSObject.NULL : v);
        }
        return row;
    }

    /** Taulun uusimman rivin sarakkeen arvo tai null. Toistuvan tapahtuman tunnistamiseen. */
    static Long lastValue(String table, String column) {
        synchronized (DB_LOCK) {
        try (Cursor c = db.rawQuery("SELECT " + column + " FROM " + table + " ORDER BY rowid DESC LIMIT 1", null)) {
            return c.moveToFirst() && !c.isNull(0) ? c.getLong(0) : null;
        }
        }
    }

    /** Lisättyjen rivien kumulatiivinen määrä lähteittäin näkymää Viimeisimmät varten. */
    private static final java.util.Map<String, Long> rowCounts = new java.util.HashMap<>();

    /** Kasvattaa lähteen rivilaskuria ja palauttaa uuden summan. */
    static long countRows(String sourceKey, long n) {
        synchronized (rowCounts) {
        Long c = rowCounts.get(sourceKey);
        long next = (c == null ? 0 : c) + n;
        rowCounts.put(sourceKey, next);
        return next;
        }
    }

    /** Lokinäkymän tapahtuma "row", sama muoto kuin add-metodissa, ja lähteen rivilaskuri count. */
    void emitRow(String table, android.content.ContentValues values, long count) {
        JSObject event = new JSObject();
        event.put("table", table);
        event.put("row", toJs(values));
        event.put("count", count);
        notifyListeners("row", event);
    }

    /** Jokainen Activity Recognition -vaihdos tapahtumana "activity_transition", vaihetta 9 varten. */
    void emitTransition(android.content.ContentValues values) {
        notifyListeners("activity_transition", toJs(values));
    }

    static JSObject ongelmatJs(List<RaakadataCollector.Ongelma> ongelmat) {
        JSArray list = new JSArray();
        for (RaakadataCollector.Ongelma o : ongelmat) {
            JSObject j = new JSObject();
            j.put("lahde", o.lahde);
            j.put("tila", o.tila);
            j.put("syy", o.syy);
            if (o.toiminto != null) j.put("toiminto", o.toiminto);
            list.put(j);
        }
        JSObject event = new JSObject();
        event.put("ongelmat", list);
        return event;
    }

    /** Keruun ongelmat tapahtumana "sourceProblems" tilarivin ongelma-alueelle. Lista on aina koko nykytila. */
    void emitProblems(List<RaakadataCollector.Ongelma> ongelmat) {
        notifyListeners("sourceProblems", ongelmatJs(ongelmat));
    }

    /** Nykyiset ongelmat, kun näkymä latautuu tai sovellus palaa etualalle. */
    @PluginMethod
    public void ongelmat(PluginCall call) {
        RaakadataCollector c = collector;
        if (c != null) c.tarkistaVirransaasto();
        call.resolve(ongelmatJs(c == null ? new java.util.ArrayList<>() : c.ongelmaLista()));
    }

    static int parseRetention(String value) {
        if (value == null) return RETENTION_DEFAULT;
        try {
            long n = Math.round(Double.parseDouble(value.trim()));
            return (int) Math.min(RETENTION_MAX, Math.max(RETENTION_MIN, n));
        } catch (NumberFormatException e) {
            return RETENTION_DEFAULT;
        }
    }

    /** Raja, jota vanhemmat rivit poistetaan, samassa yksikössä kuin aikaleima. */
    static long cutoff(long now, int retentionDays, long unitsPerMs) {
        return now - retentionDays * DAY_MS * unitsPerMs;
    }

    static int retentionDays(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS_GROUP, android.content.Context.MODE_PRIVATE);
        return parseRetention(prefs.getString(RETENTION_KEY, null));
    }

    /**
     * Poistaa säilytysaikaa vanhemmat rivit sarakkeen time mukaan, joka on kaikissa tauluissa Unix-millisekunteja.
     * Taulu segment on eri tiedostossa, joten se jää poiston ulkopuolelle.
     */
    static void deleteExpired(Context context) {
        long wall = cutoff(System.currentTimeMillis(), retentionDays(context), 1);
        synchronized (DB_LOCK) {
        db.beginTransaction();
        try {
            // audio_record noudattaa tuntisäilytystä, deleteExpiredAudio.
            for (String[] t : TABLES) if (!t[0].equals(MicrophoneService.RECORD_TABLE))
                db.execSQL("DELETE FROM " + t[0] + " WHERE time < ?", new Object[] { wall });
            db.setTransactionSuccessful();
        } finally {
            db.endTransaction();
        }
        }
    }

    static int audioRetentionHours(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS_GROUP, Context.MODE_PRIVATE);
        try {
            int h = (int) Math.round(Double.parseDouble(prefs.getString(AUDIO_RETENTION_KEY, "")));
            return Math.min(AUDIO_RETENTION_MAX, Math.max(AUDIO_RETENTION_MIN, h));
        } catch (NumberFormatException e) {
            return AUDIO_RETENTION_DEFAULT;
        }
    }

    /** Poistaa tuntiasetusta vanhemmat äänitiedostot ja niiden rivit, vanhimmasta alkaen. */
    static void deleteExpiredAudio(Context context) {
        long wall = System.currentTimeMillis() - audioRetentionHours(context) * HOUR_MS;
        File dir = FlacRecorder.dir(context);
        synchronized (DB_LOCK) {
            try (Cursor c = db.rawQuery("SELECT file FROM audio_record WHERE time < ? ORDER BY time", new String[] { String.valueOf(wall) })) {
                while (c.moveToNext()) if (!c.isNull(0)) new File(dir, c.getString(0)).delete();
            }
            db.execSQL("DELETE FROM audio_record WHERE time < ?", new Object[] { wall });
        }
    }

    @PluginMethod
    public void clear(PluginCall call) {
        synchronized (DB_LOCK) {
            db.beginTransaction();
            try {
                for (String[] t : TABLES) db.execSQL("DELETE FROM " + t[0]);
                db.setTransactionSuccessful();
            } finally {
                db.endTransaction();
            }
            // Poista raakadata poistaa myös äänitiedostot, issue 19. Keskeneräinen tiedosto jää tallentimelle.
            File[] files = FlacRecorder.dir(getContext()).listFiles((d, n) -> n.endsWith(".flac"));
            if (files != null) for (File f : files) f.delete();
        }
        Kojelautakamera.deleteAll(getContext());
        call.resolve();
    }

    /** Kojelautakamera, issue 24: autoilu alkoi tai päättyi. Kehitysversion ulkopuolella ei tee mitään. */
    @PluginMethod
    public void kojelautakamera(PluginCall call) {
        if (Boolean.TRUE.equals(call.getBoolean("on"))) Kojelautakamera.start(getContext());
        else Kojelautakamera.stop(getContext());
        call.resolve();
    }

    /** Nopeusrajoitusnäyttö, issue 25: on true autoilun alkaessa, false sen päättyessä. */
    @PluginMethod
    public void nopeusnaytto(PluginCall call) {
        NopeusActivity.setOn(getContext(), Boolean.TRUE.equals(call.getBoolean("on")));
        call.resolve();
    }

    /** Nopeusrajoitusnäytön arvot: rajoitus ja nopeus km/h. Puuttuva arvo jää ennalleen. */
    @PluginMethod
    public void nopeus(PluginCall call) {
        NopeusActivity.update(call.getInt("rajoitus"), call.getInt("kmh"));
        call.resolve();
    }

    /**
     * Lisää taulun riville. Vain taulun omat sarakkeet tallennetaan, puuttuvat jäävät NULLiksi.
     * Issue 13 vaihe 3: taustasijaintiliitännäisen pisteet tauluun fused.
     */
    @PluginMethod
    public void add(PluginCall call) {
        // Tuotantoversio ei tallenna raakadataa, kayttotapaukset.md "Tuotantoversio".
        if (!BuildConfig.TEST_BUILD) { call.resolve(); return; }
        String table = call.getString("table");
        JSObject row = call.getObject("row");
        String columns = null;
        for (String[] t : TABLES) if (t[0].equals(table)) columns = t[1];
        if (columns == null || row == null) {
            call.reject("Tuntematon taulu tai rivi puuttuu: " + table);
            return;
        }
        android.content.ContentValues values = new android.content.ContentValues();
        JSObject added = new JSObject();
        for (String def : columns.split(",\\s*")) {
            String[] parts = def.split(" ");
            String col = parts[0];
            boolean blob = parts.length > 1 && parts[1].equals("BLOB");
            Object v = row.opt(col);
            if (v == null || v == org.json.JSONObject.NULL) values.putNull(col);
            else if (blob) values.put(col, android.util.Base64.decode(v.toString(), android.util.Base64.NO_WRAP));
            else if (v instanceof Boolean) values.put(col, ((Boolean) v) ? 1 : 0);
            else if (v instanceof Integer || v instanceof Long) values.put(col, ((Number) v).longValue());
            else if (v instanceof Number) values.put(col, ((Number) v).doubleValue());
            else values.put(col, v.toString());
            added.put(col, v == null ? JSObject.NULL : v instanceof Boolean ? (((Boolean) v) ? 1 : 0) : v);
        }
        synchronized (DB_LOCK) {
            db.insert(table, null, values);
        }
        // Lokinäkymä virtaa: lisätty rivi tapahtumana "row". BLOB on jo base64-muodossa.
        JSObject event = new JSObject();
        event.put("table", table);
        event.put("row", added);
        event.put("count", countRows(table, 1));
        notifyListeners("row", event);
        call.resolve();
    }

    /** Läheisyys-näkymän data ajalta [from, to), issue 15. Lasketaan taustasäikeessä. */
    @PluginMethod
    public void laheisyys(PluginCall call) {
        Long from = longArg(call, "from");
        Long to = longArg(call, "to");
        if (from == null || to == null) {
            call.reject("from tai to puuttuu");
            return;
        }
        new Thread(() -> {
            try {
                JSObject ret;
                synchronized (DB_LOCK) {
                    ret = Laheisyys.compute(db, from, to);
                }
                call.resolve(ret);
            } catch (Exception e) {
                call.reject(e.getMessage());
            }
        }).start();
    }

    /**
     * Avaa ongelman korjaavan asetuksen. Käyttäjä 6.12.2026: "lisää painike joka avaa virransäästön asetukset".
     * Toiminnot ovat virransaasto, luvat, sijainti ja bluetooth.
     */
    @PluginMethod
    public void avaaAsetus(PluginCall call) {
        String toiminto = call.getString("toiminto", "");
        android.content.Intent i;
        switch (toiminto) {
            case "virransaasto": i = new android.content.Intent(android.provider.Settings.ACTION_BATTERY_SAVER_SETTINGS); break;
            case "sijainti": i = new android.content.Intent(android.provider.Settings.ACTION_LOCATION_SOURCE_SETTINGS); break;
            case "bluetooth": i = new android.content.Intent(android.provider.Settings.ACTION_BLUETOOTH_SETTINGS); break;
            case "taustasijainti":
                // Käytön aikainen lupa ensin: ilman sitä taustasijaintia ei voi myöntää, joten avataan sovelluksen luvat.
                if (getContext().checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION)
                        == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                    requestPermissionForAlias("taustasijainti", call, "taustasijaintiVastattu");
                    return;
                }
                // fall through
            case "luvat":
                i = new android.content.Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                        android.net.Uri.fromParts("package", getContext().getPackageName(), null));
                break;
            default: call.reject("tuntematon toiminto " + toiminto); return;
        }
        i.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
        getContext().startActivity(i);
        call.resolve();
    }

    @PermissionCallback
    private void taustasijaintiVastattu(PluginCall call) {
        RaakadataCollector c = collector;
        if (c != null) c.recheckPermissions();
        call.resolve();
    }

    /** Taustasijainnin tila: granted, ja etuala kertoo, onko käytön aikainen sijaintilupa jo myönnetty. */
    @PluginMethod
    public void taustasijainti(PluginCall call) {
        JSObject ret = new JSObject();
        ret.put("granted", getPermissionState("taustasijainti") == PermissionState.GRANTED);
        ret.put("etuala", getContext().checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION)
                == android.content.pm.PackageManager.PERMISSION_GRANTED);
        call.resolve(ret);
    }

    static final int MAX_RANGE_ROWS = 2000;

    // PluginCall.getLong palauttaa null, kun JavaScriptin luku mahtuu int-tyyppiin (JSON antaa silloin Integerin).
    // Siksi afterRowid alle 2^31 ohitettiin ja jokainen sivu toisti edellisen viimeisen rivin.
    private static Long longArg(PluginCall call, String key) {
        Object v = call.getData().opt(key);
        return v instanceof Number ? ((Number) v).longValue() : null;
    }

    @PluginMethod
    public void query(PluginCall call) {
        String table = call.getString("table");
        Integer limit = call.getInt("limit");
        if (limit == null) {
            call.reject("limit puuttuu");
            return;
        }
        boolean known = false;
        for (String[] t : TABLES) if (t[0].equals(table)) known = true;
        if (!known) {
            call.reject("Tuntematon taulu: " + table);
            return;
        }
        // Aikaväli [from, to) luetaan nousevassa järjestyksessä samalla yhteydellä kuin keruu kirjoittaa, jotta
        // lukija ei näe keskeneräistä kirjoitusta. CapacitorSQLite käyttää eri SQLite-kirjastoa, jonka lukot eivät
        // erotu saman prosessin lukoista. Seuraava sivu jatkuu viimeisen rivin time- ja _rowid-arvoista.
        // Raja on enintään MAX_RANGE_ROWS, jotta yksi haku ei kaada sovellusta muistin loppumiseen.
        Long from = longArg(call, "from");
        Long to = longArg(call, "to");
        if ((from == null) != (to == null)) {
            call.reject("from ja to annetaan yhdessä");
            return;
        }
        String sql;
        String[] args;
        if (from == null) {
            sql = "SELECT * FROM " + table + " ORDER BY time DESC, rowid DESC LIMIT ?";
            args = new String[] { String.valueOf(limit) };
        } else {
            Long afterRowid = longArg(call, "afterRowid");
            sql = "SELECT rowid AS _rowid, * FROM " + table
                    + " WHERE (time > ? OR (time = ? AND rowid > ?)) AND time < ? ORDER BY time, rowid LIMIT ?";
            args = new String[] { String.valueOf(from), String.valueOf(from),
                    String.valueOf(afterRowid == null ? Long.MIN_VALUE : afterRowid), String.valueOf(to),
                    String.valueOf(Math.min(limit, MAX_RANGE_ROWS)) };
        }
        JSArray rows = new JSArray();
        synchronized (DB_LOCK) {
        try (Cursor c = db.rawQuery(sql, args)) {
            while (c.moveToNext()) {
                JSObject row = new JSObject();
                for (int i = 0; i < c.getColumnCount(); i++) {
                    String name = c.getColumnName(i);
                    switch (c.getType(i)) {
                        case Cursor.FIELD_TYPE_INTEGER: row.put(name, c.getLong(i)); break;
                        case Cursor.FIELD_TYPE_FLOAT: row.put(name, c.getDouble(i)); break;
                        case Cursor.FIELD_TYPE_STRING: row.put(name, c.getString(i)); break;
                        case Cursor.FIELD_TYPE_BLOB: row.put(name, android.util.Base64.encodeToString(c.getBlob(i), android.util.Base64.NO_WRAP)); break;
                        default: row.put(name, JSObject.NULL);
                    }
                }
                rows.put(row);
            }
        }
        }
        JSObject ret = new JSObject();
        ret.put("rows", rows);
        call.resolve(ret);
    }
}
