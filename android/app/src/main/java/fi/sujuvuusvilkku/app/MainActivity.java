package fi.sujuvuusvilkku.app;

import android.os.Bundle;
import android.view.WindowManager;
import androidx.activity.EdgeToEdge;
import com.getcapacitor.BridgeActivity;

public class MainActivity extends BridgeActivity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Oma liitännäinen rekisteröidään ennen super.onCreatea, Capacitorin ohje "Custom Native Android Code".
        registerPlugin(RaakadataPlugin.class);
        super.onCreate(savedInstanceState);
        EdgeToEdge.enable(this);
        // Näyttö pysyy päällä, kun sovellus on auki. Käyttäjän päätös 5.12.2026, kayttotapaukset.md Päätetyt valinnat.
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    @Override
    public void onResume() {
        super.onResume();
        // Testiversion automaattipäivitys sovelluksen avautuessa, kun tallennus ei ole päällä, kayttotapaukset.md "Automaattipäivitys".
        Paivitys.onAppOpen(this);
    }
}
