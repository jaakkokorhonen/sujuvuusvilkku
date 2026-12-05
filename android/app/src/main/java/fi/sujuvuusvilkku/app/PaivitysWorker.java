package fi.sujuvuusvilkku.app;

import android.content.Context;
import androidx.annotation.NonNull;
import androidx.work.Worker;
import androidx.work.WorkerParameters;

/** Päivitystarkistus: tunnin välein tallennuksen aikana tai kerran sovelluksen avautuessa, katso Paivitys. */
public class PaivitysWorker extends Worker {
    public PaivitysWorker(@NonNull Context context, @NonNull WorkerParameters params) { super(context, params); }

    @NonNull @Override
    public Result doWork() {
        Paivitys.registerReceivers(getApplicationContext());
        boolean appOpen = getInputData().getBoolean(Paivitys.KEY_OPEN, false);
        // Jaksollinen työ ajetaan vain tallennuksen aikana. Jäänyt työ peruu itsensä.
        if (!appOpen && !Paivitys.recording(getApplicationContext())) {
            androidx.work.WorkManager.getInstance(getApplicationContext()).cancelUniqueWork(Paivitys.WORK_NAME);
            return Result.success();
        }
        // Tallennuslippu voi jäädä todeksi, vaikka tallennus ei pyöri (esim. puhelimen uudelleenkäynnistyksen jälkeen).
        // Silloin ei tarkisteta eikä ladata, koska sovellusta ei käytetä.
        if (!appOpen && RaakadataPlugin.collector == null) {
            androidx.work.WorkManager.getInstance(getApplicationContext()).cancelUniqueWork(Paivitys.WORK_NAME);
            return Result.success();
        }
        Paivitys.check(getApplicationContext(), appOpen);
        return Result.success();
    }
}
