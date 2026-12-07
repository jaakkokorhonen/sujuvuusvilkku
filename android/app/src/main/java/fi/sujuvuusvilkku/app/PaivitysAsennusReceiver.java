package fi.sujuvuusvilkku.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** PackageInstaller-istunnon tulos. */
public class PaivitysAsennusReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) { Paivitys.onInstallResult(context, intent); }
}
