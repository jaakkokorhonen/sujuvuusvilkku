package fi.sujuvuusvilkku.app;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/**
 * ACTION_BOOT_COMPLETED puhelimen käynnistyttyä. Sama polku kuin PaivitettyReceiverissä (päätös A): sijaintityyppistä
 * etualapalvelua ei saa käynnistää taustalla tästä viestistä, koska sijainti on käytön aikainen lupa
 * (Android 14, "Restrictions on starting a foreground service from the background"; Android 15 kieltää lisäksi
 * mikrofonityypin BOOT_COMPLETEDista). Tallennuksen palvelu on taustasijaintiliitännäisen ja käynnistyy WebViewn kautta,
 * joten ilmoitus avaa MainActivityn ja sovellus jatkaa tallennusta tallennetusta tilasta.
 * Todennettu 8.12.2026: puhelin käynnistyi kolmesti uudelleen, eikä keruu jatkunut ennen kuin sovellus avattiin.
 */
public class KaynnistysReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (!Intent.ACTION_BOOT_COMPLETED.equals(intent.getAction())) return;
        if (!BuildConfig.TEST_BUILD) return;
        if (!Paivitys.recording(context)) return;
        Log.i(Paivitys.TAG, "käynnistetty, tallennusta ei käynnistetty suoraan viestistä");
        Intent open = new Intent(context, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        PendingIntent pi = PendingIntent.getActivity(context, 3, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Paivitys.notify(context, Paivitys.NOTIF_BOOTED, Kieli.s(context, R.string.kaynnistetty_otsikko), Kieli.s(context, R.string.kaynnistetty_teksti), pi);
        Paivitys.enqueuePeriodic(context.getApplicationContext());
    }
}
