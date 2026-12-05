package fi.sujuvuusvilkku.app;

import android.content.Context;
import androidx.annotation.NonNull;
import androidx.work.Worker;
import androidx.work.WorkerParameters;

/** Tunnin välein ajettava päivitystarkistus, katso Paivitys.init. */
public class PaivitysWorker extends Worker {
    public PaivitysWorker(@NonNull Context context, @NonNull WorkerParameters params) { super(context, params); }

    @NonNull @Override
    public Result doWork() {
        Paivitys.registerReceivers(getApplicationContext());
        Paivitys.check(getApplicationContext());
        return Result.success();
    }
}
