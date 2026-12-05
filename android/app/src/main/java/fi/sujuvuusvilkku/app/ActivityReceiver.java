package fi.sujuvuusvilkku.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * Vastaanottaa Activity Recognitionin vaihdokset ja arviot PendingIntentistä ja välittää ne keruulle.
 * Rekisteröity manifestissa, exported=false. Lähde: developer.android.com, Activity transitions.
 */
public class ActivityReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        Paivitys.onActivityIntent(context, intent);
        // Issue 24 kokeilu: autoilun alkaessa kamera suoraan Activity Recognitionin vaihdoksesta.
        if (com.google.android.gms.location.ActivityTransitionResult.hasResult(intent)) {
            com.google.android.gms.location.ActivityTransitionResult r =
                    com.google.android.gms.location.ActivityTransitionResult.extractResult(intent);
            if (r != null) for (com.google.android.gms.location.ActivityTransitionEvent e : r.getTransitionEvents()) {
                if (e.getActivityType() == com.google.android.gms.location.DetectedActivity.IN_VEHICLE
                        && e.getTransitionType() == com.google.android.gms.location.ActivityTransition.ACTIVITY_TRANSITION_ENTER) {
                    KameraKokeilu.kaynnista(context, "suora");
                }
            }
        }
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c != null) c.onActivityIntent(intent);
    }
}
