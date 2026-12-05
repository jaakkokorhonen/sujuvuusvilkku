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
        RaakadataCollector c = RaakadataPlugin.collector;
        if (c != null) c.onActivityIntent(intent);
    }
}
