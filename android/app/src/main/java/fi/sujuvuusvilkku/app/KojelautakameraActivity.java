package fi.sujuvuusvilkku.app;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;

/**
 * Koko näytön ilmoituksen avaama näkymä lukitusnäytön päällä, issue 24. Näkymä on näkyvissä, joten se saa käynnistää
 * camera-etualapalvelun. Näyttölukko pysyy päällä (Activity.setShowWhenLocked). Näkymä sulkeutuu heti, ja palvelu jatkaa.
 */
public class KojelautakameraActivity extends Activity {
    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        setShowWhenLocked(true);
        setTurnScreenOn(true);
    }

    @Override
    protected void onResume() {
        super.onResume();
        try {
            startForegroundService(new Intent(this, KojelautakameraService.class));
        } catch (RuntimeException e) {
            Log.e(Kojelautakamera.TAG, "palvelun käynnistys epäonnistui", e);
        }
        finish();
    }
}
