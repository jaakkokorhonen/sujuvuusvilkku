package fi.sujuvuusvilkku.app;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.widget.TextView;

/** Issue 24 kokeilu: näkymä lukitusnäytön päällä, josta käynnistetään camera-etualapalvelu. */
public class KameraActivity extends Activity {
    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        setShowWhenLocked(true);
        setTurnScreenOn(true);
        TextView t = new TextView(this);
        t.setText("Kojelautakamera kokeilu");
        setContentView(t);
        Log.i(KameraKokeilu.TAG, "KameraActivity onCreate");
    }

    @Override
    protected void onResume() {
        super.onResume();
        Log.i(KameraKokeilu.TAG, "KameraActivity onResume, käynnistetään palvelu");
        try {
            startForegroundService(new Intent(this, CameraService.class));
        } catch (RuntimeException e) {
            Log.e(KameraKokeilu.TAG, "palvelun käynnistys epäonnistui", e);
        }
    }
}
