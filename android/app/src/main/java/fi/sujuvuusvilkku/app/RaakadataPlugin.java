package fi.sujuvuusvilkku.app;

import android.content.SharedPreferences;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import com.getcapacitor.JSArray;
import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import java.io.File;
import java.util.Arrays;

/**
 * Raakadata: oma natiivi liitännäinen, joka omistaa raakadatatiedoston raakadataSQLite.db.
 * Lähde: tietomalli.md, osio "Raakadata", kohdat "Tiedosto ja keruu", "Tyhjennys" ja "Säilytys",
 * ja issue 13 vaihe 2. Rekisteröinti: Capacitorin ohje "Custom Native Android Code", MainActivity.
 */
@CapacitorPlugin(name = "Raakadata")
public class RaakadataPlugin extends Plugin {

    static final String DB_NAME = "raakadataSQLite.db";

    /**
     * Taulut ja sarakkeet tietomallin taulukosta. Sarakkeille ei anneta tyyppiä, koska tietomalli
     * ei määrää SQL-tyyppejä. AVOIN: SQL-tyypit.
     */
    static final String[][] TABLES = {
        { "fused", "time, latitude, longitude, accuracy, altitude, altitudeAccuracy, speed, bearing, simulated" },
        {
            "location",
            "provider, time, elapsedRealtimeNanos, elapsedRealtimeUncertaintyNanos, latitude, longitude, accuracy, altitude, verticalAccuracyMeters, mslAltitudeMeters, mslAltitudeAccuracyMeters, speed, speedAccuracyMetersPerSecond, bearing, bearingAccuracyDegrees, isMock"
        },
        {
            "gnss_clock",
            "timeNanos, hardwareClockDiscontinuityCount, elapsedRealtimeNanos, elapsedRealtimeUncertaintyNanos, timeUncertaintyNanos, leapSecond, fullBiasNanos, biasNanos, biasUncertaintyNanos, driftNanosPerSecond, driftUncertaintyNanosPerSecond, referenceConstellationTypeForIsb, referenceCarrierFrequencyHzForIsb, referenceCodeTypeForIsb"
        },
        {
            "gnss_measurement",
            "timeNanos, svid, constellationType, state, timeOffsetNanos, receivedSvTimeNanos, receivedSvTimeUncertaintyNanos, cn0DbHz, basebandCn0DbHz, snrInDb, pseudorangeRateMetersPerSecond, pseudorangeRateUncertaintyMetersPerSecond, accumulatedDeltaRangeState, accumulatedDeltaRangeMeters, accumulatedDeltaRangeUncertaintyMeters, multipathIndicator, carrierFrequencyHz, codeType, fullInterSignalBiasNanos, fullInterSignalBiasUncertaintyNanos, satelliteInterSignalBiasNanos, satelliteInterSignalBiasUncertaintyNanos"
        },
        { "gnss_agc", "timeNanos, constellationType, carrierFrequencyHz, levelDb" },
        {
            "ble_scan",
            "timestampNanos, address, rssi, txPower, isLegacy, isConnectable, dataStatus, primaryPhy, secondaryPhy, advertisingSid, periodicAdvertisingInterval"
        },
        {
            "ble_record",
            "timestampNanos, address, advertiseFlags, deviceName, txPowerLevel, serviceUuids, serviceSolicitationUuids, manufacturerSpecificData, serviceData, bytes"
        },
        { "sensor_event", "timestamp, sensorType, x, y, z, accuracy, firstEventAfterDiscontinuity" },
        { "step_detector", "timestamp" },
        { "step_counter", "timestamp, steps" },
        { "activity_transition", "elapsedRealTimeNanos, activityType, transitionType" },
        { "activity_recognition", "time, elapsedRealtimeMillis, type, confidence" },
    };

    /** Aikaleimasarake taulun nimen mukaan: indeksin ja säilytyspoiston sarake. */
    static String timestampColumn(String table) {
        switch (table) {
            case "fused":
            case "location":
            case "activity_recognition":
                return "time";
            case "gnss_clock":
            case "gnss_measurement":
            case "gnss_agc":
                return "timeNanos";
            case "ble_scan":
            case "ble_record":
                return "timestampNanos";
            case "activity_transition":
                return "elapsedRealTimeNanos";
            default:
                return "timestamp";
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

    private SQLiteDatabase db;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable daily = new Runnable() {
        @Override
        public void run() {
            deleteExpired();
            handler.postDelayed(this, DAY_MS);
        }
    };

    @Override
    public void load() {
        File file = getContext().getDatabasePath(DB_NAME);
        file.getParentFile().mkdirs();
        db = SQLiteDatabase.openOrCreateDatabase(file, null);
        for (String[] t : TABLES) {
            db.execSQL("CREATE TABLE IF NOT EXISTS " + t[0] + " (" + t[1] + ")");
            String col = timestampColumn(t[0]);
            db.execSQL("CREATE INDEX IF NOT EXISTS " + t[0] + "_" + col + " ON " + t[0] + " (" + col + ")");
        }
        // Säilytyspoisto sovelluksen käynnistyessä ja sen jälkeen kerran vuorokaudessa.
        // AVOIN: tietomallin mukaan poisto ajetaan taustapalvelussa, joka tehdään vaiheessa 5.
        handler.post(daily);
    }

    @Override
    protected void handleOnDestroy() {
        handler.removeCallbacks(daily);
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

    int retentionDays() {
        SharedPreferences prefs = getContext().getSharedPreferences(PREFS_GROUP, android.content.Context.MODE_PRIVATE);
        return parseRetention(prefs.getString(RETENTION_KEY, null));
    }

    /**
     * Poistaa säilytysaikaa vanhemmat rivit. Taulu segment on eri tiedostossa, joten se jää poiston ulkopuolelle.
     * Aikaleimojen kellot ovat lähderajapintojen omat:
     * - time (fused, location, activity_recognition): millisekunteja Unix-ajasta, raja System.currentTimeMillis.
     * - elapsedRealtime-nanosekunnit (ble_scan, ble_record, sensor_event, step_detector, step_counter,
     *   activity_transition) ja gnss_clock.elapsedRealtimeNanos: raja SystemClock.elapsedRealtimeNanos.
     *   AVOIN: kello nollautuu puhelimen uudelleenkäynnistyksessä, eikä tietomalli kerro, miten edellisen
     *   käynnistyksen rivit poistetaan.
     * - gnss_measurement ja gnss_agc liittyvät gnss_clock-riviin sarakkeella timeNanos, joka on GNSS-piirin
     *   kello. Ne poistetaan, kun saman timeNanos-arvon gnss_clock-rivi poistetaan.
     *   AVOIN: tietomalli ei määrää GNSS-taulujen säilytyspoiston kelloa.
     */
    synchronized void deleteExpired() {
        int days = retentionDays();
        long wall = cutoff(System.currentTimeMillis(), days, 1);
        long elapsed = cutoff(SystemClock.elapsedRealtimeNanos(), days, 1_000_000L);
        db.beginTransaction();
        try {
            for (String t : Arrays.asList("fused", "location", "activity_recognition")) {
                db.execSQL("DELETE FROM " + t + " WHERE time < ?", new Object[] { wall });
            }
            for (String t : Arrays.asList("ble_scan", "ble_record", "sensor_event", "step_detector", "step_counter", "activity_transition")) {
                db.execSQL("DELETE FROM " + t + " WHERE " + timestampColumn(t) + " < ?", new Object[] { elapsed });
            }
            String old = "SELECT timeNanos FROM gnss_clock WHERE elapsedRealtimeNanos < ?";
            db.execSQL("DELETE FROM gnss_measurement WHERE timeNanos IN (" + old + ")", new Object[] { elapsed });
            db.execSQL("DELETE FROM gnss_agc WHERE timeNanos IN (" + old + ")", new Object[] { elapsed });
            db.execSQL("DELETE FROM gnss_clock WHERE elapsedRealtimeNanos < ?", new Object[] { elapsed });
            db.setTransactionSuccessful();
        } finally {
            db.endTransaction();
        }
    }

    @PluginMethod
    public void clear(PluginCall call) {
        synchronized (this) {
            db.beginTransaction();
            try {
                for (String[] t : TABLES) db.execSQL("DELETE FROM " + t[0]);
                db.setTransactionSuccessful();
            } finally {
                db.endTransaction();
            }
        }
        call.resolve();
    }

    @PluginMethod
    public void deleteOlderThan(PluginCall call) {
        deleteExpired();
        call.resolve();
    }

    @PluginMethod
    public void query(PluginCall call) {
        String table = call.getString("table");
        int limit = call.getInt("limit", 100);
        boolean known = false;
        for (String[] t : TABLES) if (t[0].equals(table)) known = true;
        if (!known) {
            call.reject("Tuntematon taulu: " + table);
            return;
        }
        JSArray rows = new JSArray();
        try (Cursor c = db.rawQuery("SELECT * FROM " + table + " ORDER BY " + timestampColumn(table) + " DESC LIMIT ?", new String[] { String.valueOf(limit) })) {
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
        JSObject ret = new JSObject();
        ret.put("rows", rows);
        call.resolve(ret);
    }
}
