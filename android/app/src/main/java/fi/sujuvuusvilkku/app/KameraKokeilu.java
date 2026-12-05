package fi.sujuvuusvilkku.app;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/**
 * Issue 24 kokeilu: käynnistyykö kamera lukitusnäytön päältä. Tila adb:llä:
 * am broadcast -n fi.sujuvuusvilkku.app/.KameraKokeilu --es tila suora|aktiviteetti|fsi
 */
public class KameraKokeilu extends BroadcastReceiver {
    static final String TAG = "Kojelautakamera";

    @Override
    public void onReceive(Context context, Intent intent) {
        kaynnista(context, intent.getStringExtra("tila"));
    }

    static void kaynnista(Context context, String tila) {
        Log.i(TAG, "kokeilu tila=" + tila);
        try {
            if ("suora".equals(tila)) {
                context.startForegroundService(new Intent(context, CameraService.class));
            } else if ("aktiviteetti".equals(tila)) {
                context.startActivity(new Intent(context, KameraActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } else if ("fsi".equals(tila)) {
                NotificationManager nm = context.getSystemService(NotificationManager.class);
                nm.createNotificationChannel(new NotificationChannel("kamera", "Kojelautakamera", NotificationManager.IMPORTANCE_HIGH));
                Log.i(TAG, "canUseFullScreenIntent=" + nm.canUseFullScreenIntent());
                PendingIntent pi = PendingIntent.getActivity(context, 24,
                        new Intent(context, KameraActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                        PendingIntent.FLAG_IMMUTABLE);
                Notification n = new Notification.Builder(context, "kamera")
                        .setSmallIcon(android.R.drawable.ic_menu_camera)
                        .setContentTitle("Kojelautakamera")
                        .setCategory(Notification.CATEGORY_CALL)
                        .setFullScreenIntent(pi, true)
                        .build();
                nm.notify(24, n);
            }
            Log.i(TAG, "kutsu ok tila=" + tila);
        } catch (RuntimeException e) {
            Log.e(TAG, "kutsu epäonnistui tila=" + tila, e);
        }
    }
}
