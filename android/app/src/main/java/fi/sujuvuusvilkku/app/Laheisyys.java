package fi.sujuvuusvilkku.app;

import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import com.getcapacitor.JSArray;
import com.getcapacitor.JSObject;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Läheisyys, issue 15 ja tietomalli.md osio "Bluetooth-läheisyys ja Jaccard-luku". Taulun ble_scan rivit
 * kootaan 60 sekunnin ikkunoihin osoitteittain, puhelimen liike ikkunassa lasketaan taulusta fused, mukana
 * kulkeneet ovat oma klusterinsa ja muut laitteet klusteroidaan Jaccard-luvulla.
 */
final class Laheisyys {
    static final long WINDOW_MS = 60_000;
    /** Tietomalli: Jaccard-luku vähintään 0,6. */
    static final double JACCARD_MIN = 0.6;
    /** Tietomalli: yhteisiä ikkunoita vähintään 5. */
    static final int SHARED_MIN = 5;
    /** Tietomalli: mukana kulkenut, kun puhelin liikkui näkymisikkunoissa yhteensä yli 200 metriä. */
    static final double CARRIED_M = 200;

    private Laheisyys() {}

    /**
     * Laskee läheisyyden ajalta [from, to). Kutsutaan DB_LOCKin alla, joten keruun insertBatch odottaa laskennan ajan.
     * Keruun jono kasvaa vain tämän ajan ja tyhjenee seuraavassa kirjoituksessa. Laskenta ajetaan vain, kun käyttäjä
     * avaa Läheisyys-näkymän. Lukon alta siirtoa laskennan ulkopuolelle ei ole tehty, koska kestoa ei ole mitattu
     * pitkäksi.
     */
    static JSObject compute(SQLiteDatabase db, long from, long to) {
        long w0 = from / WINDOW_MS;
        String[] args = { String.valueOf(from), String.valueOf(to) };
        // Laite -> ikkuna -> {havainnot, RSSI-mediaani}. Rivit tulevat järjestyksessä, joten mediaani on keskimmäinen.
        Map<String, TreeMap<Integer, int[]>> dev = new HashMap<>();
        try (Cursor c = db.rawQuery(
            "SELECT time / 60000, address, rssi FROM ble_scan WHERE time >= ? AND time < ? ORDER BY 1, 2, 3", args)) {
            long prevW = -1;
            String prevA = null;
            List<Integer> rs = new ArrayList<>();
            while (true) {
                boolean more = c.moveToNext();
                long w = more ? c.getLong(0) : -2;
                String a = more ? c.getString(1) : null;
                if (prevA != null && (!more || w != prevW || !a.equals(prevA))) {
                    dev.computeIfAbsent(prevA, k -> new TreeMap<>())
                        .put((int) (prevW - w0), new int[] { rs.size(), rs.get(rs.size() / 2) });
                    rs.clear();
                }
                if (!more) break;
                prevW = w;
                prevA = a;
                rs.add(c.getInt(2));
            }
        }
        Map<String, String> names = new HashMap<>();
        try (Cursor c = db.rawQuery(
            "SELECT address, MAX(deviceName) FROM ble_record WHERE time >= ? AND time < ? AND deviceName <> '' GROUP BY address", args)) {
            while (c.moveToNext()) names.put(c.getString(0), c.getString(1));
        }
        // Puhelimen liike ikkunoittain peräkkäisten fused-pisteiden etäisyyksistä.
        Map<Integer, Double> move = new TreeMap<>();
        try (Cursor c = db.rawQuery(
            "SELECT time, latitude, longitude FROM fused WHERE time >= ? AND time < ? ORDER BY time", args)) {
            double pLat = Double.NaN, pLon = 0;
            while (c.moveToNext()) {
                double lat = c.getDouble(1), lon = c.getDouble(2);
                if (!Double.isNaN(pLat)) {
                    int w = (int) (c.getLong(0) / WINDOW_MS - w0);
                    double dy = (lat - pLat) * 111_320, dx = (lon - pLon) * 111_320 * Math.cos(Math.toRadians(lat));
                    move.merge(w, Math.hypot(dx, dy), Double::sum);
                }
                pLat = lat;
                pLon = lon;
            }
        }
        List<String> addrs = new ArrayList<>(dev.keySet());
        addrs.sort((a, b) -> dev.get(b).size() - dev.get(a).size());
        Map<String, Double> carried = new HashMap<>();
        for (String a : addrs) {
            double m = 0;
            for (int w : dev.get(a).keySet()) m += move.getOrDefault(w, 0.0);
            carried.put(a, m);
        }
        // Union-find Jaccard-pareille. Mukana kulkeneet jätetään pois, ne ovat oma klusterinsa.
        Map<String, String> parent = new HashMap<>();
        for (String a : addrs) parent.put(a, a);
        for (int i = 0; i < addrs.size(); i++) {
            String a = addrs.get(i);
            if (carried.get(a) > CARRIED_M) continue;
            Set<Integer> A = dev.get(a).keySet();
            for (int j = i + 1; j < addrs.size(); j++) {
                String b = addrs.get(j);
                if (carried.get(b) > CARRIED_M) continue;
                Set<Integer> B = dev.get(b).keySet();
                int shared = 0;
                for (int w : A) if (B.contains(w)) shared++;
                if (shared < SHARED_MIN) continue;
                if ((double) shared / (A.size() + B.size() - shared) >= JACCARD_MIN) parent.put(find(parent, a), find(parent, b));
            }
        }
        Map<String, List<String>> groups = new HashMap<>();
        for (String a : addrs) if (carried.get(a) <= CARRIED_M) groups.computeIfAbsent(find(parent, a), k -> new ArrayList<>()).add(a);
        List<List<String>> clusters = new ArrayList<>();
        for (List<String> g : groups.values()) if (g.size() > 1) clusters.add(g);
        clusters.sort((x, y) -> y.size() - x.size());
        // Klusteri 0 on mukana kulkeneet, -1 ei klusteria.
        Map<String, Integer> cid = new HashMap<>();
        List<String> order = new ArrayList<>();
        for (String a : addrs) if (carried.get(a) > CARRIED_M) { cid.put(a, 0); order.add(a); }
        for (int i = 0; i < clusters.size(); i++) for (String a : clusters.get(i)) { cid.put(a, i + 1); order.add(a); }
        for (String a : addrs) if (!cid.containsKey(a)) { cid.put(a, -1); order.add(a); }

        JSArray devices = new JSArray();
        for (String a : order) {
            JSObject d = new JSObject();
            d.put("id", a);
            d.put("n", names.getOrDefault(a, ""));
            d.put("c", cid.get(a));
            d.put("m", Math.round(carried.get(a)));
            JSArray obs = new JSArray();
            for (Map.Entry<Integer, int[]> e : dev.get(a).entrySet()) {
                JSArray o = new JSArray();
                o.put(e.getKey());
                o.put(e.getValue()[0]);
                o.put(e.getValue()[1]);
                obs.put(o);
            }
            d.put("obs", obs);
            devices.put(d);
        }
        JSArray mv = new JSArray();
        for (Map.Entry<Integer, Double> e : move.entrySet()) {
            JSArray o = new JSArray();
            o.put(e.getKey());
            o.put(Math.round(e.getValue()));
            mv.put(o);
        }
        JSObject ret = new JSObject();
        ret.put("w0", w0 * WINDOW_MS);
        ret.put("nW", (int) ((to - 1) / WINDOW_MS - w0 + 1));
        ret.put("devices", devices);
        ret.put("move", mv);
        return ret;
    }

    private static String find(Map<String, String> p, String a) {
        while (!p.get(a).equals(a)) a = p.get(a);
        return a;
    }
}
