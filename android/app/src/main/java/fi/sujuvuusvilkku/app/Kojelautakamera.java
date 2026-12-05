package fi.sujuvuusvilkku.app;

import android.app.ActivityManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.util.Log;

import java.io.File;

/**
 * Kojelautakamera, issue 24. Kamera käynnistyy, kun kulkutavaksi vaihtuu autoilu, ja pysähtyy, kun autoilu päättyy.
 * Vain kehitysversiossa (BuildConfig.TEST_BUILD). Käyttäjä 5.12.2026: "video äänen kanssa. talletusaika 1-730 tuntia.
 * kehitysversioon."
 *
 * camera-etualapalvelua ei voi luoda taustalta (developer.android.com, fgs/restrictions-bg-start). Kun sovellus ei ole
 * edessä, käynnistys kulkee koko näytön ilmoituksen kautta: se avaa näkymän lukitusnäytön päälle, ja näkymä käynnistää
 * palvelun. Kokeiltu puhelimella SM-S938B 5.12.2026: suora palvelu ja suora startActivity taustalta estyivät, koko näytön
 * ilmoitus toimi.
 */
final class Kojelautakamera {
    static final String TAG = "Kojelautakamera";
    /** Preferences-avain, sama kuin raakadata-asetukset.ts VIDEO_RETENTION_KEY. Oma ehdotus. */
    static final String RETENTION_KEY = "videon_sailytysaika";
    /** Käyttäjä 5.12.2026: "käyttäjä valitsee talletusajan 1–730 tuntia asetuksesta" ja "oletus 72". */
    static final int RETENTION_MIN = 1;
    static final int RETENTION_MAX = 730;
    static final int RETENTION_DEFAULT = 72;
    private static final String CHANNEL = "kojelautakamera-kaynnistys";
    static final int START_NOTIFICATION_ID = 24;

    private Kojelautakamera() {}

    static File dir(Context context) {
        return new File(context.getFilesDir(), "video");
    }

    /** Autoilu alkoi. */
    static void start(Context context) {
        if (!BuildConfig.TEST_BUILD) return;
        ActivityManager.RunningAppProcessInfo info = new ActivityManager.RunningAppProcessInfo();
        ActivityManager.getMyMemoryState(info);
        try {
            if (info.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND) {
                // Sovellus on näkyvissä, joten palvelun saa käynnistää suoraan.
                context.startForegroundService(new Intent(context, KojelautakameraService.class));
                return;
            }
            NotificationManager nm = context.getSystemService(NotificationManager.class);
            nm.createNotificationChannel(new NotificationChannel(CHANNEL, Kieli.s(context, R.string.kamera_kanava), NotificationManager.IMPORTANCE_HIGH));
            PendingIntent pi = PendingIntent.getActivity(context, START_NOTIFICATION_ID,
                    new Intent(context, KojelautakameraActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            Notification n = new Notification.Builder(context, CHANNEL)
                    .setSmallIcon(android.R.drawable.ic_menu_camera)
                    .setContentTitle(Kieli.s(context, R.string.kamera_kaynnistyy))
                    .setContentIntent(pi)
                    .setFullScreenIntent(pi, true)
                    .setAutoCancel(true)
                    .build();
            nm.notify(START_NOTIFICATION_ID, n);
        } catch (RuntimeException e) {
            Log.e(TAG, "käynnistys epäonnistui", e);
        }
    }

    /** Autoilu päättyi tai tallennus lopetettiin. */
    static void stop(Context context) {
        context.getSystemService(NotificationManager.class).cancel(START_NOTIFICATION_ID);
        context.stopService(new Intent(context, KojelautakameraService.class));
    }

    static int retentionHours(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(RaakadataPlugin.PREFS_GROUP, Context.MODE_PRIVATE);
        try {
            int h = (int) Math.round(Double.parseDouble(prefs.getString(RETENTION_KEY, "")));
            return Math.min(RETENTION_MAX, Math.max(RETENTION_MIN, h));
        } catch (NumberFormatException e) {
            return RETENTION_DEFAULT;
        }
    }

    /** Poistaa tuntiasetusta vanhemmat videot. Ikä tiedoston viimeisestä kirjoituksesta, joten käynnissä oleva jää. */
    static void deleteExpired(Context context) {
        long wall = System.currentTimeMillis() - retentionHours(context) * RaakadataPlugin.HOUR_MS;
        File[] files = dir(context).listFiles((d, n) -> n.endsWith(".mp4"));
        if (files != null) for (File f : files) if (f.lastModified() < wall) f.delete();
    }

    /** Poista raakadata poistaa myös videot, kuten äänitiedostot. Käynnissä oleva tallenne jää. */
    static void deleteAll(Context context) {
        File current = KojelautakameraService.current;
        File[] files = dir(context).listFiles((d, n) -> n.endsWith(".mp4"));
        if (files != null) for (File f : files) if (!f.equals(current)) f.delete();
    }
}
