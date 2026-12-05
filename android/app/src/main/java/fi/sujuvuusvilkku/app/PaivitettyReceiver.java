package fi.sujuvuusvilkku.app;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;
import java.io.File;

/**
 * ACTION_MY_PACKAGE_REPLACED päivityksen jälkeen, päätös A. Sijaintityyppistä etualapalvelua ei saa käynnistää
 * taustalla tästä viestistä (Android 14, "Restrictions on starting a foreground service from the background"),
 * joten ilmoitus avaa MainActivityn, ja sovellus jatkaa tallennusta tallennetusta tilasta.
 */
public class PaivitettyReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (!Intent.ACTION_MY_PACKAGE_REPLACED.equals(intent.getAction())) return;
        new File(context.getFilesDir(), Paivitys.APK_FILE).delete();
        if (!BuildConfig.TEST_BUILD) return;
        Paivitys.setStatus(context, Kieli.s(context, R.string.paivitys_paivitetty));
        // AVOIN: kokeilu tallennuksen käynnistämisestä suoraan tästä viestistä jäi tekemättä. Tallennuksen palvelu on
        // taustasijaintiliitännäisen, ja sen käynnistys kulkee WebViewn kautta. Kirjataan vain, ettei sitä yritetty.
        Log.i(Paivitys.TAG, "päivitetty, tallennusta ei käynnistetty suoraan viestistä");
        Intent open = new Intent(context, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        PendingIntent pi = PendingIntent.getActivity(context, 2, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Paivitys.notify(context, Paivitys.NOTIF_UPDATED, Kieli.s(context, R.string.paivitetty_otsikko), Kieli.s(context, R.string.paivitetty_teksti), pi);
        // Tunnin tarkistus jatkuu vain, jos tallennus oli päällä.
        if (Paivitys.recording(context)) Paivitys.enqueuePeriodic(context.getApplicationContext());
    }
}
