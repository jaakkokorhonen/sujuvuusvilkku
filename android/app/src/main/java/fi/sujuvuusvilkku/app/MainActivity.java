package fi.sujuvuusvilkku.app;

import android.os.Bundle;
import androidx.activity.EdgeToEdge;
import com.getcapacitor.BridgeActivity;

public class MainActivity extends BridgeActivity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Oma liitännäinen rekisteröidään ennen super.onCreatea, Capacitorin ohje "Custom Native Android Code".
        registerPlugin(RaakadataPlugin.class);
        super.onCreate(savedInstanceState);
        EdgeToEdge.enable(this);
    }
}
